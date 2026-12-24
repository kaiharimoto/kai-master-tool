//! The replay library (`ReplayLibraryDialog.kt`, `ReplayShelf.kt`, `ReplayPlay.kt`): every `DuelingBook` replay kept on this
//! computer, the courses' and the person's own, found by a player, a card or a course and read here a turn at a time beside
//! the study's notes. What is kept is read away from the window. A replay is added through the study's browser, which is not
//! here yet, and says so.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::course::course::{self, Course};
use neue_core::ai::course::db_replay::{self, DbReplay};
use neue_core::ai::course::replay_library::{self, Entry, Reading, Turn};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::replay::db_convert;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::Studies;
use super::monitor::pane;
use crate::ai::lazy::Lazy;
use crate::ai::stored;
use crate::desk::Input;
use crate::menus::Ask;
use crate::pages::duel::duels::Duels;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field, PageId};
use crate::work::{Came, Work};

const CLOSE: &str = "ai:replays:close";
const FIND: &str = "ai:replays:find";
const ADDRESS: &str = "ai:replays:address";
const ADD: &str = "ai:replays:add";
const NOTES: &str = "ai:replays:notes";
const PLAY: &str = "ai:replays:play";
const BROWSE: &str = "ai:replays:browse";
const REMOVE: &str = "ai:replays:remove";
/// What a replay begins with, then its id; and a game, then its number.
const ROW: &str = "ai:replays:row:";
const GAME: &str = "ai:replays:game:";
/// The two boxes.
const SHELF: &str = "scroll:dialog:ai:shelf";
const TURNS: &str = "scroll:dialog:ai:turns";

/// Said of a replay whose file is gone, or does not read as one.
const UNREAD: &str = "This replay could not be read: its file on this computer is gone or is not whole.";

/// What was kept of the replays, each parsed once while the library is open.
struct Kept {
    root: DataRoot,
    parsed: Mutex<HashMap<String, Arc<DbReplay>>>,
}

impl Kept {
    fn text(&self, path: &str) -> Option<String> {
        String::from_utf8(self.root.read(&format!("ai/{path}")).ok()?).ok()
    }

    fn raw(&self, e: &Entry) -> Option<String> {
        self.text(&if e.added() { replay_library::raw(&e.id) } else { course::replay_raw_path(&e.course, e.n) })
    }

    fn replay(&self, e: &Entry) -> Option<Arc<DbReplay>> {
        let parsed = || self.parsed.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(replay) = parsed().get(&e.id) {
            return Some(Arc::clone(replay));
        }
        let replay = Arc::new(db_replay::parse(&self.raw(e)?)?);
        parsed().insert(e.id.clone(), Arc::clone(&replay));
        Some(replay)
    }

    fn notes(&self, e: &Entry) -> Option<String> {
        if e.added() {
            return None;
        }
        self.text(&course::replay_notes_path(&e.course, e.n)).filter(|notes| !kotlin::is_blank(notes))
    }

    fn added(&self) -> Vec<replay_library::Added> {
        replay_library::read_index(self.text(&replay_library::index()).as_deref())
    }
}

/// Every replay, and those of them that are found.
type Listed = (Vec<Entry>, Vec<Entry>);
/// A replay's words and the study's notes on it.
type Opened = (Option<Reading>, Option<String>);

/// A game made our own log: as it is written, since a log is one window's, and what of it the table holds.
struct Made {
    record: String,
    moves: i32,
    notes: usize,
    unseen: usize,
}

/// The library, over the app.
struct Library {
    kept: Option<Arc<Kept>>,
    courses: Vec<Course>,
    find: String,
    address: String,
    writing: Option<Writing>,
    all: Rc<Vec<Entry>>,
    shown: Rc<Vec<Entry>>,
    /// The replay chosen, by its id, and what was read of it once it has been.
    chosen: Option<String>,
    opened: Option<Rc<Opened>>,
    game: i32,
    notes_shown: bool,
    /// What went wrong, or was done.
    said: Option<String>,
    looking: Option<Work<Listed>>,
    reading: Option<Work<Opened>>,
    playing: Option<Work<Result<Option<Made>, String>>>,
    list: Rc<Lazy>,
    turns: Rc<Lazy>,
}

/// The library opened.
pub fn open(app: &mut App) {
    let courses = app.with(|studies: &mut Studies, _| studies.courses().to_vec());
    let kept = app.folder.clone().map(|root| Arc::new(Kept { root, parsed: Mutex::default() }));
    let mut library = Library {
        kept,
        courses,
        find: String::new(),
        address: String::new(),
        writing: None,
        all: Rc::default(),
        shown: Rc::default(),
        chosen: None,
        opened: None,
        game: 1,
        notes_shown: false,
        said: None,
        looking: None,
        reading: None,
        playing: None,
        list: Rc::default(),
        turns: Rc::default(),
    };
    library.look(app);
    app.open_dialog(library);
}

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Whether a turn has a card moved in it, and not only words.
fn moved(turn: &Turn) -> bool {
    turn.lines.iter().any(|line| !line.chat)
}

/// `nth` of the games where cards were played, from 1, and how many those are.
fn played(reading: &Reading, game: i32) -> (Option<usize>, usize) {
    let games: Vec<i32> = reading.games.iter().filter(|g| g.turns.iter().any(moved)).map(|g| g.n).collect();
    (games.iter().position(|n| *n == game).map(|at| at + 1), games.len())
}

impl Library {
    /// The replays looked through again for what is asked.
    fn look(&mut self, app: &App) {
        let Some(kept) = self.kept.clone() else { return };
        let (courses, query) = (self.courses.clone(), self.find.clone());
        self.looking = Work::begin("ai-replays", app.waker.clone(), move |asked, tell| {
            let all = replay_library::entries(&courses, &kept.added());
            let cards = |e: &Entry| {
                // A replay is parsed only while it is still wanted.
                let replay = if asked.stopped() { None } else { kept.replay(e) };
                replay.map_or_else(Vec::new, |r| replay_library::cards(&r).into_iter().map(str::to_string).collect())
            };
            let shown = replay_library::search(&all, &query, &cards);
            if !asked.stopped() {
                tell.say((all, shown));
            }
        })
        .ok();
    }

    fn choose(&mut self, app: &App, id: &str) {
        if self.chosen.as_deref() == Some(id) {
            return;
        }
        self.chosen = Some(id.to_string());
        (self.game, self.notes_shown, self.opened) = (1, false, None);
        self.turns.to(0);
        let Some((kept, e)) = self.kept.clone().zip(self.pick().cloned()) else { return };
        self.reading = Work::begin("ai-replay", app.waker.clone(), move |_, tell| {
            tell.say((kept.replay(&e).map(|r| replay_library::reading(&r, true)), kept.notes(&e)));
        })
        .ok();
    }

    /// The replay chosen, whether or not it is among those found.
    fn pick(&self) -> Option<&Entry> {
        let id = self.chosen.as_ref()?;
        self.shown.iter().find(|e| e.id == *id).or_else(|| self.all.iter().find(|e| e.id == *id))
    }

    /// The replay at the address, added: it is opened once in the study's browser, which is not here yet.
    fn add(&mut self, app: &mut App) {
        let url = kotlin::trim(&self.address).to_string();
        self.address = String::new();
        self.said = match db_replay::id(&url) {
            None => Some("That is not a DuelingBook replay's address.".to_string()),
            Some(id) => {
                let there = self.all.iter().find(|e| e.id == id);
                let said = there.map(|e| format!("Already in the library: {}.", e.label()));
                if said.is_none() {
                    app.missing("Adding a replay");
                }
                said
            }
        };
    }

    /// A replay the person added taken out; a course's stays with its course.
    fn remove(&mut self, app: &App) {
        let Some((kept, e)) = self.kept.clone().zip(self.pick().filter(|e| e.added()).cloned()) else { return };
        let index = format!("ai/{}", replay_library::index());
        let read = |text: &str| replay_library::read_index(Some(text));
        let Some(added) = stored::to_change(&kept.root, &index, read) else {
            self.said = Some(
                "That replay could not be taken out: the list of the ones you added does not read, so it is left as it is."
                    .to_string(),
            );
            return;
        };
        let rest = replay_library::remove(&added, &e.id);
        let wrote = replay_library::write_index(&rest)
            .map_err(|why| format!("{why:?}"))
            .and_then(|text| kept.root.write(&index, text.as_bytes()).map_err(|why| why.to_string()));
        if let Err(why) = wrote {
            self.said = Some(format!("That replay could not be taken out: {why}"));
            return;
        }
        for path in [replay_library::raw(&e.id), replay_library::text(&e.id)] {
            let _ = kept.root.remove_file(&format!("ai/{path}"));
        }
        kept.parsed.lock().unwrap_or_else(PoisonError::into_inner).remove(&e.id);
        self.look(app);
    }

    /// The game on show made our own log, to be stepped through on the Duel page.
    fn play(&mut self, app: &App) {
        let Some((kept, e)) = self.kept.clone().zip(self.pick().filter(|e| !e.held_out).cloned()) else { return };
        let reading = self.opened.as_ref().and_then(|opened| opened.0.as_ref());
        let Some(n) = reading.and_then(|reading| played(reading, self.game).0) else { return };
        let cards = Arc::clone(&app.builder.cards);
        self.playing = Work::begin("ai-replay-play", app.waker.clone(), move |_, tell| {
            let code = |name: &str| cards.by_name(name).map(|card| card.id.0);
            let converted = kept.raw(&e).map(|raw| db_convert::convert(&raw, &e.label(), &code)).transpose();
            let made = converted.map_err(|thrown| thrown.what.to_string()).and_then(|converted| {
                let games = converted.flatten().map(|c| c.games).unwrap_or_default();
                // Its place among the games, else the first.
                let Some(game) = games.get(n - 1).or_else(|| games.first()) else { return Ok(None) };
                let record = DuelCodec::encode(&game.record).map_err(|why| format!("{why:?}"))?;
                let notes = usize::try_from(game.notes).unwrap_or(0);
                Ok(Some(Made { record, moves: game.moves, notes, unseen: game.unseen }))
            });
            tell.say(made);
        })
        .ok();
    }

    /// The game made put on the table, and the page turned to it; what of it the table could not hold is said.
    fn on_the_table(&mut self, app: &mut App, came: Result<Option<Made>, String>) {
        let could_not = |why: &str| format!("That replay could not be played: {why}.");
        let game = match came {
            Ok(Some(game)) => game,
            Ok(None) => {
                self.said = Some("That replay holds no game to play on the table.".to_string());
                return;
            }
            Err(why) => {
                self.said = Some(could_not(&why));
                return;
            }
        };
        let Some(record) = DuelCodec::decode(&game.record) else {
            self.said = Some(could_not("it did not read as a duel"));
            return;
        };
        let name = record.name.clone();
        let opened = DuelGame::of(&record).map_err(|thrown| thrown.what.to_string());
        let opened = opened.map(|log| app.with(|duels: &mut Duels, _| duels.open_game(&name, &log)));
        if let Err(why) = &opened {
            self.said = Some(could_not(why));
        }
        if opened != Ok(true) {
            return;
        }
        let of = |n: usize, one: &str, end: &str| (n > 0).then(|| format!("{n} {one}{} {end}", s(n)));
        let left = [of(game.notes, "play", "kept in words"), of(game.unseen, "card", "never shown")];
        let said = std::iter::once(format!("Playing {name}: {} moves", game.moves)).chain(left.into_iter().flatten());
        app.note(said.collect::<Vec<_>>().join(" \u{b7} "));
        app.go(PageId::Duel, None);
        // The page is turned on the next input, and this one is under way.
        app.waker.wake();
    }

    fn takes(&mut self, app: &App, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let text = writing.field.text().to_string();
                if writing.name == ADDRESS {
                    self.address = text;
                } else {
                    self.find = text;
                    self.list.to(0);
                    self.look(app);
                }
            }
        }
        true
    }
}

/// What a replay is, under its name.
fn about(e: &Entry) -> String {
    let games = usize::try_from(e.games).ok().filter(|n| *n > 0).map(|n| format!("{n} game{}", s(n)));
    let from = if e.added() {
        let note = if kotlin::is_blank(&e.note) { String::new() } else { format!(" \u{b7} {}", e.note) };
        format!("added{note}")
    } else {
        format!("{} \u{b7} replay {}, ch. {} \u{b7} {}", e.course_label, e.n, e.chapter, e.state)
    };
    let held = e.held_out.then(|| "held out for Ai's exam".to_string());
    games.into_iter().chain([from]).chain(held).collect::<Vec<_>>().join(" \u{b7} ")
}

fn row(kit: &Kit, e: &Entry, chosen: bool) -> Node {
    let name = if chosen {
        kit.nu_text(&e.label(), Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left)
    } else {
        kit.words_line(&e.label(), false, TextAlign::Left)
    };
    let press = Press::labelled(format!("{ROW}{}", e.id), e.label());
    let press = if chosen { press } else { press.caption("Read") };
    Node::column(0, Bias::START, vec![name, kit.words(&about(e), false, true)])
        .outside(vec![Modifier::FillMaxWidth, Modifier::Press(press)])
}

/// One turn: whose it is, and each thing done and said in it.
fn turn(kit: &Kit, t: &Turn) -> Node {
    let whose =
        if t.n == 0 { "Before the first turn".to_string() } else { format!("Turn {} \u{b7} {}", t.n, t.player) };
    let lines = t.lines.iter().map(|line| {
        if line.chat {
            kit.words(&format!("{}: \u{201c}{}\u{201d}", line.who, line.text), false, false)
        } else if line.phase {
            kit.words(&line.text, false, true)
        } else {
            let other = !kotlin::is_blank(&line.who) && line.who != t.player;
            let who = if other { format!("{}: ", line.who) } else { String::new() };
            kit.words(&format!("{who}{}", line.text), false, false)
        }
    });
    Node::column(0, Bias::START, std::iter::once(kit.label(&whose, true)).chain(lines).collect())
        .with(Modifier::FillMaxWidth)
}

impl Library {
    fn shelf(&self, kit: &Kit) -> Node {
        if self.shown.is_empty() {
            if !self.all.is_empty() {
                return kit.words("Nothing found.", false, true);
            }
            let none = "No replay yet. A course's replays come in as its study reads them; add any other by its address above.";
            return kit.words(none, false, true);
        }
        let (kit, list, shown) = (kit.clone(), Rc::clone(&self.list), Rc::clone(&self.shown));
        let chosen = self.chosen.clone();
        Node::build((Bias::START, Bias::START), move |within| {
            let size = (within.max_width, within.max_height);
            let one = |i: usize| row(&kit, &shown[i], chosen.as_deref() == Some(&shown[i].id));
            list.fitted((&kit, SHELF), size, (shown.len(), kit.px(10.0)), one)
        })
    }

    fn reader(&self, kit: &Kit) -> Node {
        let Some(e) = self.pick() else {
            let none = "Choose a replay to read it: each game, turn by turn, with what the players said.";
            return kit.words(none, false, true);
        };
        let name = kit.label(&e.label(), false);
        let opened = self.opened.as_ref();
        let Some((reading, notes)) = opened.and_then(|o| Some((o.0.as_ref()?, o.1.as_deref()))) else {
            // Kotlin says it is being read for good; here one that was read and holds nothing says so.
            let says = if opened.is_some() { UNREAD } else { "Reading it\u{2026}" };
            let parts = vec![name, kit.words(says, false, true)];
            return Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth);
        };
        let mut over = vec![name];
        let results = replay_library::results(reading);
        if !results.is_empty() {
            over.push(kit.words(&results.join(" \u{b7} "), false, false));
        }
        for (player, cards) in reading.cards.iter().filter(|(_, cards)| !cards.is_empty()) {
            let of = |(card, n): &(String, usize)| if *n > 1 { format!("{card} \u{d7}{n}") } else { card.clone() };
            let most: Vec<String> = cards.iter().take(6).map(of).collect();
            over.push(kit.words(&format!("{player} played most: {}", most.join(", ")), false, false));
        }
        over.push(self.ways(kit, e, reading, notes.is_some()));
        let between = kit.px(tokens().grid.line as f32);
        let turns = Rc::clone(&self.turns);
        let kit = kit.clone();
        let under = if let Some(notes) = notes.filter(|_| self.notes_shown) {
            let notes = notes.to_string();
            Node::build((Bias::START, Bias::START), move |within| {
                let size = (within.max_width, within.max_height);
                turns.fitted((&kit, TURNS), size, (1, 0), |_| kit.words(&notes, false, false))
            })
        } else {
            let (opened, game) = (Rc::clone(self.opened.as_ref().expect("it was read")), self.game);
            Node::build((Bias::START, Bias::START), move |within| {
                let games = opened.0.iter().flat_map(|reading| &reading.games);
                let of = games.into_iter().find(|g| g.n == game).map_or(&[][..], |g| &g.turns);
                let size = (within.max_width, within.max_height);
                turns.fitted((&kit, TURNS), size, (of.len(), between), |i| turn(&kit, &of[i]))
            })
        };
        pane(over, under)
    }

    /// Its games as words that stay on, then what can be done with the one read.
    fn ways(&self, kit: &Kit, e: &Entry, reading: &Reading, noted: bool) -> Node {
        let on = |on: bool| ActionStyle { toggled: Some(on), ..ActionStyle::default() };
        let mut out: Vec<Node> = Vec::new();
        for g in &reading.games {
            let shown = !self.notes_shown && self.game == g.n;
            out.push(kit.action(&format!("Game {}", g.n), on(shown)).pressing(Press::new(format!("{GAME}{}", g.n))));
        }
        if noted {
            out.push(kit.action("The study's notes", on(self.notes_shown)).pressing(Press::new(NOTES)));
        }
        let (at, many) = played(reading, self.game);
        let words = match at {
            Some(n) if many > 1 => format!("Play game {n} on the table"),
            _ => "Play on the table".to_string(),
        };
        let why = if e.held_out {
            // Branched into a what-if, Ai at the table would read the exam's own duel.
            Some("Held out for Ai's exam: read it here, but it is not put on the table")
        } else {
            (self.notes_shown || at.is_none()).then_some("Choose a game where cards were played")
        };
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let style = ActionStyle { disabled: why.is_some(), ..goes };
        out.push(kit.action(&words, style).pressing(Press::new(PLAY).unless(why.is_some(), why)));
        out.push(kit.action("Open on DuelingBook", goes).pressing(Press::new(BROWSE)));
        if e.added() {
            out.push(kit.action("Remove", ActionStyle::default()).pressing(Press::new(REMOVE)));
        }
        let above = kit.px((tokens().grid.unit * 2) as f32);
        Node::flow(0, Along::Start, 0, out).outside(vec![kit.flush_start(), Modifier::Padding(0, above, 0, 0)])
    }

    fn fields(&self, kit: &Kit, app: &App) -> Node {
        let field = |of: &'static str, value: &str, label: &str, placeholder: &str| {
            let (said, caret) = parts::written(self.writing.as_ref(), of, value);
            let field = kit.field_typed(said, Some(label), placeholder, caret, None);
            field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(of))]).weighted(1.0, true)
        };
        let studying = app.held::<Studies>().is_some_and(|studies| studies.running);
        let why = if studying {
            Some("A course is being studied in the browser: pause it first")
        } else {
            kotlin::is_blank(&self.address).then_some("Paste a replay's address first")
        };
        let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
        let row = vec![
            field(FIND, &self.find, "Find", "A player, a card, a course"),
            field(ADDRESS, &self.address, "Add a replay", "Its DuelingBook address"),
            kit.action("Add the replay", style).pressing(Press::new(ADD).unless(why.is_some(), why)),
        ];
        Node::row(kit.px(tokens().grid.gutter as f32), Bias::END, row).with(Modifier::FillMaxWidth)
    }
}

impl Dialog for Library {
    fn title(&self, _: &App) -> String {
        "Replays".to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let many = self.all.len();
        Some(format!(
            "Every DuelingBook replay kept on this computer: {many}. Read here, never from DuelingBook again."
        ))
    }

    fn width(&self) -> f32 {
        1180.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let grid = tokens().grid;
        let (line, unit) = (kit.px(grid.line as f32), kit.px(grid.unit as f32));
        let mut parts = vec![self.fields(kit, app)];
        if let Some(said) = &self.said {
            parts.push(kit.words(said, false, false).outside(vec![Modifier::Padding(0, unit * 2, 0, 0)]));
        }
        let pane = |of: Node| Node::column(0, Bias::START, vec![of]);
        let (list, words) = (pane(self.shelf(kit)), pane(self.reader(kit).weighted(1.0, false)));
        let (both, most) = if room >= kit.px(720.0) {
            let sides = vec![list.weighted(0.9, true), words.weighted(1.6, true)];
            (Node::row(kit.px((grid.gutter * 2) as f32), Bias::START, sides), 600.0)
        } else {
            let list = list.outside(vec![Modifier::HeightIn(0, kit.px(280.0))]);
            (Node::column(line, Bias::START, vec![list, words.weighted(1.0, false)]), 900.0)
        };
        let both = both.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Padding(0, line, 0, 0),
            Modifier::HeightIn(0, kit.px(most)),
        ]);
        parts.push(both.weighted(1.0, false));
        Some(Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            CLOSE => return After::Closes,
            FIND => self.writing = Some(Writing::new(FIND, &self.find, false)),
            ADDRESS => self.writing = Some(Writing::new(ADDRESS, &self.address, false)),
            ADD => self.add(app),
            NOTES => {
                self.notes_shown = true;
                self.turns.to(0);
            }
            PLAY => self.play(app),
            BROWSE => {
                if let Some(e) = self.pick() {
                    app.asked.push(Ask::Browse(e.url.clone()));
                }
            }
            REMOVE => self.remove(app),
            _ => {
                if let Some(id) = name.strip_prefix(ROW) {
                    self.choose(app, id);
                } else if let Some(n) = name.strip_prefix(GAME).and_then(|n| n.parse().ok()) {
                    (self.game, self.notes_shown) = (n, false);
                    self.turns.to(0);
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        if key == "enter" && self.writing.as_ref().is_some_and(|writing| writing.name == ADDRESS) {
            self.writing = None;
            self.add(app);
            return true;
        }
        self.takes(app, &Input::Key(key, false, false, false))
    }

    fn said(&mut self, app: &mut App, words: &str) -> bool {
        self.takes(app, &Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        match list {
            SHELF => Some(self.list.scrolled(pixels)),
            TURNS => Some(self.turns.scrolled(pixels)),
            _ => None,
        }
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let mut heard = false;
        // Opened before the courses were read.
        let courses = app.held::<Studies>().map(Studies::courses).filter(|now| now.len() != self.courses.len());
        if let Some(now) = courses {
            self.courses = now.to_vec();
            self.look(app);
        }
        if let Some(Came::Found((all, shown))) = self.looking.as_ref().and_then(Work::next) {
            (self.all, self.shown) = (Rc::new(all), Rc::new(shown));
            heard = true;
        }
        match self.reading.as_ref().and_then(Work::next) {
            Some(Came::Found(opened)) => {
                self.opened = Some(Rc::new(opened));
                heard = true;
            }
            Some(Came::Died(_)) => {
                self.opened = Some(Rc::new((None, None)));
                heard = true;
            }
            _ => {}
        }
        match self.playing.as_ref().and_then(Work::next) {
            Some(Came::Found(game)) => self.on_the_table(app, game),
            Some(Came::Died(why)) => self.on_the_table(app, Err(why)),
            _ => return heard,
        }
        self.playing = None;
        true
    }
}
