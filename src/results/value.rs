//! One spelling for each value, for the columns that are calculated.
//!
//! Two literals count as the same value when they have the same datatype and
//! are *identical* in the words of XML Schema 1.1: `2.0` and `2.00` are, but
//! two times in other time zones are not, and `0` and `-0` as `xsd:double`
//! are not.

use {
    super::{duration::Duration, moment::Moment, number, tsv_term::short_form},
    crate::{
        index::IriText,
        rdf::{Literal, LiteralKind, Term, TripleTerm},
    },
};

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

/// Whether a literal still says what its datatype is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Datatypes {
    #[default]
    Known,
    /// In CSV every value is only a text. Then the text shows whether it can be
    /// a number, a boolean, a date or a time, in the way that Turtle and XML
    /// Schema write them. Nobody can see which kind of number it was, so `2`,
    /// `2.0` and `2.0E0` are the same there.
    Lost,
}

impl Datatypes {
    /// The term, with each literal in the one spelling of its value, also
    /// inside a triple. A text that is no value of its datatype stays as it
    /// is.
    pub(super) fn one_spelling(self, term: &Term) -> Term {
        let changed = match term {
            Term::Literal(literal) => self.literal(literal),
            Term::Triple(triple) => {
                TripleTerm::new(
                    self.one_spelling(triple.subject()),
                    self.one_spelling(triple.predicate()),
                    self.one_spelling(triple.object()),
                )
                .ok()
                .map(Term::from)
            },
            Term::Iri(_) | Term::Blank(_) => None,
        };
        changed.unwrap_or_else(|| term.clone())
    }

    fn literal(self, literal: &Literal) -> Option<Term> {
        let text = literal.lexical();
        let (datatype, text) = match (literal.kind(), self) {
            (LiteralKind::Typed(datatype), _) => {
                (
                    datatype.clone(),
                    text.trim_matches([' ', '\t', '\n', '\r']),
                )
            },
            (LiteralKind::String, Self::Lost) => {
                let seems = seems(text)?;
                let xsd = |name| IriText::constant(&format!("{XSD}{name}"));
                if let Some(number) = number::plain(seems, text) {
                    return Some(Literal::made(number, xsd("decimal")).into());
                }
                (xsd(seems), text)
            },
            _ => return None,
        };
        let text = spelled(&datatype, text)?;
        Some(Literal::made(text, datatype).into())
    }
}

/// The datatype that a text seems to have.
fn seems(text: &str) -> Option<&'static str> {
    if matches!(text, "INF" | "+INF" | "-INF" | "NaN") {
        return Some("double");
    }
    short_form(text).or_else(|| {
        ["dateTime", "date", "time"]
            .into_iter()
            .find(|datatype| Moment::read(datatype, text).is_some())
            .or_else(|| Duration::read("duration", text).map(|_| "duration"))
    })
}

fn spelled(datatype: &IriText, text: &str) -> Option<String> {
    let name = datatype.as_str().strip_prefix(XSD)?;
    match name {
        "decimal" => number::decimal(text),
        "double" => number::double(text),
        "float" => number::float(text),
        "boolean" => {
            match text {
                "true" | "1" => Some("true".to_owned()),
                "false" | "0" => Some("false".to_owned()),
                _ => None,
            }
        },
        "duration" | "dayTimeDuration" | "yearMonthDuration" => {
            Duration::read(name, text).map(|duration| duration.to_string())
        },
        "dateTime" | "dateTimeStamp" | "date" | "time" => {
            Moment::read(name, text).map(|moment| moment.to_string())
        },
        name => number::integer(name, text),
    }
}
