//! What a store on a network asks and what comes back, for the app to carry: the ports of `CloudSignIn`, `GoogleDriveStore`
//! and `WebDavStore` make their requests here and read the answers, and no socket is opened in this crate. The addresses
//! are written as ktor writes them ([`url_parameter`], [`path_part`]) and read as it reads them ([`url_decode`]).
//!
//! Parity lane: `sync-cloud`.

use super::sync::SyncError;
use crate::json::{self, Element, Object};
use crate::kotlin;

/// One request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Its method, `WebDAV`'s own among them.
    pub method: &'static str,
    /// Where it goes.
    pub url: String,
    /// Its headers, but for its body's type.
    pub headers: Vec<(&'static str, String)>,
    /// Its body's type, where it has one.
    pub content_type: Option<String>,
    /// Its body.
    pub body: Vec<u8>,
}

impl Request {
    /// A request with nothing in it.
    #[must_use]
    pub fn new(method: &'static str, url: String) -> Self {
        Self { method, url, headers: Vec::new(), content_type: None, body: Vec::new() }
    }

    /// The same with a body.
    #[must_use]
    pub fn with(mut self, content_type: &str, body: Vec<u8>) -> Self {
        self.content_type = Some(content_type.to_string());
        self.body = body;
        self
    }
}

/// What came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its status.
    pub status: i32,
    /// Its body.
    pub body: Vec<u8>,
    /// Its `Retry-After`: how long it asks to be left alone.
    pub retry_after: Option<String>,
    /// Its `Location`: where it sends whoever asked on to.
    pub on: Option<String>,
}

impl Answer {
    /// `status in 200..299`.
    #[must_use]
    pub fn ok(&self) -> bool {
        (200..=299).contains(&self.status)
    }

    /// The body as text.
    #[must_use]
    pub fn text(&self) -> String {
        kotlin::decode_to_string(&self.body)
    }
}

/// Nothing came back: the service could not be reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreached;

/// What carries a request. The app's own follows a `GET`'s redirects, as ktor's client does, and no other's.
pub trait Http {
    /// Sends it and waits.
    ///
    /// # Errors
    ///
    /// Nothing came back.
    fn send(&self, request: &Request) -> Result<Answer, Unreached>;
}

/// `element.jsonPrimitive.content`: a null's is `null`.
pub(super) fn primitive(e: &Element) -> Result<&str, SyncError> {
    e.content().ok_or_else(|| SyncError::Fault(format!("{} is not a JsonPrimitive", json::to_text(e))))
}

/// `o[key]?.jsonPrimitive?.content`.
pub(super) fn field<'a>(o: &'a Object, key: &str) -> Result<Option<&'a str>, SyncError> {
    o.get(key).map(primitive).transpose()
}

/// `element.jsonObject`.
pub(super) fn object(e: &Element) -> Result<&Object, SyncError> {
    e.as_object().ok_or_else(|| SyncError::Fault(format!("{} is not a JsonObject", json::to_text(e))))
}

/// `o[key]?.jsonArray`, nothing where there is none.
pub(super) fn items<'a>(o: &'a Object, key: &str) -> Result<&'a [Element], SyncError> {
    match o.get(key) {
        None => Ok(&[]),
        Some(Element::Array(items)) => Ok(items),
        Some(other) => Err(SyncError::Fault(format!("{} is not a JsonArray", json::to_text(other)))),
    }
}

/// `Sync.json.parseToJsonElement(text).jsonObject`.
pub(super) fn json_object(text: &str) -> Result<Object, SyncError> {
    match json::parse_strict(text) {
        Ok(Element::Object(o)) => Ok(o),
        Ok(other) => Err(SyncError::Fault(format!("{} is not a JsonObject", json::to_text(&other)))),
        Err(e) => Err(SyncError::Fault(e.to_string())),
    }
}

fn percent(out: &mut String, byte: u8) {
    out.push_str(&format!("%{byte:02X}"));
}

/// ktor's `encodeURLParameter()`: letters, digits and `-._~` as they are, every other byte escaped.
#[must_use]
pub fn url_parameter(text: &str) -> String {
    encoded(text, b"-._~")
}

/// ktor's `encodeURLPathPart()`: what a path's segment may hold as it is.
#[must_use]
pub fn path_part(text: &str) -> String {
    encoded(text, b":@!$&'()*+,;=-._~")
}

fn encoded(text: &str, plain: &[u8]) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || plain.contains(&byte) {
            out.push(char::from(byte));
        } else {
            percent(&mut out, byte);
        }
    }
    out
}

/// ktor's form of a `POST`: each name and value as [`url_parameter`] writes it, a space as `+`.
#[must_use]
pub fn form(fields: &[(&str, &str)]) -> String {
    let word = |text: &str| url_parameter(text).replace("%20", "+");
    fields.iter().map(|(k, v)| format!("{}={}", word(k), word(v))).collect::<Vec<_>>().join("&")
}

/// ktor's `decodeURLPart()`, and `decodeURLQueryComponent` with `plus_is_space`; none where an escape is not one, where
/// ktor throws.
#[must_use]
pub fn url_decode(text: &str, plus_is_space: bool) -> Option<String> {
    let mut out: Vec<u8> = Vec::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'%' => {
                let digit = |at: usize| bytes.get(at).and_then(|b| char::from(*b).to_digit(16));
                let value = digit(i + 1)? * 16 + digit(i + 2)?;
                out.push(u8::try_from(value).ok()?);
                i += 3;
                continue;
            }
            b'+' if plus_is_space => out.push(b' '),
            _ => out.push(byte),
        }
        i += 1;
    }
    Some(kotlin::decode_to_string(&out))
}
