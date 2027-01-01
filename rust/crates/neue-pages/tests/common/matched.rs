//! Ai against Ai as the studio stands it (`StudioMatch.kt`): two scripts at their seats through the app's own match, its
//! referee and its table: one watched while the second seat thinks, one played to its end, or the dialog that starts it.

use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, StopReason, ToolUse, Usage};
use neue_core::ai::providers::model_names;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::duel::log::SeatSetup;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::json::{Element, Object};
use neue_core::model::card::CardId;
use neue_core::stored::generated::AiConnection;
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{
    self, Connect, Connections, Ender, Learned, MatchChoice, Model, Traces, search,
};
use neue_pages::shell::{App, PageId};

use super::decks::{DAY, settle};
use super::frame::Framed;

/// `Script`: goes first, summons what the menu offers, attacks when it can and wins on turn 3; or holds, thinking.
struct Script {
    holds: bool,
    held: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
}

fn words(turn: &ChatTurn) -> String {
    turn.parts.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.text.as_str()) } else { None }).collect()
}

fn answers(turn: &ChatTurn) -> Option<&str> {
    turn.parts.iter().find_map(|p| if let Part::ToolResult(r) = p { Some(r.content.as_str()) } else { None })
}

/// The first op of the menu that summons: `s h3`.
fn summons(menu: &str) -> Option<String> {
    menu.match_indices("`s h").find_map(|(at, _)| {
        let op = menu[at + 1..].split('`').next()?;
        (op.len() == 4 && op.ends_with(|c: char| c.is_ascii_digit())).then(|| op.to_string())
    })
}

impl ModelBackend for Script {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let since = request.history.iter().rposition(|t| t.role == Role::User && answers(t).is_none()).expect("a cue");
        let cue = words(&request.history[since]);
        let head = cue.lines().next().unwrap_or_default();
        let turn = head.split_once("turn ").map_or("", |(_, rest)| rest);
        let turn: i32 = turn.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        let ran: Vec<&str> = request.history[since..].iter().filter_map(answers).collect();
        let act = |op: &str| {
            let mut input = Object::default();
            input.push("ops", Element::Array(op.split(';').map(Element::string).collect()));
            Some(("duel_act", input))
        };
        let play = head.contains("\u{b7} play]");
        let call = match (ran.len(), play) {
            (0, false) if head.contains("\u{b7} choose]") => act("go first"),
            (0, false) if head.contains("\u{b7} resolve]") => act("resolve"),
            (0, true) if turn >= 3 => act("m1;bp;lp opp -8000"),
            (0, true) => act("m1"),
            // Its one line on turn 3 is all of it, and what is no turn or choice of its own it lets pass.
            _ if !play || turn >= 3 => None,
            (1, true) => Some(("duel_moves", Object::default())),
            (2, true) if summons(ran[1]).is_some() => summons(ran[1]).and_then(|op| act(&op)),
            (2 | 3, true) if self.holds => {
                self.held.store(true, Ordering::Relaxed);
                while !self.stopped.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                return ControlFlow::Break(());
            }
            (2, true) => act("end"),
            (3, true) if summons(ran[1]).is_some() => act("end"),
            _ => None,
        };
        // A cue's spending is said once, as the studio's player says it.
        let usage = if ran.is_empty() {
            Usage { input: 3_000, output: 1_500, cache_read: 12_000, ..Usage::default() }
        } else {
            Usage::default()
        };
        let (stop, part) = match call {
            None => (StopReason::End, Part::of_text("Done.")),
            Some((name, input)) => {
                let (id, name) = (format!("s{}", request.history.len()), name.to_string());
                let call = ToolUse { id, name, input, extra: None, extra_from: String::new() };
                (StopReason::ToolUse, Part::ToolUse(call))
            }
        };
        emit(BackendEvent::Finished {
            stop,
            turn: Some(ChatTurn::new(Role::Assistant, vec![part], 0)),
            usage: Some(usage),
            text: String::new(),
            served: String::new(),
        })
    }
}

struct Opens(bool, Arc<AtomicBool>);

impl Model for Opens {
    fn room(&self) -> i32 {
        0
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let stopped = Arc::new(AtomicBool::new(false));
        let script = Script { holds: self.0, held: self.1.clone(), stopped: stopped.clone() };
        (Box::new(script), Arc::new(move || stopped.store(true, Ordering::Relaxed)))
    }
}

/// The second seat holds where it is asked to.
struct Scripts(bool, Arc<AtomicBool>);

impl Connect for Scripts {
    fn model(&self, _: &App, connection: &AiConnection, _: &[ToolSpec]) -> Result<Box<dyn Model>, String> {
        Ok(Box::new(Opens(self.0 && connection.id == "studio-o", self.1.clone())))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        Arc::new(|_| {})
    }

    fn traces(&self, _: &str, _: &str, _: &AiConnection) -> Option<Box<dyn Traces>> {
        None
    }

    fn learned(&self, _: &App, _: &SeatSetup) -> Learned {
        Learned::default()
    }
}

fn dealt() -> i64 {
    DAY
}

/// `studioMatch(how)` over the made-up scene.
pub fn stand_at(framed: &mut Framed, how: &str) {
    let made = |id: &str, label: &str, model: &str| AiConnection {
        id: id.into(),
        provider: "custom".into(),
        label: label.into(),
        model: model.into(),
        ..search()
    };
    let connections = [made("studio-a", "First server", "model-one"), made("studio-o", "Second server", "model-two")];
    let held = Arc::new(AtomicBool::new(false));
    let scripts = Scripts(how == "live", held.clone());
    framed.app.with(|c: &mut Connections, _| c.0 = Some(Rc::new(scripts)));
    framed.app.update_settings(|s| {
        s.ai.connections = connections.to_vec();
        s.ai.active = Some("studio-a".into());
        s.ai.enabled = true;
    });
    framed.app.with(|d: &mut Duels, _| d.clock = dealt);
    if how == "dialog" {
        settle(framed);
        framed.press("duel:bar:new");
        settle(framed);
        framed.press("duel:setup:who:1");
        settle(framed);
        framed.press("duel:setup:watch");
        settle(framed);
        return;
    }
    let b = &framed.app.builder;
    let codes = |cards: &[CardId]| cards.iter().map(|c| c.0).collect::<Vec<i32>>();
    let seat = |c: &AiConnection| MatchSeat {
        name: model_names::short(&c.model),
        deck_id: b.deck_id.clone(),
        deck_name: b.name.clone(),
        main: codes(&b.deck.main),
        extra: codes(&b.deck.extra),
        connection: c.label.clone(),
        model: c.model.clone(),
        ..MatchSeat::default()
    };
    let choice = MatchChoice {
        seats: [seat(&connections[0]), seat(&connections[1])],
        connections,
        seed: Some(7),
        rules: MatchRules { turn_cap: 12, token_cap: 1_000_000, pace_ms: 0, ..MatchRules::default() },
        series: None,
    };
    assert_eq!(matches::start(&mut framed.app, &choice), None);
    // The studio's pictures are drawn with Ai off, all but the dialog's. So it is before the window's first look: turned off under
    // its eyes, it would stop the match (B1335).
    framed.app.update_settings(|s| s.ai.enabled = false);
    // Given up where it stands still, and not where a slow machine plays it slowly.
    let far = |framed: &Framed| {
        let matches = framed.app.held::<Duels>().map(|d| &d.matches);
        matches.map(|m| (m.live().map(|game| game.cursor), m.spent, m.status.clone()))
    };
    let (mut was, mut since) = (far(framed), Instant::now());
    while !held.load(Ordering::Relaxed) && framed.app.held::<Duels>().is_some_and(|d| d.matches.running()) {
        let now = far(framed);
        if now != was {
            (was, since) = (now, Instant::now());
        }
        assert!(since.elapsed() < Duration::from_mins(2), "the match stands still at {was:?}");
        framed.dispatch(Input::Tick);
        std::thread::sleep(Duration::from_millis(5));
    }
    framed.app.go(PageId::Duel, None);
    settle(framed);
    // The cards come to rest, and what was said of its end goes.
    for frame in 1..=100 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 200);
    }
}
