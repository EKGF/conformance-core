//! The JSON format of results, with the triples and directions of 1.2.

use {
    super::{
        FormatError,
        QueryResult,
        result_set::{ResultSet, blank},
    },
    crate::{
        index::IriText,
        rdf::{ComparisonLimit, Direction, Literal, Term, TripleTerm},
    },
    serde::{
        Deserialize,
        Deserializer,
        de::{MapAccess, Visitor},
    },
    std::fmt,
};

/// The whole file. The standard doesn't forbid other members, so they are
/// skipped.
#[derive(Deserialize)]
struct File {
    head:    Head,
    results: Option<Results>,
    boolean: Option<bool>,
}

#[derive(Deserialize)]
struct Head {
    vars: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Results {
    bindings: Vec<Members<Node>>,
}

/// The members of an object in their order. A name that is there twice stays
/// there twice, so that the mistake is seen.
struct Members<T>(Vec<(String, T)>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Members<T> {
    fn deserialize<D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        struct All<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for All<T> {
            type Value = Members<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut members = Vec::new();
                while let Some(member) = map.next_entry()? {
                    members.push(member);
                }
                Ok(Members(members))
            }
        }
        deserializer.deserialize_map(All(std::marker::PhantomData))
    }
}

/// A term.
#[derive(Deserialize)]
struct Node {
    #[serde(rename = "type")]
    kind:      String,
    value:     Value,
    datatype:  Option<String>,
    #[serde(rename = "xml:lang")]
    language:  Option<String>,
    #[serde(rename = "its:dir")]
    direction: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Value {
    Text(String),
    Triple(Box<Triple>),
}

#[derive(Deserialize)]
struct Triple {
    subject:   Node,
    predicate: Node,
    object:    Node,
}

pub(super) fn read(
    text: &str,
    limit: ComparisonLimit,
) -> Result<QueryResult, FormatError> {
    let file: File = serde_json::from_str(text)
        .map_err(|error| FormatError::Wrong(error.to_string()))?;
    let (rows, columns) = match (file.boolean, file.results, file.head.vars) {
        (Some(answer), None, None) => return Ok(QueryResult::Boolean(answer)),
        (None, Some(results), Some(columns)) => (results.bindings, columns),
        _ => {
            return Err(FormatError::wrong(
                "it needs head.vars and results, or boolean without them",
            ));
        },
    };
    let mut result = ResultSet::new(columns, limit)?;
    for Members(row) in rows {
        let cells: Result<Vec<_>, _> = row
            .into_iter()
            .map(|(name, node)| Ok::<_, FormatError>((name, node.term()?)))
            .collect();
        result.add(cells?, None)?;
    }
    Ok(QueryResult::Rows(result))
}

impl Node {
    fn term(self) -> Result<Term, FormatError> {
        let plain = self.datatype.is_none() &&
            self.language.is_none() &&
            self.direction.is_none();
        match (self.kind.as_str(), self.value) {
            ("uri", Value::Text(text)) if plain => iri(text).map(Term::Iri),
            ("bnode", Value::Text(text)) if plain => Ok(blank(&text)),
            ("literal", Value::Text(text)) => {
                literal(
                    text,
                    self.datatype,
                    self.language,
                    self.direction.as_deref(),
                )
            },
            ("triple", Value::Triple(triple)) if plain => {
                TripleTerm::new(
                    triple.subject.term()?,
                    triple.predicate.term()?,
                    triple.object.term()?,
                )
                .map(Term::from)
                .map_err(|error| FormatError::Wrong(error.to_string()))
            },
            (kind, _) => {
                Err(FormatError::Wrong(format!(
                    "a term of the type {kind:?} is not right"
                )))
            },
        }
    }
}

pub(super) fn iri(text: String) -> Result<IriText, FormatError> {
    IriText::new(text).map_err(|error| FormatError::Wrong(error.to_string()))
}

/// A literal, out of what JSON and XML say about it.
pub(super) fn literal(
    text: String,
    datatype: Option<String>,
    language: Option<String>,
    direction: Option<&str>,
) -> Result<Term, FormatError> {
    const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
    let wrong = |what: String| Err(FormatError::Wrong(what));
    let direction = match direction {
        None => None,
        Some("ltr") => Some(Direction::LeftToRight),
        Some("rtl") => Some(Direction::RightToLeft),
        Some(other) => return wrong(format!("{other:?} is no direction")),
    };
    let Some(language) = language else {
        if direction.is_some() {
            return wrong("a direction needs a language".to_owned());
        }
        return match datatype {
            None => Ok(Literal::string(text).into()),
            Some(datatype) => {
                Literal::typed(text, iri(datatype)?)
                    .map(Term::from)
                    .map_err(|error| FormatError::Wrong(error.to_string()))
            },
        };
    };
    // The datatype says nothing new here, but it isn't wrong.
    let of_language = if direction.is_some() {
        "dirLangString"
    } else {
        "langString"
    };
    if let Some(datatype) = datatype &&
        datatype.strip_prefix(RDF) != Some(of_language)
    {
        return wrong(format!("a text in a language is no <{datatype}>"));
    }
    let tag = language.parse().map_err(|error: crate::ValueError| {
        FormatError::Wrong(error.to_string())
    })?;
    Ok(match direction {
        None => Literal::in_language(text, tag),
        Some(direction) => Literal::with_direction(text, tag, direction),
    }
    .into())
}
