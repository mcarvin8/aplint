//! A port of PMD's ApexXSSFromURLParamRule. It visits a file's classes in
//! source order (skipping test and system-level classes), marks variables
//! assigned `ApexPages.currentPage().getParameters().get(..)` (unless
//! declared `Id`), and reports URL parameters and marked variables that are
//! passed on, returned or concatenated without one of PMD's escaping or
//! casting calls around them. Like PMD, variables are tracked by name for
//! the whole file, a call's arguments are looked at only up to the first
//! variable and the first call, and a statement that is handled is not
//! looked into further.

use std::collections::HashSet;

use super::pmd_ast::{Key, children, is_binary, is_call, is_chain, is_var, key, skipped_class};
use crate::rules::prelude::*;

pub struct ApexXSSFromURLParam;

const URL_PARAMETER: &[&str] = &["ApexPages", "currentPage", "getParameters", "get"];

/// Escaping methods, safe casts and boolean checks.
const ESCAPES: &[&[&str]] = &[
    &["ESAPI", "encoder", "SFDC_HTMLENCODE"],
    &["ESAPI", "encoder", "SFDC_JSENCODE"],
    &["ESAPI", "encoder", "SFDC_JSINHTMLENCODE"],
    &["ESAPI", "encoder", "SFDC_URLENCODE"],
    &["String", "escapeHtml3"],
    &["String", "escapeHtml4"],
    &["String", "escapeXml"],
    &["String", "escapeEcmaScript"],
    &["Integer", "valueOf"],
    &["Double", "valueOf"],
    &["Boolean", "valueOf"],
    &["ID", "valueOf"],
    &["String", "isEmpty"],
    &["String", "isBlank"],
    &["String", "isNotBlank"],
];

const MESSAGE: &str = "Apex classes should escape/sanitize Strings obtained from URL parameters";

impl Rule for ApexXSSFromURLParam {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL610",
            name: "ApexXSSFromURLParam",
            category: Category::Security,
            severity: Severity::Error,
            description: "URL parameters used without escaping can carry HTML or script into the page; escape them or cast them to a safe type.",
            kinds: &["parser_output"],
        }
    }

    fn check(&self, root: Node, ctx: &mut Ctx) {
        if !crate::rules::contains_ci(ctx.src, "getparameters") {
            return;
        }
        let mut v = Visitor {
            tainted: HashSet::new(),
            found: Vec::new(),
        };
        let mut c = root.walk();
        for n in root.named_children(&mut c) {
            if n.kind() == "class_declaration" {
                v.visit(n, n.id(), ctx);
            }
        }
        for n in v.found {
            ctx.report(n, MESSAGE);
        }
    }
}

struct Visitor<'t, 'a> {
    tainted: HashSet<Key<'a>>,
    found: Vec<Node<'t>>,
}

fn first<'t>(kids: &[Node<'t>], pred: impl Fn(Node) -> bool) -> Option<Node<'t>> {
    kids.iter().copied().find(|k| pred(*k))
}

fn is_escaping(m: Node, ctx: &Ctx) -> bool {
    ESCAPES.iter().any(|c| is_chain(m, c, ctx))
}

/// The declared type of a local variable declarator; `None` for a field
/// (PMD's `FieldDeclaration` has none) or an assignment.
fn declared_type<'a>(n: Node, ctx: &Ctx<'a, '_>) -> Option<&'a str> {
    let decl = n
        .parent()
        .filter(|d| d.kind() == "local_variable_declaration")?;
    decl.child_by_field_name("type").map(|t| ctx.text(t))
}

impl<'t, 'a> Visitor<'t, 'a> {
    fn is_tainted(&self, n: Node, class: usize, ctx: &Ctx<'a, '_>) -> bool {
        key(class, n, ctx).is_some_and(|k| self.tainted.contains(&k))
    }

    fn visit(&mut self, n: Node<'t>, class: usize, ctx: &Ctx<'a, '_>) {
        match n.kind() {
            "class_declaration" | "interface_declaration" | "enum_declaration" => {
                if n.kind() == "class_declaration" && skipped_class(n, ctx) {
                    return;
                }
                self.visit_children(n, n.id(), ctx);
            }
            "assignment_expression" => {
                self.find_tainted(n, None, class, ctx);
                self.process_assignment(n, false, None, class, ctx);
            }
            "variable_declarator" => {
                let ty = declared_type(n, ctx);
                self.find_tainted(n, ty, class, ctx);
                self.process_assignment(n, true, ty, class, ctx);
            }
            "method_invocation" => {
                self.process_escaping(n, class, ctx);
                self.process_inline(n, false, ctx);
            }
            "return_statement" => self.process_return(n, class, ctx),
            _ => self.visit_children(n, class, ctx),
        }
    }

    fn visit_children(&mut self, n: Node<'t>, class: usize, ctx: &Ctx<'a, '_>) {
        let mut c = n.walk();
        let kids: Vec<_> = n.named_children(&mut c).collect();
        for k in kids {
            self.visit(k, class, ctx);
        }
    }

    /// `(String) foo = ApexPages.currentPage().getParameters().get(..)`.
    fn find_tainted(&mut self, n: Node<'t>, ty: Option<&str>, class: usize, ctx: &Ctx<'a, '_>) {
        let kids = children(n);
        let Some(right) = first(&kids, is_call) else {
            return;
        };
        if is_chain(right, URL_PARAMETER, ctx)
            && !ty.is_some_and(|t| eq_ci(t, "id"))
            && let Some(k) = first(&kids, |k| is_var(k, ctx)).and_then(|l| key(class, l, ctx))
        {
            self.tainted.insert(k);
        }
        self.process_escaping(right, class, ctx);
    }

    /// A marked variable passed to a call that doesn't escape it.
    fn process_escaping(&mut self, m: Node<'t>, class: usize, ctx: &Ctx<'a, '_>) {
        let kids = children(m);
        if let Some(nested) = first(&kids, is_call) {
            self.process_escaping(nested, class, ctx);
        }
        if let Some(v) = first(&kids, |k| is_var(k, ctx))
            && self.is_tainted(v, class, ctx)
            && !is_escaping(m, ctx)
        {
            self.found.push(v);
        }
    }

    /// A URL parameter passed straight into a call that doesn't escape it.
    fn process_inline(&mut self, m: Node<'t>, nested: bool, ctx: &Ctx<'a, '_>) {
        let kids = children(m);
        if let Some(inner) = first(&kids, is_call)
            && !is_escaping(m, ctx)
        {
            self.process_inline(inner, true, ctx);
        }
        if nested && is_chain(m, URL_PARAMETER, ctx) {
            self.found.push(m);
        }
    }

    fn process_assignment(
        &mut self,
        n: Node<'t>,
        reverse: bool,
        ty: Option<&str>,
        class: usize,
        ctx: &Ctx<'a, '_>,
    ) {
        let kids = children(n);
        if let Some(call) = first(&kids, is_call)
            && !ty.is_some_and(|t| eq_ci(t, "id"))
        {
            self.process_inline(call, false, ctx);
        }
        let vars: Vec<_> = kids.iter().copied().filter(|k| is_var(*k, ctx)).collect();
        match vars.len() {
            // foo + bar
            1 => {
                for b in kids.iter().copied().filter(|k| is_binary(*k, ctx)) {
                    self.process_binary(b, class, ctx);
                }
            }
            // foo = bar
            2 => {
                let right = if reverse { vars[0] } else { vars[1] };
                if self.is_tainted(right, class, ctx) {
                    self.found.push(right);
                }
            }
            _ => {}
        }
    }

    fn process_binary(&mut self, n: Node<'t>, class: usize, ctx: &Ctx<'a, '_>) {
        let kids = children(n);
        if let Some(b) = first(&kids, |k| is_binary(k, ctx)) {
            self.process_binary(b, class, ctx);
        }
        if let Some(call) = first(&kids, is_call) {
            self.process_inline(call, true, ctx);
        }
        for v in kids.iter().copied().filter(|k| is_var(*k, ctx)) {
            if self.is_tainted(v, class, ctx) {
                self.found.push(v);
            }
        }
    }

    fn process_return(&mut self, n: Node<'t>, class: usize, ctx: &Ctx<'a, '_>) {
        let kids = children(n);
        if let Some(b) = first(&kids, |k| is_binary(k, ctx)) {
            self.process_binary(b, class, ctx);
        }
        if let Some(call) = first(&kids, is_call) {
            let returns_string = enclosing(n, &["method_declaration"])
                .and_then(|m| m.child_by_field_name("type"))
                .is_some_and(|t| eq_ci(ctx.text(t), "string"));
            if returns_string {
                self.process_inline(call, true, ctx);
            }
        }
        let vars: Vec<_> = kids.iter().copied().filter(|k| is_var(*k, ctx)).collect();
        if vars.iter().any(|v| self.is_tainted(*v, class, ctx)) {
            self.found.push(vars[0]);
        }
    }
}
