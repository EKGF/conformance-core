//! Paths of a report as text, so that they are compared by their structure and
//! never by the label of a blank node.

use {
    super::{ResultError, report::Facts},
    crate::rdf::Term,
    std::{collections::HashSet, fmt::Write as _},
};

/// Levels of paths inside paths.
const MAX_DEPTH: usize = 100;
/// The most characters of all paths of a report together. A few facts can
/// describe a path without end when its parts are used again and again.
const MAX_TEXT: usize = 64 * 1024 * 1024;

const FIRST: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#first";
const REST: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#rest";
const NIL: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#nil";
const STEPS: [(&str, &str); 5] = [
    (
        "http://www.w3.org/ns/shacl#inversePath",
        "inverse",
    ),
    (
        "http://www.w3.org/ns/shacl#alternativePath",
        "alternative",
    ),
    (
        "http://www.w3.org/ns/shacl#zeroOrMorePath",
        "zero-or-more",
    ),
    (
        "http://www.w3.org/ns/shacl#oneOrMorePath",
        "one-or-more",
    ),
    (
        "http://www.w3.org/ns/shacl#zeroOrOnePath",
        "zero-or-one",
    ),
];

/// Writes the paths of one report.
pub(super) struct PathWriter<'r, 'f> {
    facts:  &'r Facts<'f>,
    left:   usize,
    inside: Vec<&'f Term>,
}

impl<'r, 'f> PathWriter<'r, 'f> {
    pub(super) const fn new(facts: &'r Facts<'f>) -> Self {
        Self { facts, left: MAX_TEXT, inside: Vec::new() }
    }

    /// The path that starts at a blank node.
    pub(super) fn write(
        &mut self,
        path: &'f Term,
    ) -> Result<String, ResultError> {
        let mut text = String::new();
        self.inside.clear();
        self.path(path, &mut text)?;
        self.left -= text.len();
        Ok(text)
    }

    fn path(
        &mut self,
        at: &'f Term,
        text: &mut String,
    ) -> Result<(), ResultError> {
        if text.len() > self.left {
            return Err(ResultError::LongPaths(MAX_TEXT));
        }
        match at {
            Term::Iri(iri) => {
                // Writing to a String can't fail.
                let _ = write!(text, "<{iri}>");
                return if text.len() > self.left {
                    Err(ResultError::LongPaths(MAX_TEXT))
                } else {
                    Ok(())
                };
            },
            Term::Blank(_) => {},
            Term::Literal(_) | Term::Triple(_) => {
                return Err(ResultError::NoPath(at.clone()));
            },
        }
        if self.inside.contains(&at) {
            return Err(ResultError::EndlessPath(at.clone()));
        }
        if self.inside.len() >= MAX_DEPTH {
            return Err(ResultError::DeepPath(MAX_DEPTH));
        }
        self.inside.push(at);
        let mut steps = STEPS.iter().flat_map(|(step, name)| {
            self.facts.values(at, step).map(move |value| (*name, value))
        });
        let is_list = self.facts.values(at, FIRST).next().is_some();
        match (steps.next(), steps.next(), is_list) {
            (Some((name, value)), None, false) => {
                let _ = write!(text, "[{name} ");
                self.path(value, text)?;
                text.push(']');
            },
            (None, None, true) => self.list(at, text)?,
            _ => return Err(ResultError::NoPath(at.clone())),
        }
        self.inside.pop();
        Ok(())
    }

    fn list(
        &mut self,
        mut at: &'f Term,
        text: &mut String,
    ) -> Result<(), ResultError> {
        let mut seen = HashSet::new();
        text.push('(');
        while !matches!(at, Term::Iri(iri) if iri.as_str() == NIL) {
            if !seen.insert(at) {
                return Err(ResultError::EndlessPath(at.clone()));
            }
            let item = self.facts.one(at, FIRST);
            let rest = self.facts.one(at, REST);
            let (Some(item), Some(rest)) = (item, rest) else {
                return Err(ResultError::NoPath(at.clone()));
            };
            if seen.len() > 1 {
                text.push(' ');
            }
            self.path(item, text)?;
            at = rest;
        }
        text.push(')');
        Ok(())
    }
}
