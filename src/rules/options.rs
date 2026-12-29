//! Rule options, named after the PMD rule properties they mirror. Set them in
//! `aplint.toml` under `[rules.<RuleName>]`; the defaults are PMD's.

use crate::diagnostic::Severity;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NewerVersions {
    pub modules_with_newer_versions: BTreeMap<String, ModuleUpgrade>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ModuleUpgrade {
    pub replacement: String,
    pub message: String,
    #[serde(default)]
    pub removed_exports: Vec<String>,
}

/// Options for every configurable rule.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Severity overrides keyed by canonical rule name.
    pub severity: BTreeMap<String, Severity>,
    pub cyclomatic_complexity: CyclomaticComplexity,
    pub cognitive_complexity: CognitiveComplexity,
    pub std_cyclomatic_complexity: StdCyclomaticComplexity,
    pub avoid_deeply_nested_if_stmts: AvoidDeeplyNestedIfStmts,
    pub excessive_parameter_list: ExcessiveParameterList,
    /// Explicit project policy for AL902 fixes. Detection is independent of it.
    pub no_mixed_indentation: Option<NoMixedIndentation>,
    pub one_declaration_per_line: OneDeclarationPerLine,
    pub debugs_should_use_logging_level: DebugsShouldUseLoggingLevel,
    pub field_naming_conventions: FieldNamingConventions,
    pub formal_parameter_naming_conventions: FormalParameterNamingConventions,
    pub local_variable_naming_conventions: LocalVariableNamingConventions,
    pub property_naming_conventions: PropertyNamingConventions,
    pub empty_statement_block: EmptyStatementBlock,
    pub excessive_public_count: ExcessivePublicCount,
    pub too_many_fields: TooManyFields,
    pub ncss_count: NcssCount,
    pub inline_disable_whitelist: BTreeMap<String, globset::GlobSet>,
    pub newer_versions: NewerVersions,
    pub deprecated_modules: DeprecatedModules,
    pub restricted_namespaces: RestrictedNamespaces,
    pub apex_doc: ApexDoc,
}

/// How to represent a mixed indentation prefix without moving the code.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NoMixedIndentation {
    pub indent_style: IndentStyle,
    pub tab_width: std::num::NonZeroU8,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndentStyle {
    Spaces,
    Tabs,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeprecatedModules {
    pub deprecated: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestrictedNamespaces {
    pub namespaces: Vec<String>,
}

impl Default for RestrictedNamespaces {
    fn default() -> Self {
        Self {
            namespaces: vec!["forcegen".into()],
        }
    }
}

impl Options {
    /// Set the options of the rule named `rule` from a TOML table.
    pub fn set(&mut self, rule: &str, table: toml::Table) -> Result<(), String> {
        fn parse<T: for<'de> Deserialize<'de>>(t: toml::Table) -> Result<T, String> {
            t.try_into()
                .map_err(|e: toml::de::Error| e.message().to_string())
        }
        match rule {
            "no-inline-disable" => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct InlineDisable {
                    whitelist: BTreeMap<String, Vec<String>>,
                }
                let policy: InlineDisable = parse(table)?;
                let mut compiled = BTreeMap::new();
                for (rule, paths) in policy.whitelist {
                    let mut set = globset::GlobSetBuilder::new();
                    for path in paths {
                        set.add(
                            globset::GlobBuilder::new(&path)
                                .literal_separator(true)
                                .build()
                                .map_err(|e| e.to_string())?,
                        );
                    }
                    compiled.insert(rule, set.build().map_err(|e| e.to_string())?);
                }
                self.inline_disable_whitelist = compiled;
            }
            "newer-version-available" => self.newer_versions = parse(table)?,
            "no-deprecated-module-import" => self.deprecated_modules = parse(table)?,
            "no-restricted-namespaces" => {
                let policy: RestrictedNamespaces = parse(table)?;
                if policy.namespaces.is_empty() {
                    return Err("namespaces must contain at least one namespace".into());
                }
                self.restricted_namespaces = policy;
            }
            "CyclomaticComplexity" => self.cyclomatic_complexity = parse(table)?,
            "CognitiveComplexity" => self.cognitive_complexity = parse(table)?,
            "StdCyclomaticComplexity" => self.std_cyclomatic_complexity = parse(table)?,
            "AvoidDeeplyNestedIfStmts" => self.avoid_deeply_nested_if_stmts = parse(table)?,
            "ExcessiveParameterList" => self.excessive_parameter_list = parse(table)?,
            "NoMixedIndentation" => self.no_mixed_indentation = Some(parse(table)?),
            "OneDeclarationPerLine" => self.one_declaration_per_line = parse(table)?,
            "DebugsShouldUseLoggingLevel" => self.debugs_should_use_logging_level = parse(table)?,
            "FieldNamingConventions" => self.field_naming_conventions = parse(table)?,
            "FormalParameterNamingConventions" => {
                self.formal_parameter_naming_conventions = parse(table)?
            }
            "LocalVariableNamingConventions" => {
                self.local_variable_naming_conventions = parse(table)?
            }
            "PropertyNamingConventions" => self.property_naming_conventions = parse(table)?,
            "EmptyStatementBlock" => self.empty_statement_block = parse(table)?,
            "ExcessivePublicCount" => self.excessive_public_count = parse(table)?,
            "TooManyFields" => self.too_many_fields = parse(table)?,
            "NcssCount" => self.ncss_count = parse(table)?,
            "ApexDoc" => self.apex_doc = parse(table)?,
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

/// A regex a whole name must match, written as in PMD (Java regex syntax,
/// which agrees with Rust's `regex` crate for the patterns used for names).
#[derive(Debug, Clone)]
pub struct Pattern {
    src: String,
    re: regex::Regex,
}

impl Pattern {
    /// Compile `src`; it must match the whole name, like Java's `Matcher::matches`.
    pub fn new(src: &str) -> Result<Self, regex::Error> {
        Ok(Self {
            src: src.to_string(),
            re: regex::Regex::new(&format!("^(?:{src})$"))?,
        })
    }

    /// Whether `name` matches the whole pattern.
    pub fn matches(&self, name: &str) -> bool {
        self.re.is_match(name)
    }

    /// The pattern as written.
    pub fn as_str(&self) -> &str {
        &self.src
    }

    fn default_of(src: &str) -> Self {
        Self::new(src).expect("built-in pattern")
    }

    /// PMD's `CAMEL_CASE`.
    pub fn camel_case() -> Self {
        Self::default_of("[a-z][a-zA-Z0-9]*")
    }

    /// PMD's `ALL_CAPS`.
    pub fn all_caps() -> Self {
        Self::default_of("[A-Z][A-Z0-9_]*")
    }
}

impl<'de> Deserialize<'de> for Pattern {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let src = String::deserialize(d)?;
        Self::new(&src).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct FieldNamingConventions {
    /// Enum values.
    pub enum_constant_pattern: Pattern,
    /// `static final` fields.
    pub constant_pattern: Pattern,
    /// `final` fields.
    pub final_pattern: Pattern,
    /// `static` fields.
    pub static_pattern: Pattern,
    /// Other fields.
    pub instance_pattern: Pattern,
}

impl Default for FieldNamingConventions {
    fn default() -> Self {
        Self {
            enum_constant_pattern: Pattern::all_caps(),
            constant_pattern: Pattern::all_caps(),
            final_pattern: Pattern::camel_case(),
            static_pattern: Pattern::camel_case(),
            instance_pattern: Pattern::camel_case(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct FormalParameterNamingConventions {
    /// `final` parameters.
    pub final_method_parameter_pattern: Pattern,
    /// Other parameters.
    pub method_parameter_pattern: Pattern,
}

impl Default for FormalParameterNamingConventions {
    fn default() -> Self {
        Self {
            final_method_parameter_pattern: Pattern::camel_case(),
            method_parameter_pattern: Pattern::camel_case(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct LocalVariableNamingConventions {
    /// `final` local variables.
    pub final_local_pattern: Pattern,
    /// Other local variables.
    pub local_pattern: Pattern,
}

impl Default for LocalVariableNamingConventions {
    fn default() -> Self {
        Self {
            final_local_pattern: Pattern::camel_case(),
            local_pattern: Pattern::camel_case(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct PropertyNamingConventions {
    /// `static` properties.
    pub static_pattern: Pattern,
    /// Other properties.
    pub instance_pattern: Pattern,
}

impl Default for PropertyNamingConventions {
    fn default() -> Self {
        Self {
            static_pattern: Pattern::camel_case(),
            instance_pattern: Pattern::camel_case(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct EmptyStatementBlock {
    /// Report empty private constructors without parameters (singletons, utility classes).
    pub report_empty_private_no_arg_constructor: bool,
    /// Report empty virtual methods (no-op defaults in base classes).
    pub report_empty_virtual_method: bool,
}

impl Default for EmptyStatementBlock {
    fn default() -> Self {
        Self {
            report_empty_private_no_arg_constructor: true,
            report_empty_virtual_method: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ExcessivePublicCount {
    /// Report classes with at least this many public members.
    pub minimum: usize,
}

impl Default for ExcessivePublicCount {
    fn default() -> Self {
        Self { minimum: 20 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TooManyFields {
    /// Report classes with more fields than this (PMD's lowercase `maxfields`).
    pub maxfields: usize,
}

impl Default for TooManyFields {
    fn default() -> Self {
        Self { maxfields: 15 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct NcssCount {
    /// Report methods with at least this many statements.
    pub method_report_level: i64,
    /// Report classes, interfaces, enums and triggers with at least this many statements.
    pub class_report_level: i64,
}

impl Default for NcssCount {
    fn default() -> Self {
        Self {
            method_report_level: 40,
            class_report_level: 500,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ApexDoc {
    /// Also require comments on private classes, methods and properties.
    pub report_private: bool,
    /// Also require comments on protected classes, methods and properties.
    pub report_protected: bool,
    /// Report comments without a main description.
    pub report_missing_description: bool,
    /// Require comments on properties.
    pub report_property: bool,
}

impl Default for ApexDoc {
    fn default() -> Self {
        Self {
            report_private: false,
            report_protected: false,
            report_missing_description: true,
            report_property: true,
        }
    }
}
