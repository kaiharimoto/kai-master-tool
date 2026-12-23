//! The preview's one way out holds to what it says (`docs/rust/R3.md`, "The card pool"): every request goes through
//! `answered`, behind its host list, and asks nothing but GET. Read from the crate's own source, so a second way out
//! written later fails here.

use std::fs;
use std::path::Path;

/// The way to the place a person syncs through: their own server, or Google Drive.
const PLACES: &str = "places.rs";

/// Where a sign-in comes back to: the one other file that listens.
const SIGN_IN: &str = "sign_in.rs";

/// Two people's table on their own network, whose sockets are the standard library's: the one file that opens any.
const TABLE: &str = "table.rs";

fn source() -> String {
    read(|name| ![TABLE, PLACES, SIGN_IN].contains(&name))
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
    let body_of = |name: &str| {
        let from = src.split(name).nth(1).unwrap_or_else(|| panic!("{name}"));
        from[..from.find("\n}\n").expect("its end")].to_string()
    };
    let request = body_of("\nfn asked");
    assert!(
        request.contains(".call()") && request.contains("is_success()"),
        "an error's page is never read as an answer"
    );

    // What asks, and what each looks at before it does.
    let answered = body_of("pub fn answered");
    assert!(answered.find("if !allowed(url)").expect("the host list") < answered.find("asked(").expect("the request"));
    let installer = body_of("pub fn installer");
    let order = ["if !a_file(url)", "asked(url", "if !kept_at(&sent_on)", "asked(&sent_on"];
    let at = order.map(|step| installer.find(step).unwrap_or_else(|| panic!("{step}")));
    assert!(at.is_sorted(), "each address is looked at before it is asked: {at:?}");
    let made = src.matches(" asked(").count() + src.matches("crate::asked(").count();
    assert_eq!(made, 4, "the request itself, and the three places that make it");
}

#[test]
fn a_sync_asks_its_own_place_alone_and_says_nothing_of_it() {
    let places = read(|name| name == PLACES);
    let code = places.split("#[cfg(test)]").next().expect("the code");
    assert_eq!(code.matches("agent.run(").count(), 1, "one request, in one place");
    for word in
        [".call()", ".send_empty(", "ureq::get", "ureq::post", "Agent::new", "TcpStream", "println", "eprintln", "log("]
    {
        assert!(!code.contains(word), "{word}");
    }
    let send = &code[code.find("fn send(").expect("send")..];
    assert!(send.find("if !self.may(&url)") < send.find("self.once("), "the address is looked at before it is asked");
    assert!(send.find("sent_on(").expect("sent on") < send.find("trusted &= self.may(&url)").expect("looked at"));
    // Nothing that went wrong is told but that nothing came back: `ureq`'s own words can hold an address.
    assert!(
        !code.contains("to_string())?") && !code.contains("|e|") && !code.contains("|why|"),
        "a request's fault is said"
    );
}

#[test]
fn a_sign_in_comes_back_to_this_device_alone() {
    let sign_in = read(|name| name == SIGN_IN);
    assert_eq!(sign_in.matches("TcpListener::bind").count(), 1);
    assert!(sign_in.contains("IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)"));
    for word in ["UNSPECIFIED", "TcpStream::connect", "ureq", "agent("] {
        assert!(!sign_in.contains(word), "{word}");
    }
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
