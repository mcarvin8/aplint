//! PMD HTML compares node names and intervening text, including whitespace.
//! Keep the source span of each whole tag even when attributes differ.
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

fn text_image(text: &str) -> String {
    static ENTITY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"&(#(?:[xX][0-9a-fA-F]+|[0-9]+)|amp|quot|apos|lt|gt|nbsp);").unwrap()
    });
    ENTITY
        .replace_all(text, |c: &regex::Captures| {
            let ch = match &c[1] {
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                "lt" => '<',
                "gt" => '>',
                "nbsp" => '\u{a0}',
                number => {
                    let digits = &number[1..];
                    let value = match digits.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16),
                        None => digits.parse(),
                    };
                    value
                        .ok()
                        .and_then(char::from_u32)
                        .unwrap_or(char::REPLACEMENT_CHARACTER)
                }
            };
            ch.to_string()
        })
        .replace("\r\n", "\n")
}

pub(super) fn tokenize(src: &str, mut emit: impl FnMut(Range<usize>, String)) {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|<\?.*?\?>|<(![a-zA-Z]+|/?[a-zA-Z][^\s/<>]*)(?:[^<>"']|"[^"]*"|'[^']*')*>"#).unwrap()
    });
    static SCRIPT_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</script\s*>").unwrap());
    static STYLE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</style\s*>").unwrap());

    if src.is_empty() {
        return;
    }
    // A zero-width root marks the start without consuming any source text.
    emit(0..0, "#document".into());
    let mut start = 0;
    while let Some(tag) = TAG.captures_at(src, start) {
        let whole = tag.get(0).unwrap();
        if start < whole.start() {
            emit(start..whole.start(), text_image(&src[start..whole.start()]));
        }
        start = whole.end();
        let image = match tag.get(1).map(|name| name.as_str()) {
            Some(name) if name.starts_with('!') => "#doctype",
            Some(name) => name,
            None if whole.as_str().starts_with("<!--") => "#comment",
            None if whole.as_str().starts_with("<?") => "#declaration",
            None => "#cdata",
        };
        emit(whole.range(), image.into());
        if whole.as_str().ends_with("/>") {
            continue;
        }
        // Inline JS and CSS are raw text, even if they contain apparent tags.
        let close = if image.eq_ignore_ascii_case("script") {
            &*SCRIPT_END
        } else if image.eq_ignore_ascii_case("style") {
            &*STYLE_END
        } else {
            continue;
        };
        let end = close.find_at(src, start).map_or(src.len(), |m| m.start());
        if start < end {
            emit(start..end, src[start..end].replace("\r\n", "\n"));
        }
        start = end;
    }
    if start < src.len() {
        emit(start..src.len(), text_image(&src[start..]));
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
    fn names_text_and_attributes() {
        let source = r#"<template lwc:if={show}>
  <aura:button label="a > b" disabled/> Hi {name}<!-- note --></template>"#;
        assert_eq!(
            images(source),
            [
                "#document",
                "template",
                "\n  ",
                "aura:button",
                " Hi {name}",
                "#comment",
                "/template"
            ]
        );
        assert_eq!(
            images("<?xml version='1.0'?><!DOCTYPE html><![CDATA[<x>]]><DIV a='>'>a < b</DIV>!"),
            [
                "#document",
                "#declaration",
                "#doctype",
                "#cdata",
                "DIV",
                "a < b",
                "/DIV",
                "!"
            ]
        );
        assert!(images("").is_empty());
    }

    #[test]
    fn decode_once_and_normalize_newlines() {
        assert_eq!(
            text_image("&amp;lt; &lt;&gt;&quot;&apos;&nbsp;&#65;&#x42;&#X43;\r\n"),
            "&lt; <>\"'\u{a0}ABC\n"
        );
        assert_eq!(text_image("&#xD800;&other;"), "\u{fffd}&other;");
    }

    #[test]
    fn raw_elements_and_incomplete_fragments() {
        assert_eq!(
            images("<script src='x'/><DIV/><SCRIPT>let s='<br>';</SCRIPT><style>/* <b> */</style>"),
            [
                "#document",
                "script",
                "DIV",
                "SCRIPT",
                "let s='<br>';",
                "/SCRIPT",
                "style",
                "/* <b> */",
                "/style"
            ]
        );
        assert_eq!(
            images("<script></script><style><b>"),
            ["#document", "script", "/script", "style", "<b>"]
        );
        assert_eq!(images("before <broken"), ["#document", "before <broken"]);
    }
}
