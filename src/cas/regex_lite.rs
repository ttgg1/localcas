//! Small dependency-free regular-expression subset used by manifest version
//! extraction and optional oneshot output normalization rules.
//!
//! Supported syntax: literal characters, `.`, character classes (`[abc]`,
//! `[a-z0-9]`, negated `[^...]`), escapes (`\d`, `\w`, `\s`, their negations,
//! and escaped punctuation), grouping `(...)` / `(?:...)`, alternation `|`,
//! anchors `^`/`$`, and greedy quantifiers `*`, `+`, `?`. Pattern size,
//! capture counts, match steps, and emitted outcomes are bounded and fail
//! closed so a malformed manifest cannot trigger huge backtracking graphs.

const MAX_PATTERN_CHARS: usize = 256;
const MAX_CAPTURES: usize = 9;
const MAX_DEPTH: usize = 16;
const MAX_REPEAT: usize = 1024;
const MAX_MATCH_STEPS: usize = 500_000;
const MAX_MATCH_OUTCOMES: usize = 4096;

type Captures = Vec<Option<(usize, usize)>>;
type MatchOutcome = (usize, Captures);

/// Bounded work budget for one match attempt. Exhaustion fails closed so a
/// pathological alternation/repetition graph cannot cause exponential CPU or
/// memory growth.
struct MatchBudget {
    steps: usize,
    outcomes: usize,
    exhausted: bool,
}

impl MatchBudget {
    fn new() -> Self {
        Self {
            steps: MAX_MATCH_STEPS,
            outcomes: MAX_MATCH_OUTCOMES,
            exhausted: false,
        }
    }

    fn charge_step(&mut self) -> bool {
        if self.exhausted {
            return false;
        }
        if self.steps == 0 {
            self.exhausted = true;
            return false;
        }
        self.steps -= 1;
        true
    }

    fn charge_outcome(&mut self) -> bool {
        if !self.charge_step() {
            return false;
        }
        if self.outcomes == 0 {
            self.exhausted = true;
            return false;
        }
        self.outcomes -= 1;
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Empty,
    Literal(char),
    Any,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
    ClassEscape {
        kind: char,
        negated: bool,
    },
    StartAnchor,
    EndAnchor,
    Concat(Vec<Node>),
    Alternation(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: usize,
        max: Option<usize>,
    },
    Group {
        index: Option<usize>,
        node: Box<Node>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexLite {
    source: String,
    root: Node,
    captures: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexMatch {
    pub start: usize,
    pub end: usize,
    pub groups: Vec<Option<(usize, usize)>>,
}

impl RegexLite {
    pub fn compile(pattern: &str) -> Result<Self, String> {
        if pattern.is_empty() {
            return Err("regex pattern must not be empty".to_string());
        }
        if pattern.chars().any(|ch| ch == '\0' || ch.is_control()) {
            return Err("regex pattern must not contain control characters".to_string());
        }
        let chars: Vec<char> = pattern.chars().collect();
        if chars.len() > MAX_PATTERN_CHARS {
            return Err(format!(
                "regex pattern is too long ({} characters; maximum {MAX_PATTERN_CHARS})",
                chars.len()
            ));
        }
        let mut parser = Parser {
            chars,
            pos: 0,
            captures: 0,
        };
        let root = parser.parse_alternation(0)?;
        if parser.pos != parser.chars.len() {
            return Err(format!(
                "unexpected `{}` in regex pattern `{pattern}`",
                parser.chars[parser.pos]
            ));
        }
        Ok(Self {
            source: pattern.to_string(),
            root,
            captures: parser.captures,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.source
    }

    pub fn captures(&self) -> usize {
        self.captures
    }

    /// Find the first match at or after character index `start`.
    pub fn find_from(&self, text: &str, start: usize) -> Option<RegexMatch> {
        let chars: Vec<char> = text.chars().collect();
        if start > chars.len() {
            return None;
        }
        let mut budget = MatchBudget::new();
        for position in start..=chars.len() {
            let mut state = MatchState::new(self.captures);
            if let Some(end) = match_node(&self.root, &chars, position, &mut state, &mut budget) {
                return Some(RegexMatch {
                    start: position,
                    end,
                    groups: state.captures,
                });
            }
            if budget.exhausted {
                return None;
            }
        }
        None
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.find_from(text, 0).is_some()
    }

    /// Return the first match with the first capturing group selected when the
    /// pattern declares groups and the group participated in the match.
    pub fn first_capture(&self, text: &str) -> Option<String> {
        let matched = self.find_from(text, 0)?;
        let chars: Vec<char> = text.chars().collect();
        let (start, end) = if self.captures > 0 {
            matched
                .groups
                .iter()
                .find_map(|group| *group)
                .unwrap_or((matched.start, matched.end))
        } else {
            (matched.start, matched.end)
        };
        let value: String = chars[start..end].iter().collect();
        (!value.is_empty()).then_some(value)
    }

    /// Replace all non-overlapping matches, expanding `$1`..`$9` in
    /// `replacement` to captured groups and `$$` to a literal `$`.
    pub fn replace_all(&self, text: &str, replacement: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut last = 0usize;
        let mut search_from = 0usize;
        while search_from <= chars.len() {
            let Some(matched) = self.find_from(text, search_from) else {
                break;
            };
            if matched.start < last {
                search_from = matched.end.max(search_from + 1);
                continue;
            }
            out.extend(&chars[last..matched.start]);
            out.push_str(&expand_replacement(replacement, &chars, &matched));
            last = matched.end;
            if matched.end == matched.start {
                if matched.start < chars.len() {
                    out.push(chars[matched.start]);
                    last = matched.start + 1;
                }
                search_from = matched.start + 1;
            } else {
                search_from = matched.end;
            }
        }
        if last < chars.len() {
            out.extend(&chars[last..]);
        }
        out
    }
}

fn expand_replacement(replacement: &str, chars: &[char], matched: &RegexMatch) -> String {
    let mut out = String::new();
    let mut iter = replacement.chars().peekable();
    while let Some(ch) = iter.next() {
        if ch != '$' {
            out.push(ch);
            continue;
        }
        match iter.peek().copied() {
            Some('$') => {
                iter.next();
                out.push('$');
            }
            Some(digit @ '0'..='9') => {
                iter.next();
                let index = digit.to_digit(10).unwrap_or(0) as usize;
                if index == 0 {
                    out.extend(&chars[matched.start..matched.end]);
                } else if let Some(Some((start, end))) = matched.groups.get(index - 1) {
                    out.extend(&chars[*start..*end]);
                }
            }
            _ => out.push('$'),
        }
    }
    out
}

struct MatchState {
    captures: Captures,
}

impl MatchState {
    fn new(captures: usize) -> Self {
        Self {
            captures: vec![None; captures],
        }
    }
}

fn match_node(
    node: &Node,
    chars: &[char],
    pos: usize,
    state: &mut MatchState,
    budget: &mut MatchBudget,
) -> Option<usize> {
    let mut outcomes = match_node_all(node, chars, pos, state.captures.clone(), budget);
    if budget.exhausted {
        return None;
    }
    let (end, captures) = outcomes.drain(..).next()?;
    state.captures = captures;
    Some(end)
}

fn match_node_all(
    node: &Node,
    chars: &[char],
    pos: usize,
    captures: Captures,
    budget: &mut MatchBudget,
) -> Vec<MatchOutcome> {
    if !budget.charge_step() {
        return Vec::new();
    }
    match node {
        Node::Empty => vec![(pos, captures)],
        Node::Literal(expected) => {
            if chars.get(pos) == Some(expected) {
                vec![(pos + 1, captures)]
            } else {
                Vec::new()
            }
        }
        Node::Any => {
            if pos < chars.len() && chars[pos] != '\n' {
                vec![(pos + 1, captures)]
            } else {
                Vec::new()
            }
        }
        Node::Class { negated, ranges } => {
            let Some(ch) = chars.get(pos) else {
                return Vec::new();
            };
            let inside = ranges.iter().any(|(start, end)| ch >= start && ch <= end);
            if inside != *negated {
                vec![(pos + 1, captures)]
            } else {
                Vec::new()
            }
        }
        Node::ClassEscape { kind, negated } => {
            let Some(ch) = chars.get(pos) else {
                return Vec::new();
            };
            let matched = match kind {
                'd' => ch.is_ascii_digit(),
                'w' => ch.is_ascii_alphanumeric() || *ch == '_',
                's' => ch.is_whitespace(),
                _ => false,
            };
            if matched != *negated {
                vec![(pos + 1, captures)]
            } else {
                Vec::new()
            }
        }
        Node::StartAnchor => {
            if pos == 0 {
                vec![(pos, captures)]
            } else {
                Vec::new()
            }
        }
        Node::EndAnchor => {
            if pos == chars.len() {
                vec![(pos, captures)]
            } else {
                Vec::new()
            }
        }
        Node::Concat(nodes) => match_sequence(nodes, chars, pos, captures, budget),
        Node::Alternation(options) => {
            let mut outcomes = Vec::new();
            for option in options {
                if budget.exhausted {
                    return Vec::new();
                }
                let option_outcomes = match_node_all(option, chars, pos, captures.clone(), budget);
                if budget.exhausted {
                    return Vec::new();
                }
                for outcome in option_outcomes {
                    if !budget.charge_outcome() {
                        return Vec::new();
                    }
                    outcomes.push(outcome);
                }
            }
            outcomes
        }
        Node::Repeat { node, min, max } => {
            let limit = max.unwrap_or(MAX_REPEAT);
            let mut outcomes: Vec<MatchOutcome> = Vec::new();
            let mut frontier = vec![(pos, captures, 0usize)];
            while !frontier.is_empty() {
                let mut next_frontier = Vec::new();
                for (current, current_captures, count) in frontier.drain(..) {
                    if !budget.charge_step() {
                        return Vec::new();
                    }
                    if count >= *min {
                        if !budget.charge_outcome() {
                            return Vec::new();
                        }
                        outcomes.push((current, current_captures.clone()));
                    }
                    if count >= limit {
                        continue;
                    }
                    let step_outcomes =
                        match_node_all(node, chars, current, current_captures.clone(), budget);
                    if budget.exhausted {
                        return Vec::new();
                    }
                    for (next, next_captures) in step_outcomes {
                        if next == current {
                            if *min > count {
                                if !budget.charge_outcome() {
                                    return Vec::new();
                                }
                                next_frontier.push((next, next_captures, count + 1));
                            }
                            continue;
                        }
                        if next > current {
                            if !budget.charge_outcome() {
                                return Vec::new();
                            }
                            next_frontier.push((next, next_captures, count + 1));
                        }
                    }
                }
                frontier = next_frontier;
                if frontier.len() > 4096 {
                    budget.exhausted = true;
                    return Vec::new();
                }
            }
            // Prefer the longest (greedy) matches first.
            outcomes.sort_by_key(|left| std::cmp::Reverse(left.0));
            outcomes
        }
        Node::Group { index, node } => {
            let mut outcomes = match_node_all(node, chars, pos, captures, budget);
            if budget.exhausted {
                return Vec::new();
            }
            if let Some(index) = index {
                for (end, group_captures) in &mut outcomes {
                    if *index < group_captures.len() {
                        group_captures[*index] = Some((pos, *end));
                    }
                }
            }
            outcomes
        }
    }
}

fn match_sequence(
    nodes: &[Node],
    chars: &[char],
    pos: usize,
    captures: Captures,
    budget: &mut MatchBudget,
) -> Vec<MatchOutcome> {
    if !budget.charge_step() {
        return Vec::new();
    }
    let Some((first, rest)) = nodes.split_first() else {
        return vec![(pos, captures)];
    };
    let mut outcomes = Vec::new();
    let first_outcomes = match_node_all(first, chars, pos, captures, budget);
    if budget.exhausted {
        return Vec::new();
    }
    for (next_pos, next_captures) in first_outcomes {
        if !budget.charge_outcome() {
            return Vec::new();
        }
        let rest_outcomes = match_sequence(rest, chars, next_pos, next_captures, budget);
        if budget.exhausted {
            return Vec::new();
        }
        for outcome in rest_outcomes {
            if !budget.charge_outcome() {
                return Vec::new();
            }
            outcomes.push(outcome);
        }
    }
    outcomes
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    captures: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_alternation(&mut self, depth: usize) -> Result<Node, String> {
        if depth > MAX_DEPTH {
            return Err("regex pattern is nested too deeply".to_string());
        }
        let mut options = vec![self.parse_concat(depth)?];
        while self.peek() == Some('|') {
            self.pos += 1;
            options.push(self.parse_concat(depth)?);
        }
        if options.len() == 1 {
            Ok(options.remove(0))
        } else {
            Ok(Node::Alternation(options))
        }
    }

    fn parse_concat(&mut self, depth: usize) -> Result<Node, String> {
        let mut nodes = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == ')' || ch == '|' {
                break;
            }
            let atom = self.parse_atom(depth)?;
            let atom = self.parse_quantifier(atom)?;
            nodes.push(atom);
        }
        match nodes.len() {
            0 => Ok(Node::Empty),
            1 => Ok(nodes.remove(0)),
            _ => Ok(Node::Concat(nodes)),
        }
    }

    fn parse_atom(&mut self, depth: usize) -> Result<Node, String> {
        let ch = self
            .peek()
            .ok_or_else(|| "unexpected end of regex pattern".to_string())?;
        match ch {
            '(' => {
                self.pos += 1;
                let index = if self.peek() == Some('?') {
                    self.pos += 1;
                    if self.peek() == Some(':') {
                        self.pos += 1;
                        None
                    } else {
                        return Err(
                            "unsupported regex group syntax (only (...) and (?:...) are supported)"
                                .to_string(),
                        );
                    }
                } else {
                    if self.captures >= MAX_CAPTURES {
                        return Err(format!(
                            "regex pattern has more than {MAX_CAPTURES} capture groups"
                        ));
                    }
                    let index = self.captures;
                    self.captures += 1;
                    Some(index)
                };
                let inner = self.parse_alternation(depth + 1)?;
                if self.peek() != Some(')') {
                    return Err("unclosed `(` in regex pattern".to_string());
                }
                self.pos += 1;
                Ok(Node::Group {
                    index,
                    node: Box::new(inner),
                })
            }
            '[' => self.parse_class(),
            '.' => {
                self.pos += 1;
                Ok(Node::Any)
            }
            '^' => {
                self.pos += 1;
                Ok(Node::StartAnchor)
            }
            '$' => {
                self.pos += 1;
                Ok(Node::EndAnchor)
            }
            '\\' => {
                self.pos += 1;
                let escaped = self
                    .peek()
                    .ok_or_else(|| "trailing `\\` in regex pattern".to_string())?;
                self.pos += 1;
                match escaped {
                    'd' | 'D' | 'w' | 'W' | 's' | 'S' => Ok(Node::ClassEscape {
                        kind: escaped.to_ascii_lowercase(),
                        negated: escaped.is_ascii_uppercase(),
                    }),
                    'n' => Ok(Node::Literal('\n')),
                    'r' => Ok(Node::Literal('\r')),
                    't' => Ok(Node::Literal('\t')),
                    other if other.is_ascii_alphanumeric() => {
                        Err(format!("unsupported regex escape `\\{other}`"))
                    }
                    other => Ok(Node::Literal(other)),
                }
            }
            '*' | '+' | '?' | ')' => Err(format!(
                "unexpected `{ch}` in regex pattern; escape it with `\\{ch}` to match literally"
            )),
            '{' | '}' => Err(format!(
                "unsupported quantifier or brace `{ch}` in regex pattern"
            )),
            other => {
                self.pos += 1;
                Ok(Node::Literal(other))
            }
        }
    }

    fn parse_class(&mut self) -> Result<Node, String> {
        self.pos += 1; // '['
        let negated = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut ranges = Vec::new();
        loop {
            let Some(ch) = self.peek() else {
                return Err("unclosed `[` in regex pattern".to_string());
            };
            if ch == ']' {
                if ranges.is_empty() {
                    return Err("empty character class in regex pattern".to_string());
                }
                self.pos += 1;
                break;
            }
            let start = self.parse_class_char()?;
            if self.peek() == Some('-') && self.chars.get(self.pos + 1) != Some(&']') {
                self.pos += 1;
                let end = self.parse_class_char()?;
                if end < start {
                    return Err(format!(
                        "invalid character range `{start}-{end}` in regex pattern"
                    ));
                }
                ranges.push((start, end));
            } else {
                ranges.push((start, start));
            }
        }
        Ok(Node::Class { negated, ranges })
    }

    fn parse_class_char(&mut self) -> Result<char, String> {
        let ch = self
            .peek()
            .ok_or_else(|| "unclosed character class in regex pattern".to_string())?;
        self.pos += 1;
        if ch != '\\' {
            return Ok(ch);
        }
        let escaped = self
            .peek()
            .ok_or_else(|| "trailing `\\` in character class".to_string())?;
        self.pos += 1;
        match escaped {
            'd' | 'w' | 's' | 'D' | 'W' | 'S' => Err(format!(
                "character-class shorthand `\\{escaped}` is not supported; use explicit ranges"
            )),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            't' => Ok('\t'),
            other => Ok(other),
        }
    }

    fn parse_quantifier(&mut self, node: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            _ => return Ok(node),
        };
        self.pos += 1;
        if matches!(self.peek(), Some('*' | '+' | '?')) {
            return Err("repeated regex quantifiers are not supported".to_string());
        }
        Ok(Node::Repeat {
            node: Box::new(node),
            min,
            max,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_and_matches_common_patterns() {
        let version = RegexLite::compile(r"Version (\d+(?:\.\d+)+)").expect("compile");
        assert_eq!(version.captures(), 1);
        assert_eq!(
            version.first_capture("banner\nVersion 2.19.1 (released)\n"),
            Some("2.19.1".to_string())
        );
        assert_eq!(version.first_capture("Version none"), None);

        let group = RegexLite::compile(r"([A-Za-z]+)-(\d+)").expect("compile");
        assert_eq!(group.first_capture("x abc-42 y"), Some("abc".to_string()));

        let anchored = RegexLite::compile(r"^ok$").expect("compile");
        assert!(anchored.is_match("ok"));
        assert!(!anchored.is_match("ok\n"));
        assert!(!anchored.is_match("nok"));

        let class = RegexLite::compile(r"^[a-f0-9_]+$").expect("compile");
        assert!(class.is_match("dead_beef09"));
        assert!(!class.is_match("xyz"));

        let negated = RegexLite::compile(r"\D+").expect("compile");
        assert!(negated.is_match("abc"));
        assert!(!negated.is_match("123"));
    }

    #[test]
    fn replace_all_expands_groups_and_literals() {
        let pattern = RegexLite::compile(r"(\d+)px").expect("compile");
        assert_eq!(pattern.replace_all("1px + 22px", "$1 pt"), "1 pt + 22 pt");
        let literal = RegexLite::compile(r"a+").expect("compile");
        assert_eq!(literal.replace_all("caaab", "$$"), "c$b");
        let empty = RegexLite::compile(r"^").expect("compile");
        assert_eq!(empty.replace_all("ab", "-"), "-ab");
    }

    #[test]
    fn bounded_match_fails_closed_on_exponential_alternation() {
        let repeats = 24;
        let pattern = format!("^{}", "(?:a|a)".repeat(repeats));
        let regex = RegexLite::compile(&pattern).expect("compile exponential pattern");
        let input = "a".repeat(repeats);
        let started = std::time::Instant::now();
        assert!(
            !regex.is_match(&input),
            "budget exhaustion must fail closed"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "bounded matcher took {:?}",
            started.elapsed()
        );
        assert_eq!(
            regex.replace_all(&input, "x"),
            input,
            "replace_all must fail closed to the original text"
        );
    }

    #[test]
    fn rejects_invalid_or_unsupported_patterns() {
        for pattern in [
            "",
            "(",
            "[abc",
            "[]",
            "*bad",
            "a**",
            "(?=lookahead)",
            "a{2}",
            "\\q",
            "bad\0pattern",
        ] {
            assert!(
                RegexLite::compile(pattern).is_err(),
                "pattern {pattern:?} should be rejected"
            );
        }
        let too_long = "a".repeat(257);
        assert!(RegexLite::compile(&too_long).is_err());
        let too_many = "()()()()()()()()()()";
        assert!(RegexLite::compile(too_many).is_err());
    }
}
