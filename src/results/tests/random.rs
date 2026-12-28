//! Random results: written in each format and read back, damaged on purpose,
//! and compared with a search that tries everything.

use {
    super::*,
    crate::rdf::{LiteralKind, TripleTerm},
    std::fmt::Write as _,
};

/// A small generator, so that each run tries the same results.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % limit
    }

    fn text(&mut self) -> String {
        const PARTS: [&str; 16] = [
            "a", "\"", "'", ",", "\t", "\n", "\r", "\\", "<", "&", "]]>", "é",
            "🦉", " ", "--", "\u{85}",
        ];
        (0..self.below(5)).map(|_| PARTS[self.below(16)]).collect()
    }

    fn literal(&mut self) -> Literal {
        match self.below(4) {
            0 => {
                let datatype = "http://www.w3.org/2001/XMLSchema#integer";
                Literal::made(
                    self.below(20).to_string(),
                    datatype.parse().unwrap(),
                )
            },
            1 => Literal::in_language(self.text(), "en".parse().unwrap()),
            _ => Literal::string(self.text()),
        }
    }

    fn term(&mut self, depth: usize) -> Term {
        match self.below(if depth > 0 { 7 } else { 6 }) {
            0 | 1 => blank(&self.below(3).to_string()),
            2 => {
                let iri = format!("urn:é{}", self.below(4));
                Term::Iri(iri.parse().unwrap())
            },
            6 => {
                let subject = blank(&self.below(3).to_string());
                let predicate = Term::Iri("urn:p".parse().unwrap());
                let object = self.term(depth - 1);
                TripleTerm::new(subject, predicate, object).unwrap().into()
            },
            _ => self.literal().into(),
        }
    }

    fn result(&mut self, columns: usize, most: usize) -> ResultSet {
        let names: Vec<_> = (0..columns).map(|n| format!("v{n}")).collect();
        let mut set = ResultSet::new(names.clone(), LIMIT).unwrap();
        for place in 1..=self.below(most + 1) {
            let mut cells = Vec::new();
            for name in &names {
                if self.below(5) > 0 {
                    cells.push((name.clone(), self.term(2)));
                }
            }
            set.add(cells, Some(place as u64)).unwrap();
        }
        set
    }
}

/// Writes results as a product could.
trait Written {
    fn json(&self) -> String;
    fn xml(&self) -> String;
    fn tsv(&self) -> String;
}

/// The text of a JSON string.
fn quoted(text: &str) -> String { serde_json::to_string(text).unwrap() }

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', "&#13;")
}

impl Written for Term {
    fn json(&self) -> String {
        let node = |kind: &str, value: &str, more: &str| {
            format!("{{\"type\": \"{kind}\", \"value\": {value}{more}}}")
        };
        match self {
            Self::Iri(iri) => node("uri", &quoted(iri.as_str()), ""),
            Self::Blank(label) => node("bnode", &quoted(label.as_str()), ""),
            Self::Triple(triple) => {
                let value = format!(
                    "{{\"subject\": {}, \"predicate\": {}, \"object\": {}}}",
                    triple.subject().json(),
                    triple.predicate().json(),
                    triple.object().json()
                );
                node("triple", &value, "")
            },
            Self::Literal(literal) => {
                let more = match literal.kind() {
                    LiteralKind::Typed(datatype) => {
                        format!(", \"datatype\": {}", quoted(datatype.as_str()))
                    },
                    LiteralKind::Language { tag, .. } => {
                        format!(", \"xml:lang\": {}", quoted(tag.as_str()))
                    },
                    LiteralKind::String => String::new(),
                };
                node("literal", &quoted(literal.lexical()), &more)
            },
        }
    }

    fn xml(&self) -> String {
        match self {
            Self::Iri(iri) => format!("<uri>{}</uri>", escaped(iri.as_str())),
            Self::Blank(label) => format!("<bnode>{}</bnode>", label.as_str()),
            Self::Triple(triple) => {
                format!(
                    "<triple><subject>{}</subject><predicate>{}</\
                     predicate><object>{}</object></triple>",
                    triple.subject().xml(),
                    triple.predicate().xml(),
                    triple.object().xml()
                )
            },
            Self::Literal(literal) => {
                let attribute = match literal.kind() {
                    LiteralKind::Typed(datatype) => {
                        format!(" datatype=\"{}\"", datatype.as_str())
                    },
                    LiteralKind::Language { tag, .. } => {
                        format!(" xml:lang='{}'", tag.as_str())
                    },
                    LiteralKind::String => String::new(),
                };
                format!(
                    "<literal{attribute}>{}</literal>",
                    escaped(literal.lexical())
                )
            },
        }
    }

    fn tsv(&self) -> String { self.to_string().replace("_:#", "_:x") }
}

impl Written for ResultSet {
    fn json(&self) -> String {
        let names: Vec<_> = self.columns().iter().map(|n| quoted(n)).collect();
        let row = |row: &super::super::result_set::Row| {
            let cells: Vec<_> = row
                .cells
                .iter()
                .map(|(column, term)| {
                    let name = &self.columns()[*column];
                    format!("{}: {}", quoted(name), term.json())
                })
                .collect();
            format!("{{{}}}", cells.join(", "))
        };
        let rows: Vec<_> = self.rows().iter().map(row).collect();
        format!(
            "{{\"head\": {{\"vars\": [{}]}}, \"results\": {{\"bindings\": \
             [{}]}}}}",
            names.join(", "),
            rows.join(", ")
        )
    }

    fn xml(&self) -> String {
        let mut out =
            "<sparql xmlns=\"http://www.w3.org/2005/sparql-results#\"><head>"
                .to_owned();
        for name in self.columns() {
            write!(out, "<variable name=\"{name}\"/>").unwrap();
        }
        out.push_str("</head><results>");
        for row in self.rows() {
            out.push_str("<result>");
            for (column, term) in &row.cells {
                let (name, term) = (&self.columns()[*column], term.xml());
                write!(out, "<binding name=\"{name}\">{term}</binding>")
                    .unwrap();
            }
            out.push_str("</result>");
        }
        out + "</results></sparql>"
    }

    fn tsv(&self) -> String {
        let names: Vec<_> = self
            .columns()
            .iter()
            .map(|name| format!("?{name}"))
            .collect();
        let mut out = names.join("\t") + "\n";
        for row in self.rows() {
            let cells: Vec<_> = (0..self.columns().len())
                .map(|column| {
                    let cell = row.cells.iter().find(|(at, _)| *at == column);
                    cell.map_or_else(String::new, |(_, term)| term.tsv())
                })
                .collect();
            out += &(cells.join("\t") + "\n");
        }
        out
    }
}

#[test]
fn what_is_written_is_read_back() {
    let mut numbers = Numbers(11);
    for _ in 0..600 {
        let columns = numbers.below(4);
        let result = numbers.result(columns, 5);
        for (format, text) in [
            (ResultFormat::Json, result.json()),
            (ResultFormat::Xml, result.xml()),
            (ResultFormat::Tsv, result.tsv()),
        ] {
            assert_reads(format, &text, &result);
        }
    }
}

#[test]
fn csv_keeps_the_texts() {
    let mut numbers = Numbers(13);
    for _ in 0..600 {
        let columns = 1 + numbers.below(3);
        let names: Vec<_> = (0..columns).map(|n| format!("v{n}")).collect();
        let mut expected = ResultSet::new(names.clone(), LIMIT).unwrap();
        let mut text = names.join(",") + "\r\n";
        for _ in 0..numbers.below(5) {
            let cells: Vec<_> = names.iter().map(|_| numbers.text()).collect();
            let quoted = cells.iter().map(|cell| {
                if cell.contains(['"', ',', '\n', '\r']) {
                    format!("\"{}\"", cell.replace('"', "\"\""))
                } else {
                    cell.clone()
                }
            });
            text += &(quoted.collect::<Vec<_>>().join(",") + "\r\n");
            let cells = cells.iter().map(|cell| string(cell));
            expected
                .add(names.iter().cloned().zip(cells), None)
                .unwrap();
        }
        assert_reads(ResultFormat::Csv, &text, &expected);
    }
}

/// Any answer is good, except a panic or one that takes for ever.
#[test]
fn damaged_files_are_read_or_refused() {
    let mut numbers = Numbers(17);
    let (mut good, mut bad) = (0, 0);
    for _ in 0..4000 {
        let result = numbers.result(2, 3);
        let (format, text) = match numbers.below(4) {
            0 => (ResultFormat::Json, result.json()),
            1 => (ResultFormat::Xml, result.xml()),
            2 => (ResultFormat::Tsv, result.tsv()),
            _ => (ResultFormat::Csv, result.tsv().replace('\t', ",")),
        };
        let mut bytes = text.into_bytes();
        for _ in 0..=numbers.below(3) {
            let at = numbers.below(bytes.len().max(1)).min(bytes.len());
            match numbers.below(4) {
                0 => bytes.truncate(at),
                1 if !bytes.is_empty() => {
                    bytes[at] =
                        b"<>&\"'\\,\t\n\r{}[]:_?/-!\xff\0"[numbers.below(22)];
                },
                2 if !bytes.is_empty() => drop(bytes.remove(at)),
                _ => {
                    let part = bytes[at..].to_vec();
                    bytes.extend(part);
                },
            }
        }
        match format.read(&bytes, LIMIT) {
            Ok(_) => good += 1,
            Err(_) => bad += 1,
        }
    }
    assert!(good > 100 && bad > 1000, "{good} {bad}");
}

/// Tries each way to give the blank nodes of one result those of the other.
fn by_trying_all(left: &ResultSet, right: &ResultSet, order: bool) -> bool {
    const ORDERS: [[usize; 3]; 6] =
        [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [
            2, 1, 0,
        ]];
    ORDERS.iter().any(|new| {
        let label = |old: &crate::rdf::BlankLabel| {
            let at: usize = old.as_str()[1..].parse().unwrap();
            crate::rdf::BlankLabel::made(format!("#{}", new[at]))
        };
        let key = |row: &super::super::result_set::Row,
                   change: &dyn Fn(&Term) -> Term| {
            let cells = row.cells.iter();
            cells
                .map(|(n, t)| format!("{n} {}", change(t)))
                .collect::<Vec<_>>()
        };
        let mut a: Vec<_> = left
            .rows()
            .iter()
            .map(|row| key(row, &|term| term.relabel(&label)))
            .collect();
        let mut b: Vec<_> = right
            .rows()
            .iter()
            .map(|row| key(row, &Term::clone))
            .collect();
        if !order {
            a.sort();
            b.sort();
        }
        a == b
    })
}

#[test]
fn the_judge_agrees_with_a_search_that_tries_everything() {
    let mut numbers = Numbers(23);
    let mut counts = [0; 2];
    for round in 0..6000 {
        let left = numbers.result(2, 4);
        // Every second result is a shuffled copy with other labels, sometimes
        // with one more change.
        let right = if round % 2 == 0 {
            numbers.result(2, 4)
        } else {
            let shift = numbers.below(3);
            let label = |old: &crate::rdf::BlankLabel| {
                let at: usize = old.as_str()[1..].parse().unwrap();
                crate::rdf::BlankLabel::made(format!("#{}", (at + shift) % 3))
            };
            let mut copy =
                ResultSet::new(left.columns().iter().cloned(), LIMIT).unwrap();
            let mut rows: Vec<_> = left.rows().iter().collect();
            if numbers.below(2) == 0 {
                rows.reverse();
            }
            for (place, row) in (1..).zip(rows) {
                let mut cells = row.cells.clone();
                if numbers.below(8) == 0 {
                    cells.retain(|(column, _)| *column != 0);
                    cells.push((0, numbers.term(1)));
                }
                let cells =
                    cells.into_iter().map(|(n, t)| (n, t.relabel(&label)));
                copy.add_row(cells.collect(), Some(place)).unwrap();
            }
            copy
        };
        let ordered = numbers.below(2) == 0;
        let rules = RowRules { ordered, ..RowRules::default() };
        let is_same = left.compare(&right, &rules, LIMIT) == SAME;
        let expected = by_trying_all(&left, &right, ordered);
        assert_eq!(is_same, expected, "{left:?}\n{right:?}");
        counts[usize::from(is_same)] += 1;
    }
    assert!(
        counts.iter().all(|count| *count > 500),
        "{counts:?}"
    );
}
