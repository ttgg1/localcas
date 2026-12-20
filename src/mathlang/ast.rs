use crate::mathlang::diagnostics::Span;
use crate::mathlang::units::UnitExpr;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformKind {
    Laplace,
    InverseLaplace,
    Fourier,
    InverseFourier,
}

impl TransformKind {
    pub fn from_command_name(name: &str) -> Option<Self> {
        match name {
            "laplace" => Some(Self::Laplace),
            "inverse_laplace" => Some(Self::InverseLaplace),
            "fourier" => Some(Self::Fourier),
            "inverse_fourier" => Some(Self::InverseFourier),
            _ => None,
        }
    }

    pub fn command_name(self) -> &'static str {
        match self {
            Self::Laplace => "laplace",
            Self::InverseLaplace => "inverse_laplace",
            Self::Fourier => "fourier",
            Self::InverseFourier => "inverse_fourier",
        }
    }

    pub fn helper_name(self) -> &'static str {
        match self {
            Self::Laplace => "__localcas_laplace__",
            Self::InverseLaplace => "__localcas_inverse_laplace__",
            Self::Fourier => "__localcas_fourier__",
            Self::InverseFourier => "__localcas_inverse_fourier__",
        }
    }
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
    PhysicalConstant {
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
    Factorial {
        expr: Box<Expr>,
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
    Transform {
        kind: TransformKind,
        expr: Box<Expr>,
        source: String,
        target: String,
        span: Span,
    },
    Quantity {
        value: Box<Expr>,
        unit: UnitExpr,
        span: Span,
    },
    UnitQuantity {
        unit: UnitExpr,
        span: Span,
    },
    Conversion {
        expr: Box<Expr>,
        target: ConversionTarget,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionTarget {
    Units(UnitExpr),
    Base,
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
            | Expr::PhysicalConstant { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Call { span, .. }
            | Expr::Factorial { span, .. }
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
            | Expr::Pde { span, .. }
            | Expr::Transform { span, .. }
            | Expr::Quantity { span, .. }
            | Expr::UnitQuantity { span, .. }
            | Expr::Conversion { span, .. } => *span,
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
