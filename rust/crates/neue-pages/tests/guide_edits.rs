//! What a hand's own edit of a guide writes, and what it leaves alone, by Kotlin's tests' own names: `GuideTextEditTest`,
//! `KeyTaglineSaveTest`, `GuideHomeSaveTest` and `GuideHomePageTest`. Every card and guide here is made up.

use neue_pages_common as common;

use neue_core::ai::report::book::book_flow::{BookFlow, Decks, Known, Scroll};
use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::book_marks::BookMarks;
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::guide_book::{self, Block, GuideBook};
use neue_core::ai::report::book::guide_card_links::GuideCardLinks;
use neue_core::ai::report::book::guide_home::{self, GuideHome};
use neue_core::ai::report::book::guide_reading_html::Reading;
use neue_core::ai::report::book::ink::Op;
use neue_core::ai::report::book::key_tagline::{self, KeyTagline};
use neue_core::json::{self, Element};
use neue_core::kotlinx::constant;
use neue_pages::reader::editing::{self, Edit, Place};
use neue_pages::reader::layout::cover_grid;
use neue_pages::reader::{home, home_page, shelf, type_of_books};
use neue_pages::scene;
use neue_pages::shell::App;
use neue_profile::DataRoot;
use neue_store::guide_art::Files;
use tempfile::TempDir;

const RAW: &str = r#"{
    "title":"Guide", "futureRoot":true, "updatedAt":50,
    "chapters":[{"title":"Chapter","sections":[{"title":"Section","blocks":[
      {"type":"text","id":"words","text":"Old paragraph","futureValue":"Keep"},
      {"type":"callout","id":"aside","kind":"note","text":"An aside"},
      {"type":"cards","id":"notes","cards":[{"card":"One","copies":3,"note":"Old note"},{"card":"Two"}]},
      {"type":"future","data":{"new":true}}
    ]}]}]
}"#;

/// The app over a data folder of its own.
struct Desk {
    app: App,
    _dir: TempDir,
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let mut app = common::scene();
        app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        let desk = Desk { app, _dir: dir };
        desk.write(RAW);
        desk
    }

    fn path() -> String {
        guide_book::path("deck")
    }

    fn write(&self, text: &str) {
        shelf::write(&self.app, &Self::path(), text).expect("written");
    }

    fn raw(&self) -> String {
        shelf::read(&self.app, &Self::path()).expect("the guide's file")
    }

    fn book(&self) -> GuideBook {
        guide_book::read(Some(&self.raw())).expect("a guide").with_ids()
    }

    fn edit(&self, place: &Place) -> Edit {
        editing::edit_at(&self.book(), place).expect("words to write in")
    }

    fn save(&self, edit: &Edit, draft: &[(&str, &str)]) -> Result<(), String> {
        let draft = draft.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
        editing::save_text(&self.app, "deck", edit, &draft)
    }

    fn blocks(&self) -> Vec<Block> {
        self.book().chapters[0].sections[0].blocks.0.clone()
    }
}

fn at(block: &str) -> Place {
    Place { chapter: "chapter".into(), section: "chapter/section".into(), block: block.into(), ..Place::default() }
}

fn root(text: &str) -> json::Object {
    json::parse_strict(text).expect("JSON").as_object().expect("an object").clone()
}

#[test]
fn a_first_draft_can_start_with_style_but_never_replace_an_unreadable_guide() {
    let desk = Desk::new();
    let path = guide_book::path("new");
    let style = Place { style: true, ..Place::default() };
    let mut fresh = editing::edit_at(&constant(r#"{"title":"New"}"#), &style).expect("a style to write");
    fresh.begins = Some("New".into());
    let voice = vec![("writingStyle".to_string(), "Explain my play.".to_string())];
    editing::save_text(&desk.app, "new", &fresh, &voice).expect("saved");
    let saved = guide_book::read(shelf::read(&desk.app, &path).as_deref()).expect("a guide");
    assert!(saved.chapters.is_empty());
    assert_eq!((saved.title.as_str(), saved.writing_style.as_str()), ("New", "Explain my play."));
    shelf::write(&desk.app, &path, "{broken").expect("written");
    assert!(editing::save_text(&desk.app, "new", &fresh, &voice).is_err());
    assert_eq!(shelf::read(&desk.app, &path).as_deref(), Some("{broken"));
}

#[test]
fn writing_style_is_private_to_the_book_and_concurrent_edits_need_review() {
    let desk = Desk::new();
    let place = Place { style: true, ..Place::default() };
    let original = desk.edit(&place);
    desk.save(&original, &[("writingStyle", "Pilot first.")]).expect("saved");
    assert_eq!((desk.book().writing_style.as_str(), desk.book().title.as_str()), ("Pilot first.", "Guide"));
    assert!(desk.save(&original, &[("writingStyle", "Different voice")]).is_err());
    let long = "Keep the opening personal.\n".repeat(700) + "End with the original line.";
    desk.save(&desk.edit(&place), &[("writingStyle", &long)]).expect("saved");
    assert_eq!(desk.book().writing_style, long);
    assert_eq!(desk.edit(&place).parts[0].value, long);
    desk.save(&desk.edit(&place), &[("writingStyle", "")]).expect("saved");
    assert_eq!(desk.book().writing_style, "");
    assert!(desk.raw().contains("futureValue"));
}

#[test]
fn editing_a_paragraph_keeps_the_other_device_s_label_and_unknown_data() {
    let desk = Desk::new();
    let base = desk.edit(&at("words"));
    desk.save(&base, &[("label", "Elsewhere")]).expect("saved");
    desk.save(&base, &[("text", "First.\n\n**Then** [[One]]."), ("label", "")]).expect("saved");
    assert!(desk.book().updated_at > 50);
    let blocks = desk.blocks();
    let Block::Text(words) = &blocks[0] else { panic!("not words: {:?}", blocks[0]) };
    assert_eq!((words.text.as_str(), words.label.as_str()), ("First.\n\n**Then** [[One]].", "Elsewhere"));
    assert!(matches!(blocks.last(), Some(Block::Unknown(_))));
    let raw = desk.raw();
    assert!(["futureRoot", "futureValue", "\"data\""].iter().all(|kept| raw.contains(kept)), "{raw}");
}

#[test]
fn title_changes_persist_implicit_ids_and_keep_other_open_editors_valid() {
    let desk = Desk::new();
    let chapter = desk.edit(&Place { chapter: "chapter".into(), ..Place::default() });
    let section = desk.edit(&at(""));
    let callout = desk.edit(&at("aside"));
    desk.save(&chapter, &[("title", "New chapter"), ("summary", "A summary")]).expect("saved");
    desk.save(&section, &[("title", "New section")]).expect("saved");
    desk.save(&callout, &[("text", "New note")]).expect("saved");
    let book = desk.book();
    let kept = &book.chapters[0];
    assert_eq!([&kept.id, &kept.title, &kept.summary], ["chapter", "New chapter", "A summary"]);
    assert_eq!([&kept.sections[0].id, &kept.sections[0].title], ["chapter/section", "New section"]);
    let Block::Callout(aside) = &kept.sections[0].blocks.0[1] else { panic!("not a callout") };
    assert_eq!([&aside.text, &aside.kind, &aside.id], ["New note", "note", "aside"]);
}

#[test]
fn concurrent_replacement_deletion_and_unparseable_data_are_never_overwritten() {
    let desk = Desk::new();
    let base = desk.edit(&at("words"));
    let elsewhere = [
        RAW.replace("Old paragraph", "Another device"),
        RAW.replace("words", "new-id"),
        RAW.replace("\"type\":\"text\"", "\"type\":\"callout\""),
        "not a guide".to_string(),
    ];
    for incoming in elsewhere {
        desk.write(&incoming);
        assert!(desk.save(&base, &[("text", "Own text")]).is_err(), "{incoming}");
        assert_eq!(desk.raw(), incoming);
    }
    desk.write(RAW);
    assert!(desk.save(&base, &[("text", "  ")]).is_err());
    assert_eq!(desk.raw(), RAW);
}

#[test]
fn a_card_s_note_follows_its_card_after_reordering_and_never_changes_the_count() {
    let desk = Desk::new();
    let base = desk.edit(&Place { card: "One".into(), ..at("notes") });
    desk.write(&RAW.replace(
        r#"{"card":"One","copies":3,"note":"Old note"},{"card":"Two"}"#,
        r#"{"card":"Two","note":"Saved elsewhere"},{"card":"One","copies":2,"note":"Old note"}"#,
    ));
    desk.save(&base, &[("note", "New note"), ("copies", "1")]).expect("saved");
    let blocks = desk.blocks();
    let Block::CardNotes(notes) = &blocks[2] else { panic!("not notes: {:?}", blocks[2]) };
    let said: Vec<&str> = notes.cards.iter().map(|c| c.note.as_str()).collect();
    assert_eq!(said, ["Saved elsewhere", "New note"]);
    assert_eq!(notes.cards[1].copies, 2);
    assert!(editing::edit_at(&desk.book(), &Place { card: "Gone".into(), ..at("notes") }).is_none());
}

#[test]
fn checklist_items_keep_their_order_and_independent_changes() {
    let desk = Desk::new();
    desk.write(&RAW.replace(
        r#"{"type":"callout","id":"aside","kind":"note","text":"An aside"}"#,
        r#"{"type":"checklist","id":"todo","items":["Read","Plan"]}"#,
    ));
    let todo = desk.edit(&at("todo"));
    desk.save(&todo, &[("items.0", "Draw")]).expect("saved");
    desk.save(&todo, &[("items.1", "Set"), ("title", "First turn")]).expect("saved");
    let blocks = desk.blocks();
    let Block::Checklist(list) = &blocks[1] else { panic!("not a checklist") };
    assert_eq!(list.title, "First turn");
    assert_eq!(list.items, ["Draw", "Set"]);
}

#[test]
fn reader_marks_keep_independent_changes_and_detect_same_block_conflicts() {
    let desk = Desk::new();
    let path = book_notes::path("deck");
    let none = book_notes::read(None);
    let incoming = none.note("words", "From desk", 1);
    shelf::write(&desk.app, &path, &book_notes::write(&incoming).expect("written")).expect("written");
    let save = |base: &BookNotes, next: &BookNotes| shelf::save_marks(&desk.app, "deck", base, next);
    save(&none, &none.highlight("aside", true, 2)).expect("saved");
    let now = shelf::marks(&desk.app, "deck");
    assert_eq!(now.of("words").map(|m| m.note.as_str()), Some("From desk"));
    assert_eq!(now.of("aside").map(|m| m.highlight), Some(true));
    assert!(save(&none, &none.note("words", "From phone", 3)).is_err());
    assert_eq!(shelf::marks(&desk.app, "deck"), now);
    shelf::write(&desk.app, &path, "Unreadable").expect("written");
    assert!(save(&none, &none.highlight("aside", true, 4)).is_err());
    assert_eq!(shelf::read(&desk.app, &path).as_deref(), Some("Unreadable"));
}

#[test]
fn an_edit_of_the_key_line_merges_with_newer_chapters_but_refuses_a_conflicting_cover() {
    let desk = Desk::new();
    let original: KeyTagline = constant("{}");
    let custom =
        KeyTagline { template: key_tagline::CUSTOM.into(), text: "Hands with an answer".into(), value: "50%".into() };
    let newer = r#"{"title":"Test","chapters":[{"id":"first","title":"Newest chapter"}],"newField":{"schema":7}}"#;
    desk.write(newer);
    editing::save_tagline(&desk.app, "deck", &original, &custom).expect("saved");
    let saved = desk.raw();
    let book = desk.book();
    assert_eq!(book.key_tagline, custom);
    assert_eq!(book.chapters[0].title, "Newest chapter");
    assert_eq!(root(&saved).get("newField"), root(newer).get("newField"));
    assert!(book.updated_at > 0);
    editing::save_tagline(&desk.app, "deck", &original, &custom).expect("the same again");
    assert_eq!(desk.raw(), saved);
    let none = KeyTagline { template: key_tagline::NONE.into(), ..original.clone() };
    assert!(editing::save_tagline(&desk.app, "deck", &original, &none).is_err());
    assert_eq!(desk.raw(), saved);
}

// ---- the home ----------------------------------------------------------------------------------------------------------

fn design(more: &str) -> GuideHome {
    constant(&format!(r#"{{"enabled":true,"artwork":"custom"{more}}}"#))
}

/// A home with a pack.
fn packed() -> GuideHome {
    design(&format!(
        r#","assetId":"{}","css":".home-extras .caption {{ font-weight: 500 }}","elements":"<p class=\"caption\">Board notes</p>""#,
        "a".repeat(64)
    ))
}

#[test]
fn a_tuner_s_import_round_trips_and_saving_merges_the_latest_chapters_and_tagline() {
    let desk = Desk::new();
    desk.write(
        r#"{"title":"Test","chapters":[{"id":"first","title":"Latest"}],"home":{"future":true},"experimental":1}"#,
    );
    let plain: KeyTagline = constant("{}");
    let tagline = KeyTagline { template: key_tagline::CUSTOM.into(), text: "An answer".into(), value: "42%".into() };
    editing::save_tagline(&desk.app, "deck", &plain, &tagline).expect("saved");
    let home = packed();
    let picks = "Art picks v2\r\n{\"prism\":72,\"motionMode\":\"follow\",\"custom\":{\"layers\":[1,2]}}";
    let finished = editing::with_picks(&home, picks).expect("picks");
    assert_eq!(finished.problem(), None);
    assert_eq!(guide_home::parse(&guide_home::write(&finished).expect("written")).as_ref(), Some(&finished));
    assert!(editing::with_picks(&home, "Art picks v2\n[1, 2]").is_err());
    let none: GuideHome = constant("{}");
    let deep = editing::with_picks(&home, r#"{"depth":161}"#).expect("an object");
    assert!(editing::save_home(&desk.app, "deck", &none, &deep).is_err());
    editing::save_home(&desk.app, "deck", &none, &finished).expect("saved");
    let (saved, now) = (desk.raw(), desk.book());
    assert_eq!((&now.home, &now.key_tagline), (&finished, &tagline));
    assert_eq!(now.chapters[0].title, "Latest");
    assert!(now.updated_at > 0);
    let kept = root(&saved);
    assert_eq!(kept.get("experimental"), root(r#"{"experimental":1}"#).get("experimental"));
    let future = kept.get("home").and_then(Element::as_object).and_then(|home| home.get("future").cloned());
    assert_eq!(future, root(r#"{"future":true}"#).get("future").cloned());
    editing::save_home(&desk.app, "deck", &none, &finished).expect("the same again");
    assert!(editing::save_home(&desk.app, "deck", &none, &home).is_err());
    assert_eq!(desk.raw(), saved);
    let bare = editing::with_picks(&finished, "").expect("none");
    editing::save_home(&desk.app, "deck", &finished, &bare).expect("saved");
    assert_eq!(desk.book().home, home);
}

fn many(home: GuideHome) -> GuideBook {
    let chapters: Vec<String> = (0..16)
        .map(|i| {
            format!(
                r#"{{"id":"chapter-{i}","title":"Rulings that change a play","summary":"Summary","sections":[
                {{"id":"section-{i}","title":"The one-lantern limit","blocks":[
                {{"type":"text","id":"topic-{i}","text":"**Their plan:** Grind.\n\n**Our plan:** Answer."}},
                {{"type":"callout","id":"ruling-{i}","text":"A new ruling","kind":"ruling","card":"Paper Lantern"}}]}}]}}"#
            )
        })
        .collect();
    let mut book: GuideBook = constant(&format!(
        r#"{{"title":"A deck","bigIdea":"The guide starts here.","keyTagline":{{"template":"custom",
        "text":"See a response on turn zero","value":"50%"}},"chapters":[{}]}}"#,
        chapters.join(",")
    ));
    book.home = home;
    book
}

/// The home's cover in a room `width` dp wide, of a deck of `main`.
fn covered<T>(
    book: &GuideBook,
    width: f32,
    main: Option<&[String]>,
    poster: bool,
    look: impl Fn(home::HomeCover) -> T,
) -> T {
    let faces = type_of_books();
    let known = Known::of(book, Decks { main, ..Decks::default() }, None, BookMarks::NONE);
    let (grid, scroll) = cover_grid(width, true);
    let flow = BookFlow::new(&faces, book, known, grid, false, Some(scroll)).expect("a flow");
    look(home::cover(&flow, poster, grid))
}

#[test]
fn the_native_cover_keeps_every_target_and_only_counts_the_main_deck() {
    let (book, deck) = (many(packed()), vec!["A".to_string(); 41]);
    for width in [360.0, 1000.0, 1920.0] {
        covered(&book, width, Some(&deck), true, |cover| {
            let tags = cover.drawing.tags();
            let named: Vec<&str> = tags.iter().map(|t| t.0).collect();
            let tags: Vec<_> = tags.iter().map(|t| t.1).collect();
            let all: Vec<String> = book.chapters.iter().map(|c| format!("chapter:{}", c.id)).collect();
            assert_eq!(named, all);
            assert!(
                tags.iter()
                    .all(|t| t.w > 0.0 && t.x + t.w <= cover.drawing.width && t.top + t.h <= cover.drawing.height)
            );
            assert!(tags.windows(2).all(|two| two[0].top + two[0].h <= two[1].top));
            if width < 600.0 {
                assert!(cover.art_x > 0.0 && tags[0].top > cover.art.1);
            } else {
                assert!(tags[0].x > cover.art.0);
            }
            let said = cover.drawing.flat().into_iter().filter_map(|op| match op {
                Op::Text(words) => Some(words.text.as_str()),
                _ => None,
            });
            let words = said.collect::<Vec<_>>().join(" ");
            assert!(words.contains("41 cards in the Main Deck") && words.contains("50%"), "{words}");
        });
    }
}

#[test]
fn a_component_of_code_alone_needs_no_pack_nor_an_empty_column_for_a_poster() {
    let inline =
        design(r#","component":"<canvas></canvas><script>document.querySelector('canvas').width=250</script>""#);
    assert_eq!(inline.problem(), None);
    assert_eq!(guide_home::parse(&guide_home::write(&inline).expect("written")).as_ref(), Some(&inline));
    let book = many(inline);
    covered(&book, 1000.0, None, false, |cover| {
        assert!(cover.art.0 == 0.0 && cover.drawing.tags()[0].1.x == 0.0);
        assert_eq!(cover.drawing.tags().len(), book.chapters.len());
    });
}

/// What the page itself may do.
const POLICY: &str = "default-src 'none'; frame-src 'self' about:; img-src data: blob:; connect-src data: blob:; \
                      media-src data: blob:; worker-src blob:; font-src data:; style-src 'unsafe-inline' data:; \
                      script-src 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'";

/// `book`'s own page.
fn page(book: &GuideBook, main: Option<&[String]>, notes: &BookNotes, preview: bool) -> Result<String, String> {
    let reading = Reading { decks: Decks { main, ..Decks::default() }, ..Reading::plain(notes) };
    home_page::render(book, &home_page::Home { reading, pack: &Files::new(), cover: None, preview })
}

fn component(more: &str) -> GuideHome {
    design(&format!(
        r#","component":"<canvas></canvas><script>window.paint()</script>","elements":"<p class=\"caption\">First question</p>",
        "finish":{{"prism":98,"lightTravel":"fixed"}}{more}"#
    ))
}

fn small(home: GuideHome) -> GuideBook {
    let mut book: GuideBook = constant(
        r#"{"title":"<One> __TITLE__","bigIdea":"Read me.","keyTagline":{"template":"deck-size"},"chapters":[
        {"id":"closed","title":"Private outline"},
        {"id":"start","title":"New & old","part":"Play & learn","sections":[{"id":"now","title":"An example","blocks":[
        {"type":"text","text":"**Their plan:** The first move."}]}]}]}"#,
    );
    book.key_tagline.template = key_tagline::DECK_SIZE.into();
    book.home = home;
    book
}

/// B1783: a page of its own design has the day the guide was last changed under its sources, as the ordinary page and the prints have, in a
/// guide with neither sources nor a glossary as well. None is said where there is none.
#[test]
fn a_page_of_its_own_design_says_when_it_was_updated() {
    let notes = BookNotes::default();
    let of = |sources: &[&str], updated: &str| {
        let mut book = small(component(""));
        book.sources = sources.iter().map(ToString::to_string).collect();
        let reading = Reading { updated, ..Reading::plain(&notes) };
        home_page::render(&book, &home_page::Home { reading, pack: &Files::new(), cover: None, preview: false })
            .expect("a page")
    };
    let day = "Updated 1 January 2027";
    for sources in [&[][..], &["A made-up source"]] {
        let page = of(sources, "1 January 2027");
        assert_eq!(page.matches(day).count(), 1, "{sources:?}");
        assert!(sources.iter().all(|source| page.find(source) < page.find(day)));
        assert!(!of(sources, "").contains("<p>Updated") && !of(sources, " ").contains("<p>Updated"));
    }
}

#[test]
fn a_custom_design_uses_this_book_and_its_live_deck() {
    let styled = component(r#","css":".caption { font-weight: 500 }""#);
    let (book, deck, none) = (small(styled.clone()), vec!["A".to_string(); 43], book_notes::read(None));
    let page = page(&book, Some(&deck), &none, false).expect("a page");
    for there in [
        "&lt;One&gt; __TITLE__",
        r#"id="tag-value" >43</p>"#,
        "#chapter-1",
        "#d-now",
        "cg-reader new b",
        "New &amp; old",
        r#"id="passage-search""#,
        r#"class="guide-part">Play &amp; learn</div>"#,
        r#"class="cue""#,
        "@scope (#landing)",
        styled.elements.as_str(),
        styled.css.as_str(),
        r#"sandbox="allow-scripts""#,
        "window.paint()",
    ] {
        assert!(page.contains(there), "{there} is missing");
    }
    for gone in
        ["guide-methodology", "Private outline", "allow-same-origin", "<script>window.paint()", r#"id="tune-art""#]
    {
        assert!(!page.contains(gone), "{gone} is there");
    }
}

#[test]
fn custom_contents_link_to_the_public_disclosure_outside_the_chapter_list() {
    let mut book = small(component(""));
    book.methodology = "Our review <script>alert(1)</script>".into();
    book.writing_style = "Private instructions".into();
    let notes = book_notes::read(Some(
        r#"{"reviews":{"methodology":{"revision":"r","status":"testing","reviewer":"Private reviewer"}},"reviewScope":"Private scope"}"#,
    ));
    let page = page(&book, None, &notes, false).expect("a page");
    let (_, cover) = page.split_once(r#"id="cover-contents""#).expect("the contents");
    let cover = &cover[..cover.find("</nav>").expect("their end")];
    assert!(cover[cover.find("</ol>").expect("the chapters")..].contains(r##"href="#guide-methodology""##));
    assert_eq!(page.matches(r#"id="guide-methodology""#).count(), 1);
    assert!(page.contains("Our review &lt;script&gt;alert(1)&lt;/script&gt;"));
    for gone in ["Private instructions", "Private reviewer", "Private scope", "<script>alert(1)</script>"] {
        assert!(!page.contains(gone), "{gone} is there");
    }
}

/// B890 and B891: the cover's words are read as the guide's are, and its cards are the first of the index.
#[test]
fn a_cover_s_words_name_their_cards_and_come_first_in_the_index() {
    let mut book = small(design(r#","artwork":"none""#));
    book.title = "The Lamp".into();
    book.big_idea = "One [[Lamp]] a **turn**, as [[#start]] says.".into();
    let text = "Light [[lamp]] < two.".into();
    book.key_tagline = KeyTagline { template: key_tagline::CUSTOM.into(), text, value: "1".into() };
    let Block::Text(words) = &mut book.chapters[1].sections[0].blocks.0[0] else { panic!("no words") };
    words.text = "Then [[Lamp]] again.".into();
    let pool = r#"{"data":[{"id":7,"name":"Lamp","type":"Normal Monster","frameType":"normal","desc":"A lamp."}]}"#;
    let card = scene::cards_of(pool).expect("a card").remove(0);
    let known = |name: &str| (name.to_lowercase() == "lamp").then(|| card.clone());
    let shared = guide_book::for_export(&book, guide_book::kept).with_ids();
    let links = GuideCardLinks::new(&shared, &[], &known).expect("the links");
    let (name, none) = (|name: &str| known(name).map(|c| c.name), book_notes::read(None));
    let marks = BookMarks { card: Some(&name), ..BookMarks::NONE };
    let reading = Reading { marks, links: Some(&links), ..Reading::plain(&none) };
    let home = home_page::Home { reading, pack: &Files::new(), cover: None, preview: false };
    let page = home_page::render(&book, &home).expect("a page");
    let body = &page[page.find("<body").expect("a body")..page.find("<dialog").expect("the contents")];
    assert!(!body.contains("[[") && !body.contains("**"), "{body}");
    // Each mention by its number, and the words it stands for.
    let said = |at: usize| {
        let from = page.find(&format!("id=\"cg-ref-{at}\"")).unwrap_or_else(|| panic!("no mention {at}"));
        let words = &page[from..];
        words[words.find('>').expect("a tag") + 1..words.find("</span>").expect("its end")].to_string()
    };
    assert_eq!([1, 2, 3, 4].map(said), ["Lamp", "Lamp", "lamp", "Lamp"]);
    let at = |words: &str| page.find(words).unwrap_or_else(|| panic!("{words} is missing"));
    let numbers = [1, 2, 3, 4].map(|n| at(&format!("id=\"cg-ref-{n}\"")));
    // The idea, the title over it, the tagline, and only then the guide.
    assert!(numbers[1] < numbers[0] && numbers[0] < numbers[2] && numbers[2] < numbers[3], "{numbers:?}");
    assert!(at("<strong>turn</strong>") < numbers[2] && at("&lt; two.") < numbers[3]);
    assert!(page.contains(r##"as <a href="#d-start">"##));
}

#[test]
fn the_cover_s_pulse_reaches_a_page_opened_here_and_one_exported() {
    let css = ".illustration::before { animation:guide-cover-pulse 4s infinite }";
    let book = small(component(&format!(r#","css":"{css}""#)));
    let none = book_notes::read(None);
    for preview in [false, true] {
        let page = page(&book, None, &none, preview).expect("a page");
        let head = &page[..page.find("</head>").expect("a head")];
        let pulse = head.find("@keyframes guide-cover-pulse").expect("the pulse");
        let scope = head.find("@scope (#landing)").expect("the design's own");
        assert!(pulse < scope && head[scope..].contains(css) && head.contains(POLICY));
        for there in [
            r#"id="guide-component" sandbox="allow-scripts" referrerpolicy="no-referrer""#,
            r#"window.guideArtworkReady = () => parent.postMessage({type:"guide-artwork-ready"},"*");"#,
            r#"if (event.source !== frame.contentWindow || event.data?.type !== "guide-artwork-ready") return;"#,
            r#"window.removeEventListener("message", artworkReady);"#,
            "data-art-painted",
        ] {
            assert!(page.contains(there), "{there} is missing");
        }
        assert!(!page.contains("allow-same-origin"));
    }
    let own = small(component(r#","css":"@keyframes arbitrary { to { opacity:0 } }""#));
    assert!(page(&own, None, &none, false).is_err());
}

#[test]
fn no_art_carries_no_textures_and_a_design_is_checked_again() {
    let none = book_notes::read(None);
    let mut bare = component("");
    bare.artwork = "none".into();
    let page_of = page(&small(bare), None, &none, false).expect("a page");
    assert!(!page_of.contains("data:image/") && page_of.contains(r#"class="no-art""#));
    assert!(page(&small(component(r#","css":"</style>""#)), None, &none, false).is_err());
}

#[test]
fn a_home_changes_its_reading_s_type_and_no_page_of_paper_s() {
    let book = many(packed());
    let standard = many(constant("{}"));
    let faces = type_of_books();
    let first = |book: &GuideBook, scroll| {
        let known = Known::of(book, Decks::default(), None, BookMarks::NONE);
        let flow = BookFlow::new(&faces, book, known, book_grid::DESK, false, scroll).expect("a flow");
        let chapters = flow.chapters();
        let heading = &chapters[0].sections[0].items[0].pieces[0].drawing;
        let size = heading.flat().into_iter().find_map(|op| match op {
            Op::Text(words) => Some(words.size),
            _ => None,
        });
        size.expect("words").to_string()
    };
    assert_eq!(first(&book, Some(Scroll::DESK)), "16");
    assert_eq!(first(&book, None), "24");
    assert_eq!(first(&standard, Some(Scroll::DESK)), "24");
}

// ---- what review asked for --------------------------------------------------------------------------------------------

/// The largest time a file can hold goes round, as Kotlin's `+ 1` does, and the save stands.
#[test]
fn a_time_as_late_as_a_number_can_be_goes_round_and_the_save_stands() {
    let desk = Desk::new();
    desk.write(&RAW.replace("\"updatedAt\":50", "\"updatedAt\":9223372036854775807"));
    desk.save(&desk.edit(&Place::default()), &[("title", "After all")]).expect("saved");
    let book = desk.book();
    assert_eq!(book.title, "After all");
    assert!(book.updated_at > 0 && book.updated_at < i64::MAX);
}

/// `GuideBook.json` is lenient, and so is every save: what the reader shows can be written in.
#[test]
fn a_file_only_the_lenient_reader_takes_is_saved_too() {
    let loose = RAW.replace("\"title\":\"Guide\"", "title:\"Guide\"");
    assert!(json::parse_strict(&loose).is_err() && guide_book::read(Some(&loose)).is_some());
    let desk = Desk::new();
    desk.write(&loose);
    desk.save(&desk.edit(&at("words")), &[("text", "Own words")]).expect("saved");
    desk.write(&loose);
    let line = KeyTagline { template: key_tagline::CUSTOM.into(), text: "One".into(), value: String::new() };
    editing::save_tagline(&desk.app, "deck", &constant("{}"), &line).expect("saved");
    desk.write(&loose);
    editing::save_home(&desk.app, "deck", &constant("{}"), &component("")).expect("saved");
    assert!(desk.raw().contains("futureRoot"));
}

#[test]
fn a_file_with_a_block_that_is_none_is_never_written_in_by_guess() {
    let desk = Desk::new();
    let odd = RAW.replace(r#"{"type":"future","data":{"new":true}}"#, r#"7,{"type":"future","data":{"new":true}}"#);
    desk.write(&odd);
    let book = guide_book::read(Some(&odd)).expect("a guide");
    let edit = editing::edit_at(&book.with_ids(), &at("words")).expect("the words");
    // The file's blocks cannot be told apart by their places in it, so none is written over.
    assert!(desk.save(&edit, &[("text", "Own words")]).is_err());
    assert_eq!(desk.raw(), odd);
}

const PASS: &str = r#"{"title":"Deck","futureRoot":true,"chapters":[
    {"id":"one","title":"Why play?","summary":"Make a decision.","sections":[{"id":"intro","title":"Opening","blocks":[
    {"type":"text","id":"p","text":"You open [[Paper Ogre]] in 58.9% of hands."},
    {"type":"callout","id":"note","kind":"note","text":"Another point."}]}]},
    {"id":"two","title":"Deep dive","sections":[{"title":"Unrelated","blocks":[{"type":"text","text":"Another chapter"}]}]}]}"#;

/// `ChapterPassTest`: a pass over one chapter is written whole or not at all.
#[test]
fn a_pass_on_a_chapter_that_changed_or_that_changes_a_number_is_refused_whole() {
    let desk = Desk::new();
    desk.write(PASS);
    let chapter = desk.book().chapters[0].clone();
    let of =
        |block: &str| Place { chapter: "one".into(), section: "intro".into(), block: block.into(), ..Place::default() };
    let edit = |block: &str, said: &str| (desk.edit(&of(block)), vec![("text".to_string(), said.to_string())]);
    let save = |edits: &[(Edit, editing::Draft)]| editing::save_edits(&desk.app, "deck", edits, Some(&chapter));
    let good = [edit("p", "My opponent opens [[Paper Ogre]] in 58.9% of hands."), edit("note", "A second point.")];
    // Another number, another card: `BookProse`'s own rule.
    for bad in
        ["My opponent opens [[Paper Ogre]] in 59% of hands.", "My opponent opens [[Paper Lantern]] in 58.9% of hands."]
    {
        assert!(save(&[edit("p", bad), good[1].clone()]).is_err(), "{bad}");
        assert_eq!(desk.raw(), PASS);
    }
    // The chapter changed elsewhere, though the lines edited did not.
    let newer = PASS.replace("Make a decision.", "Changed elsewhere.");
    desk.write(&newer);
    assert!(save(&good).is_err());
    assert_eq!(desk.raw(), newer);
    // Another chapter's edit is no part of this one's pass.
    desk.write(PASS);
    let other = desk.edit(&Place { chapter: "two".into(), ..Place::default() });
    assert!(save(&[(other, vec![("title".into(), "New".into())])]).is_err());
    // A change to another chapter meanwhile stays.
    let elsewhere = PASS.replace("Another chapter", "Other device");
    desk.write(&elsewhere);
    save(&good).expect("saved");
    assert!(desk.raw().contains("Other device") && desk.raw().contains("A second point."));
}

/// `latest.of(block)`: the file's first mark on a passage is the one it is known by.
#[test]
fn a_passage_marked_twice_in_the_file_is_never_written_over_by_guess() {
    let desk = Desk::new();
    let path = book_notes::path("deck");
    let twice =
        r#"{"version":1,"marks":[{"block":"words","note":"First","at":1},{"block":"words","note":"Second","at":2}]}"#;
    shelf::write(&desk.app, &path, twice).expect("written");
    let base = shelf::marks(&desk.app, "deck");
    let next = base.note("words", "Mine", 3);
    assert!(shelf::save_marks(&desk.app, "deck", &base, &next).is_err());
    assert_eq!(shelf::read(&desk.app, &path).as_deref(), Some(twice));
}

#[test]
fn a_copy_that_has_a_guide_of_its_own_keeps_it() {
    let desk = Desk::new();
    let own = r#"{"title":"Own","chapters":[]}"#;
    shelf::write(&desk.app, &guide_book::path("copy"), own).expect("written");
    let root = desk.app.folder.clone().expect("a folder");
    shelf::carry(&root, "deck", "copy").expect("carried");
    assert_eq!(shelf::read(&desk.app, &guide_book::path("copy")).as_deref(), Some(own));
    shelf::carry(&root, "deck", "another").expect("carried");
    assert_eq!(shelf::read(&desk.app, &guide_book::path("another")).as_deref(), Some(RAW));
}

#[test]
fn a_part_s_name_stands_once_over_its_chapters() {
    let mut book = small(component(""));
    let mut second = book.chapters[1].clone();
    second.id = "again".into();
    second.title = "Again".into();
    book.chapters.push(second);
    let page = page(&book, None, &book_notes::read(None), false).expect("a page");
    let rail = &page[page.find(r#"class="guide-rail""#).expect("the rail")..];
    let rail = &rail[..rail.find("</nav>").expect("its end")];
    assert_eq!(rail.matches(r#"class="guide-part""#).count(), 1);
}

#[test]
fn the_artwork_s_tuner_is_a_page_of_its_own_in_the_same_frame() {
    let home = component("");
    let mut pack = Files::new();
    assert!(home_page::tuner(&home, &pack).is_err(), "it has none");
    pack.insert("tuner.html".into(), b"<h1>Settings</h1>".to_vec());
    pack.insert("shade.png".into(), vec![1, 2, 3]);
    let html = home_page::tuner(&home, &pack).expect("a page");
    assert!(html.contains("Settings") && !html.contains("<h1>Settings</h1>") && !html.contains("window.paint()"));
    assert!(html.contains(r#"sandbox="allow-scripts""#) && html.contains(POLICY) && html.contains("Artwork settings"));
    assert!(html.contains("shade.png") && !html.contains("__SCRIPT__"));
    // Its script is told which of the two it is drawn for (`payload.tuner`).
    assert!(html.contains(r#"\\\"tuner\\\":true"#) || html.contains(r#"\"tuner\":true"#));
    let none = book_notes::read(None);
    let of = |preview| {
        let reading = Reading::plain(&none);
        home_page::render(&small(home.clone()), &home_page::Home { reading, pack: &pack, cover: None, preview })
    };
    // Only the one opened here links to it: one shared stands alone.
    assert!(of(true).expect("a page").contains(r#"id="tune-art""#));
    assert!(!of(false).expect("a page").contains(r#"id="tune-art""#));
    assert!(home_page::tuner(&constant("{}"), &pack).is_err(), "a standard home has no artwork of its own");
}
