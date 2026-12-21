use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// One finding, tied to a file.
#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub path: String,
    /// 1-based line
    pub line: usize,
    /// 1-based column, in characters (Unicode code points)
    pub column: usize,
    pub code: &'static str,
    pub rule: &'static str,
    pub category: &'static str,
    pub severity: Severity,
    pub message: String,
}
