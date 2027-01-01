//! The preview's one way out holds to what it says (`docs/rust/R3.md`, "The card pool"): every request goes through
//! `answered`, behind its host list, and asks nothing but GET. Read from the crate's own source, so a second way out
//! written later fails here.

use std::fs;
use std::path::Path;

#[path = "../../../shipped.rs"]
mod sources_own;

/// The way to the place a person syncs through: their own server, or Google Drive.
const PLACES: &str = "places.rs";

/// Where a sign-in comes back to: it listens for one answer, from this device alone.
const SIGN_IN: &str = "sign_in.rs";

/// Two people's table on their own network, whose sockets are the standard library's: the one file that calls another device.
const TABLE: &str = "table.rs";
/// The Lounge's door and a browser's socket at it: they listen, and call nobody.
const LOUNGE: [&str; 2] = ["lounge_door.rs", "ws.rs"];
/// The person's own address, asked whether their door answers there.
const KNOCK: &str = "knock.rs";

/// Requests whose answer comes a line at a time: a model where the person said it is, and the pages Ai asks for.
const LIVE: &str = "live.rs";

/// The app's own server, which answers and asks nobody.
const DOOR: &str = "door.rs";

/// The phone remote: the desk's server, the phone's link, and what both speak over.
const REMOTE: [&str; 3] = ["remote_server.rs", "phone_link.rs", "line.rs"];

/// What ends the reading of a socket that one of those opened: it opens none.
const ENDS: &str = "ends.rs";

/// The remote's way through the Lounge's door, the phone's end and the desk's.
const RELAY: &str = "door_relay.rs";

/// A second start of the app and the open one, which speak of its window alone.
const SECOND: &str = "second_start.rs";

/// Tests of what is no door's, by servers of their own on this device.
const TESTS: [&str; 3] = ["error_tests.rs", "first_tests.rs", "packed_tests.rs"];

/// Which of a server's addresses is gone to, by the library's own way there.
const FIRST: &str = "first.rs";

/// The connection the one agent speaks over. It opens one itself, for the library neither lends its own nor says how much the system may take of
/// what is sent at a time (B1909); it reaches nothing that the library's own did not.
const QUIET: &str = "quiet.rs";

fn source() -> String {
    let own = |name: &str| {
        LOUNGE.contains(&name) || REMOTE.contains(&name) || TESTS.contains(&name) || [FIRST, QUIET].contains(&name)
    };
    read(|name| ![TABLE, PLACES, SIGN_IN, LIVE, KNOCK, DOOR, RELAY, ENDS, SECOND].contains(&name) && !own(name))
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
    let request = body_of("\nfn asked_by(");
    assert!(
        request.contains(".call()") && request.contains("is_success()"),
        "an error's page is never read as an answer"
    );

    // What asks, and what each looks at before it does.
    let answered = body_of("pub fn answered");
    assert!(answered.find("if !allowed(url)").expect("the host list") < answered.find("asked(").expect("the request"));
    let newer = body_of("pub fn newer");
    assert!(newer.find("if !allowed(url)").expect("the host list") < newer.find("asked(").expect("the request"));
    let installer = body_of("pub fn installer");
    let order = ["if !a_file(url)", "asked(url", "if !kept_at(&sent_on)", "asked(&sent_on"];
    let at = order.map(|step| installer.find(step).unwrap_or_else(|| panic!("{step}")));
    assert!(at.is_sorted(), "each address is looked at before it is asked: {at:?}");
    let made = src.matches(" asked(").count() + src.matches("crate::asked(").count();
    assert_eq!(made, 5, "the request itself, and the four places that make it");
    // Words alone are followed where a server sends on (B1593), and each address is looked at before it is asked.
    assert!(body_of("pub fn text(").contains("followed(url, &mut get)"));
    assert_eq!(src.matches("followed(url").count(), 2, "the following itself, and the words");
    assert!(body_of("\nfn followed(").contains(".filter(|to| allowed(to))"));
    // A speech model alone is asked by an agent of its own: its four addresses, then where those lead.
    let model = body_of("pub fn model");
    assert!(
        model.find("if !listed(&at)").expect("the list")
            < model.find("crate::asked_by(agent(), ").expect("the request")
    );
    assert!(model.contains("bool = models;") && model.contains("(at, listed) = (hop(&at, &to), kept)"));
    assert_eq!(src.matches("asked_by(").count(), 3, "the request, all but a model's, and a model's");
}

#[test]
fn a_sync_asks_its_own_place_alone_and_says_nothing_of_it() {
    let places = read(|name| name == PLACES);
    let code = sources_own::own(&places);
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
    assert!(src.contains("#[cfg(test)]\nmod error_tests;") && src.matches("mod error_tests").count() == 1);
    for word in ["TcpStream", "UdpSocket", "TcpListener", "ureq::get", "ureq::post", "ureq::run", "Agent::new"] {
        assert!(!src.contains(word), "{word}: the one agent is the only way out");
    }
    let ends = read(|name| name == ENDS);
    for word in ["::connect", "::bind", "UdpSocket", "TcpListener", "ureq"] {
        assert!(!ends.contains(word), "{word}: it is given its socket");
    }
}

/// It goes to the addresses it is given and looks none up: whoever looked them up has judged them all.
#[test]
fn the_first_address_that_answers_is_one_that_was_given() {
    let first = read(|name| name == FIRST);
    for word in ["ToSocketAddrs", "to_socket_addrs", ".resolve(", "TcpStream", "Agent", "println", "UdpSocket"] {
        assert!(!first.contains(word), "{word}");
    }
    assert!(first.contains("for at in all.clone()") && first.contains("details.addrs.iter().copied()"));
}

/// It is the agent's alone, to an address that [`FIRST`] was given: it looks none up, and is asked by nobody else.
#[test]
fn the_agents_connection_goes_where_the_agent_was_sent() {
    let quiet = read(|name| name == QUIET);
    for word in
        ["ToSocketAddrs", "to_socket_addrs", "resolve", "UdpSocket", "TcpListener", "Agent::", "println", "log("]
    {
        assert!(!quiet.contains(word), "{word}");
    }
    assert_eq!(quiet.matches("TcpStream::connect").count(), 1);
    assert!(quiet.contains("TcpStream::connect_timeout(&at, wait)"));
    let all = read(|name| !TESTS.contains(&name));
    assert_eq!(all.matches("quiet::connect(").count(), 1, "by one alone");
    assert!(read(|name| name == FIRST).contains("|at, wait: Duration| quiet::connect(details, at, wait);"));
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
    // What is shipped: of a file's own tests one plays a browser at a door of its own.
    let shipped = |one: &&str| sources_own::own(&read(|name| name == *one));
    let door: String = LOUNGE.iter().map(shipped).collect();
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

/// The study's browser is spoken to on this computer alone, in one place, and whatever it loads the browser itself loads.
#[test]
fn the_studys_browser_is_reached_on_this_computer_alone() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/browser");
    let read = |name: &str| fs::read_to_string(folder.join(name)).expect("readable");
    let code = |name: &str| sources_own::own(&read(name));
    let mut files: Vec<String> = fs::read_dir(&folder)
        .expect("the browser's source")
        .map(|f| f.expect("a file").file_name().to_string_lossy().into_owned())
        .filter(|name| name != "scripts")
        .collect();
    files.sort();
    assert_eq!(files, ["finder.rs", "mod.rs", "scripts.rs", "socket.rs"]);
    let socket = code("socket.rs");
    assert_eq!(socket.matches("TcpStream::connect").count(), 1);
    assert!(socket.contains("TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port))"));
    assert!(!socket.contains("Origin:"), "it is no page's");
    for name in &files {
        let code = code(name);
        for word in ["ureq", "UdpSocket", "TcpListener", "ToSocketAddrs", "println", "eprintln"] {
            assert!(!code.contains(word), "{name}: {word}");
        }
        assert!(name == "socket.rs" || !code.contains("TcpStream"), "{name} opens a connection");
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
            assert!(!code.contains(word), "{name}: {word}");
        }
    }
    assert_eq!(code("mod.rs").matches("Command::new").count(), 1, "one program, in one place");
}

/// Every load and press of a study is made at a person's pace, and the pace is asked of one place.
#[test]
fn a_study_loads_and_presses_at_a_persons_pace_alone() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-pages/src/study");
    let mut made = 0;
    let mut waits = 0;
    for file in fs::read_dir(folder).expect("the study's source") {
        let file = file.expect("a file").path();
        let code = fs::read_to_string(&file).expect("readable");
        let code = sources_own::own(&code);
        for does in ["b.open(", "b.open_receiving(", "b.press("] {
            for (at, _) in code.match_indices(does) {
                assert!(code[..at].ends_with("self.paced(|| self.on(|b| "), "{}: {does}", file.display());
                made += 1;
            }
        }
        waits += code.matches("human_pace::wait(").count();
    }
    assert_eq!((made, waits), (8, 1), "each way to load or press, and the one pace");
}

/// A model and a page are asked by one function, after where they are is judged; nothing is followed, nobody stands between,
/// and what goes wrong is never said with what was sent.
#[test]
fn a_live_request_is_judged_before_it_is_made_and_follows_nothing() {
    let live = read(|name| name == LIVE);
    let code = sources_own::own(&live);
    assert_eq!(code.matches("agent.run(").count(), 2, "one request, with words to send or without");
    let asked = &code[code.find("\nfn asked(").expect("asked")..];
    assert!(asked.find("refused(ask)").expect("judged") < asked.find("agent.run(").expect("made"));
    for word in ["ureq::get", "ureq::post", "Agent::new", "TcpStream", "println", "eprintln", "to_socket_addrs"] {
        assert!(!code.contains(word), "{word}");
    }
    for kept in
        [".max_redirects(0)", ".proxy(None)", "Agent::with_parts(config(ask), crate::first::connector(), judge)"]
    {
        assert_eq!(code.matches(kept).count(), 1, "{kept}");
    }
}

/// The app's own server listens in one place, reaches nothing but itself as it shuts, and writes nothing down.
#[test]
fn a_door_answers_and_asks_nobody() {
    let door = read(|name| name == DOOR);
    let code: String = door.lines().filter(|l| !l.trim_ascii_start().starts_with("//")).collect();
    for word in ["ureq", "UdpSocket", "ToSocketAddrs", "println", "eprintln", "set_ttl", "http://"] {
        assert!(!code.contains(word), "{word}");
    }
    assert_eq!(code.matches("TcpListener::bind").count(), 1, "it listens in one place, while it is held");
    assert_eq!(code.matches("TcpStream::connect").count(), 1, "to its own door, as it shuts");
    let judged = code.find("serves.judge(").expect("judged");
    assert!(
        judged < code.find("from.just(n)").expect("read") && judged < code.find("serves.answer(").expect("answered")
    );
}

/// The open app listens to this computer alone, reads one line, and looks at its word before it asks for the window.
#[test]
fn a_second_start_reaches_the_open_app_alone_and_asks_for_its_window() {
    let second = read(|name| name == SECOND);
    let code = sources_own::own(&second);
    for word in
        ["ureq", "http", "UdpSocket", "ToSocketAddrs", "lookup_host", "println", "UNSPECIFIED", "read_to", "fs::"]
    {
        assert!(!code.contains(word), "{word}");
    }
    assert_eq!((code.matches("TcpListener::bind").count(), code.matches("TcpStream::connect").count()), (1, 2));
    assert_eq!((code.matches("Ipv4Addr::LOCALHOST").count(), code.matches(".read(").count()), (3, 1));
    let known = code.find("line(asked)? != word").expect("its word");
    assert!(known < code.find("window.show()").expect("the window"));
}

/// The remote listens in one place, after its address is judged; the phone's link reaches the desk a code names and nobody
/// else, over the one handshake there is.
#[test]
fn the_remote_listens_at_home_and_reaches_only_its_desk() {
    let of = |file: &str| -> String {
        let all = read(|name| name == file);
        let code = sources_own::own(&all);
        code.lines().filter(|l| !l.trim_ascii_start().starts_with("//")).collect::<Vec<_>>().join("\n")
    };
    let [server, link, words] = REMOTE.map(of);
    for code in [&server, &link, &words] {
        for word in ["ureq", "UdpSocket", "ToSocketAddrs", "lookup_host", "println", "http://"] {
            assert!(!code.contains(word), "{word}");
        }
    }
    assert_eq!((server.matches("TcpListener::bind").count(), server.matches("TcpStream::connect").count()), (1, 1));
    let judged = server.find("if !lan(address)").expect("judged");
    assert!(judged < server.find("TcpListener::bind").expect("listens"));
    assert_eq!(link.matches("TcpStream::connect").count(), 1);
    assert!(!link.contains("TcpListener") && !words.contains("TcpStream::connect") && !words.contains("TcpListener"));
    // Who anybody is, is judged in one file, and nowhere believed without it.
    for code in [&server, &link, &words, &source().replace(&read(|name| name == "identity.rs"), "")] {
        for word in ["dangerous()", "assertion()", "with_no_client_auth"] {
            assert!(!code.contains(word), "{word}");
        }
    }
}

/// The way through the door goes to the address the desk named, by the system's own trust, and to this device's own port.
#[test]
fn the_way_through_the_door_is_trusted_by_the_system_alone() {
    let all = read(|name| name == RELAY);
    let code = sources_own::own(&all);
    for word in ["dangerous()", "ureq", "TcpListener", "println", "http://", "Origin:", "Cookie"] {
        assert!(!code.contains(word), "{word}");
    }
    assert_eq!(code.matches("TcpStream::connect").count(), 2);
    assert_eq!(code.matches("TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))").count(), 1);
    assert_eq!(code.matches("BuilderVerifierExt::with_platform_verifier").count(), 1);
}
