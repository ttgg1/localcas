use super::ParseResult;
use crate::mathlang::ast::*;
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::lexer::{Token, TokenKind};
use crate::mathlang::names::*;

pub(super) fn is_equation_operator(kind: &TokenKind) -> bool {
    matches!(kind, TokenKind::Equals | TokenKind::DoubleEquals)
}

pub(super) fn leftover_diagnostic(token: &Token) -> Diagnostic {
    if matches!(token.kind, TokenKind::Equals) {
        Diagnostic {
            span: token.span,
            message: "unexpected `=`: a leading `name = ...` is an assignment; write a top-level equation with `==` or use solve(...) / ode(...)".to_string(),
            hint: Some("write `lhs == rhs` to auto-solve, `name = value` for an assignment, or solve(equation, variable) / ode(equation, y, x) for equation calls".to_string()),
        }
    } else if matches!(token.kind, TokenKind::Prime) {
        malformed_prime_diagnostic(token.span)
    } else if matches!(token.kind, TokenKind::DoubleEquals) {
        Diagnostic {
            span: token.span,
            message:
                "unexpected `==`: top-level equation shorthand accepts one equation such as `x^2 == 4`"
                    .to_string(),
            hint: Some(
                "write one equation, or use solve(equation, variable) / solve([equations], [variables])".to_string(),
            ),
        }
    } else if matches!(token.kind, TokenKind::Semicolon) {
        unexpected_semicolon_diagnostic(token.span)
    } else {
        Diagnostic {
            span: token.span,
            message: format!("unexpected token `{}`", token.lexeme),
            hint: None,
        }
    }
}

pub(super) fn missing_equation_rhs_diagnostic(
    operator: &Token,
    found: Option<&Token>,
    eof_span: Span,
) -> Diagnostic {
    let hint = "write both sides of the equation, e.g. `x^2 == 4` or `solve(x^2 = 4, x)`";
    match found {
        Some(token) if is_equation_operator(&token.kind) => Diagnostic {
            span: token.span,
            message: format!(
                "unexpected `{}` after `{}` in equation: use one equation operator (`=` or `==`)",
                token.lexeme, operator.lexeme
            ),
            hint: Some(
                "write both sides of one equation such as `x^2 == 4` or `solve(x^2 = 4, x)`"
                    .to_string(),
            ),
        },
        Some(token) => Diagnostic {
            span: token.span,
            message: format!(
                "expected expression after `{}` in equation, found `{}`",
                operator.lexeme, token.lexeme
            ),
            hint: Some(hint.to_string()),
        },
        None => Diagnostic {
            span: eof_span,
            message: format!(
                "expected expression after `{}` in equation, found end of input",
                operator.lexeme
            ),
            hint: Some(hint.to_string()),
        },
    }
}

pub(super) fn extra_equation_operator_diagnostic(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: format!(
            "unexpected `{}` in equation: use a single `=` or `==` operator (do not mix or repeat equation operators)",
            token.lexeme
        ),
        hint: Some(
            "write one equation such as `x^2 == 4`, or use solve(equation, variable) / solve([equations], [variables])"
                .to_string(),
        ),
    }
}

pub(super) fn top_level_equation_leftover_diagnostic(token: &Token) -> Diagnostic {
    if matches!(token.kind, TokenKind::Comma) {
        Diagnostic {
            span: token.span,
            message: "top-level `==` auto-solve accepts one equation; use solve([equations], [variables]) for a system".to_string(),
            hint: Some(
                "write e.g. `solve([x + y == 3, x - y == 1], [x, y])`".to_string(),
            ),
        }
    } else if is_equation_operator(&token.kind) {
        extra_equation_operator_diagnostic(token)
    } else {
        leftover_diagnostic(token)
    }
}

pub(super) fn unexpected_semicolon_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message:
            "unexpected `;`: semicolons separate matrix rows inside `[...]` and delimit the binomial shortcut `(n; k)`"
                .to_string(),
        hint: Some(
            "write matrix rows such as `[1, 2; 3, 4]`, a binomial coefficient such as `(5; 2)`, or use `binom(n, k)`"
                .to_string(),
        ),
    }
}

pub(super) fn nested_matrix_semicolon_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message:
            "semicolons cannot separate rows in `[[...]]`; use `[...]` with `;` rows or commas between nested rows"
                .to_string(),
        hint: Some("write `[1, 2; 3, 4]` or `[[1, 2], [3, 4]]`".to_string()),
    }
}

pub(super) fn binomial_missing_after_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "binomial shortcut `(n; k)` requires an expression after `;`".to_string(),
        hint: Some("write e.g. `(5; 2)` or use `binom(n, k)`".to_string()),
    }
}

pub(super) fn binomial_comma_free_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "binomial shortcut `(n; k)` requires comma-free sides".to_string(),
        hint: Some("remove top-level commas inside `(n; k)` or use `binom(...)`".to_string()),
    }
}

pub(super) fn scalar_argument_diagnostic(
    name: &str,
    index: usize,
    arg: &Expr,
    signature: &str,
) -> Option<Diagnostic> {
    non_scalar_argument_kind(arg).map(|kind| Diagnostic {
        span: arg.span(),
        message: format!(
            "`{name}` expects scalar arguments, but argument {} is {kind}",
            index + 1
        ),
        hint: Some(format!("write `{signature}` with scalar arguments")),
    })
}

pub(super) fn validate_steps_argument(args: &[Expr]) -> ParseResult<()> {
    let Some(arg) = args.first() else {
        return Ok(());
    };
    match arg {
        Expr::Integral { .. } => Ok(()),
        Expr::Call { name, .. } if name == "steps" => Err(Diagnostic {
            span: arg.span(),
            message: "`steps(...)` cannot be nested; pass a single integral argument".to_string(),
            hint: Some("write `steps(int x^2 dx)`".to_string()),
        }),
        _ => Err(Diagnostic {
            span: arg.span(),
            message: "`steps(...)` expects an integral argument, e.g. `steps(int x^2 dx)`"
                .to_string(),
            hint: Some(
                "write `steps(int <integrand> d<var>)` or a definite integral such as `steps(int 0..1 x^2 dx)`"
                    .to_string(),
            ),
        }),
    }
}

pub(super) fn validate_scalar_arguments(
    name: &str,
    args: &[Expr],
    signature: &str,
) -> ParseResult<()> {
    for (index, arg) in args.iter().enumerate() {
        if let Some(diagnostic) = scalar_argument_diagnostic(name, index, arg, signature) {
            return Err(diagnostic);
        }
    }
    Ok(())
}

pub(super) fn is_distribution_function(name: &str) -> bool {
    matches!(
        name,
        "normal"
            | "gaussian"
            | "normal_cdf"
            | "normal_mean"
            | "normal_variance"
            | "normal_stddev"
            | "binomial"
            | "binomial_cdf"
            | "binomial_mean"
            | "binomial_variance"
            | "binomial_stddev"
            | "poisson"
            | "poisson_cdf"
            | "poisson_mean"
            | "poisson_variance"
            | "poisson_stddev"
            | "exponential"
            | "exponential_cdf"
            | "exponential_mean"
            | "exponential_variance"
            | "exponential_stddev"
            | "uniform"
            | "uniform_cdf"
            | "uniform_mean"
            | "uniform_variance"
            | "uniform_stddev"
            | "geometric"
            | "geometric_cdf"
            | "geometric_mean"
            | "geometric_variance"
            | "geometric_stddev"
    )
}

pub(super) fn is_statmech_scalar_function(name: &str) -> bool {
    matches!(
        name,
        "boltzmann" | "fermi_dirac" | "bose_einstein" | "maxwell_boltzmann"
    )
}

pub(super) fn is_scalar_argument_call(name: &str) -> bool {
    is_distribution_function(name)
        || is_statmech_scalar_function(name)
        || matches!(
            name,
            "polar"
                | "rect"
                | "binom"
                | "choose"
                | "factorial"
                | "multinomial"
                | "perm"
                | "arrangements"
                | "falling_factorial"
                | "rising_factorial"
                | "gamma"
        )
}

pub(super) fn validate_partition_arguments(args: &[Expr], signature: &str) -> ParseResult<()> {
    let Some(levels) = args.first() else {
        return Ok(());
    };
    let hint = "write levels as `[energy, degeneracy]` rows, e.g. `partition([[0, 1], [1, 3]], T)`";
    let Expr::Matrix { rows, span } = levels else {
        let found = match levels {
            Expr::Number { .. } | Expr::Ident { .. } => "not a bracket matrix literal",
            _ => non_scalar_argument_kind(levels).unwrap_or("not a bracket matrix literal"),
        };
        return Err(Diagnostic {
            span: levels.span(),
            message: format!(
                "`partition` expects levels as a bracket matrix literal `[[E_i, g_i], ...]`, but argument 1 is {found}"
            ),
            hint: Some(hint.to_string()),
        });
    };
    if rows.is_empty() {
        return Err(Diagnostic {
            span: *span,
            message: "`partition` expects levels to have at least one `[energy, degeneracy]` row"
                .to_string(),
            hint: Some(hint.to_string()),
        });
    }
    for (row_index, row) in rows.iter().enumerate() {
        if row.len() != 2 {
            let row_span = match (row.first(), row.last()) {
                (Some(first), Some(last)) => Span::new(first.span().start, last.span().end),
                _ => *span,
            };
            let word = if row.len() == 1 { "entry" } else { "entries" };
            return Err(Diagnostic {
                span: row_span,
                message: format!(
                    "`partition` expects each levels row `[energy, degeneracy]` to have exactly 2 entries, but row {} has {} {word}",
                    row_index + 1,
                    row.len()
                ),
                hint: Some(
                    "write each row as `[energy, degeneracy]`, e.g. `partition([[0, 1], [1, 3]], T)`"
                        .to_string(),
                ),
            });
        }
    }
    if let Some(temperature) = args.get(1) {
        if let Some(diagnostic) = scalar_argument_diagnostic("partition", 1, temperature, signature)
        {
            return Err(diagnostic);
        }
    }
    Ok(())
}
pub(super) fn differential_var(token: &Token) -> Option<String> {
    let TokenKind::Ident(normalized) = &token.kind else {
        return None;
    };
    let rest = token.lexeme.strip_prefix('d')?;
    let mut chars = rest.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if !(ch.is_ascii_alphabetic() || matches!(ch, 'α'..='ω')) {
        return None;
    }
    normalized.strip_prefix('d').map(str::to_string)
}

pub(super) fn is_differential(token: &Token) -> bool {
    differential_var(token).is_some()
}
#[derive(Clone, Copy)]
pub(super) struct CommandArity {
    pub(super) min: usize,
    pub(super) max: usize,
    pub(super) expected: &'static str,
    pub(super) signature: &'static str,
}

pub(super) fn command_arity(name: &str) -> Option<CommandArity> {
    match name {
        "abs" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "abs(x)",
        }),
        "conjugate" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "conjugate(z)",
        }),
        "conj" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "conj(z)",
        }),
        "real_part" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "real_part(z)",
        }),
        "re" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "re(z)",
        }),
        "imag_part" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "imag_part(z)",
        }),
        "im" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "im(z)",
        }),
        "arg" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "arg(z)",
        }),
        "polar" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "polar(r, theta)",
        }),
        "rect" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "rect(r, theta)",
        }),
        "binom" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "binom(n, k)",
        }),
        "choose" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "choose(n, k)",
        }),
        "factorial" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "factorial(n)",
        }),
        "multinomial" => Some(CommandArity {
            min: 2,
            max: usize::MAX,
            expected: "at least 2 arguments",
            signature: "multinomial(k1, k2, ...)",
        }),
        "perm" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "perm(n, k)",
        }),
        "arrangements" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "arrangements(n, k)",
        }),
        "falling_factorial" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "falling_factorial(n, k)",
        }),
        "rising_factorial" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "rising_factorial(n, k)",
        }),
        "gamma" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "gamma(x)",
        }),
        "dot" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "dot(u, v)",
        }),
        "cross" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "cross(u, v)",
        }),
        "norm" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "norm(u)",
        }),
        "grad" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "grad(f, [x, y, z])",
        }),
        "div" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "div(F, [x, y, z])",
        }),
        "curl" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "curl(F, [x, y, z])",
        }),
        "laplacian" => Some(CommandArity {
            min: 1,
            max: 2,
            expected: "1 or 2 arguments",
            signature: "laplacian(f, [x, y, z])",
        }),
        "det" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "det(M)",
        }),
        "transpose" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "transpose(M)",
        }),
        "inverse" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "inverse(M)",
        }),
        "rank" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "rank(M)",
        }),
        "trace" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "trace(M)",
        }),
        "rref" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "rref(M)",
        }),
        "eigenvalues" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "eigenvalues(M)",
        }),
        "eigenvectors" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "eigenvectors(M)",
        }),
        "charpoly" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "charpoly(M)",
        }),
        "normal" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "normal(mu, sigma, x)",
        }),
        "gaussian" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "gaussian(mu, sigma, x)",
        }),
        "normal_cdf" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "normal_cdf(mu, sigma, x)",
        }),
        "normal_mean" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "normal_mean(mu, sigma)",
        }),
        "normal_variance" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "normal_variance(mu, sigma)",
        }),
        "normal_stddev" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "normal_stddev(mu, sigma)",
        }),
        "binomial" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "binomial(n, p, k)",
        }),
        "binomial_cdf" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "binomial_cdf(n, p, k)",
        }),
        "binomial_mean" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "binomial_mean(n, p)",
        }),
        "binomial_variance" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "binomial_variance(n, p)",
        }),
        "binomial_stddev" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "binomial_stddev(n, p)",
        }),
        "poisson" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "poisson(lambda, k)",
        }),
        "poisson_cdf" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "poisson_cdf(lambda, k)",
        }),
        "poisson_mean" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "poisson_mean(lambda)",
        }),
        "poisson_variance" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "poisson_variance(lambda)",
        }),
        "poisson_stddev" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "poisson_stddev(lambda)",
        }),
        "exponential" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "exponential(lambda, x)",
        }),
        "exponential_cdf" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "exponential_cdf(lambda, x)",
        }),
        "exponential_mean" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "exponential_mean(lambda)",
        }),
        "exponential_variance" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "exponential_variance(lambda)",
        }),
        "exponential_stddev" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "exponential_stddev(lambda)",
        }),
        "uniform" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "uniform(a, b, x)",
        }),
        "uniform_cdf" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "uniform_cdf(a, b, x)",
        }),
        "uniform_mean" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "uniform_mean(a, b)",
        }),
        "uniform_variance" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "uniform_variance(a, b)",
        }),
        "uniform_stddev" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "uniform_stddev(a, b)",
        }),
        "geometric" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "geometric(p, k)",
        }),
        "geometric_cdf" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "geometric_cdf(p, k)",
        }),
        "geometric_mean" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "geometric_mean(p)",
        }),
        "geometric_variance" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "geometric_variance(p)",
        }),
        "geometric_stddev" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "geometric_stddev(p)",
        }),
        "mean" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "mean(v)",
        }),
        "variance" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "variance(v)",
        }),
        "stddev" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "stddev(v)",
        }),
        "boltzmann" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "boltzmann(E, T)",
        }),
        "fermi_dirac" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "fermi_dirac(E, mu, T)",
        }),
        "bose_einstein" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "bose_einstein(E, mu, T)",
        }),
        "maxwell_boltzmann" => Some(CommandArity {
            min: 3,
            max: 3,
            expected: "3 arguments",
            signature: "maxwell_boltzmann(m, T, v)",
        }),
        "partition" => Some(CommandArity {
            min: 2,
            max: 2,
            expected: "2 arguments",
            signature: "partition(levels, T)",
        }),
        "steps" => Some(CommandArity {
            min: 1,
            max: 1,
            expected: "1 argument",
            signature: "steps(int f dx)",
        }),
        _ => None,
    }
}

pub(super) fn arity_hint(name: &str, signature: &str) -> String {
    if name == "binomial" {
        format!(
            "write `{signature}` for the probability mass; for binomial coefficients use `binom(n, k)` or `choose(n, k)`"
        )
    } else {
        format!("write `{signature}`")
    }
}

pub(super) fn arity_diagnostic(
    name: &str,
    arity: CommandArity,
    found: usize,
    span: Span,
) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("`{name}` expects {}, found {found}", arity.expected),
        hint: Some(arity_hint(name, arity.signature)),
    }
}

pub(super) fn imaginary_unit_assignment_diagnostic(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "`{name}` is the imaginary unit and cannot be used as an assignment target"
        ),
        hint: Some(format!(
            "choose another variable name such as `j`, or use raw `sage: var('{name}')` to create a literal symbolic variable named `{name}`"
        )),
    }
}

pub(super) fn imaginary_unit_constant_diagnostic(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("`{name}` is the imaginary unit and cannot be declared as a constant"),
        hint: Some(format!(
            "choose another constant name such as `phi`, or use raw `sage: var('{name}')` to create a literal symbolic variable named `{name}`"
        )),
    }
}

pub(super) fn expression_free_variables(expr: &Expr) -> Vec<(String, Span)> {
    let mut variables = Vec::new();
    collect_free_variables(expr, &mut variables);
    variables.sort_by(|(left, _), (right, _)| left.cmp(right));
    variables
}

pub(super) fn add_free_variable(variables: &mut Vec<(String, Span)>, name: &str, span: Span) {
    if variables.iter().all(|(existing, _)| existing != name) {
        variables.push((name.to_string(), span));
    }
}

pub(super) fn collect_scoped_free_variables(
    expr: &Expr,
    bound: &str,
    variables: &mut Vec<(String, Span)>,
) {
    let mut inner = Vec::new();
    collect_free_variables(expr, &mut inner);
    for (name, span) in inner {
        if name != bound {
            add_free_variable(variables, &name, span);
        }
    }
}

pub(super) fn collect_free_variables(expr: &Expr, variables: &mut Vec<(String, Span)>) {
    match expr {
        Expr::Number { .. } => {}
        Expr::Ident { name, span } => {
            if is_imaginary_unit_name(name) || !is_reserved_constant_name(name) {
                add_free_variable(variables, name, *span);
            }
        }
        Expr::PhysicalConstant { .. } => {}
        Expr::Unary { expr, .. } => collect_free_variables(expr, variables),
        Expr::Binary { lhs, rhs, .. } => {
            collect_free_variables(lhs, variables);
            collect_free_variables(rhs, variables);
        }
        Expr::Call { args, .. } => {
            for arg in args {
                collect_free_variables(arg, variables);
            }
        }
        Expr::Factorial { expr, .. } => collect_free_variables(expr, variables),
        Expr::Equation { lhs, rhs, .. } => {
            collect_free_variables(lhs, variables);
            collect_free_variables(rhs, variables);
        }
        Expr::Integral {
            integrand,
            var,
            lower,
            upper,
            ..
        } => {
            collect_scoped_free_variables(integrand, var, variables);
            if let Some(lower) = lower {
                collect_free_variables(lower, variables);
            }
            if let Some(upper) = upper {
                collect_free_variables(upper, variables);
            }
        }
        Expr::Derivative { var, expr, .. } => {
            collect_scoped_free_variables(expr, var, variables);
        }
        Expr::Limit {
            var, target, expr, ..
        } => {
            collect_free_variables(target, variables);
            collect_scoped_free_variables(expr, var, variables);
        }
        Expr::SumProduct {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            collect_free_variables(lower, variables);
            collect_free_variables(upper, variables);
            collect_scoped_free_variables(expr, var, variables);
        }
        Expr::Plot {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            collect_scoped_free_variables(expr, var, variables);
            if let Some(lower) = lower {
                collect_free_variables(lower, variables);
            }
            if let Some(upper) = upper {
                collect_free_variables(upper, variables);
            }
        }
        Expr::Taylor {
            expr, var, point, ..
        } => {
            if let Some(var) = var {
                collect_scoped_free_variables(expr, var, variables);
            } else {
                collect_free_variables(expr, variables);
            }
            if let Some(point) = point {
                collect_free_variables(point, variables);
            }
        }
        Expr::NInt {
            expr,
            var,
            lower,
            upper,
            ..
        }
        | Expr::FindRoot {
            expr,
            var,
            lower,
            upper,
            ..
        } => {
            collect_scoped_free_variables(expr, var, variables);
            collect_free_variables(lower, variables);
            collect_free_variables(upper, variables);
        }
        Expr::NSolve {
            equation,
            var,
            guess,
            ..
        } => {
            collect_scoped_free_variables(equation, var, variables);
            collect_free_variables(guess, variables);
        }
        Expr::Vector { items, .. } => {
            for item in items {
                collect_free_variables(item, variables);
            }
        }
        Expr::Matrix { rows, .. } => {
            for row in rows {
                for entry in row {
                    collect_free_variables(entry, variables);
                }
            }
        }
        Expr::EquationList { equations, .. } => {
            for equation in equations {
                collect_free_variables(equation, variables);
            }
        }
        Expr::Prime {
            name, arg, span, ..
        } => {
            if is_imaginary_unit_name(name) || !is_reserved_constant_name(name) {
                add_free_variable(variables, name, *span);
            }
            if let Some(arg) = arg {
                collect_free_variables(arg, variables);
            }
        }
        Expr::Ode {
            equation,
            dependent,
            independent,
            initial_conditions,
            ..
        } => {
            let mut inner = Vec::new();
            collect_free_variables(equation, &mut inner);
            for (name, span) in inner {
                if name != *dependent && name != *independent {
                    add_free_variable(variables, &name, span);
                }
            }
            for ic in initial_conditions {
                let mut ic_vars = Vec::new();
                collect_free_variables(&ic.point, &mut ic_vars);
                collect_free_variables(&ic.value, &mut ic_vars);
                for (name, span) in ic_vars {
                    if name != *dependent && name != *independent {
                        add_free_variable(variables, &name, span);
                    }
                }
            }
        }
        Expr::Pde {
            equation,
            dependent,
            independent,
            ..
        } => {
            let mut inner = Vec::new();
            collect_free_variables(equation, &mut inner);
            for (name, span) in inner {
                let is_dependent = name == *dependent
                    || split_pde_suffix_identifier(&name)
                        .is_some_and(|(base, _)| base == dependent);
                if !is_dependent && !independent.contains(&name) {
                    add_free_variable(variables, &name, span);
                }
            }
        }
        Expr::Transform {
            expr,
            source,
            target,
            span,
            ..
        } => {
            collect_scoped_free_variables(expr, source, variables);
            add_free_variable(variables, target, *span);
        }
        Expr::Quantity { value, .. } => collect_free_variables(value, variables),
        Expr::UnitQuantity { .. } => {}
        Expr::Conversion { expr, .. } => collect_free_variables(expr, variables),
    }
}

pub(super) fn reserved_binding_diagnostic(
    name: &str,
    span: Span,
    role: &str,
) -> Option<Diagnostic> {
    if is_imaginary_unit_name(name) {
        return Some(imaginary_unit_binding_diagnostic(name, span, role));
    }
    if is_reserved_constant_name(name) {
        let hint = if name.starts_with("__") {
            "names starting with `__` are reserved for internal use; choose another variable name, e.g. `x`"
        } else {
            "choose another variable name, e.g. `x`"
        };
        return Some(Diagnostic {
            span,
            message: format!(
                "`{name}` is a built-in or reserved name and cannot be used as {role}"
            ),
            hint: Some(hint.to_string()),
        });
    }
    None
}

pub(super) fn physical_constant_binding_diagnostic(
    label: &str,
    span: Span,
    role: &str,
) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("physical constant expression `{label}` cannot be used as {role}"),
        hint: Some(format!(
            "write a plain variable name or choose another variable for {role}"
        )),
    }
}

pub(super) fn validate_solve_variable(arg: &Expr) -> ParseResult<()> {
    match arg {
        Expr::Ident { name, span } => {
            if let Some(diagnostic) = reserved_binding_diagnostic(name, *span, "a solve variable") {
                Err(diagnostic)
            } else {
                Ok(())
            }
        }
        Expr::PhysicalConstant { name, span } => Err(physical_constant_binding_diagnostic(
            &format!("#{name}"),
            *span,
            "a solve variable",
        )),
        Expr::Vector { items, .. } => {
            for item in items {
                validate_solve_variable(item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(super) fn imaginary_unit_binding_diagnostic(name: &str, span: Span, role: &str) -> Diagnostic {
    Diagnostic {
        span,
        message: format!("`{name}` is the imaginary unit and cannot be used as {role}"),
        hint: Some(format!(
            "choose another variable name such as `j`, or use raw `sage: var('{name}')` to create a literal symbolic variable named `{name}`"
        )),
    }
}

pub(super) fn cross_misuse(token: &Token) -> Diagnostic {
    Diagnostic {
        span: token.span,
        message: "the cross-product shortcut requires a vector literal on both sides; use `*` for scalar multiplication or `cross(u, v)` for vector variables".to_string(),
        hint: Some("write `[1, 2, 3] x [4, 5, 6]` for a cross product".to_string()),
    }
}

pub(super) fn vector_scalar_arithmetic(
    op: BinaryOp,
    span: Span,
    lhs_is_vector: bool,
) -> Diagnostic {
    let message = match op {
        BinaryOp::Add => "cannot add a vector and a scalar".to_string(),
        BinaryOp::Sub if lhs_is_vector => "cannot subtract a scalar from a vector".to_string(),
        BinaryOp::Sub => "cannot subtract a vector from a scalar".to_string(),
        _ => unreachable!("only addition and subtraction reach this diagnostic"),
    };
    Diagnostic {
        span,
        message,
        hint: Some(
            "write a vector on both sides, e.g. `[1, 2, 3] + [4, 5, 6]`, or use `*` for scalar multiplication"
                .to_string(),
        ),
    }
}

pub(super) fn is_matrix_shaped(expr: &Expr) -> bool {
    match expr {
        Expr::Matrix { .. } => true,
        Expr::Unary { expr, .. } => is_matrix_shaped(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => is_matrix_shaped(lhs) || is_matrix_shaped(rhs),
            BinaryOp::Mul | BinaryOp::ImplicitMul => {
                (is_matrix_shaped(lhs) && !is_vector_valued(rhs))
                    || (is_matrix_shaped(rhs) && !is_vector_valued(lhs))
            }
            BinaryOp::Div => is_matrix_shaped(lhs) && !is_vector_valued(rhs),
            BinaryOp::Pow => is_matrix_shaped(lhs),
            BinaryOp::Cross => false,
        },
        Expr::Call { name, .. } => {
            matches!(name.as_str(), "matrix" | "transpose" | "inverse" | "rref")
        }
        Expr::Quantity { value, .. } => is_matrix_shaped(value),
        Expr::Conversion { expr, .. } => is_matrix_shaped(expr),
        Expr::UnitQuantity { .. } => false,
        _ => false,
    }
}

pub(super) fn is_opaque_operand(expr: &Expr) -> bool {
    match expr {
        Expr::Ident { .. } => true,
        Expr::Unary { expr, .. } => is_opaque_operand(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Cross => false,
            _ => is_opaque_operand(lhs) || is_opaque_operand(rhs),
        },
        Expr::Conversion { expr, .. } => is_opaque_operand(expr),
        _ => false,
    }
}

pub(super) fn is_vector_valued(expr: &Expr) -> bool {
    match expr {
        Expr::Vector { .. } => true,
        Expr::Unary { expr, .. } => is_vector_valued(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Cross => true,
            BinaryOp::Add | BinaryOp::Sub => is_vector_valued(lhs) && is_vector_valued(rhs),
            BinaryOp::Mul | BinaryOp::ImplicitMul => is_vector_valued(lhs) != is_vector_valued(rhs),
            BinaryOp::Div => is_vector_valued(lhs) && !is_vector_valued(rhs),
            BinaryOp::Pow => false,
        },
        Expr::Call { name, .. } => matches!(name.as_str(), "cross" | "grad" | "curl"),
        Expr::Quantity { value, .. } => is_vector_valued(value),
        Expr::Conversion { expr, .. } => is_vector_valued(expr),
        Expr::UnitQuantity { .. } => false,
        _ => false,
    }
}

pub(super) fn non_scalar_argument_kind(expr: &Expr) -> Option<&'static str> {
    if matches!(expr, Expr::Vector { .. }) || is_vector_valued(expr) {
        Some("a vector")
    } else if matches!(expr, Expr::Matrix { .. }) || is_matrix_shaped(expr) {
        Some("a matrix")
    } else if matches!(expr, Expr::Equation { .. } | Expr::EquationList { .. }) {
        Some("an equation")
    } else {
        None
    }
}

pub(super) fn factorial_operand_diagnostic(expr: &Expr, span: Span) -> Option<Diagnostic> {
    non_scalar_argument_kind(expr).map(|kind| Diagnostic {
        span,
        message: format!("factorial expects a scalar expression, but the operand is {kind}"),
        hint: Some("apply `!` to a scalar expression such as `5!` or `n!`".to_string()),
    })
}

pub(super) fn set_span(expr: &mut Expr, span: Span) {
    match expr {
        Expr::Number { span: s, .. }
        | Expr::Ident { span: s, .. }
        | Expr::PhysicalConstant { span: s, .. }
        | Expr::Unary { span: s, .. }
        | Expr::Binary { span: s, .. }
        | Expr::Call { span: s, .. }
        | Expr::Factorial { span: s, .. }
        | Expr::Equation { span: s, .. }
        | Expr::Integral { span: s, .. }
        | Expr::Derivative { span: s, .. }
        | Expr::Limit { span: s, .. }
        | Expr::SumProduct { span: s, .. }
        | Expr::Plot { span: s, .. }
        | Expr::Taylor { span: s, .. }
        | Expr::NInt { span: s, .. }
        | Expr::FindRoot { span: s, .. }
        | Expr::NSolve { span: s, .. }
        | Expr::Vector { span: s, .. }
        | Expr::Matrix { span: s, .. }
        | Expr::EquationList { span: s, .. }
        | Expr::Prime { span: s, .. }
        | Expr::Ode { span: s, .. }
        | Expr::Pde { span: s, .. }
        | Expr::Transform { span: s, .. }
        | Expr::Quantity { span: s, .. }
        | Expr::UnitQuantity { span: s, .. }
        | Expr::Conversion { span: s, .. } => *s = span,
    }
}
pub(super) fn malformed_prime_diagnostic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "malformed prime: `'` must follow a variable name, e.g. `y'`".to_string(),
        hint: Some("write a derivative such as `y'` or `y''`".to_string()),
    }
}
