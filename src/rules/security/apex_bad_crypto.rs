use crate::rules::prelude::*;

pub struct ApexBadCrypto;

/// `Blob.valueOf('literal')`, directly or through a variable.
fn hardcoded_blob(e: Node, ctx: &Ctx, depth: u8) -> bool {
    match e.kind() {
        "method_invocation" => {
            is_call(e, ctx, "Blob", &["valueOf"])
                && args(e)
                    .first()
                    .is_some_and(|a| a.kind() == "string_literal")
        }
        "identifier" if depth < 4 => find_var(e, ctx.text(e), ctx)
            .and_then(|v| v.value)
            .is_some_and(|v| hardcoded_blob(v, ctx, depth + 1)),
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
            if a.get(i).is_some_and(|x| hardcoded_blob(*x, ctx, 0)) {
                ctx.report(a[i], format!("Hardcoded {what} passed to Crypto.{name}"));
            }
        }
    }
}
