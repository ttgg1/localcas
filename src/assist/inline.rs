//! Pure inline token resolution and single-line help formatting.
//!
//! Resolves the command, function, constant, or unit on or immediately adjacent
//! to a cursor byte offset and formats a quiet one-line help string. The module
//! has no UI dependencies and reuses the enriched Help/completion metadata,
//! unit metadata lookup, and runtime constants catalog.

use crate::assist::constants::constant_for_token;
use crate::assist::units::unit_for_token;
use crate::assist::{AssistKind, ConstantDetails};
use crate::constants::ConstantsCatalog;
use crate::help::{completion_details, Completion, CompletionKind};

/// Resolved inline help for one token at/near the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineHelp {
    /// Canonical display token/name (e.g. `mean`, `#c`, `m`, `km/h`).
    pub token: String,
    /// Assistant category for the resolved token.
    pub kind: AssistKind,
    /// Signature/argument shape for commands and functions.
    pub signature: Option<String>,
    /// Concise one-line description.
    pub description: String,
    /// Compile-checked example for commands and functions.
    pub example: Option<String>,
    /// Formatted numeric value for constants (e.g. `299792458`).
    pub value: Option<String>,
    /// Units metadata for constants when the constant carries units.
    pub units: Option<String>,
    /// Formatted value plus units (or `dimensionless`) for constants.
    pub value_units: Option<String>,
    /// Source/provenance for constants (e.g. `SciPy · CODATA 2022`).
    pub provenance: Option<String>,
    /// Preformatted quiet single-line help text ready for read-only display.
    pub text: String,
}

impl InlineHelp {
    /// Return the formatted single-line help text.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Resolve inline help for the token on or immediately adjacent to the cursor.
///
/// The cursor is a byte offset into `input` (out-of-range offsets and offsets
/// inside a UTF-8 character are clamped to a nearby boundary). A token matches
/// when the cursor lies within its half-open byte span inclusive of both its
/// start and end offsets; moving onto whitespace, an operator, or an unrelated
/// token resolves to `None`.
///
/// Recognition follows the existing collision rules:
/// - `#alias`/`#slug` constants resolve through `catalog` (SciPy constants are
///   omitted when unavailable; static Sage constants stay usable).
/// - Bare exact static Sage constants resolve as constants.
/// - Exact commands/functions resolve through [`completion_details`].
/// - Units resolve in recognized unit positions (quantity suffixes after a
///   numeric literal, conversion targets after `to`/`->`, and inside
///   `unit(...)`) or as a standalone recognized unit token. Variables in
///   expressions/assignments such as `x m`, `5*m`, or `m = 5` stay variables.
/// - Raw `sage:` input and assignment/declaration targets are suppressed.
pub fn inline_help(
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
) -> Option<InlineHelp> {
    inline_help_with_prefix(input, cursor_byte, catalog, "sage:")
}

/// Resolve inline help using the active manifest raw-input prefix.
pub fn inline_help_with_prefix(
    input: &str,
    cursor_byte: usize,
    catalog: &ConstantsCatalog,
    raw_prefix: &str,
) -> Option<InlineHelp> {
    if !raw_prefix.is_empty() && input.trim_start().starts_with(raw_prefix) {
        return None;
    }
    let cursor = clamp_cursor_forward(input, cursor_byte);
    let tokens = scan_tokens(input);

    if let Some(token) = tokens
        .iter()
        .find(|token| token.kind == LexKind::Hash && contains(token, cursor))
    {
        let details = constant_for_token(catalog, token.slice(input))?;
        return Some(constant_help(details));
    }

    let compounds = compound_spans(input, &tokens);
    let mut candidates: Vec<(usize, usize)> = Vec::new();
    for token in &tokens {
        if token.kind == LexKind::Ident && contains(token, cursor) {
            candidates.push((token.start, token.end));
        }
    }
    for &(start, end) in &compounds {
        if start <= cursor && cursor <= end {
            candidates.push((start, end));
        }
    }
    candidates.sort_by(|left, right| {
        (right.1 - right.0)
            .cmp(&(left.1 - left.0))
            .then_with(|| left.0.cmp(&right.0))
    });

    let assignment_target = assignment_target_span(input);
    for (start, end) in candidates {
        if assignment_target == Some((start, end)) {
            continue;
        }
        let text = &input[start..end];

        let constant_token = normalize_constant_token(text);
        if let Some(details) = constant_for_token(catalog, constant_token) {
            return Some(constant_help(details));
        }
        let unit = unit_for_token(text).map(|metadata| {
            let context = unit_context(input, &tokens, &compounds, start, end);
            (metadata, context)
        });
        if let Some((metadata, context)) = &unit {
            if context.recognized_position {
                return Some(unit_help(metadata.clone()));
            }
        }
        if let Some(completion) = completion_details(text) {
            if matches!(
                completion.kind,
                CompletionKind::Command | CompletionKind::Function
            ) {
                return Some(command_help(completion));
            }
        }
        if let Some((metadata, context)) = unit {
            if context.standalone {
                return Some(unit_help(metadata));
            }
        }
    }
    None
}

fn command_help(completion: Completion) -> InlineHelp {
    let signature = if completion.signature.trim().is_empty() {
        completion.text.clone()
    } else {
        completion.signature
    };
    let description = completion.description.trim().to_string();
    let example = if completion.example.trim().is_empty() {
        None
    } else {
        Some(completion.example)
    };
    let mut text = format!("{signature} — {description}");
    if let Some(example) = &example {
        text.push_str(" · example: ");
        text.push_str(example);
    }
    let kind = match completion.kind {
        CompletionKind::Command => AssistKind::Command,
        CompletionKind::Function => AssistKind::Function,
        CompletionKind::Unit | CompletionKind::Variable => AssistKind::Function,
    };
    InlineHelp {
        token: completion.text,
        kind,
        signature: Some(signature),
        description,
        example,
        value: None,
        units: None,
        value_units: None,
        provenance: None,
        text,
    }
}

fn constant_help(details: ConstantDetails<'_>) -> InlineHelp {
    let value = format_constant_value(&details.value);
    let units = details.units.clone();
    let value_units = match &units {
        Some(units) => format!("{value} {units}"),
        None => format!("{value} dimensionless"),
    };
    let description = details
        .inline_description()
        .trim()
        .trim_end_matches('.')
        .to_string();
    let text = format!("{} — {} · {}", details.token, description, value_units);
    InlineHelp {
        token: details.token,
        kind: AssistKind::Constant,
        signature: None,
        description,
        example: None,
        value: Some(value),
        units,
        value_units: Some(value_units),
        provenance: Some(details.provenance),
        text,
    }
}

fn unit_help(metadata: crate::assist::UnitTokenMetadata) -> InlineHelp {
    let description = lowercase_first(metadata.description.trim());
    let suffix = if metadata.prefixable {
        "prefixable unit"
    } else {
        "unit"
    };
    let text = format!("{} — {} · {}", metadata.id, description, suffix);
    InlineHelp {
        token: metadata.id,
        kind: AssistKind::Unit,
        signature: None,
        description,
        example: None,
        value: None,
        units: None,
        value_units: None,
        provenance: None,
        text,
    }
}

fn normalize_constant_token(token: &str) -> &str {
    match token {
        "π" => "pi",
        "∞" => "inf",
        _ => token,
    }
}

fn format_constant_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((whole, fraction)) = trimmed.split_once('.') {
        if !whole.is_empty()
            && whole
                .chars()
                .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-'))
            && whole.chars().any(|ch| ch.is_ascii_digit())
            && !fraction.is_empty()
            && fraction.chars().all(|ch| ch == '0')
        {
            return whole.to_string();
        }
    }
    trimmed.to_string()
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn clamp_cursor_forward(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor < input.len() && !input.is_char_boundary(cursor) {
        cursor += 1;
    }
    cursor
}

fn contains(token: &ScanToken, cursor: usize) -> bool {
    token.start <= cursor && cursor <= token.end
}

fn is_op(token: &ScanToken, input: &str, operator: char) -> bool {
    token.kind == LexKind::Operator
        && token.end == token.start + operator.len_utf8()
        && input[token.start..].starts_with(operator)
}

fn is_word_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_' || matches!(ch, '°' | 'µ' | '∞')
}

fn is_word_continue(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || matches!(ch, '°' | 'µ' | '∞')
}

fn assignment_target_span(input: &str) -> Option<(usize, usize)> {
    let trimmed = input.trim_start();
    let leading = input.len() - trimmed.len();
    let mut chars = trimmed.char_indices();
    let (_, first) = chars.next()?;
    if !is_word_start(first) {
        return None;
    }
    let mut name_end = first.len_utf8();
    for (index, ch) in chars {
        if is_word_continue(ch) {
            name_end = index + ch.len_utf8();
        } else {
            break;
        }
    }
    let after_name = &trimmed[name_end..];
    let after_target = if after_name.starts_with('(') {
        let mut depth = 0usize;
        let mut close_end = None;
        for (index, ch) in after_name.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        close_end = Some(index + ch.len_utf8());
                        break;
                    }
                }
                _ => {}
            }
        }
        &after_name[close_end?..]
    } else {
        after_name
    };
    let rest = after_target.trim_start().strip_prefix('=')?;
    if rest.starts_with('=') {
        return None;
    }
    Some((leading, leading + name_end))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LexKind {
    Hash,
    Ident,
    Number,
    Operator,
}

#[derive(Debug, Clone, Copy)]
struct ScanToken {
    kind: LexKind,
    start: usize,
    end: usize,
}

impl ScanToken {
    fn slice<'a>(&self, input: &'a str) -> &'a str {
        &input[self.start..self.end]
    }
}

fn scan_tokens(input: &str) -> Vec<ScanToken> {
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let (start, ch) = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '#' {
            let mut j = i + 1;
            while j < chars.len() && is_word_continue(chars[j].1) {
                j += 1;
            }
            if j > i + 1 {
                tokens.push(ScanToken {
                    kind: LexKind::Hash,
                    start,
                    end: byte_end(&chars, input, j),
                });
                i = j;
            } else {
                tokens.push(ScanToken {
                    kind: LexKind::Operator,
                    start,
                    end: start + ch.len_utf8(),
                });
                i += 1;
            }
            continue;
        }
        if ch.is_ascii_digit()
            || (ch == '.'
                && chars
                    .get(i + 1)
                    .is_some_and(|(_, next)| next.is_ascii_digit()))
        {
            let next_i = scan_number_end(&chars, i);
            tokens.push(ScanToken {
                kind: LexKind::Number,
                start,
                end: byte_end(&chars, input, next_i),
            });
            i = next_i;
            continue;
        }
        if is_word_start(ch) {
            let mut j = i + 1;
            while j < chars.len() && is_word_continue(chars[j].1) {
                j += 1;
            }
            tokens.push(ScanToken {
                kind: LexKind::Ident,
                start,
                end: byte_end(&chars, input, j),
            });
            i = j;
            continue;
        }
        tokens.push(ScanToken {
            kind: LexKind::Operator,
            start,
            end: start + ch.len_utf8(),
        });
        i += 1;
    }
    tokens
}

fn char_at(chars: &[(usize, char)], index: usize) -> Option<char> {
    chars.get(index).map(|&(_, ch)| ch)
}

fn byte_end(chars: &[(usize, char)], input: &str, next_index: usize) -> usize {
    chars
        .get(next_index)
        .map(|&(byte_index, _)| byte_index)
        .unwrap_or(input.len())
}

fn scan_number_end(chars: &[(usize, char)], start_index: usize) -> usize {
    let mut i = start_index;
    let mut has_dot = false;
    if chars[i].1 == '.' {
        has_dot = true;
        i += 1;
    }
    while i < chars.len() && chars[i].1.is_ascii_digit() {
        i += 1;
    }
    if !has_dot
        && char_at(chars, i) == Some('.')
        && char_at(chars, i + 1).is_some_and(|ch| ch.is_ascii_digit())
    {
        i += 1;
        while i < chars.len() && chars[i].1.is_ascii_digit() {
            i += 1;
        }
    }
    if matches!(char_at(chars, i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(char_at(chars, j), Some('+' | '-')) {
            j += 1;
        }
        if char_at(chars, j).is_some_and(|ch| ch.is_ascii_digit()) {
            i = j + 1;
            while i < chars.len() && chars[i].1.is_ascii_digit() {
                i += 1;
            }
        }
    }
    i
}

/// Compound spans for contiguous command/unit expressions such as `d/dx`,
/// `m/s`, `km/h`, and `m/s^2`. Longer compound matches are preferred over
/// their individual identifier atoms.
fn compound_spans(input: &str, tokens: &[ScanToken]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != LexKind::Ident {
            continue;
        }
        let mut end = token.end;
        let mut j = index + 1;
        loop {
            if j + 1 < tokens.len()
                && is_op(&tokens[j], input, '/')
                && tokens[j].start == end
                && tokens[j + 1].kind == LexKind::Ident
                && tokens[j + 1].start == tokens[j].end
            {
                end = tokens[j + 1].end;
                j += 2;
                continue;
            }
            if j < tokens.len() && is_op(&tokens[j], input, '^') && tokens[j].start == end {
                let mut k = j + 1;
                if k < tokens.len() && tokens[k].start == tokens[j].end {
                    if is_op(&tokens[k], input, '-') || is_op(&tokens[k], input, '+') {
                        k += 1;
                        if k < tokens.len()
                            && tokens[k].kind == LexKind::Number
                            && tokens[k].start == tokens[k - 1].end
                        {
                            end = tokens[k].end;
                            j = k + 1;
                            continue;
                        }
                    } else if tokens[k].kind == LexKind::Number {
                        end = tokens[k].end;
                        j = k + 1;
                        continue;
                    }
                }
            }
            break;
        }
        if end > token.end {
            spans.push((token.start, end));
        }
    }
    spans
}

#[derive(Debug, Clone, Copy, Default)]
struct UnitContext {
    recognized_position: bool,
    standalone: bool,
}

fn unit_context(
    input: &str,
    tokens: &[ScanToken],
    compounds: &[(usize, usize)],
    start: usize,
    end: usize,
) -> UnitContext {
    UnitContext {
        recognized_position: in_unit_call(input, tokens, start, end)
            || in_quantity_suffix(input, tokens, compounds, start)
            || in_conversion_target(input, tokens, start),
        standalone: is_standalone_token(input, start, end),
    }
}

fn is_standalone_token(input: &str, start: usize, end: usize) -> bool {
    let trimmed_start = input.len() - input.trim_start().len();
    let trimmed_end = input.trim_end().len();
    trimmed_start == start && trimmed_end == end
}

fn in_unit_call(input: &str, tokens: &[ScanToken], start: usize, end: usize) -> bool {
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != LexKind::Ident || token.slice(input) != "unit" {
            continue;
        }
        let Some(open) = tokens.get(index + 1) else {
            continue;
        };
        if !is_op(open, input, '(') {
            continue;
        }
        let mut depth = 0usize;
        let mut close_start = input.len();
        for candidate in &tokens[index + 1..] {
            if is_op(candidate, input, '(') {
                depth += 1;
            } else if is_op(candidate, input, ')') {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_start = candidate.start;
                    break;
                }
            }
        }
        if start >= open.end && end <= close_start {
            return true;
        }
    }
    false
}

fn in_quantity_suffix(
    input: &str,
    tokens: &[ScanToken],
    compounds: &[(usize, usize)],
    start: usize,
) -> bool {
    let atom_start = compounds
        .iter()
        .filter(|&&(compound_start, compound_end)| compound_start <= start && start < compound_end)
        .map(|&(compound_start, _)| compound_start)
        .min()
        .unwrap_or(start);
    let Some(index) = tokens.iter().position(|token| token.start == atom_start) else {
        return false;
    };
    if index == 0 {
        return false;
    }
    let previous = &tokens[index - 1];
    if previous.kind != LexKind::Number {
        return false;
    }
    if index >= 2 && is_op(&tokens[index - 2], input, '^') {
        return false;
    }
    true
}

fn in_conversion_target(input: &str, tokens: &[ScanToken], start: usize) -> bool {
    let Some(index) = tokens.iter().position(|token| token.start == start) else {
        return false;
    };
    let mut j = index;
    while j > 0 {
        let previous = &tokens[j - 1];
        let lexeme = previous.slice(input);
        if previous.kind == LexKind::Ident {
            if lexeme == "to" {
                return true;
            }
            j -= 1;
            continue;
        }
        if previous.kind == LexKind::Number {
            j -= 1;
            continue;
        }
        if is_op(previous, input, '>')
            && j >= 2
            && is_op(&tokens[j - 2], input, '-')
            && tokens[j - 2].end == previous.start
        {
            return true;
        }
        if matches!(lexeme, "/" | "*" | "^" | "(" | ")" | "·") {
            j -= 1;
            continue;
        }
        if matches!(lexeme, "-" | "+") {
            if j >= 2 && is_op(&tokens[j - 2], input, '^') {
                j -= 1;
                continue;
            }
            return false;
        }
        return false;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::ConstantsCatalog;
    use crate::sage::protocol::{ConstantEntry, ErrorInfo, Response};

    fn wire_entry(
        name: &str,
        title: &str,
        aliases: &[&str],
        value: &str,
        unit: &str,
    ) -> ConstantEntry {
        ConstantEntry {
            name: name.into(),
            title: title.into(),
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            scipy_key: title.into(),
            value: value.into(),
            unit: unit.into(),
            uncertainty: "0.0".into(),
            relative_uncertainty: "0.0".into(),
        }
    }

    fn available_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 1,
            ok: true,
            available: true,
            codata: Some("CODATA 2022".into()),
            entries: vec![
                wire_entry(
                    "speed_of_light_in_vacuum",
                    "speed of light in vacuum",
                    &["c", "speed_of_light"],
                    "299792458.0",
                    "m s^-1",
                ),
                wire_entry(
                    "reduced_planck_constant",
                    "reduced Planck constant",
                    &["hbar"],
                    "1.054571817e-34",
                    "J s",
                ),
                wire_entry(
                    "boltzmann_constant",
                    "Boltzmann constant",
                    &["k", "Boltzmann", "k_B"],
                    "1.380649e-23",
                    "J K^-1",
                ),
                wire_entry(
                    "avogadro_constant",
                    "Avogadro constant",
                    &["N_A", "Avogadro"],
                    "6.02214076e23",
                    "mol^-1",
                ),
                wire_entry(
                    "slug_with_underscore",
                    "Slug with underscore",
                    &[],
                    "42.0",
                    "m",
                ),
            ],
            error: None,
        })
        .expect("fixture catalog")
    }

    fn unavailable_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 2,
            ok: true,
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(ErrorInfo {
                kind: "ImportError".into(),
                message: "SciPy missing for test".into(),
            }),
        })
        .expect("unavailable fixture catalog")
    }

    fn help(input: &str, cursor: usize, catalog: &ConstantsCatalog) -> InlineHelp {
        inline_help(input, cursor, catalog)
            .unwrap_or_else(|| panic!("expected inline help for `{input}` at {cursor}"))
    }

    #[test]
    fn acceptance_tokens_produce_exact_expected_lines() {
        let catalog = available_catalog();

        let mean = help("mean", 2, &catalog);
        assert_eq!(mean.token, "mean");
        assert_eq!(mean.kind, AssistKind::Function);
        assert_eq!(mean.signature.as_deref(), Some("mean(list)"));
        assert_eq!(mean.description, "arithmetic mean");
        assert_eq!(mean.example.as_deref(), Some("mean([1, 2, 3, 4])"));
        assert_eq!(
            mean.text(),
            "mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])"
        );
        assert_eq!(mean.text, mean.text());

        let normal = help("normal", 6, &catalog);
        assert_eq!(normal.token, "normal");
        assert_eq!(normal.kind, AssistKind::Function);
        assert_eq!(normal.signature.as_deref(), Some("normal(mu, sigma, x)"));
        assert_eq!(normal.description, "normal probability density");
        assert_eq!(normal.example.as_deref(), Some("normal(0, 1, x)"));
        assert_eq!(
            normal.text,
            "normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)"
        );

        let speed = help("#c", 1, &catalog);
        assert_eq!(speed.token, "#c");
        assert_eq!(speed.kind, AssistKind::Constant);
        assert_eq!(speed.signature, None);
        assert_eq!(speed.description, "speed of light in vacuum");
        assert_eq!(speed.value.as_deref(), Some("299792458"));
        assert_eq!(speed.units.as_deref(), Some("m s^-1"));
        assert_eq!(speed.value_units.as_deref(), Some("299792458 m s^-1"));
        assert_eq!(speed.provenance.as_deref(), Some("SciPy · CODATA 2022"));
        assert_eq!(
            speed.text,
            "#c — speed of light in vacuum · 299792458 m s^-1"
        );

        let metre = help("5 m", 3, &catalog);
        assert_eq!(metre.token, "m");
        assert_eq!(metre.kind, AssistKind::Unit);
        assert_eq!(metre.description, "length (metre)");
        assert_eq!(metre.signature, None);
        assert_eq!(metre.example, None);
        assert_eq!(metre.text, "m — length (metre) · prefixable unit");

        // A standalone recognized unit token resolves, as do recognized unit positions.
        for (input, cursor) in [
            ("m", 0),
            ("m", 1),
            ("  m  ", 2),
            ("unit(m)", 5),
            ("unit(m)", 6),
            ("5 m to ft", 3),
        ] {
            assert_eq!(help(input, cursor, &catalog).text, metre.text, "{input}");
        }
        assert_eq!(help("  m/s  ", 4, &catalog).token, "m/s");
    }

    #[test]
    fn cursor_at_token_boundaries_and_inside_resolves_adjacent_gaps_fail() {
        let catalog = available_catalog();

        for cursor in 0..=4 {
            assert_eq!(
                help("mean", cursor, &catalog).token,
                "mean",
                "cursor {cursor}"
            );
        }
        for cursor in 0..=4 {
            assert_eq!(
                help("mean(x)", cursor, &catalog).token,
                "mean",
                "cursor {cursor}"
            );
        }
        // Cursor on `x` or on the whitespace/operator gap is not adjacent.
        for (input, cursor) in [
            ("mean x", 5),
            ("mean x", 6),
            ("mean + x", 5),
            ("mean + x", 6),
            ("mean + x", 7),
        ] {
            assert!(
                inline_help(input, cursor, &catalog).is_none(),
                "`{input}` at {cursor} must not resolve"
            );
        }

        // Quantity: cursor at unit start/end resolves; cursor on number/space fails.
        for cursor in 2..=3 {
            assert_eq!(help("5 m", cursor, &catalog).token, "m", "cursor {cursor}");
        }
        assert!(inline_help("5 m", 0, &catalog).is_none());
        assert!(inline_help("5 m", 1, &catalog).is_none());

        // Conversion target: `m` and `ft` resolve at boundaries; `to` and gaps fail.
        for cursor in 2..=3 {
            assert_eq!(
                help("5 m to ft", cursor, &catalog).token,
                "m",
                "cursor {cursor}"
            );
        }
        for cursor in 7..=9 {
            assert_eq!(
                help("5 m to ft", cursor, &catalog).token,
                "ft",
                "cursor {cursor}"
            );
        }
        for cursor in 4..=6 {
            assert!(
                inline_help("5 m to ft", cursor, &catalog).is_none(),
                "`to`/gaps at {cursor} must not resolve"
            );
        }

        // Out-of-range and mid-UTF-8 cursor offsets clamp safely.
        assert_eq!(help("mean", 999, &catalog).token, "mean");
        let micro = "5 µm";
        let micro_start = micro.find('µ').expect("micro sign");
        let micro_end = micro_start + 'µ'.len_utf8() + 1;
        for cursor in micro_start..=micro_end + 1 {
            assert_eq!(help(micro, cursor, &catalog).token, "um", "cursor {cursor}");
        }
        assert!(inline_help("é", 1, &catalog).is_none());
        assert!(inline_help("5é", 2, &catalog).is_none());
    }

    #[test]
    fn unit_aliases_prefixed_and_curated_compounds_resolve_in_recognized_positions() {
        let catalog = available_catalog();

        let cases = [
            ("5 metres", "m", "m — length (metre) · prefixable unit"),
            ("5 feet", "ft", "ft — length (foot) · unit"),
            ("5 km", "km", "km — length (kilometre) · unit"),
            ("5 kilometers", "km", "km — length (kilometre) · unit"),
            ("5 um", "um", "um — length (micrometre) · unit"),
            ("5 THz", "THz", "THz — frequency (terahertz) · unit"),
            ("5 MeV", "MeV", "MeV — energy (megaelectronvolt) · unit"),
            ("5 kWh", "kWh", "kWh — energy (kilowatt-hour) · unit"),
            ("5 m/s", "m/s", "m/s — speed (metre per second) · unit"),
            ("5 km/h", "km/h", "km/h — speed (kilometre per hour) · unit"),
            (
                "5 m/s^2",
                "m/s^2",
                "m/s^2 — acceleration (metre per second squared) · unit",
            ),
            ("5 °C", "degC", "degC — temperature (degree Celsius) · unit"),
            ("5 Ω", "ohm", "ohm — resistance (ohm) · prefixable unit"),
            ("5 Å", "angstrom", "angstrom — length (angstrom) · unit"),
        ];
        for (input, expected_token, expected_text) in cases {
            let resolved = help(input, input.len(), &catalog);
            assert_eq!(resolved.kind, AssistKind::Unit, "{input}");
            assert_eq!(resolved.token, expected_token, "{input}");
            assert_eq!(resolved.text, expected_text, "{input}");
            // Cursor on the unit token start also resolves.
            let start = input
                .find(|ch: char| !ch.is_whitespace() && !ch.is_ascii_digit())
                .unwrap_or(0);
            let start = input[..start].trim_end().len();
            let token_start = input[start..]
                .find(|ch: char| !ch.is_whitespace())
                .map(|offset| start + offset)
                .unwrap_or(start);
            assert_eq!(
                help(input, token_start, &catalog).text,
                expected_text,
                "{input} at token start"
            );
        }

        // `unit(...)` and conversion targets accept aliases, prefixed, and compounds.
        assert_eq!(
            help("unit(metres)", 8, &catalog).text,
            "m — length (metre) · prefixable unit"
        );
        assert_eq!(
            help("unit(m/s)", 6, &catalog).text,
            "m/s — speed (metre per second) · unit"
        );
        assert_eq!(
            help("unit(km/h)", 7, &catalog).text,
            "km/h — speed (kilometre per hour) · unit"
        );
        assert_eq!(help("5 m -> ft", 9, &catalog).token, "ft");
        assert_eq!(help("5 m to km/h", 10, &catalog).token, "km/h");
        assert_eq!(help("5 m to feet", 10, &catalog).token, "ft");
        assert_eq!(
            help("#hbar * #c to eV nm", 19, &catalog).token,
            "nm",
            "later factors in a conversion target resolve"
        );
        assert_eq!(help("#hbar * #c to eV nm", 16, &catalog).token, "eV");
        // Cursor on an operator inside a compound unit still resolves the compound.
        assert_eq!(help("5 m/s", 3, &catalog).token, "m/s");
        // `to`/`base` are not units.
        assert!(inline_help("5 m to base", 7, &catalog).is_none());
        assert!(inline_help("5 m to base", 8, &catalog).is_none());
        assert!(inline_help("unit(to)", 6, &catalog).is_none());
        assert!(inline_help("unit(base)", 7, &catalog).is_none());
    }

    #[test]
    fn static_constants_resolve_and_unavailable_scipy_physical_constants_are_omitted() {
        let catalog = available_catalog();

        let pi = help("pi", 0, &catalog);
        assert_eq!(pi.kind, AssistKind::Constant);
        assert_eq!(pi.token, "pi");
        assert_eq!(pi.provenance.as_deref(), Some("Sage · exact"));
        assert!(pi
            .description
            .starts_with("Ratio of a circle's circumference"));
        assert!(pi
            .value_units
            .as_deref()
            .is_some_and(|value| value.ends_with(" dimensionless")));
        assert!(pi
            .text
            .starts_with("pi — Ratio of a circle's circumference"));
        assert!(pi.text.ends_with(" dimensionless"));

        for (input, canonical) in [
            ("oo", "inf"),
            ("infinity", "inf"),
            ("I", "i"),
            ("golden_ratio", "golden_ratio"),
            ("π", "pi"),
            ("∞", "inf"),
        ] {
            let resolved = help(input, 0, &catalog);
            assert_eq!(resolved.token, canonical, "static `{input}`");
        }

        let c = help("#c", 0, &catalog);
        assert_eq!(c.token, "#c");
        let alias = help("#speed_of_light", 3, &catalog);
        assert_eq!(alias.token, "#c");
        assert_eq!(alias.text, c.text);
        assert_eq!(help("#Boltzmann", 2, &catalog).token, "#k_B");
        let slug = help("#slug_with_underscore", 4, &catalog);
        assert_eq!(slug.token, "#slug_with_underscore");
        assert_eq!(
            slug.text,
            "#slug_with_underscore — Slug with underscore · 42 m"
        );

        for constant in &catalog.entries {
            for alias in &constant.aliases {
                let token = match &constant.source {
                    crate::constants::ConstantSource::SciPy => format!("#{alias}"),
                    crate::constants::ConstantSource::Sage => alias.clone(),
                    crate::constants::ConstantSource::Qalculate
                    | crate::constants::ConstantSource::Manifest(_) => {
                        if constant.category == crate::constants::ConstantCategory::Physical {
                            format!("#{alias}")
                        } else {
                            alias.clone()
                        }
                    }
                };
                let resolved = help(&token, token.len(), &catalog);
                assert_eq!(resolved.kind, AssistKind::Constant, "{token}");
                assert!(resolved.value_units.is_some(), "{token}");
                assert!(resolved.provenance.is_some(), "{token}");
            }
        }

        let unavailable = unavailable_catalog();
        for token in ["#c", "#speed_of_light", "#hbar", "#k_B", "#N_A"] {
            assert!(
                inline_help(token, 1, &unavailable).is_none(),
                "unavailable physical constant `{token}` must be omitted"
            );
        }
        for input in ["pi", "oo", "infinity", "I"] {
            assert!(
                inline_help(input, 0, &unavailable).is_some(),
                "static `{input}` must still resolve when SciPy is unavailable"
            );
        }
        let mut error_catalog = available_catalog();
        error_catalog.error = Some("SciPy missing".into());
        assert!(inline_help("#c", 0, &error_catalog).is_none());
        assert!(inline_help("pi", 0, &error_catalog).is_some());
    }

    #[test]
    fn raw_sage_assignments_variables_and_larger_identifiers_are_suppressed() {
        let catalog = available_catalog();

        for (input, cursor) in [
            ("sage: mean", 7),
            ("sage: #c", 8),
            ("sage: pi", 8),
            ("  sage: m", 10),
        ] {
            assert!(
                inline_help(input, cursor, &catalog).is_none(),
                "raw sage `{input}` must not show inline help"
            );
        }

        for (input, cursor) in [
            ("x = 1", 0),
            ("m = 5", 0),
            ("m = 5", 1),
            ("mean = 5", 1),
            ("f(x) = mean", 1),
            ("x = m", 4),
            ("x = m", 5),
            ("m + 1", 0),
            ("mean(m)", 5),
            ("5*m", 2),
            ("x m", 2),
            ("5 mx", 3),
            ("5 meanings", 2),
            ("meanings", 3),
            ("normalize", 3),
            ("#cfoo", 1),
            ("#unknown", 2),
            ("#pi", 2),
            ("#m", 1),
            ("5 m2", 4),
            ("5 m^x", 4),
        ] {
            assert!(
                inline_help(input, cursor, &catalog).is_none(),
                "`{input}` at {cursor} must not resolve"
            );
        }

        // Assignment LHS suppression does not hide recognized tokens on the RHS.
        assert_eq!(help("x = mean", 6, &catalog).token, "mean");
        assert_eq!(help("x = pi", 5, &catalog).token, "pi");
        assert_eq!(help("x = 5 m", 7, &catalog).token, "m");
    }

    #[test]
    fn every_completion_command_function_and_unit_example_resolves_and_compiles() {
        let catalog = available_catalog();
        for completion in crate::help::completions("", &[]) {
            let token = completion.text.as_str();
            match completion.kind {
                CompletionKind::Command | CompletionKind::Function => {
                    if token == "sage:" {
                        assert!(inline_help(token, token.len(), &catalog).is_none());
                        continue;
                    }
                    let resolved = inline_help(token, token.len(), &catalog)
                        .unwrap_or_else(|| panic!("completion `{token}` must resolve inline"));
                    if resolved.kind == AssistKind::Constant {
                        assert!(!resolved.token.is_empty(), "{token}");
                        assert!(!resolved.text.is_empty(), "{token}");
                        assert!(resolved.value_units.is_some(), "{token}");
                        continue;
                    }
                    assert!(
                        matches!(resolved.kind, AssistKind::Command | AssistKind::Function),
                        "{token}: {:?}",
                        resolved.kind
                    );
                    assert!(!resolved.description.is_empty(), "{token}");
                    let example = resolved
                        .example
                        .as_ref()
                        .unwrap_or_else(|| panic!("completion `{token}` missing example"));
                    assert!(
                        crate::mathlang::compile(example).is_ok(),
                        "example `{example}` for `{token}` must compile"
                    );
                    assert_eq!(
                        resolved.text,
                        format!(
                            "{} — {} · example: {}",
                            resolved.signature.as_deref().unwrap_or(token),
                            resolved.description,
                            example
                        )
                    );
                }
                CompletionKind::Unit => {
                    if matches!(token, "to" | "base") {
                        assert!(inline_help(token, token.len(), &catalog).is_none());
                        continue;
                    }
                    let input = format!("5 {token}");
                    let resolved = inline_help(&input, input.len(), &catalog)
                        .unwrap_or_else(|| panic!("unit keyword `{token}` must resolve"));
                    assert_eq!(resolved.kind, AssistKind::Unit, "{token}");
                    assert!(resolved.text.contains(" — "), "{token}");
                    assert!(resolved.text.contains(" · "), "{token}");
                }
                CompletionKind::Variable => {}
            }
        }
    }

    #[test]
    fn every_canonical_unit_and_curated_compound_resolves_useful_unit_help() {
        let catalog = available_catalog();
        for metadata in crate::mathlang::units::UNIT_METADATA {
            let input = format!("5 {}", metadata.id);
            let resolved = help(&input, input.len(), &catalog);
            assert_eq!(resolved.kind, AssistKind::Unit, "{}", metadata.id);
            assert_eq!(resolved.token, metadata.id);
            assert_eq!(resolved.text, {
                let description = lowercase_first(metadata.description);
                let suffix = if metadata.prefixable {
                    "prefixable unit"
                } else {
                    "unit"
                };
                format!("{} — {} · {}", metadata.id, description, suffix)
            });
            assert!(!resolved.description.is_empty());
        }
        for &(alias, canonical) in crate::mathlang::units::UNIT_ALIASES {
            let input = format!("5 {alias}");
            let resolved = help(&input, input.len(), &catalog);
            assert_eq!(resolved.kind, AssistKind::Unit, "alias `{alias}`");
            assert_eq!(resolved.token, canonical, "alias `{alias}`");
        }
        // `sec` is both a function name and the unit alias for seconds; in a
        // recognized unit position the unit wins, while bare `sec` stays a function.
        assert_eq!(help("5 sec", 5, &catalog).token, "s");
        assert_eq!(help("unit(sec)", 6, &catalog).token, "s");
        assert_eq!(help("sec", 1, &catalog).kind, AssistKind::Function);
        for extra in [
            "km", "cm", "mm", "um", "nm", "mg", "ms", "us", "ns", "mA", "mmol", "kHz", "MHz",
            "keV", "MeV", "GeV", "kWh", "kPa", "kW", "MW", "mV", "kV", "mL", "m/s", "km/h",
            "m/s^2",
        ] {
            let input = format!("5 {extra}");
            let resolved = help(&input, input.len(), &catalog);
            assert_eq!(resolved.kind, AssistKind::Unit, "{extra}");
            assert_eq!(resolved.token, extra);
            assert_eq!(resolved.description, lowercase_first(&resolved.description));
            assert!(resolved.text.ends_with(" · unit"), "{}", resolved.text);
        }
    }

    #[test]
    fn formatted_inline_help_is_deterministic() {
        let catalog = available_catalog();
        for (input, cursor) in [
            ("mean", 2),
            ("normal(0, 1, x)", 3),
            ("#c", 1),
            ("pi", 0),
            ("5 m", 3),
            ("5 m/s^2", 5),
            ("unit(km/h)", 7),
        ] {
            let first = inline_help(input, cursor, &catalog);
            let second = inline_help(input, cursor, &catalog);
            assert_eq!(first, second, "{input}");
        }
    }
}

#[cfg(test)]
mod pari_gp_tests {
    use super::*;
    use crate::constants::ConstantsCatalog;

    #[test]
    fn pari_gp_unavailable_constants_omit_hash_tokens() {
        let catalog = ConstantsCatalog {
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(crate::cas::pari_gp::constants_unavailable_message().to_string()),
        };
        for token in ["#c", "#speed_of_light", "#hbar", "#k_B", "#N_A"] {
            assert!(
                inline_help(token, token.len(), &catalog).is_none(),
                "PARI/GP inline help must omit {token}"
            );
        }
        assert!(inline_help("pi", 0, &catalog).is_some());
        assert!(inline_help("sqrt", 0, &catalog).is_some());
    }
}

#[cfg(test)]
mod manifest_inline_tests {
    use super::*;
    use crate::cas::load_manifest;
    use crate::constants::{ConstantSource, ConstantsCatalog};

    fn manifest_catalog() -> ConstantsCatalog {
        let manifest = load_manifest(
            r##"schema_version = 2

[backend]
id = "toy_inline"
display_name = "Toy Inline"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_path"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "#c"
title = "Toy speed of light"
description = "Toy physical constant from the manifest."
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light"]
provenance = "Toy manifest constants"

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"##,
        )
        .expect("manifest");
        ConstantsCatalog::manifest_catalog(&manifest)
    }

    #[test]
    fn inline_help_resolves_manifest_constants_and_honors_manifest_raw_prefix() {
        let catalog = manifest_catalog();
        let help = inline_help("#c", 1, &catalog).expect("manifest constant help");
        assert_eq!(help.token, "#c");
        assert_eq!(help.kind, AssistKind::Constant);
        assert!(help.text.contains("299792458"), "{}", help.text);
        assert!(help.text.contains("m s^-1"), "{}", help.text);
        assert!(help
            .provenance
            .as_deref()
            .is_some_and(|p| p.contains("Toy manifest constants")));
        assert_eq!(
            inline_help("#speed_of_light", 5, &catalog).unwrap().token,
            "#c"
        );

        assert!(inline_help_with_prefix("toy: 1+1", 3, &catalog, "toy:").is_none());
        assert!(inline_help_with_prefix("sage: #c", 6, &catalog, "toy:").is_some());
        assert_eq!(
            crate::assist::constant_for_token(&catalog, "#c")
                .unwrap()
                .source,
            ConstantSource::Manifest("Toy Inline".into())
        );
    }
}
