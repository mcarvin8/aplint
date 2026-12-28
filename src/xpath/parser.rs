//! Flat boolean chains use vectors. Groups, negation and path steps
//! share a nesting budget, and each step restricts the available attributes.
use super::Property;
use super::{Attribute, Comparison, Predicate, Query, Scope, Size, Step, TextTest};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};
type Properties = BTreeMap<String, Property>;

const MAX_DEPTH: usize = 16;

impl Query {
    pub(crate) fn compile(
        expression: &str,
        properties: &Properties,
        message: Option<&str>,
    ) -> Result<Self> {
        static NAME: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_-]*$").unwrap());
        for key in properties.keys() {
            ensure!(
                NAME.is_match(key) && key != "xpath",
                "invalid XPath property name {key}"
            );
        }
        // Include every non-whitespace character. Unknown tokens must cause
        // an error rather than disappearing from an imported predicate.
        static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"'(?:''|[^'])*'|"(?:""|[^"])*"|[\w-]+|::|//|!=|<=|>=|\S"#).unwrap()
        });
        let tokens: Vec<_> = TOKEN.find_iter(expression).map(|m| m.as_str()).collect();
        let mut parser = Parser {
            properties,
            tokens: &tokens,
            scope: Scope::Call,
            in_sibling: false,
        };
        parser.expect("//")?;
        let mut filters = Vec::new();
        parser.scope = match parser.next()? {
            "SoqlExpression" => Scope::Soql,
            "LiteralExpression" => parser.string_literal_scope()?,
            "MethodCallExpression" => Scope::Call,
            "UserClass" => Scope::Class,
            "ModifierNode" => {
                parser.expect("/")?;
                parser.expect("Annotation")?;
                Scope::Annotation
            }
            "UserTrigger" if parser.take("/") => {
                parser.expect("Method")?;
                filters.push(Predicate::Flag(super::Flag::TriggerMethod, true));
                Scope::Method
            }
            "Annotation" => Scope::Annotation,
            "UserTrigger" => Scope::Trigger,
            "Method" => Scope::Method,
            "ReturnStatement" => Scope::Return,
            "VariableDeclarationStatements" => Scope::Variables,
            other => bail!("unsupported XPath selector {other}"),
        };
        while parser.take("[") {
            filters.push(parser.or(0)?);
            parser.expect("]")?;
        }
        ensure!(
            parser.tokens.is_empty(),
            "unexpected tokens after XPath selector"
        );
        Ok(Self {
            message: message
                .map(|s| super::message::Message::compile(s, properties))
                .transpose()?,
            root: parser.scope,
            filters,
        })
    }
}

struct Parser<'a> {
    properties: &'a Properties,
    tokens: &'a [&'a str],
    scope: Scope,
    in_sibling: bool,
}

impl<'a> Parser<'a> {
    fn next(&mut self) -> Result<&'a str> {
        let (token, rest) = self
            .tokens
            .split_first()
            .context("incomplete XPath expression")?;
        self.tokens = rest;
        Ok(token)
    }

    fn take(&mut self, token: &str) -> bool {
        if self.tokens.first() == Some(&token) {
            self.tokens = &self.tokens[1..];
            return true;
        }
        false
    }

    fn expect(&mut self, token: &str) -> Result<()> {
        ensure!(self.take(token), "expected {token:?}");
        Ok(())
    }

    fn or(&mut self, depth: usize) -> Result<Predicate> {
        let first = self.and(depth)?;
        if !self.take("or") {
            return Ok(first);
        }
        let mut terms = vec![first, self.and(depth)?];
        while self.take("or") {
            terms.push(self.and(depth)?);
        }
        Ok(Predicate::Or(terms))
    }

    fn and(&mut self, depth: usize) -> Result<Predicate> {
        let first = self.atom(depth)?;
        if !self.take("and") {
            return Ok(first);
        }
        let mut terms = vec![first, self.atom(depth)?];
        while self.take("and") {
            terms.push(self.atom(depth)?);
        }
        Ok(Predicate::And(terms))
    }

    fn property(&mut self) -> Result<&'a Property> {
        let name = self.next()?;
        self.properties
            .get(name)
            .with_context(|| format!("unknown XPath property ${name}"))
    }

    fn boolean(&mut self) -> Result<bool> {
        match self.property()? {
            Property::Boolean(value) => Ok(*value),
            _ => bail!("expected boolean property"),
        }
    }

    // Consume the mandatory type guard before accepting any other filters.
    fn string_literal_scope(&mut self) -> Result<Scope> {
        for token in ["[", "@", "String", "=", "true", "(", ")", "]"] {
            self.expect(token)?;
        }
        Ok(Scope::StringLiteral)
    }

    fn atom(&mut self, depth: usize) -> Result<Predicate> {
        let token = self.next()?;
        if let ("@", Some(&key)) = (token, self.tokens.first())
            && let Some(flag) = self.scope.flag(key)
        {
            self.next()?;
            let equal = match self.next()? {
                "=" => true,
                "!=" => false,
                _ => bail!("expected = or != for boolean attribute"),
            };
            let value = if self.take("$") {
                self.boolean()?
            } else {
                let value = match self.next()? {
                    "true" => true,
                    "false" => false,
                    _ => bail!("expected true() or false()"),
                };
                self.expect("(")?;
                self.expect(")")?;
                value
            };
            return Ok(Predicate::Flag(flag, value == equal));
        }
        match token {
            "$" => Ok(Predicate::Constant(self.boolean()?)),
            "(" | "not" => {
                ensure!(depth < MAX_DEPTH, "XPath nesting exceeds {MAX_DEPTH}");
                let negate = token == "not";
                if negate {
                    self.expect("(")?;
                }
                let term = self.or(depth + 1)?;
                self.expect(")")?;
                Ok(if negate {
                    Predicate::Not(Box::new(term))
                } else {
                    term
                })
            }
            "preceding-sibling" | "following-sibling" | "descendant" | "ancestor"
            | "LiteralExpression" | "ModifierNode" | "Annotation" | "Method" => {
                self.path(token, depth)
            }
            "." => {
                self.expect("/")?;
                let step = self.next()?;
                self.path(step, depth)
            }
            "count" => {
                self.expect("(")?;
                let scope = self.scope;
                let size = match scope {
                    Scope::Call if self.take("*") => Size::Children,
                    Scope::Call => {
                        for token in [
                            ".",
                            "/",
                            "ReferenceExpression",
                            "/",
                            "following-sibling",
                            "::",
                            "*",
                        ] {
                            self.expect(token)?;
                        }
                        Size::ReferenceSiblings
                    }
                    Scope::Method => {
                        for token in [".", "//", "ReturnStatement"] {
                            self.expect(token)?;
                        }
                        Size::Returns
                    }
                    _ => bail!("unsupported count context"),
                };
                self.expect(")")?;
                self.size(size)
            }
            "@" if self.scope == Scope::Call && self.take("InputParametersSize") => {
                self.size(Size::Inputs)
            }
            "matches" => {
                self.expect("(")?;
                let start = self.next()?;
                let attr = self.attribute(start)?;
                self.expect(",")?;
                let pattern = self.pattern()?;
                let flags = if self.take(",") {
                    self.literal()?
                } else {
                    String::new()
                };
                self.expect(")")?;
                Ok(Predicate::Name(
                    attr,
                    TextTest::Matches(Box::new(compile_pattern(&pattern, &flags)?)),
                ))
            }
            "contains" | "starts-with" | "ends-with" => {
                self.expect("(")?;
                let start = self.next()?;
                let attr = self.attribute(start)?;
                self.expect(",")?;
                let literal = self.literal()?;
                self.expect(")")?;
                let test = match token {
                    "contains" => TextTest::Contains(literal),
                    "starts-with" => TextTest::Prefix(literal),
                    _ => TextTest::Suffix(literal),
                };
                Ok(Predicate::Name(attr, test))
            }
            _ => {
                let attr = self.attribute(token)?;
                let test = match self.next()? {
                    "!=" => TextTest::Different(self.literal()?),
                    "=" if self.take("$") => match self.property()? {
                        Property::Strings(values) => TextTest::Equals(values.clone()),
                        Property::Text(value) => TextTest::Equals(vec![value.clone()]),
                        _ => bail!("expected string or string list property"),
                    },
                    "=" if self.take("(") => {
                        let mut values = vec![self.literal()?];
                        while self.take(",") {
                            values.push(self.literal()?);
                        }
                        self.expect(")")?;
                        TextTest::Equals(values)
                    }
                    "=" => TextTest::Equals(vec![self.literal()?]),
                    _ => bail!("expected = or != for string attribute"),
                };
                Ok(Predicate::Name(attr, test))
            }
        }
    }

    fn path(&mut self, token: &str, depth: usize) -> Result<Predicate> {
        ensure!(depth < MAX_DEPTH, "XPath nesting exceeds {MAX_DEPTH}");
        let (step, target) = match (self.scope, token) {
            (Scope::Method | Scope::Class, "descendant") => {
                for token in ["::", "ModifierNode", "/", "Annotation"] {
                    self.expect(token)?;
                }
                (
                    if self.scope == Scope::Class {
                        Step::ClassAnnotation
                    } else {
                        Step::DescendantAnnotation
                    },
                    Scope::Annotation,
                )
            }
            (scope, "preceding-sibling" | "following-sibling") => {
                ensure!(!self.in_sibling, "nested sibling axes are unsupported");
                self.expect("::")?;
                let target = match (scope, self.next()?) {
                    (Scope::Method, "Method") => Scope::Method,
                    (Scope::Return | Scope::Variables, "ReturnStatement") => Scope::Return,
                    (Scope::Return | Scope::Variables, "VariableDeclarationStatements") => {
                        Scope::Variables
                    }
                    _ => bail!("unsupported sibling"),
                };
                let nearest = self.tokens.starts_with(&["[", "1", "]"]);
                if nearest {
                    self.tokens = &self.tokens[3..];
                }
                (
                    Step::Sibling {
                        preceding: token == "preceding-sibling",
                        target,
                        nearest,
                    },
                    target,
                )
            }
            (
                Scope::Call
                | Scope::Soql
                | Scope::StringLiteral
                | Scope::Return
                | Scope::Variables
                | Scope::Method
                | Scope::Class
                | Scope::EnclosingClass,
                "ancestor",
            ) => {
                self.expect("::")?;
                match self.next()? {
                    "UserClass" => {
                        let nearest = self.tokens.starts_with(&["[", "1", "]"]);
                        if nearest {
                            self.tokens = &self.tokens[3..];
                        }
                        (
                            if nearest {
                                Step::NearestClass
                            } else {
                                Step::AncestorClass
                            },
                            Scope::EnclosingClass,
                        )
                    }
                    "Method"
                        if matches!(
                            self.scope,
                            Scope::Call
                                | Scope::Soql
                                | Scope::StringLiteral
                                | Scope::Return
                                | Scope::Variables
                        ) =>
                    {
                        (Step::AncestorMethod, Scope::Method)
                    }
                    _ => bail!("unsupported ancestor"),
                }
            }
            (Scope::Call, "LiteralExpression") => {
                (Step::StringArgument, self.string_literal_scope()?)
            }
            (Scope::Class, "Method") => (Step::Method, Scope::Method),
            (Scope::Class | Scope::EnclosingClass | Scope::Method, "ModifierNode") => {
                (Step::Modifiers, Scope::Modifiers)
            }
            (Scope::Modifiers, "Annotation") => (Step::Annotation, Scope::Annotation),
            _ => bail!("unsupported XPath step {token}"),
        };
        // Inside an enclosing class, allow only an existence test for
        // another ancestor. This keeps navigation bounded on deep trees.
        if self.scope == Scope::EnclosingClass && token == "ancestor" {
            return Ok(Predicate::Exists(step, Vec::new()));
        }
        let parent = self.scope;
        let in_sibling = self.in_sibling;
        if matches!(step, Step::Sibling { .. }) {
            self.in_sibling = true;
        }
        self.scope = target;
        let mut filters = Vec::new();
        while self.take("[") {
            filters.push(self.or(depth + 1)?);
            self.expect("]")?;
        }
        if self.take("/") {
            let step = self.next()?;
            filters.push(self.path(step, depth + 1)?);
        }
        self.scope = parent;
        self.in_sibling = in_sibling;
        Ok(Predicate::Exists(step, filters))
    }

    fn attribute(&mut self, start: &str) -> Result<Attribute> {
        let lower = start == "lower-case";
        if lower {
            self.expect("(")?;
            self.expect("@")?;
        } else {
            ensure!(start == "@", "expected a string attribute");
        }
        let attr = match (self.scope, self.next()?) {
            (Scope::Soql, "Query")
            | (Scope::StringLiteral, "Image")
            | (Scope::Call, "MethodName")
            | (Scope::Class | Scope::EnclosingClass, "SimpleName" | "Image")
            | (Scope::Method, "Image")
            | (Scope::Annotation, "Name" | "Image") => {
                if lower {
                    Attribute::LowerName
                } else {
                    Attribute::Name
                }
            }
            (Scope::Call, "FullMethodName") => {
                if lower {
                    Attribute::LowerFull
                } else {
                    Attribute::Full
                }
            }
            (Scope::Annotation, "RawName") | (Scope::Trigger, "SimpleName" | "Image") => {
                if lower {
                    Attribute::LowerRaw
                } else {
                    Attribute::Raw
                }
            }
            _ => bail!("unsupported attribute for {:?}", self.scope),
        };
        if lower {
            self.expect(")")?;
        }
        Ok(attr)
    }

    // Pattern construction is constant at configuration time. Do not evaluate
    // arbitrary function trees or reparse a property as XPath.
    fn pattern(&mut self) -> Result<String> {
        if !self.take("concat") {
            return self.literal();
        }
        self.expect("(")?;
        let mut result = self.literal()?;
        self.expect(",")?;
        loop {
            if self.take("string-join") {
                self.expect("(")?;
                self.expect("$")?;
                let Property::Strings(values) = self.property()? else {
                    bail!("expected string list property")
                };
                self.expect(",")?;
                let separator = self.literal()?;
                ensure!(separator == "|", "expected | as pattern separator");
                self.expect(")")?;
                result.push_str(&values.join(&separator));
            } else {
                result.push_str(&self.literal()?);
            }
            if !self.take(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(result)
    }

    fn literal(&mut self) -> Result<String> {
        if self.take("$") {
            return match self.property()? {
                Property::Text(value) => Ok(value.clone()),
                _ => bail!("expected string property"),
            };
        }
        let s = self.next()?;
        let quote = s.chars().next().unwrap();
        ensure!(matches!(quote, '\'' | '"'), "expected quoted string");
        let inner = s
            .strip_prefix(quote)
            .and_then(|s| s.strip_suffix(quote))
            .context("unterminated string")?;
        Ok(inner.replace(&format!("{quote}{quote}"), &quote.to_string()))
    }

    fn size(&mut self, size: Size) -> Result<Predicate> {
        let op = match self.next()? {
            "=" => Comparison::Eq,
            "!=" => Comparison::Ne,
            "<" => Comparison::Lt,
            "<=" => Comparison::Le,
            ">" => Comparison::Gt,
            ">=" => Comparison::Ge,
            _ => bail!("expected numeric comparison"),
        };
        let n = if self.take("$") {
            let Property::Integer(value) = self.property()? else {
                bail!("expected integer property")
            };
            usize::try_from(*value).context("expected nonnegative integer property")?
        } else {
            self.next()?
                .parse()
                .context("expected nonnegative integer")?
        };
        Ok(Predicate::Size(size, op, n))
    }
}

// XPath's XML Schema regex dialect differs from Rust's for character
// classes, escapes and group extensions. Accept a common naming subset.
fn compile_pattern(pattern: &str, flags: &str) -> Result<Regex> {
    ensure!(matches!(flags, "" | "i"), "unsupported matches() flags");
    for extension in ["(?", "[[:", "&&", "~~", "--", "-[", "||"] {
        ensure!(
            !pattern.contains(extension),
            "unsupported matches() syntax {extension}"
        );
    }
    let mut translated = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let escaped = chars.next().context("incomplete matches() escape")?;
            if escaped == 's' {
                // XPath whitespace excludes nonbreaking spaces and other Unicode separators.
                translated.push_str(r"[ \t\r\n]");
                continue;
            }
            translated.push(c);
            translated.push(escaped);
            ensure!(
                r"\.|-^?*+{}()[]$".contains(escaped),
                "unsupported matches() escape"
            );
        } else {
            translated.push(c);
        }
    }
    regex::RegexBuilder::new(&translated)
        .case_insensitive(flags == "i")
        .build()
        .context("invalid matches() pattern")
}
