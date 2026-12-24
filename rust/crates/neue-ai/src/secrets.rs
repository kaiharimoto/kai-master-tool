//! A key a server says back, taken out of what is shown. An error's words are read before they are cut and after they are
//! decoded, so both are looked through, by the rule both apps share ([`withheld`]).

use neue_core::ai::withheld;

/// Whether a header of this name carries a secret.
#[must_use]
pub fn is_secret(header: &str) -> bool {
    let name = header.to_ascii_lowercase();
    ["auth", "key", "token", "secret", "cookie", "credential", "password"].iter().any(|word| name.contains(word))
}

/// `said` with each of `secrets` held back.
#[must_use]
pub fn held_back<'a>(said: &str, secrets: impl IntoIterator<Item = &'a str>) -> String {
    let secrets: Vec<String> = secrets.into_iter().map(str::to_string).collect();
    withheld::keys(said, &secrets)
}

#[cfg(test)]
mod tests {
    use super::{held_back, is_secret};
    use neue_core::ai::withheld::KEY;

    #[test]
    fn a_secret_is_held_back_however_it_is_written() {
        let key = "made-up/key+1";
        for written in ["made-up/key+1", "made-up\\/key\\u002b1", "made-up\\\\/key\\\\u002b1", "made-up%2Fkey%2b1"] {
            assert_eq!(held_back(&format!("bad {written}, no"), [key]), format!("bad {KEY}, no"), "{written}");
        }
        assert_eq!(held_back("made-up/key+2", [key, ""]), "made-up/key+2");
    }

    /// Whatever a server sends back is looked through in one go, however it is made up: what is slow here is not stopped.
    #[test]
    fn a_body_made_to_be_slow_is_not() {
        let began = std::time::Instant::now();
        for body in ["\\", "\\u0", "%2", "made-up", "\\u006d"] {
            let body = body.repeat(2_000_000 / body.len());
            assert_eq!(held_back(&body, ["made-up/key+1"]).len(), body.len());
        }
        assert!(began.elapsed() < std::time::Duration::from_secs(20), "{:?}", began.elapsed());
    }

    #[test]
    fn a_header_that_carries_one_is_known_by_its_name() {
        for name in ["Authorization", "x-api-key", "X-Goog-Api-Key", "Cookie", "X-Auth-Token"] {
            assert!(is_secret(name), "{name}");
        }
        assert!(!is_secret("HTTP-Referer") && !is_secret("X-Title") && !is_secret("Accept"));
    }
}
