//! The preview's one way out holds to what it says (`docs/rust/R3.md`, "The card pool"): every request goes through
//! `asked`, behind a list of what may be asked, and asks nothing but GET. Read from the crate's own source, so a second way out
//! written later fails here.

use std::fs;
use std::path::Path;

/// Two people's table on their own network, whose sockets are the standard library's: the one file that opens any.
const TABLE: &str = "table.rs";

fn source() -> String {
    read(|name| name != TABLE)
}

fn read(which: impl Fn(&str) -> bool) -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = String::new();
    for entry in fs::read_dir(&src).expect("the crate's source") {
        let path = entry.expect("a file").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if path.extension().is_some_and(|e| e == "rs") && which(name) {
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
    let asked = src.split("\nfn asked(").nth(1).expect("asked, which no other crate can call");
    let body = &asked[..asked.find("\n}\n").expect("its end")];
    let checked = body.find("if !listed(url)").expect("the list asked first");
    let called = body.find(".call()").expect("the one request is made here");
    assert!(checked < called, "the list is asked before the request is made");
    assert!(body.contains("is_success()"), "an error's page is never read as an answer");
    // The lists there are: the hosts, and for a speech model its own four addresses, then where those lead.
    let calls: Vec<&str> = src.split("asked(agent(), ").skip(1).filter_map(|call| call.split(',').next()).collect();
    let mut lists = calls.clone();
    lists.sort_unstable();
    assert_eq!(lists, ["allowed", "listed"]);
    assert_eq!(src.matches(" asked(").count(), calls.len() + 1, "and nobody asks another way");
    assert_eq!(src.matches("listed = ").count() + src.matches("bool = models;").count(), 2, "models, then kept");
}

#[test]
fn nothing_else_opens_a_connection() {
    let src = source();
    for word in ["TcpStream", "UdpSocket", "TcpListener", "ureq::get", "ureq::post", "ureq::run", "Agent::new"] {
        assert!(!src.contains(word), "{word}: the one agent is the only way out");
    }
}

#[test]
fn a_table_reaches_nothing_but_the_device_a_code_names() {
    let table = read(|name| name == TABLE);
    for word in ["ureq", "http", "agent()", "answered(", "ToSocketAddrs", "lookup_host"] {
        let mut code = table.lines().filter(|l| !l.trim_ascii_start().starts_with("//"));
        assert!(code.all(|l| !l.contains(word)), "{word}: no name is looked up here and no server asked");
    }
    assert_eq!(table.matches("TcpListener::bind").count(), 1, "it listens in one place, while a table is open");
    assert_eq!(
        table.matches("TcpStream::connect").count(),
        2,
        "to the table a code names, and its own door as it shuts"
    );
}
