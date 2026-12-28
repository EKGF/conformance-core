//! What another spelling of a calculated value is.

use super::*;

const NUMBERS: &[(&str, &str, &str, bool)] = &[
    ("decimal", "2.0", "+02.00", true),
    ("decimal", "2", "2.0", true),
    ("decimal", "-0.0", "0", true),
    ("decimal", "2.0", "2.01", false),
    ("decimal", "1e0", "1", false),
    ("integer", "007", "7", true),
    (
        "integer",
        "123456789012345678901234567890",
        "0123456789012345678901234567890",
        true,
    ),
    (
        "integer",
        "123456789012345678901234567890",
        "123456789012345678901234567891",
        false,
    ),
    ("integer", "7.0", "7", false),
    ("byte", "0127", "127", true),
    ("byte", "0128", "128", false),
    ("byte", "-0128", "-128", true),
    ("byte", "-0129", "-129", false),
    (
        "unsignedLong",
        "018446744073709551615",
        "18446744073709551615",
        true,
    ),
    (
        "unsignedLong",
        "018446744073709551616",
        "18446744073709551616",
        false,
    ),
    ("unsignedInt", "-0", "0", true),
    ("nonNegativeInteger", "-01", "-1", false),
    ("positiveInteger", "00", "0", false),
    (
        "positiveInteger",
        "0123456789012345678901234567890123456789012",
        "123456789012345678901234567890123456789012",
        true,
    ),
    ("nonPositiveInteger", "01", "1", false),
    ("nonPositiveInteger", "-01", "-1", true),
    ("negativeInteger", "-0", "0", false),
    ("double", "1.0E0", "1", true),
    ("double", "INF", "+INF", true),
    ("double", "inf", "INF", false),
    ("double", "0", "-0", false),
    ("double", "0.1", "0.10000000000000001", true),
    ("double", "1e999", "INF", true),
    ("double", "-1e999", "-INF", true),
    ("double", "1e999", "-INF", false),
    ("double", "1.7976931348623157e308", "INF", false),
    ("double", "1e-999", "0", true),
    ("double", "-1e-999", "-0", true),
    ("double", "-1e-999", "0", false),
    ("double", "5e-324", "0", false),
    ("double", "infinity", "INF", false),
    ("float", "1e40", "INF", true),
    ("float", "-1e40", "-INF", true),
    ("float", "3.4028235e38", "INF", false),
    ("float", "1e-50", "0", true),
    ("float", "-1e-50", "-0", true),
    ("float", "0.1", "0.100000001", true),
    ("float", "0.1", "0.2", false),
    ("boolean", "1", "true", true),
    ("boolean", "0", "true", false),
    (
        "dateTime",
        "2020-01-01T00:00:00.500Z",
        "2020-01-01T00:00:00.5+00:00",
        true,
    ),
    (
        "dateTime",
        "2020-01-01T00:00:00Z",
        "2020-01-01T00:00:00.0Z",
        true,
    ),
    (
        "dateTime",
        "2020-01-01T00:00:00Z",
        "2020-01-01T00:00:00",
        false,
    ),
    (
        "dateTime",
        "2020-01-01T01:00:00+01:00",
        "2020-01-01T00:00:00Z",
        false,
    ),
    ("date", "2020-01-10", "2020-01-1", false),
    ("date", "2020-01-10Z", "2020-01-10-00:00", true),
    ("date", "2020-01-10Z", "2020-01-10+00:00", true),
    ("date", "2020-01-01", "2020-01-01.0", false),
    ("time", "00:00:00", "00:00:00.", false),
    ("time", "00:00:00", "00:00:00.0", true),
    ("time", "24:00:00Z", "00:00:00Z", true),
    ("time", "24:00:01", "00:00:01", false),
    (
        "dateTime",
        "2019-12-31T24:00:00.0Z",
        "2020-01-01T00:00:00Z",
        true,
    ),
    (
        "dateTime",
        "2020-02-28T24:00:00",
        "2020-02-29T00:00:00",
        true,
    ),
    (
        "dateTime",
        "2019-02-28T24:00:00",
        "2019-02-29T00:00:00",
        false,
    ),
    (
        "dateTime",
        "2019-02-29T00:00:00.0",
        "2019-02-29T00:00:00",
        false,
    ),
    (
        "dateTime",
        "2020-01-01T00:00:00.10-05:00",
        "2020-01-01T00:00:00.1-05:00",
        true,
    ),
    (
        "dateTimeStamp",
        "2020-01-01T00:00:00.0",
        "2020-01-01T00:00:00",
        false,
    ),
    ("dayTimeDuration", "PT0S", "-P0D", true),
    ("dayTimeDuration", "P1D", "PT24H", true),
    ("dayTimeDuration", "PT1.50S", "PT1.5S", true),
    ("dayTimeDuration", "PT1.5S", "PT1.6S", false),
    ("dayTimeDuration", "PT1.S", "PT1S", false),
    ("dayTimeDuration", "P0M1D", "P1D", false),
    ("dayTimeDuration", "P0Y", "PT0S", false),
    ("dayTimeDuration", "PT60M", "PT1H", true),
    ("yearMonthDuration", "P1Y", "P12M", true),
    ("yearMonthDuration", "PT0S", "P0M", false),
    ("yearMonthDuration", "P1Y0D", "P1Y", false),
    ("yearMonthDuration", "-P0Y", "P0M", true),
    ("duration", "P1M", "P30D", false),
    ("duration", "P", "PT", false),
    ("other", "1", "01", false),
];

#[test]
fn only_a_calculated_column_may_have_another_spelling() {
    for &(datatype, first, second, equal) in NUMBERS {
        let term = |text: &str| {
            format!("\"{text}\"^^<http://www.w3.org/2001/XMLSchema#{datatype}>")
        };
        let [left, right] =
            [first, second].map(|text| rows("x", &[&[&term(text)]]));
        let calculated = rules(false, false, &["x"]);
        let verdict = left.compare(&right, &calculated, LIMIT);
        let spelled = RowVerdict::Same { other_spelling: true };
        assert_eq!(
            verdict == spelled,
            equal,
            "{first} {second} {datatype}"
        );
        assert!(!is_same(&same(&left, &right)));
        assert_eq!(left.compare(&left, &calculated, LIMIT), SAME);
    }
    // A column that isn't calculated counts as it is, also beside one that is.
    let two = "\"2.0\"^^<http://www.w3.org/2001/XMLSchema#decimal>";
    let long = "\"2.00\"^^<http://www.w3.org/2001/XMLSchema#decimal>";
    let verdict = rows("x y", &[&[two, two]]).compare(
        &rows("x y", &[&[two, long]]),
        &rules(false, false, &["x"]),
        LIMIT,
    );
    assert!(!is_same(&verdict), "{verdict:?}");
    // Inside a triple too.
    let triple = |number: &str| format!("<<( <urn:a> <urn:b> {number} )>>");
    let verdict = rows("x", &[&[&triple(two)]]).compare(
        &rows("x", &[&[&triple(long)]]),
        &rules(false, false, &["x"]),
        LIMIT,
    );
    assert_eq!(verdict, RowVerdict::Same { other_spelling: true });
    // Another datatype is another value.
    let left = rows("x", &[&[
        "\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>",
    ]]);
    let right = rows("x", &[&[
        "\"1\"^^<http://www.w3.org/2001/XMLSchema#decimal>",
    ]]);
    assert!(!is_same(&left.compare(
        &right,
        &rules(false, false, &["x"]),
        LIMIT
    )));
}

/// CSV says no datatype, but the text shows what it can be. A number is a
/// number, whatever its datatype was.
#[test]
fn a_calculated_text_in_csv_may_have_another_spelling() {
    for (expected, given, right) in [
        ("2.0", "2.00", true),
        ("2.0", "2.1", false),
        ("2.0", "2", true),
        ("2", "2.0e0", true),
        ("2.0", "20.0e-1", true),
        ("2.0", "2.1e0", false),
        ("0.1", "1.0E-1", true),
        ("1e2", "100", true),
        ("1.5e300", "15e299", true),
        ("-0.0e0", "0", true),
        ("1e999", "INF", true),
        ("-INF", "INF", false),
        ("NaN", "NaN ", false),
        ("9007199254740993", "9007199254740992", false),
        (
            "99999999999999999999",
            "99999999999999999998",
            false,
        ),
        ("1", "true", false),
        ("1e1", "10.0E0", true),
        ("007", "7", true),
        ("true", "false", false),
        (
            "2020-01-01T00:00:00.0Z",
            "2020-01-01T00:00:00Z",
            true,
        ),
        ("PT60S", "PT1M", true),
        ("abc", "abd", false),
        ("a 1.0", "a 1.00", false),
    ] {
        let [wanted, found] = [expected, given]
            .map(|text| rows("x", &[&[&format!("\"{text}\"")]]));
        let known = rules(false, false, &["x"]);
        let lost = RowRules { datatypes: Datatypes::Lost, ..known.clone() };
        let verdict = wanted.compare(&found, &lost, LIMIT);
        assert_eq!(is_same(&verdict), right, "{expected} {given}");
        // Where the datatype is known, a text is a text.
        assert!(!is_same(&wanted.compare(&found, &known, LIMIT)));
    }
}
