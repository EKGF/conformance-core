//! The XML format of results, with the triples and directions of 1.2.

use {
    super::{
        FormatError,
        QueryResult,
        json_term::{iri, literal},
        markup::{Attributes, Event, Markup},
        result_set::{Column, ResultSet, blank},
    },
    crate::rdf::{ComparisonLimit, Term, TripleTerm},
    std::borrow::Cow,
};

const RESULTS: &str = "http://www.w3.org/2005/sparql-results#";
const XML: &str = "http://www.w3.org/XML/1998/namespace";
const ITS: &str = "http://www.w3.org/2005/11/its";

type Result<T> = std::result::Result<T, FormatError>;

pub(super) fn read(text: &str, limit: ComparisonLimit) -> Result<QueryResult> {
    let mut reader = Reader(Markup::new(text)?);
    reader.child("sparql")?;
    reader.child("head")?;
    let mut columns = Vec::new();
    while let Some((name, attributes)) = reader.element()? {
        match name {
            "variable" => columns.push(named(&attributes)?.to_owned()),
            "link" => {},
            other => return Err(unexpected(other)),
        }
        reader.end()?;
    }
    let result = match reader.element()? {
        Some(("boolean", _)) => {
            if !columns.is_empty() {
                return Err(FormatError::wrong(
                    "<boolean> can't have variables beside it",
                ));
            }
            match reader.text()?.trim() {
                "true" => QueryResult::Boolean(true),
                "false" => QueryResult::Boolean(false),
                other => {
                    return Err(FormatError::Wrong(format!(
                        "{other:?} is not true or false"
                    )));
                },
            }
        },
        Some(("results", _)) => {
            let mut rows = ResultSet::new(columns, limit)?;
            while let Some((name, _)) = reader.element()? {
                if name != "result" {
                    return Err(unexpected(name));
                }
                let row = reader.row(&rows)?;
                rows.add_row(row, None)?;
            }
            QueryResult::Rows(rows)
        },
        _ => {
            return Err(FormatError::wrong(
                "after <head> comes <results> or <boolean>",
            ));
        },
    };
    reader.end()?;
    match reader.0.next()? {
        None => Ok(result),
        Some(_) => Err(FormatError::wrong("something after </sparql>")),
    }
}

fn unexpected(name: &str) -> FormatError {
    FormatError::Wrong(format!("<{name}> has no place here"))
}

/// The value of the attribute `name`.
fn named<'a>(attributes: &'a Attributes<'_>) -> Result<&'a str> {
    attribute(attributes, "", "name")
        .ok_or_else(|| FormatError::wrong("an attribute \"name\" is missing"))
}

fn attribute<'a>(
    attributes: &'a Attributes<'_>,
    space: &str,
    local: &str,
) -> Option<&'a str> {
    let mut all = attributes.iter();
    all.find(|(name, _)| name.is(space, local))
        .map(|(_, value)| value.as_ref())
}

struct Reader<'t>(Markup<'t>);

impl<'t> Reader<'t> {
    /// The next element inside this one, or none at its end. Only space may be
    /// between elements.
    fn element(&mut self) -> Result<Option<(&'t str, Attributes<'t>)>> {
        loop {
            match self.0.next()? {
                Some(Event::Text(text)) if text.trim_ascii().is_empty() => {},
                Some(Event::Start { name, attributes }) => {
                    return if name.is_in(RESULTS) {
                        Ok(Some((name.local, attributes)))
                    } else {
                        Err(FormatError::Wrong(format!(
                            "<{}> is not in the namespace {RESULTS}",
                            name.local
                        )))
                    };
                },
                Some(Event::End) | None => return Ok(None),
                Some(Event::Text(text)) => {
                    return Err(FormatError::Wrong(format!(
                        "the text {:?} has no place here",
                        text.trim_ascii().chars().take(80).collect::<String>()
                    )));
                },
            }
        }
    }

    fn child(&mut self, wanted: &str) -> Result<Attributes<'t>> {
        match self.element()? {
            Some((name, attributes)) if name == wanted => Ok(attributes),
            Some((name, _)) => Err(unexpected(name)),
            None => {
                Err(FormatError::Wrong(format!(
                    "a <{wanted}> is missing"
                )))
            },
        }
    }

    fn end(&mut self) -> Result<()> {
        self.element()?
            .map_or(Ok(()), |(name, _)| Err(unexpected(name)))
    }

    /// The text of an element without elements inside, with its end.
    fn text(&mut self) -> Result<Cow<'t, str>> {
        let mut all = Cow::Borrowed("");
        loop {
            match self.0.next()? {
                Some(Event::Text(text)) => all += text,
                Some(Event::End) | None => return Ok(all),
                Some(Event::Start { name, .. }) => {
                    return Err(unexpected(name.local));
                },
            }
        }
    }

    fn row(&mut self, rows: &ResultSet) -> Result<Vec<(Column, Term)>> {
        let mut cells = Vec::new();
        while let Some((name, attributes)) = self.element()? {
            if name != "binding" {
                return Err(unexpected(name));
            }
            let column = rows.column(named(&attributes)?)?;
            cells.push((column, self.only_term(0)?));
            if cells.len() > rows.columns().len() {
                // One is there twice, which stops it when the row is added.
                break;
            }
        }
        Ok(cells)
    }

    /// The one term inside an element, with the end of the element.
    fn only_term(&mut self, depth: usize) -> Result<Term> {
        let Some((name, attributes)) = self.element()? else {
            return Err(FormatError::wrong("a term is missing"));
        };
        let term = match name {
            "uri" => iri(self.text()?.trim_ascii().to_owned())?.into(),
            "bnode" => blank(self.text()?.trim_ascii()),
            "literal" => {
                literal(
                    self.text()?.into_owned(),
                    attribute(&attributes, "", "datatype"),
                    // An empty tag is how XML says that there is no language.
                    attribute(&attributes, XML, "lang")
                        .filter(|tag| !tag.is_empty()),
                    attribute(&attributes, ITS, "dir"),
                )?
            },
            "triple" if depth < TripleTerm::MAX_DEPTH => self.triple(depth)?,
            other => return Err(unexpected(other)),
        };
        self.end()?;
        Ok(term)
    }

    fn triple(&mut self, depth: usize) -> Result<Term> {
        let mut part = |name: &str| {
            self.child(name)?;
            self.only_term(depth + 1)
        };
        let (subject, predicate, object) = (
            part("subject")?,
            part("predicate")?,
            part("object")?,
        );
        self.end()?;
        TripleTerm::new(subject, predicate, object)
            .map(Term::from)
            .map_err(|error| FormatError::Wrong(error.to_string()))
    }
}
