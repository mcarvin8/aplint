//! Visualforce CPD keeps tag syntax and tokenizes merge expressions separately.
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

#[derive(Clone, Copy)]
enum Mode {
    Text,
    Tag,
    Single,
    Double,
    Expression,
    Comment,
    Cdata,
    Doctype,
}

impl Mode {
    fn pattern(self) -> &'static Regex {
        // Text and attribute patterns find boundaries. The other modes consume
        // one token at a time, including a fallback for incomplete fragments.
        static TEXT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"<!--|<!\[CDATA\[|(?i:<!DOCTYPE|<script)|</|<\?|<|\{!").unwrap()
        });
        static SINGLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"'|\{!").unwrap());
        static DOUBLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""|\{!"#).unwrap());
        static TAG: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\s+|[\w:.-]+|/>|\?>|\{!|(?s:.)").unwrap());
        static EXPR: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"\s+|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|[\p{L}_$][\w:$-]*|[0-9]+(?:\.[0-9]+)?|!=|==|<=|>=|&&|\|\||(?s:.)"#).unwrap()
        });
        static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-->|\r\n|(?s:.)").unwrap());
        static CDATA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\]>|\r\n|(?s:.)").unwrap());
        static DOCTYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w+|\s+|(?s:.)").unwrap());
        match self {
            Self::Text => &TEXT,
            Self::Tag => &TAG,
            Self::Single => &SINGLE,
            Self::Double => &DOUBLE,
            Self::Expression => &EXPR,
            Self::Comment => &COMMENT,
            Self::Cdata => &CDATA,
            Self::Doctype => &DOCTYPE,
        }
    }
}

pub(super) fn tokenize(src: &str, mut emit: impl FnMut(Range<usize>, String)) {
    use Mode::*;
    let mut mode = Text;
    let mut resume = Text;
    let mut offset = 0;
    let mut push = |mode, range: Range<usize>| {
        let text = &src[range.clone()];
        if matches!(mode, Text | Tag | Expression) && text.trim().is_empty() {
            return;
        }
        emit(range, text.replace("\r\n", "\n"));
    };
    while let Some(token) = mode.pattern().find_at(src, offset) {
        if offset < token.start() {
            push(mode, offset..token.start());
        }
        push(mode, token.range());
        offset = token.end();
        mode = match (mode, token.as_str()) {
            (Text | Tag | Single | Double, "{!") => {
                resume = mode;
                Expression
            }
            (Expression, "}") => resume,
            (Text, "<!--") => Comment,
            (Text, "<![CDATA[") => Cdata,
            (Text, s) if s.eq_ignore_ascii_case("<!DOCTYPE") => Doctype,
            (Text, _) => Tag,
            (Tag, "'") => Single,
            (Tag, "\"") => Double,
            (Single | Double, _) => Tag,
            (Tag, ">" | "/>" | "?>") | (Comment, "-->") | (Cdata, "]]>") | (Doctype, ">") => Text,
            _ => mode,
        };
    }
    if offset < src.len() {
        push(mode, offset..src.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images(src: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        tokenize(src, |_, image| tokens.push(image));
        tokens
    }

    #[test]
    fn expressions_return_to_text_or_the_enclosing_quote() {
        assert_eq!(
            images(
                r#"<p id='x{!row.Id}y' title=" {!IF(x >= 1.5, '}', $Label.Err)}!">Hi {!name}.</p>"#
            ),
            [
                "<", "p", "id", "=", "'", "x", "{!", "row", ".", "Id", "}", "y", "'", "title", "=",
                "\"", " ", "{!", "IF", "(", "x", ">=", "1.5", ",", "'}'", ",", "$Label", ".",
                "Err", ")", "}", "!", "\"", ">", "Hi ", "{!", "name", "}", ".", "</", "p", ">"
            ]
        );
    }

    #[test]
    fn markup_and_whitespace() {
        assert_eq!(
            images("<?xml?>\r\n<!DOCTYPE html><script>x={!v};</script>   <c:Item/>"),
            [
                "<?",
                "xml",
                "?>",
                "<!DOCTYPE",
                " ",
                "html",
                ">",
                "<script",
                ">",
                "x=",
                "{!",
                "v",
                "}",
                ";",
                "</",
                "script",
                ">",
                "<",
                "c:Item",
                "/>"
            ]
        );
        assert_eq!(
            images("<!-- a\r\n--><![CDATA[{!x}]]>text"),
            [
                "<!--",
                " ",
                "a",
                "\n",
                "-->",
                "<![CDATA[",
                "{",
                "!",
                "x",
                "}",
                "]]>",
                "text"
            ]
        );
        assert_eq!(images("   <a>\n  </a>  "), ["<", "a", ">", "</", "a", ">"]);
        assert!(images("").is_empty());
        assert_eq!(
            images("<tag name='unfinished"),
            ["<", "tag", "name", "=", "'", "unfinished"]
        );
    }
}
