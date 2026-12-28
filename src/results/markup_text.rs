//! Line ends and references in the text of XML.

use std::borrow::Cow;

/// Each line end as LF, as XML asks.
pub(super) fn one_line_end(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n").into()
    } else {
        text.into()
    }
}

/// The character of `&name;`, without a document type.
pub(super) fn reference(name: &str) -> Option<char> {
    let number = |digits: &str, radix| {
        digits
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
            .then(|| u32::from_str_radix(digits, radix).ok())
            .flatten()
            .and_then(char::from_u32)
            .filter(|c| *c >= ' ' || matches!(c, '\t' | '\n' | '\r'))
    };
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let digits = name.strip_prefix('#')?;
            match digits.strip_prefix('x') {
                Some(digits) => number(digits, 16),
                None => number(digits, 10),
            }
        },
    }
}
