//! kotlinx.serialization's JSON tree, as the Kotlin app reads and writes the parts of a file it does not own.
//!
//! A deck file's `#ydkx-extended` payload is kept whole and written back (`YdkCodec`), so this is the shape a
//! payload has in between: kotlinx's `JsonElement`, read with `Json { isLenient = true }` and written by
//! `encodeToString`. It is not `serde_json::Value`, which answers differently in four ways that matter here:
//!
//! - **A number keeps its text when read**, and is read again when written: as a `Long`, else a `ULong`, else a
//!   `Double` printed the JVM's way, else `true` or `false`, else a quoted string (`1e2` is written `100.0`, `0x10` is
//!   written `"0x10"`, and `Infinity` cannot be written at all).
//! - **A word need not be quoted** (`{abc: def}`), as the lenient reader takes it; `null` alone is null.
//! - **A key given twice keeps the first one's place and the last one's value.** Keys keep their order.
//! - **Two literals are equal by their text**: `1.0` is not `1`.
//!
//! The `kotlinx-json` lane holds both directions to kotlinx's answers.
//!
//! Where it cannot be the same: a `\uD800` escape with no other half is text Kotlin's `String` holds and Rust's
//! cannot; it is read as `?`, which is what the JVM writes for it to a file. Nesting deeper than [`DEPTH`] is refused,
//! where kotlinx would go on.

use std::collections::HashMap;
use std::fmt;

use crate::kotlin;

/// The deepest nesting read. A file nested deeper is refused rather than read with the stack running out.
const DEPTH: usize = 500;

/// A JSON value: kotlinx's `JsonElement`.
#[derive(Debug, Clone)]
pub enum Element {
    /// `JsonNull`.
    Null,
    /// `JsonPrimitive`: `content` is the text of a string, or of anything else as written (a number, `true`, a word).
    Primitive {
        /// The text.
        content: String,
        /// Whether it was a quoted string.
        is_string: bool,
    },
    /// `JsonArray`.
    Array(Vec<Element>),
    /// `JsonObject`.
    Object(Object),
}

impl PartialEq for Element {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Primitive { content: a, is_string: x }, Self::Primitive { content: b, is_string: y }) => {
                a == b && x == y
            }
            (Self::Array(a), Self::Array(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => a == b,
            _ => false,
        }
    }
}

impl Element {
    /// A quoted string.
    pub fn string(text: impl Into<String>) -> Self {
        Self::Primitive { content: text.into(), is_string: true }
    }

    /// A number, `true` or `false`, as its text: kotlinx's `JsonPrimitive(Number)` and `JsonPrimitive(Boolean)`.
    pub fn literal(text: impl Into<String>) -> Self {
        Self::Primitive { content: text.into(), is_string: false }
    }

    /// `(element as? JsonPrimitive)?.content`: the text of a primitive, and `null` for null, which kotlinx counts
    /// among its primitives; none for a list or an object.
    #[must_use]
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::Null => Some("null"),
            Self::Primitive { content, .. } => Some(content),
            _ => None,
        }
    }

    /// `(element as? JsonPrimitive)?.intOrNull`: the text read as a whole number the way kotlinx reads one, with
    /// spaces round it allowed; none for anything else, null included.
    #[must_use]
    pub fn int_or_null(&self) -> Option<i32> {
        self.long_or_null().and_then(|n| i32::try_from(n).ok())
    }

    /// `(element as? JsonPrimitive)?.longOrNull`, as [`Element::int_or_null`] reads an `Int`.
    #[must_use]
    pub fn long_or_null(&self) -> Option<i64> {
        let Self::Primitive { content, .. } = self else { return None };
        let inner = content.trim_matches([' ', '\n', '\r', '\t']);
        decode_long(&Self::literal(inner)).ok()
    }

    /// The object, when this is one.
    #[must_use]
    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }
}

/// From how many keys on an object remembers where each stands.
const MANY: usize = 64;

/// Where each key of a large object stands first.
#[derive(Debug, Clone)]
struct Places(HashMap<String, usize>);

/// `JsonObject`: keys in the order they were first given, each once. Two objects are equal when they hold the same
/// keys with equal values, in whatever order.
#[derive(Debug, Clone, Default)]
pub struct Object {
    entries: Vec<(String, Element)>,
    /// Where each key stands, once there are [`MANY`] and while each was put in by its key: looked for one by one, a file of a
    /// hundred thousand keys would take minutes to read.
    places: Option<Box<Places>>,
    /// Two of its entries stood without a comma between them, which kotlinx's typed reader lets by in a class and
    /// nowhere else.
    loose: bool,
    /// One of its keys was the word `null`, not quoted, which kotlinx's tree takes and its typed reader refuses.
    null_key: bool,
    /// It is no JSON, a list or an object whose brackets and quotes close and no more: kotlinx's typed reader passes over
    /// one under a key its class does not have (`skipElement`), and refuses it anywhere else.
    broken: bool,
}

impl PartialEq for Object {
    fn eq(&self, other: &Self) -> bool {
        if self.entries.len() != other.entries.len() {
            return false;
        }
        // Most often each stands where the other's does; else the other's are found by one list of their places.
        let mut first = None;
        self.entries.iter().enumerate().all(|(i, (key, value))| {
            let at = if i < MANY {
                other.place(key)
            } else {
                first.get_or_insert_with(|| other.first_places()).get(key.as_str()).copied()
            };
            at.is_some_and(|at| other.entries[at].1 == *value)
        })
    }
}

impl Object {
    /// Where the first of its entries under `key` stands.
    fn place(&self, key: &str) -> Option<usize> {
        match &self.places {
            Some(places) => places.0.get(key).copied(),
            None => self.entries.iter().position(|(k, _)| k == key),
        }
    }

    /// Where each key stands first.
    fn first_places(&self) -> HashMap<&str, usize> {
        let mut places = HashMap::with_capacity(self.entries.len());
        for (at, (key, _)) in self.entries.iter().enumerate() {
            places.entry(key.as_str()).or_insert(at);
        }
        places
    }

    /// The value under `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Element> {
        self.place(key).map(|at| &self.entries[at].1)
    }

    /// Puts `value` under `key`: in the key's place when it is there, at the end when it is not.
    pub fn put(&mut self, key: impl Into<String>, value: Element) {
        let key = key.into();
        if self.places.is_none() && self.entries.len() >= MANY {
            let places = self.first_places().into_iter().map(|(key, at)| (key.to_string(), at)).collect();
            self.places = Some(Box::new(Places(places)));
        }
        if let Some(at) = self.place(&key) {
            self.entries[at].1 = value;
            return;
        }
        if let Some(places) = &mut self.places {
            places.0.insert(key.clone(), self.entries.len());
        }
        self.entries.push((key, value));
    }

    /// Adds `value` under `key` at the end, even when the key is there: an object as the stream reader meets it,
    /// a key given twice twice.
    pub fn push(&mut self, key: impl Into<String>, value: Element) {
        let key = key.into();
        if let Some(places) = &mut self.places {
            places.0.entry(key.clone()).or_insert(self.entries.len());
        }
        self.entries.push((key, value));
    }

    /// Whether a comma was missing between two of its entries (see [`parse_stream`]).
    #[must_use]
    pub(crate) fn is_loose(&self) -> bool {
        self.loose
    }

    /// Whether a key was the word `null`, not quoted (see [`parse_stream`]).
    #[must_use]
    pub(crate) fn has_null_key(&self) -> bool {
        self.null_key
    }

    /// Whether it stands for a value that is no JSON (see [`parse_skipping`]).
    #[must_use]
    pub(crate) fn is_broken(&self) -> bool {
        self.broken
    }

    /// The keys, in their order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(key, _)| key.as_str())
    }

    /// The entries, in their order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &Element)> {
        self.entries.iter().map(|(key, value)| (key.as_str(), value))
    }

    /// Whether it holds no key.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// `JsonDecodingException`: the text is not JSON kotlinx reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodingError {
    /// Where, in UTF-8 bytes.
    pub at: usize,
    /// What was wrong.
    pub what: &'static str,
}

impl fmt::Display for DecodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not JSON at byte {}: {}", self.at, self.what)
    }
}

impl std::error::Error for DecodingError {}

/// `JsonEncodingException`: a value kotlinx cannot write, a number that is not finite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodingError {
    /// The literal's text.
    pub content: String,
}

impl fmt::Display for EncodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not a finite number and cannot be written", self.content)
    }
}

impl std::error::Error for EncodingError {}

/// What kotlinx's lexer makes of a character between tokens.
#[derive(PartialEq, Eq)]
enum Class {
    Space,
    Token,
    Invalid,
    Other,
}

fn class(c: char) -> Class {
    match c {
        ' ' | '\n' | '\r' | '\t' => Class::Space,
        // A backslash is an escape's beginning, which no word holds: `{"a":b\c}` is refused.
        '{' | '}' | '[' | ']' | ',' | ':' | '"' | '\\' => Class::Token,
        '\0'..='\u{1f}' => Class::Invalid,
        _ => Class::Other,
    }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    depth: usize,
    /// Every entry of an object as it came, a key given twice twice: what kotlinx's typed reader sees.
    stream: bool,
    /// Keys quoted, as kotlinx's reader wants them when it is not lenient; values may still be words.
    quoted_keys: bool,
    /// Where each list and object already passed over ends, by where it begins, so that none is passed over twice; none
    /// where a value that is no JSON fails the whole.
    skipped: Option<HashMap<usize, usize>>,
}

impl Reader<'_> {
    fn fail(&self, what: &'static str) -> DecodingError {
        DecodingError { at: self.at, what }
    }

    fn peek(&self) -> Option<char> {
        self.text.get(self.at..)?.chars().next()
    }

    fn skip_space(&mut self) {
        while let Some(c) = self.peek() {
            if class(c) != Class::Space {
                break;
            }
            self.at += c.len_utf8();
        }
    }

    fn expect(&mut self, token: char, what: &'static str) -> Result<(), DecodingError> {
        self.skip_space();
        if self.peek() == Some(token) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.fail(what))
        }
    }

    /// A string or a word, as a key or a value: `(text, quoted)`.
    fn text(&mut self) -> Result<(String, bool), DecodingError> {
        self.skip_space();
        match self.peek() {
            Some('"') => {
                self.at += 1;
                self.quoted().map(|text| (text, true))
            }
            Some(c) if class(c) == Class::Other => {
                let start = self.at;
                while let Some(c) = self.peek() {
                    if class(c) != Class::Other {
                        break;
                    }
                    self.at += c.len_utf8();
                }
                Ok((self.text.get(start..self.at).unwrap_or_default().to_string(), false))
            }
            _ => Err(self.fail("expected a string or a word")),
        }
    }

    /// The rest of a quoted string, its opening quote read.
    fn quoted(&mut self) -> Result<String, DecodingError> {
        let mut out = String::new();
        // A first half of a pair, waiting for its second.
        let mut high: Option<u16> = None;
        loop {
            let c = self.peek().ok_or_else(|| self.fail("a string with no end"))?;
            self.at += c.len_utf8();
            let unit = match c {
                '"' => {
                    if high.is_some() {
                        out.push('?');
                    }
                    return Ok(out);
                }
                '\\' => {
                    let escape = self.peek().ok_or_else(|| self.fail("an escape with no end"))?;
                    self.at += escape.len_utf8();
                    let named = match escape {
                        '"' => Some('"'),
                        '\\' => Some('\\'),
                        '/' => Some('/'),
                        'b' => Some('\u{8}'),
                        'f' => Some('\u{c}'),
                        'n' => Some('\n'),
                        'r' => Some('\r'),
                        't' => Some('\t'),
                        'u' => None,
                        _ => return Err(self.fail("an escape kotlinx does not know")),
                    };
                    if let Some(c) = named {
                        Err(c)
                    } else {
                        let hex = self.text.get(self.at..self.at + 4).ok_or_else(|| self.fail("a short \\u escape"))?;
                        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                            return Err(self.fail("a \\u escape that is not hex"));
                        }
                        let unit =
                            u16::from_str_radix(hex, 16).map_err(|_| self.fail("a \\u escape that is not hex"))?;
                        self.at += 4;
                        Ok(unit)
                    }
                }
                c => Err(c),
            };
            // Either a whole character, or one UTF-16 unit from an escape.
            match unit {
                Err(c) => {
                    if high.take().is_some() {
                        out.push('?');
                    }
                    out.push(c);
                }
                Ok(unit) => match (high.take(), unit) {
                    (Some(first), 0xdc00..=0xdfff) => {
                        out.extend(char::decode_utf16([first, unit]).map(|c| c.unwrap_or('?')));
                    }
                    (first, 0xd800..=0xdbff) => {
                        if first.is_some() {
                            out.push('?');
                        }
                        high = Some(unit);
                    }
                    (first, _) => {
                        if first.is_some() {
                            out.push('?');
                        }
                        out.push(char::from_u32(u32::from(unit)).unwrap_or('?'));
                    }
                },
            }
        }
    }

    fn value(&mut self) -> Result<Element, DecodingError> {
        self.skip_space();
        match self.peek() {
            Some('{') => self.nested(Self::object),
            Some('[') => self.nested(Self::array),
            _ => {
                let (text, quoted) = self.text()?;
                Ok(if !quoted && text == "null" {
                    Element::Null
                } else {
                    Element::Primitive { content: text, is_string: quoted }
                })
            }
        }
    }

    /// The value under a key: an object marked broken for a list or an object that is no JSON where that may be passed over.
    fn member(&mut self) -> Result<Element, DecodingError> {
        self.skip_space();
        let (start, depth) = (self.at, self.depth);
        let failed = match self.value() {
            Err(failed) if self.skipped.is_some() && matches!(self.text.as_bytes().get(start), Some(b'{' | b'[')) => {
                failed
            }
            read => return read,
        };
        (self.at, self.depth) = (start, depth);
        if self.skip().is_ok() {
            return Ok(Element::Object(Object { broken: true, ..Object::default() }));
        }
        // What holds it cannot be passed over either: it would end at the same place.
        self.skipped = None;
        Err(failed)
    }

    /// kotlinx's `skipElement`, for a list or an object: on to the bracket that closes it, with nothing between looked at
    /// but the brackets and the quoted strings.
    fn skip(&mut self) -> Result<(), DecodingError> {
        let mut open: Vec<(char, usize)> = Vec::new();
        loop {
            self.skip_space();
            let at = self.at;
            let c = self.peek().ok_or_else(|| self.fail("a bracket with no end"))?;
            self.at += c.len_utf8();
            match c {
                '"' => {
                    self.quoted()?;
                }
                '{' | '[' => match self.skipped.as_ref().and_then(|ends| ends.get(&at)) {
                    Some(end) => self.at = *end,
                    None => open.push((c, at)),
                },
                '}' | ']' => {
                    let closes = open.pop().filter(|(bracket, _)| (*bracket == '{') == (c == '}'));
                    let (_, begin) = closes.ok_or_else(|| self.fail("a bracket closed by another's end"))?;
                    if let Some(ends) = &mut self.skipped {
                        ends.insert(begin, self.at);
                    }
                }
                _ => {}
            }
            if open.is_empty() {
                return Ok(());
            }
        }
    }

    fn nested(&mut self, read: fn(&mut Self) -> Result<Element, DecodingError>) -> Result<Element, DecodingError> {
        self.depth += 1;
        if self.depth > DEPTH {
            return Err(self.fail("nested deeper than this reader goes"));
        }
        self.at += 1;
        let value = read(self);
        self.depth -= 1;
        value
    }

    fn object(&mut self) -> Result<Element, DecodingError> {
        let mut object = Object::default();
        self.skip_space();
        if self.peek() == Some('}') {
            self.at += 1;
            return Ok(Element::Object(object));
        }
        loop {
            let (key, quoted) = self.text()?;
            if self.quoted_keys && !quoted {
                return Err(self.fail("a key that is not quoted"));
            }
            self.expect(':', "expected ':' after a key")?;
            let value = self.member()?;
            if self.stream {
                object.null_key |= !quoted && key == "null";
                object.entries.push((key, value));
            } else {
                object.put(key, value);
            }
            self.skip_space();
            match self.peek() {
                Some(',') => {
                    self.at += 1;
                    self.skip_space();
                    if self.peek() == Some('}') {
                        return Err(self.fail("a comma before the end of an object"));
                    }
                }
                Some('}') => {
                    self.at += 1;
                    return Ok(Element::Object(object));
                }
                Some(c) if self.stream && !matches!(c, ']' | ':') => object.loose = true,
                _ => return Err(self.fail("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self) -> Result<Element, DecodingError> {
        let mut items = Vec::new();
        self.skip_space();
        if self.peek() == Some(']') {
            self.at += 1;
            return Ok(Element::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_space();
            match self.peek() {
                Some(',') => {
                    self.at += 1;
                    self.skip_space();
                    if self.peek() == Some(']') {
                        return Err(self.fail("a comma before the end of an array"));
                    }
                }
                Some(']') => {
                    self.at += 1;
                    if self.stream {
                        return Ok(Element::Array(items));
                    }
                    // Kotlin's tree reads on past the bracket while what follows it may begin a value.
                    self.skip_space();
                    if self.peek().is_none_or(|c| matches!(c, '}' | ']' | ':' | ',')) {
                        return Ok(Element::Array(items));
                    }
                }
                _ => return Err(self.fail("expected ',' or ']'")),
            }
        }
    }
}

/// `Json { isLenient = true }.parseToJsonElement(text)`.
pub fn parse(text: &str) -> Result<Element, DecodingError> {
    read(text, false, false, false)
}

/// The text as kotlinx's typed reader meets it: [`parse`]'s tree, but every object keeps each entry in the order it
/// came, a key given twice twice, so a decoder can read each in turn as kotlinx does (the last one stands, and a bad
/// first one still fails), and an object may miss a comma between two entries, for its reader to judge: a class lets it
/// by, a map and a tree do not. [`Object::get`] answers the first of them; read such an object through [`Object::entries`].
pub fn parse_stream(text: &str) -> Result<Element, DecodingError> {
    read(text, true, false, false)
}

/// The text as kotlinx's typed reader meets it where a key the class does not have is passed over: [`parse_stream`], but
/// a list or an object under a key that is no JSON is an object marked so ([`Object::is_broken`]), for the reader to pass
/// over or refuse. A key must be quoted where `quoted_keys` is set.
pub(crate) fn parse_skipping(text: &str, quoted_keys: bool) -> Result<Element, DecodingError> {
    read(text, true, quoted_keys, true)
}

/// `Json { }.parseToJsonElement(text)`, not lenient: [`parse`], but a key must be quoted.
pub fn parse_strict(text: &str) -> Result<Element, DecodingError> {
    read(text, false, true, false)
}

fn read(text: &str, stream: bool, quoted_keys: bool, skipping: bool) -> Result<Element, DecodingError> {
    let skipped = skipping.then(HashMap::new);
    let mut reader = Reader { text, at: 0, depth: 0, stream, quoted_keys, skipped };
    let value = reader.value()?;
    reader.skip_space();
    if reader.at != text.len() {
        return Err(reader.fail("more after the value"));
    }
    Ok(value)
}

/// kotlinx's `decodeLong`: the value's text read by its numeric-literal reader, quoted or not. An optional `-`, ASCII
/// digits, then optionally `e` or `E`, a sign and digits, the whole a whole number in a `Long`: `1e2` is 100 and
/// `12e0` is 12, while `+5`, `1.5e3`, `1e-2`, `1_000` and `٣` are refused.
pub fn decode_long(element: &Element) -> Result<i64, DecodingError> {
    let refused = |what| DecodingError { at: 0, what };
    let Element::Primitive { content, .. } = element else { return Err(refused("expected a number")) };
    let mut accumulator: i64 = 0;
    let mut exponent: i64 = 0;
    let (mut negative, mut exponent_positive, mut has_exponent) = (false, false, false);
    let mut read = 0;
    for (i, c) in content.chars().enumerate() {
        read = i + 1;
        match c {
            'e' | 'E' if !has_exponent => {
                if i == 0 {
                    return Err(refused("an exponent with no number"));
                }
                (has_exponent, exponent_positive) = (true, true);
            }
            '-' | '+' if has_exponent => {
                if i == 0 {
                    return Err(refused("a sign out of place"));
                }
                exponent_positive = c == '+';
            }
            '-' => {
                if i != 0 {
                    return Err(refused("a minus out of place"));
                }
                negative = true;
            }
            _ if class(c) != Class::Other => {
                return Err(refused("not a number"));
            }
            _ => {
                let digit = c.to_digit(10).filter(|_| c.is_ascii()).ok_or_else(|| refused("not a digit"))?;
                if has_exponent {
                    exponent = exponent.saturating_mul(10).saturating_add(i64::from(digit));
                } else {
                    accumulator = accumulator.wrapping_mul(10).wrapping_sub(i64::from(digit));
                    if accumulator > 0 {
                        return Err(refused("past a Long"));
                    }
                }
            }
        }
    }
    if read == 0 || (negative && read == 1) {
        return Err(refused("expected a number"));
    }
    if has_exponent {
        let power = ten_to(if exponent_positive { exponent } else { exponent.saturating_neg() });
        let value = from_i64(accumulator) * power;
        if !(-9.223_372_036_854_776e18..=9.223_372_036_854_776e18).contains(&value)
            || value.floor().to_bits() != value.to_bits()
        {
            return Err(refused("not a whole number in a Long"));
        }
        accumulator = to_i64(value).ok_or_else(|| refused("past a Long"))?;
    }
    if negative { Ok(accumulator) } else { accumulator.checked_neg().ok_or_else(|| refused("past a Long")) }
}

/// Ten to a whole power: the double nearest to it, read from its text as every number is, so the same on every system. The
/// system's own power is held to that for none below 1.
fn ten_to(power: i64) -> f64 {
    format!("1e{power}").parse().unwrap_or(0.0)
}

/// `i64` to `f64` the way Kotlin's `toDouble` does: the nearest double.
fn from_i64(value: i64) -> f64 {
    // Through its text: the one conversion with no `as` that is exact to the nearest double.
    value.to_string().parse().unwrap_or(0.0)
}

/// A whole double to `i64`, as Kotlin's `toLong` does for one in range.
fn to_i64(value: f64) -> Option<i64> {
    format!("{value:.0}").parse().ok()
}

/// kotlinx's `decodeInt`: [`decode_long`], then refused when it is past an `Int`.
pub fn decode_int(element: &Element) -> Result<i32, DecodingError> {
    i32::try_from(decode_long(element)?).map_err(|_| DecodingError { at: 0, what: "past an Int" })
}

/// `JsonElement.toString()`: compact, keys in their order, a number or a word as it was read (`1.50` stays `1.50`,
/// an unquoted word stays unquoted), a string quoted as the encoder quotes it.
#[must_use]
pub fn to_text(element: &Element) -> String {
    let mut out = String::new();
    put_text(&mut out, element);
    out
}

fn put_text(out: &mut String, element: &Element) {
    match element {
        Element::Null => out.push_str("null"),
        Element::Primitive { content, is_string: true } => quote(out, content),
        Element::Primitive { content, is_string: false } => out.push_str(content),
        Element::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                put_text(out, item);
            }
            out.push(']');
        }
        Element::Object(object) => {
            out.push('{');
            for (i, (key, value)) in object.entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(out, key);
                out.push(':');
                put_text(out, value);
            }
            out.push('}');
        }
    }
}

/// `encodeToString(JsonElement.serializer(), element)`: compact, keys in their order.
pub fn write(element: &Element) -> Result<String, EncodingError> {
    let mut out = String::new();
    put(&mut out, element)?;
    Ok(out)
}

/// `Json { prettyPrint = true }`'s writing: four spaces a level, `"key": value`, an empty list or object on one line,
/// a line end between lines and none after the last.
pub fn write_pretty(element: &Element) -> Result<String, EncodingError> {
    let mut out = String::new();
    put_pretty(&mut out, element, 0)?;
    Ok(out)
}

fn indent(out: &mut String, level: usize) {
    out.push('\n');
    for _ in 0..level {
        out.push_str("    ");
    }
}

fn put_pretty(out: &mut String, element: &Element, level: usize) -> Result<(), EncodingError> {
    match element {
        Element::Array(items) if !items.is_empty() => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                indent(out, level + 1);
                put_pretty(out, item, level + 1)?;
            }
            indent(out, level);
            out.push(']');
        }
        Element::Object(object) if !object.entries.is_empty() => {
            out.push('{');
            for (i, (key, value)) in object.entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                indent(out, level + 1);
                quote(out, key);
                out.push_str(": ");
                put_pretty(out, value, level + 1)?;
            }
            indent(out, level);
            out.push('}');
        }
        _ => put(out, element)?,
    }
    Ok(())
}

fn put(out: &mut String, element: &Element) -> Result<(), EncodingError> {
    match element {
        Element::Null => out.push_str("null"),
        Element::Primitive { content, is_string: true } => quote(out, content),
        Element::Primitive { content, is_string: false } => literal(out, content)?,
        Element::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                put(out, item)?;
            }
            out.push(']');
        }
        Element::Object(object) => {
            out.push('{');
            for (i, (key, value)) in object.entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote(out, key);
                out.push(':');
                put(out, value)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// kotlinx's `JsonLiteralSerializer`: the text read again as a `Long`, a `ULong`, a `Double`, a boolean, and failing
/// all four, written as a string.
fn literal(out: &mut String, content: &str) -> Result<(), EncodingError> {
    if let Some(long) = kotlin::to_long_or_null(content) {
        out.push_str(&long.to_string());
    } else if let Some(unsigned) = kotlin::to_ulong_or_null(content) {
        out.push_str(&unsigned.to_string());
    } else if let Some(double) = kotlin::to_double_or_null(content) {
        if !double.is_finite() {
            return Err(EncodingError { content: content.to_string() });
        }
        out.push_str(&kotlin::double_to_string(double));
    } else if content == "true" || content == "false" {
        out.push_str(content);
    } else {
        quote(out, content);
    }
    Ok(())
}

/// kotlinx's `printQuoted`: a quote, a backslash and the controls escaped, the five with names by name, the others as
/// `\u` and four lower-case hex digits; everything else as it is.
fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{c}' => out.push_str("\\f"),
            '\0'..='\u{1f}' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(text: &str) -> String {
        write(&parse(text).expect("read")).expect("written")
    }

    #[test]
    fn numbers_keep_their_text_until_written() {
        let read = parse("{\"n\":1.50}").expect("read");
        let Element::Object(object) = &read else { panic!("an object") };
        assert_eq!(object.get("n"), Some(&Element::Primitive { content: "1.50".into(), is_string: false }));
        assert_ne!(
            object.get("n"),
            Some(&Element::Primitive { content: "1.5".into(), is_string: false }),
            "equal by text"
        );
        assert_eq!(round("{\"n\":1.50}"), "{\"n\":1.5}");
        assert_eq!(round("[1e2,0x10,TRUE,true]"), "[100.0,\"0x10\",\"TRUE\",true]");
        assert!(write(&parse("[NaN]").expect("read")).is_err());
    }

    #[test]
    fn a_key_given_twice_keeps_its_first_place() {
        assert_eq!(round("{\"a\":1,\"b\":2,\"a\":3}"), "{\"a\":3,\"b\":2}");
        let a = parse("{\"a\":1,\"b\":2}").expect("read");
        let b = parse("{\"b\":2,\"a\":1}").expect("read");
        assert_eq!(a, b, "objects are equal in any order");
    }

    #[test]
    fn half_a_pair_is_a_question_mark() {
        assert_eq!(round("[\"a\\ud800b\"]"), "[\"a?b\"]");
        assert_eq!(round("[\"\\ud83d\\ude00\"]"), "[\"\u{1f600}\"]");
    }

    #[test]
    fn nesting_has_a_floor_under_the_stack() {
        let deep = format!("{}{}", "[".repeat(DEPTH + 1), "]".repeat(DEPTH + 1));
        assert!(parse(&deep).is_err());
        let fine = format!("{}{}", "[".repeat(DEPTH), "]".repeat(DEPTH));
        assert!(parse(&fine).is_ok());
    }

    /// Whether a number with a power below one is whole hangs on the last bit of that power. Java's powers of ten are the nearest
    /// doubles too, and with them the eleventh alone does not come out whole.
    #[test]
    fn a_power_below_one_leaves_a_whole_number_whole() {
        let long = |text: &str| super::decode_long(&super::parse(text).expect("a number")).ok();
        for power in 1..=18_u32 {
            assert_eq!(
                long(&format!("{}e-{power}", 10_i64.pow(power))),
                (power != 11).then_some(1),
                "10 to the {power}"
            );
        }
        assert_eq!((long("100e-2"), long("150e-2"), long("1e-99999")), (Some(1), None, Some(0)));
    }
}
