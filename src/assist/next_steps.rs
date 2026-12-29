//! Pure next-step action derivation from parsed input ASTs.

use crate::assist::units::{expr_dimension, unit_picker_rows};
use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::names::is_imaginary_unit_name;
use crate::mathlang::units::UnitDimension;
use crate::mathlang::{compile, expression_free_variables, parse};

/// Dimensions of a matrix expression with known shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixShape {
    pub rows: usize,
    pub cols: usize,
}

/// Semantic kind of a derived next-step action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStepKind {
    Plot,
    Differentiate,
    Integrate,
    SolveZero,
    Det,
    Inverse,
    Eigenvalues,
    Transpose,
}

/// One action offered for a successful result card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextStepAction {
    Submit {
        kind: NextStepKind,
        label: &'static str,
        input: String,
    },
    Convert {
        source: String,
        dimension: UnitDimension,
    },
}

impl NextStepAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Submit { label, .. } => label,
            Self::Convert { .. } => "Convert to…",
        }
    }

    pub fn tooltip(&self) -> String {
        match self {
            Self::Submit { label, input, .. } => format!("{label}: {input}"),
            Self::Convert { source, .. } => {
                format!("Convert {source} to a compatible unit")
            }
        }
    }
}

/// Derive ordered next-step actions for a successful input value.
///
/// Only expression inputs and assignment right-hand sides produce actions;
/// raw Sage, constant declarations, and parse failures produce none.
pub fn next_step_actions(input: &str) -> Vec<NextStepAction> {
    let Ok(calculation) = parse(input) else {
        return Vec::new();
    };
    let expr = match &calculation {
        Calculation::Expression(expr) => expr,
        Calculation::Assignment { value, .. } => value,
        Calculation::ConstantDeclaration { .. } | Calculation::RawSage { .. } => {
            return Vec::new();
        }
    };
    let Some(source) = source_slice(input, expr.span()) else {
        return Vec::new();
    };

    if let Some(shape) = matrix_shape(expr) {
        return matrix_actions(source, shape);
    }
    if contains_unit_node(expr) {
        return quantity_actions(input, expr);
    }
    scalar_actions(input, expr, source)
}

/// Extract the source expression and single free variable for the Inspect
/// view from an input expression or assignment right-hand side. Returns
/// `None` for non-scalar values, control forms, units, physical constants, or
/// inputs that do not have exactly one free variable.
pub fn inspect_function_target(input: &str) -> Option<(String, String)> {
    let calculation = parse(input).ok()?;
    let expr = match &calculation {
        Calculation::Expression(expr) => expr,
        Calculation::Assignment { value, .. } => value,
        Calculation::ConstantDeclaration { .. } | Calculation::RawSage { .. } => return None,
    };
    if matrix_shape(expr).is_some() || !is_scalar_candidate(expr) {
        return None;
    }
    let contains_control_form = walk_expr(expr, &mut |node| {
        matches!(
            node,
            Expr::Integral { .. }
                | Expr::Derivative { .. }
                | Expr::Limit { .. }
                | Expr::SumProduct { .. }
                | Expr::Taylor { .. }
                | Expr::NInt { .. }
                | Expr::FindRoot { .. }
                | Expr::NSolve { .. }
        )
    });
    if contains_control_form {
        return None;
    }
    let mut variables: Vec<_> = expression_free_variables(expr)
        .into_iter()
        .filter(|(name, _)| !is_imaginary_unit_name(name))
        .collect();
    if variables.len() != 1 {
        return None;
    }
    let source = source_slice(input, expr.span())?;
    Some((source.to_string(), variables.remove(0).0))
}

/// Build the input for converting `source` to `unit_id`.
pub fn conversion_input(source: &str, unit_id: &str) -> String {
    format!("{source} to {unit_id}")
}

/// Infer the shape of a matrix-valued expression, or `None` when unknown.
pub fn matrix_shape(expr: &Expr) -> Option<MatrixShape> {
    match operand_shape(expr) {
        OperandShape::Matrix(shape) => Some(shape),
        OperandShape::Scalar | OperandShape::Unknown => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OperandShape {
    Scalar,
    Matrix(MatrixShape),
    Unknown,
}

fn operand_shape(expr: &Expr) -> OperandShape {
    match expr {
        Expr::Number { .. } | Expr::Ident { .. } | Expr::PhysicalConstant { .. } => {
            OperandShape::Scalar
        }
        Expr::Unary { expr, .. } => operand_shape(expr),
        Expr::Binary { op, lhs, rhs, .. } => {
            let left = operand_shape(lhs);
            let right = operand_shape(rhs);
            match op {
                BinaryOp::Add | BinaryOp::Sub => match (left, right) {
                    (OperandShape::Matrix(lhs), OperandShape::Matrix(rhs)) if lhs == rhs => {
                        OperandShape::Matrix(lhs)
                    }
                    (OperandShape::Scalar, OperandShape::Scalar) => OperandShape::Scalar,
                    _ => OperandShape::Unknown,
                },
                BinaryOp::Mul | BinaryOp::ImplicitMul => match (left, right) {
                    (OperandShape::Matrix(shape), OperandShape::Scalar)
                    | (OperandShape::Scalar, OperandShape::Matrix(shape)) => {
                        OperandShape::Matrix(shape)
                    }
                    (OperandShape::Matrix(lhs), OperandShape::Matrix(rhs))
                        if lhs.cols == rhs.rows =>
                    {
                        OperandShape::Matrix(MatrixShape {
                            rows: lhs.rows,
                            cols: rhs.cols,
                        })
                    }
                    (OperandShape::Scalar, OperandShape::Scalar) => OperandShape::Scalar,
                    _ => OperandShape::Unknown,
                },
                BinaryOp::Div => match (left, right) {
                    (OperandShape::Matrix(shape), OperandShape::Scalar) => {
                        OperandShape::Matrix(shape)
                    }
                    (OperandShape::Scalar, OperandShape::Scalar) => OperandShape::Scalar,
                    _ => OperandShape::Unknown,
                },
                BinaryOp::Pow => match (left, right) {
                    (OperandShape::Scalar, OperandShape::Scalar) => OperandShape::Scalar,
                    _ => OperandShape::Unknown,
                },
                BinaryOp::Cross => OperandShape::Unknown,
            }
        }
        Expr::Call { name, args, .. } => match name.as_str() {
            "transpose" if args.len() == 1 => match operand_shape(&args[0]) {
                OperandShape::Matrix(shape) => OperandShape::Matrix(MatrixShape {
                    rows: shape.cols,
                    cols: shape.rows,
                }),
                _ => OperandShape::Unknown,
            },
            "inverse" if args.len() == 1 => match operand_shape(&args[0]) {
                OperandShape::Matrix(shape) if shape.rows == shape.cols => {
                    OperandShape::Matrix(shape)
                }
                _ => OperandShape::Unknown,
            },
            "rref" if args.len() == 1 => match operand_shape(&args[0]) {
                OperandShape::Matrix(shape) => OperandShape::Matrix(shape),
                _ => OperandShape::Unknown,
            },
            _ => {
                if args
                    .iter()
                    .all(|arg| operand_shape(arg) == OperandShape::Scalar)
                {
                    OperandShape::Scalar
                } else {
                    OperandShape::Unknown
                }
            }
        },
        Expr::Factorial { expr, .. } => match operand_shape(expr) {
            OperandShape::Scalar => OperandShape::Scalar,
            _ => OperandShape::Unknown,
        },
        Expr::Matrix { rows, .. } => {
            let Some(first_row) = rows.first() else {
                return OperandShape::Unknown;
            };
            let cols = first_row.len();
            if cols == 0
                || rows.iter().any(|row| {
                    row.len() != cols
                        || row
                            .iter()
                            .any(|entry| operand_shape(entry) != OperandShape::Scalar)
                })
            {
                OperandShape::Unknown
            } else {
                OperandShape::Matrix(MatrixShape {
                    rows: rows.len(),
                    cols,
                })
            }
        }
        Expr::Quantity { .. }
        | Expr::UnitQuantity { .. }
        | Expr::Conversion { .. }
        | Expr::Vector { .. }
        | Expr::Equation { .. }
        | Expr::Integral { .. }
        | Expr::Derivative { .. }
        | Expr::Limit { .. }
        | Expr::SumProduct { .. }
        | Expr::Plot { .. }
        | Expr::Taylor { .. }
        | Expr::NInt { .. }
        | Expr::FindRoot { .. }
        | Expr::NSolve { .. }
        | Expr::EquationList { .. }
        | Expr::Prime { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. }
        | Expr::Transform { .. } => OperandShape::Unknown,
    }
}

fn matrix_actions(source: &str, shape: MatrixShape) -> Vec<NextStepAction> {
    let specs: &[(NextStepKind, &'static str)] = if shape.rows == shape.cols {
        &[
            (NextStepKind::Det, "det"),
            (NextStepKind::Inverse, "inverse"),
            (NextStepKind::Eigenvalues, "eigenvalues"),
            (NextStepKind::Transpose, "transpose"),
        ]
    } else {
        &[(NextStepKind::Transpose, "transpose")]
    };
    specs
        .iter()
        .filter_map(|&(kind, label)| {
            let input = format!("{label}({source})");
            compile(&input).ok()?;
            Some(NextStepAction::Submit { kind, label, input })
        })
        .collect()
}

fn quantity_actions(input: &str, expr: &Expr) -> Vec<NextStepAction> {
    let Some(dimension) = expr_dimension(expr) else {
        return Vec::new();
    };
    if unit_picker_rows("", Some(dimension)).is_empty() {
        return Vec::new();
    }
    let source = match expr {
        Expr::Conversion { expr: inner, .. } => source_slice(input, inner.span()),
        _ => source_slice(input, expr.span()),
    };
    let Some(source) = source else {
        return Vec::new();
    };
    vec![NextStepAction::Convert {
        source: source.to_string(),
        dimension,
    }]
}

fn scalar_actions(input: &str, expr: &Expr, source: &str) -> Vec<NextStepAction> {
    if !is_scalar_candidate(expr) {
        return Vec::new();
    }
    let mut variables: Vec<_> = expression_free_variables(expr)
        .into_iter()
        .filter(|(name, _)| !is_imaginary_unit_name(name))
        .collect();
    if variables.len() != 1 {
        return Vec::new();
    }
    let (_, variable_span) = variables.remove(0);
    let Some(variable) = source_slice(input, variable_span) else {
        return Vec::new();
    };

    let mut actions = Vec::new();
    let mut push_submit = |kind: NextStepKind, label: &'static str, candidate: String| {
        if compile(&candidate).is_ok() {
            actions.push(NextStepAction::Submit {
                kind,
                label,
                input: candidate,
            });
        }
    };

    push_submit(
        NextStepKind::Plot,
        "Plot",
        format!("plot({source}, {variable}=-5..5)"),
    );
    if is_single_char_differential_var(variable) {
        push_submit(
            NextStepKind::Differentiate,
            "Differentiate",
            format!("d/d{variable} ({source})"),
        );
        push_submit(
            NextStepKind::Integrate,
            "Integrate",
            format!("int ({source}) d{variable}"),
        );
    }
    push_submit(
        NextStepKind::SolveZero,
        "Solve = 0",
        format!("{source} == 0"),
    );
    actions
}

fn is_single_char_differential_var(variable: &str) -> bool {
    let mut chars = variable.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => ch.is_ascii_alphabetic() || matches!(ch, 'α'..='ω'),
        _ => false,
    }
}

fn is_scalar_candidate(expr: &Expr) -> bool {
    if contains_unit_node(expr) || contains_physical_constant(expr) {
        return false;
    }
    !walk_expr(expr, &mut |node| match node {
        Expr::Matrix { .. }
        | Expr::Vector { .. }
        | Expr::Equation { .. }
        | Expr::EquationList { .. }
        | Expr::Plot { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. }
        | Expr::Transform { .. }
        | Expr::Prime { .. } => true,
        Expr::Call { name, .. } => matches!(
            name.as_str(),
            "solve"
                | "steps"
                | "eigenvalues"
                | "eigenvectors"
                | "det"
                | "inverse"
                | "transpose"
                | "rref"
                | "rank"
                | "trace"
                | "charpoly"
                | "plot"
                | "ode"
                | "pde"
                | "laplace"
                | "inverse_laplace"
                | "fourier"
                | "inverse_fourier"
        ),
        _ => false,
    })
}

fn contains_unit_node(expr: &Expr) -> bool {
    walk_expr(expr, &mut |node| {
        matches!(
            node,
            Expr::Quantity { .. } | Expr::UnitQuantity { .. } | Expr::Conversion { .. }
        )
    })
}

fn contains_physical_constant(expr: &Expr) -> bool {
    walk_expr(expr, &mut |node| {
        matches!(node, Expr::PhysicalConstant { .. })
    })
}

fn walk_expr(expr: &Expr, visit: &mut impl FnMut(&Expr) -> bool) -> bool {
    if visit(expr) {
        return true;
    }
    match expr {
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::UnitQuantity { .. } => false,
        Expr::Unary { expr, .. }
        | Expr::Factorial { expr, .. }
        | Expr::Derivative { expr, .. }
        | Expr::Quantity { value: expr, .. }
        | Expr::Conversion { expr, .. }
        | Expr::Transform { expr, .. } => walk_expr(expr, visit),
        Expr::Binary { lhs, rhs, .. } | Expr::Equation { lhs, rhs, .. } => {
            walk_expr(lhs, visit) || walk_expr(rhs, visit)
        }
        Expr::Call { args, .. } => args.iter().any(|arg| walk_expr(arg, visit)),
        Expr::Integral {
            integrand,
            lower,
            upper,
            ..
        } => {
            walk_expr(integrand, visit)
                || walk_opt_expr(lower, visit)
                || walk_opt_expr(upper, visit)
        }
        Expr::Limit { target, expr, .. } => walk_expr(target, visit) || walk_expr(expr, visit),
        Expr::SumProduct {
            expr, lower, upper, ..
        } => walk_expr(expr, visit) || walk_expr(lower, visit) || walk_expr(upper, visit),
        Expr::Plot {
            expr, lower, upper, ..
        } => walk_expr(expr, visit) || walk_opt_expr(lower, visit) || walk_opt_expr(upper, visit),
        Expr::Taylor { expr, point, .. } => walk_expr(expr, visit) || walk_opt_expr(point, visit),
        Expr::NInt {
            expr, lower, upper, ..
        }
        | Expr::FindRoot {
            expr, lower, upper, ..
        } => walk_expr(expr, visit) || walk_expr(lower, visit) || walk_expr(upper, visit),
        Expr::NSolve {
            equation, guess, ..
        } => walk_expr(equation, visit) || walk_expr(guess, visit),
        Expr::Vector { items, .. } => items.iter().any(|item| walk_expr(item, visit)),
        Expr::Matrix { rows, .. } => rows
            .iter()
            .any(|row| row.iter().any(|entry| walk_expr(entry, visit))),
        Expr::EquationList { equations, .. } => {
            equations.iter().any(|equation| walk_expr(equation, visit))
        }
        Expr::Prime { arg, .. } => walk_opt_expr(arg, visit),
        Expr::Ode {
            equation,
            initial_conditions,
            ..
        } => {
            walk_expr(equation, visit)
                || initial_conditions.iter().any(|condition| {
                    walk_expr(&condition.point, visit) || walk_expr(&condition.value, visit)
                })
        }
        Expr::Pde { equation, .. } => walk_expr(equation, visit),
    }
}

fn walk_opt_expr(expr: &Option<Box<Expr>>, visit: &mut impl FnMut(&Expr) -> bool) -> bool {
    expr.as_deref().is_some_and(|expr| walk_expr(expr, visit))
}

fn source_slice(source: &str, span: Span) -> Option<&str> {
    if span.start > span.end
        || span.end > source.len()
        || !source.is_char_boundary(span.start)
        || !source.is_char_boundary(span.end)
    {
        return None;
    }
    let slice = source.get(span.start..span.end)?.trim();
    (!slice.is_empty()).then_some(slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assist::units::unit_picker_rows;
    use crate::mathlang::ast::{Calculation, Expr};
    use crate::mathlang::compile;

    fn parsed_expr(input: &str) -> Expr {
        match parse(input).unwrap_or_else(|errors| panic!("{input}: {errors:?}")) {
            Calculation::Expression(expr) => expr,
            Calculation::Assignment { value, .. } => value,
            other => panic!("{input}: expected expression, got {other:?}"),
        }
    }

    fn submits(actions: &[NextStepAction]) -> Vec<(&'static str, String)> {
        actions
            .iter()
            .filter_map(|action| match action {
                NextStepAction::Submit { label, input, .. } => Some((*label, input.clone())),
                NextStepAction::Convert { .. } => None,
            })
            .collect()
    }

    fn expected(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        pairs
            .iter()
            .map(|(label, input)| (*label, (*input).to_string()))
            .collect()
    }

    fn submit_details(actions: &[NextStepAction]) -> Vec<(NextStepKind, &'static str, String)> {
        actions
            .iter()
            .filter_map(|action| match action {
                NextStepAction::Submit { kind, label, input } => {
                    Some((*kind, *label, input.clone()))
                }
                NextStepAction::Convert { .. } => None,
            })
            .collect()
    }

    fn assert_all_compile(actions: &[NextStepAction]) {
        for action in actions {
            match action {
                NextStepAction::Submit { input, .. } => {
                    if let Err(errors) = compile(input) {
                        panic!("generated input `{input}` must compile: {errors:?}");
                    }
                }
                NextStepAction::Convert { source, .. } => {
                    assert!(!source.is_empty());
                }
            }
        }
    }

    #[test]
    fn scalar_actions_have_exact_order_labels_and_derived_inputs() {
        let actions = next_step_actions("x^2 - 1");
        assert_eq!(
            submit_details(&actions),
            vec![
                (
                    NextStepKind::Plot,
                    "Plot",
                    "plot(x^2 - 1, x=-5..5)".to_string()
                ),
                (
                    NextStepKind::Differentiate,
                    "Differentiate",
                    "d/dx (x^2 - 1)".to_string()
                ),
                (
                    NextStepKind::Integrate,
                    "Integrate",
                    "int (x^2 - 1) dx".to_string()
                ),
                (
                    NextStepKind::SolveZero,
                    "Solve = 0",
                    "x^2 - 1 == 0".to_string()
                ),
            ]
        );
        for action in &actions {
            assert!(!action.label().is_empty());
            assert!(action.tooltip().contains(&action_input(action)));
        }
        assert_all_compile(&actions);
    }

    fn action_input(action: &NextStepAction) -> String {
        match action {
            NextStepAction::Submit { input, .. } => input.clone(),
            NextStepAction::Convert { source, .. } => source.clone(),
        }
    }

    #[test]
    fn plot_uses_explicit_derived_variable_not_default_x() {
        let actions = next_step_actions("t^2");
        assert_eq!(
            submits(&actions),
            expected(&[
                ("Plot", "plot(t^2, t=-5..5)"),
                ("Differentiate", "d/dt (t^2)"),
                ("Integrate", "int (t^2) dt"),
                ("Solve = 0", "t^2 == 0"),
            ])
        );
        assert_all_compile(&actions);
    }

    #[test]
    fn greek_and_multi_char_variables_preserve_source_lexemes_and_guards() {
        let greek = next_step_actions("θ^2 - 1");
        assert_eq!(
            submits(&greek),
            expected(&[
                ("Plot", "plot(θ^2 - 1, θ=-5..5)"),
                ("Differentiate", "d/dθ (θ^2 - 1)"),
                ("Integrate", "int (θ^2 - 1) dθ"),
                ("Solve = 0", "θ^2 - 1 == 0"),
            ])
        );
        assert_all_compile(&greek);

        let multi = next_step_actions("theta^2 - 1");
        assert_eq!(
            submits(&multi),
            expected(&[
                ("Plot", "plot(theta^2 - 1, theta=-5..5)"),
                ("Solve = 0", "theta^2 - 1 == 0"),
            ]),
            "derivative/integral require the parser's single-character differential rule"
        );
        assert_all_compile(&multi);

        let mixed = next_step_actions("alpha*x + beta");
        assert_eq!(mixed, Vec::new(), "two free variables have no actions");
    }

    #[test]
    fn imaginary_unit_is_not_a_free_variable() {
        assert_eq!(
            submits(&next_step_actions("i*x")),
            expected(&[
                ("Plot", "plot(i*x, x=-5..5)"),
                ("Differentiate", "d/dx (i*x)"),
                ("Integrate", "int (i*x) dx"),
                ("Solve = 0", "i*x == 0"),
            ])
        );
        assert!(
            next_step_actions("i").is_empty(),
            "imaginary unit alone is not a variable"
        );
        assert!(next_step_actions("I").is_empty());
        assert!(next_step_actions("i*x + y").is_empty());
    }

    #[test]
    fn scalar_guards_reject_multi_variable_units_constants_and_control_forms() {
        for input in [
            "x + y",
            "x*y",
            "5",
            "sin(2)",
            "#c",
            "#c * x",
            "5 m + 2 s",
            "x m",
            "phi * unit(m)",
            "5 m",
            "5 m to s",
            "solve(x^2 - 1 = 0, x)",
            "solve([x+y=3, x-y=1], [x,y])",
            "steps(int x^2 dx)",
            "eigenvalues([1,2;3,4])",
            "eigenvectors([1,2;3,4])",
            "[1,2,3]",
            "[x, y]",
            "x == 1",
            "x^2 - 1 == 0",
            "plot(sin(x))",
            "plot(sin(x), x=-5..5)",
            "ode(y' = k*y, y, x)",
            "y' == k*y",
            "u_t + c*u_x == 0",
            "laplace(exp(-a*t), t, s)",
            "fourier(exp(-x^2), x, k)",
        ] {
            let actions = next_step_actions(input);
            assert!(
                actions
                    .iter()
                    .all(|action| !matches!(action, NextStepAction::Submit { .. })),
                "`{input}` must not offer scalar actions: {actions:?}"
            );
        }
    }

    #[test]
    fn matrix_actions_square_and_non_square_and_assignment_rhs() {
        for input in [
            "[1,2;3,4]",
            "[[1,2],[3,4]]",
            "2*[1,2;3,4]",
            "transpose([1,2;3,4])",
            "M = [1,2;3,4]",
            "M = [[1,2],[3,4]]",
        ] {
            let actions = next_step_actions(input);
            let src = match input {
                "M = [1,2;3,4]" => "[1,2;3,4]",
                "M = [[1,2],[3,4]]" => "[[1,2],[3,4]]",
                other => other,
            };
            assert_eq!(
                submits(&actions),
                vec![
                    ("det", format!("det({src})")),
                    ("inverse", format!("inverse({src})")),
                    ("eigenvalues", format!("eigenvalues({src})")),
                    ("transpose", format!("transpose({src})")),
                ],
                "{input}"
            );
            assert_eq!(
                actions
                    .iter()
                    .map(|action| action.label())
                    .collect::<Vec<_>>(),
                vec!["det", "inverse", "eigenvalues", "transpose"]
            );
            assert_all_compile(&actions);
        }

        for input in ["[1;2;3]", "[1,2;3,4;5,6]", "[1,2;3,4] * [1,2,3;4,5,6]"] {
            let actions = next_step_actions(input);
            assert_eq!(
                submits(&actions),
                vec![("transpose", format!("transpose({input})"))],
                "{input}"
            );
            assert_all_compile(&actions);
        }
    }

    #[test]
    fn matrix_guards_and_mismatched_products_have_no_actions() {
        for input in [
            "[1,2,3;4,5,6] * [1,2;3,4]",
            "[1,2;3,4] + [1,2,3;4,5,6]",
            "[1,2;3,4] * [1,2,3]",
            "[1,2;3,4] / [1,2;3,4]",
            "transpose([1,2,3])",
            "inverse([1,2,3;4,5,6])",
            "det([1,2;3,4])",
            "[[1 m, 2 m], [3 m, 4 m]]",
            "M = [1;2;3] * [1,2,3;4,5,6]",
        ] {
            assert!(
                next_step_actions(input).is_empty(),
                "`{input}` must have no actions: {:?}",
                next_step_actions(input)
            );
        }
    }

    #[test]
    fn matrix_shape_propagation() {
        let shape = |input| matrix_shape(&parsed_expr(input));
        let sq = MatrixShape { rows: 2, cols: 2 };
        assert_eq!(shape("[1,2;3,4]"), Some(sq));
        assert_eq!(shape("[[1,2],[3,4]]"), Some(sq));
        assert_eq!(shape("[1;2;3]"), Some(MatrixShape { rows: 3, cols: 1 }));
        assert_eq!(shape("-[1,2;3,4]"), Some(sq));
        assert_eq!(
            shape("[1,2;3,4] + [[5,6],[7,8]]"),
            Some(sq),
            "equal matrix add"
        );
        assert_eq!(
            shape("[[1,2],[3,4]] - [[5,6],[7,8]]"),
            Some(sq),
            "equal matrix sub"
        );
        assert_eq!(shape("2*[1,2;3,4]"), Some(sq));
        assert_eq!(shape("[1,2;3,4]*2"), Some(sq));
        assert_eq!(
            shape("[1,2;3,4] * [1,2,3;4,5,6]"),
            Some(MatrixShape { rows: 2, cols: 3 })
        );
        assert_eq!(shape("[1,2;3,4] / 2"), Some(sq));
        assert_eq!(
            shape("transpose([1,2,3;4,5,6])"),
            Some(MatrixShape { rows: 3, cols: 2 })
        );
        assert_eq!(shape("inverse([1,2;3,4])"), Some(sq));
        assert_eq!(
            shape("rref([1,2,3;4,5,6])"),
            Some(MatrixShape { rows: 2, cols: 3 })
        );
        assert_eq!(shape("[1,2,3]"), None, "vectors are not matrices");
        assert_eq!(shape("transpose([1,2,3])"), None);
        assert_eq!(shape("inverse([1,2;3,4;5,6])"), None);
        assert_eq!(shape("[1,2;3,4] + [1,2,3;4,5,6]"), None);
        assert_eq!(shape("[1,2;3,4] * [1,2,3]"), None);
        assert_eq!(shape("[1,2,3;4,5,6] * [1,2;3,4]"), None);
        assert_eq!(shape("[1,2;3,4] / [1,2;3,4]"), None);
        assert_eq!(shape("det([1,2;3,4])"), None);
        assert_eq!(shape("sqrt([1,2;3,4])"), None);
        assert_eq!(shape("[[1 m, 2 m], [3 m, 4 m]]"), None);
    }

    #[test]
    fn quantity_branch_returns_one_convert_action_from_inner_conversion_source() {
        let actions = next_step_actions("5 m");
        assert_eq!(
            actions,
            vec![NextStepAction::Convert {
                source: "5 m".to_string(),
                dimension: UnitDimension::LENGTH,
            }]
        );
        assert_eq!(actions[0].label(), "Convert to…");
        assert!(actions[0].tooltip().contains("compatible"));
        assert!(actions[0].tooltip().contains("5 m"));

        let converted = next_step_actions("5 m to ft");
        assert_eq!(
            converted,
            vec![NextStepAction::Convert {
                source: "5 m".to_string(),
                dimension: UnitDimension::LENGTH,
            }],
            "conversion source uses inner expression, not `5 m to ft`"
        );

        let assigned = next_step_actions("d = 5 m to ft");
        assert_eq!(
            assigned,
            vec![NextStepAction::Convert {
                source: "5 m".to_string(),
                dimension: UnitDimension::LENGTH,
            }]
        );

        let speed = next_step_actions("100 km/h");
        assert_eq!(
            speed,
            vec![NextStepAction::Convert {
                source: "100 km/h".to_string(),
                dimension: UnitDimension::VELOCITY,
            }]
        );

        let angle = next_step_actions("90 deg");
        assert_eq!(
            angle,
            vec![NextStepAction::Convert {
                source: "90 deg".to_string(),
                dimension: UnitDimension::DIMENSIONLESS,
            }]
        );
        assert!(
            !unit_picker_rows("", Some(UnitDimension::DIMENSIONLESS)).is_empty(),
            "dimensionless angle units remain convertible"
        );

        let unit_only = next_step_actions("unit(m/s)");
        assert_eq!(
            unit_only,
            vec![NextStepAction::Convert {
                source: "unit(m/s)".to_string(),
                dimension: UnitDimension::VELOCITY,
            }]
        );

        let scaled = next_step_actions("2 * (5 m)");
        assert_eq!(
            scaled,
            vec![NextStepAction::Convert {
                source: "2 * (5 m)".to_string(),
                dimension: UnitDimension::LENGTH,
            }]
        );
    }

    #[test]
    fn quantity_guards_skip_scalars_unknown_and_incompatible_dimensions() {
        for input in [
            "5",
            "x",
            "x m",
            "5 m + 2 s",
            "5 m to s",
            "phi * unit(m)",
            "#c * 5 m",
            "[[1 m, 2 m], [3 m, 4 m]]",
        ] {
            let actions = next_step_actions(input);
            assert!(
                !actions
                    .iter()
                    .any(|action| matches!(action, NextStepAction::Convert { .. })),
                "`{input}` must not offer conversion: {actions:?}"
            );
        }
    }

    #[test]
    fn raw_sage_constant_declarations_and_parse_errors_return_no_actions() {
        for input in [
            "sage: x^2 - 1",
            "sage: factor(x^2 - 1)",
            "phi = const",
            "θ = const",
            "",
            "   ",
            "x^2 -",
            "[[1,2],[3]]",
        ] {
            assert!(
                next_step_actions(input).is_empty(),
                "`{input}` must have no actions"
            );
        }
    }

    #[test]
    fn assignments_derive_from_rhs_for_every_branch() {
        assert_eq!(
            submits(&next_step_actions("f = x^2 - 1")),
            expected(&[
                ("Plot", "plot(x^2 - 1, x=-5..5)"),
                ("Differentiate", "d/dx (x^2 - 1)"),
                ("Integrate", "int (x^2 - 1) dx"),
                ("Solve = 0", "x^2 - 1 == 0"),
            ])
        );
        assert_eq!(
            submits(&next_step_actions("M = [1,2;3,4]")),
            expected(&[
                ("det", "det([1,2;3,4])"),
                ("inverse", "inverse([1,2;3,4])"),
                ("eigenvalues", "eigenvalues([1,2;3,4])"),
                ("transpose", "transpose([1,2;3,4])"),
            ])
        );
        assert!(matches!(
            next_step_actions("L = 5 m to ft").as_slice(),
            [NextStepAction::Convert { source, dimension }]
                if source == "5 m" && *dimension == UnitDimension::LENGTH
        ));
    }

    #[test]
    fn conversion_input_formats_source_and_unit() {
        assert_eq!(conversion_input("5 m", "ft"), "5 m to ft");
        assert_eq!(conversion_input("90 deg", "rad"), "90 deg to rad");
        assert!(compile(&conversion_input("5 m", "ft")).is_ok());
    }

    #[test]
    fn pure_derivation_is_deterministic_and_trim_insensitive() {
        let first = next_step_actions("  x^2 - 1  ");
        let second = next_step_actions("x^2 - 1");
        assert_eq!(first, second);
        assert_eq!(first, next_step_actions("  x^2 - 1  "));
        assert!(
            first
                .iter()
                .all(|action| !matches!(action, NextStepAction::Convert { .. })),
            "plain scalar numbers/intervals stay unit-free"
        );
    }
}
