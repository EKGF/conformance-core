//! A term as Turtle writes it, on one line.
//!
//! The short forms and the single quotes are rewritten into N-Triples, and the
//! strict reader of `rdf` does the rest.

use {
    super::FormatError,
    crate::rdf::{self, Term},
};

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

pub(super) fn read(cell: &str) -> Result<Term, FormatError> {
    let line = Rewriter { rest: cell, line: String::new() }.run()?;
    rdf::read_term(&line)
        .map_err(|error| FormatError::Wrong(format!("in {cell:?}: {error}")))
}

struct Rewriter<'c> {
    rest: &'c str,
    line: String,
}

impl Rewriter<'_> {
    fn run(mut self) -> Result<String, FormatError> {
        while let Some(first) = self.rest.chars().next() {
            if self.copy("<<(") || self.copy(")>>") || self.copy(" ") {
                continue;
            }
            match first {
                '<' => self.copy_to(|c| c == '>', 1),
                '"' | '\'' => self.quoted(first)?,
                '_' | '@' | '^' => {
                    let ends = |c| c == ' ' || c == '<';
                    self.copy_to(ends, 0);
                },
                _ => self.short()?,
            }
        }
        Ok(self.line)
    }

    fn copy(&mut self, text: &str) -> bool {
        let Some(rest) = self.rest.strip_prefix(text) else {
            return false;
        };
        self.line.push_str(text);
        self.rest = rest;
        true
    }

    /// Copies up to a character, and so many more.
    fn copy_to(&mut self, ends: impl Fn(char) -> bool, more: usize) {
        let end = self.rest.find(ends).map_or(self.rest.len(), |at| at + more);
        let (part, rest) = self.rest.split_at(end);
        self.line.push_str(part);
        self.rest = rest;
    }

    fn quoted(&mut self, quote: char) -> Result<(), FormatError> {
        self.line.push('"');
        let mut rest = self.rest[1..].chars();
        loop {
            match rest.next() {
                None => {
                    return Err(FormatError::wrong("a text has no end"));
                },
                Some(c) if c == quote => break,
                Some('"') => self.line.push_str("\\\""),
                Some('\\') => {
                    self.line.push('\\');
                    self.line.extend(rest.next());
                },
                Some(c) => self.line.push(c),
            }
        }
        self.line.push('"');
        self.rest = rest.as_str();
        Ok(())
    }

    /// A number or a boolean without quotes.
    fn short(&mut self) -> Result<(), FormatError> {
        let end = [self.rest.find(' '), self.rest.find(")>>")]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        let Some(datatype) = short_form(word) else {
            return Err(FormatError::Wrong(format!("{word:?} is no term")));
        };
        for part in ["\"", word, "\"^^<", XSD, datatype, ">"] {
            self.line.push_str(part);
        }
        self.rest = rest;
        Ok(())
    }
}

/// The datatype of a short form in Turtle.
fn short_form(word: &str) -> Option<&'static str> {
    if matches!(word, "true" | "false") {
        return Some("boolean");
    }
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let number = word.strip_prefix(['+', '-']).unwrap_or(word);
    let (number, exponent) = match number.split_once(['e', 'E']) {
        None => (number, None),
        Some((number, exponent)) => (number, Some(exponent)),
    };
    let (whole, part) = match number.split_once('.') {
        None => (number, None),
        Some((whole, part)) => (whole, Some(part)),
    };
    if !digits(whole) || !part.is_none_or(digits) {
        return None;
    }
    let some = !whole.is_empty() || part.is_some_and(|part| !part.is_empty());
    match (exponent, part) {
        (Some(exponent), _) => {
            let exponent =
                exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
            (some && !exponent.is_empty() && digits(exponent))
                .then_some("double")
        },
        (None, Some(part)) => (!part.is_empty()).then_some("decimal"),
        (None, None) => some.then_some("integer"),
    }
}
