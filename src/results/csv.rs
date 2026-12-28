//! The CSV format of results.
//!
//! CSV loses what kind of term a value is. So the rows are compared as text,
//! except that the label of a blank node may differ.

use {
    super::{
        FormatError,
        result_set::{ResultSet, blank},
    },
    crate::rdf::{ComparisonError, ComparisonLimit, Literal, Term, TripleTerm},
};

pub(super) fn read(
    text: &str,
    limit: ComparisonLimit,
) -> Result<ResultSet, FormatError> {
    let mut records = Records { rest: text, line: 1, most: limit.facts };
    let head = records.next()?.ok_or_else(|| {
        FormatError::wrong("it needs a first line with the variables")
    })?;
    // `SELECT *` without a variable gives an empty line.
    let head = if head == [""] { Vec::new() } else { head };
    let mut result = ResultSet::new(head.clone(), limit)?;
    let columns = head
        .iter()
        .map(|name| result.column(name))
        .collect::<Result<Vec<_>, _>>()?;
    loop {
        let line = records.line;
        let Some(mut record) = records.next()? else {
            result.number();
            return Ok(result);
        };
        if head.is_empty() && record == [""] {
            record.clear();
        }
        if record.len() != head.len() {
            return Err(FormatError::Wrong(format!(
                "{} fields and not {}",
                record.len(),
                head.len()
            ))
            .at_line(line));
        }
        // An empty field can be an empty text or no value: nobody can tell.
        let cells = columns.iter().copied();
        let values = record.iter().map(|field| value(field));
        result.add_row(cells.zip(values).collect(), None)?;
    }
}

/// The records of RFC 4180. CR LF and LF both end a line.
struct Records<'t> {
    rest: &'t str,
    line: usize,
    /// The most fields of a record.
    most: usize,
}

impl Records<'_> {
    fn next(&mut self) -> Result<Option<Vec<String>>, FormatError> {
        if self.rest.is_empty() {
            return Ok(None);
        }
        let start = self.line;
        let mut record = Vec::new();
        loop {
            if record.len() >= self.most {
                return Err(ComparisonError::Facts { limit: self.most }.into());
            }
            record.push(self.field().map_err(|error| error.at_line(start))?);
            if let Some(rest) = self.rest.strip_prefix(',') {
                self.rest = rest;
                continue;
            }
            if let Some(rest) = self
                .rest
                .strip_prefix("\r\n")
                .or_else(|| self.rest.strip_prefix('\n'))
            {
                self.rest = rest;
                self.line += 1;
            } else if !self.rest.is_empty() {
                return Err(FormatError::wrong(
                    "after a field there must be a ',' or the end of the line",
                )
                .at_line(start));
            }
            return Ok(Some(record));
        }
    }

    fn field(&mut self) -> Result<String, FormatError> {
        let Some(quoted) = self.rest.strip_prefix('"') else {
            let end = self
                .rest
                .find([',', '\n', '\r', '"'])
                .unwrap_or(self.rest.len());
            let (field, rest) = self.rest.split_at(end);
            if rest.starts_with('"') {
                return Err(FormatError::wrong(
                    "a field with a '\"' must be in quotes",
                ));
            }
            self.rest = rest;
            return Ok(field.to_owned());
        };
        let mut field = String::new();
        let mut rest = quoted;
        loop {
            let Some((part, after)) = rest.split_once('"') else {
                return Err(FormatError::wrong("a '\"' is missing at the end"));
            };
            field.push_str(part);
            self.line += part.matches('\n').count();
            let Some(after) = after.strip_prefix('"') else {
                self.rest = after;
                return Ok(field);
            };
            field.push('"');
            rest = after;
        }
    }
}

fn value(field: &str) -> Term {
    if let Some(label) = field.strip_prefix("_:") {
        return blank(label);
    }
    let mut rest = field;
    match triple(&mut rest, 0) {
        Some(term) if rest.is_empty() => term,
        _ => Literal::string(field).into(),
    }
}

/// A triple term of 1.2. None when it is another text that starts the same.
fn triple(rest: &mut &str, depth: usize) -> Option<Term> {
    *rest = rest.strip_prefix("<<(")?;
    if depth >= TripleTerm::MAX_DEPTH {
        return None;
    }
    *rest = rest.strip_prefix(' ').unwrap_or(rest);
    let subject = part(rest, depth)?;
    *rest = rest.strip_prefix(' ')?;
    let predicate = part(rest, depth)?;
    *rest = rest.strip_prefix(' ')?;
    let object = part(rest, depth)?;
    *rest = rest.strip_prefix(' ').unwrap_or(rest);
    *rest = rest.strip_prefix(")>>")?;
    TripleTerm::new(subject, predicate, object)
        .ok()
        .map(Term::from)
}

/// A term inside a triple term. There a literal is always in quotes.
fn part(rest: &mut &str, depth: usize) -> Option<Term> {
    if rest.starts_with("<<(") {
        return triple(rest, depth + 1);
    }
    if rest.starts_with('"') {
        let mut records = Records { rest, line: 1, most: 1 };
        let text = records.field().ok()?;
        let after = records.rest;
        *rest = after;
        return Some(Literal::string(text).into());
    }
    // No further than the space, so that no text is looked at again and again.
    let space = rest.find(' ').unwrap_or(rest.len());
    let end = match rest[..space].find(")>>") {
        Some(end) => end,
        None if space < rest.len() => space,
        None => return None,
    };
    let (word, after) = rest.split_at(end);
    *rest = after;
    Some(match word.strip_prefix("_:") {
        Some(label) => blank(label),
        None => crate::index::IriText::new(word).ok()?.into(),
    })
}
