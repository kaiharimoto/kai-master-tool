//! The person's guide on their own site (`site.rs`, Settings › Your site): what goes up, what stays, and that nothing does but by
//! a press, over a made-up GitHub that does wrong what it is told to. No address is reached from here.

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::deck::deck_versions::Saved;
use neue_core::json::{self, Element};
use neue_core::model::deck::Deck;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::site::site_publish;
use neue_core::site::{git_blob, site_head};
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::ydk::deck_exports::base64;
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::shell::{App, PageId};
use neue_pages::site::{self, Reach};
use neue_store::secrets::Secrets;
use neue_store::{decks, guide_art};

const TOKEN: &str = "a-made-up-token";
const HOST: &str = "https://api.github.com/repos/rowan/reeds/contents/";

/// The repository, and what it does wrong.
#[derive(Default)]
struct Kept {
    /// As `base64` holds each.
    files: BTreeMap<String, (String, String)>,
    asked: Vec<String>,
    /// What each write was called.
    said: Vec<String>,
    down: bool,
    /// The status every request that ends so is answered with.
    wrong: Option<(&'static str, i32)>,
    /// Whether it says nothing until it is let go of.
    held: bool,
    /// What the repository is called now, where it was given another name.
    renamed: Option<&'static str>,
    /// Whether what is written is sent on to somebody else's place.
    strays: bool,
}

#[derive(Clone, Default)]
struct GitHub(Arc<Mutex<Kept>>);

impl GitHub {
    fn put(&self, name: &str, holds: &[u8]) {
        self.0.lock().expect("kept").files.insert(name.into(), (git_blob::sha(holds), base64(holds)));
    }
    fn names(&self) -> Vec<String> {
        self.0.lock().expect("kept").files.keys().cloned().collect()
    }
    fn writes(&self) -> usize {
        self.0.lock().expect("kept").asked.iter().filter(|asked| asked.starts_with("PUT")).count()
    }
    /// The page that is up.
    fn page(&self) -> String {
        let kept = self.0.lock().expect("kept");
        let body = format!(r#"{{"content":"{}"}}"#, kept.files["index.html"].1);
        site_publish::text_in(&body).expect("words")
    }
}

impl Http for GitHub {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        let until = Instant::now() + Duration::from_secs(20);
        while self.0.lock().expect("kept").held && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut kept = self.0.lock().expect("kept");
        assert!(!request.url.contains("elsewhere.example"), "the token went elsewhere");
        // By a name that it has now or had, or by the number that is its own.
        let known = ["rowan/reeds", kept.renamed.unwrap_or("rowan/reeds")];
        let sends_on = kept.renamed.is_some() && request.method == "PUT" && request.url.starts_with(HOST);
        let whole = request.url.strip_prefix("https://api.github.com/").expect("GitHub");
        if let Some(repo) = whole.strip_prefix("repos/").filter(|rest| rest.matches('/').count() == 1) {
            let (status, id) = if known.contains(&repo) { (200, 77) } else { (404, 0) };
            kept.asked.push(format!("GET {repo}"));
            let body = format!(r#"{{"owner":{{"id":1}},"id":{id}}}"#).into_bytes();
            return if kept.down { Err(Unreached) } else { Ok(Answer { status, body, retry_after: None, on: None }) };
        }
        let path = known.iter().find_map(|name| whole.strip_prefix(&*format!("repos/{name}/contents/")));
        let path = path.or_else(|| whole.strip_prefix("repositories/77/contents/"));
        let path = path.unwrap_or_else(|| panic!("{} is no file of theirs", request.url));
        kept.asked.push(format!("{} {path}", request.method));
        assert!(request.headers.contains(&("Authorization", format!("Bearer {TOKEN}"))));
        if kept.down {
            return Err(Unreached);
        }
        if sends_on {
            let host = if kept.strays { "https://api.github.com.elsewhere.example" } else { "https://api.github.com" };
            let on = Some(format!("{host}/repositories/77/contents/{path}"));
            return Ok(Answer {
                status: 307,
                body: br#"{"message":"Temporary Redirect"}"#.to_vec(),
                retry_after: None,
                on,
            });
        }
        let say = |status, body: String| Ok(Answer { status, body: body.into_bytes(), retry_after: None, on: None });
        if let Some((end, status)) = kept.wrong
            && format!("{} {path}", request.method).ends_with(end)
        {
            return say(status, r#"{"message":"a made-up refusal"}"#.into());
        }
        if request.method == "GET" {
            let name = path.strip_suffix("?ref=main").expect("the branch");
            return match kept.files.get(name) {
                Some((sha, content)) => say(200, format!(r#"{{"sha":"{sha}","content":"{content}"}}"#)),
                None => say(404, "{}".into()),
            };
        }
        assert_eq!(request.method, "PUT");
        let body = json::parse_strict(std::str::from_utf8(&request.body).expect("words")).expect("JSON");
        let body = body.as_object().expect("an object");
        let word = |key: &str| match body.get(key) {
            Some(Element::Primitive { content, .. }) => Some(content.clone()),
            _ => None,
        };
        assert_eq!(word("branch").as_deref(), Some("main"));
        let there = kept.files.get(path).map(|(sha, _)| sha.clone());
        if there != word("sha") {
            return say(409, "{}".into());
        }
        kept.said.push(word("message").expect("its words"));
        let content = word("content").expect("a file");
        let text = site_publish::text_in(&format!(r#"{{"content":"{content}"}}"#));
        let sha = text.map_or_else(|| "a picture's".to_string(), |text| git_blob::sha(text.as_bytes()));
        kept.files.insert(path.to_string(), (sha, content));
        say(201, "{}".into())
    }
}

impl Reach for GitHub {
    fn github(&self) -> Box<dyn Http + Send> {
        Box::new(self.clone())
    }
    fn picture(&self, url: &str) -> Option<Vec<u8>> {
        std::fs::read(format!("{}/../../../fixtures/ui/builder/{url}", env!("CARGO_MANIFEST_DIR"))).ok()
    }
}

struct Desk {
    window: Window,
    github: GitHub,
}

/// A made-up guide: `more` is put in its first chapter.
fn guide(title: &str, at: i64, more: &str) -> String {
    format!(
        r#"{{"title":"{title}","updatedAt":{at},"writingStyle":"a private style","chapters":[
        {{"id":"c1","title":"The first turn","sections":[{{"id":"c1/a","title":"Opening","blocks":[
            {{"type":"text","id":"c1/0","text":"Keep [[Made-up Lantern]] and pass. {more}"}}]}}]}},
        {{"id":"swarm-progress","title":"What the swarm found","sections":[{{"id":"swarm-progress/a","title":"Found","blocks":[
            {{"type":"text","id":"s/0","text":"A line of the swarm's own."}}]}}]}}]}}"#
    )
}

impl Desk {
    fn new() -> Self {
        let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
        window.hands.app.zone = |_| 0;
        window.keep("d1", "Reed Boats", &[0, 0, 1], None);
        window.keep("d2", "Other", &[2], None);
        let github = GitHub::default();
        github.put("CNAME", b"reeds.example\n");
        let mut desk = Desk { window, github };
        desk.app().folder.clone().expect("a folder").create_dir("ai/guides").expect("made");
        desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 5, ""));
        desk.write("ai/guides/d1.notes.json", r#"{"marks":[{"id":"m","block":"c1/0","note":"my own secret note"}]}"#);
        let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
        let reach = desk.github.clone();
        site::reached_by(desk.app(), Arc::new(reach), secrets);
        desk
    }

    /// The same with a repository and a token, typed.
    fn ready() -> Self {
        let mut desk = Desk::new();
        desk.settings();
        desk.window.click("settings:site:repo");
        desk.window.typed("https://github.com/rowan/reeds.git");
        desk.window.click("settings:site:token");
        assert!(desk.window.says("rowan/reeds"), "what was pasted is said as it was understood");
        desk.window.typed(TOKEN);
        desk.window.holds_a_key("settings:site:token", TOKEN);
        desk.window.click("settings:site:save");
        desk
    }

    fn app(&mut self) -> &mut App {
        &mut self.window.hands.app
    }

    fn write(&mut self, path: &str, text: &str) {
        self.app().folder.as_ref().expect("a folder").write(path, text.as_bytes()).expect("written");
    }

    fn settings(&mut self) {
        self.window.go(PageId::Settings);
        self.window.click("settings:family:4");
        let place = SettingsTopic::ENTRIES.iter().position(|t| *t == SettingsTopic::Site).expect("a topic");
        self.window.click(&format!("settings:topic:{place}"));
    }

    /// The window looks until nothing is under way.
    fn rest(&mut self) {
        let until = Instant::now() + Duration::from_mins(1);
        loop {
            site::follow(self.app());
            self.window.settled();
            let reading = self.window.has("site:publish")
                && self.window.why_not("site:publish").as_deref() == Some("Reading the repository");
            if !site::busy(self.app()) && !reading {
                return;
            }
            assert!(Instant::now() < until, "it never ends");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The window looks until GitHub has said what a place is called now.
    fn rest_of_the_name(&mut self) {
        let until = Instant::now() + Duration::from_mins(1);
        while self.window.has("settings:site:move-stay") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
            site::follow(self.app());
            self.window.settled();
        }
    }

    /// The reader's Publish pressed, and the repository read.
    fn asks(&mut self, deck: &str) {
        site::ask(self.app(), deck);
        self.window.settled();
        self.rest();
    }

    fn publish(&mut self, deck: &str) {
        self.asks(deck);
        self.window.click("site:publish");
        self.rest();
    }

    /// How long the note that is up stands.
    fn stands(&mut self) -> i64 {
        self.app().notes.said().expect("said").lasts()
    }

    fn holds(&self, words: &str) -> bool {
        self.window.said().iter().any(|said| said.contains(words))
    }

    fn state(&mut self) -> site_publish::SiteState {
        let kept = self.app().folder.as_ref().expect("a folder").read("site/site.json").expect("kept");
        site_publish::read(Some(std::str::from_utf8(&kept).expect("words")))
    }
}

#[test]
fn a_guide_goes_up_by_the_persons_yes_with_nothing_of_theirs_alone_in_it() {
    let mut desk = Desk::ready();
    assert!(desk.window.says("Nothing of yours is up at github.com/rowan/reeds."), "{:?}", desk.window.said());
    desk.asks("d1");
    assert!(
        desk.window.says("\u{201c}Rowing upstream\u{201d} goes up at github.com/rowan/reeds."),
        "{:?}",
        desk.window.said()
    );
    assert_eq!(desk.github.writes(), 0, "asking writes nothing");
    desk.window.click("site:cancel");
    desk.rest();
    assert_eq!(desk.github.writes(), 0);
    desk.publish("d1");
    let words =
        "Published \u{201c}Rowing upstream\u{201d} at https://reeds.example. It shows there in a minute or two.";
    assert!(desk.holds(words), "{:?}", desk.window.said());

    let mut files: Vec<String> = site_publish::files().iter().map(|name| (*name).to_string()).collect();
    files.push("CNAME".into());
    files.sort();
    assert_eq!(desk.github.names(), files);
    assert_eq!(desk.github.0.lock().expect("kept").said[0], site_publish::message("Rowing upstream"));
    let page = desk.github.page();
    assert!(page.starts_with("<!") && page.contains(site_head::MARK) && page.contains("The first turn"));
    assert!(page.contains("https://reeds.example/mark-512.png"), "a previewer is told the picture's whole address");
    assert!(page.contains("data:image/jpeg;base64,"), "the card's picture is inside it");
    for private in ["secret note", "swarm", "private style", TOKEN] {
        assert!(!page.contains(private), "{private}");
    }
    // What is known of it is this device's alone, and the token is in the secret store and nowhere else.
    let state = desk.state();
    assert_eq!((&*state.deck, &*state.title, &*state.address), ("d1", "Rowing upstream", "https://reeds.example"));
    assert_eq!((state.book_at, state.written.0.len()), (5, 6));
    let root = desk.app().folder.clone().expect("a folder");
    let holds = |file: &String| root.read(file).is_ok_and(|b| String::from_utf8_lossy(&b).contains(TOKEN));
    let mut with: Vec<String> = Vec::new();
    for folder in ["site", "secrets", "ai", "prefs"] {
        with.extend(root.files(folder).unwrap_or_default().into_iter().filter(holds));
    }
    assert_eq!(with, ["secrets/credentials.json"]);

    // The same again is not written again; another is, in its place.
    let writes = desk.github.writes();
    desk.asks("d1");
    assert!(desk.holds("over the copy there now.") && !desk.holds("was not written by this app"));
    desk.window.click("site:publish");
    desk.rest();
    assert!(desk.holds("Already up to date at https://reeds.example."));
    assert_eq!(desk.github.writes(), writes);
    desk.write("ai/guides/d2.book.json", &guide("Another", 7, ""));
    desk.asks("d2");
    assert!(desk.holds("in place of \u{201c}Rowing upstream\u{201d}."));
    desk.window.click("site:publish");
    desk.rest();
    assert_eq!((desk.github.writes(), desk.state().deck.as_str()), (writes + 1, "d2"), "the icons are there already");
}

#[test]
fn nothing_goes_up_changes_or_comes_down_by_itself() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    let asked = desk.github.0.lock().expect("kept").asked.len();
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 9, "More."));
    for page in [PageId::Builder, PageId::Decks, PageId::Settings] {
        desk.window.go(page);
        desk.window.hands.wait(600_000);
        site::follow(desk.app());
    }
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    let reach = desk.github.clone();
    site::reached_by(desk.app(), Arc::new(reach), secrets);
    desk.settings();
    desk.rest();
    assert!(desk.window.says("The guide has changed since it went up. Update puts it up as it is now."));
    assert_eq!(desk.github.0.lock().expect("kept").asked.len(), asked, "GitHub was asked");
    desk.window.click("settings:site:update");
    assert_eq!(desk.window.why_not("settings:site:down").as_deref(), Some("Publishing\u{2026}"));
    desk.rest();
    assert!(desk.github.page().contains("More.") && !desk.holds("has changed since"));
    desk.window.click("settings:site:open");
    assert_eq!(std::mem::take(&mut desk.app().asked), [Ask::Browse("https://reeds.example".into())]);
    desk.window.click("settings:site:down");
    desk.rest();
    assert!(desk.window.says("Nothing of yours is up at https://reeds.example."), "{:?}", desk.window.said());
    let page = desk.github.page();
    assert!(!page.contains("Rowing upstream") && page.contains(site_head::MARK));
    assert!(!desk.window.has("settings:site:down"));
}

#[test]
fn what_the_app_did_not_write_is_named_before_it_is_written_over() {
    let mut desk = Desk::ready();
    desk.github.put("index.html", b"<p>theirs</p>");
    desk.github.put("favicon.ico", b"their own");
    desk.asks("d1");
    assert!(desk.holds("index.html and favicon.ico are in the repository and were not written by this app"));
    desk.window.click("site:publish");
    desk.rest();
    desk.asks("d1");
    assert!(!desk.holds("not written by this app"));
    desk.window.key("escape");
    desk.window.settled();
    desk.app().close_dialog();
    // Somebody writes over it: it is theirs again.
    desk.github.put("index.html", b"<p>theirs again</p>");
    desk.asks("d1");
    assert!(desk.holds("index.html is in the repository and was not written by this app"));
}

#[test]
fn what_goes_wrong_is_said_and_made_good_by_the_next() {
    let mut desk = Desk::ready();
    let wrong = |desk: &mut Desk, wrong| desk.github.0.lock().expect("kept").wrong = wrong;
    // Half of it goes up: the page and an icon, and then no more.
    wrong(&mut desk, Some(("PUT favicon.ico", 409)));
    desk.publish("d1");
    assert!(
        desk.holds("is up at https://reeds.example, but its icon is not: The branch moved while the page was written")
    );
    assert_eq!(desk.state().deck, "d1", "it is up, and can be taken down");
    wrong(&mut desk, None);
    desk.asks("d1");
    assert!(!desk.holds("not written by this app"), "what went up is known for the app's");
    desk.window.click("site:publish");
    desk.rest();
    assert_eq!(desk.state().deck, "d1");
    // Refused, and out of reach.
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 9, "More."));
    wrong(&mut desk, Some(("index.html?ref=main", 401)));
    desk.publish("d1");
    let said = desk.window.said().join("\n");
    assert!(!said.contains(TOKEN) && desk.state().book_at == 5, "{said}");
    wrong(&mut desk, None);
    desk.github.0.lock().expect("kept").down = true;
    desk.publish("d1");
    assert!(desk.holds("The site could not be reached: GitHub did not answer."));
    desk.github.0.lock().expect("kept").down = false;
    desk.publish("d1");
    assert_eq!(desk.state().book_at, 9);
}

#[test]
fn a_deck_deleted_takes_its_guide_down() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    library::delete(desk.app(), "d2").expect("deleted");
    assert!(!site::busy(desk.app()), "another deck's is left");
    library::delete(desk.app(), "d1").expect("deleted");
    desk.rest();
    assert!(!desk.github.page().contains("Rowing upstream") && desk.state().deck.is_empty());

    // Deleted as it goes up, it comes down once it is.
    let mut desk = Desk::ready();
    desk.asks("d1");
    desk.github.0.lock().expect("kept").held = true;
    desk.window.click("site:publish");
    assert!(site::busy(desk.app()));
    library::delete(desk.app(), "d1").expect("deleted");
    desk.github.0.lock().expect("kept").held = false;
    desk.rest();
    assert_eq!(desk.github.0.lock().expect("kept").said.last().map(String::as_str), Some(site_publish::TAKE_DOWN));
    assert!(!desk.github.page().contains("Rowing upstream") && desk.state().deck.is_empty());

    // Another deck deleted after it or before it, while the same is still under way, does not take its place.
    for order in [["d1", "d2"], ["d2", "d1"]] {
        let mut desk = Desk::ready();
        desk.asks("d1");
        desk.github.0.lock().expect("kept").held = true;
        desk.window.click("site:publish");
        for deck in order {
            library::delete(desk.app(), deck).expect("deleted");
        }
        desk.github.0.lock().expect("kept").held = false;
        desk.rest();
        assert!(!desk.github.page().contains("Rowing upstream") && desk.state().deck.is_empty(), "{order:?}");
    }

    // With no token to take it down with, it says that it is there.
    let mut desk = Desk::ready();
    desk.publish("d1");
    desk.settings();
    desk.window.click("settings:site:remove");
    library::delete(desk.app(), "d1").expect("deleted");
    desk.rest();
    assert!(desk.holds("\u{201c}Rowing upstream\u{201d} is still up on your site, though its deck is gone."));
    assert_eq!(desk.stands(), 12_000);
    assert!(desk.github.page().contains("Rowing upstream"));
    assert_eq!(desk.state().deck, "d1", "nor is it forgotten: it can still be taken down");

    // Nor where GitHub is out of reach, and it is not tried again by itself.
    let mut desk = Desk::ready();
    desk.publish("d1");
    desk.github.0.lock().expect("kept").down = true;
    library::delete(desk.app(), "d1").expect("deleted");
    desk.rest();
    assert!(desk.holds("is still up on your site, though its deck is gone."));
    assert_eq!(desk.stands(), 12_000);
    assert_eq!(desk.state().deck, "d1");
}

/// `aGuideThatNeverWentOutLeavesTheOneThatIsUp`, `aGuideThatMayBeUpIsWrittenDownAsUp` and
/// `aGuideThatWasRefusedLeavesTheOneBeforeIt`: only one that went out, and was not plainly refused, may be what is up.
#[test]
fn the_guide_named_as_up_is_the_one_that_may_be() {
    for (what, ends, status, named) in [
        ("no network", None, 0, "d1"),
        ("not let in as it asks what is there", Some("GET index.html?ref=main"), 401, "d1"),
        ("refused as it is sent", Some("PUT index.html"), 409, "d1"),
        ("the server's own trouble as it is sent", Some("PUT index.html"), 502, "d2"),
    ] {
        let mut desk = Desk::ready();
        desk.publish("d1");
        desk.write("ai/guides/d2.book.json", &guide("Another way", 7, "Words."));
        desk.asks("d2");
        {
            let mut kept = desk.github.0.lock().expect("kept");
            (kept.down, kept.wrong) = (ends.is_none(), ends.map(|ends| (ends, status)));
        }
        desk.window.click("site:publish");
        desk.rest();
        assert_eq!(desk.state().deck, named, "{what}: {:?}", desk.window.said());
        let title = if named == "d1" { "Rowing upstream" } else { "Another way" };
        assert_eq!(desk.state().title, title, "{what}");
        // Whichever may be up comes down with its deck.
        {
            let mut kept = desk.github.0.lock().expect("kept");
            (kept.down, kept.wrong) = (false, None);
        }
        library::delete(desk.app(), named).expect("deleted");
        desk.rest();
        assert!(!desk.github.page().contains("Rowing upstream") && desk.state().deck.is_empty(), "{what}");
    }
}

/// One deleted on another device while its guide goes up is said once that is over, and the guide stays; one that came back
/// keeps its guide.
#[test]
fn a_deck_deleted_elsewhere_meanwhile_is_said_after_and_one_that_came_back_keeps_its_guide() {
    let mut desk = Desk::ready();
    desk.asks("d1");
    desk.github.0.lock().expect("kept").held = true;
    desk.window.click("site:publish");
    neue_store::decks::delete(desk.app().library.as_ref().expect("a library"), "d1").expect("deleted");
    site::deleted_elsewhere(desk.app(), "d1");
    assert!(!desk.holds("deleted on another device"));
    desk.github.0.lock().expect("kept").held = false;
    desk.rest();
    assert!(desk.holds("though its deck was deleted on another device."), "{:?}", desk.window.said());
    assert!(desk.github.page().contains("Rowing upstream") && desk.state().deck == "d1");

    let mut desk = Desk::ready();
    desk.publish("d1");
    desk.github.0.lock().expect("kept").down = true;
    library::delete(desk.app(), "d1").expect("deleted");
    desk.rest();
    desk.github.0.lock().expect("kept").down = false;
    desk.window.keep("d1", "Reed Boats", &[0, 0, 1], None);
    library::delete(desk.app(), "d2").expect("deleted");
    desk.rest();
    assert!(desk.github.page().contains("Rowing upstream") && desk.state().deck == "d1");
}

/// B430: what is up is never forgotten because the file that says so could not be read as the app opened.
#[test]
fn what_is_up_is_never_written_over_by_what_could_not_be_read() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    let (file, said) = {
        let root = desk.app().folder.clone().expect("a folder");
        (root.file_path("site/site.json").expect("its place"), root.read("site/site.json").expect("kept"))
    };
    // Words of no language: there, and not to be read.
    std::fs::write(&file, [0xff, 0xfe]).expect("spoilt");
    let mut app = Window::bare(Form::Desk, (1280, 800), 1.0);
    app.hands.app.folder = desk.app().folder.clone();
    let mut later = Desk { window: app, github: desk.github.clone() };
    let secrets = Secrets::new(later.app().folder.clone().expect("a folder"), None);
    site::reached_by(later.app(), Arc::new(desk.github.clone()), secrets);
    later.settings();
    assert!(later.holds("could not be read just now") && !later.holds("Not set up."), "{:?}", later.window.said());
    later.window.click("settings:site:repo");
    later.window.typed("rowan/reeds");
    later.window.click("settings:site:token");
    assert_eq!(std::fs::read(&file).expect("there"), [0xff, 0xfe], "it is as it was");
    std::fs::write(&file, said).expect("back");
    later.window.go(PageId::Decks);
    later.settings();
    assert_eq!(later.state().deck, "d1");
    assert!(later.holds("is up at https://reeds.example"), "{:?}", later.window.said());
}

/// A deck deleted while the site's file could not be read: its guide comes down once it can be, as Settings opens.
#[test]
fn a_guide_whose_deck_went_while_the_file_was_not_read_comes_down_once_it_is() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    let root = desk.app().folder.clone().expect("a folder");
    let file = root.file_path("site/site.json").expect("its place");
    let said = std::fs::read(&file).expect("kept");
    std::fs::write(&file, [0xff, 0xfe]).expect("spoilt");
    let mut later = Window::bare(Form::Desk, (1280, 800), 1.0);
    later.keep("d1", "Reed Boats", &[0, 0, 1], None);
    later.hands.app.folder = Some(root.clone());
    let mut later = Desk { window: later, github: desk.github.clone() };
    site::reached_by(later.app(), Arc::new(desk.github.clone()), Secrets::new(root, None));
    // The dialog looks again too, and says why nothing can be put up.
    later.asks("d1");
    assert_eq!(
        later.window.why_not("site:publish").as_deref().map(|why| why.contains("could not be read just now")),
        Some(true)
    );
    later.window.key("escape");
    library::delete(later.app(), "d1").expect("deleted");
    later.rest();
    assert!(desk.github.page().contains("Rowing upstream"), "what is up is not known yet");
    std::fs::write(&file, said).expect("back");
    later.settings();
    later.rest();
    assert!(!desk.github.page().contains("Rowing upstream") && later.state().deck.is_empty());
}

/// A deck deleted and put up again since stays up: the press is the later word. And a guide on its way up is not said to be
/// the page that was up before it.
#[test]
fn a_deck_put_up_again_stays_up_and_a_page_not_answered_for_is_sent_again() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    desk.github.0.lock().expect("kept").down = true;
    library::delete(desk.app(), "d1").expect("deleted");
    desk.rest();
    desk.github.0.lock().expect("kept").down = false;
    desk.window.keep("d1", "Reed Boats", &[0, 0, 1], None);
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 9, "More."));
    // The server's own trouble: it may be up, so the same page is sent again, and not taken for the one that is there.
    desk.github.0.lock().expect("kept").wrong = Some(("PUT index.html", 502));
    desk.publish("d1");
    assert!(desk.state().deck == "d1" && desk.state().page_hash.is_empty());
    desk.github.0.lock().expect("kept").wrong = None;
    let writes = desk.github.writes();
    desk.publish("d1");
    assert!(desk.github.writes() > writes && !desk.state().page_hash.is_empty());
    neue_store::decks::delete(desk.app().library.as_ref().expect("a library"), "d1").expect("deleted");
    library::delete(desk.app(), "d2").expect("deleted");
    desk.rest();
    assert!(desk.github.page().contains("Rowing upstream"), "it was not deleted by the person since");
}

/// B678: a deletion a sync brings never changes the public page, and the person is told that the guide is still up.
#[test]
fn a_deck_deleted_on_another_device_leaves_its_guide_up_and_says_so() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    let writes = desk.github.writes();
    let gone = |desk: &mut Desk, id: &str| {
        neue_store::decks::delete(desk.app().library.as_ref().expect("a library"), id).expect("deleted");
        site::deleted_elsewhere(desk.app(), id);
        desk.rest();
    };
    gone(&mut desk, "d2");
    assert!(!desk.holds("still up on your site"), "another deck's says nothing");
    gone(&mut desk, "d1");
    assert!(desk.holds("is still up on your site, though its deck was deleted on another device."));
    assert_eq!(desk.stands(), 12_000);
    assert!(desk.github.writes() == writes && desk.github.page().contains("Rowing upstream"));
    // Settings says so, and the person's own Take down still works.
    desk.settings();
    assert!(desk.holds("though its deck is deleted.") && !desk.window.has("settings:site:update"));
    desk.window.click("settings:site:down");
    desk.rest();
    assert!(!desk.github.page().contains("Rowing upstream") && desk.state().deck.is_empty());
}

#[test]
fn it_is_set_up_from_its_settings_and_asks_for_nothing_it_cannot_do() {
    let mut desk = Desk::new();
    desk.asks("d1");
    // What sends a person to Settings takes them to the place itself.
    assert!(
        !desk.window.has("site:publish")
            && desk
                .window
                .mentions("Set it up once, in Settings \u{203a} Sharing & integrations \u{203a} Published guide")
    );
    desk.window.click("site:set-up");
    desk.rest();
    assert_eq!(desk.window.hands.shell.page(), PageId::Settings);
    assert!(desk.window.says("Not set up.") && desk.window.has("settings:site:repo"));
    assert!(!desk.window.has("settings:site:remove"));
    assert!(desk.window.mentions("First say which repository, and save a token, above."));
    assert_eq!(desk.window.why_not("settings:site:save").as_deref(), Some("Type a token first"));
    desk.window.click("settings:site:make");
    assert_eq!(std::mem::take(&mut desk.app().asked), [Ask::Browse(site_publish::TOKEN_PAGE.into())]);
    desk.window.click("settings:site:repo");
    desk.window.typed("reeds");
    assert!(desk.holds("The repository is owner/name"));
    for _ in 0..5 {
        desk.window.key("backspace");
    }
    desk.window.typed("rowan/reeds");
    desk.window.key("tab");
    desk.window.typed("/x");
    assert!(desk.holds("That is not a branch name.") || desk.window.says("main/x"));
    desk.window.key("backspace");
    desk.window.key("backspace");
    desk.window.key("tab");
    assert!(desk.window.says("Save a token above first.") && !desk.window.mentions("Save a token for the repository"));
    desk.window.typed(TOKEN);
    let dots = "\u{2022}".repeat(TOKEN.len());
    assert!(desk.window.says(&dots) && desk.window.hands.page.readings().iter().all(|r| !r.value.contains(TOKEN)));
    // One that cannot be kept stays in its box (B1012).
    let at = desk.window.dir.path().join("data/secrets");
    std::fs::write(&at, b"in the way").expect("written");
    desk.window.key("enter");
    assert!(desk.window.says(&dots) && desk.window.mentions("The keys file could not be"), "{:?}", desk.window.said());
    std::fs::remove_file(&at).expect("removed");
    desk.window.key("enter");
    assert!(desk.window.says("Saved \u{b7} type to change") && desk.window.has("settings:site:remove"));
    // A deck with no guide has nothing to put up.
    desk.asks("d2");
    assert_eq!(desk.window.why_not("site:publish").as_deref(), Some("This deck has no guide yet"));
    desk.window.click("site:cancel");
    // Another repository is another site, and is taken at once where nothing is up.
    desk.settings();
    desk.window.click("settings:site:repo");
    desk.window.typed("-two");
    desk.window.key("enter");
    assert!(desk.window.says("Nothing of yours is up at github.com/rowan/reeds-two."), "{:?}", desk.window.said());
}

/// The repository, the branch and the deck whose guide is up, as they are kept.
fn place(desk: &mut Desk) -> [String; 3] {
    let state = desk.state();
    [state.repo, state.branch, state.deck]
}

/// Typed after what stands in the field, and the field left.
fn names(desk: &mut Desk, field: &str, more: &str) {
    desk.settings();
    desk.window.click(field);
    desk.window.key("end");
    desk.window.typed(more);
    desk.window.key("tab");
}

const REPO: &str = "settings:site:repo";
const ASKS: &str = "\u{201c}Rowing upstream\u{201d} is still public at https://reeds.example. Before rowan/reeds-two is used, say what becomes of it.";

/// Another place named while a guide is up forgets nothing (B1651): it waits for the person's word, and the page can be taken down all along.
#[test]
fn another_repository_waits_until_the_guide_at_the_old_one_is_spoken_of() {
    let here = ["rowan/reeds", "main", "d1"];
    let mut desk = Desk::ready();
    desk.publish("d1");
    names(&mut desk, REPO, "-two");
    desk.rest();
    assert!(desk.window.says(ASKS), "{:?}", desk.window.said());
    assert!(
        desk.window.says("rowan/reeds") && !desk.window.says("rowan/reeds-two"),
        "the field says the place that is used"
    );
    assert_eq!(place(&mut desk), here);
    assert!(desk.window.has("settings:site:down"));
    // Let go of: nothing was changed. The same of a branch, and of what is no name.
    desk.window.click("settings:site:move-stay");
    assert!(!desk.window.says(ASKS));
    names(&mut desk, "settings:site:branch", "-two");
    assert!(desk.holds("Before the branch main-two is used"), "{:?}", desk.window.said());
    desk.window.click("settings:site:move-stay");
    names(&mut desk, REPO, "/more");
    assert!(!desk.window.has("settings:site:move-stay"));
    assert_eq!(place(&mut desk), here);
    // Its letters' case is no other place.
    desk.window.go(PageId::Decks);
    desk.settings();
    desk.window.click(REPO);
    desk.window.key("end");
    desk.window.key("backspace");
    desk.window.typed("S");
    desk.window.key("tab");
    assert!(!desk.window.has("settings:site:move-stay"));
    assert_eq!(place(&mut desk), ["rowan/reedS", "main", "d1"]);
}

/// Taken down there, or its deck deleted, the new place is used from then on.
#[test]
fn the_place_that_waited_is_used_once_nothing_is_up_at_the_old_one() {
    for deletes in [false, true] {
        let mut desk = Desk::ready();
        desk.publish("d1");
        names(&mut desk, REPO, "-two");
        desk.rest();
        if deletes {
            library::delete(desk.app(), "d1").expect("deleted");
        } else {
            desk.window.click("settings:site:move-down");
        }
        desk.rest();
        assert!(!desk.github.page().contains("The first turn"), "it came down: {deletes}");
        assert_eq!(place(&mut desk), ["rowan/reeds-two", "main", ""]);
        let state = desk.state();
        assert_eq!(
            (state.written.0.len(), &*state.address),
            (0, ""),
            "nothing of the last one is taken for this one's"
        );
        assert!(desk.holds("rowan/reeds-two is used from now on."), "{:?}", desk.window.said());
        assert!(!desk.window.says(ASKS));
    }
}

/// A slip that is put right is let go of: nothing of it is used later, whatever comes of the guide.
#[test]
fn a_slip_put_right_is_forgotten() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    for more in ["-two", "-three"] {
        names(&mut desk, REPO, more);
        desk.rest();
        assert!(desk.window.has("settings:site:move-stay"));
        // A field that is only passed through says nothing of it.
        desk.window.click("settings:site:branch");
        desk.window.key("tab");
        assert!(desk.window.has("settings:site:move-stay"));
        // The name that is used, typed again.
        desk.window.click(REPO);
        desk.window.key("end");
        desk.window.key("backspace");
        desk.window.typed("s");
        desk.window.key("tab");
        assert!(!desk.window.has("settings:site:move-stay"));
    }
    library::delete(desk.app(), "d1").expect("deleted");
    desk.rest();
    assert!(!desk.github.page().contains("The first turn"));
    assert_eq!(place(&mut desk), ["rowan/reeds", "main", ""]);
}

/// GitHub's word on a name that was named before the last one says nothing of the last.
#[test]
fn a_late_word_on_another_name_is_passed_by() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    {
        let mut kept = desk.github.0.lock().expect("kept");
        (kept.renamed, kept.held) = (Some("rowan/reeds-two"), true);
    }
    names(&mut desk, REPO, "-two");
    names(&mut desk, REPO, "-three");
    desk.github.0.lock().expect("kept").held = false;
    let until = Instant::now() + Duration::from_secs(10);
    while desk.github.0.lock().expect("kept").asked.iter().filter(|asked| *asked == "GET rowan/reeds-three").count()
        == 0
        && Instant::now() < until
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(50));
    desk.rest();
    assert!(desk.holds("Before rowan/reeds-three is used"), "{:?}", desk.window.said());
    assert_eq!(place(&mut desk), ["rowan/reeds", "main", "d1"]);
}

/// Nobody is held by a page that cannot be reached: it is left there, and the person is told that it stays public.
#[test]
fn a_guide_can_be_left_where_it_is() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    desk.github.0.lock().expect("kept").wrong = Some(("index.html?ref=main", 404));
    desk.github.0.lock().expect("kept").down = true;
    names(&mut desk, REPO, "-two");
    desk.rest();
    desk.window.click("settings:site:move-down");
    desk.rest();
    assert!(desk.window.says(ASKS), "it could not be reached, so it is asked still: {:?}", desk.window.said());
    desk.window.click("settings:site:move-leave");
    desk.window.settled();
    let words = "\u{201c}Rowing upstream\u{201d} stays public at https://reeds.example. Neue no longer knows of it: take it down on GitHub.";
    assert!(desk.holds(words), "{:?}", desk.window.said());
    assert_eq!(place(&mut desk), ["rowan/reeds-two", "main", ""]);
}

/// A repository given another name on GitHub is the same one: by the old name its guide is still written to and taken down, and the new one is
/// taken with all that is known of it.
#[test]
fn a_repository_renamed_on_github_keeps_its_guide() {
    for by_the_new_name in [false, true] {
        let mut desk = Desk::ready();
        desk.publish("d1");
        desk.github.0.lock().expect("kept").renamed = Some("rowan/reeds-two");
        if by_the_new_name {
            names(&mut desk, REPO, "-two");
            desk.rest_of_the_name();
            assert!(!desk.window.says(ASKS), "{:?}", desk.window.said());
            assert_eq!(place(&mut desk), ["rowan/reeds-two", "main", "d1"]);
            assert_eq!(desk.state().written.0.len(), 6);
        }
        desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 9, "More."));
        desk.settings();
        desk.window.click("settings:site:update");
        desk.rest();
        assert!(desk.github.page().contains("More."), "{:?}", desk.window.said());
        desk.window.click("settings:site:down");
        desk.rest();
        assert!(!desk.github.page().contains("The first turn"));
    }
}

/// Named as a guide goes up, another place waits for it to be over.
#[test]
fn a_repository_named_as_a_guide_goes_up_waits_for_it() {
    let mut desk = Desk::ready();
    desk.asks("d1");
    desk.github.0.lock().expect("kept").held = true;
    desk.window.click("site:publish");
    names(&mut desk, REPO, "-two");
    assert!(!desk.window.says(ASKS));
    desk.github.0.lock().expect("kept").held = false;
    desk.rest();
    assert!(desk.window.says(ASKS), "{:?}", desk.window.said());
    let state = desk.state();
    assert_eq!((&*state.repo, &*state.deck, state.written.0.len()), ("rowan/reeds", "d1", 6));
}

/// How wide each JPEG in `page` is.
fn pictures(page: &str) -> Vec<i32> {
    let of = |rest: &str| {
        let body = format!(r#"{{"content":"{}"}}"#, rest.split('"').next().unwrap_or_default());
        let bytes = json::parse_strict(&body).ok()?.as_object()?.get("content").and_then(|content| match content {
            Element::Primitive { content, .. } => neue_core::ydk::deck_exports::unbase64(content),
            _ => None,
        })?;
        skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&bytes)).map(|image| image.width())
    };
    let mut all: Vec<i32> = page.split("data:image/jpeg;base64,").skip(1).filter_map(of).collect();
    all.sort_unstable();
    all.dedup();
    all
}

#[test]
fn a_page_has_every_card_its_words_name_and_the_day_it_was_written() {
    let mut desk = Desk::ready();
    // A deck named in the words is drawn by the card that stands for it.
    let count = |desk: &Desk| desk.github.page().matches("data:image/jpeg;base64,").count();
    desk.publish("d1");
    let (few, page) = (count(&desk), desk.github.page());
    assert!(page.contains("1 January 1970"));
    let back = pictures(&page).into_iter().find(|wide| ![480, 600].contains(wide));
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 0, "Against [[Other]] hold it."));
    desk.publish("d1");
    assert!(count(&desk) > few && !desk.github.page().contains("1970"));
    // The card the cover sets large is larger than the rest.
    let roles = r#"{"roles":[{"name":"Starters","cards":[{"card":"Made-up Lantern","copies":3}]}],"#;
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 9, "").replacen('{', roles, 1));
    desk.publish("d1");
    let mut wide = vec![480, 600];
    wide.extend(back);
    wide.sort_unstable();
    assert_eq!(pictures(&desk.github.page()), wide);
}

#[test]
fn how_far_the_review_got_is_said_before_it_goes_up() {
    let mut desk = Desk::ready();
    let said = |desk: &mut Desk, notes: &str| {
        desk.write("ai/guides/d1.notes.json", notes);
        desk.asks("d1");
        let said = desk.window.said();
        desk.window.click("site:cancel");
        said.into_iter().find(|said| said.contains("eview ") && !said.starts_with("Notes,"))
    };
    assert_eq!(said(&mut desk, r#"{"marks":[]}"#), None);
    assert!(!site::follow(desk.app()), "at rest nothing is drawn again");
    for broken in ["{", r#"{"reviews":"x"}"#, r#"{"marks":["x"]}"#, r#"{"reviews":{"a":"x"}}"#] {
        assert_eq!(said(&mut desk, broken).as_deref(), Some("Some review records could not be checked."), "{broken}");
    }
    let open = said(&mut desk, r#"{"reviewScope":"release"}"#).expect("said");
    assert!(
        open.starts_with("Review Center \u{b7} ") && open.ends_with(" open, including 0 changed since review."),
        "{open}"
    );
    // The public words of how it was written are said to be in it.
    desk.asks("d1");
    assert!(!desk.window.says("Includes the public Methodology text."));
    desk.window.click("site:cancel");
    let text = guide("Rowing upstream", 5, "").replacen('{', r#"{"methodology":"By hand.","#, 1);
    desk.write("ai/guides/d1.book.json", &text);
    desk.asks("d1");
    assert!(desk.window.says("Includes the public Methodology text."));
}

#[test]
fn a_guide_with_a_home_page_of_its_own_goes_up_with_it() {
    let mut desk = Desk::ready();
    let home = |home: &str| guide("Rowing upstream", 5, "").replacen('{', &format!(r#"{{"home":{home},"#), 1);
    let at = "ai/guides/d1.book.json";
    // Its artwork is not on this device: said, and nothing goes up in its place.
    let id = "a".repeat(64);
    desk.write(at, &home(&format!(r#"{{"enabled":true,"artwork":"custom","assetId":"{id}"}}"#)));
    desk.publish("d1");
    assert!(desk.holds("Import this guide\u{2019}s art pack on this device."), "{:?}", desk.window.said());
    assert_eq!(desk.github.writes(), 0);
    // Here, all of it is inside the one page: the artwork's files, and the pulse of the cover as the preview has it.
    let root = desk.app().folder.clone().expect("a folder");
    // It has a tuner of its own, which a preview leads to.
    let mut pack = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, words) in [("index.html", "<p>A made-up cover</p>"), ("tuner.html", "<p>A tuner</p>")] {
        pack.start_file(name, zip::write::SimpleFileOptions::default()).expect("a file");
        std::io::Write::write_all(&mut pack, words.as_bytes()).expect("its words");
    }
    let pack = pack.finish().expect("a pack").into_inner();
    let id = guide_art::install(&root, &pack, "art.zip").expect("taken");
    assert!(guide_art::has_tuner(&root, &id));
    desk.write(at, &home(&format!(r#"{{"enabled":true,"artwork":"custom","assetId":"{id}"}}"#)));
    desk.publish("d1");
    let page = desk.github.page();
    assert!(page.contains("A made-up cover") && page.contains("Rowing upstream"), "{}", page.len());
    assert!(page.contains(r#"sandbox="allow-scripts""#) && !page.contains(&id), "its pack's name stays here");
    let parts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/neue/src/commonMain/composeResources/files/guide/");
    for part in ["contents.css", "layouts.css", "navigation.js", "reader.css"] {
        let part = std::fs::read_to_string(format!("{parts}{part}")).expect("a part");
        assert!(page.contains(&part), "what the preview has, as it is");
    }
    assert!(page.contains("@keyframes guide-cover-pulse"));
    assert!(!page.contains(r#"id="tune-art""#), "a preview's own links do not go up");
}

/// A list that came whole from YGOPRODeck waits for a second yes, by the reader's Publish and by Update alike; a yes holds while the list
/// does.
#[test]
fn a_list_from_ygoprodeck_goes_up_by_a_second_yes_alone() {
    let mut desk = Desk::ready();
    let came = "From YGOPRODeck: https://ygoprodeck.com/deck/41 \u{2014} 1st of 412 at Regional Example (2026-12-01), piloted by A. Player.";
    let keeps = |desk: &mut Desk, main: &[usize], notes: &str, at: i64| {
        let app = desk.app();
        let ids: Vec<_> = main.iter().map(|at| app.builder.cards.cards()[*at].id).collect();
        let list = Deck { main: ids, ..Deck::default() };
        decks::save(app.library.as_deref().expect("a library"), "d1", "Reed Boats", &list, None, notes, at)
            .expect("kept");
        library::reread(app);
        // A version of what is saved, as the app keeps.
        let saved = Saved { deck_id: "d1", deck: &list, name: "Reed Boats", at, parent_deck: None, parent_print: None };
        library::record(app.folder.as_ref().expect("a folder"), &saved, Some(&|id| app.builder.cards.by_id(id)));
    };
    keeps(&mut desk, &[0, 0, 1], came, 7);
    let asked = |desk: &Desk| desk.window.has("site:whole");
    // Publish asks, and Cancel, Esc and a yes to nothing put nothing up.
    desk.publish("d1");
    assert!(asked(&desk) && desk.window.says("Publish a list from YGOPRODeck?"));
    let from = "This deck came from YGOPRODeck: 1st of 412 at Regional Example (2026-12-01), piloted by A. Player.";
    assert!(desk.window.says(from), "{:?}", desk.window.said());
    let why = "They ask apps not to put their deck lists up on other sites, and may shut out one that does. Neue would then get no cards and no pictures from there.";
    assert!(desk.window.says(why), "{:?}", desk.window.said());
    assert!(!desk.holds("since."), "nothing was changed: {:?}", desk.window.said());
    desk.window.click("site:not-whole");
    desk.rest();
    assert!(!asked(&desk));
    desk.publish("d1");
    desk.window.key("escape");
    desk.window.settled();
    desk.rest();
    assert_eq!((desk.github.writes(), asked(&desk)), (0, false));
    // A yes puts it up, and is a yes to this list: neither press asks again, though the guide is written on.
    desk.publish("d1");
    desk.window.click("site:whole");
    desk.rest();
    assert!(desk.github.page().contains("The first turn"));
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 9, "More."));
    desk.settings();
    desk.window.click("settings:site:update");
    desk.rest();
    assert!(!asked(&desk) && desk.github.page().contains("More."));
    // Another list is asked for, by Update too, which says how much of it was changed.
    keeps(&mut desk, &[0, 2, 2], came, 8);
    desk.write("ai/guides/d1.book.json", &guide("Rowing upstream", 11, "Yet more."));
    desk.settings();
    desk.window.click("settings:site:update");
    desk.rest();
    assert!(asked(&desk) && desk.window.says("You have changed 2 cards since."), "{:?}", desk.window.said());
    assert!(!desk.github.page().contains("Yet more."));
    desk.window.click("site:whole");
    desk.rest();
    assert!(desk.github.page().contains("Yet more."));
    // Taken down, it is asked for anew.
    desk.window.click("settings:site:down");
    desk.rest();
    desk.publish("d1");
    assert!(asked(&desk));
    desk.window.click("site:not-whole");
    // The person's own deck, and one whose notes only speak of the site, are asked about once, as ever.
    let writes = desk.github.writes();
    keeps(&mut desk, &[0, 0, 1], "My own. Not From YGOPRODeck: at all.", 9);
    desk.publish("d1");
    assert!(!asked(&desk) && desk.github.writes() > writes);
}

/// A second yes while something else is under way does nothing, is said to, and is not kept for later.
#[test]
fn a_second_yes_while_the_site_is_busy_is_said_to_be_lost() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    desk.write("ai/guides/d2.book.json", &guide("Another", 7, ""));
    let app = desk.app();
    let list = decks::by_id(app.library.as_deref().expect("a library"), "d2").expect("read").expect("there").entry.deck;
    decks::save(app.library.as_deref().expect("a library"), "d2", "Other", &list, None, "From YGOPRODeck: x", 9)
        .expect("kept");
    desk.publish("d2");
    assert!(desk.window.says("This deck came from YGOPRODeck."), "{:?}", desk.window.said());
    // The guide that is up begins to come down, with its deck, as the question stands.
    desk.github.0.lock().expect("kept").held = true;
    library::delete(desk.app(), "d1").expect("deleted");
    assert!(site::busy(desk.app()));
    desk.window.click("site:whole");
    assert!(desk.holds("Your site is busy just now, so nothing went up."), "{:?}", desk.window.said());
    desk.github.0.lock().expect("kept").held = false;
    desk.rest();
    assert!(!desk.github.page().contains("The first turn"));
    desk.publish("d2");
    desk.window.click("site:whole");
    desk.rest();
    assert!(desk.github.page().contains("The first turn"));
}

/// The token goes to GitHub and nowhere else, wherever what is written is sent on to.
#[test]
fn a_write_sent_on_to_another_host_is_not_made_there() {
    let mut desk = Desk::ready();
    desk.publish("d1");
    {
        let mut kept = desk.github.0.lock().expect("kept");
        (kept.renamed, kept.strays) = (Some("rowan/reeds-two"), true);
    }
    desk.settings();
    desk.window.click("settings:site:down");
    desk.rest();
    assert!(desk.holds("GitHub answered 307: Temporary Redirect"), "{:?}", desk.window.said());
    assert_eq!(place(&mut desk)[2], "d1", "it is still known to be up");
}

/// The page draws the deck and works out its odds, so a deck that changed leaves the page that is up behind, its words untouched.
#[test]
fn a_page_whose_deck_changed_since_is_said_to_be_behind() {
    let mut desk = Desk::ready();
    let roles = r#"{"roles":[{"name":"Starters","cards":[{"card":"Made-up Lantern","copies":2}]}],"#;
    let words = r#"{"type":"text","id":"c1/0""#;
    let drawn = r#"{"type":"cells","id":"c1/9"},{"type":"odds","id":"c1/8","title":"Opening one","rows":[{"label":"Any starter","role":"Starters"}]},"#;
    let book = guide("Rowing upstream", 5, "").replacen('{', roles, 1);
    desk.write("ai/guides/d1.book.json", &book.replacen(words, &format!("{drawn}{words}"), 1));
    desk.publish("d1");
    let was = desk.github.page();
    desk.settings();
    desk.rest();
    assert!(!desk.holds("has changed since"), "{:?}", desk.window.said());
    // The same cards in another order are the same list.
    desk.window.go(PageId::Decks);
    desk.window.keep("d1", "Reed Boats", &[1, 0, 0], None);
    desk.settings();
    assert!(!desk.holds("has changed since"), "{:?}", desk.window.said());
    desk.window.go(PageId::Decks);
    desk.window.keep("d1", "Reed Boats", &[0, 1, 1, 2, 2, 2], None);
    desk.settings();
    desk.rest();
    assert!(desk.holds("The deck\u{2019}s list has changed since the guide went up."), "{:?}", desk.window.said());
    desk.window.click("settings:site:update");
    desk.rest();
    assert!(was != desk.github.page(), "the deck and its odds are on the page");
    desk.window.go(PageId::Decks);
    desk.settings();
    assert!(!desk.holds("has changed since"), "{:?}", desk.window.said());
    // One that went up before its list was kept says nothing new, and its next Update keeps it.
    let state = site_publish::SiteState { list: String::new(), ..desk.state() };
    desk.write("site/site.json", &site_publish::write(&state).expect("text"));
    let root = desk.app().folder.clone().expect("a folder");
    let mut later = Desk { window: Window::bare(Form::Desk, (1920, 1080), 1.0), github: desk.github.clone() };
    later.app().folder = Some(root.clone());
    later.window.keep("d1", "Reed Boats", &[2], None);
    site::reached_by(later.app(), Arc::new(desk.github.clone()), Secrets::new(root, None));
    later.settings();
    assert!(later.holds("is up at") && !later.holds("has changed since"), "{:?}", later.window.said());
}

/// What was written on an older list of the deck is named to the person before it goes up, and nothing of it is on the page.
#[test]
fn chapters_written_on_an_older_list_are_named_before_they_go_up() {
    let mut desk = Desk::ready();
    let older = guide("Rowing upstream", 5, "")
        .replacen(r#"{"id":"c1","#, r#"{"id":"c1","deckPrint":"0123456789abcdef","#, 1)
        .replacen(r#"{"id":"swarm-progress","#, r#"{"id":"swarm-progress","deckPrint":"0123456789abcdef","#, 1);
    desk.asks("d1");
    assert!(!desk.holds("older list"), "nothing says which it was written on: {:?}", desk.window.said());
    desk.window.click("site:cancel");
    desk.write("ai/guides/d1.book.json", &older);
    desk.asks("d1");
    let said = "1 chapter was written on an older list: Chapter 1. Its numbers may be old.";
    assert!(desk.window.says(said), "the swarm's stays home, and is not named: {:?}", desk.window.said());
    desk.window.click("site:publish");
    desk.rest();
    assert!(!desk.github.page().contains("older list"));
}
