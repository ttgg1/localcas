use crate::mathlang::diagnostics::Span;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    ImplicitMul,
    Div,
    Pow,
    Cross,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SumKind {
    Sum,
    Product,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Number {
        value: String,
        span: Span,
    },
    Ident {
        name: String,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        span: Span,
    },
    Call {
        name: String,
        args: Vec<Expr>,
        span: Span,
    },
    Equation {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        span: Span,
    },
    Integral {
        integrand: Box<Expr>,
        var: String,
        lower: Option<Box<Expr>>,
        upper: Option<Box<Expr>>,
        span: Span,
    },
    Derivative {
        var: String,
        expr: Box<Expr>,
        span: Span,
    },
    Limit {
        var: String,
        target: Box<Expr>,
        expr: Box<Expr>,
        span: Span,
    },
    SumProduct {
        kind: SumKind,
        expr: Box<Expr>,
        var: String,
        lower: Box<Expr>,
        upper: Box<Expr>,
        span: Span,
    },
    Plot {
        expr: Box<Expr>,
        var: String,
        lower: Option<Box<Expr>>,
        upper: Option<Box<Expr>>,
        span: Span,
    },
    Taylor {
        expr: Box<Expr>,
        var: Option<String>,
        point: Option<Box<Expr>>,
        order: Option<u32>,
        span: Span,
    },
    NInt {
        expr: Box<Expr>,
        var: String,
        lower: Box<Expr>,
        upper: Box<Expr>,
        span: Span,
    },
    FindRoot {
        expr: Box<Expr>,
        var: String,
        lower: Box<Expr>,
        upper: Box<Expr>,
        span: Span,
    },
    NSolve {
        equation: Box<Expr>,
        var: String,
        guess: Box<Expr>,
        span: Span,
    },
    Vector {
        items: Vec<Expr>,
        span: Span,
    },
    Matrix {
        rows: Vec<Vec<Expr>>,
        span: Span,
    },
    EquationList {
        equations: Vec<Expr>,
        span: Span,
    },
    Prime {
        name: String,
        order: u32,
        arg: Option<Box<Expr>>,
        span: Span,
    },
    Ode {
        equation: Box<Expr>,
        dependent: String,
        independent: String,
        initial_conditions: Vec<OdeInitialCondition>,
        order: u32,
        span: Span,
    },
    Pde {
        equation: Box<Expr>,
        dependent: String,
        independent: Vec<String>,
        order: u32,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OdeInitialCondition {
    pub derivative_order: u32,
    pub point: Expr,
    pub value: Expr,
    pub span: Span,
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Number { span, .. }
            | Expr::Ident { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Call { span, .. }
            | Expr::Equation { span, .. }
            | Expr::Integral { span, .. }
            | Expr::Derivative { span, .. }
            | Expr::Limit { span, .. }
            | Expr::SumProduct { span, .. }
            | Expr::Plot { span, .. }
            | Expr::Taylor { span, .. }
            | Expr::NInt { span, .. }
            | Expr::FindRoot { span, .. }
            | Expr::NSolve { span, .. }
            | Expr::Vector { span, .. }
            | Expr::Matrix { span, .. }
            | Expr::EquationList { span, .. }
            | Expr::Prime { span, .. }
            | Expr::Ode { span, .. }
            | Expr::Pde { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Calculation {
    Expression(Expr),
    Assignment {
        name: String,
        value: Expr,
        span: Span,
    },
    ConstantDeclaration {
        name: String,
        span: Span,
    },
    RawSage {
        code: String,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalculationKind {
    Expression,
    Assignment { name: String },
    Constant { name: String },
    Plot,
    RawSage,
}
