//! Lexical CPD tokens for scripts, independent of LWC and Aura lint selection.
use super::Language;
use regex::{Match, Regex};
use std::sync::LazyLock;

fn lexer(extra: &str) -> Regex {
    Regex::new(&format!(
        r#"(?x)
        {extra}
        | \s+ | //[^\r\n\u2028\u2029]* | (?s:/\*.*?\*/)
        | "(?:\\(?s:.)|[^"\\])*" | '(?:\\(?s:.)|[^'\\])*'
        | [\p{{ID_Start}}_$][\p{{ID_Continue}}$\u200c\u200d]*
        | 0[xX][a-fA-F0-9]+ | (?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?
        | >>>= | >>> | >>= | <<= | >> | << | === | !== | == | !=
        | \+\+ | -- | && | \|\| | [-+*/%&|^<>]= | (?s:.)
    "#
    ))
    .expect("valid script token pattern")
}

// A slash after an expression normally means division. After an operator,
// opening delimiter or return keyword it can start a regular expression.
fn allows_regex(previous: &str) -> bool {
    matches!(
        previous,
        "" | "return"
            | "throw"
            | "case"
            | "typeof"
            | "void"
            | "delete"
            | "yield"
            | "await"
            | "in"
            | "of"
            | "instanceof"
            | "new"
            | "else"
            | "do"
            | "/="
            | "/"
    ) || (!matches!(previous, "++" | "--")
        && previous.starts_with(|c: char| "([{,;:=?!&|+-*%^~<>".contains(c)))
}

pub(super) fn tokenize<'a>(
    src: &'a str,
    language: Language,
    mut emit: impl FnMut(Match<'a>, bool),
) {
    // PMD ECMAScript treats a template as a single token and splits => and ...
    // TypeScript emits template characters, escapes and interpolation boundaries.
    static JS: LazyLock<Regex> = LazyLock::new(|| lexer(r"`(?:\\(?s:.)|[^`\\])*`"));
    static TS: LazyLock<Regex> = LazyLock::new(|| lexer(r"=> | \.\.\. | 0[bB][01]+ | 0[oO][0-7]+"));
    static TEMPLATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\\.|\$\{|.").unwrap());
    static REGEX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"/(?:\\[^\r\n]|\[(?:\\[^\r\n]|[^\]\\\r\n])*\]|[^/\\\[\r\n])+/[a-zA-Z]*")
            .unwrap()
    });
    let lexer = match language {
        Language::Javascript => &*JS,
        Language::Typescript => &*TS,
        Language::Apex | Language::Html | Language::Visualforce | Language::Xml => unreachable!(),
    };
    let mut offset = 0;
    let mut previous = "";
    let mut template = false;
    // In a TypeScript interpolation, only the matching closing brace resumes text.
    let mut braces = Vec::new();
    while offset < src.len() {
        if template {
            let token = TEMPLATE.find_at(src, offset).unwrap();
            match token.as_str() {
                "`" => template = false,
                "${" => {
                    braces.push(true);
                    template = false;
                }
                _ => {}
            }
            previous = token.as_str();
            offset = token.end();
            emit(token, false);
            continue;
        }
        let mut token = lexer.find_at(src, offset).unwrap();
        let text = token.as_str();
        offset = token.end();
        if text.starts_with(char::is_whitespace) {
            continue;
        }
        if text.starts_with("//") || text.starts_with("/*") {
            emit(token, true);
            continue;
        }
        match text {
            "`" if language == Language::Typescript => template = true,
            "{" if !braces.is_empty() => braces.push(false),
            "}" => template = braces.pop().unwrap_or(false),
            "/" | "/=" if allows_regex(previous) => {
                if let Some(literal) = REGEX
                    .find_at(src, token.start())
                    .filter(|m| m.start() == token.start())
                {
                    token = literal;
                    offset = token.end();
                }
            }
            _ => {}
        }
        previous = token.as_str();
        emit(token, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{Javascript as JS, Typescript as TS};

    fn tokens(src: &str, language: Language) -> Vec<&str> {
        let mut result = Vec::new();
        tokenize(src, language, |token, comment| {
            if !comment {
                result.push(token.as_str());
            }
        });
        result
    }

    #[test]
    fn pmd_script_operators_and_literals() {
        let src = "v => [...v, `Hi ${v}`, 0b11, 0o7]";
        assert_eq!(
            tokens(src, JS),
            [
                "v",
                "=",
                ">",
                "[",
                ".",
                ".",
                ".",
                "v",
                ",",
                "`Hi ${v}`",
                ",",
                "0",
                "b11",
                ",",
                "0",
                "o7",
                "]"
            ]
        );
        assert_eq!(
            tokens(src, TS),
            [
                "v", "=>", "[", "...", "v", ",", "`", "H", "i", " ", "${", "v", "}", "`", ",",
                "0b11", ",", "0o7", "]"
            ]
        );
        for lang in [JS, TS] {
            assert_eq!(
                tokens(r#"@api $x = '/*' /* ignored */ + "//" // ignored"#, lang),
                ["@", "api", "$x", "=", "'/*'", "+", "\"//\""]
            );
            assert_eq!(
                tokens("a?.b ?? 0xFF + 1.2e-3 !== .25", lang),
                [
                    "a", "?", ".", "b", "?", "?", "0xFF", "+", "1.2e-3", "!==", ".25"
                ]
            );
        }
    }

    #[test]
    fn nested_template_expressions() {
        assert_eq!(
            tokens(r#"`a${ {x: `b${v}`}.x } c\n`"#, TS),
            [
                "`", "a", "${", "{", "x", ":", "`", "b", "${", "v", "}", "`", "}", ".", "x", "}",
                " ", "c", r"\n", "`"
            ]
        );
    }

    #[test]
    fn regex_and_division() {
        for lang in [JS, TS] {
            assert_eq!(
                tokens(r"return /* test */ /[a/]+\/b/gi.test(v)", lang),
                ["return", r"/[a/]+\/b/gi", ".", "test", "(", "v", ")"]
            );
            assert_eq!(
                tokens("x++ / y / 2; a /= 2; b / c / 3", lang),
                [
                    "x", "++", "/", "y", "/", "2", ";", "a", "/=", "2", ";", "b", "/", "c", "/",
                    "3"
                ]
            );
            assert_eq!(
                tokens("x = /x/; y = /=/;", lang),
                ["x", "=", "/x/", ";", "y", "=", "/=/", ";"]
            );
        }
    }
}
