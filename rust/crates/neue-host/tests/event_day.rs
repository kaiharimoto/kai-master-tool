//! One whole day at an event, on a phone that ends the app between any two taps: nine rounds and a cut, rounds written wrongly and mended
//! later, taken out and put back, the phone turned, its clock set to another zone, midnight passed. After every step the same things are
//! asked of everything that says them: the rounds, the record, the next round and who it is against, the ledger, what Ai is told, and that
//! Practice says nothing else.

use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

use neue_core::ai::chat::ToolUse;
use neue_core::json::Object;
use neue_core::prep::prep_model::{DRAW, LOSS, REASON_TIME, WIN};
use neue_core::stored::generated::{PrepEvent, TestGame};
use neue_core::ydk::ydk_codec::YdkDocument;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;
use neue_pages::tools;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

thread_local! {
    /// How long after the morning it is, and how far this phone's clock is ahead of UTC.
    static PAST: Cell<i64> = const { Cell::new(0) };
    static AHEAD: Cell<i64> = const { Cell::new(0) };
    static BEGAN: Cell<i64> = const { Cell::new(0) };
}

/// The phone's own clock, which the test alone moves.
fn clock() -> i64 {
    BEGAN.get() + PAST.get()
}

/// How far the phone's zone is ahead; and the time the test moved on by, where the app reads a clock that was not handed over yet, as it
/// does while it is made.
fn zone(at: i64) -> i64 {
    AHEAD.get() + if at == clock() { 0 } else { PAST.get() }
}

const FOES: [&str; 4] = ["Glass Heron", "Marsh Choir", "Quiet Harbour", "Tin Orchard"];
/// A deck of the person's own web, which is at no event here.
const HOME: &str = "Paper Lantern";
const ENDS: [(&str, &str); 6] = [
    ("2\u{2013}0", WIN),
    ("2\u{2013}1", WIN),
    ("1\u{2013}2", LOSS),
    ("0\u{2013}2", LOSS),
    ("Draw", DRAW),
    ("Time", LOSS),
];

/// A round as the person wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Round {
    n: i32,
    who: String,
    end: usize,
}

/// Who is meant by what is typed: the deck of the field called so, a keyboard's space after it or no capital letters, or the words.
fn called(typed: &str) -> &str {
    let typed = neue_core::kotlin::trim(typed);
    FOES.into_iter().find(|foe| foe.eq_ignore_ascii_case(typed)).unwrap_or(typed)
}

/// What the person does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Foe(usize),
    Types(&'static str),
    Ends(usize),
    Undo,
    Mend(usize),
    Keep,
    TakeOut(usize),
    Killed,
    Away,
    Turned,
    Siding,
    Plan,
    Practice,
    Hours(i64),
    Zone(i64),
}

struct Day {
    root: DataRoot,
    host: Host,
    time: i64,
    lying: bool,
    rounds: Vec<Round>,
    against: String,
    /// The round being mended, and who is written of it.
    mending: Option<(i32, String)>,
    /// What the note's Undo gives back: the rounds and who was next.
    undo: Option<(Vec<Round>, Option<String>)>,
    said: Vec<Step>,
    _dir: tempfile::TempDir,
}

/// How wide and how tall the phone is, as it is held.
fn held(lying: bool) -> (u32, u32) {
    if lying { (1680, 824) } else { (824, 1680) }
}

fn open(root: &DataRoot, lying: bool) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.app.android = true;
    host.app.zone = zone;
    host.app.builder.form = Form::Phone { tall: !lying };
    host.app.update_settings(|settings| settings.touch_intro_seen = true);
    let (wide, tall) = held(lying);
    host.set_window(wide, tall, 2.0);
    host.app.with(|prep: &mut Prep, _| prep.clock = clock);
    host
}

impl Day {
    /// The morning; `apart` is a deck that stands in a web of its own, taken to an event on another field (B1772).
    fn new(apart: bool) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        BEGAN.set(neue_pages::library::now());
        PAST.set(0);
        // Nine in the morning, wherever that is.
        AHEAD.set(9 * HOUR - BEGAN.get().rem_euclid(24 * HOUR));
        let mut host = open(&root, false);
        let deck = host.app.builder.deck_id.clone().expect("a deck");
        let (web, deck) = host.app.with(|webs: &mut Webs, app| {
            let home = webs.create(app, "Home");
            webs.add(app, &home, HOME, &YdkDocument::default(), "").expect("a deck nobody brings");
            let web = webs.create(app, "The field");
            let of = if apart { &home } else { &web };
            let own = webs.add_from_library(app, of, &deck).expect("the person's own");
            webs.star(app, of, &own, true);
            for foe in FOES {
                webs.add(app, &web, foe, &YdkDocument::default(), "").expect("a deck of the field");
            }
            (web, own)
        });
        host.app.with(|prep: &mut Prep, app| {
            prep.new_event(app);
            let event = prep.active().expect("an event").clone();
            let day =
                PrepEvent { date: prep.today(), attendance: 300, web_id: Some(web), deck_id: Some(deck), ..event };
            // One game practised before the day, lost, which no round changes and which changes no round.
            let practised = TestGame {
                id: "practised".into(),
                deck_id: day.deck_id.clone(),
                opponent_name: "Somebody".into(),
                opponent: "Somebody".into(),
                result: LOSS.into(),
                game: 1,
                ..neue_core::kotlinx::constant(
                    r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#,
                )
            };
            prep.put_event(app, day, true, false);
            prep.log(app, practised);
        });
        let mut day = Day {
            root,
            host,
            time: 0,
            lying: false,
            rounds: Vec::new(),
            against: String::new(),
            mending: None,
            undo: None,
            said: Vec::new(),
            _dir: dir,
        };
        day.turns_to(PageId::Prep);
        day.tab(Tab::Day);
        day
    }

    fn lays(&mut self) {
        for _ in 0..2 {
            self.host.dispatch(Input::Tick);
            self.host.lay_out().expect("a page");
        }
    }

    fn turns_to(&mut self, page: PageId) {
        self.host.app.go(page, None);
        self.lays();
    }

    fn tab(&mut self, tab: Tab) {
        let at = Tab::ALL.iter().position(|one| *one == tab).expect("a tab");
        self.taps(&format!("prep:tab:{at}"));
    }

    /// A finger on what is called `name`, drawn into sight first.
    fn taps(&mut self, name: &str) {
        let foot: f32 = if self.lying { 824.0 } else { 1_680.0 - 130.0 };
        for down in (0..40).map(|n| n as f32 * 150.0) {
            self.host.app.scrolls.insert("scroll:prep".into(), down);
            self.host.invalidate();
            self.lays();
            let placed = &self.host.laid().expect("a page").placed;
            let Some(r) = placed.press_at(name) else { continue };
            // A note stands over the foot for a while, and a finger there is its own.
            let foot = placed.press_at("shell:note").map_or(foot, |note| foot.min(note[1] - 60.0));
            if r[1] < 130.0 || r[3] > foot {
                continue;
            }
            let (x, y) = (r[0].midpoint(r[2]), r[1].midpoint(r[3]));
            self.time += 1_000;
            for (phase, after) in [(FingerPhase::Down, 0), (FingerPhase::Up, 40)] {
                self.host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time: self.time + after }));
            }
            return self.lays();
        }
        panic!("no {name} to press after {:?}", self.said);
    }

    fn next(&self) -> i32 {
        (1..1_000).find(|n| self.rounds.iter().all(|r| r.n != *n)).expect("a round")
    }

    fn id(&self, n: i32) -> String {
        let prep = self.host.app.held::<Prep>().expect("Prep");
        prep.doc().games.iter().find(|g| g.round == Some(n)).expect("the round").id.clone()
    }

    /// Who the form says, which is the round's being mended while one is.
    fn form(&mut self) -> &mut String {
        match &mut self.mending {
            Some((_, who)) => who,
            None => &mut self.against,
        }
    }

    fn does(&mut self, step: &Step) {
        self.said.push(step.clone());
        PAST.set(PAST.get() + MINUTE);
        match step {
            Step::Foe(at) => {
                self.taps(&format!("prep:round-foe:{at}"));
                let who = self.form();
                *who = if called(who) == FOES[*at] { String::new() } else { FOES[*at].to_string() };
            }
            Step::Types(words) => {
                self.taps("prep:in:round");
                self.host.dispatch(Input::Query(words));
                self.lays();
                *self.form() = (*words).to_string();
            }
            Step::Ends(at) => {
                self.taps(&format!("prep:round:{at}"));
                let was = self.rounds.clone();
                if let Some((n, who)) = self.mending.take() {
                    self.write(n, &who, *at);
                    self.undo = Some((was, None));
                } else {
                    let (n, who) = (self.next(), std::mem::take(&mut self.against));
                    self.write(n, &who, *at);
                    self.undo = Some((was, Some(who)));
                }
            }
            Step::Undo => {
                let Some((rounds, against)) = self.undo.take() else { return };
                // It stands for a few seconds, and may have gone.
                if self.host.laid().is_none_or(|page| page.placed.press_at("shell:note").is_none()) {
                    return;
                }
                self.taps_note();
                self.rounds = rounds;
                if let Some(against) = against {
                    self.against = against;
                }
                // A round undone while it was being mended is not mended any more.
                let there = |n: &i32| self.rounds.iter().any(|r| r.n == *n);
                self.mending = self.mending.take().filter(|(n, _)| there(n));
            }
            Step::Mend(at) => {
                let Some(r) = self.rounds.get(*at).cloned() else { return };
                let id = self.id(r.n);
                self.taps(&format!("prep:mend:{id}"));
                let again = self.mending.as_ref().is_some_and(|(n, _)| *n == r.n);
                self.mending = (!again).then(|| (r.n, if r.who == "Unknown" { String::new() } else { r.who }));
            }
            Step::Keep => {
                if self.mending.is_none() {
                    return;
                }
                self.taps("prep:mended");
                let was = self.rounds.clone();
                let (n, who) = self.mending.take().expect("one");
                let end = self.rounds.iter().find(|r| r.n == n).expect("the round").end;
                self.write(n, &who, end);
                self.undo = Some((was, None));
            }
            Step::TakeOut(at) => {
                let Some(n) = self.rounds.get(*at).map(|r| r.n) else { return };
                let id = self.id(n);
                self.taps(&format!("prep:unlog:{id}"));
                self.undo = Some((self.rounds.clone(), None));
                self.rounds.retain(|r| r.n != n);
                if self.mending.as_ref().is_some_and(|(m, _)| *m == n) {
                    self.mending = None;
                }
            }
            _ => self.happens(step),
        }
        self.lays();
    }

    /// What a day does to the phone.
    fn happens(&mut self, step: &Step) {
        match step {
            Step::Killed => {
                self.host.out_of_sight();
                let host = std::mem::replace(&mut self.host, open(&self.root, self.lying));
                // Nothing of it runs again.
                std::mem::forget(host);
                (self.mending, self.undo) = (None, None);
                self.turns_to(PageId::Prep);
                let on = self.host.app.with(|prep: &mut Prep, _| prep.tab);
                if self
                    .host
                    .app
                    .with(|prep: &mut Prep, _| prep.active().is_some_and(|event| event.date == prep.today()))
                {
                    assert_eq!(on, Tab::Day, "it opens on the day, after {:?}", self.said);
                }
                self.tab(Tab::Day);
            }
            Step::Away => {
                self.host.out_of_sight();
                self.lays();
            }
            Step::Turned => {
                self.lying = !self.lying;
                self.host.app.builder.form = Form::Phone { tall: !self.lying };
                let (wide, tall) = held(self.lying);
                self.host.set_window(wide, tall, 2.0);
                self.lays();
            }
            Step::Siding => {
                self.turns_to(PageId::Siding);
                self.turns_to(PageId::Prep);
                self.mending = None;
            }
            Step::Plan => {
                let who = called(self.form()).to_string();
                self.taps("prep:round-siding");
                let said = self.host.lay_out().expect("a page").placed.readings();
                let says = |words: &str| said.iter().any(|r| r.value.contains(words));
                let of = if FOES.contains(&&*who) { format!("vs {who}") } else { String::new() };
                assert!(says(&of), "the plan is against {who:?}, after {:?}", self.said);
                assert!(!says(HOME), "nobody brings that, after {:?}", self.said);
                // A name that is no deck of the field is said, and answered with nobody else's plan.
                if of.is_empty() && !who.is_empty() {
                    let another = FOES.iter().find(|foe| says(&format!("vs {foe}")));
                    assert_eq!(another, None, "asked for {who:?}, after {:?}", self.said);
                    assert!(says(&format!("No deck here is called {who}")), "it is said, after {:?}", self.said);
                }
                self.turns_to(PageId::Prep);
                self.mending = None;
            }
            Step::Practice => {
                self.tab(Tab::Practice);
                let said = self.host.lay_out().expect("a page").placed.readings();
                let says = |words: &str| said.iter().any(|r| r.value == words);
                assert!(says("0-1-0"), "Practice counts what was practised alone, after {:?}", self.said);
                let mut odds = self.host.app.held::<Prep>().expect("Prep").scored(&self.host.app).calls.len();
                odds = odds.max(self.rounds.len());
                assert_eq!(
                    odds,
                    self.rounds.len(),
                    "no more rounds are weighed than were played, after {:?}",
                    self.said
                );
                self.tab(Tab::Day);
                self.mending = None;
            }
            Step::Hours(hours) => PAST.set(PAST.get() + hours * HOUR),
            Step::Zone(hours) => AHEAD.set(AHEAD.get() + hours * HOUR),
            _ => unreachable!("the person does it: {step:?}"),
        }
    }

    fn taps_note(&mut self) {
        let placed = &self.host.laid().expect("a page").placed;
        let r = placed.press_at("shell:note").unwrap_or_else(|| panic!("no Undo after {:?}", self.said));
        let (x, y) = (r[0].midpoint(r[2]), r[1].midpoint(r[3]));
        self.time += 1_000;
        for (phase, after) in [(FingerPhase::Down, 0), (FingerPhase::Up, 40)] {
            self.host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time: self.time + after }));
        }
        self.lays();
    }

    fn write(&mut self, n: i32, who: &str, end: usize) {
        let who = called(who);
        let who = if who.is_empty() { "Unknown" } else { who }.to_string();
        self.rounds.retain(|r| r.n != n);
        self.rounds.push(Round { n, who, end });
        self.rounds.sort_by_key(|r| r.n);
    }

    /// What `prep_state` tells Ai.
    fn told(&mut self) -> String {
        let call = ToolUse {
            id: "t".into(),
            name: "prep_state".into(),
            input: Object::default(),
            extra: None,
            extra_from: String::new(),
        };
        let calls = self.host.app.with(|host: &mut tools::Host, _| host.calls());
        let waiting = calls.ask(call, tools::Caller::default);
        for _ in 0..6_000 {
            self.lays();
            if let Some(said) = waiting.now() {
                return said.content;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("it never answered");
    }

    /// Everything that says something of the day says the same.
    fn agrees(&mut self) -> Result<(), String> {
        let ended = |how: &str| self.rounds.iter().filter(|r| ENDS[r.end].1 == how).count();
        let (won, lost, drawn) = (ended(WIN), ended(LOSS), ended(DRAW));
        let (next, rounds) = (self.next(), self.rounds.clone());
        let same = |what: &str, is: String, want: String| {
            if is == want { Ok(()) } else { Err(format!("{what}: {is:?}, where it is {want:?}")) }
        };
        // What is kept.
        let prep = self.host.app.held::<Prep>().ok_or("no Prep")?;
        let mut kept: Vec<_> = prep.doc().games.iter().filter(|g| g.round.is_some()).collect();
        kept.sort_by_key(|g| g.round);
        let is: Vec<_> =
            kept.iter().map(|g| (g.round, &*g.opponent_name, &*g.result, &*g.note, g.reason.as_deref())).collect();
        let want: Vec<_> = rounds
            .iter()
            .map(|r| (Some(r.n), &*r.who, ENDS[r.end].1, ENDS[r.end].0, (r.end == 5).then_some(REASON_TIME)))
            .collect();
        same("the rounds", format!("{is:?}"), format!("{want:?}"))?;
        // A deck of the field is kept by its id, however its name came to stand there.
        for g in &kept {
            if FOES.contains(&&*g.opponent_name) && g.opponent == g.opponent_name {
                return Err(format!("round {:?} is against a name and not the deck of the field called so", g.round));
            }
        }
        let wants = self.mending.as_ref().map_or(&self.against, |m| &m.1);
        // Opened again, a deck typed in some other way stands by its own name.
        same("who is next", called(prep.against()).to_string(), called(wants).to_string())?;
        // What the day's page says.
        let readings = self.host.lay_out().ok_or("no page")?.placed.readings();
        let says = |words: &str| readings.iter().any(|r| r.value == words);
        let record = format!("{won}-{lost}{}", if drawn > 0 { format!("-{drawn}") } else { String::new() });
        if !says(&record) {
            let all: Vec<&str> = readings.iter().map(|r| r.value.as_str()).collect();
            return Err(format!("the day's record is not {record}: {all:?}"));
        }
        let head = self.mending.as_ref().map_or(next, |m| m.0);
        if !says(&format!("Round {head}")) {
            return Err(format!("the day's next round is not {head}"));
        }
        for r in &rounds {
            let row = format!("{} \u{b7} {}", r.who, ENDS[r.end].0);
            if !says(&row) {
                return Err(format!("the day does not say {row:?}"));
            }
        }
        // What the ledger has of the deck's rounds, which are a match's results and none of its games of practice.
        let prep = self.host.app.held::<Prep>().ok_or("no Prep")?;
        let (deck, web) = (prep.active().and_then(|e| e.deck_id.clone()), prep.active().and_then(|e| e.web_id.clone()));
        let webs = self.host.app.held::<Webs>().ok_or("no webs")?;
        let web = webs.library().by_id(web.as_deref());
        let practised = prep.ledger(&self.host.app, deck.as_deref(), web);
        if practised.games.iter().any(|g| g.round.is_some()) {
            return Err("a round is counted as a game of practice".to_string());
        }
        let logged = prep.ledgers(&self.host.app).with_rounds(deck.as_deref(), web);
        let of = |how: &str| logged.iter().filter(|g| g.round.is_some() && g.result == how).count();
        same("the ledger", format!("{:?}", (of(WIN), of(LOSS), of(DRAW))), format!("{:?}", (won, lost, drawn)))?;
        // What Ai is told.
        let told = self.told();
        let line = told.lines().find(|line| line.starts_with("At the event: ")).unwrap_or_default().to_string();
        let want: Vec<String> = rounds.iter().map(|r| format!("R{} {} vs {}", r.n, ENDS[r.end].1, r.who)).collect();
        let want = if want.is_empty() { String::new() } else { format!("At the event: {}", want.join(", ")) };
        same("what Ai is told", line, want)
    }
}

/// Every step of `steps`, and everything agreeing after each.
fn goes(apart: bool, steps: &[Step]) -> Result<(), String> {
    let mut day = Day::new(apart);
    day.agrees().map_err(|why| format!("in the morning: {why}"))?;
    for (at, step) in steps.iter().enumerate() {
        day.does(step);
        day.agrees().map_err(|why| format!("after step {at}, {:?}: {why}", &steps[..=at]))?;
    }
    Ok(())
}

#[test]
fn nine_rounds_and_a_cut_are_the_same_everywhere() {
    use Step::{Away, Ends, Foe, Hours, Keep, Killed, Mend, Plan, Siding, TakeOut, Turned, Types, Undo};
    let steps = [
        Foe(0),
        Siding,
        Plan,
        Killed,
        Ends(0),
        Foe(1),
        Away,
        Ends(3),
        Undo,
        Ends(2),
        Types("Paper Comet"),
        Plan,
        Killed,
        Ends(4),
        Foe(2),
        Turned,
        Ends(5),
        Turned,
        Foe(3),
        Ends(1),
        Mend(1),
        Foe(0),
        Ends(0),
        Types("Somebody else"),
        Hours(4),
        Ends(0),
        TakeOut(2),
        Undo,
        Ends(3),
        Mend(6),
        Foe(1),
        Keep,
        Killed,
        Foe(0),
        Ends(0),
        Foe(1),
        Ends(1),
        Killed,
        Foe(2),
        Ends(1),
    ];
    for apart in [false, true] {
        goes(apart, &steps).expect("it agrees");
    }
}

/// A day by chance: what a person and a phone do, the likely more often.
fn by_chance(seed: u64, length: usize) -> Vec<Step> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut below = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from((state >> 11) % n).expect("small")
    };
    (0..length)
        .map(|_| match below(32) {
            0..=7 => Step::Foe(below(4)),
            8..=9 => Step::Types(["Paper Comet", "Glass Heron ", "", "marsh choir", "Somebody else"][below(5)]),
            10..=16 => Step::Ends(below(6)),
            17..=18 => Step::Undo,
            19..=21 => Step::Mend(below(9)),
            22 => Step::Keep,
            23 => Step::TakeOut(below(9)),
            24..=26 => Step::Killed,
            27 => Step::Away,
            28 => Step::Turned,
            29 => [Step::Siding, Step::Plan, Step::Plan][below(3)].clone(),
            30 => Step::Practice,
            _ => [Step::Hours(3), Step::Hours(15), Step::Zone(-9), Step::Zone(7)][below(4)].clone(),
        })
        .collect()
}

/// The fewest of `steps` that still do not agree, and what is said of them.
fn fewest(apart: bool, mut steps: Vec<Step>) -> (Vec<Step>, String) {
    let falls = |steps: &[Step]| {
        let steps = steps.to_vec();
        std::panic::catch_unwind(move || goes(apart, &steps)).unwrap_or_else(|_| Err("it panicked".into())).err()
    };
    let mut why = falls(&steps).expect("it falls");
    let mut at = 0;
    while at < steps.len() {
        let mut less = steps.clone();
        less.remove(at);
        match falls(&less) {
            Some(said) => (steps, why) = (less, said),
            None => at += 1,
        }
    }
    (steps, why)
}

#[test]
fn any_day_is_the_same_everywhere() {
    let of = |name: &str, or: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (from, days) = (of("NEUE_DAYS_FROM", 1), of("NEUE_DAYS", 12));
    let mut wrong = Vec::new();
    for seed in from..from + days {
        let (apart, steps) = (seed % 3 == 0, by_chance(seed, 36));
        let went = std::panic::catch_unwind({
            let steps = steps.clone();
            move || goes(apart, &steps)
        });
        if !matches!(went, Ok(Ok(()))) {
            wrong.push(format!("day {seed}: {:?}", fewest(apart, steps)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
