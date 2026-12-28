//! The grammar of one line.

use {
    super::{
        BlankLabel,
        Direction,
        Fact,
        FactSyntax,
        LanguageTag,
        Literal,
        LiteralKind,
        RdfVersion,
        ReadErrorKind,
        Term,
        TermPlaces,
        TripleTerm,
        chars::{continues_label, starts_label},
        reader::Settings,
    },
    crate::index::IriText,
};

/// The deepest nesting of triple terms that is read.
const MAX_DEPTH: usize = 64;
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const LANG_STRING: &str =
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString";
const DIR_LANG_STRING: &str =
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#dirLangString";

type Result<T> = std::result::Result<T, ReadErrorKind>;

/// The place of a term in a fact.
#[derive(Clone, Copy)]
enum Place {
    Subject,
    Predicate,
    Object,
    Graph,
}

impl Place {
    const fn expected(self) -> &'static str {
        match self {
            Self::Subject => "an IRI or a blank node as subject",
            Self::Predicate => "an IRI as predicate",
            Self::Object => {
                "an IRI, a blank node, a literal or a triple term as object"
            },
            Self::Graph => "an IRI or a blank node as graph, or a '.'",
        }
    }
}

pub(super) struct Parser<'l> {
    line:     &'l str,
    rest:     &'l str,
    settings: Settings,
}

impl<'l> Parser<'l> {
    pub(super) const fn new(line: &'l str, settings: Settings) -> Self {
        Self { line, rest: line, settings }
    }

    /// The fact in this line. None for an empty line, a comment or a version.
    pub(super) fn line(mut self) -> Result<Option<Fact>> {
        self.space();
        if self.at_end() {
            return Ok(None);
        }
        if self.take("VERSION") {
            self.only_in_12("versions")?;
            self.space();
            self.string()?;
            self.end()?;
            return Ok(None);
        }
        let subject = self.term(Place::Subject, 0)?;
        let predicate = self.term(Place::Predicate, 0)?;
        let object = self.term(Place::Object, 0)?;
        let graph = if self.settings.syntax == FactSyntax::NQuads &&
            !self.rest.starts_with('.')
        {
            Some(self.term(Place::Graph, 0)?)
        } else {
            None
        };
        if !self.take(".") {
            return Err(self.expected("a '.'"));
        }
        self.end()?;
        Ok(Some(Fact { subject, predicate, object, graph }))
    }

    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
    }

    fn at_end(&self) -> bool {
        self.rest.is_empty() || self.rest.starts_with('#')
    }

    fn end(&mut self) -> Result<()> {
        self.space();
        if self.at_end() {
            Ok(())
        } else {
            Err(self.expected("the end of the line"))
        }
    }

    fn take(&mut self, text: &str) -> bool {
        self.rest
            .strip_prefix(text)
            .map(|rest| self.rest = rest)
            .is_some()
    }

    /// The place of `rest` in the line, in characters from 1.
    fn column(&self) -> usize {
        let used = self.line.len() - self.rest.len();
        self.line[..used].chars().count() + 1
    }

    fn expected(&self, expected: &'static str) -> ReadErrorKind {
        ReadErrorKind::Expected { expected, column: self.column() }
    }

    fn only_in_12(&self, what: &'static str) -> Result<()> {
        match self.settings.version {
            RdfVersion::Rdf12 => Ok(()),
            RdfVersion::Rdf11 => Err(ReadErrorKind::NotInRdf11(what)),
        }
    }

    /// One term and the space after it.
    fn term(&mut self, place: Place, depth: usize) -> Result<Term> {
        let any = self.settings.places == TermPlaces::Generalized;
        let term = if self.rest.starts_with("<<(") {
            if !any && !matches!(place, Place::Object) {
                return Err(self.expected(place.expected()));
            }
            self.only_in_12("triple terms")?;
            self.triple(depth)?
        } else if self.rest.starts_with('<') {
            Term::Iri(self.iri()?)
        } else if self.rest.starts_with("_:") &&
            (any || !matches!(place, Place::Predicate))
        {
            Term::Blank(self.blank()?)
        } else if self.rest.starts_with('"') &&
            (any || matches!(place, Place::Object))
        {
            Term::Literal(self.literal()?)
        } else {
            return Err(self.expected(place.expected()));
        };
        self.space();
        Ok(term)
    }

    fn triple(&mut self, depth: usize) -> Result<Term> {
        if depth >= MAX_DEPTH {
            return Err(ReadErrorKind::TooDeep { limit: MAX_DEPTH });
        }
        self.take("<<(");
        self.space();
        let subject = self.term(Place::Subject, depth + 1)?;
        let predicate = self.term(Place::Predicate, depth + 1)?;
        let object = self.term(Place::Object, depth + 1)?;
        if !self.take(")>>") {
            return Err(self.expected("')>>'"));
        }
        Ok(Term::Triple(Box::new(TripleTerm {
            subject,
            predicate,
            object,
        })))
    }

    fn iri(&mut self) -> Result<IriText> {
        self.take("<");
        let mut text = String::new();
        loop {
            match self.rest.chars().next() {
                Some('>') => break,
                Some('\\') => text.push(self.unicode_escape()?),
                Some(c) => {
                    text.push(c);
                    self.rest = &self.rest[c.len_utf8()..];
                },
                None => return Err(self.expected("a '>'")),
            }
        }
        self.take(">");
        IriText::new(text)
            .map_err(|error| ReadErrorKind::Iri(error.value().to_owned()))
    }

    fn blank(&mut self) -> Result<BlankLabel> {
        self.take("_:");
        let colon = self.settings.version == RdfVersion::Rdf11;
        if !self.rest.starts_with(|c| starts_label(c, colon)) {
            return Err(self.expected("a blank node label"));
        }
        let end = self
            .rest
            .find(|c| !continues_label(c, colon))
            .unwrap_or(self.rest.len());
        // A '.' at the end belongs to the statement.
        let label = self.rest[..end].trim_end_matches('.');
        self.rest = &self.rest[label.len()..];
        Ok(BlankLabel::from_checked(label))
    }

    fn literal(&mut self) -> Result<Literal> {
        let lexical = self.string()?;
        self.space();
        let kind = if self.take("^^") {
            self.space();
            if !self.rest.starts_with('<') {
                return Err(self.expected("an IRI as datatype"));
            }
            let datatype = self.iri()?;
            match datatype.as_str() {
                XSD_STRING => LiteralKind::String,
                LANG_STRING | DIR_LANG_STRING => {
                    return Err(ReadErrorKind::LanguageMissing(datatype.into()));
                },
                _ => LiteralKind::Typed(datatype),
            }
        } else if self.take("@") {
            self.language()?
        } else {
            LiteralKind::String
        };
        Ok(Literal { lexical, kind })
    }

    fn language(&mut self) -> Result<LiteralKind> {
        let end = self
            .rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .unwrap_or(self.rest.len());
        let (text, rest) = self.rest.split_at(end);
        let wrong = || ReadErrorKind::Language(text.to_owned());
        let (tag, direction) = match text.split_once("--") {
            None => (text, None),
            Some((tag, "ltr")) => (tag, Some(Direction::LeftToRight)),
            Some((tag, "rtl")) => (tag, Some(Direction::RightToLeft)),
            Some(_) => return Err(wrong()),
        };
        if direction.is_some() {
            self.only_in_12("directions")?;
        }
        let tag = LanguageTag::parse(tag).ok_or_else(wrong)?;
        self.rest = rest;
        Ok(LiteralKind::Language { tag, direction })
    }

    fn string(&mut self) -> Result<String> {
        if !self.take("\"") {
            return Err(self.expected("a '\"'"));
        }
        let mut text = String::new();
        loop {
            let Some(at) = self.rest.find(['"', '\\']) else {
                self.rest = "";
                return Err(self.expected("a '\"' at the end of the text"));
            };
            text.push_str(&self.rest[..at]);
            self.rest = &self.rest[at..];
            if self.take("\"") {
                return Ok(text);
            }
            text.push(self.escape()?);
        }
    }

    fn escape(&mut self) -> Result<char> {
        let c = match self.rest.as_bytes().get(1) {
            Some(b't') => '\t',
            Some(b'b') => '\u{8}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b'f') => '\u{c}',
            Some(b'"') => '"',
            Some(b'\'') => '\'',
            Some(b'\\') => '\\',
            _ => return self.unicode_escape(),
        };
        self.rest = &self.rest[2..];
        Ok(c)
    }

    /// `\u` with four digits or `\U` with eight.
    fn unicode_escape(&mut self) -> Result<char> {
        let length = match self.rest.as_bytes().get(1) {
            Some(b'u') => 4,
            Some(b'U') => 8,
            _ => {
                return Err(ReadErrorKind::Escape { column: self.column() });
            },
        };
        let c = self
            .rest
            .get(2..2 + length)
            .filter(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .and_then(char::from_u32)
            .ok_or_else(|| ReadErrorKind::Escape { column: self.column() })?;
        self.rest = &self.rest[2 + length..];
        Ok(c)
    }
}
