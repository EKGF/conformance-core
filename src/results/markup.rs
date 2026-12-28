//! As much of XML as the results of queries need: elements, attributes, text
//! and namespaces. A document type is refused, because it can define texts
//! that grow without end.

use super::FormatError;

const XML: &str = "http://www.w3.org/XML/1998/namespace";
/// Elements inside elements.
const MAX_DEPTH: usize = 256;
/// Attributes of one element, with the namespaces. Looking for a name takes a
/// step for each.
const MAX_ATTRIBUTES: usize = 64;
/// Namespaces that are open at the same time.
const MAX_SPACES: usize = 256;

type Result<T> = std::result::Result<T, FormatError>;

/// A name with its namespace, which is empty when there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Name {
    pub(super) space: String,
    pub(super) local: String,
}

impl Name {
    pub(super) fn is(&self, space: &str, local: &str) -> bool {
        self.space == space && self.local == local
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Event {
    Start { name: Name, attributes: Vec<(Name, String)> },
    Text(String),
    End,
}

/// Reads a document piece by piece.
pub(super) struct Markup<'t> {
    text:   &'t str,
    rest:   &'t str,
    /// The names of the open elements as they are written, each with the
    /// number of namespaces before it.
    open:   Vec<(&'t str, usize)>,
    spaces: Vec<(&'t str, String)>,
    /// The element that started last has no content, so its end comes next.
    empty:  bool,
    /// The outermost element has started.
    root:   bool,
}

impl<'t> Markup<'t> {
    pub(super) fn new(text: &'t str) -> Result<Self> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let control = |c: char| {
            (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) ||
                matches!(c, '\u{fffe}' | '\u{ffff}')
        };
        let mut markup = Self {
            text,
            rest: text,
            open: Vec::new(),
            spaces: vec![("xml", XML.to_owned())],
            empty: false,
            root: false,
        };
        if let Some(at) = text.find(control) {
            markup.rest = &text[at..];
            return Err(markup.wrong("a character that XML doesn't allow"));
        }
        if let Some(rest) = text.strip_prefix("<?xml") &&
            rest.starts_with(|c: char| c.is_ascii_whitespace())
        {
            markup.rest = rest;
            markup.declaration()?;
        }
        Ok(markup)
    }

    fn wrong(&self, what: &str) -> FormatError {
        let before = &self.text[..self.text.len() - self.rest.len()];
        FormatError::wrong(what).at_line(before.matches('\n').count() + 1)
    }

    /// The text must be UTF-8 already, so another encoding is a mistake.
    fn declaration(&mut self) -> Result<()> {
        let text = self.through("?>")?;
        let encoding = text.split_once("encoding").map(|(_, value)| {
            value.trim_start_matches([' ', '\t', '\r', '\n', '='])
        });
        let is_utf8 = |value: &str| {
            let name = value.get(1..6);
            name.is_some_and(|name| name.eq_ignore_ascii_case("utf-8"))
        };
        if encoding.is_some_and(|value| !is_utf8(value)) {
            return Err(self.wrong("the encoding must be UTF-8"));
        }
        Ok(())
    }

    /// The text up to `end`, which is skipped too.
    fn through(&mut self, end: &str) -> Result<&'t str> {
        let Some((text, rest)) = self.rest.split_once(end) else {
            return Err(self.wrong(&format!("a {end:?} is missing")));
        };
        self.rest = rest;
        Ok(text)
    }

    /// The next piece, or none at the end of the document.
    pub(super) fn next(&mut self) -> Result<Option<Event>> {
        if std::mem::take(&mut self.empty) {
            return self.close().map(Some);
        }
        let mut text = String::new();
        loop {
            let end = self.rest.find('<').unwrap_or(self.rest.len());
            let part = &self.rest[..end];
            if part.contains("]]>") {
                return Err(self.wrong("a \"]]>\" in a text"));
            }
            text.push_str(&self.decoded(part)?);
            self.rest = &self.rest[end..];
            if let Some(rest) = self.rest.strip_prefix("<!--") {
                self.rest = rest;
                if self.through("--")?.ends_with('-') ||
                    !self.rest.starts_with('>')
                {
                    return Err(self.wrong("a \"--\" in a comment"));
                }
                self.rest = &self.rest[1..];
            } else if let Some(rest) = self.rest.strip_prefix("<![CDATA[") {
                if self.open.is_empty() {
                    return Err(self.wrong("text outside the element"));
                }
                self.rest = rest;
                text.push_str(&one_line_end(self.through("]]>")?));
            } else if let Some(rest) = self.rest.strip_prefix("<?") {
                self.rest = rest;
                self.through("?>")?;
            } else {
                break;
            }
        }
        if self.open.is_empty() {
            if !text.bytes().all(|byte| byte.is_ascii_whitespace()) {
                return Err(self.wrong("text outside the element"));
            }
        } else if !text.is_empty() {
            return Ok(Some(Event::Text(text)));
        }
        if self.rest.is_empty() {
            return if self.open.is_empty() && self.root {
                Ok(None)
            } else {
                Err(self.wrong("the document ends too early"))
            };
        }
        if let Some(rest) = self.rest.strip_prefix("</") {
            self.rest = rest;
            let name = self.name()?;
            self.space();
            if !self.rest.starts_with('>') ||
                self.open.last().is_none_or(|(open, _)| *open != name)
            {
                return Err(self.wrong(&format!("</{name}> has no start")));
            }
            self.rest = &self.rest[1..];
            return self.close().map(Some);
        }
        self.start().map(Some)
    }

    fn close(&mut self) -> Result<Event> {
        let Some((_, spaces)) = self.open.pop() else {
            return Err(self.wrong("an end without a start"));
        };
        self.spaces.truncate(spaces);
        Ok(Event::End)
    }

    fn space(&mut self) -> bool {
        let rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
        let some = rest.len() < self.rest.len();
        self.rest = rest;
        some
    }

    /// A name as it is written, with its prefix.
    fn name(&mut self) -> Result<&'t str> {
        let end = self
            .rest
            .find(|c: char| {
                c.is_ascii() &&
                    !c.is_ascii_alphanumeric() &&
                    !"_-.:".contains(c)
            })
            .unwrap_or(self.rest.len());
        let (name, rest) = self.rest.split_at(end);
        let good = name.split(':').count() <= 2 &&
            name.split(':').all(|part| {
                part.starts_with(|c: char| {
                    c.is_ascii_alphabetic() || c == '_' || !c.is_ascii()
                })
            });
        if !good {
            return Err(self.wrong("a name is expected"));
        }
        self.rest = rest;
        Ok(name)
    }

    fn start(&mut self) -> Result<Event> {
        if self.rest.starts_with("<!") {
            return Err(self.wrong("a document type is not read"));
        }
        if self.open.is_empty() && std::mem::replace(&mut self.root, true) {
            return Err(self.wrong("a second element"));
        }
        if self.open.len() >= MAX_DEPTH {
            return Err(self.wrong("too many elements inside each other"));
        }
        self.rest = &self.rest[1..];
        let name = self.name()?;
        self.open.push((name, self.spaces.len()));
        let (mut written, mut count) = (Vec::new(), 0);
        loop {
            let space = self.space();
            if let Some(rest) = self.rest.strip_prefix('>') {
                self.rest = rest;
                break;
            }
            if let Some(rest) = self.rest.strip_prefix("/>") {
                self.rest = rest;
                self.empty = true;
                break;
            }
            if !space {
                return Err(self.wrong("a '>' is expected"));
            }
            let (name, value) = self.attribute()?;
            count += 1;
            if count > MAX_ATTRIBUTES || self.spaces.len() > MAX_SPACES {
                return Err(self.wrong("too many attributes or namespaces"));
            }
            match name.strip_prefix("xmlns") {
                Some("") => self.spaces.push(("", value)),
                Some(prefix) if prefix.starts_with(':') => {
                    self.spaces.push((&prefix[1..], value));
                },
                _ => written.push((name, value)),
            }
        }
        let mut attributes: Vec<(Name, String)> = Vec::new();
        for (name, value) in written {
            let name = self.named(name, false)?;
            if attributes.iter().any(|(other, _)| *other == name) {
                return Err(self.wrong("an attribute is there twice"));
            }
            attributes.push((name, value));
        }
        Ok(Event::Start { name: self.named(name, true)?, attributes })
    }

    fn attribute(&mut self) -> Result<(&'t str, String)> {
        let name = self.name()?;
        self.space();
        let Some(rest) = self.rest.strip_prefix('=') else {
            return Err(self.wrong("a '=' is expected"));
        };
        self.rest = rest;
        self.space();
        let quote = if self.rest.starts_with('\'') {
            "'"
        } else {
            "\""
        };
        let Some(rest) = self.rest.strip_prefix(quote) else {
            return Err(self.wrong("a value in quotes is expected"));
        };
        self.rest = rest;
        let value = self.through(quote)?;
        if value.contains('<') {
            return Err(self.wrong("a '<' in an attribute"));
        }
        // A line end or a tab as such counts as a space there.
        let value = one_line_end(value).replace(['\n', '\t'], " ");
        Ok((name, self.decoded(&value)?))
    }

    fn named(&self, written: &str, is_element: bool) -> Result<Name> {
        let (prefix, local) = written.split_once(':').unwrap_or(("", written));
        let space = if prefix.is_empty() && !is_element {
            // The default namespace is not for attributes.
            String::new()
        } else {
            let known = self.spaces.iter().rev().find(|(p, _)| *p == prefix);
            match known {
                Some((_, space)) => space.clone(),
                None if prefix.is_empty() => String::new(),
                None => {
                    return Err(self.wrong(&format!(
                        "the prefix {prefix:?} has no namespace"
                    )));
                },
            }
        };
        Ok(Name { space, local: local.to_owned() })
    }

    /// Text with its references replaced.
    fn decoded(&self, text: &str) -> Result<String> {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('&') {
            out.push_str(&one_line_end(before));
            let c = after.split_once(';').and_then(|(name, after)| {
                rest = after;
                reference(name)
            });
            out.push(c.ok_or_else(|| {
                self.wrong("a '&' that is no reference to a character")
            })?);
        }
        out.push_str(&one_line_end(rest));
        Ok(out)
    }
}

/// Each line end as LF, as XML asks.
fn one_line_end(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn reference(name: &str) -> Option<char> {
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
