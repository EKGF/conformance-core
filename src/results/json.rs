//! The JSON format of results, with the triples and directions of 1.2.
//!
//! The head may come after the rows, and a row needs its names. So the text is
//! read twice: first the head, then the rows, one after the other.

use {
    super::{FormatError, QueryResult, json_term::Node, result_set::ResultSet},
    crate::rdf::{ComparisonError, ComparisonLimit},
    serde::{
        Deserialize,
        Deserializer,
        de::{
            DeserializeSeed,
            Error,
            IgnoredAny,
            MapAccess,
            SeqAccess,
            Visitor,
        },
    },
    std::fmt,
};

/// The whole file, without the rows. The standard doesn't forbid other members,
/// so they are skipped.
#[derive(Deserialize)]
struct File {
    head:    Head,
    results: Option<IgnoredAny>,
    boolean: Option<bool>,
}

#[derive(Deserialize)]
struct Head {
    vars: Option<Vec<String>>,
}

pub(super) fn read(
    text: &str,
    limit: ComparisonLimit,
) -> Result<QueryResult, FormatError> {
    let wrong =
        |error: serde_json::Error| FormatError::Wrong(error.to_string());
    let file: File = serde_json::from_str(text).map_err(wrong)?;
    let columns = match (file.boolean, file.results, file.head.vars) {
        (Some(answer), None, names)
            if names.as_ref().is_none_or(Vec::is_empty) =>
        {
            return Ok(QueryResult::Boolean(answer));
        },
        (None, Some(_), Some(columns)) => columns,
        _ => {
            return Err(FormatError::wrong(
                "it needs head.vars and results, or boolean without them",
            ));
        },
    };
    let mut rows = Rows {
        result:   ResultSet::new(columns, limit)?,
        too_many: None,
    };
    let mut reader = serde_json::Deserializer::from_str(text);
    let read = Inside {
        member: "results",
        level:  Level::File,
        rows:   &mut rows,
    }
    .deserialize(&mut reader);
    match (rows.too_many, read) {
        (Some(limit), _) => Err(limit.into()),
        (None, Err(error)) => Err(wrong(error)),
        (None, Ok(())) => Ok(QueryResult::Rows(rows.result)),
    }
}

/// The rows so far.
struct Rows {
    result:   ResultSet,
    /// An error of the reader has only a text, so a limit is kept here.
    too_many: Option<ComparisonError>,
}

/// What is inside the member that is looked for.
#[derive(Clone, Copy)]
enum Level {
    File,
    Results,
}

/// Goes into one member of an object and skips the others.
struct Inside<'r> {
    member: &'static str,
    level:  Level,
    rows:   &'r mut Rows,
}

impl<'de> DeserializeSeed<'de> for Inside<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Inside<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "an object with {:?}", self.member)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut found = false;
        while let Some(name) = map.next_key::<String>()? {
            if name != self.member {
                map.next_value::<IgnoredAny>()?;
                continue;
            }
            if std::mem::replace(&mut found, true) {
                return Err(A::Error::duplicate_field(self.member));
            }
            match self.level {
                Level::File => {
                    map.next_value_seed(Inside {
                        member: "bindings",
                        level:  Level::Results,
                        rows:   self.rows,
                    })?;
                },
                Level::Results => map.next_value_seed(Bindings(self.rows))?,
            }
        }
        if found {
            Ok(())
        } else {
            Err(A::Error::missing_field(self.member))
        }
    }
}

struct Bindings<'r>(&'r mut Rows);

impl<'de> DeserializeSeed<'de> for Bindings<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<(), D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Bindings<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the rows")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut rows: A) -> Result<(), A::Error> {
        while rows.next_element_seed(NextRow(self.0))?.is_some() {}
        Ok(())
    }
}

struct NextRow<'r>(&'r mut Rows);

impl<'de> DeserializeSeed<'de> for NextRow<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for NextRow<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a row")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let Rows { result, too_many } = self.0;
        let mut cells = Vec::new();
        while let Some((name, node)) = map.next_entry::<String, Node>()? {
            let column = result.column(&name).map_err(A::Error::custom)?;
            cells.push((column, node.term().map_err(A::Error::custom)?));
            if cells.len() > result.columns().len() {
                // One is there twice, which stops it when the row is added.
                break;
            }
        }
        result.add_row(cells, None).map_err(|error| {
            if let FormatError::Limit(limit) = error {
                *too_many = Some(limit);
            }
            A::Error::custom(error)
        })
    }
}
