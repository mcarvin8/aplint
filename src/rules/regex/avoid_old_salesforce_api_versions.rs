use super::{Builtin, Scope};
use crate::diagnostic::Severity;
use ::regex::Regex;
use std::sync::LazyLock;

pub(super) static RULE: Builtin = Builtin {
    meta: &super::Meta {
        code: "AL904",
        name: "AvoidOldSalesforceApiVersions",
        category: super::Category::Regex,
        severity: Severity::Error,
        description: "Upgrade this Salesforce API version to one released within the past three years.",
        kinds: &[],
    },
    scope: Scope::Xml,
    check,
};

fn check(_path: &str, src: &str, hits: &mut Vec<usize>) {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"<apiVersion>([1-9][0-9]?)(?:\.[0-9])?</apiVersion>").unwrap()
    });
    static LIMIT: LazyLock<u64> = LazyLock::new(|| {
        let elapsed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        limit(elapsed.as_secs() / 86400)
    });
    for caps in VERSION.captures_iter(src) {
        if caps[1].parse::<u64>().unwrap() <= *LIMIT {
            hits.push(caps.get(1).unwrap().start());
        }
    }
}

// Code Analyzer assigns three releases per UTC year, with January in winter.
fn limit(mut days: u64) -> u64 {
    let mut year: u64 = 1970;
    loop {
        let leap = u64::from(year % 4 == 0 && (year % 100 != 0 || year % 400 == 0));
        if days < 365 + leap {
            let season = if days < 31 || days >= 273 + leap {
                2
            } else if days >= 151 + leap {
                1
            } else {
                0
            };
            return year.saturating_sub(2007) * 3 + season;
        }
        days -= 365 + leap;
        year += 1;
    }
}

#[test]
fn release_boundaries() {
    let jan_2024 = 19723;
    for (day, expected) in [
        (30, 53),
        (31, 51),
        (151, 51),
        (152, 52),
        (273, 52),
        (274, 53),
        (366, 56),
    ] {
        assert_eq!(limit(jan_2024 + day), expected);
    }
}
