//! XML CPD compares lexical tokens. No DTD loading or entity expansion.
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

pub(super) fn tokenize(src: &str, mut emit: impl FnMut(Range<usize>, String)) {
    // Outside tags, preserve text (even pure indentation) and recognize
    // entity references, comments, CDATA and processing instructions as units.
    static CONTENT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?sx)
            <!--.*?--> | <!\[CDATA\[.*?\]\]> | <\?xml\s | <\?.*?\?>
            | <!DOCTYPE (?: [^>"'\[] | "[^"]*" | '[^']*' | \[.*?\] )* >
            | < | &(?:[\w:.-]+|\#[0-9]+|\#x[0-9a-fA-F]+); | [^<&]+ | .
        "#,
        )
        .unwrap()
    });
    // Quoted values stay intact, including spaces, references and '>'.
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?s)\s+|/>|\?>|"[^"]*"|'[^']*'|[\w:.-]+|."#).unwrap());

    let mut in_tag = false;
    let mut offset = 0;
    loop {
        let lexer = if in_tag { &*TAG } else { &*CONTENT };
        let Some(token) = lexer.find_at(src, offset) else {
            break;
        };
        offset = token.end();
        let text = token.as_str();
        if in_tag {
            if text.trim().is_empty() {
                continue;
            }
            in_tag = !matches!(text, ">" | "/>" | "?>");
        } else {
            if text.starts_with("<!DOCTYPE") {
                continue;
            }
            in_tag =
                text == "<" || text.starts_with("<?xml") && text.ends_with(char::is_whitespace);
        }
        emit(token.range(), text.replace("\r\n", "\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images(src: &str) -> Vec<String> {
        let mut result = Vec::new();
        tokenize(src, |_, image| result.push(image));
        result
    }

    #[test]
    fn declaration_attributes_and_text() {
        assert_eq!(
            images(
                r#"<?xml version = "1.0"?><?xml-stylesheet href="a"?><x:tag data-id='a > b'> A &amp; &#65;&#x41;</x:tag>"#
            ),
            [
                "<?xml ",
                "version",
                "=",
                "\"1.0\"",
                "?>",
                "<?xml-stylesheet href=\"a\"?>",
                "<",
                "x:tag",
                "data-id",
                "=",
                "'a > b'",
                ">",
                " A ",
                "&amp;",
                " ",
                "&#65;",
                "&#x41;",
                "<",
                "/",
                "x:tag",
                ">"
            ]
        );
    }

    #[test]
    fn preserve_content_and_do_not_expand_entities() {
        let src = "<!DOCTYPE a [<!ENTITY v 'value'>]><a>\r\n  <!-- CPD-OFF --><b />&v;<![CDATA[<tag>]]></a>";
        assert_eq!(
            images(src),
            [
                "<",
                "a",
                ">",
                "\n  ",
                "<!-- CPD-OFF -->",
                "<",
                "b",
                "/>",
                "&v;",
                "<![CDATA[<tag>]]>",
                "<",
                "/",
                "a",
                ">"
            ]
        );
        assert_eq!(images("<x/> \n<y"), ["<", "x", "/>", " \n", "<", "y"]);
        assert!(images("").is_empty());
    }
}
