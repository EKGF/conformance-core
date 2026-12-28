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
    ("double", "1.0E0", "1", true),
    ("double", "INF", "+INF", true),
    ("double", "inf", "INF", false),
    ("double", "0", "-0", false),
    ("double", "0.1", "0.10000000000000001", true),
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
    ("yearMonthDuration", "P1Y", "P12M", true),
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

/// CSV says no datatype, but the text shows what it can be.
#[test]
fn a_calculated_text_in_csv_may_have_another_spelling() {
    for (expected, given, right) in [
        ("2.0", "2.00", true),
        ("2.0", "2.1", false),
        ("2.0", "2.0e0", false),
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
