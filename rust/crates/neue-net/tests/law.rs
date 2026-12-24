//! The preview's one way out holds to what it says (`docs/rust/R3.md`, "The card pool"): every request goes through
//! `answered`, behind its host list, and asks nothing but GET. Read from the crate's own source, so a second way out
//! written later fails here.

use std::fs;
use std::path::Path;

/// Two people's table on their own network, whose sockets are the standard library's: the one file that calls another device.
const TABLE: &str = "table.rs";
/// The Lounge's door and a browser's socket at it: they listen, and call nobody.
const DOOR: [&str; 2] = ["lounge_door.rs", "ws.rs"];
/// The person's own address, asked whether their door answers there.
const KNOCK: &str = "knock.rs";
/// The study's own browser, run by the app and spoken to on this computer.
const BROWSER: [&str; 2] = ["browser.rs", "devtools.rs"];

/// Requests whose answer comes a line at a time: a model where the person said it is, and the pages Ai asks for.
const LIVE: &str = "live.rs";

fn source() -> String {
    read(|name| ![TABLE, LIVE, KNOCK].contains(&name) && !DOOR.contains(&name) && !BROWSER.contains(&name))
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

#[test]
fn the_lounges_door_listens_to_this_computer_and_calls_nobody() {
    let door = read(|name| DOOR.contains(&name));
    for word in ["ureq", "http://", "https://", "agent()", "answered(", "ToSocketAddrs", "lookup_host", "UdpSocket"] {
        let mut code = door.lines().filter(|l| !l.trim_ascii_start().starts_with("//"));
        assert!(code.all(|l| !l.contains(word)), "{word}: the door asks nothing of anyone");
    }
    assert_eq!(door.matches("TcpListener::bind").count(), 1, "it listens in one place");
    assert!(
        door.contains("if lan { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST }"),
        "and to this computer alone"
    );
    assert_eq!(door.matches("TcpStream::connect").count(), 1, "its own door as it shuts");
    assert!(door.contains("TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))"));
}

#[test]
fn the_persons_own_address_is_asked_one_thing_and_followed_nowhere() {
    let knock = read(|name| name == KNOCK);
    assert_eq!((knock.matches(".call()").count(), knock.matches(".get(").count()), (1, 1), "one question");
    for word in [".post(", ".put(", ".send(", "redirects", "header(", "Agent::new", "TcpStream", "ureq::get"] {
        assert!(!knock.contains(word), "{word}: a check asks and says nothing else");
    }
    let asked = knock.split("pub fn knock").nth(1).expect("the check");
    let judged = asked.find("if !is_a_check(url)").expect("its address is judged");
    assert!(judged < asked.find(".call()").expect("the question"), "before it is asked");
}

#[test]
fn the_studys_browser_is_spoken_to_on_this_computer_and_asks_the_site_for_itself() {
    let browser = read(|name| BROWSER.contains(&name));
    for word in [
        "ureq",
        "http://",
        "https://",
        "agent()",
        "answered(",
        "ToSocketAddrs",
        "lookup_host",
        "UdpSocket",
        "TcpListener",
    ] {
        let mut code = browser.lines().filter(|l| !l.trim_ascii_start().starts_with("//"));
        assert!(code.all(|l| !l.contains(word)), "{word}: the app itself asks no site for anything");
    }
    assert_eq!(browser.matches("TcpStream::connect").count(), 1, "one socket");
    assert!(browser.contains("TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), OPENS)"));
    // Nothing is typed, sent as a form or saved through it: no command that could is ever written.
    for word in [
        "Input.dispatchKeyEvent",
        "Input.insertText",
        "Input.imeSetComposition",
        "DOM.setFileInputFiles",
        "Storage.",
        "Network.getCookies",
        "Network.getAllCookies",
        "Fetch.",
        "Browser.grantPermissions",
        "Page.setDownloadBehavior",
    ] {
        assert!(!browser.contains(word), "{word}");
    }
    assert_eq!(browser.matches("Command::new").count(), 1, "one program, in one place");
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
