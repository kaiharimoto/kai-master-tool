//! Where a sign-in comes back to (`neue/sync/Loopback.kt`): the app listens on this device alone, at `localhost:53682`, for the
//! one request Google sends the browser to, answers it with a page that says to go back to the app, and hands on its query.
//! Nothing else is ever served, nothing off this device can reach it, and it listens only while a sign-in waits.
#![allow(clippy::disallowed_types)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use neue_core::sync::cloud_sign_in::{CloudClient, PORT};
use neue_core::sync::http::url_decode;

/// `CloudKeys`: this app's registration with Google, its id and its secret, which a release's build puts in from its
/// environment (`GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`) and which is never in the repository. None in any
/// other build, where Google Drive cannot be signed in to. Every installed copy carries both, and Google says of a desktop
/// app's secret that it is none.
#[must_use]
pub fn registration() -> Option<(String, String)> {
    registered(option_env!("GOOGLE_OAUTH_CLIENT_ID"), option_env!("GOOGLE_OAUTH_CLIENT_SECRET"))
}

/// What the build was given, without what is no part of either (a line's end, a quote).
fn registered(id: Option<&str>, secret: Option<&str>) -> Option<(String, String)> {
    let clean = |raw: Option<&str>| -> String {
        raw.unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).collect()
    };
    let (id, secret) = (clean(id), clean(secret));
    CloudClient { id: &id, secret: &secret }.ready().then_some((id, secret))
}

/// How long the browser has to come back.
pub const TIME: Duration = Duration::from_mins(5);
/// How often it is looked for, and how long one request may take.
const LOOKS: Duration = Duration::from_millis(50);
const ONE: Duration = Duration::from_secs(10);
/// The longest first line of a request that is read.
const LINE: u64 = 16 * 1024;

/// `Loopback.await(page)`: the query the browser came back with from the sign-in known by `state`, unless `stopped` says to
/// stop first. Any other is answered "not found" and waited past: any page open in the browser may ask here, and Kotlin takes
/// the first that names a state.
///
/// # Errors
///
/// Another program has the port, or nobody came back in time: in words.
pub fn come_back(page: &str, state: &str, stopped: &dyn Fn() -> bool) -> Result<String, String> {
    let port = u16::try_from(PORT).unwrap_or_default();
    come_back_at(port, TIME, (page, state), stopped)
}

/// The same at another port and for another time.
///
/// # Errors
///
/// As [`come_back`].
pub fn come_back_at(
    port: u16,
    time: Duration,
    (page, state): (&str, &str),
    stopped: &dyn Fn() -> bool,
) -> Result<String, String> {
    let open = |at: IpAddr| {
        let door = TcpListener::bind((at, port)).ok()?;
        door.set_nonblocking(true).ok().map(|()| door)
    };
    let doors: Vec<TcpListener> =
        [IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)].into_iter().filter_map(open).collect();
    if doors.is_empty() {
        return Err(format!("Another app is using the sign-in port ({port}). Close it, or sign in again in a minute."));
    }
    let until = Instant::now() + time;
    while Instant::now() < until {
        if stopped() {
            return Err("The sign-in was let go of.".to_string());
        }
        for door in &doors {
            // Nobody is there, or one gone before it was let in, is looked for again.
            if let Ok((visitor, _)) = door.accept()
                && let Ok(Some(query)) = answer(&visitor, page, state)
            {
                return Ok(query);
            }
        }
        std::thread::sleep(LOOKS);
    }
    Err("The sign-in was not finished. Try again, and finish signing in within five minutes.".to_string())
}

/// Whether `query` answers the sign-in known by `state`, read as [`neue_core::sync::cloud_sign_in::code_from`] reads it: the
/// last there is, whichever of its letters a server wrote by their numbers.
fn of_state(query: &str, state: &str) -> bool {
    let said = query.rsplit('&').find_map(|part| part.strip_prefix("state="));
    said.and_then(|said| url_decode(said, true)).as_deref() == Some(state)
}

/// `answer(socket, page)`: one request read; the redirect's query, or none for anything else.
fn answer(mut visitor: &TcpStream, page: &str, state: &str) -> std::io::Result<Option<String>> {
    visitor.set_nonblocking(false)?;
    visitor.set_read_timeout(Some(ONE))?;
    visitor.set_write_timeout(Some(ONE))?;
    let mut line = String::new();
    BufReader::new(visitor.take(LINE)).read_line(&mut line)?;
    let target = line.split(' ').nth(1).unwrap_or_default();
    let query = target.strip_prefix("/?").filter(|query| of_state(query, state));
    let (status, body) = if query.is_some() { ("200 OK", page) } else { ("404 Not Found", "Not found") };
    write!(
        visitor,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    Ok(query.map(str::to_string))
}

/// `SyncPlatform.random(length)`: so many characters a sign-in may be known by, from the system's secure source.
///
/// # Errors
///
/// The system gives none.
pub fn random(length: usize) -> Result<String, String> {
    const OF: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let source = rustls::crypto::aws_lc_rs::default_provider().secure_random;
    let mut out = String::new();
    while out.len() < length {
        let mut some = [0u8; 64];
        source.fill(&mut some).map_err(|_| "This device gave no random numbers.".to_string())?;
        // A number past the last whole round of them would make the first few likelier.
        let even = some.iter().map(|b| usize::from(*b)).filter(|n| *n < 256 - 256 % OF.len());
        out.extend(even.map(|n| char::from(OF[n % OF.len()])));
    }
    out.truncate(length);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_with_no_registration_has_none() {
        assert_eq!(registered(None, None), None);
        assert_eq!(registered(Some("\n"), Some("a-secret")), None);
        let both = Some(("made-up.apps.example".to_string(), "a_secret".to_string()));
        assert_eq!(registered(Some(" made-up.apps.example\n"), Some("\"a_secret\"")), both);
        assert_eq!(registered(Some("made-up"), None), Some(("made-up".into(), String::new())));
    }
}
