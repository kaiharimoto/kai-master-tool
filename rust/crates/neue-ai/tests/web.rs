//! `AiWebClientTest`, transcribed by name over a web made up here, and where a page may send on to. Nothing is asked for.

use neue_ai::web::{self, HOPS, Page, page, search, sent_on};
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_net::live::Stop;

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
    assert_eq!((asked.len(), read), (1, Err("example.com answered 304".to_string())));
    assert_eq!(fetch("https://example.com/a", |_| (404, "")).0, Err("example.com answered 404".to_string()));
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
            "<div class=\"anomaly-modal__mask\">".to_string()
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
    let mut nobody = |_: &str| Err(Fault { kind: None, message: None, illegal_state: false, cause: None });
    assert_eq!(search(&mut nobody, "one two three four five six"), None);
}
