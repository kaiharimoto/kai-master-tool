//! The preview's one way out holds to what it says (`docs/rust/R3.md`, "The card pool"): every request goes through
//! `answered`, behind its host list, and asks nothing but GET. Read from the crate's own source, so a second way out
//! written later fails here.

use std::fs;
use std::path::Path;

/// Two people's table on their own network, whose sockets are the standard library's: the one file that opens any.
const TABLE: &str = "table.rs";

/// Requests whose answer comes a line at a time: a model where the person said it is, and the pages Ai asks for.
const LIVE: &str = "live.rs";

fn source() -> String {
    read(|name| ![TABLE, LIVE].contains(&name))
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
    let reporting = src.split("pub fn answered").nth(1).expect("answered");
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

/// A model and a page are asked by one function, after where they are is judged; nothing is followed, nobody stands between,
/// and what goes wrong is never said with what was sent.
#[test]
fn a_live_request_is_judged_before_it_is_made_and_follows_nothing() {
    let live = read(|name| name == LIVE);
    let code = live.split("#[cfg(test)]").next().expect("the code");
    assert_eq!(code.matches("agent.run(").count(), 2, "one request, with words to send or without");
    let asked = &code[code.find("\nfn asked(").expect("asked")..];
    assert!(asked.find("refused(ask)").expect("judged") < asked.find("agent.run(").expect("made"));
    for word in ["ureq::get", "ureq::post", "Agent::new", "TcpStream", "println", "eprintln", "to_socket_addrs"] {
        assert!(!code.contains(word), "{word}");
    }
    for kept in
        [".max_redirects(0)", ".proxy(None)", "Agent::with_parts(config(ask), DefaultConnector::default(), judge)"]
    {
        assert_eq!(code.matches(kept).count(), 1, "{kept}");
    }
}

/// The study's browser is spoken to on this computer alone, in one place, and whatever it loads the browser itself loads.
#[test]
fn the_studys_browser_is_reached_on_this_computer_alone() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/browser");
    let read = |name: &str| fs::read_to_string(folder.join(name)).expect("readable");
    let code = |name: &str| read(name).split("#[cfg(test)]").next().expect("the code").to_string();
    let mut files: Vec<String> = fs::read_dir(&folder)
        .expect("the browser's source")
        .map(|f| f.expect("a file").file_name().to_string_lossy().into_owned())
        .filter(|name| name != "scripts" && name != "guided_tests.rs")
        .collect();
    files.sort();
    assert_eq!(files, ["finder.rs", "guided.rs", "mod.rs", "scripts.rs", "socket.rs"]);
    let socket = code("socket.rs");
    assert_eq!(socket.matches("TcpStream::connect").count(), 1);
    assert!(socket.contains("TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port))"));
    for name in &files {
        let code = code(name);
        for word in ["ureq", "UdpSocket", "TcpListener", "ToSocketAddrs", "println", "eprintln"] {
            assert!(!code.contains(word), "{name}: {word}");
        }
        assert!(name == "socket.rs" || !code.contains("TcpStream"), "{name} opens a connection");
    }
    assert!(!socket.contains("Origin:"), "it is no page's");
    // Every load and press of a study is judged and paced in one place: the pace is a person's, and nothing else is said.
    let guided = code("guided.rs");
    assert_eq!(guided.matches("gap: human_pace::wait ").count(), 1);
    assert!(!guided.contains(".gap = "), "the pace is never changed");
    for made in ["b.open(", "b.open_receiving(", "b.click("] {
        for (at, _) in guided.match_indices(made) {
            assert!(guided[..at].ends_with("|b| "), "{made} is made at a person's pace");
        }
    }
}
