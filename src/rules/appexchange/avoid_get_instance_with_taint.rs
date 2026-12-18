use super::*;

pub struct AvoidGetInstanceWithTaint;
impl Rule for AvoidGetInstanceWithTaint {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL002",
            name: "AvoidGetInstanceWithTaint",
            category: Category::AppExchange,
            severity: Severity::Warning,
            description: "Validate controller input before passing it to a custom setting lookup.",
            kinds: &["method_invocation"],
        }
    }
    fn check(&self, n: Node, ctx: &mut Ctx) {
        let Some((Some(object), method)) = call(n, ctx) else {
            return;
        };
        if !eq_ci(method, "getInstance") || !object.to_ascii_lowercase().ends_with("__c") {
            return;
        }
        let arguments = args(n);
        let [arg] = arguments.as_slice() else { return };
        let Some(params) =
            enclosing(n, &["method_declaration"]).and_then(|m| m.child_by_field_name("parameters"))
        else {
            return;
        };
        let parameter = |p: Node| {
            p.kind() == "formal_parameter"
                && name_of(p, ctx).is_some_and(|name| eq_ci(name, ctx.text(*arg)))
        };
        if arg.kind() == "identifier"
            && any_descendant(params, false, parameter)
            && controller(n, ctx)
            && !test_block(n, ctx)
        {
            ctx.report(n, self.meta().description);
        }
    }
}
