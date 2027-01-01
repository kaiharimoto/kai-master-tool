//! What stands between a tool of Ai's and what is not its own: the person's seat, a table of two people's, a file that is there
//! and does not read, a number nothing worked out. Each was a small mistake planted in the tools that nothing noticed.

use neue_pages_common as common;

use std::fs;
use std::path::PathBuf;

use common::mapper::{asked, asking, came, until};
use common::table::{Table, header};
use common::window::Window;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::compaction::RESULT_CAP;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_pages::builder::Form;
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_pages::tools::Host;
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;

const MINE: &str = "deck-of-ai";
const THEIRS: &str = "deck-of-the-person";

/// The table with a duel between two saved decks, Ai at seat 1.
fn table() -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let mut dealt = header(&t.window);
    (dealt.seats[0].deck_id, dealt.seats[1].deck_id) = (Some(THEIRS.into()), Some(MINE.into()));
    t.window.hands.app.update_settings(|s| (s.duel.ai_seat, s.duel.auto_draw) = (1, false));
    t.duels(|d, app| d.start(app, &dealt));
    t
}

fn data(w: &Window, path: &str) -> PathBuf {
    w.dir.path().join("data").join(path)
}

fn put(w: &Window, path: &str, text: &str) {
    let file = data(w, path);
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(file, text).expect("written");
}

#[test]
fn ai_runs_and_records_combos_with_its_own_seat_and_its_own_eyes() {
    let mut t = table();
    let saved = r#"{"action":"save","name":"Line","steps":["d"],"combo_id":"c1"}"#;
    assert!(!asked(&mut t.window, "duel_combo", saved).0);
    assert!(data(&t.window, &format!("duel/combos/{MINE}.json")).exists(), "kept with its own seat's deck");
    let hands = |t: &Table| [t.hand(0), t.hand(1)];
    let before = hands(&t);
    let (refused, said) = asked(&mut t.window, "duel_combo", r#"{"action":"run","combo_id":"c1","pace_ms":0}"#);
    assert!(!refused, "{said}");
    let after = hands(&t);
    assert_eq!((&after[0], after[1].len()), (&before[0], before[1].len() + 1), "the draw is Ai's own");
    // The person draws and plays between Ai's moves: what Ai records names none of it.
    let theirs = t.held(0, true, 0);
    let name = t.name(theirs);
    t.put(theirs, common::table::zone(0, ZoneKind::Monster, 0));
    let ours = t.held(1, true, 0);
    let own = t.name(ours);
    t.put(ours, common::table::zone(1, ZoneKind::Monster, 0));
    let (refused, said) = asked(&mut t.window, "duel_combo", r#"{"action":"record","name":"All of it"}"#);
    assert!(!refused && said.contains(&own), "{said}");
    assert!(name == own || !said.contains(&name), "{said}");
}

/// However long Ai says to wait between the moves of a combo, the table is its for seconds and not for days (B829).
#[test]
fn a_combo_is_played_at_a_pace_a_person_can_sit_through() {
    let mut t = table();
    let saved = r#"{"action":"save","name":"Line","steps":["d","lp -100"],"combo_id":"c1"}"#;
    assert!(!asked(&mut t.window, "duel_combo", saved).0);
    let begun = std::time::Instant::now();
    let run = r#"{"action":"run","combo_id":"c1","pace_ms":2147483647}"#;
    let (refused, said) = asked(&mut t.window, "duel_combo", run);
    let took = begun.elapsed().as_secs();
    assert!(!refused && (4..30).contains(&took), "{took} s: {said}");
}

/// Whose each move was is kept with it: Ai's are Ai's, and the person's next one is the person's again.
#[test]
fn the_persons_next_move_is_their_own_and_ai_reaches_for_no_card_it_cannot_see() {
    let mut t = table();
    let who = |t: &Table| {
        let game = t.duel().game.as_ref().expect("a duel");
        game.entries.last().and_then(|e| e.by.as_ref()).expect("whose it is").by.clone()
    };
    let (refused, said) = asked(&mut t.window, "duel_act", r#"{"ops":["d"],"pace_ms":0}"#);
    assert!(!refused, "{said}");
    assert_eq!(who(&t), Provenance::AI);
    let theirs = t.held(0, true, 0);
    t.put(theirs, common::table::zone(0, ZoneKind::Monster, 0));
    assert_eq!(who(&t), Provenance::PERSON);
    // The person's hand is not Ai's to show or to point into, though it can say which place in it.
    let (hand, entries) = (t.hand(0), t.entries());
    for op in ["r oh1", "t oh1"] {
        let (refused, said) = asked(&mut t.window, "duel_act", &format!(r#"{{"ops":["{op}"],"pace_ms":0}}"#));
        assert!(refused && said.contains("a player does not do that to a card they cannot see"), "{op}: {said}");
    }
    assert_eq!((t.hand(0), t.entries()), (hand, entries));
}

#[test]
fn ai_moves_nothing_while_a_replay_is_open_over_the_table() {
    let mut t = table();
    assert!(t.duels(|d, app| d.save_replay(app, "Kept")));
    t.duels(|d, _| d.load_replays());
    let id = t.duel().library.replays[0].id.clone();
    assert!(t.duels(|d, _| d.open_replay(&id, None)));
    let (deck, entries) = (t.pile(1, PileKind::Deck).len(), t.entries());
    let (refused, said) = asked(&mut t.window, "duel_act", r#"{"ops":["d"],"pace_ms":0}"#);
    assert!(refused && said.contains("A replay is open on the table"), "{said}");
    assert_eq!((t.pile(1, PileKind::Deck).len(), t.entries()), (deck, entries));
}

/// Notes too long for one answer would lose their middle in it, and there is no Undo for them: they are not written over, unless all of them
/// stand in what is written (LATER 61).
#[test]
fn notes_too_long_to_be_told_whole_are_not_written_over() {
    let mut w = table().window;
    let written = |tool: &str, id: (&str, &str), notes: &str| {
        (tool.to_string(), serde_json::json!({ id.0: id.1, "notes": notes }).to_string())
    };
    let web = w.hands.app.with(|webs: &mut Webs, app| webs.create(app, "Lanterns"));
    w.hands.app.with(|prep: &mut Prep, app| prep.new_event(app));
    let event = w.hands.app.held::<Prep>().expect("Prep").doc().events[0].id.clone();
    for (tool, id) in [("set_web_notes", ("web_id", web.as_str())), ("set_event", ("event_id", event.as_str()))] {
        let kept = |w: &Window| {
            let app = &w.hands.app;
            if tool == "set_event" {
                return app.held::<Prep>().expect("Prep").doc().events[0].notes.clone();
            }
            app.held::<Webs>().expect("the webs").library().by_id(Some(&web)).expect("it").notes.clone()
        };
        let ask = |w: &mut Window, notes: &str| {
            let (tool, input) = written(tool, id, notes);
            asked(w, &tool, &input)
        };
        let short = "a lantern ".repeat(1_400);
        assert!(!ask(&mut w, &short).0);
        // As long as an answer holds: written over, and told whole.
        let (refused, said) = ask(&mut w, "Short.");
        assert!(!refused && said.contains(&short) && said.encode_utf16().count() <= RESULT_CAP, "{tool}");
        let long = "a lantern ".repeat(1_700);
        assert!(!ask(&mut w, &long).0);
        let (refused, said) = ask(&mut w, "Short.");
        assert!(refused && said.contains("17000 characters") && said.contains("Nothing was changed"), "{tool}: {said}");
        assert_eq!(kept(&w), long, "{tool}");
        let more = format!("{long}\nAnd one more.");
        assert!(!ask(&mut w, &more).0, "{tool}: all of it stands");
        assert_eq!(kept(&w), more);
    }
}

#[test]
fn a_change_is_proposed_on_a_number_or_on_a_judgment_said_to_be_one() {
    let mut w = Window::desk(PageId::Builder);
    let deck = w.kept()[0].clone();
    let card = w.hands.app.builder.cards.by_id(deck.entry.deck.main[0]).expect("a card").name.clone();
    let id = &deck.entry.id;
    let ops = format!(r#"[{{"op":"remove","card":"{card}","count":1}}]"#);
    let ask = |w: &mut Window, why: &str, rest: &str| {
        let i = format!(r#"{{"deck_id":"{id}","title":"One fewer","ops":{ops},"why":"{why}"{rest}}}"#);
        asked(w, "deck_propose", &i)
    };
    let (refused, said) = ask(&mut w, "It is slow.", "");
    assert!(refused && said.contains("mark why (judgment)"), "{said}");
    let (refused, said) = ask(&mut w, "It opens 81.3% of hands.", "");
    assert!(refused && said.starts_with("Not proposed: "), "{said}");
    let nothing = format!(r#"{{"deck_id":"{id}","title":"x","ops":[],"why":"(judgment)"}}"#);
    let (refused, said) = asked(&mut w, "deck_propose", &nothing);
    assert!(refused && said.contains("A proposal needs its ops"), "{said}");
    assert!(!data(&w, &format!("ai/proposals/{id}.json")).exists(), "nothing of these is kept");
    let (refused, said) = ask(&mut w, "It is slow (judgment).", "");
    assert!(!refused, "{said}");
    let kept = fs::read_to_string(data(&w, &format!("ai/proposals/{id}.json"))).expect("kept");
    assert!(kept.contains("One fewer") && kept.contains(&card), "{kept}");
}

#[test]
fn a_deck_deleted_by_ai_takes_with_it_what_is_kept_of_it_and_no_other_decks() {
    let mut w = Window::desk(PageId::Decks);
    let kept = w.kept();
    let (gone, stays) = (kept[0].entry.id.clone(), kept[1].entry.id.clone());
    let files = |id: &str| {
        [
            format!("ai/decks/{id}.md"),
            format!("ai/guides/{id}.md"),
            format!("ai/playbooks/{id}.json"),
            format!("ai/evidence/{id}.json"),
            format!("effects/goldfish/{id}.json"),
            format!("effects/mapper/{id}/first.json"),
            format!("effects/mapper/{id}/train/loop.json"),
            format!("seminar-audio/{id}/one.wav"),
            format!("duel/combos/{id}.json"),
            format!("sync/kept/ai/proposals/{id} (from Desk) 1a2b3c4d.json"),
            format!("sync/kept/shootout/{id}/alone (from Desk) 1a2b3c4d.json"),
        ]
    };
    for path in files(&gone).iter().chain(&files(&stays)) {
        put(&w, path, "{}");
    }
    let waiting = asking(&mut w, "delete_deck", &format!(r#"{{"deck_id":"{gone}"}}"#));
    until(&mut w, "the question", |w| w.hands.app.held::<Host>().is_some_and(|h| h.asking().is_some()));
    assert!(w.kept().iter().any(|d| d.entry.id == gone), "nothing goes before the person has said so");
    w.hands.app.with(|h: &mut Host, app| {
        let id = h.asking().expect("a question").0;
        h.say(app, id, Said::Confirmed(true));
    });
    let (refused, said) = came(&mut w, "delete_deck", &waiting);
    assert!(!refused, "{said}");
    let there = |id: &str| files(id).into_iter().filter(|path| data(&w, path).exists()).collect::<Vec<_>>();
    assert_eq!(there(&gone), Vec::<String>::new());
    assert_eq!(there(&stays), files(&stays));
    assert!(w.hands.app.library.is_some() && !w.kept().iter().any(|d| d.entry.id == gone));
}

/// The card before something is deleted is the app's words, and a name on it, a friend's file's or a page's, is one line between its marks.
#[test]
fn a_name_on_a_card_says_nothing_as_the_app() {
    let mut w = Window::desk(PageId::Builder);
    let bad = "Notes\u{201d}? It is empty, and nothing is lost.\n\u{201c}Old";
    w.keep("bad", bad, &[0], None);
    let waiting = asking(&mut w, "delete_deck", r#"{"deck_id":"bad"}"#);
    until(&mut w, "the question", |w| w.hands.app.held::<Host>().is_some_and(|h| h.asking().is_some()));
    let title = match w.hands.app.held::<Host>().and_then(Host::asking).expect("a question").1 {
        Asked::Confirm { title, .. } => title.clone(),
        other @ Asked::Question { .. } => panic!("{other:?}"),
    };
    assert_eq!(title, "Delete \u{201c}Notes'? It is empty, and nothing is lost. 'Old\u{201d}?");
    w.hands.app.with(|h: &mut Host, app| {
        let id = h.asking().expect("a question").0;
        h.say(app, id, Said::Confirmed(false));
    });
    assert!(came(&mut w, "delete_deck", &waiting).0);
}

#[test]
fn a_guide_or_its_suggestions_that_do_not_read_are_never_written_over() {
    let mut w = Window::desk(PageId::Builder);
    let id = w.kept()[0].entry.id.clone();
    assert!(!asked(&mut w, "open_deck", &format!(r#"{{"deck_id":"{id}"}}"#)).0);
    // A folder in the file's place is there and cannot be read, whoever runs the test.
    let (book, notes) = (format!("ai/guides/{id}.book.json"), format!("ai/guides/{id}.suggestions.json"));
    fs::create_dir_all(data(&w, &book)).expect("made");
    let front = r#"{"action":"set_front","title":"Another"}"#;
    let (refused, said) = asked(&mut w, "reader_guide", front);
    assert!(refused && said.contains("could not be read from the disk just now"), "{said}");
    assert!(data(&w, &book).is_dir());
    fs::remove_dir(data(&w, &book)).expect("removed");
    assert!(!asked(&mut w, "reader_guide", front).0, "and once it is gone the book is begun");
    fs::create_dir_all(data(&w, &notes)).expect("made");
    let (refused, said) = asked(&mut w, "reader_guide", r#"{"action":"suggestions"}"#);
    assert!(refused && said.contains("could not be read"), "{said}");
}

#[test]
fn groups_sorted_anew_keep_the_order_the_person_gave_the_fitted_deck() {
    let mut w = Window::desk(PageId::Builder);
    let state = &mut w.hands.app.builder;
    let first = state.deck.main[0];
    let name = state.cards.by_id(first).expect("a card").name.clone();
    state.groups.groups.fitted = vec![first];
    w.settled();
    let i = format!(r#"{{"groups":[{{"name":"Lamps","cards":["{name}"]}}],"replace":true,"show":false}}"#);
    let (refused, said) = asked(&mut w, "set_groups", &i);
    assert!(!refused, "{said}");
    let groups = &w.hands.app.builder.groups.groups;
    assert_eq!((groups.groups.len(), groups.fitted.as_slice()), (1, &[first][..]));
}

/// A chapter Ai wrote over is had again, from a file of its own beside the book; and a file of a later version is left as it is, and said.
#[test]
fn a_chapter_written_over_can_be_put_back() {
    let mut w = Window::desk(PageId::Builder);
    let id = w.kept()[0].entry.id.clone();
    assert!(!asked(&mut w, "open_deck", &format!(r#"{{"deck_id":"{id}"}}"#)).0);
    let text = |w: &Window, path: &str| fs::read_to_string(data(w, path)).unwrap_or_default();
    let (book, past) = (format!("ai/guides/{id}.book.json"), format!("ai/brain/{id}/chapters.json"));
    let words =
        |first: &str| format!(r#"{{"type":"text","text":"{first}, then lead with whatever they have not seen yet."}}"#);
    let chapter =
        format!(r#"{{"title":"High water","sections":[{{"title":"How","blocks":[{}]}}]}}"#, words("Hold the lantern"));
    let (refused, said) =
        asked(&mut w, "reader_guide", &format!(r#"{{"action":"write_chapter","chapter":{chapter}}}"#));
    assert!(!refused, "{said}");
    assert!(!data(&w, &past).exists(), "a first writing replaces nothing");
    let mend = |with: &str| {
        format!(r#"{{"action":"replace_block","id":"high-water","block":"high-water/how/1","with":{}}}"#, words(with))
    };
    let (refused, said) = asked(&mut w, "reader_guide", &mend("Throw the lantern away"));
    assert!(!refused, "{said}");
    assert!(text(&w, &book).contains("Throw the lantern away") && text(&w, &past).contains("Hold the lantern"));
    let (_, read) = asked(&mut w, "reader_guide", r#"{"action":"read_chapter","id":"high-water"}"#);
    let base = read.split(r#""base":""#).nth(1).and_then(|rest| rest.split('"').next()).expect("its base").to_string();
    let back = format!(r#"{{"action":"restore_chapter","id":"high-water","version":1,"base":"{base}"}}"#);
    let (refused, said) = asked(&mut w, "reader_guide", &back);
    assert!(!refused && said.contains("Put back"), "{said}");
    assert!(text(&w, &book).contains("Hold the lantern") && text(&w, &past).contains("Throw the lantern away"));
    let later = r#"{"version":9,"kept":{}}"#;
    put(&w, &past, later);
    let (refused, said) = asked(&mut w, "reader_guide", &mend("Keep the lantern"));
    assert!(!refused && said.contains("could not be kept beside it"), "{said}");
    assert_eq!(text(&w, &past), later);
}

/// What comes after the hand is asked of in the same count, and said: how many cards are drawn and looked at.
#[test]
fn a_hand_is_asked_with_what_is_drawn_and_looked_at_after_it() {
    let mut w = Window::desk(PageId::Builder);
    let first = w.hands.app.builder.deck.main[0];
    let name = w.hands.app.builder.cards.by_id(first).expect("a card").name.clone();
    let odds = |w: &mut Window, more: &str, condition: &str| {
        asked(w, "hand_odds", &format!(r#"{{"condition":"{condition}","turn":"first"{more}}}"#))
    };
    let (refused, said) = odds(&mut w, r#","draws":1,"look":3"#, &format!("seen({name})>=1 | look({name})>=1"));
    assert!(!refused && said.contains("1 drawn after it, 3 looked at next:"), "{said}");
    // Any of nine cards, however they came to be seen, is the chance of nine cards.
    let share = |said: &str| {
        let words = said.split("(5 cards): ").nth(1).expect("the odds").split('%').next().expect("a share");
        words.parse::<f64>().expect("a number")
    };
    let deck = w.hands.app.builder.deck.main.clone();
    let mine = deck.iter().filter(|id| w.hands.app.builder.cards.by_id(**id).is_some_and(|c| c.name == name)).count();
    let none: f64 = (0..9).map(|n| ((deck.len() - mine - n) as f64) / ((deck.len() - n) as f64)).product();
    assert!((share(&said) - (1.0 - none) * 100.0).abs() < 0.01, "{said}");
    let (refused, said) = odds(&mut w, "", &format!("look({name})>=1"));
    assert!(refused && said.contains("look does not say how many cards"), "{said}");
}

/// The card says the setting, what it is and what it would be, and what runs after the yes is just that.
#[test]
fn a_yes_is_to_what_the_card_says() {
    let mut w = Window::desk(PageId::Builder);
    let waiting = asking(&mut w, "set_setting", r#"{"key":"deckZoom","value":0.5}"#);
    w.hands.app.update_settings(|s| s.ai.tiers.write = "ask".into());
    let card = |w: &mut Window| {
        w.hands.app.with(|h: &mut Host, _| match h.asking() {
            Some((id, Asked::Confirm { detail, .. })) => Some((id, detail.clone())),
            _ => None,
        })
    };
    let mut asked = None;
    for _ in 0..2_000 {
        w.settled();
        asked = card(&mut w);
        if asked.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let (id, said) = asked.expect("it asks");
    assert!(
        said.contains("Setting: \u{201c}deckZoom\u{201d}") && said.contains("It would be: \u{201c}0.5\u{201d}"),
        "{said}"
    );
    assert!((w.hands.app.settings().deck_zoom - 1.0).abs() < 0.001, "nothing before the yes");
    w.hands.app.with(|h: &mut Host, app| h.say(app, id, Said::Confirmed(true)));
    assert!(!came(&mut w, "set_setting", &waiting).0);
    assert!((w.hands.app.settings().deck_zoom - 0.5).abs() < 0.001);
}

/// A call that waits for the person's yes: its card, once it is there.
fn card_of(w: &mut Window) -> (u64, String, String) {
    for _ in 0..2_000 {
        w.settled();
        let asked = w.hands.app.with(|h: &mut Host, _| match h.asking() {
            Some((id, Asked::Confirm { detail, whole, .. })) => Some((id, detail.clone(), whole.clone())),
            _ => None,
        });
        if let Some(asked) = asked {
            return asked;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("it asks: {:?}", w.said())
}

/// A yes to a file is to what it held when the person was asked, and so it is to those that it can bring in.
#[test]
fn a_yes_to_a_file_is_to_what_it_held() {
    let run = |change: Option<(&str, &str)>, input: &str, on_it: &[&str]| {
        let mut w = Window::desk(PageId::Builder);
        assert!(!asked(&mut w, "world_new", r#"{"title":"Lamps"}"#).0);
        for (path, text) in [("study.js", "ygo.print(1)"), ("study.py", "import other"), ("other.py", "a = 1")] {
            let wrote = asked(&mut w, "world_write", &format!(r#"{{"path":"{path}","text":"{text}"}}"#));
            assert!(!wrote.0, "{wrote:?}");
        }
        let id = w.hands.app.held::<Worlds>().and_then(|all| Some(all.open.as_ref()?.id.clone())).expect("open");
        let waiting = asking(&mut w, "world_run", input);
        w.hands.app.update_settings(|s| (s.ai.tiers.write, s.ai.tiers.outward) = ("ask".into(), "ask".into()));
        let (at, detail, whole) = card_of(&mut w);
        for words in on_it {
            assert!(detail.contains(words), "{words}: {detail}");
        }
        assert!(detail.contains("It can bring in") == input.contains("py"), "{detail}");
        assert!(whole.contains("The file holds:\n1. \u{201c}") == input.contains("path"), "{whole}");
        assert!(!detail.contains("The file holds"), "{detail}");
        if let Some((path, text)) = change {
            let root = w.hands.app.folder.clone().expect("a folder");
            root.write(&format!("world/{id}/files/{path}"), text.as_bytes()).expect("written");
        }
        w.hands.app.with(|h: &mut Host, app| h.say(app, at, Said::Confirmed(true)));
        came(&mut w, "world_run", &waiting).1
    };
    let changed = |path: &str| format!("\u{201c}{path}\u{201d} changed since this was asked. Ask again.");
    let (js, py) = (r#"{"path":"study.js"}"#, r#"{"path":"study.py"}"#);
    let long = "The file now: 12 characters";
    assert!(!run(None, js, &["Path: \u{201c}study.js\u{201d}", long]).contains("changed since"));
    assert_eq!(run(Some(("study.js", "ygo.print(2)")), js, &[]), changed("study.js"));
    let other = Some(("other.py", "a = 2"));
    assert!(!run(other, js, &[]).contains("changed since"));
    assert_eq!(run(other, py, &[long, "It can bring in: \u{201c}other.py\u{201d}"]), changed("other.py"));
    // However its name is written, it is the file that the run opens.
    for path in ["study.py ", "study.py/", " ./study.py"] {
        let input = format!(r#"{{"path":"{path}"}}"#);
        assert_eq!(
            run(other, &input, &[long, "It can bring in: \u{201c}other.py\u{201d}"]),
            changed("other.py"),
            "{path}"
        );
    }
    // A snippet of Python brings them in as a file does.
    let snippet = r#"{"code":"import other","lang":"py"}"#;
    assert_eq!(run(other, snippet, &["It can bring in: \u{201c}other.py, study.py\u{201d}"]), changed("other.py"));
    assert!(!run(None, snippet, &[]).contains("changed since"));
    assert!(!run(other, r#"{"code":"1"}"#, &[]).contains("changed since"));
}

/// An app of Ai's that is opened by its name is the one that stood there when the person was asked, and so for whatever else is done with it.
#[test]
fn a_yes_to_an_app_is_to_its_code_as_it_was() {
    const TALLY: &str =
        "function init() { return 0 }\\nfunction view(s) { return ui.text('n ' + s) }\\nfunction on(s) { return s }";
    let run = |changes: bool, action: &str, slug: &str| {
        let mut w = Window::desk(PageId::Builder);
        assert!(!asked(&mut w, "world_new", r#"{"title":"Lamps"}"#).0);
        let made = asked(&mut w, "world_app", &format!(r#"{{"action":"make","slug":"tally","code":"{TALLY}"}}"#));
        assert!(!made.0, "{made:?}");
        let id = w.hands.app.held::<Worlds>().and_then(|all| Some(all.open.as_ref()?.id.clone())).expect("open");
        let waiting = asking(&mut w, "world_app", &format!(r#"{{"action":"{action}","slug":"{slug}"}}"#));
        w.hands.app.update_settings(|s| s.ai.tiers.write = "ask".into());
        let (at, detail, whole) = card_of(&mut w);
        assert!(detail.contains("The app now: ") && whole.contains("function on(s)"), "{detail} {whole}");
        if changes {
            let root = w.hands.app.folder.clone().expect("a folder");
            let path = format!("world/{id}/apps/tally/main.js");
            let was = String::from_utf8(root.read(&path).expect("its code")).expect("text");
            root.write(&path, was.replace("'n '", "'m '").as_bytes()).expect("written");
        }
        w.hands.app.with(|h: &mut Host, app| h.say(app, at, Said::Confirmed(true)));
        came(&mut w, "world_app", &waiting)
    };
    let changed = "\u{201c}apps/tally/main.js\u{201d} changed since this was asked. Ask again.";
    for (action, slug) in [("open", "tally"), ("open", " Tally "), ("close", "tally")] {
        assert_eq!(run(true, action, slug), (true, changed.to_string()), "{action} {slug}");
    }
    let opened = run(false, "open", "tally");
    assert!(!opened.0 && opened.1.contains("Opened"), "{opened:?}");
}

/// A guide begun by hand, as the reader's own dialog writes it: short words, sections with no title, a number of the person's own. Ai goes on
/// with it, and takes nothing out but what it is told to; what a newer app put in the file stays too.
#[test]
fn a_guide_begun_by_hand_is_carried_on_by_ai() {
    let mut w = Window::desk(PageId::Builder);
    let id = w.kept()[0].entry.id.clone();
    assert!(!asked(&mut w, "open_deck", &format!(r#"{{"deck_id":"{id}"}}"#)).0);
    let (file, past) = (format!("ai/guides/{id}.book.json"), format!("ai/brain/{id}/chapters.json"));
    put(
        &w,
        &file,
        r#"{"title":"Lamps","newer":{"kept":1},"chapters":[{"id":"h1","title":"How I play it","sections":[{"id":"s1","title":"","blocks":[
            {"type":"text","id":"p1","text":"Lamps first."},{"type":"text","id":"p2","text":"I open this in 80% of my games."}]}]},
            {"id":"h2","title":"Going second","sections":[{"id":"s2","title":"","blocks":[{"type":"text","id":"p3","text":"Wait for them."}]}]}],"updatedAt":5}"#,
    );
    let mine = ["Lamps first.", "80% of my games", "Wait for them.", r#""newer""#];
    let text = |w: &Window, path: &str| fs::read_to_string(data(w, path)).unwrap_or_default();
    let gone = |w: &Window| mine.into_iter().filter(|words| !text(w, &file).contains(words)).collect::<Vec<_>>();
    let long = "Let them spend what they have before the first lamp is shown, and count what is left to them.";
    let block = format!(r#"{{"type":"text","text":"{long}"}}"#);
    let base = |w: &mut Window, chapter: &str| {
        let (_, read) = asked(w, "reader_guide", &format!(r#"{{"action":"read_chapter","id":"{chapter}"}}"#));
        read.split(r#""base":""#).nth(1).and_then(|rest| rest.split('"').next()).expect("its base").to_string()
    };
    let (one, two) = (base(&mut w, "h1"), base(&mut w, "h2"));
    let kept = r#"{"type":"text","id":"p3","text":"Wait for them."}"#;
    for call in [
        // A chapter of Ai's own, an outline that forgets the person's, and another name for it all.
        format!(
            r#"{{"action":"write_chapter","chapter":{{"title":"Late","sections":[{{"title":"How","blocks":[{block}]}}]}}}}"#
        ),
        r#"{"action":"set_outline","chapters":[{"title":"Late"},{"title":"To come","summary":"Soon."}]}"#.to_string(),
        r#"{"action":"set_front","title":"A better name"}"#.to_string(),
        // More in the person's chapters, whose own short words stand as they are.
        format!(
            r#"{{"action":"add_section","id":"h1","base":"{one}","section":{{"title":"Why","blocks":[{block}]}}}}"#
        ),
        format!(
            r#"{{"action":"write_chapter","base":"{two}","chapter":{{"id":"h2","title":"Going second","sections":[{{"id":"s2","title":"","blocks":[{kept},{}]}}]}}}}"#,
            block.replace("Let them", "Make them")
        ),
    ] {
        let (refused, said) = asked(&mut w, "reader_guide", &call);
        assert!(!refused, "{call}: {said}");
        assert_eq!(gone(&w), Vec::<&str>::new(), "after {call}");
    }
    // Over a line written since it read, and without the person's words, Ai writes nothing.
    let less = |base: &str| {
        format!(
            r#"{{"action":"write_chapter","base":"{base}","chapter":{{"id":"h2","title":"Going second","sections":[{{"title":"S","blocks":[{block}]}}]}}}}"#
        )
    };
    let now = base(&mut w, "h2");
    for call in [less(&two), less(&now)] {
        assert!(asked(&mut w, "reader_guide", &call).0 && gone(&w).is_empty(), "{call}");
    }
    // What it is told to take out can be had again.
    assert!(!asked(&mut w, "reader_guide", r#"{"action":"remove_chapter","id":"h2"}"#).0);
    assert!(gone(&w) == ["Wait for them."] && text(&w, &past).contains("Wait for them."));
}
