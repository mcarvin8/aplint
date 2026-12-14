//! Rule options, named after the PMD rule properties they mirror. Set them in
//! `aplint.toml` under `[rules.<RuleName>]`; the defaults are PMD's.

use serde::Deserialize;

/// Options for every configurable rule.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub cyclomatic_complexity: CyclomaticComplexity,
    pub cognitive_complexity: CognitiveComplexity,
    pub std_cyclomatic_complexity: StdCyclomaticComplexity,
    pub avoid_deeply_nested_if_stmts: AvoidDeeplyNestedIfStmts,
    pub excessive_parameter_list: ExcessiveParameterList,
    pub one_declaration_per_line: OneDeclarationPerLine,
    pub debugs_should_use_logging_level: DebugsShouldUseLoggingLevel,
}

impl Options {
    /// Set the options of the rule named `rule` from a TOML table.
    pub fn set(&mut self, rule: &str, table: toml::Table) -> Result<(), String> {
        fn parse<T: for<'de> Deserialize<'de>>(t: toml::Table) -> Result<T, String> {
            t.try_into()
                .map_err(|e: toml::de::Error| e.message().to_string())
        }
        match rule {
            "CyclomaticComplexity" => self.cyclomatic_complexity = parse(table)?,
            "CognitiveComplexity" => self.cognitive_complexity = parse(table)?,
            "StdCyclomaticComplexity" => self.std_cyclomatic_complexity = parse(table)?,
            "AvoidDeeplyNestedIfStmts" => self.avoid_deeply_nested_if_stmts = parse(table)?,
            "ExcessiveParameterList" => self.excessive_parameter_list = parse(table)?,
            "OneDeclarationPerLine" => self.one_declaration_per_line = parse(table)?,
            "DebugsShouldUseLoggingLevel" => self.debugs_should_use_logging_level = parse(table)?,
            _ => return Err("this rule has no options".into()),
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct CyclomaticComplexity {
    /// Report a class whose methods total at least this much.
    pub class_report_level: usize,
    /// Report a method at least this complex.
    pub method_report_level: usize,
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self {
            class_report_level: 40,
            method_report_level: 10,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct CognitiveComplexity {
    /// Report a class whose total is at least this much.
    pub class_report_level: usize,
    /// Report a method at least this complex.
    pub method_report_level: usize,
}

impl Default for CognitiveComplexity {
    fn default() -> Self {
        Self {
            class_report_level: 50,
            method_report_level: 15,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct StdCyclomaticComplexity {
    /// Report a method, or a class's average or highest method, at least this complex.
    pub report_level: usize,
    /// Report classes and triggers.
    pub show_classes_complexity: bool,
    /// Report methods.
    pub show_methods_complexity: bool,
}

impl Default for StdCyclomaticComplexity {
    fn default() -> Self {
        Self {
            report_level: 10,
            show_classes_complexity: true,
            show_methods_complexity: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct AvoidDeeplyNestedIfStmts {
    /// Report `if` statements nested this deep.
    pub problem_depth: usize,
}

impl Default for AvoidDeeplyNestedIfStmts {
    fn default() -> Self {
        Self { problem_depth: 3 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ExcessiveParameterList {
    /// Report methods with at least this many parameters.
    pub minimum: usize,
}

impl Default for ExcessiveParameterList {
    fn default() -> Self {
        Self { minimum: 4 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct OneDeclarationPerLine {
    /// Also report combined declarations split across lines.
    pub strict_mode: bool,
    /// Report combined declarations in `for (;;)` initializers.
    pub report_in_for_loop_initializer: bool,
}

impl Default for OneDeclarationPerLine {
    fn default() -> Self {
        Self {
            strict_mode: false,
            report_in_for_loop_initializer: true,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DebugsShouldUseLoggingLevel {
    /// Also report `System.debug(LoggingLevel.DEBUG, ...)`.
    pub strict_mode: bool,
}
