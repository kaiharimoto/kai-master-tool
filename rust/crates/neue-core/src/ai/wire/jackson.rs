//! What Kotlin's Anthropic library does to JSON on its way through (Jackson's reader and writer, as the library sets them):
//! the first value of a text is read and whatever follows it let be, a number is kept as the `Int` or `Double` it reads
//! as, and is written so again.
//!
//! Parity lanes: `anthropic-request`, `anthropic-stream`.

use crate::json::{Element, Object};
use crate::kotlin;

/// How deep Jackson reads (`StreamReadConstraints`).
const DEPTH: usize = 1000;
/// The longest number it reads.
const DIGITS: usize = 1000;

/// Why a text did not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unread {
    /// It ended too soon: `JsonEOFException`, which the app takes for the network's (`Unreachable`).
    Cut,
    /// It is no JSON: `JsonParseException`.
    Wrong,
}

/// `readTree(text)`: the first value of `text` and where it ended, none when there is none at all.
///
/// # Errors
///
/// It is cut short, or no JSON.
pub(crate) fn read(text: &str) -> Result<Option<(Element, usize)>, Unread> {
    let mut reader = Reader { text, at: 0, depth: 0 };
    reader.space();
    if reader.peek().is_none() {
        return Ok(None);
    }
    let value = reader.value()?;
    Ok(Some((value, reader.at)))
}

/// Whether anything but space is left of `text` from `at`: `FAIL_ON_TRAILING_TOKENS`.
#[must_use]
pub(crate) fn goes_on(text: &str, at: usize) -> bool {
    let mut reader = Reader { text, at, depth: 0 };
    reader.space();
    reader.peek().is_some()
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    depth: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    fn value(&mut self) -> Result<Element, Unread> {
        self.space();
        match self.peek().ok_or(Unread::Cut)? {
            b'"' => self.quoted().map(Element::string),
            open @ (b'{' | b'[') => {
                self.depth += 1;
                if self.depth > DEPTH {
                    return Err(Unread::Wrong);
                }
                self.at += 1;
                let nested = if open == b'{' { self.object() } else { self.array() };
                self.depth -= 1;
                nested
            }
            b'-' | b'0'..=b'9' => self.number(),
            _ => self.word(),
        }
    }

    fn word(&mut self) -> Result<Element, Unread> {
        let rest = &self.text[self.at..];
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
        self.at += end;
        match &rest[..end] {
            "null" => Ok(Element::Null),
            word @ ("true" | "false") => Ok(Element::literal(word)),
            _ => Err(Unread::Wrong),
        }
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - from
    }

    fn number(&mut self) -> Result<Element, Unread> {
        let from = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        let first = self.at;
        let whole = self.digits();
        // A number cut before a digit is cut short, but not one cut after its point.
        let short = |this: &Self| if this.peek().is_none() { Unread::Cut } else { Unread::Wrong };
        let led = whole > 1 && self.text.as_bytes().get(first) == Some(&b'0');
        if whole == 0 {
            return Err(short(self));
        }
        if led {
            return Err(Unread::Wrong);
        }
        let mut decimal = false;
        if self.peek() == Some(b'.') {
            decimal = true;
            self.at += 1;
            if self.digits() == 0 {
                return Err(Unread::Wrong);
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            decimal = true;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if self.digits() == 0 {
                return Err(short(self));
            }
        }
        let said = &self.text[from..self.at];
        if said.len() > DIGITS || self.depth == 0 && !matches!(self.peek(), None | Some(b' ' | b'\n' | b'\r' | b'\t')) {
            return Err(Unread::Wrong);
        }
        Ok(number(said, decimal))
    }

    /// A quoted string, its first quote not yet read. A half of a pair of units alone is `?`, as everywhere in the port.
    fn quoted(&mut self) -> Result<String, Unread> {
        self.at += 1;
        let mut units: Vec<u16> = Vec::new();
        let mut out = String::new();
        let settle = |units: &mut Vec<u16>, out: &mut String| {
            out.extend(char::decode_utf16(units.drain(..)).map(|c| c.unwrap_or('?')));
        };
        loop {
            let c = self.text[self.at..].chars().next().ok_or(Unread::Cut)?;
            self.at += c.len_utf8();
            let plain = match c {
                '"' => {
                    settle(&mut units, &mut out);
                    return Ok(out);
                }
                '\0'..='\u{1f}' => return Err(Unread::Wrong),
                '\\' => {
                    let escape = self.text[self.at..].chars().next().ok_or(Unread::Cut)?;
                    self.at += escape.len_utf8();
                    match escape {
                        '"' | '\\' | '/' => escape,
                        'b' => '\u{8}',
                        'f' => '\u{c}',
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        'u' => {
                            let mut unit = 0u16;
                            for _ in 0..4 {
                                let digit = self.peek().ok_or(Unread::Cut)?;
                                let digit = char::from(digit).to_digit(16).ok_or(Unread::Wrong)?;
                                unit = unit << 4 | u16::try_from(digit).unwrap_or(0);
                                self.at += 1;
                            }
                            units.push(unit);
                            continue;
                        }
                        _ => return Err(Unread::Wrong),
                    }
                }
                other => other,
            };
            settle(&mut units, &mut out);
            out.push(plain);
        }
    }

    /// What must come after a comma: a text that ends there is to Jackson no text cut short but one with a value missing.
    fn after_comma(&mut self) -> Result<(), Unread> {
        self.space();
        if self.peek().is_none() { Err(Unread::Wrong) } else { Ok(()) }
    }

    fn object(&mut self) -> Result<Element, Unread> {
        let mut object = Object::default();
        self.space();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Element::Object(object));
        }
        loop {
            self.space();
            if self.peek().ok_or(Unread::Cut)? != b'"' {
                return Err(Unread::Wrong);
            }
            let key = self.quoted()?;
            self.space();
            if self.peek().ok_or(Unread::Cut)? != b':' {
                return Err(Unread::Wrong);
            }
            self.at += 1;
            object.put(key, self.value()?);
            self.space();
            let next = self.peek().ok_or(Unread::Cut)?;
            self.at += 1;
            match next {
                b',' => self.after_comma()?,
                b'}' => return Ok(Element::Object(object)),
                _ => return Err(Unread::Wrong),
            }
        }
    }

    fn array(&mut self) -> Result<Element, Unread> {
        let mut items = Vec::new();
        self.space();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Element::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.space();
            let next = self.peek().ok_or(Unread::Cut)?;
            self.at += 1;
            match next {
                b',' => self.after_comma()?,
                b']' => return Ok(Element::Array(items)),
                _ => return Err(Unread::Wrong),
            }
        }
    }
}

/// A number as `numberValue()` holds it and writes it again: a whole one as it is, any other as a `Double`, and one past
/// a `Double` in quotes.
fn number(said: &str, decimal: bool) -> Element {
    if !decimal {
        return Element::literal(if said == "-0" { "0" } else { said });
    }
    let value: f64 = said.parse().unwrap_or(0.0);
    let written = kotlin::double_to_string(value);
    if value.is_finite() { Element::literal(written) } else { Element::string(written) }
}

/// A value as the library would hold it had it read it: its numbers as [`read`] makes them. For a value the app holds
/// already, whose text is the model's own (`1.50`).
#[must_use]
pub(crate) fn settled(value: &Element) -> Element {
    match value {
        Element::Primitive { content, is_string: false } => match read(content) {
            Ok(Some((read, _))) => read,
            _ => value.clone(),
        },
        Element::Array(items) => Element::Array(items.iter().map(settled).collect()),
        Element::Object(object) => {
            let mut out = Object::default();
            for (key, value) in object.entries() {
                out.push(key, settled(value));
            }
            Element::Object(out)
        }
        other => other.clone(),
    }
}

/// `writeValueAsString(value)`: a control character's escape in capitals, everything else as it is.
#[must_use]
pub(crate) fn write(value: &Element) -> String {
    let mut out = String::new();
    put(&mut out, value);
    out
}

fn put(out: &mut String, value: &Element) {
    match value {
        Element::Null => out.push_str("null"),
        Element::Primitive { content, is_string: false } => out.push_str(content),
        Element::Primitive { content, is_string: true } => quote(out, content),
        Element::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                put(out, item);
            }
            out.push(']');
        }
        Element::Object(object) => {
            out.push('{');
            for (i, (key, value)) in object.entries().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(out, key);
                out.push(':');
                put(out, value);
            }
            out.push('}');
        }
    }
}

fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\0'..='\u{1f}' => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            other => out.push(other),
        }
    }
    out.push('"');
}

/// `JsonValue.toString()`: a value as the library's own errors say it (`{type=x, a=[1, null]}`).
#[must_use]
pub(crate) fn said(value: &Element) -> String {
    match value {
        Element::Null => "null".to_string(),
        Element::Primitive { content, .. } => content.clone(),
        Element::Array(items) => format!("[{}]", items.iter().map(said).collect::<Vec<_>>().join(", ")),
        Element::Object(object) => {
            let entries: Vec<String> = object.entries().map(|(k, v)| format!("{k}={}", said(v))).collect();
            format!("{{{}}}", entries.join(", "))
        }
    }
}
