//! Local Apex and schema references in static Lightning Web Component imports.
use super::{Caller, Category, Kind, Meta, Resolution, Rule, Severity};
use crate::{
    metadata::Definition,
    rules::{
        Ctx,
        helpers::{annotation, has_modifier, name_of},
        options::Options,
    },
};
use oxc_ast::ast::{ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

struct ImportRule(&'static Meta);
impl Rule for ImportRule {
    fn meta(&self) -> &'static Meta {
        self.0
    }
}

static CLASS: ImportRule = ImportRule(&Meta {
    code: "MD006",
    name: "MissingLwcApexClass",
    category: Category::Metadata,
    severity: Severity::Warning,
    kinds: &[],
    description: "An LWC imports a missing local Apex class.",
});
static METHOD: ImportRule = ImportRule(&Meta {
    code: "MD007",
    name: "MissingLwcApexMethod",
    category: Category::Metadata,
    severity: Severity::Warning,
    kinds: &[],
    description: "An LWC imports a missing method on a local Apex class.",
});
static EXPOSURE: ImportRule = ImportRule(&Meta {
    code: "MD008",
    name: "UnexposedLwcApexMethod",
    category: Category::Metadata,
    severity: Severity::Warning,
    kinds: &[],
    description: "An LWC imports an Apex method that is not exposed to Lightning.",
});

static OBJECT: ImportRule = ImportRule(&Meta {
    code: "MD009",
    name: "MissingLwcCustomObject",
    category: Category::Metadata,
    severity: Severity::Warning,
    kinds: &[],
    description: "An LWC schema import references a missing local custom object.",
});
static FIELD: ImportRule = ImportRule(&Meta {
    code: "MD010",
    name: "MissingLwcCustomField",
    category: Category::Metadata,
    severity: Severity::Warning,
    kinds: &[],
    description: "An LWC schema import references a missing local custom field.",
});

pub(super) fn rules() -> [&'static dyn Rule; 5] {
    [&CLASS, &METHOD, &EXPOSURE, &OBJECT, &FIELD]
}

// An overloaded method has no unique exposure decision.
type Methods = HashMap<String, Option<bool>>;
type Summary = OnceLock<Option<Methods>>;

pub(super) struct Checks {
    pub(super) kinds: Vec<Kind>,
    class: bool,
    method: bool,
    exposure: bool,
    summaries: Mutex<HashMap<PathBuf, Arc<Summary>>>,
}

impl Checks {
    pub(super) fn new(rules: &[&dyn Rule]) -> Option<Self> {
        let selected = |rule: &ImportRule| rules.iter().any(|r| r.meta().code == rule.0.code);
        let class = selected(&CLASS);
        let method = selected(&METHOD);
        let exposure = selected(&EXPOSURE);
        let mut kinds = Vec::new();
        if class || method || exposure {
            kinds.push(Kind::ApexClass);
        }
        if selected(&OBJECT) {
            kinds.push(Kind::Object);
        }
        if selected(&FIELD) {
            kinds.push(Kind::Field);
        }
        if kinds.is_empty() {
            return None;
        }
        Some(Self {
            kinds,
            class,
            method,
            exposure,
            summaries: Mutex::default(),
        })
    }

    pub(super) fn check(
        &self,
        index: &Caller,
        import: &ImportDeclaration<'_>,
        options: &Options,
    ) -> Option<(&'static Meta, String)> {
        let source = import.source.value.as_str();
        if import.import_kind == ImportOrExportKind::Type {
            return None;
        }
        if !matches!(
            import.specifiers.as_ref()?.first()?,
            ImportDeclarationSpecifier::ImportDefaultSpecifier(_)
        ) {
            return None;
        }
        if let Some(target) = source.strip_prefix("@salesforce/schema/") {
            return self.schema(index, target);
        }
        let target = source
            .strip_prefix("@salesforce/apex/")
            .or_else(|| source.strip_prefix("@salesforce/apexContinuation/"))?;
        let (class, method) = target.rsplit_once('.')?;
        if !crate::metadata::identifier(method) || class.contains("__") {
            return None;
        }
        let resolution = index.lookup(Kind::ApexClass, class, self.method || self.exposure);
        if let Some(issue) = index.package_issue(&resolution) {
            return self.class.then_some((CLASS.0, issue));
        }
        let def = match (resolution, self.method, self.exposure) {
            (Resolution::Missing, _, _) if self.class => {
                return Some((
                    CLASS.0,
                    format!(
                        "Apex class '{class}' was not found in the project's package directories."
                    ),
                ));
            }
            (Resolution::Resolved(def), true, _) | (Resolution::Resolved(def), _, true) => def,
            _ => return None,
        };
        // Release the map lock before parsing so unrelated classes can be read in parallel.
        let cell = self
            .summaries
            .lock()
            .unwrap()
            .entry(def.path.clone())
            .or_default()
            .clone();
        let methods = cell.get_or_init(|| methods(index, def, options)).as_ref()?;
        match methods.get(&method.to_ascii_lowercase()) {
            None if self.method => {
                Some((METHOD.0, format!("Apex method '{target}' was not found.")))
            }
            Some(Some(false)) if self.exposure => Some((
                EXPOSURE.0,
                format!(
                    "Apex method '{target}' must be @AuraEnabled, static and public or global."
                ),
            )),
            _ => None,
        }
    }

    fn schema(&self, index: &Caller, target: &str) -> Option<(&'static Meta, String)> {
        let parts: Vec<_> = target.split('.').collect();
        // Salesforce allows up to three parent relationships before the terminal field.
        if parts.len() > 5 || !parts.iter().all(|part| crate::metadata::identifier(part)) {
            return None;
        }
        let mut object = parts[0].to_owned();
        if let Some(warning) = self.missing_object(index, &object) {
            return Some(warning);
        }
        let (field, hops) = parts[1..].split_last()?;
        for hop in hops {
            let relationship = hop.to_ascii_lowercase();
            let (column, custom) = match relationship.strip_suffix("__r") {
                Some(base) => (format!("{object}.{base}__c"), true),
                None => (format!("{object}.{hop}Id"), false),
            };
            let resolution = index.lookup(Kind::Field, &column, true);
            if let Some(issue) = self.field_issue(index, &resolution) {
                return Some(issue);
            }
            let def = match resolution {
                Resolution::Resolved(def) => def,
                Resolution::Missing if custom => return self.missing_field(index, &column),
                _ => return None,
            };
            object = reference_to(&index.sources.read(&def.path)?)?;
            if let Some(warning) = self.missing_object(index, &object) {
                return Some(warning);
            }
        }
        let column = format!("{object}.{field}");
        let resolution = index.resolve(Kind::Field, &column);
        if resolution == Resolution::Missing {
            return self.missing_field(index, &column);
        }
        self.field_issue(index, &resolution)
    }

    fn field_issue(
        &self,
        index: &Caller,
        result: &Resolution<'_>,
    ) -> Option<(&'static Meta, String)> {
        if self.kinds.contains(&Kind::Field) {
            return index.package_issue(result).map(|issue| (FIELD.0, issue));
        }
        None
    }

    fn missing_object(&self, index: &Caller, object: &str) -> Option<(&'static Meta, String)> {
        if !self.kinds.contains(&Kind::Object) {
            return None;
        }
        let result = index.resolve(Kind::Object, object);
        if let Some(issue) = index.package_issue(&result) {
            return Some((OBJECT.0, issue));
        }
        if result == Resolution::Missing {
            return Some((
                OBJECT.0,
                format!(
                    "Custom object '{object}' was not found in the project's package directories."
                ),
            ));
        }
        None
    }

    fn missing_field(&self, index: &Caller, column: &str) -> Option<(&'static Meta, String)> {
        if self.kinds.contains(&Kind::Field) && super::checkable_parent(index, column) {
            return Some((
                FIELD.0,
                format!(
                    "Custom field '{column}' was not found in the project's package directories."
                ),
            ));
        }
        None
    }
}

// Only follow an unambiguous local lookup. Standard relationships without a
// field declaration and polymorphic references need org schema information.
fn reference_to(source: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(source).ok()?;
    let root = doc.root_element();
    let ns = root.tag_name().namespace();
    if root.tag_name().name() != "CustomField"
        || !matches!(ns, None | Some("http://soap.sforce.com/2006/04/metadata"))
    {
        return None;
    }
    let mut targets = root.children().filter(|node| {
        node.tag_name().name() == "referenceTo" && node.tag_name().namespace() == ns
    });
    let name = super::literal(targets.next()?)?.text()?.trim();
    if targets.next().is_some() || !crate::metadata::identifier(name) {
        return None;
    }
    Some(name.to_owned())
}

fn methods(index: &Caller, def: &Definition, options: &Options) -> Option<Methods> {
    let src = index.sources.read(&def.path)?;
    let tree = crate::parse(&src)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let ctx = Ctx::new(&src, "", options);
    let mut cursor = root.walk();
    let mut classes = root
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "class_declaration");
    let class = classes.next()?;
    if classes.next().is_some() || !name_of(class, &ctx)?.eq_ignore_ascii_case(&def.name) {
        return None;
    }
    let mut cursor = class.walk();
    if class
        .named_children(&mut cursor)
        .any(|n| n.kind() == "superclass")
    {
        return None;
    }
    let body = class.child_by_field_name("body")?;
    let mut cursor = body.walk();
    let mut methods = Methods::new();
    for node in body
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "method_declaration")
    {
        let key = name_of(node, &ctx)?.to_ascii_lowercase();
        let exposed = annotation(node, "AuraEnabled", &ctx).is_some()
            && has_modifier(node, "static", &ctx)
            && (has_modifier(node, "public", &ctx) || has_modifier(node, "global", &ctx));
        methods
            .entry(key)
            .and_modify(|v| *v = None)
            .or_insert(Some(exposed));
    }
    Some(methods)
}
