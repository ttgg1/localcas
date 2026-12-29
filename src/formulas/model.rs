use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaVariable {
    pub symbol: String,
    pub meaning: String,
    pub units: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formula {
    pub id: String,
    pub title: String,
    pub subject: String,
    pub topic: String,
    pub tags: Vec<String>,
    pub level: String,
    pub latex: String,
    pub description: String,
    pub variables: Vec<FormulaVariable>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub alternate_forms: Vec<String>,
    #[serde(default)]
    pub constants: Vec<String>,
    #[serde(default)]
    pub friendly_example: Option<String>,
    #[serde(default)]
    pub sage_equivalent: Option<String>,
    /// Machine-readable friendly expression for the inline Formula workbench.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// Explicit output symbol for the machine-readable expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_symbol: Option<String>,
    /// Explicit reason the workbench cannot evaluate this formula numerically.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workbench_unavailable: Option<String>,
}

impl Default for Formula {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            subject: String::new(),
            topic: String::new(),
            tags: Vec::new(),
            level: "Introductory".to_string(),
            latex: String::new(),
            description: String::new(),
            variables: Vec::new(),
            assumptions: Vec::new(),
            notes: Vec::new(),
            alternate_forms: Vec::new(),
            constants: Vec::new(),
            friendly_example: None,
            sage_equivalent: None,
            expression: None,
            output_symbol: None,
            workbench_unavailable: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormulaFilter {
    pub subject: Option<String>,
    pub topic: Option<String>,
    pub level: Option<String>,
    pub favorites_only: bool,
}
