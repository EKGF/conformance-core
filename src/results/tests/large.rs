//! Large answers. None of them may take a time that grows faster than its size.
//! The times are far above what a slow computer needs, and far below what a
//! reader with that mistake needs.

use {
    super::*,
    crate::rdf::ComparisonError,
    std::{
        fmt::Write as _,
        time::{Duration, Instant},
    },
};

const DEFAULT: ComparisonLimit =
    ComparisonLimit { steps: 20_000_000, facts: 1_000_000 };

#[track_caller]
fn soon<T>(read: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = read();
    let took = start.elapsed();
    assert!(took < Duration::from_secs(10), "it took {took:?}");
    result
}

/// Each triple looks for its end, and there is none.
#[test]
fn many_open_triples_in_a_cell() {
    let open = "<<( ".repeat(200_000);
    let row = "1".to_owned() + &" 1".repeat(400_000);
    for cell in [&open, &row] {
        for format in [ResultFormat::Tsv, ResultFormat::Csv] {
            let line = format!(
                "{}{cell}\n",
                if cell.is_empty() { "" } else { "<<( " }
            );
            let text = format!("?x\n{}", line.repeat(4));
            // CSV takes it as a text.
            assert_eq!(
                soon(|| format.read(text.as_bytes(), DEFAULT)).is_ok(),
                format == ResultFormat::Csv
            );
        }
    }
    let many = "<<( 1 1 1 1 1 1 1\n".repeat(100_000);
    let text = format!("?x\n{many}");
    assert!(soon(|| ResultFormat::Csv.read(text.as_bytes(), DEFAULT)).is_ok());
}

/// Every attribute has the same long namespace, under another prefix.
#[test]
fn a_long_namespace_with_many_names() {
    let space = "n".repeat(1 << 16);
    let mut head = String::new();
    for name in 0..30 {
        write!(head, " xmlns:p{name}='{space}'").unwrap();
    }
    let mut links = String::new();
    for _ in 0..10_000 {
        links.push_str("<link");
        for name in 0..30 {
            write!(links, " p{name}:a{name}=''").unwrap();
        }
        links.push_str("/>");
    }
    let text = format!(
        "<sparql xmlns='http://www.w3.org/2005/sparql-results#'\
         {head}><head>{links}</head><boolean>true</boolean></sparql>"
    );
    assert_eq!(
        soon(|| ResultFormat::Xml.read(text.as_bytes(), DEFAULT)),
        Ok(QueryResult::Boolean(true))
    );
}

/// The rows are counted while they are read, so what comes after too many of
/// them isn't kept.
#[test]
fn too_many_rows_stop_each_reader() {
    let small = ComparisonLimit { steps: 10, facts: 100 };
    let many = |row: &str| row.repeat(1000);
    let json = format!(
        "{{\"head\": {{\"vars\": []}}, \"results\": {{\"bindings\": \
         [{}{{\"x\": 1}}]}}}}",
        many("{}, ")
    );
    let xml = format!(
        "<sparql xmlns='http://www.w3.org/2005/sparql-results#'><head/>\
         <results>{}<wrong/>",
        many("<result/>")
    );
    for (format, text) in [
        (ResultFormat::Json, json),
        (ResultFormat::Xml, xml),
        (ResultFormat::Csv, many("\n") + "\"wrong"),
        (ResultFormat::Tsv, many("\n") + "wrong"),
        // A line with too many fields.
        (ResultFormat::Csv, many(",") + "\"wrong"),
        (ResultFormat::Tsv, many("\t") + "wrong"),
    ] {
        assert_eq!(
            format.read(text.as_bytes(), small),
            Err(FormatError::Limit(ComparisonError::Facts {
                limit: 100,
            })),
            "{format:?}"
        );
    }
    let columns = format!(
        "a{}\n",
        (0..200).fold(String::new(), |all, n| all + &format!(",a{n}"))
    );
    assert!(matches!(
        ResultFormat::Csv.read(columns.as_bytes(), small),
        Err(FormatError::Limit(_))
    ));
}
