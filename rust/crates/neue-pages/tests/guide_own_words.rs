//! What becomes of a person's own words in a guide when it is updated: the press alone, and each way Ai writes on it.

use neue_pages_common as common;

use std::fs;

use common::mapper::asked;
use common::window::Window;
use neue_core::ai::chat::{AiSession, ChatTurn};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::own_words;
use neue_pages::builder::Form;
use neue_pages::reader::editing::{self, Place};
use neue_pages::reader::editors::TextEditor;
use neue_pages::reader::page;
use neue_pages::reader::shelf::Books;
use neue_pages::shell::PageId;
use neue_pages::tools::Host;

/// A paragraph the length Ai's own have to be.
fn long(first: &str) -> String {
    format!("{first}, and let them spend what they have before the first lamp of the turn is shown to them.")
}

fn text(id: &str, words: &str) -> String {
    format!(r#"{{"type":"text","id":"{id}","text":"{words}"}}"#)
}

fn chapter(heading: &str, blocks: &[String]) -> String {
    format!(
        r#"{{"id":"lamps","title":"The lamps","summary":"How they are lit.","sections":[{{"id":"s","title":"{heading}","blocks":[{}]}}]}}"#,
        blocks.join(",")
    )
}

struct Guide {
    w: Window,
    deck: String,
}

impl Guide {
    /// A chapter as Ai wrote it, and then the person's hand in the reader: one paragraph changed, one gone on with, the heading another.
    fn changed_by_hand() -> Self {
        let mut w = Window::desk(PageId::Builder);
        let deck = w.kept()[0].entry.id.clone();
        assert!(!asked(&mut w, "open_deck", &format!(r#"{{"deck_id":"{deck}"}}"#)).0);
        let mut guide = Guide { w, deck };
        let blocks = ["One lamp", "Two lamps", "Three lamps"].map(long);
        let blocks: Vec<String> = blocks.iter().enumerate().map(|(i, t)| text(&format!("b{}", i + 1), t)).collect();
        let (refused, said) =
            guide.calls(&format!(r#"{{"action":"write_chapter","chapter":{}}}"#, chapter("How", &blocks)));
        assert!(!refused, "{said}");
        guide.types("b1", "text", "My own way: no lamp at all.");
        guide.types("b2", "text", &format!("{}\n\nMine: I light the third first.", long("Two lamps")));
        guide.types("", "title", "My heading");
        assert_eq!(guide.mine(), [true; 3]);
        guide
    }

    fn calls(&mut self, input: &str) -> (bool, String) {
        asked(&mut self.w, "reader_guide", input)
    }

    fn file(&self) -> String {
        let path = format!("data/ai/{}", guide_book::path(&self.deck));
        fs::read_to_string(self.w.dir.path().join(path)).expect("the guide")
    }

    fn book(&self) -> GuideBook {
        guide_book::read(Some(&self.file())).expect("a guide")
    }

    /// As the reader's own dialog saves it.
    fn types(&mut self, block: &str, part: &str, words: &str) {
        let place = Place { chapter: "lamps".into(), section: "s".into(), block: block.into(), ..Place::default() };
        let edit = editing::edit_at(&self.book(), &place).expect("words to write in");
        editing::save_text(&self.w.hands.app, &self.deck, &edit, &vec![(part.into(), words.into())]).expect("saved");
    }

    /// Whether the changed paragraph, the added words and the heading are still there.
    fn mine(&self) -> [bool; 3] {
        let file = self.file();
        ["My own way", "Mine: I light", "My heading"].map(|own| file.contains(own))
    }

    fn base(&mut self) -> String {
        let (_, read) = self.calls(r#"{"action":"read_chapter","id":"lamps"}"#);
        read.split(r#""base":""#).nth(1).and_then(|rest| rest.split('"').next()).expect("its base").to_string()
    }
}

/// What the person saves in the reader is noted as theirs, and not what they left as it was.
#[test]
fn what_is_saved_in_the_reader_is_noted_as_the_persons() {
    let g = Guide::changed_by_hand();
    let own = fs::read_to_string(g.w.dir.path().join(format!("data/ai/{}", own_words::path(&g.deck)))).expect("noted");
    let own = own_words::read(Some(&own)).expect("reads").standing(&g.book());
    let said: Vec<(String, usize)> = own.iter().map(|w| (w.spot.key(), w.texts.len())).collect();
    assert_eq!(said, [("section:s".to_string(), 1), ("block:b1".to_string(), 1), ("block:b2".to_string(), 1)]);
}

/// *Update* asks, and writes nothing: not when it is pressed, and not when it goes on to Ai.
#[test]
fn update_changes_nothing_by_itself() {
    let mut g = Guide::changed_by_hand();
    let before = g.file();
    page::open(&mut g.w.hands.app, None);
    g.w.settled();
    for press in [page::UPDATE, "review:write"] {
        g.w.click(press);
        g.w.settled();
        assert_eq!(g.file(), before, "{press}");
    }
}

/// What holds the person's words whoever asks: a chapter without them and an outline without their chapter take nothing out.
#[test]
fn a_persons_words_are_never_left_out_unsaid() {
    let mut g = Guide::changed_by_hand();
    let base = g.base();
    let without = chapter("My heading", &[text("b3", &long("Three lamps"))]);
    let (refused, said) = g.calls(&format!(r#"{{"action":"write_chapter","base":"{base}","chapter":{without}}}"#));
    assert!(refused && said.contains("My own way") && g.mine() == [true; 3], "{said}");
    let (refused, said) = g.calls(r#"{"action":"set_outline","chapters":[{"title":"Another","summary":"Soon."}]}"#);
    assert!(!refused && g.mine() == [true; 3], "{said}");
}

/// The chapter written again under the same ids, every word of it another.
fn anew() -> String {
    let blocks = ["First lamp", "Second lamp", "Third lamp"].map(long);
    let blocks: Vec<String> = blocks.iter().enumerate().map(|(i, t)| text(&format!("b{}", i + 1), t)).collect();
    chapter("How they burn", &blocks)
}

/// Whoever writes: the person's words stand, the rest goes in, Ai is told which, and each change waits with both texts for their yes.
#[test]
fn ais_writing_leaves_a_persons_words_and_asks() {
    for action in ["write_chapter", "revise_prose"] {
        let mut g = Guide::changed_by_hand();
        let base = g.base();
        // Reviewer B's: whatever a model says they asked for, and whatever they said, their words are changed by their press alone.
        let session = AiSession {
            turns: vec![ChatTurn::user("Update the guide for the new list.", None, 1, Vec::new())],
            deck_id: Some(g.deck.clone()),
            ..AiSession::new("conv-1")
        };
        g.w.hands.app.with(|host: &mut Host, _| host.talk.session = Some(session));
        let call = format!(r#"{{"action":"{action}","base":"{base}","chapter":{}}}"#, anew());
        let (refused, said) = g.calls(&call);
        assert!(!refused && said.contains("the person wrote it themselves: s, b1, b2."), "{said}");
        assert!(g.mine() == [true; 3] && g.file().contains("Third lamp"), "{}", g.file());
        g.w.settled();
        assert!(g.w.mentions("left 3 passages of yours as they were."), "{:?}", g.w.said());
    }
}

#[test]
fn a_block_or_a_chapter_with_their_words_is_not_changed_or_taken_out() {
    let mut g = Guide::changed_by_hand();
    let one =
        format!(r#"{{"action":"replace_block","id":"lamps","block":"b1","with":{}}}"#, text("b1", &long("First lamp")));
    for call in [&*one, r#"{"action":"remove_chapter","id":"lamps"}"#, r#"{"action":"remove_chapter","id":"lamps"}"#] {
        let (refused, said) = g.calls(call);
        assert!(!refused && said.contains("the person wrote it themselves") && g.mine() == [true; 3], "{said}");
    }
    // A block, and the chapter once, though it was tried twice.
    g.w.settled();
    assert!(g.w.mentions("left 2 passages of yours as they were."), "{:?}", g.w.said());
    // Ai is told as it reads, and not of a guide that has none of the person's.
    let (_, read) = g.calls(r#"{"action":"read_chapter","id":"lamps"}"#);
    assert!(
        read.contains("The person wrote these words themselves") && read.contains("- [b1] \u{201c}My own way"),
        "{read}"
    );
    assert!(g.calls(r#"{"action":"outline"}"#).1.contains("- [s] \u{201c}My heading\u{201d}"));
    fs::remove_file(g.w.dir.path().join(format!("data/ai/{}", own_words::path(&g.deck)))).expect("gone");
    assert!(!g.calls(r#"{"action":"read_chapter","id":"lamps"}"#).1.contains("The person wrote these"));
}

/// Reviewer B's: Ai brings an earlier version back, or writes their own older wording again. Their newest stands all the same, and is asked about.
#[test]
fn a_persons_older_words_do_not_take_their_newest() {
    let older = "My own way: no lamp at all.";
    for action in ["restore_chapter", "replace_block"] {
        let mut g = Guide::changed_by_hand();
        // A write of Ai's beside them, before which the chapter is kept as it is.
        let other = format!(
            r#"{{"action":"replace_block","id":"lamps","block":"b3","with":{}}}"#,
            text("b3", &long("Third lamp"))
        );
        assert!(!g.calls(&other).0);
        g.types("b1", "text", "My newest way: one lamp after all.");
        let base = g.base();
        let call = if action == "restore_chapter" {
            format!(r#"{{"action":"restore_chapter","id":"lamps","version":1,"base":"{base}"}}"#)
        } else {
            format!(r#"{{"action":"replace_block","id":"lamps","block":"b1","with":{}}}"#, text("b1", older))
        };
        let (refused, said) = g.calls(&call);
        assert!(!refused && said.contains("the person wrote it themselves: b1."), "{action}: {said}");
        assert!(g.file().contains("My newest way") && !g.file().contains(older), "{action}: {}", g.file());
    }
}

/// Their yes puts Ai's words there, and taking it back theirs; what another hand wrote there since stays.
#[test]
fn a_persons_yes_puts_ais_words_in_and_back() {
    let mut g = Guide::changed_by_hand();
    let one =
        format!(r#"{{"action":"replace_block","id":"lamps","block":"b1","with":{}}}"#, text("b1", &long("First lamp")));
    g.calls(&one);
    g.w.settled();
    let press = |g: &mut Guide, what: &str| {
        let named = g.w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with(what));
        g.w.click(&named.unwrap_or_else(|| panic!("no {what}: {:?}", g.w.said())));
        g.w.settled();
    };
    g.w.hands.app.update_settings(|s| {
        (s.ai.enabled, s.ai.panel_open) = (true, true);
        s.ai.connections =
            vec![neue_core::kotlinx::constant(r#"{"id":"c1","provider":"ollama","label":"Lamp","model":"paper"}"#)];
    });
    g.w.settled();
    press(&mut g, "ai:tray");
    assert!(g.w.mentions("Yours: \u{201c}My own way: no lamp at all.\u{201d}"), "{:?}", g.w.said());
    assert!(g.w.mentions("In its place: \u{201c}First lamp"), "{:?}", g.w.said());
    press(&mut g, "tray:yes:");
    assert!(g.file().contains("First lamp") && g.mine() == [false, true, true], "{}", g.file());
    press(&mut g, "tray:back:");
    assert!(!g.file().contains("First lamp") && g.mine() == [true; 3], "{}", g.file());
    // Changed there again by themselves: a yes to what they were shown changes nothing.
    g.types("b1", "text", "My own way, said better.");
    press(&mut g, "tray:yes:");
    assert!(g.file().contains("My own way, said better."), "{}", g.file());
}

/// The file that says whose the words are does not read: nothing is written, and that is said.
#[test]
fn whose_words_they_are_not_known_nothing_is_written() {
    for broken in ["{", r#"{"version":9,"texts":{}}"#] {
        let mut g = Guide::changed_by_hand();
        fs::write(g.w.dir.path().join(format!("data/ai/{}", own_words::path(&g.deck))), broken).expect("written");
        let before = g.file();
        let (refused, said) = g.calls(r#"{"action":"set_front","title":"Another"}"#);
        assert!(refused && said.contains("cannot be read by this version") && g.file() == before, "{said}");
    }
}

/// Shown by the person's own press and not before: *Yours* at each passage of theirs, the way to let go of one, and the way to take one of Ai's. It
/// stays on for the next time, and *Update* says how many there are.
#[test]
fn the_reader_shows_what_is_the_persons_once_asked() {
    let mut g = Guide::changed_by_hand();
    let open = |g: &mut Guide| {
        let deck = g.deck.clone();
        g.w.hands.app.with(|books: &mut Books, _| books.landing.insert(deck, "b1".into()));
        page::open(&mut g.w.hands.app, None);
        g.w.settled();
    };
    let yours = |g: &Guide| g.w.said().iter().filter(|said| *said == "Yours").count();
    open(&mut g);
    assert_eq!(yours(&g), 0, "{:?}", g.w.said());
    g.w.click(page::UPDATE);
    assert!(g.w.says("3 passages are marked as yours."), "{:?}", g.w.said());
    g.w.click("reader:own-shown");
    g.w.settled();
    assert_eq!(yours(&g), 3, "{:?}", g.w.said());
    // Let go of, it is Ai's to change; and one of Ai's is theirs by their word.
    let over = |g: &mut Guide, block: &str| {
        let at = g.w.hands.page.targets("reader:marks:").into_iter().find(|(name, _)| name.ends_with(block));
        let r = at.unwrap_or_else(|| panic!("no {block}")).1;
        g.w.point((r[0] + 20.0, r[1] + 10.0));
        g.w.settled();
    };
    over(&mut g, "b1");
    g.w.click("reader:free:block:b1");
    g.w.settled();
    assert_eq!(yours(&g), 2);
    over(&mut g, "b3");
    g.w.click("reader:mine:block:b3");
    g.w.settled();
    assert_eq!(yours(&g), 3);
    g.w.hands.app.close_dialog();
    let blocks = ["First lamp", "Second lamp", "Third lamp"].map(long);
    for (i, words) in blocks.iter().enumerate() {
        let id = format!("b{}", i + 1);
        g.calls(&format!(r#"{{"action":"replace_block","id":"lamps","block":"{id}","with":{}}}"#, text(&id, words)));
    }
    let file = g.file();
    let held = !file.contains("Second lamp") && !file.contains("Third lamp");
    assert!(file.contains("First lamp") && held, "{file}");
    // The chapter whole, by one press at its heading, and let go of by one.
    open(&mut g);
    let all = |g: &mut Guide, press: &str| {
        over(g, "lamps");
        g.w.click(press);
        g.w.settled();
        yours(g)
    };
    assert_eq!(all(&mut g, "reader:mine:all:chapter:lamps"), 5, "{:?}", g.w.said());
    assert_eq!(all(&mut g, "reader:free:all:chapter:lamps"), 0, "{:?}", g.w.said());
    assert_eq!(all(&mut g, "reader:mine:all:chapter:lamps"), 5, "{:?}", g.w.said());
    g.w.hands.app.close_dialog();
    // As it was left, the next time.
    open(&mut g);
    assert_eq!(yours(&g), 5, "{:?}", g.w.said());
}

/// A chapter Ai wrote over, and one it took out, by the person's own press: found in the guide's tools, read, put back, and that taken back too.
#[test]
fn a_person_puts_a_chapter_back_without_ai() {
    let mut g = Guide::changed_by_hand();
    fs::remove_file(g.w.dir.path().join(format!("data/ai/{}", own_words::path(&g.deck))))
        .expect("written by Ai as it was before");
    let base = g.base();
    let (refused, said) = g.calls(&format!(r#"{{"action":"write_chapter","base":"{base}","chapter":{}}}"#, anew()));
    assert!(!refused && g.mine() == [false; 3], "{said}");
    g.w.hands.app.update_settings(|s| s.ai.enabled = false);
    let press = |g: &mut Guide, what: &str| {
        let named = g.w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with(what));
        g.w.click(&named.unwrap_or_else(|| panic!("no {what}: {:?}", g.w.said())));
        g.w.settled();
    };
    page::open(&mut g.w.hands.app, None);
    g.w.settled();
    // From Update as well, where somebody looks who has just seen a chapter change.
    press(&mut g, page::UPDATE);
    press(&mut g, "reader:earlier");
    assert!(g.w.mentions("before it was written again"), "{:?}", g.w.said());
    press(&mut g, "earlier:read:");
    let (back, goes) = ("My own way: no lamp at all.", long("First lamp"));
    assert!(g.w.says("Comes back") && g.w.says(back) && g.w.says("Goes, and is kept here") && g.w.says(&goes));
    press(&mut g, "earlier:put:");
    assert!(g.mine() == [true; 3] && !g.file().contains("First lamp"), "{}", g.file());
    assert!(
        g.w.says("\u{201c}The lamps\u{201d} is back. What stood there is the newest version here."),
        "{:?}",
        g.w.said()
    );
    // The newest is what stood there, so this too is taken back.
    press(&mut g, "earlier:put:");
    assert!(g.mine() == [false; 3] && g.file().contains("First lamp"), "{}", g.file());
    press(&mut g, "earlier:close");
    g.w.hands.app.close_dialog();
    // Taken out, it is there by its title, and comes back.
    g.w.hands.app.update_settings(|s| s.ai.enabled = true);
    assert!(!g.calls(r#"{"action":"remove_chapter","id":"lamps"}"#).0 && !g.file().contains("First lamp"));
    page::open(&mut g.w.hands.app, None);
    g.w.settled();
    press(&mut g, page::TOOLS);
    press(&mut g, "reader:earlier");
    assert!(g.w.says("The lamps \u{b7} taken out"), "{:?}", g.w.said());
    press(&mut g, "earlier:put:");
    assert!(g.file().contains("First lamp"), "{}", g.file());
    press(&mut g, "earlier:read:");
    assert!(g.w.says("The chapter stands as it was then."), "{:?}", g.w.said());
    press(&mut g, "earlier:close");
    g.w.hands.app.close_dialog();
    // Reviewer B's: no word differs, and it is said what may.
    let at = g.w.dir.path().join(format!("data/ai/{}", guide_book::path(&g.deck)));
    let mut other = g.book();
    other.chapters[0].sections[0].blocks.0.reverse();
    fs::write(&at, guide_book::write(&other).expect("written")).expect("kept");
    page::open(&mut g.w.hands.app, None);
    g.w.settled();
    press(&mut g, page::TOOLS);
    press(&mut g, "reader:earlier");
    press(&mut g, "earlier:read:");
    assert!(g.w.mentions("Its words are as they stand now."), "{:?}", g.w.said());
}

/// A paragraph's editor takes what is typed as soon as it is open, at its end; on a phone it waits for a finger, whose keyboard covers what is read.
#[test]
fn a_paragraphs_editor_is_typed_into_as_it_opens() {
    for (form, typed) in [(Form::Desk, true), (Form::Phone { tall: true }, false)] {
        let mut g = Guide::changed_by_hand();
        let place = Place { chapter: "lamps".into(), section: "s".into(), block: "b1".into(), ..Place::default() };
        let edit = editing::edit_at(&g.book(), &place).expect("words to write in");
        g.w.hands.app.builder.form = form;
        let editor = TextEditor::new(&g.w.hands.app, &g.deck, edit);
        g.w.hands.app.open_dialog(editor);
        g.w.settled();
        g.w.typed(" And again.");
        assert_eq!(g.w.says("My own way: no lamp at all. And again."), typed, "{:?}", g.w.said());
    }
}
