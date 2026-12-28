//! One spelling for each value, for the columns that are calculated.
//!
//! Two literals count as the same value when they have the same datatype and
//! are *identical* in the words of XML Schema 1.1: `2.0` and `2.00` are, but
//! two times in other time zones are not, and `0` and `-0` as `xsd:double`
//! are not.

use {
    super::{duration::Duration, moment::Moment, tsv_term::short_form},
    crate::{
        index::IriText,
        rdf::{Literal, LiteralKind, Term, TripleTerm},
    },
};

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const INTEGERS: [&str; 13] = [
    "integer",
    "nonPositiveInteger",
    "negativeInteger",
    "nonNegativeInteger",
    "positiveInteger",
    "long",
    "int",
    "short",
    "byte",
    "unsignedLong",
    "unsignedInt",
    "unsignedShort",
    "unsignedByte",
];

/// Whether a literal still says what its datatype is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Datatypes {
    #[default]
    Known,
    /// In CSV every value is only a text. Then the text shows whether it can be
    /// a number, a boolean, a date or a time, in the way that Turtle and XML
    /// Schema write them.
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
                (
                    IriText::constant(&format!("{XSD}{}", seems(text)?)),
                    text,
                )
            },
            _ => return None,
        };
        let text = spelled(&datatype, text)?;
        Some(Literal::made(text, datatype).into())
    }
}

/// The datatype that a text seems to have.
fn seems(text: &str) -> Option<&'static str> {
    short_form(text).or_else(|| {
        ["dateTime", "date", "time"]
            .into_iter()
            .find(|datatype| Moment::read(datatype, text).is_some())
            .or_else(|| Duration::read(text).map(|_| "duration"))
    })
}

fn spelled(datatype: &IriText, text: &str) -> Option<String> {
    let name = datatype.as_str().strip_prefix(XSD)?;
    match name {
        "decimal" => decimal(text),
        "double" => {
            float(text, |text| {
                text.parse::<f64>().ok().map(|n| format!("{n:e}"))
            })
        },
        "float" => {
            float(text, |text| {
                text.parse::<f32>().ok().map(|n| format!("{n:e}"))
            })
        },
        "boolean" => {
            match text {
                "true" | "1" => Some("true".to_owned()),
                "false" | "0" => Some("false".to_owned()),
                _ => None,
            }
        },
        "duration" | "dayTimeDuration" | "yearMonthDuration" => {
            Duration::read(text).map(|duration| duration.to_string())
        },
        "dateTime" | "dateTimeStamp" | "date" | "time" => {
            Moment::read(name, text).map(|moment| moment.to_string())
        },
        name if INTEGERS.contains(&name) => {
            (!text.contains('.')).then(|| decimal(text)).flatten()
        },
        _ => None,
    }
}

/// Digits without the ones that say nothing. The number of digits has no
/// limit.
pub(super) fn decimal(text: &str) -> Option<String> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let all_digits =
        |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if (whole.is_empty() && part.is_empty()) ||
        !all_digits(whole) ||
        !all_digits(part)
    {
        return None;
    }
    let whole = whole.trim_start_matches('0');
    let part = part.trim_end_matches('0');
    Some(match (whole, part) {
        ("", "") => "0".to_owned(),
        (whole, "") => format!("{sign}{whole}"),
        ("", part) => format!("{sign}0.{part}"),
        (whole, part) => format!("{sign}{whole}.{part}"),
    })
}

fn float(text: &str, read: impl Fn(&str) -> Option<String>) -> Option<String> {
    match text {
        "INF" | "+INF" => Some("INF".to_owned()),
        "-INF" | "NaN" => Some(text.to_owned()),
        // Rust also reads words, which are no numbers in XML Schema.
        _ => {
            let good = text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(&byte));
            good.then(|| read(text)).flatten()
        },
    }
}
