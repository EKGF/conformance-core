//! Literals by their value, for a check whose standard names no spelling.

use {
    crate::{
        index::IriText,
        rdf::{Literal, LiteralKind, Term, TripleTerm},
    },
    std::collections::HashMap,
    xsd_datatypes::{
        XsdBase64BinaryValue,
        XsdBooleanValue,
        XsdCalendarDatatype,
        XsdCalendarValue,
        XsdDurationDatatype,
        XsdDurationValue,
        XsdHexBinaryValue,
        XsdNumericDatatype,
        XsdNumericValue,
    },
};

const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

/// A value, as XML Schema says when two are identical: `NaN` is itself, and
/// `0` and `-0` as `xsd:double` are not the same.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Value {
    Number(XsdNumericValue),
    Boolean(XsdBooleanValue),
    Calendar(XsdCalendarValue),
    Duration(XsdDurationValue),
    Hex(XsdHexBinaryValue),
    Base64(XsdBase64BinaryValue),
}

impl Value {
    /// None when only the text counts: for a datatype whose values are texts,
    /// one that nobody knows here, and a text that is no value of its
    /// datatype or is too long to read.
    fn read(datatype: &IriText, text: &str) -> Option<Self> {
        let iri = datatype.as_str();
        if let Ok(number) = XsdNumericDatatype::try_from_iri(iri) {
            let number = number.borrow_lexical(text).ok()?;
            return Some(Self::Number(number.value().clone()));
        }
        let mut durations = XsdDurationDatatype::ALL.into_iter();
        if let Some(duration) = durations.find(|d| d.iri() == iri) {
            return duration.parse_lexical(text).ok().map(Self::Duration);
        }
        let calendar = match iri.strip_prefix(XSD)? {
            "boolean" => {
                return XsdBooleanValue::parse_lexical(text)
                    .ok()
                    .map(Self::Boolean);
            },
            "hexBinary" => {
                return XsdHexBinaryValue::parse_lexical(text)
                    .ok()
                    .map(Self::Hex);
            },
            "base64Binary" => {
                return XsdBase64BinaryValue::parse_lexical(text)
                    .ok()
                    .map(Self::Base64);
            },
            "dateTime" => XsdCalendarDatatype::DateTime,
            "dateTimeStamp" => XsdCalendarDatatype::DateTimeStamp,
            "date" => XsdCalendarDatatype::Date,
            "time" => XsdCalendarDatatype::Time,
            "gYear" => XsdCalendarDatatype::GYear,
            "gYearMonth" => XsdCalendarDatatype::GYearMonth,
            "gMonth" => XsdCalendarDatatype::GMonth,
            "gDay" => XsdCalendarDatatype::GDay,
            "gMonthDay" => XsdCalendarDatatype::GMonthDay,
            _ => return None,
        };
        calendar.parse_lexical(text).ok().map(Self::Calendar)
    }
}

/// The first literal of each value and datatype. It stands for all of them, so
/// the others become the same term.
#[derive(Debug, Default)]
pub(super) struct Values {
    first: HashMap<(IriText, Value), Literal>,
}

impl Values {
    /// The term, with the first literal of its value, also inside a triple.
    pub(super) fn first(&mut self, term: &Term) -> Term {
        let first = match term {
            Term::Literal(literal) => {
                self.literal(literal).cloned().map(Term::from)
            },
            Term::Triple(triple) => {
                let [subject, predicate, object] =
                    [triple.subject(), triple.predicate(), triple.object()]
                        .map(|term| self.first(term));
                TripleTerm::new(subject, predicate, object)
                    .ok()
                    .map(Term::from)
            },
            Term::Iri(_) | Term::Blank(_) => None,
        };
        first.unwrap_or_else(|| term.clone())
    }

    fn literal(&mut self, literal: &Literal) -> Option<&Literal> {
        let LiteralKind::Typed(datatype) = literal.kind() else {
            return None;
        };
        let value = Value::read(datatype, literal.lexical())?;
        Some(
            self.first
                .entry((datatype.clone(), value))
                .or_insert_with(|| literal.clone()),
        )
    }
}
