//! The Library as a window works it: its shelves, a document of any length opened and walked, everything searched; and what it
//! never does, which is to read what it does not list, for a person or for a script.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::model::card::CardId;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::shell::{App, PageId};
use neue_pages::world::{LineKind, Worlds};

const PAGE: &str = "scroll:world:library:page";
const FIELD: &str = "world:field:library";

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    let done = w.hands.app.with(does);
    w.hands.lay_out();
    done
}

fn until(w: &mut Window, what: &str, ok: impl Fn(&Worlds) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !on(w, |x, _| ok(x)) {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(2));
        w.hands.dispatch(Input::Tick);
    }
    w.settled();
}

fn put(w: &Window, at: &str, text: &[u8]) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    if let Some((folder, _)) = at.rsplit_once('/') {
        root.create_dir(folder).expect("a folder");
    }
    root.write(at, text).expect("written");
}

/// A guide of `parts` parts, each a heading and a line, the tenth line about a lantern.
fn guide(parts: usize) -> String {
    let part = |i: usize| {
        let word = if i % 10 == 9 { "a lantern" } else { "a pond" };
        format!("## Part {i}\n\nWhat part {i} says of {word}, in as many words as a line of it has at the least.\n\n")
    };
    format!("# Reeds\n\nBefore the first part.\n\n{}", (0..parts).map(part).collect::<String>())
}

/// Two decks in the library, the second on the builder, and what Ai knows of them; the Library as large as the desktop.
fn over(form: Form, size: (i32, i32), density: f32, parts: usize) -> Window {
    let mut w = Window::bare(form, size, density);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.keep("d-a", "Kiln", &[0, 1], None);
    w.keep("d-b", "Reed", &[2], None);
    w.hands.app.builder.deck_id = Some("d-b".into());
    put(&w, "ai/guides/d-b.md", guide(parts).as_bytes());
    put(&w, "ai/decks/d-b.md", "# Notes\n\n- A lantern goes out.\n".as_bytes());
    put(&w, "ai/guides/d-a.md", b"# Kiln\n\nFired once.\n");
    put(&w, "ai/MEMORY.md", "# Lessons\n\n- Ask before a lantern is lit.\n".as_bytes());
    put(&w, "ai/credentials.json", b"{\"a lantern\":\"never listed\"}");
    put(&w, "secrets/keys.json", b"{\"a lantern\":\"nor this\"}");
    w.go(PageId::World);
    on(&mut w, |x, app| x.create(app, "Reads", None, YOU));
    show(&mut w);
    w
}

fn show(w: &mut Window) {
    on(w, |x, _| {
        x.desk.open(&BuiltInApp::Library.app());
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: BuiltInApp::Library.id().into(), at });
    });
    until(w, "the catalogue", |x| x.library.ready);
}

fn desk(parts: usize) -> Window {
    over(Form::Desk, (1366, 768), 1.0, parts)
}

fn open(w: &mut Window, path: &str) {
    w.click(&format!("world:library:doc:{path}"));
    until(w, "the document", |x| x.library.opened.as_ref().is_some_and(|o| o.doc.path == path));
}

fn found(w: &mut Window) {
    until(w, "the search", |x| !x.library.seeks());
}

fn at(w: &Window) -> i32 {
    w.hands.page.scroll(PAGE).expect("the document").0
}

/// Opened, and touched by nobody after: the page draws itself again once the thread that reads the catalogue has woken the window.
#[test]
fn the_catalogue_comes_in_by_itself_once_it_is_read() {
    let mut w = Window::over(Form::Desk, (1366, 768), 1.0, PageId::Builder);
    put(&w, "ai/MEMORY.md", b"# Lessons\n\n- Ask before a lantern is lit.\n");
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Library.app()));
    w.go(PageId::World);
    let end = Instant::now() + Duration::from_mins(1);
    while !w.says("1 documents") {
        assert!(Instant::now() < end, "{:?}", w.said());
        // As a window that sleeps: looked at only when it is woken, and drawn only when the page asks for it.
        if w.hands.app.waker.take() {
            w.hands.dispatch(Input::Tick);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!w.says("Reading the catalogue\u{2026}"));
}

#[test]
fn its_shelves_hold_what_they_say_and_the_first_is_about_the_deck_in_view() {
    let mut w = desk(3);
    assert!(w.says("This deck") && w.says("4 documents") && w.says("Reed\u{2026}"), "{:?}", w.said());
    assert!(w.says("Guide \u{b7} Reed") && w.says("Notes \u{b7} Reed") && !w.says("Guide \u{b7} Kiln"));
    w.click("world:library:shelf:3");
    assert!(w.says("Guide \u{b7} Kiln") && w.says("Lessons"), "{:?}", w.said());
    w.click("world:library:shelf:1");
    assert!(w.says("No notes on any web yet."));
    w.click("world:library:shelf:0");
    w.click("world:library:deck");
    assert_eq!((w.menu(), w.chosen()), (vec!["Reed".into(), "Kiln".into()], vec!["Reed".into()]));
    w.click("menu:library:1");
    assert!(w.says("Guide \u{b7} Kiln") && !w.says("Notes \u{b7} Reed"));
    on(&mut w, |x, _| x.library.deck = Some("d-none".into()));
    assert!(w.says("Ai knows nothing written down about this deck yet. Fine Tuning teaches it."));
    assert!(w.says("Choose a deck\u{2026}"));
    on(&mut w, |x, _| x.library.deck = None);
    assert!(w.says("No deck chosen."), "{:?}", w.said());
}

/// B657: what Ai or another device wrote since is read, where the document stands on the page and where it is opened once more.
#[test]
fn a_document_written_anew_is_read_as_it_is_now() {
    let mut w = desk(3);
    let path = "ai/decks/d-b.md";
    open(&mut w, path);
    assert!(w.mentions("A lantern goes out."), "{:?}", w.said());
    let again = |w: &mut Window, words: &str| {
        put(w, path, format!("# Notes\n\n- {words}\n").as_bytes());
        on(w, |x, _| x.desk.apply(&DeskOp::Minimise(BuiltInApp::Library.id().into())));
        w.settled();
        on(w, |x, _| x.desk.open(&BuiltInApp::Library.app()));
        w.settled();
        until(w, words, |x| {
            x.library.opened.as_ref().is_none_or(|o| o.text.contains(words)) && x.library.reading.is_none()
        });
    };
    again(&mut w, "A lantern is lit once more.");
    assert!(w.mentions("A lantern is lit once more.") && !w.mentions("goes out"), "{:?}", w.said());
    on(&mut w, |x, _| x.library.close());
    again(&mut w, "Every lantern is out by now.");
    until(&mut w, "the catalogue", |x| x.library.catalog.docs.iter().any(|d| d.path == path && d.bytes == 40));
    open(&mut w, path);
    assert!(w.mentions("Every lantern is out by now."), "{:?}", w.said());
}

#[test]
fn a_shelf_with_nothing_on_it_says_so() {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.go(PageId::World);
    on(&mut w, |x, app| x.create(app, "Reads", None, YOU));
    show(&mut w);
    let mut said = Vec::new();
    for shelf in 0..4 {
        w.click(&format!("world:library:shelf:{shelf}"));
        said.push(w.said().into_iter().filter(|s| s.contains("othing") || s.starts_with("No ")).collect::<Vec<_>>());
    }
    let ai = "Ai has written nothing to itself yet.";
    assert_eq!(said, [vec!["No deck chosen."], vec!["No notes on any web yet."], vec![ai], vec!["Nothing yet."]]);
}

#[test]
fn a_document_s_size_is_said_in_its_own_measure() {
    let sizes = [0, 1_023, 1_024, 2_047, 1_048_575, 1_048_576, 1_625_293].map(neue_pages::pages::world::size_words);
    assert_eq!(sizes, ["0 B", "1023 B", "1 KB", "1 KB", "1023 KB", "1.0 MB", "1.6 MB"]);
}

#[test]
fn a_world_about_a_deck_opens_on_that_deck_s_shelf() {
    let mut w = desk(1);
    on(&mut w, |x, app| {
        x.desk.close(BuiltInApp::Library.id());
        x.library.deck = None;
        x.create(app, "Of the kiln", Some("deck:d-a".into()), YOU);
    });
    w.settled();
    show(&mut w);
    assert_eq!(on(&mut w, |x, _| x.library.deck.clone()).as_deref(), Some("d-a"));
}

#[test]
fn a_document_is_read_from_its_top_and_its_contents_lead_into_it() {
    let mut w = desk(400);
    assert!(w.says("Everything Ai knows."));
    open(&mut w, "ai/guides/d-b.md");
    assert!(w.says("\u{b7} Guide \u{b7} Reed"), "the window's bar says which: {:?}", w.said());
    assert!(w.says("Before the first part.") && w.says("Part 0") && !w.says("Part 300"));
    assert!(w.says("ai/guides/d-b.md") && w.says("Edit") && w.says("Contents"));
    let (_, most) = w.hands.page.scroll(PAGE).expect("the document");
    assert!(most > 400 * 60, "all of it is there to be scrolled to: {most}");
    // Beside it on a wide window, up to two hundred of its parts: pressed, its part stands at the top.
    let parts = |w: &Window| {
        let names = w.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
        names.filter(|n| n.starts_with("world:library:part:")).collect::<Vec<_>>()
    };
    assert_eq!(parts(&w).len(), 200);
    let tenth = parts(&w)[11].clone();
    w.click(&tenth);
    w.settled();
    let heading = |w: &Window, words: &str| {
        let all = w.hands.page.readings();
        let page = w.hands.page.targets(PAGE)[0].1;
        let inside = |r: &&neue_kit::layout::Reading| r.value == words && r.exact[0] < page[2] - 230.0;
        all.iter().filter(inside).map(|r| r.exact[1] - page[1]).next()
    };
    let down = heading(&w, "Part 10").expect("in sight");
    assert!((20.0..40.0).contains(&down), "{down}: its top, after the room over the page and over a heading");
    // Another document begins at its own top.
    open(&mut w, "ai/decks/d-b.md");
    assert_eq!(at(&w), 0);
    assert!(!w.says("Contents"), "one part has no contents");
}

#[test]
fn everything_is_searched_the_shelf_in_view_first_and_a_line_leads_to_its_place() {
    let mut w = desk(400);
    w.click(FIELD);
    w.typed("lanter");
    assert!(on(&mut w, |x, _| x.library.seeks()), "it waits for the next key");
    w.typed("n");
    found(&mut w);
    assert!(w.says("42 lines in 3 documents"), "{:?}", w.said());
    let docs: Vec<String> =
        on(&mut w, |x, _| x.library.grouped().into_iter().map(|(doc, _)| doc.path.clone()).collect());
    assert_eq!(docs, ["ai/guides/d-b.md", "ai/decks/d-b.md", "ai/MEMORY.md"], "the shelf first; no key and no secret");
    w.click("world:library:hit:12");
    until(&mut w, "the document", |x| x.library.opened.is_some() && x.library.jump.is_none());
    assert!(w.says("Part 129") && !w.mentions("What part 0 says"), "{:?}", w.said());
    let (query, hits) = on(&mut w, |x, _| (x.library.query.clone(), x.library.hits.len()));
    assert_eq!((query.as_str(), hits), ("", 0), "the search is over");
    // One letter is no search, and what is nowhere is said.
    w.click(FIELD);
    w.typed("l");
    w.settled();
    assert!(w.says("Part 129"), "the document stays");
    w.typed("ighthouse");
    found(&mut w);
    assert!(w.says("Nothing found."));
    w.click("world:library:clear");
    assert!(w.says("Part 129") && !w.says("Clear"));
    assert_eq!(w.hands.shell.field(&w.hands.app), Some(""), "its line is empty, and still has the keys");
}

#[test]
fn a_search_stops_at_five_hundred_and_goes_on_when_asked() {
    let mut w = desk(1);
    let lines: String = (0..1_200).map(|i| format!("- lantern {i}")).collect::<Vec<_>>().join("\n");
    put(&w, "ai/decks/d-b.md", lines.as_bytes());
    on(&mut w, |x, app| x.library.search(app, "lantern"));
    found(&mut w);
    let many = |w: &mut Window| on(w, |x, _| (x.library.hits.len(), x.library.capped));
    assert_eq!(many(&mut w), (500, true));
    assert!(w.mentions("500+ lines in "));
    // The way on is under the last of them.
    let end = w.hands.page.scroll("scroll:world:library:hits").expect("what was found").1;
    w.hands.app.scrolls.insert("scroll:world:library:hits".into(), end as f32);
    w.hands.lay_out();
    w.settled();
    let end = w.hands.page.scroll("scroll:world:library:hits").expect("what was found").1;
    w.hands.app.scrolls.insert("scroll:world:library:hits".into(), end as f32);
    w.hands.lay_out();
    w.settled();
    w.click("world:library:more");
    assert!(on(&mut w, |x, _| x.library.seeks()));
    found(&mut w);
    assert_eq!(many(&mut w), (1_000, true));
    on(&mut w, |x, app| x.library.more(app));
    found(&mut w);
    assert!(!many(&mut w).1, "that is all of it");
    // A key pressed while it walks begins again: nothing of the last one is heard.
    on(&mut w, |x, app| {
        x.library.search(app, "lantern");
        x.library.search(app, "nothing of the kind");
    });
    found(&mut w);
    assert_eq!(many(&mut w), (0, false));
}

/// What one frame of a guide of any length may take.
const A_FRAME: Duration = Duration::from_millis(700);

/// A guide of three million letters: opened, walked to its end and back, and never laid out whole.
#[test]
fn a_document_of_any_length_opens_and_is_walked() {
    let opened = || {
        let mut w = desk(30_000);
        open(&mut w, "ai/guides/d-b.md");
        let from = Instant::now();
        w.hands.lay_out();
        (w, from.elapsed())
    };
    // A busy computer may be called away for one frame: a window opened anew is timed again, five times at most.
    let (mut w, took) = (0..4).map(|_| opened()).find(|(_, took)| *took < A_FRAME).unwrap_or_else(opened);
    assert!(took < A_FRAME, "{took:?} for one frame of it");
    let shown = w.hands.page.readings().into_iter().filter(|r| r.value.starts_with("What part ")).count();
    assert!(shown < 60, "{shown} of its lines were laid out");
    w.hands.app.scrolls.insert(PAGE.into(), 1e9);
    for _ in 0..4 {
        w.settled();
        w.hands.app.scrolls.insert(PAGE.into(), 1e9);
    }
    w.hands.lay_out();
    assert!(w.says("Part 29999"), "{:?}", w.said());
}

#[test]
fn a_phone_goes_from_the_shelves_to_a_document_and_back() {
    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625, 30);
    assert!(w.says("This deck") && !w.says("Everything Ai knows."));
    w.tap("world:library:doc:ai/guides/d-b.md");
    until(&mut w, "the document", |x| x.library.opened.is_some());
    assert!(w.says("Before the first part.") && !w.says("This deck"));
    w.tap("world:library:contents");
    assert!(w.says("Contents"));
    let names: Vec<String> = w.hands.page.presses().into_iter().map(|(p, _)| p.name.clone()).collect();
    let part = names.iter().filter(|n| n.starts_with("world:library:part:")).nth(3).expect("a part").clone();
    w.tap(&part);
    w.settled();
    assert!(at(&w) > 0 && w.says("Part 2"));
    assert!(!w.hands.page.presses().iter().any(|(p, _)| p.name.starts_with("world:library:part:")), "put away");
    w.tap("world:library:back");
    assert!(w.says("This deck"));
}

#[test]
fn it_reads_the_folder_again_each_time_it_comes_in_sight_and_asks_for_no_frame_at_rest() {
    let mut w = desk(1);
    put(&w, "ai/webs/w1.md", b"# The web\n");
    w.settled();
    assert!(w.says("4 documents"));
    on(&mut w, |x, _| x.desk.apply(&DeskOp::Minimise("library".into())));
    w.settled();
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Library.app()));
    until(&mut w, "the new one", |x| x.library.catalog.docs.len() == 5);
    w.settled();
    let was = w.hands.page.readings().len();
    let wakes = w.hands.shell.wakes(&w.hands.app, w.hands.clock).expect("the clock");
    assert!(wakes > w.hands.clock, "at rest it waits for the taskbar's clock: {wakes}");
    w.settled();
    assert_eq!(w.hands.page.readings().len(), was);
}

/// What a script may read of it is what it lists: a path of a script's own is nobody's.
#[test]
fn a_script_reads_what_is_listed_and_no_path_of_its_own() {
    let mut w = desk(2);
    let code = r"
      print(ygo.knowledge.list().map(function (d) { return d.path; }).join(' '));
      print(ygo.knowledge.read('ai/guides/d-a.md').text.indexOf('Fired once.') > 0);
      ['ai/credentials.json', 'secrets/keys.json', '../data/secrets/keys.json', 'ai/../secrets/keys.json',
       '/etc/passwd', 'ai/guides', 'world', 'ai/guides/D-A.md', 'ai//guides/d-a.md'].forEach(function (p) {
        var said; try { var r = ygo.knowledge.read(p); said = r ? 'READ' : 'none'; } catch (e) { said = 'refused'; }
        print(p + ' ' + said);
      });
      print(ygo.knowledge.search('lantern').filter(function (h) { return /secret|cred/.test(JSON.stringify(h)); }).length);";
    on(&mut w, |x, app| x.run(app, None, Some(code), Some("js"), 30, YOU)).expect("begun");
    until(&mut w, "its end", |x| x.running().is_none());
    let said = on(&mut w, |x, _| {
        let out = x.terminal.iter().filter(|l| matches!(l.kind, LineKind::Out | LineKind::Err));
        out.map(|l| l.text.clone()).collect::<Vec<_>>()
    });
    assert_eq!(said[0].split(' ').count(), 4, "{said:?}");
    assert!(!said[0].contains("credentials") && !said[0].contains("secret"));
    assert_eq!(said[1], "true");
    assert_eq!(said.len(), 2 + 9 + 1, "{said:?}");
    assert!(said[2..11].iter().all(|line| line.ends_with(" none") || line.ends_with(" refused")), "{said:?}");
    assert_eq!(said[11], "0");
}

/// A file whose letters are cut by what is read at once is read whole, and one that is not text is read as Java reads it.
#[test]
fn a_document_s_letters_are_whole_wherever_a_piece_of_it_ends() {
    let mut w = desk(1);
    // Three bytes a letter: no piece of a power of two ends between two of them.
    let long = "\u{4e16}\u{1f3ee}a".repeat(60_000);
    put(&w, "ai/decks/d-b.md", long.as_bytes());
    open(&mut w, "ai/decks/d-b.md");
    let text = |w: &mut Window| on(w, |x, _| x.library.opened.as_ref().map(|o| o.text.clone())).expect("open");
    assert!(text(&mut w) == long, "every letter of it");
    let mut odd = "x".repeat(65_535).into_bytes();
    odd.extend([0xE4, 0xB8]);
    odd.extend(b"y\xFFz\xE4");
    put(&w, "ai/guides/d-b.md", &odd);
    open(&mut w, "ai/guides/d-b.md");
    assert_eq!(text(&mut w), neue_core::kotlin::decode_to_string(&odd));
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_folder_is_no_document() {
    let mut w = desk(1);
    let out = w.dir.path().join("outside.md");
    std::fs::write(&out, "a lantern outside").expect("written");
    let root = w.hands.app.folder.clone().expect("a folder");
    let inside = root.file_path("ai/guides/d-b.md").expect("inside").with_file_name("d-c.md");
    std::os::unix::fs::symlink(&out, inside).expect("a link");
    on(&mut w, |x, app| x.library.refresh(app, Vec::new(), Vec::new()));
    w.click("world:library:shelf:3");
    w.settled();
    on(&mut w, |x, app| x.library.search(app, "outside"));
    found(&mut w);
    let (listed, hits) =
        on(&mut w, |x, _| (x.library.catalog.docs.iter().any(|d| d.path.ends_with("d-c.md")), x.library.hits.len()));
    assert_eq!((listed, hits), (false, 0));
    assert_eq!(on(&mut w, |x, _| x.library.shelf), neue_core::ai::library::library_catalog::Shelf::Everything);
}

#[test]
fn every_part_says_what_it_does() {
    let mut w = desk(2);
    assert_eq!(
        w.does("world:library:"),
        [
            "shelf:0",
            "shelf:1 | Show",
            "shelf:2 | Show",
            "shelf:3 | Show",
            "deck | Choose the deck",
            "doc:ai/guides/d-b.md | Read",
            "doc:ai/decks/d-b.md | Read"
        ]
    );
    open(&mut w, "ai/guides/d-b.md");
    assert_eq!(
        w.does("world:library:"),
        [
            "shelf:0",
            "shelf:1 | Show",
            "shelf:2 | Show",
            "shelf:3 | Show",
            "deck | Choose the deck",
            "doc:ai/guides/d-b.md | Read",
            "doc:ai/decks/d-b.md | Read",
            "edit",
            "part:0 | Go to it",
            "part:33 | Go to it",
            "part:124 | Go to it"
        ]
    );
}

#[test]
fn the_search_is_worked_as_every_field_is() {
    let mut w = desk(3);
    w.works_as_a_field("world:field:library");
    found(&mut w);
}

#[test]
fn a_document_read_before_is_there_at_once() {
    let mut w = desk(3);
    let paths: Vec<String> = w
        .hands
        .page
        .presses()
        .into_iter()
        .filter_map(|(press, _)| press.name.strip_prefix("world:library:doc:").map(str::to_string))
        .collect();
    let [first, second, ..] = &paths[..] else { panic!("too few: {paths:?}") };
    on(&mut w, |x, app| {
        let doc =
            |x: &Worlds, path: &str| x.library.shelved().into_iter().find(|d| d.path == path).expect("it is there");
        let (a, b) = (doc(x, first), doc(x, second));
        x.library.open(app, &a, None);
        x.library.open(app, &b, None);
        assert!(x.library.opened.is_none(), "neither was read before");
    });
    until(&mut w, "the second", |x| x.library.opened.as_ref().is_some_and(|o| o.doc.path == *second));
    on(&mut w, |x, app| {
        let a = x.library.shelved().into_iter().find(|d| d.path == *first).expect("it is there");
        x.library.open(app, &a, None);
    });
    until(&mut w, "the first", |x| x.library.opened.as_ref().is_some_and(|o| o.doc.path == *first));
    w.hands.app.with(|x: &mut Worlds, app| {
        let b = x.library.shelved().into_iter().find(|d| d.path == *second).expect("it is there");
        x.library.open(app, &b, None);
        assert!(x.library.opened.as_ref().is_some_and(|o| o.doc.path == *second), "it waits for nothing");
    });
}

/// What a World shows came from Ai or from outside the app: a card it names opens by a press, on every form and with Ai off
/// too, and nothing else in it is pressed or done.
#[test]
fn a_card_named_in_a_document_opens_by_a_press_and_nothing_else_in_it_does() {
    for (form, size, density) in [(Form::Desk, (1366, 768), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        for on_show in [true, false] {
            let mut w = over(form, size, density, 1);
            w.hands.app.update_settings(|s| s.ai.enabled = on_show);
            let name = w.hands.app.builder.cards.by_id(CardId(900_000_001)).expect("a card").name.clone();
            let text = format!(
                "# Words\n\nHold [[{name}]], never [[Nobody's Card]].\n\n\
                 [Press me](https://example.com/a) and https://example.com/b, `run_action`.\n\n\
                 ```js\nduel.draw(1)\n```\n"
            );
            put(&w, "ai/guides/d-b.md", text.as_bytes());
            open(&mut w, "ai/guides/d-b.md");
            assert!(w.mentions("Press me") && w.mentions("Nobody's Card"), "{:?}", w.said());
            assert_eq!(w.hands.app.desk.viewing, None, "reading it opens nothing");
            assert!(!w.does("").iter().any(|one| one.contains("http") || one.contains("Press me")));
            // The badge is the bar's own, on a phone.
            let does: Vec<_> = w.does("ai:").into_iter().filter(|one| !one.starts_with("badge")).collect();
            // Its small picture and its name, and either opens it.
            assert_eq!(does, ["card:900000001 | Open"; 2], "{form:?}, Ai {on_show}");
            w.click("ai:card:900000001");
            assert_eq!(w.hands.app.desk.viewing, Some(CardId(900_000_001)), "{form:?}, Ai {on_show}");
        }
    }
}
