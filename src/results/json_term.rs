//! Terms in JSON. XML says the same about a literal.

use {
    super::{FormatError, result_set::blank},
    crate::{
        index::IriText,
        rdf::{Direction, Literal, Term, TripleTerm},
    },
    serde::{
        Deserialize,
        Deserializer,
        de::{Error, MapAccess, Visitor, value::MapAccessDeserializer},
    },
    std::fmt,
};

/// A term.
#[derive(Deserialize)]
pub(super) struct Node {
    #[serde(rename = "type")]
    kind:      String,
    value:     Value,
    datatype:  Option<String>,
    #[serde(rename = "xml:lang")]
    language:  Option<String>,
    #[serde(rename = "its:dir")]
    direction: Option<String>,
}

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

impl<'de> Deserialize<'de> for Value {
    /// The first character says which one it is, so nothing has to be kept to
    /// be read again.
    fn deserialize<D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Value;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a text or a triple")
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<Value, E> {
                Ok(Value::Text(text.to_owned()))
            }

            fn visit_string<E: Error>(self, text: String) -> Result<Value, E> {
                Ok(Value::Text(text))
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<Value, A::Error> {
                Triple::deserialize(MapAccessDeserializer::new(map))
                    .map(|triple| Value::Triple(Box::new(triple)))
            }
        }
        deserializer.deserialize_any(Either)
    }
}

impl Node {
    pub(super) fn term(self) -> Result<Term, FormatError> {
        let plain = self.datatype.is_none() &&
            self.language.is_none() &&
            self.direction.is_none();
        match (self.kind.as_str(), self.value) {
            ("uri", Value::Text(text)) if plain => iri(text).map(Term::Iri),
            ("bnode", Value::Text(text)) if plain => Ok(blank(&text)),
            ("literal", Value::Text(text)) => {
                literal(
                    text,
                    self.datatype.as_deref(),
                    self.language.as_deref(),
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
    datatype: Option<&str>,
    language: Option<&str>,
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
                Literal::typed(text, iri(datatype.to_owned())?)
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
