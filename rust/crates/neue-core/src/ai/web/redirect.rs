//! Where a redirect leads, as `UrlGuard.get` works it out: `URLBuilder(at).takeFrom(location).buildString()` of the Ktor
//! 3.5.1 the Kotlin app is built with. Every address it gives goes through [`super::url_guard::refusal`] before it is asked.
//!
//! Kept as Ktor does it, its odd edges included: an address that brings no query of its own keeps the last one's, and one
//! that does adds to it; so does a fragment that is not replaced.
//!
//! Parity lane: `web-hops`.

use crate::kotlin;

/// An address in its parts, each as it was written.
#[derive(Debug, Clone, Default)]
struct Parts {
    scheme: Option<String>,
    host: String,
    /// 0 when none was given.
    port: i32,
    user: Option<String>,
    password: Option<String>,
    path: Vec<String>,
    /// The names in their order, one that differs in its capitals alone being the same.
    query: Vec<(String, Vec<String>)>,
    bare_query: bool,
    fragment: String,
}

/// The most parts of a query that are read.
const MOST: usize = 1000;

/// Where `location` leads from `at`; none where Ktor cannot read it.
#[must_use]
pub fn next(at: &str, location: &str) -> Option<String> {
    let mut parts = Parts::default();
    parts.take(at)?;
    parts.take(location)?;
    Some(parts.written())
}

impl Parts {
    fn scheme(&self) -> &str {
        self.scheme.as_deref().unwrap_or("http")
    }

    /// `takeFrom(urlString)`: what `text` says over what is held.
    fn take(&mut self, text: &str) -> Option<()> {
        // Ktor counts from the text's own beginning, spaces and all.
        let led = text.starts_with(kotlin::is_whitespace_char);
        let text = text.trim_matches(kotlin::is_whitespace_char);
        if text.is_empty() {
            return Some(());
        }
        let mut at = 0;
        if let Some(length) = scheme_of(text).ok()? {
            self.scheme = Some(kotlin::lowercase(&text[..length]));
            at = length + 1;
        }
        if self.scheme() == "data" {
            self.host = text[at..].to_string();
            return Some(());
        }
        let slashes = text[at..].bytes().take_while(|b| *b == b'/').count();
        at += slashes;
        match self.scheme() {
            "file" => return self.file(&text[at..], slashes),
            "about" | "tel" | "mailto" if slashes > 0 => return None,
            "about" | "tel" => {
                self.host = text[at..].to_string();
                return Some(());
            }
            "mailto" => {
                let (user, host) = text[at..].split_once('@')?;
                self.user = Some(user.to_string());
                self.host = host.to_string();
                return Some(());
            }
            _ => {}
        }
        if slashes >= 2 {
            at = self.authority(text, at)?;
        }
        if at >= text.len() {
            self.path = if text.ends_with('/') { vec![String::new()] } else { Vec::new() };
            return Some(());
        }
        if slashes == 0 {
            self.path.pop();
        } else {
            self.path.clear();
        }
        // One that begins the text is not seen, so a query alone is read as a path.
        let end = text[at..].find(['?', '#']).map(|n| at + n).filter(|n| led || *n > 0).unwrap_or(text.len());
        if end > at {
            let path = &text[at..end];
            if self.path.len() == 1 && self.path[0].is_empty() {
                self.path.clear();
            }
            if slashes == 1 {
                self.path.push(String::new());
            }
            if path == "/" {
                self.path.push(String::new());
            } else {
                self.path.extend(path.split('/').map(str::to_string));
            }
            at = end;
        }
        if text[at..].starts_with('?') {
            if at + 1 == text.len() {
                self.bare_query = true;
                return Some(());
            }
            let end = text[at + 1..].find('#').map_or(text.len(), |n| at + 1 + n);
            self.ask(&text[at + 1..end]);
            at = end;
        }
        if let Some(fragment) = text[at..].strip_prefix('#') {
            self.fragment = fragment.to_string();
        }
        Some(())
    }

    /// The name, password, host and port after the slashes; where they end.
    fn authority(&mut self, text: &str, mut at: usize) -> Option<usize> {
        loop {
            let end = text[at..].find(['@', '/', '\\', '?', '#']).map_or(text.len(), |n| at + n);
            let said = &text[at..end];
            let colon = colon_in(said);
            if text[end..].starts_with('@') {
                if let Some(colon) = colon {
                    self.password = Some(said[colon + 1..].to_string());
                }
                self.user = Some(said[..colon.unwrap_or(said.len())].to_string());
                at = end + 1;
                continue;
            }
            self.host = said[..colon.unwrap_or(said.len())].to_string();
            let port = colon.map_or("", |c| &said[c + 1..]);
            self.port = if port.is_empty() { 0 } else { kotlin::to_int_or_null(port)? };
            return (0..=65_535).contains(&self.port).then_some(end);
        }
    }

    /// `parseFile`: a file's address, which is only ever refused.
    fn file(&mut self, rest: &str, slashes: usize) -> Option<()> {
        let path = match slashes {
            1 => rest.to_string(),
            2 => {
                let Some(at) = rest.find('/') else {
                    self.host = rest.to_string();
                    return Some(());
                };
                self.host = rest[..at].to_string();
                rest[at..].to_string()
            }
            3 => format!("/{rest}"),
            _ => return None,
        };
        if slashes != 2 {
            self.host = String::new();
        }
        self.path = if kotlin::is_blank(&path) {
            Vec::new()
        } else if path == "/" {
            vec![String::new()]
        } else {
            path.split('/').map(str::to_string).collect()
        };
        Some(())
    }

    /// A query's parts, added to those held.
    fn ask(&mut self, query: &str) {
        let mut read: Vec<(String, Vec<String>)> = Vec::new();
        for part in query.split('&').take(MOST) {
            let (name, value) = part.split_once('=').map_or((part, None), |(n, v)| (n, Some(v)));
            let name = kotlin::trim(name);
            if !name.is_empty() {
                add(&mut read, name, value.map(|v| kotlin::trim(v).to_string()));
            }
        }
        for (name, values) in read {
            if values.is_empty() {
                add(&mut self.query, &name, None);
            }
            for value in values {
                add(&mut self.query, &name, Some(value));
            }
        }
    }

    /// `buildString()`.
    fn written(mut self) -> String {
        let scheme = self.scheme().to_string();
        if self.host.is_empty() && scheme != "file" {
            self.host = "localhost".to_string();
        }
        let user = self.user.as_ref().map_or_else(String::new, |user| {
            format!("{user}{}@", self.password.as_ref().map_or_else(String::new, |p| format!(":{p}")))
        });
        let path = if self.path.len() == 1 && self.path[0].is_empty() { "/".to_string() } else { self.path.join("/") };
        match scheme.as_str() {
            "file" => {
                let slash = if path.starts_with('/') { "" } else { "/" };
                return format!("file://{}{slash}{path}", self.host);
            }
            "mailto" => return format!("mailto:{user}{}", self.host),
            "about" | "tel" | "data" => return format!("{scheme}:{}", self.host),
            _ => {}
        }
        let known = match scheme.as_str() {
            "http" | "ws" => 80,
            "https" | "wss" => 443,
            "socks" => 1080,
            _ => 0,
        };
        let mut out = format!("{scheme}://{user}{}", self.host);
        if self.port != 0 && self.port != known {
            out += &format!(":{}", self.port);
        }
        if !kotlin::is_blank(&path) && !path.starts_with('/') {
            out.push('/');
        }
        out += &path;
        if !self.query.is_empty() || self.bare_query {
            out.push('?');
        }
        let asked = self.query.iter().flat_map(|(name, values)| {
            let bare = values.is_empty().then(|| name.clone());
            bare.into_iter().chain(values.iter().map(move |v| format!("{name}={v}")))
        });
        out += &asked.collect::<Vec<_>>().join("&");
        if !self.fragment.is_empty() {
            out.push('#');
            out += &self.fragment;
        }
        out
    }
}

/// Adds a value under a name, or the name alone.
fn add(query: &mut Vec<(String, Vec<String>)>, name: &str, value: Option<String>) {
    let same = kotlin::lowercase(name);
    if let Some((_, held)) = query.iter_mut().find(|(n, _)| kotlin::lowercase(n) == same) {
        held.extend(value);
    } else {
        query.push((name.to_string(), value.into_iter().collect()));
    }
}

/// `findScheme`: how long the scheme is, none without one.
fn scheme_of(text: &str) -> Result<Option<usize>, NoScheme> {
    let Some(end) = text.find([':', '/', '?', '#']).filter(|n| text[*n..].starts_with(':')) else { return Ok(None) };
    let scheme = &text[..end];
    let plain = scheme.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'));
    if plain && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) { Ok(Some(end)) } else { Err(NoScheme) }
}

/// What stands before the first colon is no scheme.
struct NoScheme;

/// The first colon outside a host's brackets.
fn colon_in(host: &str) -> Option<usize> {
    let mut inside = false;
    host.bytes().position(|b| {
        match b {
            b'[' => inside = true,
            b']' => inside = false,
            _ => {}
        }
        b == b':' && !inside
    })
}
