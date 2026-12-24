//! *Test the address*: the one question asked of an address the person typed themselves, and only when they press for it
//! (`LoungeCenter.testAddress`, and the operator's `test`): whether their own door answers there. It goes to a check's own path
//! alone, follows nobody
//! elsewhere, waits ten seconds at most and reads no more than an answer could be.

use std::io::Read;
use std::time::Duration;

use neue_core::duel::lounge::lounge_probe;
use neue_core::operator::operator_probe;

/// `CHECK_MS`.
const WAIT: Duration = Duration::from_secs(10);
/// The most read of an answer.
const MOST: u64 = 4096;

/// Whether this is a check's address: a plain web address of a host, and one of the two checks' paths on it.
fn is_a_check(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    rest.and_then(|rest| rest.split_once('/')).is_some_and(|(host, path)| {
        let path = path.split('?').next().unwrap_or_default();
        !host.is_empty()
            && !host.contains('@')
            && [lounge_probe::PATH, operator_probe::PATH].contains(&format!("/{path}").as_str())
    })
}

/// What answers at `url`: its status and the beginning of what it says.
///
/// # Errors
///
/// Why nothing did, in the words the check reads (`LoungeProbe.read`).
pub fn knock(url: &str) -> Result<(u16, String), String> {
    if !is_a_check(url) {
        return Err("that is no web address".into());
    }
    let asks = crate::agent().get(url).config().timeout_global(Some(WAIT)).http_status_as_error(false).build();
    let response = asks.call().map_err(|why| match why {
        ureq::Error::HostNotFound => format!("UnresolvedAddress: {why}"),
        ureq::Error::Timeout(_) => format!("Timed out: {why}"),
        ureq::Error::ConnectionFailed => format!("Refused: {why}"),
        other => other.to_string(),
    })?;
    let status = response.status().as_u16();
    let mut raw = Vec::new();
    let read = response.into_body().into_reader().take(MOST).read_to_end(&mut raw);
    read.map_err(|why| why.to_string())?;
    Ok((status, String::from_utf8_lossy(&raw).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::{is_a_check, knock};

    #[test]
    fn only_a_checks_own_address_is_asked() {
        assert!(is_a_check("https://duel.example/api/ping?n=abc") && is_a_check("http://192.0.2.7:47380/api/ping?n=1"));
        assert!(is_a_check("https://desk.example/probe-neue-desk?n=abc"));
        for other in [
            "https://duel.example/",
            "https://duel.example/api/enter",
            "https://desk.example/mcp",
            "https://duel.example/api/ping/more",
            "https://me:word@duel.example/api/ping",
            "https:///api/ping",
            "file:///api/ping",
            "ftp://duel.example/api/ping",
        ] {
            assert!(!is_a_check(other), "{other}");
            assert_eq!(knock(other).unwrap_err(), "that is no web address");
        }
    }
}
