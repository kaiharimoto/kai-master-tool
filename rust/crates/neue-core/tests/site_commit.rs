//! The site put up as one commit (`docs/improve/the-site-in-one-commit.md`), against a GitHub made up here: it keeps blobs,
//! trees, commits and one branch as the documentation says GitHub does, and counts a build each time the branch moves.

use std::collections::{BTreeMap, HashMap};

use neue_core::json::{self, Element};
use neue_core::kotlinx::Map;
use neue_core::site::site_commit::{self, Call, Method, SiteCommit, SiteFile, Step};
use neue_core::site::site_publish::{self, SiteState};

type Tree = BTreeMap<String, String>;

/// What a call does before GitHub sees it.
#[derive(Clone, Copy, PartialEq)]
enum Weather {
    Fair,
    /// The call of this number is answered 502 and does nothing.
    Fails(usize),
    /// Somebody else writes this file just before the call of this number.
    Theirs(usize, &'static str),
    /// Somebody else writes a file of their own before every move of the branch.
    Busy,
}

#[derive(Default)]
struct GitHub {
    blobs: HashMap<String, Vec<u8>>,
    trees: HashMap<String, Tree>,
    /// Each commit's tree and the one before it.
    commits: HashMap<String, (String, Option<String>)>,
    tip: Option<String>,
    builds: usize,
    calls: usize,
    /// How many blobs were sent.
    sent: usize,
    words: Vec<String>,
}

fn text(e: &Element, key: &str) -> String {
    e.as_object().and_then(|o| o.get(key)).and_then(Element::content).unwrap_or_default().to_string()
}

fn unbase64(text: &str) -> Vec<u8> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut held, mut bits) = (Vec::new(), 0_u32, 0);
    for b in text.bytes().filter(|b| *b != b'=') {
        let at = LETTERS.iter().position(|l| *l == b).expect("base64");
        held = (held << 6) | u32::try_from(at).expect("small");
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((held >> bits) & 0xff).expect("a byte"));
        }
    }
    out
}

impl GitHub {
    /// A repository where these files stand already.
    fn with(files: &[(&str, &str)]) -> Self {
        let mut hub = GitHub::default();
        for (name, holds) in files {
            hub.theirs(name, holds);
        }
        hub.builds = 0;
        hub
    }

    fn files(&self) -> Tree {
        self.tip.as_ref().map(|t| self.trees[&self.commits[t].0].clone()).unwrap_or_default()
    }

    fn holds(&self, name: &str) -> Option<&[u8]> {
        self.files().get(name).map(|sha| self.blobs[sha].as_slice())
    }

    fn commit(&mut self, tree: Tree) -> String {
        let id = format!("tree{}", self.trees.len());
        self.trees.insert(id.clone(), tree);
        self.commit_of(id, self.tip.clone())
    }

    fn commit_of(&mut self, tree: String, before: Option<String>) -> String {
        let id = format!("commit{}", self.commits.len());
        self.commits.insert(id.clone(), (tree, before));
        id
    }

    /// Somebody writes a file by hand.
    fn theirs(&mut self, name: &str, holds: &str) {
        let sha = site_commit::blob_sha(holds.as_bytes());
        self.blobs.insert(sha.clone(), holds.as_bytes().to_vec());
        let mut files = self.files();
        files.insert(name.to_string(), sha);
        self.tip = Some(self.commit(files));
        self.builds += 1;
    }

    fn call(&mut self, call: &Call) -> (i32, String) {
        let path = call.url.strip_prefix("https://api.github.com/repos/someone/site/").expect("the repository's own");
        let body = call.body.as_deref().map(|b| json::parse_strict(b).expect("JSON"));
        let body = body.unwrap_or_else(|| Element::string(""));
        let empty = (409, r#"{"message":"Git Repository is empty."}"#.to_string());
        let sha = |sha: &str| (201, format!(r#"{{"sha":"{sha}"}}"#));
        match (call.method, path) {
            (Method::Get, "git/ref/heads/main") => match &self.tip {
                Some(tip) => {
                    (200, format!(r#"{{"ref":"refs/heads/main","object":{{"type":"commit","sha":"{tip}"}}}}"#))
                }
                None => empty,
            },
            (Method::Get, p) if p.starts_with("git/commits/") => {
                let tree = &self.commits[&p["git/commits/".len()..]].0;
                (200, format!(r#"{{"sha":"x","tree":{{"sha":"{tree}"}}}}"#))
            }
            (Method::Get, p) if p.starts_with("git/trees/") => {
                let entry = |(name, sha): (&String, &String)| {
                    format!(r#"{{"path":"{name}","mode":"100644","type":"blob","sha":"{sha}"}}"#)
                };
                let all: Vec<String> = self.trees[&p["git/trees/".len()..]].iter().map(entry).collect();
                (200, format!(r#"{{"sha":"x","tree":[{}],"truncated":false}}"#, all.join(",")))
            }
            (Method::Put, p) if p.starts_with("contents/") => {
                assert_eq!(text(&body, "branch"), "main");
                let holds = unbase64(&text(&body, "content"));
                self.words.push(text(&body, "message"));
                self.theirs(&p["contents/".len()..], std::str::from_utf8(&holds).expect("text"));
                (201, "{}".to_string())
            }
            _ if self.tip.is_none() => empty,
            (Method::Post, "git/blobs") => {
                assert_eq!(text(&body, "encoding"), "base64");
                let holds = unbase64(&text(&body, "content"));
                let id = site_commit::blob_sha(&holds);
                self.blobs.insert(id.clone(), holds);
                self.sent += 1;
                sha(&id)
            }
            (Method::Post, "git/trees") => {
                let mut tree = self.trees[&text(&body, "base_tree")].clone();
                let Some(Element::Array(entries)) = body.as_object().and_then(|o| o.get("tree")) else {
                    panic!("a tree of entries")
                };
                for e in entries {
                    assert_eq!((text(e, "mode").as_str(), text(e, "type").as_str()), ("100644", "blob"));
                    assert!(self.blobs.contains_key(&text(e, "sha")), "a tree of bytes nobody sent");
                    tree.insert(text(e, "path"), text(e, "sha"));
                }
                let id = format!("tree{}", self.trees.len());
                self.trees.insert(id.clone(), tree);
                sha(&id)
            }
            (Method::Post, "git/commits") => {
                let Some(Element::Array(parents)) = body.as_object().and_then(|o| o.get("parents")) else {
                    panic!("a commit after another")
                };
                assert!(self.trees.contains_key(&text(&body, "tree")), "a commit of a tree nobody sent");
                assert!(parents.len() == 1 && parents[0].content().is_some_and(|p| self.commits.contains_key(p)));
                let before = parents[0].content().map(ToString::to_string);
                self.words.push(text(&body, "message"));
                let id = self.commit_of(text(&body, "tree"), before);
                sha(&id)
            }
            (Method::Patch, "git/refs/heads/main") => {
                assert_eq!(text(&body, "force"), "false");
                let to = text(&body, "sha");
                if self.commits[&to].1 != self.tip {
                    return (422, r#"{"message":"Update is not a fast forward"}"#.to_string());
                }
                self.tip = Some(to);
                self.builds += 1;
                (200, "{}".to_string())
            }
            other => panic!("a call GitHub has not: {other:?}"),
        }
    }

    /// Makes every call of a publish, in `weather`.
    fn run(&mut self, mut publish: SiteCommit, weather: Weather) -> Step {
        let mut step = publish.begin();
        self.calls = 0;
        while let Step::Ask(call) | Step::Move { call, .. } = &step {
            assert!(self.calls < 60, "it does not end");
            if let Weather::Theirs(at, name) = weather
                && at == self.calls
            {
                self.theirs(name, "theirs");
            }
            if weather == Weather::Busy && call.method == Method::Patch {
                self.theirs("notes.txt", &format!("line {}", self.calls));
            }
            let fails = weather == Weather::Fails(self.calls);
            self.calls += 1;
            let (status, body) = if fails { (502, "<html>".to_string()) } else { self.call(call) };
            step = publish.answer(status, &body);
        }
        step
    }
}

fn state() -> SiteState {
    SiteState { repo: "someone/site".to_string(), ..site_publish::read(None) }
}

/// The state after `hashes` went up.
fn after(hashes: Vec<(String, String)>) -> SiteState {
    SiteState { written: Map(hashes), page_hash: "x".to_string(), assets_hash: "x".to_string(), ..state() }
}

/// The page and the mark's five files.
fn files(page: &str) -> Vec<SiteFile> {
    let holds = |name: &str| if name == site_publish::PAGE { page.to_string() } else { format!("the picture {name}") };
    let one = |name: &'static str| SiteFile { name: name.to_string(), bytes: holds(name).into_bytes() };
    site_publish::files().into_iter().map(one).collect()
}

fn publish(state: &SiteState, page: &str) -> SiteCommit {
    site_commit::publish(state, files(page), &[], &[], "Publish the guide: Mine")
}

fn stands(hub: &GitHub, page: &str) -> bool {
    files(page).iter().all(|f| hub.holds(&f.name) == Some(f.bytes.as_slice()))
}

#[test]
fn a_file_s_hash_is_git_s_own() {
    // Each asked of `git hash-object`: the lengths round the ends of SHA-1's blocks, the header counted.
    for (length, sha) in [
        (0, "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"),
        (6, "d34de609bcf0650492216b7929ddbc0868a0035b"),
        (47, "33e2ce93c882838a7135614a1cb24505b3f6519a"),
        (48, "dbc1a64ec19937a777f0182ce7dda1348dca0602"),
        (55, "bf2c21e539cb2a6222d1d83e9588852fe3d94b4b"),
        (56, "0776ec67df3422dab84854388bee8530c4d8589e"),
        (63, "395ce59d9cfb604329205cac947caac9a296bf4d"),
        (64, "e965d15e332278ccee01cf28e4868f973545c187"),
        (1000, "52aa7abab5423764069a5122f70cfe74d2383c03"),
    ] {
        let bytes: Vec<u8> = (0..length).map(|i: u32| u8::try_from(i * 7 % 256).expect("a byte")).collect();
        assert_eq!(site_commit::blob_sha(&bytes), sha, "{length}");
    }
}

#[test]
fn a_publish_is_one_build_and_the_same_page_again_is_none() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    let Step::Up { written: true, hashes } = hub.run(publish(&state(), "one"), Weather::Fair) else { panic!("up") };
    assert!(stands(&hub, "one"));
    assert_eq!((hub.builds, hub.sent, hub.words.len()), (1, 6, 1));
    assert_eq!(hub.words, ["Publish the guide: Mine"]);
    assert_eq!(hub.holds("CNAME"), Some(&b"example.com"[..]));
    // The page alone changed: its bytes alone go.
    let known = after(hashes);
    let Step::Up { written: true, hashes } = hub.run(publish(&known, "two"), Weather::Fair) else { panic!("up") };
    assert!(stands(&hub, "two"));
    assert_eq!((hub.builds, hub.sent), (2, 7));
    // And the same again writes nothing, after three calls that read.
    let step = hub.run(publish(&after(hashes.clone()), "two"), Weather::Fair);
    assert_eq!(step, Step::Up { written: false, hashes });
    assert_eq!((hub.builds, hub.sent, hub.calls), (2, 7, 3));
}

#[test]
fn whatever_call_fails_the_site_is_as_it_was() {
    let mut whole = GitHub::with(&[("CNAME", "example.com")]);
    whole.run(publish(&state(), "one"), Weather::Fair);
    assert_eq!(whole.calls, 12);
    for at in 0..whole.calls {
        let mut hub = GitHub::with(&[("CNAME", "example.com")]);
        let before = hub.tip.clone();
        let step = hub.run(publish(&state(), "one"), Weather::Fails(at));
        assert_eq!(step, Step::Stopped("GitHub answered 502.".to_string()), "call {at}");
        assert_eq!((hub.tip.clone(), hub.builds), (before, 0), "call {at}");
        // Pressed again, it goes up.
        assert!(matches!(hub.run(publish(&state(), "one"), Weather::Fair), Step::Up { written: true, .. }));
        assert!(stands(&hub, "one"));
    }
}

#[test]
fn an_answer_lost_on_the_last_call_is_found_up_when_it_is_pressed_again() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    hub.run(publish(&state(), "one"), Weather::Fair);
    // Nothing of it was written down here, as when the app closed.
    assert!(matches!(hub.run(publish(&state(), "one"), Weather::Fair), Step::Up { written: false, .. }));
    assert_eq!(hub.builds, 1);
}

#[test]
fn what_somebody_else_writes_meanwhile_is_kept() {
    for at in 0..12 {
        // A file of their own: both stand, and only the bytes are not sent twice.
        let mut hub = GitHub::with(&[("CNAME", "example.com")]);
        let step = hub.run(publish(&state(), "one"), Weather::Theirs(at, "notes.txt"));
        assert!(matches!(step, Step::Up { written: true, .. }), "call {at}: {step:?}");
        assert!(stands(&hub, "one"));
        assert_eq!(hub.holds("notes.txt"), Some(&b"theirs"[..]), "call {at}");
        assert_eq!((hub.sent, hub.builds), (6, 2), "call {at}");
        // The page itself, which nobody was asked about: theirs stays.
        let mut hub = GitHub::with(&[("CNAME", "example.com")]);
        let step = hub.run(publish(&state(), "one"), Weather::Theirs(at, "index.html"));
        let Step::Stopped(said) = step else { panic!("call {at}: {step:?}") };
        assert!(said.starts_with("index.html changed in the repository"), "{said}");
        assert_eq!(hub.holds("index.html"), Some(&b"theirs"[..]), "call {at}");
    }
}

#[test]
fn a_file_the_person_said_yes_to_is_replaced_and_no_other() {
    let there = [("index.html", "theirs"), ("favicon.ico", "theirs")];
    let asked = |yes: &[&str]| {
        let mut hub = GitHub::with(&there);
        let yes: Vec<_> = yes.iter().map(|n| ((*n).to_string(), site_commit::blob_sha(b"theirs"))).collect();
        let publish = site_commit::publish(&state(), files("one"), &[], &yes, "m");
        (hub.run(publish, Weather::Fair), hub)
    };
    let (step, hub) = asked(&["index.html"]);
    let Step::Stopped(said) = step else { panic!("{step:?}") };
    assert!(said.starts_with("favicon.ico changed"), "{said}");
    assert_eq!(hub.builds, 0);
    let (step, hub) = asked(&["index.html", "favicon.ico"]);
    assert!(matches!(step, Step::Up { written: true, .. }));
    assert!(stands(&hub, "one"));
}

#[test]
fn a_branch_that_never_holds_still_is_given_up() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    let step = hub.run(publish(&state(), "one"), Weather::Busy);
    assert_eq!(step, Step::Stopped("The branch moved while the page was written: press it again.".to_string()));
    assert_eq!((hub.builds, hub.sent), (site_commit::MOST_TRIES, 6));
    assert_eq!(hub.holds("index.html"), None);
}

#[test]
fn a_branch_that_will_not_move_says_so_at_once() {
    // A protected branch: refused, and nobody moved it.
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    let mut publish = publish(&state(), "one");
    let (mut step, mut moves) = (publish.begin(), 0);
    while let Step::Ask(call) | Step::Move { call, .. } = &step {
        let move_it = call.method == Method::Patch;
        moves += usize::from(move_it);
        let (status, body) =
            if move_it { (422, r#"{"message":"Protected branch"}"#.to_string()) } else { hub.call(call) };
        step = publish.answer(status, &body);
    }
    assert_eq!((step, moves), (Step::Stopped("GitHub refused the page: Protected branch".to_string()), 1));
}

#[test]
fn a_repository_with_nothing_in_it_takes_two_commits_and_says_what_is_up_when_the_second_fails() {
    let mut hub = GitHub::default();
    assert!(matches!(hub.run(publish(&state(), "one"), Weather::Fair), Step::Up { written: true, .. }));
    assert!(stands(&hub, "one"));
    // The page is not sent again.
    assert_eq!((hub.builds, hub.sent), (2, 5));
    let mut hub = GitHub::default();
    let step = hub.run(publish(&state(), "one"), Weather::Fails(6));
    let said = "GitHub answered 502. The page is up, and its icons are not: press it again.";
    assert_eq!(step, Step::Stopped(said.to_string()));
    assert_eq!(hub.holds("index.html"), Some(&b"one"[..]));
}

#[test]
fn an_answer_that_is_not_what_was_sent_stops_it() {
    let calls = ["not JSON", "{}", r#"{"sha":""}"#, "[]"];
    for (at, wrong) in (0..11).flat_map(|at| calls.map(|c| (at, c))) {
        let mut hub = GitHub::with(&[("CNAME", "example.com")]);
        let mut publish = publish(&state(), "one");
        let (mut step, mut n) = (publish.begin(), 0);
        while let Step::Ask(call) | Step::Move { call, .. } = &step {
            let (status, body) = hub.call(call);
            step = publish.answer(status, if n == at { wrong } else { &body });
            n += 1;
        }
        assert!(matches!(&step, Step::Stopped(s) if s.contains("could not be read")), "call {at}, {wrong}: {step:?}");
        assert_eq!(hub.builds, 0);
    }
    // A blob GitHub names otherwise than git does is not what was sent; a tree cut short is not all that stands there.
    for (at, wrong) in [(3, r#"{"sha":"abc"}"#), (2, r#"{"tree":[],"truncated":true}"#)] {
        let mut hub = GitHub::with(&[("CNAME", "example.com")]);
        let mut publish = publish(&state(), "one");
        let mut step = publish.begin();
        for n in 0..=at {
            let Step::Ask(call) = &step else { panic!("a call") };
            let (status, body) = hub.call(call);
            step = publish.answer(status, if n == at { wrong } else { &body });
        }
        assert!(matches!(step, Step::Stopped(_)), "{step:?}");
    }
}

#[test]
fn everything_else_in_the_repository_stays() {
    let mut hub = GitHub::with(&[("CNAME", "example.com"), ("README.md", "mine")]);
    // A folder stands in a tree as a tree of its own.
    let mut tree = hub.files();
    tree.insert("docs".to_string(), "a-folder".to_string());
    hub.tip = Some(hub.commit(tree.clone()));
    assert!(matches!(hub.run(publish(&state(), "one"), Weather::Fair), Step::Up { written: true, .. }));
    let now = hub.files();
    assert_eq!(now.len(), 3 + 6);
    assert!(tree.iter().all(|(name, sha)| now.get(name) == Some(sha)));
}

#[test]
fn what_an_answer_lost_left_up_is_still_known_as_this_app_s() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    hub.run(publish(&state(), "one"), Weather::Fair);
    let Step::Up { written: false, hashes } = hub.run(publish(&state(), "one"), Weather::Fair) else { panic!("up") };
    assert_eq!(hashes.len(), 6);
    // So the next change goes over it, and is not stopped as somebody else's.
    assert!(matches!(hub.run(publish(&after(hashes), "two"), Weather::Fair), Step::Up { written: true, .. }));
}

#[test]
fn taking_the_guide_down_goes_the_same_way() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    let Step::Up { hashes, .. } = hub.run(publish(&state(), "one"), Weather::Fair) else { panic!("up") };
    let down = |hashes| {
        site_commit::publish(&after(hashes), files(site_publish::PLACEHOLDER), &[], &[], site_publish::TAKE_DOWN)
    };
    assert!(matches!(hub.run(down(hashes.clone()), Weather::Fair), Step::Up { written: true, .. }));
    assert_eq!((hub.builds, hub.words.last().map(String::as_str)), (2, Some(site_publish::TAKE_DOWN)));
    assert_eq!(hub.holds("index.html"), Some(site_publish::PLACEHOLDER.as_bytes()));
    // Somebody's own page there is not taken down for the guide.
    hub.theirs("index.html", "theirs");
    assert!(matches!(hub.run(down(hashes), Weather::Fair), Step::Stopped(_)));
    assert_eq!(hub.holds("index.html"), Some(&b"theirs"[..]));
}

#[test]
fn a_token_that_may_no_longer_write_is_told_what_it_needs() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    let mut publish = publish(&state(), "one");
    let mut step = publish.begin();
    while let Step::Ask(call) | Step::Move { call, .. } = &step {
        let refused = (403, r#"{"message":"Resource not accessible by personal access token"}"#.to_string());
        let (status, body) = if call.method == Method::Get { hub.call(call) } else { refused };
        step = publish.answer(status, &body);
    }
    assert!(matches!(&step, Step::Stopped(s) if s.starts_with("The token may not write to someone/site")), "{step:?}");
}

#[test]
fn a_page_whose_answer_was_lost_is_not_taken_for_somebody_else_s_by_a_newer_one() {
    let mut hub = GitHub::with(&[("CNAME", "example.com")]);
    let Step::Up { hashes, .. } = hub.run(publish(&state(), "one"), Weather::Fair) else { panic!("up") };
    let known = after(hashes);
    let mut may_be_up = Vec::new();
    // Two and then three go up, and neither is heard of again.
    for page in ["two", "three"] {
        let mut lost = site_commit::publish(&known, files(page), &may_be_up, &[], "m");
        let mut step = lost.begin();
        while let Step::Ask(call) = &step {
            let (status, body) = hub.call(call);
            step = lost.answer(status, &body);
        }
        let Step::Move { call, hashes } = step else { panic!("{step:?}") };
        may_be_up.extend(hashes);
        assert_eq!(hub.call(&call).0, 200);
        assert!(stands(&hub, page));
    }
    let there: Vec<_> = hub.files().into_iter().collect();
    let ours: Vec<_> = files("four").iter().map(|f| (f.name.clone(), site_commit::blob_sha(&f.bytes))).collect();
    let asked = |may_be_up: &[_]| site_commit::foreign(&there, &known, &ours, may_be_up);
    assert_eq!(asked(&may_be_up), []);
    assert_eq!(asked(&[]), [("index.html".to_string(), site_commit::blob_sha(b"three"))]);
    let next = site_commit::publish(&known, files("four"), &may_be_up, &[], "m");
    assert!(matches!(hub.run(next, Weather::Fair), Step::Up { written: true, .. }));
    assert!(stands(&hub, "four"));
}

#[test]
fn a_yes_is_for_the_file_that_was_shown() {
    let mut hub = GitHub::with(&[("index.html", "shown")]);
    let there: Vec<_> = hub.files().into_iter().collect();
    let ours = [("index.html".to_string(), site_commit::blob_sha(b"one"))];
    let yes = site_commit::foreign(&there, &state(), &ours, &[]);
    assert_eq!(yes, there);
    hub.theirs("index.html", "newer");
    let again = || site_commit::publish(&state(), files("one"), &[], &yes, "m");
    assert!(matches!(hub.run(again(), Weather::Fair), Step::Stopped(_)));
    assert_eq!(hub.holds("index.html"), Some(&b"newer"[..]));
    hub.theirs("index.html", "shown");
    assert!(matches!(hub.run(again(), Weather::Fair), Step::Up { written: true, .. }));
}

#[test]
fn whatever_puts_a_file_up_says_so_first() {
    for there in [&[][..], &[("CNAME", "example.com")]] {
        let mut hub = GitHub::with(there);
        let mut publish = publish(&state(), "one");
        let mut step = publish.begin();
        while let Step::Ask(call) | Step::Move { call, .. } = &step {
            let builds = hub.builds;
            let (status, body) = hub.call(call);
            assert_eq!(hub.builds > builds, matches!(step, Step::Move { .. }), "{call:?}");
            step = publish.answer(status, &body);
        }
        assert!(matches!(step, Step::Up { written: true, .. }));
    }
}
