//! Texts in Turtle.

use std::fmt::{self, Display, Formatter, Write as _};

/// A text in quotes, with escapes.
pub(super) struct Quoted<'t>(pub(super) &'t str);

impl Display for Quoted<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_char('"')?;
        for c in self.0.chars() {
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
        f.write_char('"')
    }
}

#[cfg(test)]
mod tests {
    use super::Quoted;

    #[test]
    fn a_text_can_not_end_its_quotes() {
        assert_eq!(
            Quoted("a\"b\\\n\u{1}\u{e9}").to_string(),
            "\"a\\\"b\\\\\\n\\u0001\u{e9}\""
        );
    }
}
