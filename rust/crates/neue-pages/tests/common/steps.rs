//! A page's steps as Kotlin's own page did them (`fixtures/pages/`): what they are played with, everything a page says, a press by
//! its name, and where two answers part. `NEUE_ANSWERS_WRITE=1` writes them anew where the app answers otherwise ([`super::scripts`]).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use neue_core::json::{self, Element, Object};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{self, DeckSiding};
use neue_core::stored::generated::{DeckWeb, WebEntry, WebLibrary};
use neue_kit::layout::Property;
use neue_kit::reader::Does;
use neue_kit::tokens::tokens;
use neue_pages::builder::Form;
use neue_pages::desk::{Ask, Input};
use neue_pages::library;
use neue_pages::shell::{App, MENU, Note, Notes};
use neue_pages::webs;
use neue_profile::DataRoot;
use neue_store::{decks, prefs};
use serde_json::{Map, Value, json};

use super::answers;
use super::hands::Hands;
use super::said;
use super::scripts::Written;
use super::window::Window;

pub fn number(of: &Value) -> i32 {
    i32::try_from(of.as_i64().expect("a number")).expect("a small one")
}

pub fn place(of: &Value) -> usize {
    usize::try_from(number(of)).expect("a place")
}

pub fn codes(of: &Value) -> Vec<CardId> {
    of.as_array().expect("codes").iter().map(|n| CardId(number(n))).collect()
}

pub fn parsed(of: &Element) -> Value {
    serde_json::from_str(&json::write(of).expect("JSON")).expect("JSON")
}

/// The scripts, and what they are played with.
pub struct Asked {
    pub cards: Vec<Card>,
    pub decks: Vec<(String, Deck, Option<Object>)>,
    pub web: Vec<Value>,
    pub sidings: Vec<DeckSiding>,
    pub scripts: Vec<Value>,
    /// The whole of it.
    pub all: Value,
    /// Where it is kept.
    file: PathBuf,
}

impl Asked {
    pub fn read(part: &str) -> Self {
        let file = Self::file(part);
        Self::told(&Self::text(&file), file)
    }

    /// The same, its days said as what they are on the day this runs.
    pub fn read_today(part: &str) -> Self {
        let file = Self::file(part);
        Self::told(&said::today(&Self::text(&file)), file)
    }

    fn file(part: &str) -> PathBuf {
        let own = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/pages");
        let folder = std::env::var("NEUE_BUILDER_ASKED").unwrap_or_else(|_| own.to_string());
        format!("{folder}/{part}.json").into()
    }

    fn text(file: &Path) -> String {
        std::fs::read_to_string(answers::kept(file)).unwrap_or_else(|why| panic!("{}: {why}", file.display()))
    }

    fn told(whole: &str, file: PathBuf) -> Self {
        let all: Value = serde_json::from_str(whole).expect("JSON");
        assert_eq!(all["format"], 1);
        let rows = |key: &str| all[key].as_array().expect("a list").clone();
        let payload = |of: &Value| (!of.is_null()).then(|| said::object(&of.to_string()));
        let deck = |of: &Value| {
            let deck = Deck { main: codes(&of[1]), extra: codes(&of[2]), side: codes(&of[3]) };
            (of[0].as_str().expect("a name").to_string(), deck, payload(&of[4]))
        };
        let siding = |of: &Value| deck_siding::read(Some(&said::object(&json!({ "siding": of }).to_string())));
        Asked {
            cards: rows("cards").iter().map(said::card).collect(),
            decks: rows("decks").iter().map(deck).collect(),
            web: rows("web"),
            sidings: rows("sidings").iter().map(siding).collect(),
            scripts: rows("scripts"),
            all,
            file,
        }
    }
}

/// A phone's index along the bottom.
const TABS: [&str; 13] =
    ["01", "Builder", "02", "Decks", "03", "Siding", "04", "Format", "05", "Prep", "07", "Duel", "Settings"];

/// The same beside the page of a phone lying down.
const STRIP: [&str; 8] = ["Builder", "Decks", "Siding", "Format", "Prep", "Duel", "Settings", "Search"];

/// The ways of bringing a deck in that only a device has.
const SCANS: [&str; 2] = ["Scan a QR code", "A picture of a QR code"];

/// Whether the app made `id` itself.
pub fn minted(id: &str) -> bool {
    match id.split_once('-') {
        Some(("m", rest)) => rest.len() >= 6 && rest.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()),
        // An event's, a game's or a round's: when it was made, and four figures more.
        Some(("ev" | "g" | "r", rest)) => rest.split_once('-').is_some_and(|(at, _)| at.len() >= 6),
        _ => id.len() == 36 && id.split('-').map(str::len).eq([8, 4, 4, 4, 12]),
    }
}

/// The keys in `words` by their names, as Kotlin's page was read, where a Mac writes them in signs run together.
pub fn named_keys(words: &str) -> String {
    let (mut said, mut held) = (String::new(), [false; 3]);
    for letter in words.chars() {
        if let Some(at) = ['\u{2318}', '\u{2325}', '\u{21e7}'].iter().position(|sign| *sign == letter) {
            held[at] = true;
            continue;
        }
        for (held, name) in std::mem::take(&mut held).into_iter().zip(["Ctrl ", "Alt ", "Shift "]) {
            said += if held { name } else { "" };
        }
        match letter {
            '\u{21a9}' => said += "Enter",
            '\u{2326}' => said += "Del",
            '\u{232b}' => said += "Backspace",
            _ => said.push(letter),
        }
    }
    said
}

/// The app a script is played on, and what is kept between its steps.
pub struct Steps {
    pub window: Window,
    /// The notes with an Undo said so far.
    pub notes: Vec<Note>,
    /// Ids made as it is played, by the order they were first met in.
    pub made: Vec<String>,
    /// A card's place in the pool by its name.
    places: HashMap<String, usize>,
    /// What the window's own bar begins with on the page: its number and its name.
    bar: [&'static str; 2],
    /// Whether each press is a finger's on a phone of its real height, and what it could not reach there ([`Steps::reached`]).
    pub fingers: Option<Vec<String>>,
    /// Everything on the page there was to press at some step, which a finger was brought to once.
    sought: HashSet<String>,
    /// Where the script is kept.
    file: PathBuf,
}

/// The least a finger is given to press, in dp.
const LEAST: f32 = 40.0;

/// What is said of a thing lower than that.
pub const LOWER: &str = " dp high, ";

/// What drawn scripts meet lower than that, and those kept do not: in Kotlin's app too (B1053).
const LOW: [&str; 5] = ["colour:", "present:prop:", "shootout:behind:", "shootout:card:", "siding:card:"];

impl Steps {
    /// The app on the made-up decks and their web, `script`'s own deck on the builder, on a phone where it is one's; `sets` before
    /// anything is read.
    pub fn of(asked: &Asked, script: &Value, tall: i32, bar: [&'static str; 2], sets: impl FnOnce(&mut App)) -> Self {
        let on = &script["on"];
        let phone = script["phone"] == true;
        // A phone lies down for Present, its index beside the page.
        let (form, wide) = match phone {
            true if bar[1] == "Present" => (Form::Phone { tall: false }, 860 + tokens().grid.strip),
            true => (Form::Phone { tall: true }, 412),
            false => (Form::Desk, 1920),
        };
        // A phone's page is one column, all of it in sight.
        let tall = if phone { tall.max(6104) } else { tall };
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let mut window = Window { hands: Hands::new(form, wide, tall, 1.0), dir };
        let app = &mut window.hands.app;
        app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the database")));
        app.folder = Some(root);
        let library = app.library.as_deref().expect("a library");
        for (n, (name, deck, extended)) in asked.decks.iter().enumerate() {
            decks::save(library, &format!("deck-{n}"), name, deck, extended.as_ref(), "", 1).expect("saved");
        }
        let entry = |of: &Value| WebEntry {
            deck_id: of[0].as_str().expect("a deck").to_string(),
            mine: of[1] == true,
            share: of[2].as_i64().map(|_| number(&of[2])),
            share_source: None,
        };
        let web = DeckWeb {
            id: "web-1".into(),
            name: "The regional".into(),
            notes: String::new(),
            entries: asked.web.iter().map(entry).collect(),
            updated_at_epoch_ms: 0,
        };
        prefs::save_webs(library, &WebLibrary { webs: vec![web] }).expect("kept");
        sets(app);
        webs::start(app);
        app.builder.renew_pool(CardIndex::build(asked.cards.clone()));
        app.builder.new_deck();
        app.builder.dirty = false;
        app.update_settings(|s| {
            s.auto_save_on = false;
            // What a finger does, said once as the window opens.
            s.touch_intro_seen = true;
        });
        if let Some(on) = on.as_i64() {
            assert!(library::load(app, &format!("deck-{on}")));
        }
        app.builder.toast = None;
        let places = asked.cards.iter().enumerate().map(|(n, c)| (c.name.clone(), n)).collect();
        let file = asked.file.clone();
        Steps { window, notes: Vec::new(), made: Vec::new(), places, bar, fingers: None, sought: HashSet::new(), file }
    }

    /// Whether it is a phone.
    pub fn phone(&self) -> bool {
        self.window.hands.app.builder.form.phone()
    }

    pub fn met(&mut self, id: &str) -> String {
        if !minted(id) {
            return id.to_string();
        }
        let at = self.made.iter().position(|own| own == id).unwrap_or_else(|| {
            self.made.push(id.to_string());
            self.made.len() - 1
        });
        let of = if id.len() == 36 { "deck" } else { id.split('-').next().unwrap_or_default() };
        format!("{of}-<{}>", at + 1)
    }

    pub fn renamed(&mut self, of: Value) -> Value {
        match of {
            Value::String(s) => Value::String(self.met(&s)),
            Value::Array(all) => all.into_iter().map(|v| self.renamed(v)).collect(),
            Value::Object(all) => all.into_iter().map(|(k, v)| (k, self.renamed(v))).collect::<Map<_, _>>().into(),
            other => other,
        }
    }

    /// A file's words, the ids the app made in them named, and a payload's keys in the order of their letters: the decks here were
    /// read into another's.
    pub fn told(&mut self, text: &str) -> String {
        let sorted = |line: &str| match line.strip_prefix('{') {
            Some(_) => serde_json::from_str::<Value>(line).expect("a payload").to_string(),
            None => line.to_string(),
        };
        let text = text.split('\n').map(sorted).collect::<Vec<_>>().join("\n");
        let made = |id: &&str| minted(id) && id.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit());
        let mut out = String::new();
        let mut rest = text.as_str();
        while let Some(letter) = rest.chars().next() {
            let id = rest.get(..36).filter(made);
            let taken = id.map_or(letter.len_utf8(), str::len);
            out += &id.map_or_else(|| letter.to_string(), |id| self.met(id));
            rest = &rest[taken..];
        }
        out
    }

    /// Every deck as it is kept: its name, how many cards, what is written of it and its plans.
    pub fn decks(&mut self) -> Value {
        let mut all: Vec<Value> = Vec::new();
        for deck in self.window.kept() {
            let siding = deck.extended.as_ref().and_then(|e| e.get(deck_siding::KEY)).map(parsed);
            let siding = siding.map(|s| self.renamed(s));
            let keys = deck.extended.as_ref().map(|e| {
                let mut keys: Vec<String> = e.entries().map(|(key, _)| key.to_string()).collect();
                keys.sort();
                keys
            });
            let of = &deck.entry.deck;
            let counts = [of.main.len(), of.extra.len(), of.side.len()];
            all.push(json!([self.met(&deck.entry.id), deck.entry.name, counts, keys, siding]));
        }
        all.sort_by_key(|deck| deck[0].as_str().expect("an id").to_string());
        all.into()
    }

    /// Everything the page says, in the order it is read: a card as `[its place in the pool]`, a field after `=`.
    pub fn words(&self) -> Vec<String> {
        self.words_but(|_| false)
    }

    /// The same without what is `left` out.
    pub fn words_but(&self, left: impl Fn(&neue_kit::layout::Reading) -> bool) -> Vec<String> {
        let all = self.window.hands.page.readings().into_iter().filter(|r| !left(r)).collect();
        let said = self.said_in(all);
        // The window's own bar is round it: the page's number and name, a subject the page gave it, and the way to another.
        assert_eq!(said[..2], self.bar);
        let mut said = if self.phone() {
            // And a phone's index along the bottom, which is not there over a keyboard.
            assert_eq!(said[2], "More");
            let lies = self.window.hands.app.builder.form == Form::Phone { tall: false };
            let index: &[&str] = if lies { &STRIP } else { &TABS };
            match said.windows(index.len()).position(|run| run == index) {
                Some(tabs) => [&said[3..tabs], &said[tabs + index.len()..]].concat(),
                None => said[3..].to_vec(),
            }
        } else {
            let bar = said.iter().position(|words| words == "\u{2197}").expect("the bar");
            [&said[2..bar], &said[bar + 1..]].concat()
        };
        // Those moved against one share stand in no order in Kotlin (`side_coverage.rs`).
        for run in said
            .chunk_by_mut(|a, b| a.contains(" \u{2014} a candidate for ") && b.contains(" \u{2014} a candidate for "))
        {
            run.sort();
        }
        said
    }

    fn said_in(&self, mut all: Vec<neue_kit::layout::Reading>) -> Vec<String> {
        // A card picked out is described where it is and again where it is drawn, a little larger.
        all.dedup_by(|b, a| {
            let near = (0..4).all(|i| (a.exact[i] - b.exact[i]).abs() < 9.0);
            (a.property, &a.value) == (b.property, &b.value) && near
        });
        if self.phone() {
            // Kotlin's grid of a deck's cards makes only those in sight, and a phone's has most of them below.
            all.retain(|r| r.property != Property::ContentDescription || r.bounds.width > 0);
        }
        let said = all.into_iter().filter_map(|r| match r.property {
            Property::EditableText => Some(format!("={}", r.value)),
            Property::ContentDescription => self.places.get(&r.value).map(|at| format!("[{at}]")),
            // Kotlin's names three decks that are played; there it is `a name` as well.
            Property::Text if r.value == "The deck\u{2019}s name" => Some("a name".into()),
            Property::Text if cfg!(target_os = "macos") => Some(named_keys(&r.value)),
            Property::Text => Some(r.value),
        });
        let said: Vec<String> = said.filter(|words| !words.is_empty()).collect();
        said
    }

    /// What the step said, and whether it can be taken back.
    pub fn said(&mut self) -> Value {
        let app = &mut self.window.hands.app;
        if let Some(toast) = app.builder.toast.take() {
            return json!([toast.words, false]);
        }
        let Some(note) = app.notes.said().cloned() else { return Value::Null };
        app.notes = Notes::default();
        let said = json!([note.words(), note.acts()]);
        // The scripts count the Undos Kotlin's page had: a round's, and one taken out's, are the Rust app's own.
        let ours = note.words().starts_with("Round ") || note.words().ends_with(" is taken out");
        if note.acts() && !ours {
            self.notes.push(note);
        }
        said
    }

    /// Everything to press whose name begins with `of`, in the page's order.
    pub fn presses(&self, of: &str) -> Vec<String> {
        let all = self.window.hands.page.presses();
        all.into_iter().filter(|(press, _)| press.name.starts_with(of)).map(|(press, _)| press.name.clone()).collect()
    }

    /// The words of what is called `name`, one after another, as they stand in it.
    pub fn words_of(&self, name: &str) -> Vec<String> {
        let page = &self.window.hands.page;
        let at = page.press_at(name).expect("a press");
        if self.phone() && page.whole(name) != Some(at) {
            // Cut off, as a row of tags runs on past a phone's edge: all it holds.
            return self.words_in(name);
        }
        self.words_at(at)
    }

    /// Everything the first called `name` holds, cut off or not, and nothing that lies under it.
    pub fn words_in(&self, name: &str) -> Vec<String> {
        self.said_in(self.window.hands.page.part(name).expect("a press").readings())
    }

    /// The words that stand in `at`.
    pub fn words_at(&self, at: [f32; 4]) -> Vec<String> {
        // By where the middle of each is: a mark on a card may stand out of it a little.
        let within = |r: &neue_kit::layout::Reading| {
            let (x, y) = (f32::midpoint(r.exact[0], r.exact[2]), f32::midpoint(r.exact[1], r.exact[3]));
            // What a phone's edge cuts off whole stands nowhere.
            let there = !self.phone() || r.bounds.width > 0;
            there && x >= at[0] && y >= at[1] && x <= at[2] && y <= at[3]
        };
        self.said_in(self.window.hands.page.readings().into_iter().filter(within).collect())
    }

    /// The Undo of the note `at`, pressed now.
    pub fn undo(&mut self, at: usize) {
        let note = self.notes[at].clone();
        self.window.hands.app.notes.say(note);
        self.window.settled();
        self.press("shell:note");
    }

    pub fn ask(&mut self, name: &str, ask: Ask) {
        assert!(self.window.has(name), "nothing called {name}: {:?}", self.presses(""));
        if self.fingers.is_some() {
            return self.finger(name, false);
        }
        let does = Does::Press(name.to_string());
        self.window.hands.dispatch(Input::Asked(&does, ask));
        self.window.settled();
    }

    /// The menu of what is called `name`: a right-click's, and a held finger's.
    pub fn context(&mut self, name: &str) {
        if self.fingers.is_some() {
            return self.finger(name, true);
        }
        self.window.right_click(name);
        self.window.hands.dispatch(Input::Left);
        self.window.settled();
    }

    /// A finger put on the middle of what is called `name`, on a phone 360 by 800 dp or lying 800 by 360, once it is scrolled to;
    /// then the whole page in sight again, as it is asked. What is not there, is covered or cut off, or is lower than a finger
    /// is given, is said.
    fn finger(&mut self, name: &str, held: bool) {
        let whole = self.window.hands.size;
        let lies = self.window.hands.app.builder.form == Form::Phone { tall: false };
        self.window.hands.size = if lies { (800, 360) } else { (360, 800) };
        self.window.hands.lay_out();
        let was = self.window.hands.app.scrolls.clone();
        let open = self.window.hands.app.menu.is_some();
        let all = self.presses("");
        // What is under a menu or a dialog waits for it to go.
        let over = all.iter().rposition(|name| name == "shell:veil").map_or(0, |veil| veil + 1);
        for other in all.into_iter().skip(over) {
            let there = !other.is_empty() && (!open || other.starts_with(MENU));
            if there && self.window.has(&other) && other != name && self.sought.insert(other.clone()) {
                let fault = self.reached(&other);
                self.faulty(&other, fault);
            }
        }
        self.window.hands.app.scrolls.clone_from(&was);
        if lies {
            // A narrower bar keeps some of its words in a menu: what is pressed is what Kotlin's had, as wide as it was asked.
            self.window.hands.size = (whole.0, 360);
        }
        self.window.hands.lay_out();
        let fault = self.reached(name);
        let brought = self.window.hands.app.scrolls.clone();
        self.faulty(name, fault);
        let hands = &mut self.window.hands;
        // What a finger cannot do is done as a screen reader does it, for the steps after it.
        let at = hands.page.press_at(name).map(|r| (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
        let hit = at.filter(|at| hands.page.pressed(at.0, at.1).is_some_and(|(press, _)| press.name == name));
        match hit {
            Some(at) if held => {
                hands.finger(0, neue_pages::fingers::FingerPhase::Down, at);
                hands.wait(700);
                hands.finger(0, neue_pages::fingers::FingerPhase::Up, at);
            }
            Some(at) => hands.tap(at),
            None => {
                hands.size = whole;
                hands.lay_out();
                let does = Does::Press(name.to_string());
                hands.dispatch(Input::Asked(&does, if held { Ask::Other } else { Ask::Press }));
            }
        }
        self.window.settled();
        let hands = &mut self.window.hands;
        // Two taps a moment apart are a double-tap.
        hands.clock += 1_000;
        // Lists scrolled only to reach it go back.
        for (list, by) in brought {
            if hands.app.scrolls.get(&list) == Some(&by) {
                match was.get(&list) {
                    Some(by) => hands.app.scrolls.insert(list, *by),
                    None => hands.app.scrolls.remove(&list),
                };
            }
        }
        hands.size = whole;
        hands.lay_out();
        self.window.settled();
    }

    fn faulty(&mut self, name: &str, fault: Option<String>) {
        let Some(fault) = fault else { return };
        let words = if self.window.has(name) { self.words_of(name).join(" ") } else { String::new() };
        self.fingers.get_or_insert_default().push(format!("{name} ({words}): {fault}"));
    }

    /// What keeps a finger from what is called `name`, every list round it scrolled to it first.
    fn reached(&mut self, name: &str) -> Option<String> {
        for _ in 0..3 {
            let hands = &mut self.window.hands;
            for at in 0..hands.page.standing("scroll:", name).map_or(0, |all| all.len()) {
                let Some((list, room, own)) = hands.page.standing("scroll:", name).and_then(|all| all.get(at).cloned())
                else {
                    break;
                };
                // Down a page, or along a row that runs on past its edge.
                let across = list.contains("across") || list.contains("strip");
                let along = across && own[1] >= room[1] && own[3] <= room[3] && (own[0] < room[0] || own[2] > room[2]);
                let i = usize::from(!along);
                let by = f32::midpoint(own[i], own[i + 2]) - f32::midpoint(room[i], room[i + 2]);
                let Some((from, most)) = hands.page.scroll(&list) else { break };
                hands.app.scrolls.insert(list, (from as f32 + by).clamp(0.0, most as f32));
                hands.lay_out();
            }
        }
        let page = &self.window.hands.page;
        let folds = name.starts_with("shootout:tag:") || name == "shootout:note:on";
        if folds && page.press_at(name).is_none() && page.press_at("shootout:reasons").is_some() {
            // Behind one word on a phone as low as this (B1054, which `shootout.rs` presses).
            return self.reached("shootout:reasons");
        }
        let Some(at) = page.press_at(name) else { return Some("not on the page".into()) };
        let own = page.standing("scroll:", name).and_then(|all| all.first().map(|(.., own)| *own));
        let own = own.or_else(|| page.whole(name)).unwrap_or(at);
        let (width, height) = self.window.hands.size;
        let sizes = format!("{at:?} of {own:?}");
        let inside = at[0] >= 0.0 && at[1] >= 0.0 && at[2] <= width as f32 && at[3] <= height as f32;
        if at[3] - at[1] < 1.0 || at[2] - at[0] < 1.0 || !inside {
            let round = page.standing("scroll:", name);
            return Some(format!("out of sight, {sizes}, in {round:?}"));
        }
        let middle = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
        let hit = page.pressed(middle.0, middle.1).map(|(press, _)| press.name.clone());
        if hit.as_deref() != Some(name) {
            return Some(format!("under {hit:?}, {sizes}"));
        }
        let short = |i: usize| (own[i + 2] - own[i]) - (at[i + 2] - at[i]) > 1.0 && at[i + 2] - at[i] < LEAST;
        if short(0) || short(1) {
            return Some(format!("cut off, {sizes}"));
        }
        (at[3] - at[1] < LEAST - 0.5).then(|| format!("{} dp high, {sizes}", at[3] - at[1]))
    }

    pub fn press(&mut self, name: &str) {
        self.ask(name, Ask::Press);
    }

    pub fn nth(&mut self, of: &str, at: usize) {
        let all = self.presses(of);
        let name = all.get(at).unwrap_or_else(|| panic!("no {of} at {at} of {all:?}")).clone();
        self.press(&name);
    }

    /// The field called `name` written over.
    pub fn write(&mut self, name: &str, words: &str) {
        self.ask(name, Ask::Focus);
        self.window.hands.dispatch(Input::Key("a", true, false, false));
        if words.is_empty() {
            self.window.key("delete");
        }
        for (at, line) in words.split('\n').enumerate() {
            if at > 0 {
                self.window.key("enter");
            }
            self.window.typed(line);
        }
        self.window.settled();
    }

    /// On a phone a press may open a menu, and a row of it another: the `at`th of each chosen, of the second the first two alone.
    /// What only a device has, its camera and its pictures, is not on Kotlin's desktop, where its page is asked.
    pub fn menus(&mut self, at: usize) -> Vec<Value> {
        let mut told = Vec::new();
        for at in [at, at % 2] {
            let Some(menu) = &mut self.window.hands.app.menu else { break };
            menu.rows.retain(|row| !SCANS.contains(&&*row.entry.label));
            told.push(self.menu(at));
        }
        told
    }

    /// The menu a press opened: its rows, the chosen one starred, and the `at`th chosen.
    pub fn menu(&mut self, at: usize) -> Value {
        let menu = self.window.hands.app.menu.as_ref().expect("a menu");
        let rows = menu.rows.iter().map(|row| {
            let e = &row.entry;
            format!("{}{}{}", if e.chosen { "* " } else { "" }, if e.disabled { "- " } else { "" }, e.label)
        });
        let rows: Vec<String> = rows.collect();
        let here =
            menu.rows.get(at).filter(|row| !row.entry.disabled).map(|row| format!("{MENU}{}:{}", menu.name, row.key));
        match here {
            Some(name) => self.press(&name),
            None => self.window.hands.app.menu = None,
        }
        self.window.settled();
        rows.into()
    }
}

/// A list as Kotlin has it after a step, from the one before and where the two differ.
pub fn spliced(was: &Value, change: &Value) -> Value {
    let was = was.as_array().expect("words");
    let (at, gone) = (place(&change[0]), place(&change[1]));
    let new = change[2].as_array().expect("words");
    was[..at].iter().chain(new).chain(&was[at + gone..]).cloned().collect()
}

/// Where `ours` and `theirs` differ, with what stands round it.
pub fn apart(ours: &Value, theirs: &Value) -> String {
    // Down to where two trees part.
    if let (Some(a), Some(b)) = (ours.as_object(), theirs.as_object()) {
        let key = a.keys().chain(b.keys()).find(|key| a.get(*key) != b.get(*key)).expect("a difference");
        return format!(".{key} {}", apart(&ours[key.as_str()], &theirs[key.as_str()]));
    }
    if let (Some(a), Some(b)) = (ours.as_array(), theirs.as_array())
        && a.len() == b.len()
        && let Some(at) = a.iter().zip(b).position(|(a, b)| a != b)
        && a[at].is_object()
    {
        return format!("[{at}]{}", apart(&a[at], &b[at]));
    }
    let (Some(a), Some(b)) = (ours.as_array(), theirs.as_array()) else {
        return format!("here {ours}\n   there {theirs}");
    };
    let front = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let back = a[front..].iter().rev().zip(b[front..].iter().rev()).take_while(|(a, b)| a == b).count();
    let from = front.saturating_sub(2);
    let cut = |all: &[Value]| Value::from(all[from..(all.len() - back + 1).min(all.len()).min(from + 24)].to_vec());
    format!("here {}\n   there {}", cut(a), cut(b))
}

/// What a page is, after a step and before it.
pub trait Plays {
    /// A step done, and what it answers.
    fn play(&mut self, step: &Value) -> Value;
    /// The same where what is done is in Kotlin's answer to it.
    fn played(&mut self, step: &Value, _answer: &Value) -> Value {
        self.play(step)
    }
    /// `step` as the page stands now, asked where answers are written: a control that says what it was pressed for (`_answer`) may stand at
    /// another place since.
    fn stands(&mut self, step: &Value, _answer: &Value) -> Value {
        step.clone()
    }
    /// What the step said, as [`Steps::said`] has it.
    fn said(&mut self) -> Value {
        self.steps().said()
    }
    /// Everything the step left, by name.
    fn left(&mut self) -> Map<String, Value>;
    fn steps(&mut self) -> &mut Steps;
}

/// What is a list of what a step leaves.
const LISTS: &[&str] = &["words", "events", "games"];

/// The first difference of a script; none where the page did as Kotlin's, nor where answers are written (`NEUE_ANSWERS_WRITE=1`),
/// which it is played to its end for.
pub fn difference(played: &mut impl Plays, script: &Value) -> Option<String> {
    if let Some(mut own) = Written::of(&played.steps().file, "pages/PageFixtureTest.kt", script, LISTS) {
        for (n, line) in script["steps"].as_array().expect("steps").iter().enumerate() {
            if n == 0 {
                own.begins(line, played.left());
                continue;
            }
            let step = played.stands(&line[0], &line[1]);
            let (answer, said) = (played.played(&step, &line[1]), played.said());
            played.steps().window.hands.lay_out();
            own.step(n, line, (step, answer), said, played.left());
        }
        own.ends();
        return None;
    }
    let mut theirs = script["steps"][0].as_object().expect("a state").clone();
    let tell = |n: usize, step: &Value, what: &str, how: String| {
        Some(format!("script {}, step {n}, {step}: {what}\n   {how}", script["script"]))
    };
    for (n, line) in script["steps"].as_array().expect("steps").iter().enumerate() {
        let step = if n == 0 { &Value::Null } else { &line[0] };
        if n > 0 {
            let answer = played.played(step, &line[1]);
            if answer != line[1] {
                return tell(n, step, "answers", apart(&answer, &line[1]));
            }
            let said = played.said();
            if said != line[2] {
                return tell(n, step, "says", apart(&said, &line[2]));
            }
            for (key, value) in line[3].as_object().expect("a change") {
                let list = LISTS.contains(&key.as_str());
                let now = if list { spliced(&theirs[key], value) } else { value.clone() };
                theirs.insert(key.clone(), now);
            }
            played.steps().window.hands.lay_out();
        }
        let ours = played.left();
        // What it says tells the most of what went another way.
        let words = theirs.get_key_value("words").into_iter();
        for (key, value) in words.chain(&theirs) {
            let own = ours.get(key).unwrap_or(&Value::Null);
            if own != value {
                return tell(n, step, key, apart(own, value));
            }
        }
        assert_eq!(ours.len(), theirs.len(), "script {}, step {n}", script["script"]);
    }
    None
}

/// The scripts asked on a phone, played again by a finger on one of its real height ([`Steps::finger`]): every step's answer and
/// all it left as Kotlin's page has them, and every press within reach but what is `known` to be out of it in Kotlin's too, each a
/// row of `docs/rust/BUGS.md` and still met. What was not, each thing once.
pub fn by_fingers<P: Plays>(asked: &Asked, known: &[(&str, &str)], of: impl Fn(&Value) -> P) {
    let mut told: Vec<String> = Vec::new();
    let mut scripts = 0;
    for script in asked.scripts.iter().filter(|script| script["phone"] == true) {
        scripts += 1;
        let mut played = of(script);
        played.steps().fingers = Some(Vec::new());
        let apart = difference(&mut played, script);
        told.extend(played.steps().fingers.take().unwrap_or_default());
        told.extend(apart);
    }
    assert!(scripts > 0, "nothing is asked on a phone");
    for (row, how) in known {
        let all = told.len();
        told.retain(|fault| !(fault.starts_with(row) && fault.contains(how)));
        assert!(told.len() < all, "{row} is within reach now: its row says otherwise");
    }
    told.retain(|fault| !LOW.iter().any(|row| fault.starts_with(row) && fault.contains(LOWER)));
    told.sort();
    told.dedup_by(|b, a| a.split(':').take(2).eq(b.split(':').take(2)));
    assert!(told.is_empty(), "{} out of a finger's reach\n{}", told.len(), told.join("\n"));
}
