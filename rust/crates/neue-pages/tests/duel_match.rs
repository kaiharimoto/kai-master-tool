//! Ai against Ai, watched (`AiVsAiTest.kt`): two scripted models, each standing in for one on a connection of its own, play a
//! match through the page, its thread, the referee and the agents' own loop. Everything each is sent is kept and read: neither
//! is told a card of the other's it could not see, nor the other's guide. The person watches, and can only stop it or go back.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::bench::{self, until};
use common::table::Table;
use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{self, AiSession, ChatTurn, Part, Role, StopReason, ToolUse, Usage};
use neue_core::ai::queued::Queued;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::matches::ai_match;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results::{AI_VS_AI, LP as BY_LP};
use neue_core::duel::record::duel_scores;
use neue_core::json::{Element, Object, to_text};
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_pages::builder::Form;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{
    self, Connect, Connections, Ender, Learned, MatchChoice, Model, ON_THE_TABLE, Traces, player_name, search,
};
use neue_pages::shell::{App, PageId};

const ALPHA: &str = "Alpha Knight";
const BETA: &str = "Beta Dragon";

fn names(of: &str) -> Vec<String> {
    (1..=8).map(|i| format!("{of} {i}")).collect()
}

fn code(seat: i32, i: i32) -> i32 {
    900_000_100 * (1 - seat) + 900_000_200 * seat + i
}

fn cards() -> Vec<Card> {
    let of = |seat: i32| {
        (1..=8).map(move |i| Card {
            id: CardId(code(seat, i)),
            name: format!("{} {i}", if seat == 0 { ALPHA } else { BETA }),
            type_name: "Normal Monster".into(),
            frame_type: "normal".into(),
            description: "A made-up card.".into(),
            atk: Some(1_000 + i * 100),
            def: Some(1_000),
            level: Some(4),
            ..Card::default()
        })
    };
    of(0).chain(of(1)).collect()
}

/// What a scripted model does when it is asked.
#[derive(Clone, Copy, PartialEq)]
enum Plays {
    /// Its script: it sets a card, says its hand aloud and ends; on turn 3 it deals the last 8000 in its Battle Phase.
    Script,
    /// It never answers.
    Hangs,
    /// It answers with nothing at all.
    Silent,
    /// It plays what no player may.
    Cheats,
}

/// What a seat's model was sent.
type Sent = Arc<Mutex<Vec<TurnRequest>>>;

struct Scripted {
    plays: Plays,
    mine: Vec<String>,
    sent: Sent,
    stopped: Arc<AtomicBool>,
    calls: usize,
}

fn text_of(turn: &ChatTurn) -> String {
    let said = turn.parts.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.text.clone()) } else { None });
    said.collect::<Vec<_>>().join("\n")
}

impl ModelBackend for Scripted {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.sent.lock().expect("whole").push(request.clone());
        let finished = |stop, parts: Vec<Part>| BackendEvent::Finished {
            stop,
            turn: Some(ChatTurn::new(Role::Assistant, parts, 0)),
            usage: Some(Usage { input: 2_000, output: 100, ..Usage::default() }),
            text: String::new(),
            served: String::new(),
        };
        match self.plays {
            Plays::Silent => return ControlFlow::Continue(()),
            Plays::Hangs => {
                while !self.stopped.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                return ControlFlow::Break(());
            }
            Plays::Script | Plays::Cheats => {}
        }
        let last = request.history.last().expect("a turn");
        if last.parts.iter().any(|p| matches!(p, Part::ToolResult(_))) {
            return emit(finished(StopReason::End, vec![Part::of_text("Done.")]));
        }
        let said = text_of(last);
        let head = said.lines().next().unwrap_or_default();
        let turn = head.split_once("turn ").map_or("", |(_, rest)| rest);
        let turn: i32 = turn.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        let loud = format!("say I hold {}", self.mine.join(" and "));
        let ops: Vec<&str> = match () {
            () if head.contains("\u{b7} choose]") => vec!["go first"],
            () if head.contains("\u{b7} resolve]") => vec!["resolve"],
            () if head.contains("\u{b7} play]") && self.plays == Plays::Cheats => vec!["lp opp -8000", "end"],
            // The last 8000 as battle damage, in its Battle Phase: the match's law refuses it anywhere else.
            () if head.contains("\u{b7} play]") && turn >= 3 => vec!["m1", "bp", "lp opp -8000"],
            () if head.contains("\u{b7} play]") => vec!["m1", &loud, "set h1", "end"],
            () => return emit(finished(StopReason::End, vec![Part::of_text("I pass.")])),
        };
        let naming = |of: &str, words: &[&str]| {
            let mut input = Object::default();
            input.push(of, Element::Array(words.iter().map(|w| Element::string(*w)).collect()));
            input
        };
        let calls = [
            ("duel_state", Object::default()),
            ("card_info", naming("cards", &["oh1", "om1"])),
            ("duel_act", naming("ops", &ops)),
        ];
        let mut parts = vec![Part::of_text("My move.")];
        for (name, input) in calls {
            self.calls += 1;
            let id = format!("c{}", self.calls);
            let (name, extra_from) = (name.to_string(), String::new());
            parts.push(Part::ToolUse(ToolUse { id, name, input, extra: None, extra_from }));
        }
        emit(finished(StopReason::ToolUse, parts))
    }
}

/// A seat's model, opened again for every request.
struct Opens {
    plays: Plays,
    mine: Vec<String>,
    sent: Sent,
}

impl Model for Opens {
    fn room(&self) -> i32 {
        0
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let stopped = Arc::new(AtomicBool::new(false));
        let ends = stopped.clone();
        let calls = self.sent.lock().expect("whole").len() * 10;
        let backend = Scripted { plays: self.plays, mine: self.mine.clone(), sent: self.sent.clone(), stopped, calls };
        (Box::new(backend), Arc::new(move || ends.store(true, Ordering::Relaxed)))
    }
}

/// A seat's runs: how many began, what they heard, and how each ended.
type Runs = Arc<Mutex<Vec<(usize, Option<bool>)>>>;

struct Writes(Runs);

impl Traces for Writes {
    fn begins(&mut self) {
        self.0.lock().expect("whole").push((0, None));
    }

    fn hears(&mut self, _: &AgentEvent) {
        self.0.lock().expect("whole").last_mut().expect("begun").0 += 1;
    }

    fn ends(&mut self, cut: bool) {
        self.0.lock().expect("whole").last_mut().expect("begun").1 = Some(cut);
    }
}

/// Who reaches the made-up models: seat 0's connection is `c0`, seat 1's `c1`.
struct Made {
    plays: [Plays; 2],
    sent: [Sent; 2],
    kept: Arc<Mutex<Vec<AiSession>>>,
    runs: Runs,
}

impl Connect for Made {
    fn model(&self, _: &App, connection: &AiConnection) -> Result<Box<dyn Model>, String> {
        let at = match connection.id.as_str() {
            "c0" => 0,
            "c1" => 1,
            _ => return Err("it is not there".into()),
        };
        let mine = names(if at == 0 { ALPHA } else { BETA });
        Ok(Box::new(Opens { plays: self.plays[at], mine, sent: self.sent[at].clone() }))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        let kept = self.kept.clone();
        Arc::new(move |session| kept.lock().expect("whole").push(session.clone()))
    }

    fn traces(&self, _: &str, _: &AiConnection) -> Option<Box<dyn Traces>> {
        Some(Box::new(Writes(self.runs.clone())))
    }

    fn learned(&self, _: &App, deck: &str, name: &str) -> Learned {
        Learned { guide: format!("- GUIDE-{}: for {name}.", deck.to_uppercase()), ..Learned::default() }
    }
}

fn connection(id: &str, provider: &str, label: &str, model: &str) -> AiConnection {
    AiConnection { id: id.into(), provider: provider.into(), label: label.into(), model: model.into(), ..search() }
}

fn rules() -> MatchRules {
    MatchRules { turn_cap: 8, pace_ms: 0, ..MatchRules::default() }
}

fn choice(rules: MatchRules) -> MatchChoice {
    let seat = |seat: i32, name: &str, deck: &str, connection: &str, model: &str| MatchSeat {
        name: name.into(),
        deck_id: Some(deck.into()),
        deck_name: deck.into(),
        main: (1..=8).flat_map(|i| [code(seat, i); 5]).collect(),
        connection: connection.into(),
        model: model.into(),
        ..MatchSeat::default()
    };
    MatchChoice {
        seats: [seat(0, "GPT-5", "alpha", "OpenAI", "gpt-5"), seat(1, "Made up", "beta", "My server", "made-up")],
        connections: [
            connection("c0", "openai", "OpenAI", "gpt-5"),
            connection("c1", "custom", "My server", "made-up"),
        ],
        seed: Some(21),
        rules,
        series: None,
    }
}

struct Played {
    t: Table,
    sent: [Sent; 2],
    kept: Arc<Mutex<Vec<AiSession>>>,
    runs: Runs,
}

/// The page with nobody's match on it yet, two made-up models within reach.
fn within_reach(form: Form, size: (i32, i32), plays: [Plays; 2]) -> Played {
    let mut t = Table::bare(form, size, 1.0);
    t.window.hands.app.builder.renew_pool(CardIndex::build(cards()));
    let made = Made { plays, sent: Default::default(), kept: Arc::default(), runs: Arc::default() };
    let (sent, kept, runs) = (made.sent.clone(), made.kept.clone(), made.runs.clone());
    t.window.hands.app.update_settings(|s| s.ai.enabled = true);
    t.window.hands.app.with(|c: &mut Connections, _| c.0 = Some(Rc::new(made)));
    Played { t, sent, kept, runs }
}

fn begun(plays: [Plays; 2], rules: MatchRules) -> Played {
    let mut p = within_reach(Form::Desk, (1920, 1080), plays);
    assert_eq!(matches::start(&mut p.t.window.hands.app, &choice(rules)), None);
    p.t.window.settled();
    p
}

fn over(t: &mut Table) {
    until(t, "the match's end", |t| !t.duel().matches.running());
}

/// Every word a request carries: its instructions, its tools, and every part of every turn.
fn everything(r: &TurnRequest) -> String {
    let mut out = vec![r.system.clone()];
    out.extend(r.tools.iter().map(|t| t.description.clone()));
    for part in r.history.iter().flat_map(|t| &t.parts) {
        out.push(match part {
            Part::Text(t) => t.text.clone(),
            Part::ToolUse(u) => to_text(&Element::Object(u.input.clone())),
            Part::ToolResult(r) => r.content.clone(),
            other => format!("{other:?}"),
        });
    }
    out.join("\n")
}

fn notes(t: &Table) -> Vec<String> {
    let game = t.duel().matches.live().expect("the match's table");
    let said =
        game.played().iter().filter_map(|e| if let DuelAction::Note(n) = &e.action { Some(&n.text) } else { None });
    said.cloned().collect()
}

fn files(t: &Table, folder: &str) -> Vec<String> {
    let folder = t.window.dir.path().join("data").join("duel").join(folder);
    let found = fs::read_dir(folder).into_iter().flatten().flatten();
    found.map(|f| fs::read_to_string(f.path()).expect("read")).collect()
}

#[test]
fn two_sessions_play_a_short_match_to_the_end_each_seeing_only_its_own_seat() {
    let Played { mut t, sent, kept, runs } = begun([Plays::Script; 2], rules());
    assert!(t.duel().spectating(), "the match is on the table");
    let draw = DuelAction::Draw(action::Draw { seat: 0, n: 1 });
    assert!(!t.duels(|d, app| d.act(app, &[draw], Some(0))), "the person never plays into it");
    over(&mut t);
    {
        let duels = t.duel();
        let g = duels.matches.live().expect("it stays to be read");
        assert!(g.state.seats.iter().any(|s| s.lp == 0), "it ended on life points");
        let [r] = duels.records.results.as_slice() else { panic!("one result") };
        assert_eq!((r.kind.as_deref(), r.how.as_str(), r.seed), (Some(AI_VS_AI), BY_LP, Some(21)));
        let sat: Vec<_> = r.seats.iter().map(|s| (s.connection.as_deref(), s.model.as_deref())).collect();
        assert_eq!(sat, [(Some("OpenAI"), Some("gpt-5")), (Some("My server"), Some("made-up"))]);
        assert!(duel_scores::ai_against(&duels.records.results, None, false).is_empty(), "never the person's own");
        assert_eq!(duel_scores::ai_vs_ai(&duels.records.results).len(), 1);
        let ended = duels.matches.ended.clone().expect("said");
        assert!(ended.contains("won on life points"), "{ended}");
        assert_eq!(notes(&t).last(), Some(&ended), "and it is the log's last line");
        assert_eq!(duels.matches.budget, rules().token_cap);
        assert_eq!(duels.matches.prices.iter().map(Option::is_some).collect::<Vec<_>>(), [true, false]);
        assert_eq!(duels.matches.dollars(), None, "no sum stands for the whole");
        assert!(duels.matches.spent > 0 && duels.matches.usage.iter().all(|u| u.input > 0));
        assert!(duels.game.is_none(), "the person's own duel, none here, was never touched");
        let its =
            g.played().iter().filter_map(|e| Some((e.seat, e.by.as_ref()?))).filter(|(_, by)| by.by == Provenance::AI);
        let its: BTreeSet<_> = its.map(|(seat, by)| (seat, by.ai_seat, by.ai_knows.clone())).collect();
        let own = |seat: i32| (Some(seat), Some(seat), Some("self".to_string()));
        assert_eq!(its, BTreeSet::from([own(0), own(1)]), "each moved its own seat, seeing what it sees");
    }
    assert_eq!(files(&t, "records").len(), 1);
    assert_eq!(files(&t, "replays").len(), 1);
    assert!(t.note().starts_with("Ai vs Ai: "), "{}", t.note());
    t.click("duel:match:back");
    assert!(!t.duel().spectating());

    // What each was sent: never a card of the other's it could not see, never the other's guide.
    let words = sent.each_ref().map(|s| s.lock().expect("whole").iter().map(everything).collect::<Vec<_>>().join("\n"));
    let [to_a, to_b] = &words;
    assert!(names(BETA).iter().all(|n| !to_a.contains(n)), "seat 0 was told a card of seat 1's");
    assert!(names(ALPHA).iter().all(|n| !to_b.contains(n)), "seat 1 was told a card of seat 0's");
    assert!(to_a.contains("GUIDE-ALPHA") && !to_a.contains("GUIDE-BETA"));
    assert!(to_b.contains("GUIDE-BETA") && !to_b.contains("GUIDE-ALPHA"));
    assert!(names(ALPHA).iter().any(|n| to_a.contains(n)) && names(BETA).iter().any(|n| to_b.contains(n)));
    assert!(to_a.contains("I hold a card") || to_b.contains("I hold a card"), "the other's words arrive redacted");
    let own: BTreeSet<_> = ai_match::tools().into_iter().map(str::to_string).collect();
    for request in sent.iter().flat_map(|s| s.lock().expect("whole").clone()) {
        assert_eq!(request.tools.iter().map(|t| t.name.clone()).collect::<BTreeSet<_>>(), own);
    }
    // Each conversation is its own, kept, and only ever added to.
    let kept = kept.lock().expect("whole");
    let ids: BTreeSet<_> = kept.iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids.len(), 2);
    for id in &ids {
        assert!(id.starts_with(chat::SEAT_PREFIX));
        let its: Vec<_> = kept.iter().filter(|s| s.id == *id).collect();
        assert!(its.iter().all(|s| s.mode == chat::MODE_MATCH && !chat::readable_by_ai(s)));
        for (was, now) in its.iter().zip(&its[1..]) {
            assert_eq!(now.turns[..was.turns.len()], was.turns[..], "what was said stays as it was said");
        }
        assert!(its.last().expect("kept").usage.input > 0);
    }
    let runs = runs.lock().expect("whole");
    assert!(runs.len() >= 4 && runs.iter().all(|(heard, cut)| *heard > 0 && *cut == Some(false)));
}

#[test]
fn stop_ends_both_runs_where_they_stand() {
    let Played { mut t, sent, kept, .. } = begun([Plays::Hangs; 2], rules());
    until(&mut t, "a model asked", |_| sent.iter().any(|s| !s.lock().expect("whole").is_empty()));
    assert!(t.duel().matches.running());
    t.click("duel:match:stop");
    over(&mut t);
    let ended = t.duel().matches.ended.clone().expect("said");
    assert!(ended.starts_with("Stopped by the person"), "{ended}");
    assert!(t.duel().records.results.is_empty(), "a stopped match is no result");
    assert!(notes(&t).iter().any(|n| n.contains("Stopped by the person")), "{:?}", notes(&t));
    assert!(files(&t, "replays").iter().any(|r| r.contains("(stopped)")));
    assert!(files(&t, "records").is_empty());
    // The seat that was thinking kept its conversation, its cue in it.
    let kept = kept.lock().expect("whole");
    assert!(!kept.is_empty() && kept.iter().all(|s| !s.turns.is_empty()));
}

#[test]
fn a_model_that_never_answers_is_not_waited_for() {
    let quick = MatchRules { cue_millis: 60, ..rules() };
    let Played { mut t, runs, .. } = begun([Plays::Hangs; 2], quick);
    over(&mut t);
    let ended = t.duel().matches.ended.clone().expect("said");
    assert!(ended.contains("forfeits"), "{ended}");
    assert!(notes(&t).iter().any(|n| n.contains("no answer in 0 s")), "{:?}", notes(&t));
    assert!(runs.lock().expect("whole").iter().all(|(_, cut)| *cut == Some(true)));
}

#[test]
fn a_model_that_says_nothing_or_plays_what_is_not_allowed_comes_to_an_end() {
    for plays in [Plays::Silent, Plays::Cheats] {
        let Played { mut t, .. } = begun([plays; 2], MatchRules { turn_cap: 4, ..rules() });
        over(&mut t);
        let duels = t.duel();
        let ended = duels.matches.ended.clone().expect("said");
        let g = duels.matches.live().expect("its table");
        assert!(g.state.seats.iter().all(|s| s.lp > 0), "nobody was beaten by a move that is not allowed: {ended}");
        assert_eq!(duels.records.results.len(), 1, "{ended}");
    }
}

#[test]
fn it_goes_on_and_ends_whatever_page_is_on_show() {
    let Played { mut t, .. } = begun([Plays::Script; 2], rules());
    t.window.go(PageId::Decks);
    over(&mut t);
    assert!(t.note().contains("won on life points"), "{}", t.note());
    t.window.go(PageId::Duel);
    assert!(t.window.says("Ai vs Ai is over"));
}

/// The app's own search at both seats of the ladder's own decks.
fn searches(seed: i64, rules: MatchRules) -> (Table, MatchChoice) {
    let mut t = bench::desk(seed);
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_strength = "fast".into();
    });
    let deck = |i: usize| t.duel().game.as_ref().expect("dealt").header.seats[i].clone();
    let seat = |i: usize, name: &str| MatchSeat {
        name: name.into(),
        deck_name: format!("Deck {i}"),
        main: deck(i).main,
        extra: deck(i).extra,
        connection: "Search".into(),
        model: "search-v0 \u{b7} Fast".into(),
        ..MatchSeat::default()
    };
    let seats = [seat(0, "Search A"), seat(1, "Search B")];
    (t, MatchChoice { seats, connections: [search(), search()], seed: Some(seed), rules, series: None })
}

#[test]
fn the_apps_own_search_plays_both_seats_with_no_key_and_the_persons_duel_waits() {
    let (mut t, choice) = searches(7, MatchRules { turn_cap: 6, ..rules() });
    let mine = t.log();
    assert_eq!(matches::start(&mut t.window.hands.app, &choice), None);
    over(&mut t);
    let duels = t.duel();
    let g = duels.matches.live().expect("its table");
    let by: BTreeSet<_> = g.played().iter().filter_map(|e| e.by.as_ref()?.engine.clone()).collect();
    assert_eq!(by, BTreeSet::from(["search-v0".to_string()]));
    assert_eq!(duels.matches.dollars(), Some(0.0));
    assert!(duels.matches.sessions.iter().all(String::is_empty), "a search keeps no conversation");
    assert!(!t.window.has("duel:match:read:0"));
    t.click("duel:match:back");
    assert_eq!(t.log(), mine, "as it was left");
    let log = t.duel().game.as_ref().expect("the person's own").header.id.clone();
    assert_eq!(log, "bench");
}

#[test]
fn whoever_watches_presses_nothing_of_the_players() {
    let (mut t, choice) = searches(7, MatchRules { pace_ms: 60_000, ..rules() });
    t.click("duel:bar:table");
    assert!(t.window.menu().iter().any(|row| row.starts_with("Ai vs Ai")), "{:?}", t.window.menu());
    t.window.key("escape");
    assert_eq!(matches::start(&mut t.window.hands.app, &choice), None);
    until(&mut t, "its first move", |t| t.duel().matches.live().is_some_and(|g| g.cursor > g.floor));
    t.window.settled();
    assert!(t.window.says("Watching Ai vs Ai"), "{:?}", t.window.said());
    for gone in
        ["duel:score:0", "duel:phase:end", "duel:log:say", "duel:bar:seat", "duel:bar:command", "duel:log:combos"]
    {
        assert!(!t.window.has(gone), "{gone} is a player's");
    }
    for off in ["duel:bar:undo", "duel:bar:redo"] {
        assert_eq!(t.window.why_not(off).as_deref(), Some("Ai vs Ai is on the table"));
    }
    // Both hands face-up, for whoever watches alone.
    let eyes = t.window.hands.app.with(|d: &mut Duels, app| d.viewers(app));
    assert_eq!(eyes, [0, 1]);
    let was = t.duel().matches.live().expect("live").cursor;
    // A key of the duel's, a verb, a letter that opens the line, and Undo: each is refused in words, or does nothing.
    for key in ["d", "e", "x", "ctrl z", "shift s"] {
        t.key(key);
        assert_eq!(t.duel().matches.live().expect("live").cursor, was, "{key}");
        assert!(t.duel().spot.open.is_none(), "{key} opened the line");
    }
    assert_eq!(t.note(), ON_THE_TABLE);
    t.click("duel:bar:table");
    let menu = t.window.menu();
    assert!(!menu.iter().any(|row| row.starts_with("Ai vs Ai") || row.starts_with("Concede")), "{menu:?}");
    t.window.key("escape");
    // Esc stops it, and then goes back.
    t.window.key("escape");
    over(&mut t);
    assert!(t.window.says("Ai vs Ai is over"));
    t.window.key("escape");
    assert!(!t.duel().spectating());
    assert!(t.window.has("duel:score:0") && t.window.has("duel:bar:command"));
}

#[test]
fn it_is_started_from_its_dialog_and_says_why_it_cannot_be() {
    let (mut t, _) = searches(7, rules());
    t.click("duel:bar:table");
    t.choose("Ai vs Ai\u{2026}");
    // With no connection, the search plays both, for nothing.
    for words in ["Bottom seat", "Top seat", "Search \u{b7} the app's own, no key", "Turns at most", "Token budget"] {
        assert!(t.window.mentions(words), "{words}: {:?}", t.window.said());
    }
    assert!(t.window.mentions("tokens at most") || t.window.mentions("stops at"), "{:?}", t.window.said());
    assert!(t.window.mentions("$0 at list prices"), "{:?}", t.window.said());
    // The builder's deck is empty here: it says so, and does not begin.
    let empty = t.window.hands.app.builder.deck.main.is_empty();
    assert_eq!(t.window.why_not("duel:match:start").is_some(), empty);
    t.reach("duel:match:more");
    t.click("duel:match:more");
    assert!(t.window.says("Response windows") && t.window.says("Without its brain"));
    assert!(!t.window.says("Pairs, played by themselves"));
    t.reach("duel:match:blank:1");
    t.click("duel:match:blank:1");
    assert!(t.window.says("Pairs, played by themselves"));
    t.reach("duel:match:seed");
    t.click("duel:match:seed");
    for c in "4x2".chars() {
        t.window.typed(&c.to_string());
    }
    assert_eq!(t.window.hands.app.top_dialog().and_then(|d| d.field()), Some("42"), "digits alone");
    t.reach("duel:match:cancel");
    t.click("duel:match:cancel");
    assert!(!t.window.hands.app.dialog_open());
}

#[test]
fn what_cannot_play_a_seat_says_why() {
    let mut p = within_reach(Form::Desk, (1920, 1080), [Plays::Script; 2]);
    let app = &mut p.t.window.hands.app;
    let good = choice(rules());
    let says = |app: &App, choice: &MatchChoice| matches::problems(app, app.held::<Duels>(), choice);
    assert!(says(app, &good).is_empty());
    let mut plan = good.clone();
    plan.connections[1] = connection("c1", "claude-code", "", "");
    assert!(says(app, &plan)[0].contains("cannot be held to one seat"), "{:?}", says(app, &plan));
    let mut empty = good.clone();
    empty.seats[0].main.clear();
    assert_eq!(says(app, &empty), ["alpha has no Main Deck to draw from."]);
    // A connection that is not there: said, and nothing on the table.
    let mut gone = good.clone();
    gone.connections[1].id = "c9".into();
    assert_eq!(matches::start(app, &gone).as_deref(), Some("Could not connect to My server: it is not there"));
    assert!(!app.held::<Duels>().expect("the page").spectating());
    app.with(|c: &mut Connections, _| c.0 = None);
    assert!(says(app, &good)[0].contains("in this version yet"));
    app.update_settings(|s| s.ai.enabled = false);
    assert!(says(app, &good)[0].starts_with("Ai is off"));
}

#[test]
fn a_seat_is_named_by_its_model_said_short_and_the_refusal_names_a_real_button() {
    assert_eq!(player_name(Some(&connection("c1", "openai", "OpenAI", "gpt-5"))), "GPT-5");
    assert_eq!(player_name(Some(&connection("c2", "openai-compatible", "My server", ""))), "My server");
    assert_eq!(player_name(None), "Ai");
    assert_eq!(player_name(Some(&search())), "Search");
    assert!(ON_THE_TABLE.contains("Back to your duel"));
}

#[test]
fn a_series_plays_each_deal_both_ways_from_one_start() {
    use neue_pages::pages::duel::brain_pairs;
    let mut p = within_reach(Form::Desk, (1920, 1080), [Plays::Script; 2]);
    let why = brain_pairs::start(&mut p.t.window.hands.app, &choice(rules()), 1, 2);
    assert_eq!(why, None);
    assert!(brain_pairs::start(&mut p.t.window.hands.app, &choice(rules()), 1, 2).is_some(), "one at a time");
    until(&mut p.t, "the series' end", |t| !t.duel().pairs.running());
    let duels = p.t.duel();
    assert_eq!((duels.pairs.played, duels.pairs.total), (4, 4));
    assert_eq!(duels.pairs.said.as_deref(), Some("Played all 4 matches: Test scores reads them, paired by deal."));
    let mut played: Vec<_> = duels
        .records
        .results
        .iter()
        .map(|r| (r.seed, r.seats.iter().map(|s| s.no_brain).collect::<Vec<_>>(), r.series.clone()))
        .collect();
    played.reverse();
    let tag = Some("21/2".to_string());
    let of = |seed, without| (Some(seed), vec![false, without], tag.clone());
    assert_eq!(played, [of(21, false), of(21, true), of(22, true), of(22, false)]);
    // A seat without its brain is told nothing its deck has learned.
    let told = p.sent[1].lock().expect("whole");
    let (with, without): (Vec<_>, Vec<_>) = told.iter().partition(|r| r.system.contains("GUIDE-BETA"));
    assert!(!with.is_empty() && !without.is_empty());
}

#[test]
fn a_phone_reads_the_match_in_words_that_wrap() {
    let mut p = within_reach(Form::Phone { tall: true }, (412, 915), [Plays::Hangs; 2]);
    assert_eq!(matches::start(&mut p.t.window.hands.app, &choice(rules())), None);
    p.t.window.settled();
    assert!(p.t.window.mentions("Ai vs Ai \u{b7} Turn"), "{:?}", p.t.window.said());
    assert!(p.t.window.mentions("\u{2193} GPT-5 with alpha"), "{:?}", p.t.window.said());
    p.t.window.tap("duel:match:stop");
    over(&mut p.t);
    assert!(p.t.window.has("duel:match:back"));
}
