//! Ai against Ai, watched (`AiVsAiTest.kt`): two scripted models, each standing in for one on a connection of its own, play a
//! match through the page, its thread, the referee and the agents' own loop. Everything each is sent is kept and read: neither
//! is told a card of the other's it could not see, nor the other's guide. The person watches, and can only stop it or go back.

use neue_pages_common as common;

use std::collections::BTreeSet;
use std::fs;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::bench::{self, until};
use common::crews::Acts;
use common::table::Table;
use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{self, AiSession, ChatTurn, Part, Role, StopReason, ToolUse, Usage};
use neue_core::ai::playbook::playbook::{Kind, Play, Playbook};
use neue_core::ai::providers::prices;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::log::SeatSetup;
use neue_core::duel::matches::ai_match;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results::{AI_VS_AI, LP as BY_LP};
use neue_core::duel::record::duel_scores;
use neue_core::duel::state::ZoneKind;
use neue_core::json::{Element, Object, to_text};
use neue_core::kotlinx;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_kit::kit::Role as Set;
use neue_pages::ai::{AiState, crews};
use neue_pages::builder::Form;
use neue_pages::pages::duel::duels::{Duels, Placed};
use neue_pages::pages::duel::matches::{
    self, Connect, Connections, Ender, Learned, MatchChoice, Model, ON_THE_TABLE, Studied, Traces, player_name, search,
};
use neue_pages::pages::duel::net::Role as Side;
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
    /// Its provider asks for room, each time it is asked.
    Stumbles,
}

/// The last turn the scripts may play yet: a test that looks at a match in its middle holds it there.
type May = Arc<AtomicI32>;

/// When a model that stumbles was asked.
type AskedAt = Arc<Mutex<Vec<Instant>>>;

/// What a seat's model was sent.
type Sent = Arc<Mutex<Vec<TurnRequest>>>;

struct Scripted {
    plays: Plays,
    mine: Vec<String>,
    sent: Sent,
    asked: AskedAt,
    may: May,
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
            Plays::Stumbles => {
                self.asked.lock().expect("whole").push(Instant::now());
                return emit(BackendEvent::Failed {
                    message: "Too many requests".into(),
                    auth: false,
                    retryable: true,
                });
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
        while head.contains("\u{b7} play]") && turn > self.may.load(Ordering::SeqCst) {
            if self.stopped.load(Ordering::Relaxed) {
                return ControlFlow::Break(());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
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
            ("playbook_search", naming("cards", &[])),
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
    asked: AskedAt,
    may: May,
}

impl Model for Opens {
    fn room(&self) -> i32 {
        0
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let stopped = Arc::new(AtomicBool::new(false));
        let ends = stopped.clone();
        let calls = self.sent.lock().expect("whole").len() * 10;
        let (mine, sent, asked) = (self.mine.clone(), self.sent.clone(), self.asked.clone());
        let backend = Scripted { plays: self.plays, mine, sent, asked, may: self.may.clone(), stopped, calls };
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
    asked: AskedAt,
    may: May,
    kept: Arc<Mutex<Vec<AiSession>>>,
    runs: Runs,
}

impl Connect for Made {
    fn model(&self, _: &App, connection: &AiConnection, _: &[ToolSpec]) -> Result<Box<dyn Model>, String> {
        let at = match connection.id.as_str() {
            "c0" => 0,
            "c1" => 1,
            _ => return Err("it is not there".into()),
        };
        let mine = names(if at == 0 { ALPHA } else { BETA });
        let (sent, asked, may) = (self.sent[at].clone(), self.asked.clone(), self.may.clone());
        Ok(Box::new(Opens { plays: self.plays[at], mine, sent, asked, may }))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        let kept = self.kept.clone();
        Arc::new(move |session| kept.lock().expect("whole").push(session.clone()))
    }

    fn traces(&self, _: &str, _: &str, _: &AiConnection) -> Option<Box<dyn Traces>> {
        Some(Box::new(Writes(self.runs.clone())))
    }

    fn learned(&self, _: &App, dealt: &SeatSetup) -> Learned {
        let (deck, name) = (dealt.deck_id.as_deref().unwrap_or_default(), &dealt.deck_name);
        let its = deck.to_uppercase();
        let play = Play::new("principle-1", Kind::Principle, &format!("BOOK-{its}"));
        let playbook = Playbook { entries: vec![play], ..Playbook::new(deck) };
        let studied: Studied = Box::new({
            let its = its.clone();
            move |tool, _| Some(format!("STUDY-{its} by {tool}"))
        });
        let guide = format!("- GUIDE-{its}: for {name}.");
        Learned { guide, playbook: Some(playbook), studied: Some(studied) }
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
    asked: AskedAt,
    may: May,
    kept: Arc<Mutex<Vec<AiSession>>>,
    runs: Runs,
}

/// The page with nobody's match on it yet, two made-up models within reach.
fn within_reach(form: Form, size: (i32, i32), plays: [Plays; 2]) -> Played {
    let mut t = Table::bare(form, size, 1.0);
    t.window.hands.app.builder.renew_pool(CardIndex::build(cards()));
    let (kept, runs, asked) = (Arc::default(), Runs::default(), AskedAt::default());
    let may = Arc::new(AtomicI32::new(i32::MAX));
    let made = Made { plays, sent: Default::default(), asked, may: may.clone(), kept, runs };
    let (sent, asked, kept, runs) = (made.sent.clone(), made.asked.clone(), made.kept.clone(), made.runs.clone());
    t.window.hands.app.update_settings(|s| s.ai.enabled = true);
    t.window.hands.app.with(|c: &mut Connections, _| c.0 = Some(Rc::new(made)));
    Played { t, sent, asked, may, kept, runs }
}

fn begun(plays: [Plays; 2], rules: MatchRules) -> Played {
    begun_until(plays, rules, i32::MAX)
}

/// The same, played no further than turn `last` until the test says so.
fn begun_until(plays: [Plays; 2], rules: MatchRules, last: i32) -> Played {
    let mut p = within_reach(Form::Desk, (1920, 1080), plays);
    p.may.store(last, Ordering::SeqCst);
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

/// `TableOfOthersTest.aMatchUnderWayHoldsNoMoveOfAPlayerElsewhere`: it is not on the table its watcher sits at with others.
#[test]
fn a_match_under_way_holds_no_move_of_a_player_elsewhere() {
    let Played { mut t, .. } = begun([Plays::Hangs; 2], rules());
    t.duels(|d, app| {
        let draw = [DuelAction::Draw(action::Draw { seat: 1, n: 1 })];
        assert!(d.spectating() && !d.act(app, &draw, Some(1)));
        assert_eq!(d.problem.take().as_deref(), Some(ON_THE_TABLE));
        d.net.role = Some(Side::Guest);
        assert!(!d.spectating() && !d.act(app, &draw, Some(1)));
        assert_eq!(d.problem.take().as_deref(), Some("Not connected to the table"), "it was asked of the host");
        d.net.role = None;
        assert!(d.spectating());
    });
    t.click("duel:match:stop");
    over(&mut t);
}

/// `MatchReads`: once it is over, each player's conversation is there to be read in the panel.
#[test]
fn a_players_conversation_is_read_when_the_match_is_over() {
    let Played { mut t, kept, .. } = begun([Plays::Script; 2], rules());
    over(&mut t);
    // The panel opens on a connection alone.
    t.window.hands.app.update_settings(|s| s.ai.connections = vec![matches::search()]);
    let ids = t.duel().matches.sessions.clone();
    let root = t.window.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/sessions").expect("a folder");
    for id in &ids {
        let kept = kept.lock().expect("whole");
        let session = kept.iter().rfind(|s| s.id == *id).expect("kept");
        let text = kotlinx::encode(session, &chat::SESSION_JSON).expect("it writes");
        root.write(&format!("ai/sessions/{id}.json"), text.as_bytes()).expect("written");
    }
    for at in [1, 0] {
        t.click(&format!("duel:match:read:{at}"));
        let app = &t.window.hands.app;
        assert!(app.settings().ai.panel_open);
        let shown = app.held::<AiState>().and_then(AiState::session).expect("one is shown");
        assert_eq!(shown.id, ids[at]);
        assert!(!shown.turns.is_empty());
    }
}

#[test]
fn two_sessions_play_a_short_match_to_the_end_each_seeing_only_its_own_seat() {
    // Nobody answers, so it is under way for as long as the person tries.
    let Played { mut t, .. } = begun([Plays::Hangs; 2], rules());
    assert!(t.duel().spectating(), "the match is on the table");
    let refused = neue_pages::mapper::puzzles::save_refusal(&t.window.hands.app);
    assert_eq!(refused.as_deref(), Some("An Ai vs Ai match is on the table."), "no puzzle is made of it");
    let draw = DuelAction::Draw(action::Draw { seat: 0, n: 1 });
    assert!(!t.duels(|d, app| d.act(app, &[draw], Some(0))), "the person never plays into it");
    t.click("duel:match:stop");
    over(&mut t);

    let Played { mut t, sent, kept, runs, .. } = begun([Plays::Script; 2], rules());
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
    // What each studied, its playbook in its cues and its tools' answers: its own deck's, and never the other's.
    for (words, its, others) in [(to_a, "ALPHA", "BETA"), (to_b, "BETA", "ALPHA")] {
        for kind in ["BOOK", "STUDY"] {
            assert!(words.contains(&format!("{kind}-{its}")), "{kind}-{its} never reached its own seat");
            assert!(!words.contains(&format!("{kind}-{others}")), "{kind}-{others} reached the other's seat");
        }
    }
    assert!(to_a.contains("You play Seat 0 (") && !to_a.contains("You play Seat 1 ("), "each is told its own seat");
    assert!(to_b.contains("You play Seat 1 (") && !to_b.contains("You play Seat 0 ("), "each is told its own seat");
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
    assert!(ended.starts_with("Stopped by you"), "{ended}");
    assert!(t.duel().records.results.is_empty(), "a stopped match is no result");
    assert!(notes(&t).iter().any(|n| n.contains("Stopped by the person")), "{:?}", notes(&t));
    assert!(files(&t, "replays").iter().any(|r| r.contains("(stopped)")));
    assert!(files(&t, "records").is_empty());
    // The seat that was thinking kept its conversation, its cue in it.
    let kept = kept.lock().expect("whole");
    assert!(!kept.is_empty() && kept.iter().all(|s| !s.turns.is_empty()));
}

/// LATER 51: a match the app is ended under leaves what was played of it, marked as not finished and counted for nobody; one that
/// goes on to its end is one replay, and one the person had in hand meanwhile is left as they left it.
#[test]
fn a_match_is_kept_as_it_goes() {
    let named = |t: &Table, how: &str| files(t, "replays").iter().filter(|r| r.contains(how)).count();
    let folder = |t: &Table| t.window.dir.path().join("data/duel/replays");
    for theirs in [false, true] {
        let Played { mut t, may, .. } = begun_until([Plays::Script; 2], rules(), 1);
        until(&mut t, "it is written", |t| named(t, "(not finished)") == 1);
        assert!(t.duel().matches.running() && files(&t, "records").is_empty(), "it counts for nobody");
        if theirs {
            let file = fs::read_dir(folder(&t)).expect("the replays").flatten().next().expect("one").path();
            let text = fs::read_to_string(&file).expect("read").replace("(not finished)", "my own words");
            fs::write(&file, text).expect("written");
        }
        may.store(i32::MAX, Ordering::SeqCst);
        over(&mut t);
        assert_eq!((named(&t, "(not finished)"), named(&t, "my own words")), (0, usize::from(theirs)));
        assert_eq!(files(&t, "replays").len(), 1 + usize::from(theirs));
        assert_eq!(files(&t, "records").len(), 1);
    }
}

/// A turn whose write another program refused goes in at the next, in the same place; one refused to the end leaves the match whole
/// beside what was written of it.
#[test]
fn a_match_whose_file_is_held_for_a_turn_is_one_replay() {
    for to_the_end in [false, true] {
        let Played { mut t, may, .. } = begun_until([Plays::Script; 2], rules(), 0);
        until(&mut t, "it is written", |t| files(t, "replays").len() == 1);
        let there = fs::read_dir(t.window.dir.path().join("data/duel/replays")).expect("the replays");
        let name = there.flatten().next().expect("one").file_name();
        let file = format!("duel/replays/{}", name.to_string_lossy());
        let turn = |t: &Table| t.duel().matches.live().expect("the match's table").state.turn;
        let (root, was) = (t.window.hands.app.folder.clone().expect("a folder"), turn(&t));
        root.refuse_place(&file, true);
        may.store(1, Ordering::SeqCst);
        until(&mut t, "a turn is refused", |t| turn(t) > was);
        if !to_the_end {
            root.refuse_place(&file, false);
        }
        may.store(i32::MAX, Ordering::SeqCst);
        over(&mut t);
        root.refuse_place(&file, false);
        let kept = files(&t, "replays");
        assert_eq!(kept.len(), 1 + usize::from(to_the_end), "{kept:?}");
        assert_eq!(kept.iter().filter(|r| r.contains("(not finished)")).count(), usize::from(to_the_end));
    }
}

/// The same as [`begun`], where the crews are run as well.
fn begun_with_crews(plays: [Plays; 2], rules: MatchRules) -> (Played, Acts) {
    let (mut p, acts) = (within_reach(Form::Desk, (1920, 1080), plays), Acts::default());
    let app = &mut p.t.window.hands.app;
    let engine = Arc::new(acts.clone());
    crews::runs(app, |_, _| crews::Made { engine, sleep: None, swarm: None, learns: None });
    assert_eq!(matches::start(app, &choice(rules)), None);
    p.t.window.settled();
    (p, acts)
}

/// B1462: where the crews are run, each cue of a model's seat is a task of its match's own crew, and the match is the one it
/// would have been. A seat the app's own search plays has no task.
#[test]
fn each_cue_is_a_task_of_the_matchs_own_crew() {
    let Played { mut t, sent, .. } = begun([Plays::Script; 2], rules());
    over(&mut t);
    let bare = (t.duel().matches.ended.clone(), sent.map(|s| s.lock().expect("whole").len()));

    let (Played { mut t, sent, .. }, acts) = begun_with_crews([Plays::Script; 2], rules());
    over(&mut t);
    assert_eq!((t.duel().matches.ended.clone(), sent.map(|s| s.lock().expect("whole").len())), bare);
    let id = t.duel().records.results[0].id.clone();
    let cues: Vec<String> = acts.done().into_iter().filter(|did| did.starts_with("cue ")).collect();
    let of = |seat: usize| cues.iter().filter(|cue| **cue == format!("cue {id} {seat}")).count();
    assert!(of(0) > 0 && of(1) > 0 && of(0) + of(1) == cues.len(), "{cues:?}");
    assert_eq!(acts.at(|kept| kept.seats.len()), 2);

    let p = within_reach(Form::Desk, (1920, 1080), [Plays::Script; 2]);
    let (mut t, acts) = (p.t, Acts::default());
    let app = &mut t.window.hands.app;
    let engine = Arc::new(acts.clone());
    crews::runs(app, |_, _| crews::Made { engine, sleep: None, swarm: None, learns: None });
    let searched = MatchChoice { connections: [search(), search()], ..choice(MatchRules { turn_cap: 1, ..rules() }) };
    assert_eq!(matches::start(app, &searched), None);
    over(&mut t);
    assert_eq!(acts.at(|kept| kept.seats.len()), 0, "the app's own search is a seat and no agent");
}

/// The Stop of a match's crew ends the cue it is in, however long its model would think; the match goes on without it.
#[test]
fn the_crews_own_stop_ends_a_cue_and_not_the_match() {
    let slow = MatchRules { cue_millis: 40_000, ..rules() };
    let (Played { mut t, sent, .. }, acts) = begun_with_crews([Plays::Hangs, Plays::Script], slow);
    let asked = |n: usize| move |_: &Table| sent_to(&sent[0]) >= n;
    let since = Instant::now();
    for n in 1..=2 {
        until(&mut t, "the first seat asked", asked.clone()(n));
        assert!(t.duel().matches.running(), "the match goes on");
        let stop = acts.at(|kept| kept.seats[0].clone());
        stop();
    }
    over(&mut t);
    // Two cues nobody ended would have taken their own time, more than a minute.
    assert!(since.elapsed() < Duration::from_mins(1), "a stopped cue ran on: {:?}", since.elapsed());
    let ended = t.duel().matches.ended.clone().expect("said");
    assert!(!ended.starts_with("Stopped by the person"), "{ended}");
    assert!(notes(&t).iter().any(|n| n.contains("The check was stopped.")), "{:?}", notes(&t));
}

fn sent_to(sent: &Sent) -> usize {
    sent.lock().expect("whole").len()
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
    // Asked for on the builder, a test hand would lie under the match, where the person's own duel waits.
    let waits = t.log();
    t.window.hands.app.go(PageId::Duel, Some("test".into()));
    t.window.settled();
    assert!(t.note().starts_with("Ai is playing a match here."), "{}", t.note());
    assert_eq!(t.log(), waits);
    // Both hands face-up, for whoever watches alone.
    let eyes = t.window.hands.app.with(|d: &mut Duels, app| d.viewers(app));
    assert_eq!(eyes, [0, 1]);
    let was = t.duel().matches.live().expect("live").cursor;
    // A key of the duel's, a verb, a letter that opens the line, Undo, and the life pad's own (B337): each is refused in
    // words, or does nothing.
    for key in ["d", "e", "x", "ctrl z", "shift s", "l"] {
        t.key(key);
        assert_eq!(t.duel().matches.live().expect("live").cursor, was, "{key}");
        assert!(t.duel().spot.open.is_none(), "{key} opened the line");
        assert!(t.duel().lp_pad.is_none(), "{key} opened a pad whose every press is refused");
    }
    assert_eq!(t.note(), ON_THE_TABLE);
    // Nor does Ai, in the panel, play into it, nor on the person's own duel under it (`Duels.act`).
    let own = |t: &Table| t.duel().game.as_ref().expect("the person's own").cursor;
    let mine = own(&t);
    let (refused, said) = common::mapper::asked(&mut t.window, "duel_act", r#"{"ops":["d"]}"#);
    assert!(refused && said.contains(ON_THE_TABLE), "{said}");
    assert_eq!(own(&t), mine);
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
    assert!(says(app, &plan).is_empty(), "it has a server of its seat's own: {:?}", says(app, &plan));
    app.android = true;
    assert!(says(app, &plan)[0].contains("runs on the desktop app only"), "{:?}", says(app, &plan));
    app.android = false;
    // One with a shell could read the other hand off this computer.
    plan.connections[1] = connection("c1", "codex", "", "");
    assert!(says(app, &plan)[0].contains("can read this computer's files"), "{:?}", says(app, &plan));
    for side in [Side::Host, Side::Guest] {
        app.with(|d: &mut Duels, _| d.net.role = Some(side));
        assert_eq!(says(app, &good), ["This is a networked table: Ai vs Ai is never played on one."]);
        assert!(matches::start(app, &good).is_some() && !app.held::<Duels>().expect("the page").spectating());
    }
    app.with(|d: &mut Duels, _| d.net.role = None);
    let mut empty = good.clone();
    empty.seats[0].main.clear();
    assert_eq!(says(app, &empty), ["alpha has no Main Deck to draw from."]);
    // A connection that is not there: said, and nothing on the table.
    let mut gone = good.clone();
    gone.connections[1].id = "c9".into();
    assert_eq!(matches::start(app, &gone).as_deref(), Some("Could not connect to My server: it is not there"));
    assert!(!app.held::<Duels>().expect("the page").spectating());
    app.with(|c: &mut Connections, _| c.0 = None);
    assert!(says(app, &good)[0].contains("data folder could not be used as it opened"));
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

/// The way back stands before the two to read, so a window with no room for all three keeps it (B335).
#[test]
fn a_narrow_window_keeps_the_way_back_from_a_match() {
    for wide in [900, 1_000, 1_200, 1_920] {
        let mut p = within_reach(Form::Desk, (wide, 900), [Plays::Script; 2]);
        assert_eq!(matches::start(&mut p.t.window.hands.app, &choice(rules())), None);
        over(&mut p.t);
        p.t.window.settled();
        assert!(p.t.whole("Back to your duel", Set::TextMedium), "{wide}: {:?}", p.t.window.said());
        p.t.click("duel:match:back");
        assert!(!p.t.duel().spectating(), "{wide}");
    }
}

/// Watched and over, each control is whole on a desk and on a tablet, the letters their own size and a third larger (B238).
#[test]
fn a_match_watched_keeps_each_of_its_controls() {
    let (desk, tablet) = (Form::Desk, Form::Tablet);
    let windows = [(desk, 1_000), (desk, 1_300), (desk, 1_600), (tablet, 800), (tablet, 1_280)];
    for ((form, wide), letters) in windows.into_iter().flat_map(|w| [(w, 1.0), (w, 1.3)]) {
        let begins = |plays| {
            let mut p = within_reach(form, (wide, 900), [plays; 2]);
            p.t.window.hands.app.font_scale = letters;
            assert_eq!(matches::start(&mut p.t.window.hands.app, &choice(rules())), None);
            p
        };
        let bar = ["Log", "Full screen"];
        let now = |t: &Table, own: &[&str]| {
            for words in own.iter().chain(&bar) {
                assert!(t.whole(words, Set::TextMedium) || t.whole(words, Set::Text), "{wide}, {letters}: {words}");
            }
        };
        // Nobody answers, so it is watched for as long as it is looked at: a match by the script is over within milliseconds.
        let mut p = begins(Plays::Hangs);
        p.t.window.settled();
        now(&p.t, &["Stop"]);
        p.t.click("duel:match:stop");
        over(&mut p.t);
        let mut p = begins(Plays::Script);
        over(&mut p.t);
        p.t.window.settled();
        let said = p.t.window.said();
        let mut own: Vec<&str> = said.iter().map(String::as_str).filter(|s| s.starts_with("Read ")).collect();
        assert_eq!(own.len(), 2, "{wide}, {letters}: {said:?}");
        own.push("Back to your duel");
        now(&p.t, &own);
    }
}

/// What a match may spend is said whole over the dialog's two words, on the narrowest phone too (B336).
#[test]
fn a_phone_says_what_a_match_may_spend_whole() {
    let server = choice(rules()).connections[1].clone();
    // The app's own search costs nothing, in more words than a model with no price does.
    for (wide, plays, price) in [
        (360, vec![server.clone()], prices::UNKNOWN),
        (411, vec![server], prices::UNKNOWN),
        (360, vec![], "at list prices"),
        (411, vec![], "at list prices"),
    ] {
        let mut t = Table::new(Form::Phone { tall: true }, (wide, 915), 1.0);
        t.window.hands.app.update_settings(|s| (s.ai.enabled, s.ai.connections) = (true, plays));
        t.window.settled();
        t.click("duel:bar:table");
        t.choose("Ai vs Ai\u{2026}");
        let kit = &t.window.hands.kit;
        for words in ["stops at", price] {
            let read = t.window.hands.page.readings();
            let read = read.iter().find(|r| r.value.contains(words)).unwrap_or_else(|| panic!("{:?}", t.window.said()));
            let (across, down) = (read.exact[2] - read.exact[0], read.exact[3] - read.exact[1]);
            // As many lines as the words need for the width they have.
            let room = across * (down / kit.px(20.0) as f32).round();
            assert!(room + 1.0 >= kit.width_of(&read.value, Set::Text) as f32, "{wide}: {:?}", read.value);
        }
    }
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

#[test]
fn a_model_whose_provider_asks_for_room_is_given_it() {
    // Four seconds after its second try it would ask again: a Stop that sat them out is never done before.
    let stops_at_once = || {
        let Played { mut t, asked, .. } = begun([Plays::Stumbles; 2], rules());
        until(&mut t, "its second try", |_| asked.lock().expect("whole").len() >= 2);
        let second = {
            let at = asked.lock().expect("whole");
            let gap = at[1] - at[0];
            assert!(gap >= Duration::from_secs(1), "asked again after {gap:?}");
            at[1]
        };
        t.click("duel:match:stop");
        over(&mut t);
        let at_once = second.elapsed() < Duration::from_secs(4);
        if at_once {
            assert_eq!(asked.lock().expect("whole").len(), 2, "nothing more is asked");
            assert!(t.duel().matches.ended.as_deref().expect("said").starts_with("Stopped by you"));
        }
        at_once
    };
    // A busy machine may take the four seconds over a press: it is given more goes.
    assert!((0..8).any(|_| stops_at_once()), "Stop sat the wait out");
}

#[test]
fn a_wait_to_ask_again_ends_with_its_cue() {
    let quick = MatchRules { cue_millis: 200, ..rules() };
    let Played { mut t, asked, .. } = begun([Plays::Stumbles; 2], quick);
    over(&mut t);
    assert!(notes(&t).iter().any(|n| n.contains("no answer in 0 s")), "{:?}", notes(&t));
    let at = asked.lock().expect("whole");
    let cues = notes(&t).iter().filter(|n| n.contains("failed this cue")).count();
    assert_eq!(at.len(), cues, "each cue asked once: its second try was past its time");
}

#[test]
fn the_persons_duel_waits_untouched_behind_a_match_whatever_is_asked_of_it() {
    let (mut t, choice) = searches(7, MatchRules { pace_ms: 60_000, ..rules() });
    let draw = |seat| DuelAction::Draw(action::Draw { seat, n: 1 });
    let hand = t.hand(0)[0];
    assert!(t.duels(|d, app| d.act(app, &[draw(0)], Some(0)) && d.act(app, &[draw(0)], Some(0))));
    t.put(hand, common::table::zone(0, ZoneKind::Monster, 0));
    // A move taken back, so that there is one to make again.
    t.duels(|d, app| assert!(d.act(app, &[draw(0)], Some(0))));
    t.duels(|d, app| d.undo(app));
    let (mine, cursor) = (t.log(), t.duel().game.as_ref().expect("a duel").cursor);
    assert!(t.duel().game.as_ref().expect("a duel").can_redo());
    assert!(t.duels(|d, app| d.may_roll(app, 0, true)), "its dice are the person's");
    assert_eq!(matches::start(&mut t.window.hands.app, &choice), None);
    until(&mut t, "its first move", |t| t.duel().matches.live().is_some_and(|g| g.cursor > g.floor));
    let bottom = t.duel().bottom;
    t.duels(|d, app| {
        assert!(!d.act(app, &[draw(0)], Some(0)));
        d.undo(app);
        d.redo(app);
        d.swap(app);
        d.placed = Some(Placed { uid: hand, kind: ZoneKind::Monster, seat: 0, until: i64::MAX });
        assert!(!d.replace(app, ZoneKind::Monster, 1));
        d.placed = None;
        assert!(!d.may_roll(app, 0, true) && !d.may_roll(app, 1, true), "a match's dice are its players'");
        // Nor is a match under way put away.
        d.close_match();
        assert!(d.spectating() && d.matches.running());
    });
    assert_eq!(t.duel().bottom, bottom);
    assert_eq!((t.log(), t.duel().game.as_ref().expect("a duel").cursor), (mine, cursor), "as it was left");
    t.window.key("escape");
    over(&mut t);
}

#[test]
fn the_apps_search_does_not_play_the_persons_duel_while_a_match_is_watched() {
    let (mut t, choice) = searches(7, MatchRules { pace_ms: 60_000, ..rules() });
    // Its seat's turn, which it is not yet asked to take.
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
    assert_eq!(matches::start(&mut t.window.hands.app, &choice), None);
    t.window.hands.app.update_settings(|s| {
        (s.duel.ai_player, s.duel.ai_plays, s.duel.ai_seat, s.duel.ai_pace) = ("search".into(), true, 1, 0);
    });
    let mine = t.log();
    for _ in 0..200 {
        t.window.hands.dispatch(neue_pages::desk::Input::Tick);
        assert!(!t.duel().search.busy() && !t.duel().search.thinking, "it thinks of the duel behind the match");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(t.log(), mine);
    t.window.key("escape");
    over(&mut t);
    t.window.key("escape");
    until(&mut t, "its turn, once the duel is back", |t| t.state().turn == 3);
}

#[test]
fn a_series_stopped_by_the_person_plays_no_more_of_it() {
    use neue_pages::pages::duel::brain_pairs;
    let mut p = within_reach(Form::Desk, (1920, 1080), [Plays::Hangs; 2]);
    assert_eq!(brain_pairs::start(&mut p.t.window.hands.app, &choice(rules()), 1, 2), None);
    until(&mut p.t, "a model asked", |_| p.sent.iter().any(|s| !s.lock().expect("whole").is_empty()));
    // A backup put back while it plays is no end to it.
    p.t.window.hands.app.with(|d: &mut Duels, app| d.reload(app));
    assert!(p.t.duel().spectating() && p.t.duel().matches.running() && p.t.duel().pairs.running());
    p.t.duels(|d, _| d.stop_the_pairs());
    over(&mut p.t);
    p.t.pass(500);
    let pairs = &p.t.duel().pairs;
    assert!(!pairs.running() && !p.t.duel().matches.running());
    let said = "Stopped after 0 of 4 matches: what was played is read as it stands.";
    assert_eq!((pairs.played, pairs.said.as_deref()), (0, Some(said)));
    // Test scores says where it came to.
    neue_pages::ai::hands::open_scores(&mut p.t.window.hands.app);
    p.t.window.settled();
    assert!(p.t.window.says(said), "{:?}", p.t.window.said());
}

#[test]
fn a_search_that_runs_late_is_said_to_have() {
    let (mut t, choice) = searches(7, MatchRules { cue_millis: 0, turn_cap: 4, ..rules() });
    assert_eq!(matches::start(&mut t.window.hands.app, &choice), None);
    over(&mut t);
    assert!(notes(&t).iter().any(|n| n.contains("no answer in 0 s")), "{:?}", notes(&t));
}

#[test]
fn a_series_that_cannot_begin_says_why() {
    use neue_pages::pages::duel::brain_pairs;
    let mut p = within_reach(Form::Desk, (1920, 1080), [Plays::Script; 2]);
    let app = &mut p.t.window.hands.app;
    let good = choice(rules());
    assert_eq!(brain_pairs::start(app, &good, 1, 0).as_deref(), Some("Choose how many pairs."));
    let nobody = "Choose the seat that plays without its brain.";
    assert_eq!(brain_pairs::start(app, &good, 2, 1).as_deref(), Some(nobody));
    let mut empty = good;
    empty.seats[0].main.clear();
    assert_eq!(brain_pairs::start(app, &empty, 1, 1), None);
    let pairs = &app.held::<Duels>().expect("the page").pairs;
    assert!(!pairs.running());
    assert_eq!(pairs.said.as_deref(), Some("The series ended: alpha has no Main Deck to draw from."));
}

#[test]
fn a_series_is_begun_from_the_dialog_the_seat_at_the_bottom_first() {
    let (mut t, choice) = searches(7, rules());
    t.window.hands.app.builder.deck.main = choice.seats[0].main.iter().map(|c| CardId(*c)).collect();
    t.duels(|d, _| d.bottom = 1);
    t.click("duel:bar:table");
    t.choose("Ai vs Ai\u{2026}");
    let said = t.window.said();
    let at = |words: &str| said.iter().position(|s| s == words).unwrap_or_else(|| panic!("{words}: {said:?}"));
    assert!(at("Bottom seat") < at("Top seat"));
    let place = |t: &Table, name: &str| t.window.at(name).1;
    assert!(place(&t, "duel:match:deck:1") < place(&t, "duel:match:deck:0"), "the bottom seat is Seat 2");
    t.reach("duel:match:more");
    t.click("duel:match:more");
    t.reach("duel:match:blank:1");
    t.click("duel:match:blank:1");
    assert!(t.window.says("Off") && t.window.says("Start the match"), "one match until pairs are chosen");
    let pairs = neue_core::ai::brain::brain_pairs::COUNTS[1];
    assert!(t.window.says(&pairs.to_string()), "{:?}", t.window.said());
    t.reach("duel:match:pairs:1");
    t.click("duel:match:pairs:1");
    assert!(t.window.says(&format!("Start {pairs} pairs")), "{:?}", t.window.said());
    t.click("duel:match:start");
    assert!(!t.window.hands.app.dialog_open(), "{}", t.note());
    assert!(t.duel().pairs.running() && t.duel().spectating());
    assert_eq!(t.duel().pairs.total, usize::try_from(pairs).expect("a count") * 2);
    t.duels(|d, _| d.stop_the_pairs());
    over(&mut t);
    assert!(!t.duel().pairs.running());
}

/// On a phone the bar that says who won leaves the table in sight, and offers no Undo of a match that is only watched.
#[test]
fn a_match_that_is_over_leaves_its_table_in_sight_on_a_phone() {
    let mut p = within_reach(Form::Phone { tall: true }, (720, 1280), [Plays::Script; 2]);
    assert_eq!(matches::start(&mut p.t.window.hands.app, &choice(rules())), None);
    over(&mut p.t);
    p.t.window.settled();
    assert!(
        p.t.window.mentions("wins the duel") && !p.t.window.mentions("Undo takes it back"),
        "{:?}",
        p.t.window.said()
    );
}

/// A best of three of the person's own waits under a match of Ai's that is watched, and is there when they go back (B1708).
#[test]
fn the_persons_match_waits_under_one_that_is_watched() {
    let (mut t, choice) = searches(7, MatchRules { turn_cap: 2, ..rules() });
    let concedes = DuelAction::Concede(action::Concede { seat: 1 });
    t.duels(|d, app| assert!(d.act(app, &[concedes], Some(1))));
    t.still();
    assert!(t.window.has("duel:match:next"), "{:?}", t.window.said());
    let goes_on = |t: &Table| t.window.mentions(", game 2 of 3");
    // Ended, it would make itself again from the table; in its second game it has to have waited.
    for second in [false, true] {
        if second {
            t.click("duel:match:next");
            t.still();
        }
        assert_eq!(matches::start(&mut t.window.hands.app, &choice), None);
        over(&mut t);
        t.window.settled();
        assert!(!t.window.has("duel:match:next") && !goes_on(&t), "nothing of theirs is offered over it");
        t.click("duel:match:back");
        t.still();
        assert!(goes_on(&t) && !t.window.says("End the match?"), "{second}: {:?}", t.window.said());
    }
}
