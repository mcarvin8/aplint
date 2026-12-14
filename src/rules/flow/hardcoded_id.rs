use crate::flow::{FlowCtx, descendants, name, tag};
use crate::rules::prelude::*;

pub struct HardcodedId;

/// Flow Scanner's `^[a-zA-Z0-9]{5}0[a-zA-Z0-9]{9}(?:[A-Z0-5]{3})?$`, with an
/// 18-character id's suffix checked against its first 15 characters.
pub(crate) fn is_salesforce_id(s: &str) -> bool {
    // Python's `$` also matches before a final newline.
    let s = s.strip_suffix('\n').unwrap_or(s);
    let b = s.as_bytes();
    if !(b.len() == 15 || b.len() == 18)
        || !b[..15].iter().all(u8::is_ascii_alphanumeric)
        || b[5] != b'0'
    {
        return false;
    }
    if b.len() == 15 {
        return true;
    }
    b[15..]
        .iter()
        .all(|c| matches!(c, b'A'..=b'Z' | b'0'..=b'5'))
        && b[15..] == suffix(&b[..15])
}

/// The case-encoding suffix of a 15-character id.
fn suffix(id: &[u8]) -> [u8; 3] {
    const CHARS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ012345";
    let mut bits = 0usize;
    for (i, c) in id.iter().enumerate() {
        if c.is_ascii_uppercase() {
            bits |= 1 << i;
        }
    }
    [
        CHARS[bits & 0x1F],
        CHARS[(bits >> 5) & 0x1F],
        CHARS[bits >> 10],
    ]
}

impl Rule for HardcodedId {
    fn meta(&self) -> &'static Meta {
        &Meta {
            code: "AL704",
            name: "HardcodedId",
            category: Category::Flow,
            severity: Severity::Warning,
            description: "Hardcoded record ids differ between orgs, so the flow can't be distributed or deployed safely.",
            kinds: &[],
        }
    }

    fn check_flow(&self, ctx: &mut FlowCtx) {
        let flow = ctx.flow;
        // Each top-level element but processMetadataValues, and every
        // <stringValue> in it (itself included).
        for top in flow.root().children().filter(|n| n.is_element()) {
            if tag(top) == "processMetadataValues" {
                continue;
            }
            let own = (tag(top) == "stringValue").then_some(top);
            for sv in own.into_iter().chain(descendants(top, "stringValue")) {
                let Some(id) = sv.text().filter(|t| is_salesforce_id(t)) else {
                    continue;
                };
                let el = name(top).unwrap_or(tag(top));
                ctx.report(sv, format!("Hardcoded id '{}' in {el}", id.trim_end()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        assert!(is_salesforce_id("001000000000001"));
        assert!(is_salesforce_id("001000000000001AAA"));
        assert!(is_salesforce_id("001000000000001\n"));
        // The suffix encodes which of the first 15 characters are uppercase.
        assert!(is_salesforce_id("001A00000000001IAA"));
        assert!(!is_salesforce_id("001A00000000001AAA"));
        assert!(!is_salesforce_id("00100000000000"));
        assert!(!is_salesforce_id("001011111111111"));
        assert!(!is_salesforce_id("00110000000000-"));
        assert!(!is_salesforce_id(" 001000000000001"));
        assert!(!is_salesforce_id("001000000000001aaa"));
    }
}
