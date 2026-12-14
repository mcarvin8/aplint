use crate::rules::prelude::*;

pub struct ApexBadCrypto;

/// Like PMD: a call whose first argument is a string literal
/// (`Blob.valueOf('...')`, `EncodingUtil.base64Decode('...')`), or a variable
/// initialized with `Blob.valueOf(...)`. Unlike PMD, which matches variables by
/// name across the class, the variable is resolved in scope.
fn hardcoded_blob(e: Node, ctx: &Ctx) -> bool {
    match e.kind() {
        "method_invocation" => args(e)
            .first()
            .is_some_and(|a| a.kind() == "string_literal"),
        "identifier" => find_var(e, ctx.text(e), ctx)
            .and_then(|v| v.value)
            .is_some_and(|v| is_call(v, ctx, "Blob", &["valueOf"])),
        _ => false,
    }
}

impl Rule for ApexBadCrypto {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL605",
            name: "ApexBadCrypto",
            category: Category::Security,
            severity: Severity::Error,
            description: "Hardcoded keys or initialization vectors defeat encryption.",
            kinds: &["method_invocation"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        let Some((Some(obj), name)) = call(node, ctx) else {
            return;
        };
        if !eq_ci_ws(obj, "Crypto") {
            return;
        }
        // (key index, iv index)
        let positions: &[(usize, &str)] = match name.to_ascii_lowercase().as_str() {
            "encrypt" | "decrypt" => &[(1, "key"), (2, "initialization vector")],
            "encryptwithmanagediv" | "decryptwithmanagediv" => &[(1, "key")],
            _ => return,
        };
        let a = args(node);
        for &(i, what) in positions {
            if a.get(i).is_some_and(|x| hardcoded_blob(*x, ctx)) {
                ctx.report(a[i], format!("Hardcoded {what} passed to Crypto.{name}"));
            }
        }
    }
}
