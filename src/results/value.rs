//! One spelling for each value, for the columns that are calculated.
//!
//! Two literals count as the same value when they have the same datatype and
//! are *identical* in the words of XML Schema 1.1: `2.0` and `2.00` are, but
//! two times in other time zones are not, and `0` and `-0` as `xsd:double`
//! are not.

use {
    super::duration::Duration,
    crate::{
        index::IriText,
        rdf::{Literal, LiteralKind, Term},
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

/// The term, with a literal in the one spelling of its value. A text that is no
/// value of its datatype stays as it is.
pub(super) fn one_spelling(term: &Term) -> Term {
    let Term::Literal(literal) = term else {
        return term.clone();
    };
    let LiteralKind::Typed(datatype) = literal.kind() else {
        return term.clone();
    };
    let text = literal.lexical().trim_matches([' ', '\t', '\n', '\r']);
    spelled(datatype, text).map_or_else(
        || term.clone(),
        |text| Literal::made(text, datatype.clone()).into(),
    )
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
        "dateTime" | "dateTimeStamp" | "date" | "time" => Some(time(text)),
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

/// A moment without zeros at the end of its seconds, and with `Z` for the time
/// zone zero.
fn time(text: &str) -> String {
    let (moment, zone) = ["Z", "+00:00", "-00:00"]
        .iter()
        .find_map(|zone| Some((text.strip_suffix(zone)?, "Z")))
        .or_else(|| {
            let at = text.len().checked_sub(6)?;
            let zone = text.get(at..)?;
            let is_zone =
                zone.starts_with(['+', '-']) && zone.as_bytes()[3] == b':';
            is_zone.then(|| text.split_at(at))
        })
        .unwrap_or((text, ""));
    let moment = if moment.contains('.') {
        moment.trim_end_matches('0').trim_end_matches('.')
    } else {
        moment
    };
    format!("{moment}{zone}")
}
