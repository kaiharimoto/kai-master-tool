//! The preview's one way out holds to what it says (`docs/rust/R3.md`, "The card pool"): every request goes through
//! `get_reporting`, behind its host list, and asks nothing but GET. Read from the crate's own source, so a second way out
//! written later fails here.

use std::fs;
use std::path::Path;

fn source() -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = String::new();
    for entry in fs::read_dir(&src).expect("the crate's source") {
        let path = entry.expect("a file").path();
        if path.extension().is_some_and(|e| e == "rs") {
            all += &fs::read_to_string(&path).expect("readable");
        }
    }
    all
}

#[test]
fn every_request_is_one_get_made_after_the_host_list() {
    let src = source();
    assert_eq!(src.matches(".call()").count(), 1, "one request, in one place");
    for verb in [".post(", ".put(", ".patch(", ".delete(", ".head(", ".options(", ".connect(", ".trace(", ".send("] {
        assert!(!src.contains(verb), "{verb} is not a request the preview makes");
    }
    let reporting = src.split("pub fn get_reporting").nth(1).expect("get_reporting");
    let body = &reporting[..reporting.find("\n}\n").expect("its end")];
    let checked = body.find("if !allowed(url)").expect("the host list asked first");
    let called = body.find(".call()").expect("the one request is made here");
    assert!(checked < called, "the host list is asked before the request is made");
    assert!(body.contains("is_success()"), "an error's page is never read as an answer");
}

#[test]
fn nothing_else_opens_a_connection() {
    let src = source();
    for word in ["TcpStream", "UdpSocket", "TcpListener", "ureq::get", "ureq::post", "ureq::run", "Agent::new"] {
        assert!(!src.contains(word), "{word}: the one agent is the only way out");
    }
}
