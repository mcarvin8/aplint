//! Recursive descent for method call predicates. Flat boolean chains use
//! vectors so only explicit parentheses and not() consume nesting budget.
use super::{Attribute, Comparison, Predicate, Query, Size, TextTest};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use std::sync::LazyLock;

const MAX_DEPTH: usize = 16;

impl Query {
    pub(crate) fn compile(expression: &str) -> Result<Self> {
        // Include every non-whitespace character. Unknown tokens must cause
        // an error rather than disappearing from an imported predicate.
        static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"'(?:''|[^'])*'|"(?:""|[^"])*"|[\w-]+|//|!=|<=|>=|\S"#).unwrap()
        });
        let tokens: Vec<_> = TOKEN.find_iter(expression).map(|m| m.as_str()).collect();
        let mut parser = Parser(&tokens);
        parser.expect("//")?;
        parser.expect("MethodCallExpression")?;
        let mut filters = Vec::new();
        while parser.take("[") {
            filters.push(parser.or(0)?);
            parser.expect("]")?;
        }
        ensure!(
            parser.0.is_empty(),
            "unexpected tokens after method call selector"
        );
        Ok(Self(filters))
    }
}

struct Parser<'a>(&'a [&'a str]);

impl<'a> Parser<'a> {
    fn next(&mut self) -> Result<&'a str> {
        let (token, rest) = self
            .0
            .split_first()
            .context("incomplete XPath expression")?;
        self.0 = rest;
        Ok(token)
    }

    fn take(&mut self, token: &str) -> bool {
        if self.0.first() == Some(&token) {
            self.0 = &self.0[1..];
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

    fn atom(&mut self, depth: usize) -> Result<Predicate> {
        let token = self.next()?;
        match token {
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
            "count" => {
                self.expect("(")?;
                self.expect("*")?;
                self.expect(")")?;
                self.size(Size::Children)
            }
            "@" if self.take("InputParametersSize") => self.size(Size::Inputs),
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
                    "=" if self.take("(") => {
                        let mut values = vec![self.literal()?];
                        while self.take(",") {
                            values.push(self.literal()?);
                        }
                        self.expect(")")?;
                        TextTest::Equals(values)
                    }
                    "=" => TextTest::Equals(vec![self.literal()?]),
                    _ => bail!("expected = or != for method name"),
                };
                Ok(Predicate::Name(attr, test))
            }
        }
    }

    fn attribute(&mut self, start: &str) -> Result<Attribute> {
        let lower = start == "lower-case";
        if lower {
            self.expect("(")?;
            self.expect("@")?;
        } else {
            ensure!(start == "@", "expected a method name attribute");
        }
        let attr = match (self.next()?, lower) {
            ("MethodName", false) => Attribute::Method,
            ("MethodName", true) => Attribute::LowerMethod,
            ("FullMethodName", false) => Attribute::Full,
            ("FullMethodName", true) => Attribute::LowerFull,
            _ => bail!("expected MethodName or FullMethodName"),
        };
        if lower {
            self.expect(")")?;
        }
        Ok(attr)
    }

    fn literal(&mut self) -> Result<String> {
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
        let n = self
            .next()?
            .parse()
            .context("expected nonnegative integer")?;
        Ok(Predicate::Size(size, op, n))
    }
}
