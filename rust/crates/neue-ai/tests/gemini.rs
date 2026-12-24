//! Whether a key opens Gemini, asked of a server of our own.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_ai::gemini::check;
use neue_net::live::Stop;

mod server;

const KEY: &str = "made-up-key-1234567890";

#[test]
fn a_key_that_works_says_which_model_watches() {
    let list = r#"{"models":[{"name":"models/gemini-1.5-flash"},{"name":"models/gemini-9.9-flash"}]}"#;
    let (at, asked) = server::server(vec![server::answer("200 OK", list)]);
    assert_eq!(check(&at, KEY, &Stop::new()).as_deref(), Ok("gemini-9.9-flash"));
    let asked = asked.recv().expect("it was asked");
    assert!(asked.starts_with("GET /models?pageSize=200 HTTP/1.1\r\n"), "{asked}");
    assert!(
        asked.to_ascii_lowercase().contains(&format!("x-goog-api-key: {KEY}")),
        "in a header, never in the address"
    );
}

#[test]
fn one_that_does_not_is_said_and_never_said_back() {
    let refused = format!(r#"{{"error":{{"code":400,"message":"API key {KEY} is not valid"}}}}"#);
    let (at, _asked) = server::server(vec![server::answer("400 Bad Request", &refused)]);
    let why = check(&at, KEY, &Stop::new()).expect_err("refused");
    assert!(why.starts_with("The Gemini key was refused") && !why.contains(KEY), "{why}");
    let gone = check("http://127.0.0.1:9", KEY, &Stop::new()).expect_err("nobody is there");
    assert!(!gone.is_empty() && !gone.contains(KEY), "{gone}");
}
