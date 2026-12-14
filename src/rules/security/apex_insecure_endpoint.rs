use crate::rules::prelude::*;

pub struct ApexInsecureEndpoint;

impl Rule for ApexInsecureEndpoint {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL603",
            name: "ApexInsecureEndpoint",
            category: Category::Security,
            severity: Severity::Error,
            description: "HTTP callouts over plain http:// can be intercepted. Use https://.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some((_, name)) = call(node, ctx) else {
            return;
        };
        if !eq_ci(name, "setEndpoint") {
            return;
        }
        let insecure = args(node)
            .first()
            .and_then(|a| literal_prefix(*a, ctx, 0))
            .is_some_and(|url| {
                url.trim_start().len() >= 5 && url.trim_start()[..5].eq_ignore_ascii_case("http:")
            });
        if insecure {
            ctx.report(node, "Insecure http:// endpoint; use https://");
        }
    }
}
