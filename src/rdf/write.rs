//! Facts as N-Quads.

use {
    super::{Direction, Fact, Literal, LiteralKind, Term, TripleTerm},
    std::fmt::{self, Display, Formatter, Write as _},
};

/// One line of N-Quads, without the line end.
impl Display for Fact {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for term in self.terms() {
            write!(f, "{term} ")?;
        }
        f.write_char('.')
    }
}

impl Display for Term {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Iri(iri) => write!(f, "<{iri}>"),
            Self::Blank(label) => write!(f, "_:{}", label.as_str()),
            Self::Literal(literal) => literal.fmt(f),
            Self::Triple(triple) => triple.fmt(f),
        }
    }
}

impl Display for TripleTerm {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<<( {} {} {} )>>",
            self.subject(),
            self.predicate(),
            self.object()
        )
    }
}

impl Display for Literal {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for c in self.lexical().chars() {
            match c {
                '"' => f.write_str("\\\"")?,
                '\\' => f.write_str("\\\\")?,
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                c if c.is_control() => write!(f, "\\u{:04X}", u32::from(c))?,
                c => f.write_char(c)?,
            }
        }
        f.write_char('"')?;
        match self.kind() {
            LiteralKind::String => Ok(()),
            LiteralKind::Typed(datatype) => write!(f, "^^<{datatype}>"),
            LiteralKind::Language { tag, direction } => {
                write!(f, "@{}", tag.as_str())?;
                match direction {
                    None => Ok(()),
                    Some(Direction::LeftToRight) => f.write_str("--ltr"),
                    Some(Direction::RightToLeft) => f.write_str("--rtl"),
                }
            },
        }
    }
}
