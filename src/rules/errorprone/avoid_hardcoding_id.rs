use crate::rules::prelude::*;

pub struct AvoidHardcodingId;

/// Matches PMD's pattern: `[a-zA-Z0-9]{5}0[a-zA-Z0-9]{9}([a-zA-Z0-9]{3})?`
/// plus, for 18-char IDs, a valid case-checksum suffix.
pub(crate) fn looks_like_sf_id(s: &str) -> bool {
    let b = s.as_bytes();
    if !(b.len() == 15 || b.len() == 18) || !b.iter().all(u8::is_ascii_alphanumeric) || b[5] != b'0'
    {
        return false;
    }
    if b.len() == 15 {
        return true;
    }
    // Verify the 3-char checksum that encodes the case of the first 15 chars.
    const ALPHA: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ012345";
    (0..3).all(|chunk| {
        let mut flags = 0usize;
        for i in 0..5 {
            if b[chunk * 5 + i].is_ascii_uppercase() {
                flags |= 1 << i;
            }
        }
        ALPHA[flags] == b[15 + chunk]
    })
}

impl Rule for AvoidHardcodingId {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL402",
            name: "AvoidHardcodingId",
            category: Category::ErrorProne,
            severity: Severity::Error,
            description: "Record IDs differ between orgs; hardcoded IDs break across environments.",
            kinds: &["string_literal"],
        }
    }

    fn check(&self, node: Node, ctx: &mut Ctx) {
        if string_value(node, ctx).is_some_and(looks_like_sf_id) {
            let raw = ctx.text(node);
            ctx.report(
                node,
                format!("Hardcoded Salesforce ID {raw}; query or use custom metadata instead"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::looks_like_sf_id;
    #[test]
    fn ids() {
        assert!(looks_like_sf_id("001000000000001"));
        assert!(looks_like_sf_id("001000000000001AAA"));
        assert!(looks_like_sf_id("001A0000000aBcDIAU"));
        assert!(!looks_like_sf_id("001000000000001ZZZ")); // bad checksum
        assert!(!looks_like_sf_id("hello world 123"));
        assert!(!looks_like_sf_id("00100"));
        assert!(!looks_like_sf_id("001001000000001")); // 6th char not '0'
    }
}
