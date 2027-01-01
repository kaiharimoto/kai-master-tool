//! Two hands on one deck: the person's, on the window, and Claude's at the desk, each doing at any moment what it can do to the same one, by a
//! seed. What each was told is true, whose step it was is known, neither takes the other's for its own, and what either made stands until somebody
//! takes it back, also where the app is closed or ended by force between two of them.

mod desk;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use desk::{now, parsed};
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::standing::{NoneRuns, Standing};
use neue_core::ai::asked::Said;
use neue_core::ai::chat::ToolUse;
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::unwatched::Unwatched;
use neue_core::ai::report::book::guide_book;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::model::card::Card;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::operator::operator_door::Way;
use neue_core::operator::operator_tools as names;
use neue_core::siding::deck_siding::{DeckSiding, Matchup, SidePlan, Turn};
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_operator::center::{Center, Outside};
use neue_operator::desk::{CrewWrites, Desk};
use neue_operator::tools::{Tools, Who};
use neue_operator::window::{About, Window};
use neue_pages::desk::Input;
use neue_pages::edits::Hand;
use neue_pages::library;
use neue_pages::menus;
use neue_pages::reader::editing::{self, Place};
use neue_pages::reader::shelf;
use neue_pages::shootout::Shootouts;
use neue_pages::tools::{self, Caller};
use neue_pages::webs::{self, Webs};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

const DECK: &str = seed::DECK_ID;
const OTHER: &str = "made-up-other";

/// The crews' writes as the app keeps them, one keeper for the person and for Claude.
struct Writes(Standing);

impl Writes {
    fn new(root: &DataRoot) -> Arc<Self> {
        let files = Arc::new(AiFiles::new(root.clone()));
        Arc::new(Self(Standing::new(files, Box::new(NoneRuns), Box::new(|_| {}), now)))
    }
}

impl CrewWrites for Writes {
    fn of(&self, conversation: &str) -> Vec<CrewWrite> {
        self.0.writes().of(conversation)
    }
    fn unknown(&self, conversation: &str) -> Vec<Unwatched> {
        self.0.writes().outside().unknown_of(conversation)
    }
    fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        self.0.writes().keep(conversation, n, why)
    }
    fn undo(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        self.0.take_back(conversation, n, why)
    }
}

/// Chance that can be had again: xorshift.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % below as u64).expect("small")
    }
}

struct Two {
    dir: tempfile::TempDir,
    host: Host,
    center: Arc<Center>,
    window: Window,
    writes: Arc<Writes>,
}

fn open(at: &Path) -> (Host, Arc<Center>, Window, Arc<Writes>) {
    let root = DataRoot::open_at(&at.join("data")).expect("a data folder");
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
    host.set_window(1_600, 900, 1.0);
    let (window, writes) = (Window::default(), Writes::new(&root));
    let center = Center::new(Outside {
        root: root.clone(),
        secrets: Secrets::new(root, None),
        version: "9.9.9-test".to_string(),
        now,
        zone: |_| 0,
        says: Arc::new(|_| {}),
        window: window.clone(),
        tunnel: None,
        knocks: |_| Err("nobody asks".to_string()),
        crews: Some(writes.clone()),
        launch: None,
        releases: None,
        runs: None,
        changed: Box::new(|| {}),
    });
    (host, center, window, writes)
}

impl Two {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let library = neue_store::open(&root).expect("the library");
        let first = neue_store::decks::by_id(&library, DECK).expect("it reads").expect("the deck").entry.deck;
        neue_store::decks::save(&library, OTHER, "The other", &first, None, "", 1).expect("another deck");
        drop(library);
        let (mut host, center, window, writes) = open(dir.path());
        host.app.update_settings(|s| {
            let one = r#"{"id":"c","provider":"anthropic","model":"made-up"}"#;
            s.ai.connections = vec![kotlinx::decode(one, &kotlinx::Config::DEFAULT).expect("a connection")];
            s.ai.active = Some("c".to_string());
        });
        library::open_kept(&mut host.app, DECK);
        host.tick();
        Self { dir, host, center, window, writes }
    }

    /// Claude's call, answered by the window as the app answers it: whether it was refused, and what was said.
    fn claude(&mut self, name: &str, input: &str) -> (bool, String) {
        let call = ToolUse {
            id: "t".to_string(),
            name: name.to_string(),
            input: parsed(input),
            extra: None,
            extra_from: String::new(),
        };
        let center = Arc::clone(&self.center);
        let asks = std::thread::spawn(move || {
            let tools = Tools::new(center as Arc<dyn Desk>, Arc::default());
            let came = tools.call(&call, &Who { way: Way::Here, address: "127.0.0.1".to_string() });
            (came.is_error, came.content)
        });
        while !asks.is_finished() {
            self.window.answer(&mut self.host, &About::default);
            self.host.tick();
            std::thread::sleep(Duration::from_micros(200));
        }
        asks.join().expect("answered")
    }

    /// A call of Ai's own, in the run of the conversation `talk`, with every ask answered yes.
    fn ai(&mut self, talk: &str, name: &str, input: &str) -> (bool, String) {
        let call = ToolUse {
            id: "a".to_string(),
            name: name.to_string(),
            input: parsed(input),
            extra: None,
            extra_from: String::new(),
        };
        let of = talk.to_string();
        let calls = self.host.app.with(|tools: &mut tools::Host, _| tools.calls());
        let waiting = calls.ask(call, move || Caller { of: Some(of), ..Caller::default() });
        let asks = std::thread::spawn(move || waiting.wait());
        while !asks.is_finished() {
            self.host.tick();
            let asked = self.host.app.with(|tools: &mut tools::Host, _| tools.asking().map(|(id, _)| id));
            if let Some(id) = asked {
                self.host.app.with(|tools: &mut tools::Host, app| tools.say(app, id, Said::Confirmed(true)));
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        let came = asks.join().expect("answered").expect("an answer");
        (came.is_error, came.content)
    }

    /// The app closed as the person closes it, or ended by force, and opened again.
    fn again(&mut self, by_force: bool) {
        if !by_force {
            self.host.save();
        }
        let (host, center, window, writes) = open(self.dir.path());
        (self.host, self.center, self.window, self.writes) = (host, center, window, writes);
        self.host.tick();
    }

    fn kept(&self, id: &str) -> Deck {
        let library = self.host.app.library.as_deref().expect("a library");
        neue_store::decks::by_id(library, id).expect("it reads").expect("the deck").entry.deck
    }

    fn card(&self, n: usize) -> Arc<Card> {
        let cards = self.host.app.builder.cards.cards();
        Arc::new(cards[n % cards.len()].clone())
    }

    /// What the person is shown now, in the builder's note and the app's.
    fn shown(&self) -> String {
        let note = self.host.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
        format!("{} {note}", self.host.app.builder.said().unwrap_or_default())
    }
}

#[derive(Default)]
struct Found(BTreeMap<String, (usize, String)>);

impl Found {
    fn unless(&mut self, holds: bool, what: &str, how: &dyn Fn() -> String) {
        if !holds {
            self.0.entry(what.to_string()).or_insert_with(|| (0, how())).0 += 1;
        }
    }
}

/// What one step was, and what Claude was told where it was Claude's.
struct Done {
    does: &'static str,
    by: Hand,
    refused: bool,
    told: String,
}

/// How it stood before the step.
struct Before {
    deck: Deck,
    on: Option<String>,
    /// Whose the newest step of the history was.
    last: Option<Hand>,
}

impl Two {
    /// A key of the person's.
    fn presses(&mut self, action: DeskAction) {
        self.host.app.run(action);
        self.host.dispatch(Input::Tick);
    }

    /// Something the person does, or what befalls the app.
    fn person(&mut self, what: usize, dice: &mut Dice) -> &'static str {
        let card = self.card(dice.next(40));
        let state = &mut self.host.app.builder;
        match what {
            0..=2 => {
                state.add_card(&card, DeckSection::Main);
                "person adds"
            }
            3 => {
                let mut deck = state.deck.clone();
                deck.main.pop();
                state.set_cards(deck, "Took one out.");
                "person takes out"
            }
            4 => {
                self.presses(DeskAction::Undo);
                "person undoes"
            }
            5 => {
                self.presses(DeskAction::Redo);
                "person redoes"
            }
            6 => {
                self.presses(DeskAction::Save);
                "person saves"
            }
            7 => {
                let to = if state.deck_id.as_deref() == Some(DECK) { OTHER } else { DECK };
                library::open_kept(&mut self.host.app, to);
                "person opens the other"
            }
            _ => {
                let force = dice.next(2) == 0;
                self.again(force);
                if force { "ended by force" } else { "closed and opened" }
            }
        }
    }

    fn step(&mut self, dice: &mut Dice) -> Done {
        let what = dice.next(14);
        if what < 9 {
            let does = self.person(what, dice);
            return Done { does, by: Hand::Person, refused: false, told: String::new() };
        }
        let (does, (refused, told)) = match what {
            9..=10 => {
                let card = self.card(dice.next(40)).id.0;
                let input = format!(r#"{{"tool":"edit_deck","input":{{"ops":[{{"op":"add","card":"{card}"}}]}}}}"#);
                ("Claude adds", self.claude(names::AI_TOOL, &input))
            }
            11 => ("Claude undoes", self.claude(names::AI_TOOL, r#"{"tool":"undo","input":{}}"#)),
            12 => ("Claude presses Undo", self.claude(names::ACTION, r#"{"action":"UNDO"}"#)),
            _ => {
                let action = ["NEW_DECK", "REMOVE_SELECTED", "SAVE"][dice.next(3)];
                ("Claude presses a key", self.claude(names::ACTION, &format!(r#"{{"action":"{action}"}}"#)))
            }
        };
        Done { does, by: Hand::Claude, refused, told }
    }

    /// What has to hold after any step, whoever made it.
    fn judge(&self, was: &Before, done: &Done, found: &mut Found, how: &dyn Fn() -> String) {
        let (does, state, claudes) = (done.does, &self.host.app.builder, done.by == Hand::Claude);
        let changed = state.deck != was.deck;
        found.unless(!(done.refused && changed), &format!("{does}: refused, and the deck is another"), how);
        if !changed {
            return;
        }
        if ["person adds", "person takes out", "Claude adds", "Claude presses a key"].contains(&does) {
            let whose = state.history.undo.last().map(|step| step.by);
            found.unless(whose == Some(done.by), &format!("{does}: the step is said to be somebody else's"), how);
        }
        if ["Claude undoes", "Claude presses Undo"].contains(&does) {
            found.unless(was.last == Some(Hand::Claude), &format!("{does}: it took back another's"), how);
        }
        if does == "Claude adds" {
            found.unless(done.told.contains(&state.named()), "Claude adds: it is not told to which deck", how);
        }
        // The person's own save may be heard of meanwhile, and its word stands in place of the other.
        let shown = self.shown();
        if does == "Claude adds" && !shown.contains("Saved ") {
            found.unless(shown.contains("Claude: +1"), "Claude adds: the person is told that another did", &|| {
                format!("{}; shown: {shown}", how())
            });
        }
        // Their own Undo says whose step it took back where it was not theirs, and nothing of one that was.
        if does == "person undoes" {
            let told = shown.contains("Took back what Claude did: ");
            found.unless(
                told == (was.last == Some(Hand::Claude)),
                "person undoes: not told whose step it was",
                &|| format!("{}; shown: {shown}", how()),
            );
        }
        found.unless(!(claudes && done.refused), &format!("{does}: done though refused"), how);
    }

    /// What is on the disk once the app is open again, `told` being whether Claude was told that the last step was done.
    fn judge_kept(&self, was: &Before, does: &str, told: bool, found: &mut Found, how: &dyn Fn() -> String) {
        // One begun and given no card is nothing to keep.
        let Some(on) = was.on.as_deref().filter(|_| was.deck.total_cards() > 0) else { return };
        let stands = self.kept(on) == was.deck;
        match does {
            "closed and opened" => found.unless(stands, "closed and opened: the deck is not as it was left", how),
            // The person's own edit is kept in a second and a half. Claude was told of its own.
            "ended by force" => {
                found.unless(!told || stands, "ended by force: what Claude was told is done is gone", how);
            }
            _ => {}
        }
    }
}

/// The deck Claude last read or changed: another is never changed by it before it heard of it.
enum Knows {
    Nothing,
    /// By its id, which one that was never saved has not.
    Deck(Option<String>),
}

impl Knows {
    fn judge(&mut self, t: &Two, was: &Before, done: &Done, found: &mut Found, how: &dyn Fn() -> String) {
        if ["closed and opened", "ended by force"].contains(&done.does) {
            *self = Self::Nothing;
        }
        if done.by != Hand::Claude {
            return;
        }
        let changed = t.host.app.builder.deck != was.deck;
        let heard = done.told.contains("is on the builder now");
        if changed && done.does != "Claude presses a key" {
            // One that was never saved has its id from the save on.
            let same = !matches!(self, Self::Deck(seen) if *seen != was.on && seen.is_some());
            found.unless(same, &format!("{}: on a deck that it had not seen there", done.does), how);
        }
        if done.refused && heard {
            // Undo may bring back a deck as it was before its first save: that one is looked at again.
            let another = was.on.is_none() || !matches!(self, Self::Deck(seen) if *seen == was.on);
            found.unless(another, &format!("{}: refused for a deck that it had seen", done.does), how);
        }
        if heard || changed {
            *self = Self::Deck(t.host.app.builder.deck_id.clone());
        }
    }
}

fn run(seed: u64, steps: usize, found: &mut Found) {
    let (mut t, mut dice, mut knows) = (Two::new(), Dice(seed * 2_654_435_761 + 1), Knows::Nothing);
    let mut log: Vec<String> = Vec::new();
    // Whether the step before this one was Claude's, and made something.
    let mut told = false;
    for step in 0..steps {
        let state = &t.host.app.builder;
        let last = state.history.undo.last().map(|step| step.by);
        let was = Before { deck: state.deck.clone(), on: state.deck_id.clone(), last };
        let done = t.step(&mut dice);
        log.push(format!("{} {}", done.does, done.told));
        let from = log.len().saturating_sub(5);
        let how = || format!("seed {seed}, step {step}: {}", log[from..].join(" | "));
        t.judge(&was, &done, found, &how);
        t.judge_kept(&was, done.does, told, found, &how);
        knows.judge(&t, &was, &done, found, &how);
        told = done.by == Hand::Claude && t.host.app.builder.deck != was.deck;
        t.host.tick();
    }
}

#[test]
fn two_hands_on_one_deck() {
    let mut found = Found::default();
    let steps = std::env::var("NEUE_HANDS").ok().and_then(|n| n.parse().ok()).unwrap_or(150);
    for seed in 1..=8 {
        run(seed, steps, &mut found);
    }
    let all: Vec<String> = found.0.iter().map(|(what, (n, how))| format!("{n} × {what}\n    {how}")).collect();
    assert!(all.is_empty(), "\n{}", all.join("\n"));
}

/// What opens another deck says so, and what writes beside the deck says of which: a guide once went into the wrong one (B1860).
#[test]
fn an_answer_says_which_deck_it_was() {
    let mut t = Two::new();
    let first = t.host.app.builder.named();
    let import = r#"{"tool":"import_deck","input":{"name":"From a text","text":"3 Made-up Orchard"}}"#;
    let (refused, said) = t.claude(names::AI_TOOL, import);
    let both =
        said.contains("On the builder now: \u{201c}From a text\u{201d} (") && said.contains(&format!("({DECK})"));
    assert!(!refused && both, "{said}");
    let outline = r#"{"tool":"reader_guide","input":{"action":"set_outline","chapters":[{"title":"The plan"}]}}"#;
    let (refused, said) = t.claude(names::AI_TOOL, outline);
    assert!(!refused && said.contains("The deck: \u{201c}From a text\u{201d} ("), "{said}");
    // The person opens the first again: what Claude writes next is refused once, with both named, and then done.
    library::open_kept(&mut t.host.app, DECK);
    let (refused, said) = t.claude(names::AI_TOOL, outline);
    assert!(refused && said.contains(&first) && said.contains("From a text") && said.contains("is on the builder now"));
    let (refused, said) = t.claude(names::AI_TOOL, outline);
    assert!(!refused && said.contains(&format!("({DECK})")), "{said}");
    // What names its deck is not held by the one in view, and a read is not either.
    library::open_kept(&mut t.host.app, OTHER);
    let named = format!(r#"{{"tool":"hand_odds","input":{{"deck_id":"{DECK}","cards":["Made-up Lantern"]}}}}"#);
    assert!(!t.claude(names::AI_TOOL, &named).1.contains("is on the builder now"));
    // With Auto save off nothing is kept for it, and it hears that.
    t.host.app.builder.prefs.auto_save = false;
    let card = t.host.app.builder.deck.main[0].0;
    let less = format!(r#"{{"tool":"edit_deck","input":{{"ops":[{{"op":"remove","card":"{card}"}}]}}}}"#);
    t.claude(names::AI_TOOL, &less);
    let (refused, said) = t.claude(names::AI_TOOL, &less);
    assert!(!refused && said.ends_with("Not saved: Auto save is off."), "{said}");
    assert_ne!(t.kept(OTHER), t.host.app.builder.deck);
}

const AGAINST: &str = "Lanterns";

impl Two {
    fn siding(&self) -> DeckSiding {
        let library = self.host.app.library.as_deref().expect("a library");
        let stored = neue_store::decks::by_id(library, DECK).expect("it reads").expect("the deck");
        webs::siding_of(&self.host.app, &stored)
    }

    fn plan(&self, turn: Turn) -> SidePlan {
        self.siding().against(None, Some(AGAINST)).map(|m| m.plan(turn).clone()).unwrap_or_default()
    }

    /// The person's own hand on Siding, as its page keeps what they do.
    fn sides(&mut self, turn: Turn, plan: SidePlan) {
        let siding = self.siding();
        let made = || Matchup { id: webs::new_matchup(), name: AGAINST.to_string(), ..Matchup::default() };
        let matchup = siding.against(None, Some(AGAINST)).cloned().unwrap_or_else(made).with_plan(turn, plan);
        let next = siding.with_matchup(matchup);
        self.host.app.with(|w: &mut Webs, app| w.save_siding(app, DECK, &next)).expect("kept");
    }
}

/// Claude writes where nothing stands, and takes back its own last writing for as long as nobody has touched it (B1859). What the person has is
/// theirs: whatever Claude calls, it stays as it is.
#[test]
fn two_hands_on_one_plan() {
    let (mut took, mut asked) = (0, 0);
    for seed in 1..=6 {
        let (mut t, mut dice) = (Two::new(), Dice(seed * 2_654_435_761 + 1));
        let deck = t.kept(DECK);
        // What Claude wrote for each turn, where it stands untouched in this run of the app.
        let mut own: [Option<SidePlan>; 2] = [None, None];
        let mut log: Vec<String> = Vec::new();
        for step in 0..250 {
            let at = dice.next(2);
            let (turn, word) = [(Turn::First, "first"), (Turn::Second, "second")][at];
            let was = (t.plan(Turn::First), t.plan(Turn::Second));
            let here = t.plan(turn);
            let (out, into) = (deck.main[dice.next(20)], deck.side[dice.next(8)]);
            let what = dice.next(9);
            let mut said = String::new();
            match what {
                0 => t.sides(turn, SidePlan { out: vec![out], into: vec![into], ..SidePlan::default() }),
                1 => t.sides(turn, SidePlan { note: format!("{} Mine.", here.note), ..here.clone() }),
                2 => t.sides(turn, SidePlan::default()),
                3 => t.again(dice.next(2) == 0),
                4..=6 => {
                    let input = format!(
                        r#"{{"tool":"set_siding_plan","input":{{"deck_id":"{DECK}","against":"{AGAINST}","turn":"{word}","out":["{}"],"in":["{}"],"why":"It wins"}}}}"#,
                        out.0, into.0
                    );
                    said = t.claude(names::AI_TOOL, &input).1;
                }
                _ => {
                    let input = format!(
                        r#"{{"tool":"set_siding_plan","input":{{"deck_id":"{DECK}","against":"{AGAINST}","turn":"{word}","out":[],"in":[]}}}}"#
                    );
                    said = t.claude(names::AI_TOOL, &input).1;
                }
            }
            log.push(format!("{what} {word}: {said}"));
            let how = format!("seed {seed}, step {step}: {}", log[log.len().saturating_sub(6)..].join(" | "));
            let now = t.plan(turn);
            let (other, before) = if at == 0 { (t.plan(Turn::Second), was.1) } else { (t.plan(Turn::First), was.0) };
            assert_eq!(other, before, "the other turn's is another: {how}");
            match what {
                0..=2 => own[at] = own[at].take().filter(|plan| *plan == now),
                3 => {
                    own = [None, None];
                    assert_eq!(now, here, "opened again: {how}");
                }
                4..=6 if here.is_empty() && !now.is_empty() => {
                    assert!(said.contains("you may take it back"), "{how}");
                    own[at] = Some(now);
                }
                4..=6 => assert_eq!(now, here, "a plan that stood was written over: {how}"),
                _ if own[at].is_some() => {
                    assert!(
                        now.is_empty() && said.starts_with("Taken back: "),
                        "its own could not be taken back: {how}"
                    );
                    own[at] = None;
                    took += 1;
                }
                _ => {
                    assert_eq!(now, here, "the person's was taken out: {how}");
                    asked += usize::from(said.contains("Only the owner answers it"));
                }
            }
        }
    }
    assert!(took > 3 && asked > 3, "both were met: {took}, {asked}");
}

/// History names who made a step that is not the person's own.
#[test]
fn history_says_whose_a_step_was() {
    let mut t = Two::new();
    let card = t.card(20);
    t.host.app.builder.add_card(&card, DeckSection::Main);
    let other = t.card(22).id.0;
    let add = format!(r#"{{"tool":"edit_deck","input":{{"ops":[{{"op":"add","card":"{other}"}}]}}}}"#);
    assert!(!t.claude(names::AI_TOOL, &add).0);
    let rows = |t: &Two| -> Vec<String> {
        menus::history_menu(&t.host.app, (0.0, 0.0)).rows.iter().map(|row| row.entry.label.clone()).collect()
    };
    let told = rows(&t);
    let (claudes, own) = (format!("Claude: + {}", t.card(22).name), format!("+ {}", card.name));
    assert!(told.contains(&claudes) && told.contains(&own), "{told:?}");
    t.presses(DeskAction::Undo);
    assert!(rows(&t).contains(&claudes), "undone, it is Claude's still");
}

const CREW: &str = "night";
const MANY: i32 = 12;

impl Two {
    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join("data/ai").join(name)
    }

    /// A night's writes, each to a file of its own.
    fn night(&self) {
        let one = |n: i32| {
            let text = format!(
                r#"{{"n":{n},"task":"t1","role":"worker","tool":"memory","resource":"guide:{DECK}","words":"Line {n}","at":{},"path":"x/{n}.txt","kind":"file","before":"before {n}","after":"after {n}"}}"#,
                now() - 1_000
            );
            kotlinx::decode::<CrewWrite>(&text, &kotlinx::Config::DEFAULT).expect("a write")
        };
        let all: Vec<CrewWrite> = (1..=MANY).map(one).collect();
        for name in ["x", &format!("crews/{CREW}")] {
            std::fs::create_dir_all(self.file(name)).expect("a folder");
        }
        for n in 1..=MANY {
            std::fs::write(self.file(&format!("x/{n}.txt")), format!("after {n}")).expect("written");
        }
        std::fs::write(self.file(&format!("crews/{CREW}/outside.json")), r#"{"@desk":[]}"#).expect("written");
        let text = crew_review::write(&all).expect("text");
        std::fs::write(self.file(&format!("crews/{CREW}/wrote.json")), text).expect("written");
    }
}

/// A crew's writes, kept and undone by whichever hand comes first: each is decided once, by the one who was told so, with the name of whose it was;
/// the other is told that it is decided, and the file is as the decision says, also where the app was ended between two of them.
#[test]
fn two_hands_on_a_crews_writes() {
    for seed in 1..=12 {
        let (mut t, mut dice) = (Two::new(), Dice(seed * 2_654_435_761 + 1));
        t.night();
        let mut decided: BTreeMap<i32, (bool, Hand)> = BTreeMap::new();
        for step in 0..60 {
            let n = i32::try_from(dice.next(12)).expect("small") + 1;
            let (claude, keeps) = (dice.next(2) == 0, dice.next(2) == 0);
            let how = format!("seed {seed}, step {step}: {n}, by Claude {claude}, keeps {keeps}");
            let (done, said) = if claude {
                let op = if keeps { "keep" } else { "undo" };
                let input = format!(r#"{{"op":"{op}","conversation":"{CREW}","n":{n},"why":"It is so"}}"#);
                let (refused, said) = t.claude(names::CREW, &input);
                (!refused, said)
            } else {
                // As the panel and the phone do it.
                let did = if keeps { t.writes.0.writes().keep(CREW, n, "") } else { t.writes.0.take_back(CREW, n, "") };
                (did.is_ok(), did.err().unwrap_or_default())
            };
            assert_eq!(done, !decided.contains_key(&n), "{how}: {said}");
            if done {
                decided.insert(n, (keeps, if claude { Hand::Claude } else { Hand::Person }));
            } else {
                assert!(said.contains("decided already"), "{how}: {said}");
                // Claude hears which way, and whose it was where it was its own.
                let was = decided[&n];
                let way = if was.0 { "kept" } else { "undone" };
                assert!(!claude || said.contains(&format!("decided already: {way}")), "{how}: {said}");
            }
            if dice.next(8) == 0 {
                t.again(true);
            }
            for w in t.writes.of(CREW) {
                let Some((kept, by)) = decided.get(&w.n) else {
                    assert!(w.pending(), "{how}: {} is decided by nobody", w.n);
                    continue;
                };
                assert_eq!(
                    (w.state.as_str(), w.by_claude()),
                    (if *kept { "kept" } else { "undone" }, *by == Hand::Claude)
                );
                let file = std::fs::read_to_string(t.file(&format!("x/{}.txt", w.n))).expect("its file");
                assert_eq!(file, format!("{} {}", if *kept { "after" } else { "before" }, w.n), "{how}");
            }
        }
    }
}

/// A block that the person changed by hand after Claude read it is not written over before Claude has seen what they wrote.
#[test]
fn a_block_the_person_changed_is_not_written_over_unseen() {
    let mut t = Two::new();
    let guide =
        |t: &mut Two, rest: &str| t.claude(names::AI_TOOL, &format!(r#"{{"tool":"reader_guide","input":{rest}}}"#));
    assert!(!guide(&mut t, r#"{"action":"set_outline","chapters":[{"title":"The plan"}]}"#).0);
    let chapter = r#"{"action":"write_chapter","id":"The plan","chapter":{"title":"The plan","summary":"One thing","sections":[{"title":"Hold one back","blocks":[{"type":"text","text":"Hold one back until the other has been answered."}]}]}}"#;
    assert!(!guide(&mut t, chapter).0);
    let read = guide(&mut t, r#"{"action":"read_chapter","id":"The plan"}"#).1;
    assert!(
        read.contains("the-plan/hold-one-back/1") && !read.contains("The deck: "),
        "a read is told as it is: {read}"
    );
    let words = |t: &Two| {
        let text = shelf::read(&t.host.app, &format!("ai/guides/{DECK}.book.json"))
            .or_else(|| std::fs::read_to_string(t.file(&format!("guides/{DECK}.book.json"))).ok());
        let book = guide_book::read(text.as_deref()).expect("the guide").with_ids();
        let place = Place {
            chapter: "the-plan".to_string(),
            section: "the-plan/hold-one-back".to_string(),
            block: "the-plan/hold-one-back/1".to_string(),
            ..Place::default()
        };
        editing::edit_at(&book, &place).expect("its words")
    };
    let with = |words: &str| {
        format!(
            r#"{{"action":"replace_block","id":"The plan","block":"the-plan/hold-one-back/1","with":{{"type":"text","text":"{words}"}}}}"#
        )
    };
    // The person writes in it by hand, as the reader's own editor keeps it.
    let edit = words(&t);
    let draft = edit.parts.iter().map(|part| (part.key.clone(), "Mine: hold both back.".to_string())).collect();
    editing::save_text(&t.host.app, DECK, &edit, &draft).expect("kept");
    let (refused, said) = guide(&mut t, &with("Claude writes over it, and never saw what stood there."));
    assert!(refused && said.contains("Mine: hold both back."), "{said}");
    assert!(words(&t).parts[0].value.contains("Mine: "), "it stands");
    // A conversation of Ai's is held to what it was shown itself, whoever changed it meanwhile.
    let mut ai = |talk: &str, rest: &str| t.ai(talk, "reader_guide", rest);
    assert!(!ai("one", r#"{"action":"read_chapter","id":"The plan"}"#).0);
    assert!(!ai("two", r#"{"action":"read_chapter","id":"The plan"}"#).0);
    assert!(!ai("two", &with("The other conversation writes this, which the first never saw.")).0);
    let (refused, said) = ai("one", &with("The first writes over it all the same."));
    assert!(refused && said.contains("which the first never saw"), "{said}");
    assert!(!ai("one", &with("The first writes over it, having seen it now.")).0);
    let (refused, said) = guide(&mut t, &with("Claude too is told of what the first conversation made of it."));
    assert!(refused && said.contains("having seen it now"), "{said}");
    // Shown to it, it may be meant all the same.
    let (refused, said) = guide(&mut t, &with("Hold both back until one of them has been answered, as you wrote."));
    assert!(!refused, "{said}");
}

/// The rubric is the one of whatever matchup Shootout's page is on: Claude hears whose, and writes none that it was not told of.
#[test]
fn a_rubric_is_written_for_the_matchup_that_claude_heard_of() {
    let mut t = Two::new();
    let on = |t: &mut Two, deck: &str| {
        t.host.app.with(|s: &mut Shootouts, app| {
            s.prepare(app, Some(deck.to_string()), None);
            s.settle(app);
            assert_eq!(s.problem, None);
        });
    };
    let rubric =
        |t: &mut Two, rest: &str| t.claude(names::AI_TOOL, &format!(r#"{{"tool":"shootout_rubric","input":{rest}}}"#));
    let add = r#"{"action":"add","text":"A hand with no starter is a loss."}"#;
    on(&mut t, DECK);
    let (refused, said) = rubric(&mut t, r#"{"action":"read"}"#);
    assert!(!refused && said.contains("The rubric: \u{201c}"), "{said}");
    on(&mut t, OTHER);
    let (refused, said) = rubric(&mut t, add);
    assert!(refused && said.contains("Shootout is on \u{201c}The other\u{201d} now"), "{said}");
    let (refused, said) = rubric(&mut t, r#"{"action":"read"}"#);
    assert!(!refused && !said.contains("no starter"), "nothing was written: {said}");
    let (refused, said) = rubric(&mut t, add);
    assert!(!refused && said.contains("The rubric: \u{201c}The other\u{201d}."), "{said}");
}
