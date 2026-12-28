//! The reader of N-Triples and N-Quads.

use {
    super::{
        Fact,
        ReadError,
        ReadErrorKind,
        Term,
        lines::Lines,
        parser::Parser,
    },
    tokio::io::AsyncRead,
};

/// The longest line that is read, in bytes.
const MAX_LINE: usize = 1024 * 1024;

/// Which of the two syntaxes is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactSyntax {
    /// N-Triples: a fourth term is an error.
    NTriples,
    /// N-Quads: a fourth term names the graph.
    NQuads,
}

/// Which version of RDF is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RdfVersion {
    /// RDF 1.1.
    Rdf11,
    /// RDF 1.2: also triple terms, directions and the line `VERSION "1.2"`.
    Rdf12,
}

/// Which terms may stand where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TermPlaces {
    /// As the standard says.
    Standard,
    /// Any term in any place. Rules can give a literal as a subject, so the
    /// facts that a product returns are read this way.
    Generalized,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Settings {
    pub(super) syntax:  FactSyntax,
    pub(super) version: RdfVersion,
    pub(super) places:  TermPlaces,
}

/// Reads facts from a stream, one at a time.
///
/// It is strict: anything that is not in the grammar is an error. After an
/// error the reader gives nothing more.
#[derive(Debug)]
pub struct FactReader<R> {
    lines:    Lines<R>,
    settings: Settings,
    done:     bool,
}

impl<R: AsyncRead + Unpin> FactReader<R> {
    /// A reader for RDF 1.2, with terms only where the standard allows them.
    pub fn new(source: R, syntax: FactSyntax) -> Self {
        let settings = Settings {
            syntax,
            version: RdfVersion::Rdf12,
            places: TermPlaces::Standard,
        };
        Self {
            lines: Lines::new(source, MAX_LINE),
            settings,
            done: false,
        }
    }

    /// Reads another version of RDF.
    #[must_use]
    pub const fn version(mut self, version: RdfVersion) -> Self {
        self.settings.version = version;
        self
    }

    /// Sets which terms may stand where.
    #[must_use]
    pub const fn places(mut self, places: TermPlaces) -> Self {
        self.settings.places = places;
        self
    }

    /// The next fact, or none at the end.
    ///
    /// # Errors
    /// When the source can't be read or the next line is wrong.
    pub async fn next(&mut self) -> Result<Option<Fact>, ReadError> {
        while !self.done {
            let result = match self.lines.next().await {
                Ok(Some(line)) => Parser::new(line, self.settings).line(),
                Ok(None) => {
                    self.done = true;
                    return Ok(None);
                },
                Err(kind) => Err(kind),
            };
            match result {
                Ok(None) => {},
                Ok(Some(fact)) => return Ok(Some(fact)),
                Err(kind) => {
                    self.done = true;
                    return Err(ReadError { line: self.lines.number(), kind });
                },
            }
        }
        Ok(None)
    }
}

/// Reads one term of N-Triples 1.2.
pub(crate) fn read_term(text: &str) -> Result<Term, ReadErrorKind> {
    let settings = Settings {
        syntax:  FactSyntax::NTriples,
        version: RdfVersion::Rdf12,
        places:  TermPlaces::Generalized,
    };
    Parser::new(text, settings).only_term()
}
