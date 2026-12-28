//! Which characters may be in a blank node label.

/// `PN_CHARS_BASE` of the grammar.
const fn is_base(c: char) -> bool {
    matches!(c,
        'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

/// Whether a label may start with this character. RDF 1.1 also allows `:`.
pub(super) const fn starts_label(c: char, colon: bool) -> bool {
    is_base(c) || c == '_' || c.is_ascii_digit() || (colon && c == ':')
}

/// Whether this character may be in a label. A `.` may be, but not at the end.
pub(super) const fn continues_label(c: char, colon: bool) -> bool {
    starts_label(c, colon) ||
        matches!(c, '-' | '.' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

/// Whether this is `VARNAME` of the grammar of SPARQL.
pub(crate) fn is_variable_name(text: &str) -> bool {
    text.starts_with(|c| starts_label(c, false)) &&
        text.chars()
            .all(|c| continues_label(c, false) && !matches!(c, '-' | '.'))
}
