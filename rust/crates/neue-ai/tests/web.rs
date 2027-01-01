//! `AiWebClientTest`, transcribed by name over a web made up here, and where a page may send on to. Nothing is asked for.

use neue_ai::web::{self, HOPS, KEPT, Page, page, picture, search, sent_on};
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_net::live::{Place, Stop};

mod server;

/// A web that answers by address, and every address it was asked for, in order.
fn fetch(url: &str, web: impl Fn(&str) -> (u16, &'static str)) -> (Result<String, String>, Vec<String>) {
    let mut asked = Vec::new();
    let mut asks = |at: &str| {
        asked.push(at.to_string());
        let (status, location) = web(at);
        Ok(Page { status, location: location.to_string(), body: format!("page at {at}") })
    };
    let read = page(&mut asks, url).map_err(|why| unreachable::of(url, &why));
    (read, asked)
}

/// `aPageThatRedirectsOntoThisComputerIsRefusedAndNeverAskedFor`, however it is written.
#[test]
fn a_page_that_redirects_onto_this_computer_is_refused_and_never_asked_for() {
    for to in [
        "https://127.0.0.1/secret",
        "//127.0.0.1/secret",
        "https://[::1]/",
        "https://localhost/",
        "https://0x7f.1/",
        "http://example.net/",
        "https://192.168.0.1",
        "https://example.net@10.0.0.1/",
        "https:\\\\127.0.0.1",
        "file:///etc/x",
        "https://example.net\\@127.0.0.1/",
        "HTTPS://2130706433/",
        " https://127.0.0.1 ",
        "ftp://example.net/",
        "https:127.0.0.1",
    ] {
        let to: &'static str = to;
        let (read, asked) = fetch("https://example.com/page", |_| (302, to));
        assert!(read.is_err(), "{to}");
        assert_eq!(asked, ["https://example.com/page"], "{to}");
    }
}

/// `aRedirectToAnotherPublicPageIsFollowedByHandChecked`.
#[test]
fn a_redirect_to_another_public_page_is_followed() {
    let web = |at: &str| if at.contains("example.com") { (301, "https://example.org/moved") } else { (200, "") };
    let (read, asked) = fetch("https://example.com/page", web);
    assert_eq!(asked, ["https://example.com/page", "https://example.org/moved"]);
    assert_eq!(read.as_deref(), Ok("page at https://example.org/moved"));
}

/// `anAddressOnThisComputerIsNeverAskedFor`.
#[test]
fn an_address_on_this_computer_is_never_asked_for() {
    let (read, asked) = fetch("https://localhost/admin", |_| (200, ""));
    assert!(read.expect_err("refused").starts_with("That address is on this computer") && asked.is_empty());
    // Nor does the network itself ask, were it given one.
    let why = web::network(&Stop::new())("https://127.0.0.1/").expect_err("refused");
    assert!(why.illegal_state);
}

#[test]
fn a_redirect_is_followed_so_many_times_and_no_more() {
    let (read, asked) = fetch("https://example.com/a", |_| (302, "/a"));
    assert_eq!(
        (asked.len(), read),
        (HOPS + 1, Err("Too many redirects from \u{201c}https://example.com/a\u{201d}.".to_string()))
    );
    // One that names no place is read as what it is.
    let (read, asked) = fetch("https://example.com/a", |_| (304, " "));
    assert_eq!((asked.len(), read), (1, Err("example.com answered 304 Not Modified".to_string())));
    assert_eq!(fetch("https://example.com/a", |_| (404, "")).0, Err("example.com answered 404 Not Found".to_string()));
}

/// What was asked of one place is not sent to the next: the query is the new address's own, or there is none.
#[test]
fn where_a_page_sends_on_to() {
    let from = "https://example.org:8443/a/b/page?token=made-up#top";
    for (to, at) in [
        ("https://example.net/x", "https://example.net/x"),
        ("https://example.net", "https://example.net"),
        ("//example.net/x?y=1#z", "https://example.net/x?y=1"),
        ("/c", "https://example.org:8443/c"),
        ("c?d=../x?y", "https://example.org:8443/a/b/c?d=../x?y"),
        ("c?d=1", "https://example.org:8443/a/b/c?d=1"),
        ("../c", "https://example.org:8443/a/c"),
        ("../../../c", "https://example.org:8443/c"),
        ("./", "https://example.org:8443/a/b/"),
        ("..", "https://example.org:8443/a/"),
        ("?page=2", "https://example.org:8443/a/b/page?page=2"),
        ("#part", "https://example.org:8443/a/b/page?token=made-up"),
        ("/c?u=https://x.example/../y", "https://example.org:8443/c?u=https://x.example/../y"),
        ("c:d", "c:d"),
        ("./c:d", "https://example.org:8443/a/b/c:d"),
        ("/caf\u{e9} \"x\"\\y", "https://example.org:8443/caf%C3%A9%20%22x%22%5Cy"),
        ("/%C3%A9%zz", "https://example.org:8443/%C3%A9%zz"),
    ] {
        assert_eq!(sent_on(from, to), at, "{to}");
    }
    assert_eq!(sent_on("https://example.org", "c"), "https://example.org/c");
    assert_eq!(sent_on("https://example.org?x=1", "?y=2"), "https://example.org?y=2");
}

#[test]
fn a_search_the_engine_will_not_answer_goes_to_the_wiki_with_fewer_words() {
    let mut asked = Vec::new();
    let mut asks = |at: &str| {
        asked.push(at.to_string());
        let body = if at.contains("duckduckgo") {
            "<div class=\"anomaly-modal__mask\"><a class=\"result__a\" href=\"https://example.org/\">Prove it</a>"
                .to_string()
        } else if at.contains("three") {
            "{\"query\":{\"search\":[]}}".to_string()
        } else {
            "{\"query\":{\"search\":[{\"title\":\"Pond Newt\",\"snippet\":\"A <b>newt</b>.\"}]}}".to_string()
        };
        Ok(Page { status: 200, location: String::new(), body })
    };
    let (hits, from) = search(&mut asks, " one two three ").expect("found");
    assert_eq!((hits[0].title.as_str(), from), ("Pond Newt", "Yugipedia (the web search did not answer)"));
    assert!(asked[0].starts_with("https://html.duckduckgo.com/html/?q=") && asked.len() == 3, "{asked:?}");
    // The engine, then every word of it down to three fewer, and at least one.
    let asked_for = |query: &str| {
        let mut asked = Vec::new();
        let mut empty = |at: &str| {
            asked.push(at.matches("made").count());
            Ok(Page { status: 200, ..Page::default() })
        };
        assert_eq!(search(&mut empty, query), None);
        asked
    };
    assert_eq!(asked_for("made made made made made made"), [6, 6, 5, 4, 3]);
    assert_eq!(asked_for("made  made"), [2, 2, 1]);
    let mut nobody = |_: &str| Err(Fault { kind: None, message: None, illegal_state: false, cause: None });
    assert_eq!(search(&mut nobody, "one two three four five six"), None);
}

/// What a made-up server's page is read as.
fn read_of(answers: Vec<Vec<u8>>) -> Vec<Result<Page, Fault>> {
    let n = answers.len();
    let at = server::server(answers).0;
    (0..n).map(|_| web::read(web::request(Place::Model, &at), &Stop::new())).collect()
}

fn said(head: &str, body: &[u8]) -> Vec<u8> {
    [format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes(), body].concat()
}

/// A page's letters are read by the charset it names, its lines left as they are.
#[test]
fn a_page_is_read_by_its_own_charset() {
    let of = |kind: &str, body: &[u8]| {
        let page = read_of(vec![said(&format!("200 OK\r\nContent-Type: {kind}"), body)]).remove(0).expect("read");
        assert_eq!(page.status, 200);
        page.body
    };
    assert_eq!(of("text/html", "caf\u{e9}\r\nx\ry\n".as_bytes()), "caf\u{e9}\r\nx\ry\n");
    assert_eq!(of("text/html; charset=ISO-8859-1", b"caf\xe9 \x93"), "caf\u{e9} \u{93}");
    assert_eq!(of("text/html;Charset=\"windows-1252\"", b"\x93caf\xe9\x94"), "\u{201c}caf\u{e9}\u{201d}");
    assert_eq!(of("text/html; a=b; charset=Shift_JIS", b"\x83J\x81[\x83h"), "\u{30ab}\u{30fc}\u{30c9}");
    assert_eq!(of("text/html; charset=EUC-JP", b"\xa5\xab"), "\u{30ab}");
    assert_eq!(of("text/html; charset=UTF-16", b"\0a\0b"), "ab");
    assert_eq!(of("text/html; charset=made-up", "\u{e9}".as_bytes()), "\u{e9}");
    assert_eq!(of("text/html; charset=utf-8", b"\xe9"), "\u{fffd}");
}

/// One that is longer than the app reads is read as far as that, and one that says where it is but sends nowhere is a page.
#[test]
fn a_long_page_is_read_as_far_as_it_is_kept() {
    let long = "\u{1f431}".repeat(2_500_000);
    let pages = read_of(vec![
        said("200 OK", long.as_bytes()),
        said("200 OK\r\nLocation: https://example.org/", b"Here."),
        said("302 Found\r\nLocation: https://example.org/", b"Not read."),
        said("302 Found\r\nLocation:  ", b"Nowhere."),
    ]);
    let bodies: Vec<&str> = pages.iter().map(|p| p.as_ref().expect("read").body.as_str()).collect();
    assert_eq!(bodies[1..], ["Here.", "", "Nowhere."]);
    assert_eq!(bodies[0].len(), 8 * 1024 * 1024);
    let body = bodies[0].to_string();
    let mut asks = |_: &str| Ok(Page { status: 200, location: String::new(), body: body.clone() });
    let kept = page(&mut asks, "https://example.com/").expect("read");
    assert_eq!(kept.encode_utf16().count(), KEPT);
    let ask = web::request(Place::Page, "https://example.com/");
    assert_eq!((ask.silence.as_secs(), ask.whole.as_secs()), (30, 180));
    assert!(ask.most >= KEPT * 3 && ask.raw);
}

/// The engine's own answer is what is searched for, and the wiki is not asked beside it.
#[test]
fn a_search_the_engine_answers_is_its_own() {
    let results = r#"<div class="result"><h2><a class="result__a" href="https://example.org/pond">Pond Newt - a guide</a></h2></div>"#;
    let mut asked = 0;
    let mut answers = |_: &str| {
        asked += 1;
        Ok(Page { status: 200, body: results.to_string(), ..Page::default() })
    };
    let (hits, from) = search(&mut answers, " pond_newt ").expect("found");
    assert_eq!((hits.len(), hits[0].url.as_str(), from), (1, "https://example.org/pond", "the web"));
    assert_eq!(asked, 1);
}

/// A page that sends on is not the page: where to is read of it, and none of its words.
#[test]
fn a_page_that_sends_on_says_where_to() {
    let on = |head: &str| said(head, b"moved");
    let read = read_of(vec![
        on("302 Found\r\nLocation: /pond"),
        on("307 Temporary Redirect\r\nLocation: https://example.org/"),
        on("300 Multiple Choices"),
        on("200 OK\r\nLocation: /pond"),
    ]);
    let read: Vec<Page> = read.into_iter().map(|page| page.expect("read")).collect();
    let told: Vec<_> = read.iter().map(|p| (p.status, p.location.as_str(), p.body.as_str())).collect();
    assert_eq!(told[..2], [(302, "/pond", ""), (307, "https://example.org/", "")]);
    assert_eq!(told[2..], [(300, "", "moved"), (200, "/pond", "moved")]);
}

/// The first mark of a kind is the one that counts, whatever stands in a query.
#[test]
fn an_address_is_parted_at_its_first_marks() {
    for (from, to, at) in [
        ("https://example.com/a/b?q=/x/y#z", "c", "https://example.com/a/c"),
        ("https://example.com?q=/x/y", "c", "https://example.com/c"),
        ("https://example.com#/x/y", "/c", "https://example.com/c"),
        ("https://example.com/a/b", " c?x=1/../2?y#z ", "https://example.com/a/c?x=1/../2?y"),
        (
            "https://example.com/a",
            "https://example.org/?at=https://example.net/<b>",
            "https://example.org/?at=https://example.net/%3Cb%3E",
        ),
        ("https://example.com/", "/<>^`{|}\"\\", "https://example.com/%3C%3E%5E%60%7B%7C%7D%22%5C"),
        ("https://example.com/", "https://example.org?<", "https://example.org?%3C"),
    ] {
        assert_eq!(sent_on(from, to), at, "{to} from {from}");
    }
}

/// A picture's address goes where a page's may and nowhere else, whoever sends it on, and comes whole or not at all.
#[test]
fn a_picture_is_fetched_as_a_page_is_and_never_half() {
    let fetch = |url: &str, to: &str, holds: usize| {
        let mut asked = Vec::new();
        let mut asks = |at: &str| {
            asked.push(at.to_string());
            let sent = asked.len() == 1 && !to.is_empty();
            Ok(if sent { (302, to.to_string(), Vec::new()) } else { (200, String::new(), vec![7; holds]) })
        };
        (picture(&mut asks, url).map(|bytes| bytes.len()).ok(), asked.len())
    };
    assert_eq!(fetch("https://example.com/a.png", "", 9), (Some(9), 1));
    assert_eq!(fetch("https://example.com/a.png", "//example.net/b.png", 9), (Some(9), 2));
    for to in ["http://example.net/", "https://127.0.0.1/", "https://192.168.0.1/", "https://[::1]/", "file:///a"] {
        assert_eq!(fetch("https://example.com/a.png", to, 9), (None, 1), "{to}");
        assert_eq!(fetch(to, "", 9), (None, 0), "{to}");
    }
    assert_eq!(fetch("https://example.com/a.png", "", web::PICTURE), (Some(web::PICTURE), 1));
    assert_eq!(fetch("https://example.com/a.png", "", web::PICTURE + 1), (None, 1));

    let mut gone = |_: &str| Ok((404, String::new(), vec![7]));
    let why = picture(&mut gone, "https://example.com/a.png").expect_err("gone");
    assert_eq!(why.message.as_deref(), Some("example.com answered 404 Not Found"));
}

/// Its bytes are left as they came, and nothing is read of a place that sends on.
#[test]
fn a_picture_is_read_as_its_bytes() {
    let bytes = [0x89, b'P', 0xFF, 0, b'\r', b'\n', 0xE9];
    let at = server::server(vec![
        said("200 OK\r\nContent-Type: image/png; charset=utf-16", &bytes),
        said("302 Found\r\nLocation: https://example.org/", b"Not read."),
    ])
    .0;
    let read = || web::read_picture(web::picture_request(Place::Model, &at), &Stop::new()).expect("read");
    assert_eq!(read(), (200, String::new(), bytes.to_vec()));
    assert_eq!(read(), (302, "https://example.org/".to_string(), Vec::new()));
    let ask = web::picture_request(Place::Page, "https://example.com/");
    assert_eq!((ask.most, ask.place, ask.raw), (web::PICTURE + 1, Place::Page, true));
}
