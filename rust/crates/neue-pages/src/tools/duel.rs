//! The duel table (`AiDuel`): read, moved, solved and searched as the seat Ai plays, with the eyes the person gave it. A networked
//! table is two people's, and closed to it.
//!
//! The ladder and what Ai proposes for it are [`super::ladder`]'s. Not here: simulated matches (`match_request`,
//! `match_results`), which are the Mapper's page's. Each says so.

use neue_core::ai::web::one_line;
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use neue_core::ai::chat::MODE_DUEL;
use neue_core::ai::playbook::playbook_search;
use neue_core::ai::tool_spec;
use neue_core::duel::Thrown;
use neue_core::duel::action::DuelAction;
use neue_core::duel::ai::ai_table;
use neue_core::duel::ai::brief::{self, Told};
use neue_core::duel::ai::combo_recorder::{self, Reader};
use neue_core::duel::ai::combos::{self, Combo, ComboBook, Playing};
use neue_core::duel::ai::duel_moves::{self, Asked};
use neue_core::duel::ai::duel_triggers::{self, Watch};
use neue_core::duel::ai::secrets;
use neue_core::duel::coach::review_words;
use neue_core::duel::log::{DuelCodec, DuelGame, SeatSetup};
use neue_core::duel::net::duel_host::MAX_ACTIONS;
use neue_core::duel::record::duel_results::{AI_VS_AI, CONCEDE, DuelResult, LIMIT, LOUNGE, ROLL};
use neue_core::duel::record::duel_scores;
use neue_core::duel::replay::past;
use neue_core::duel::search::regret;
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::turn_line;
use neue_core::duel::search::turn_search::{DEFAULT_BUDGET, Settings};
use neue_core::duel::search::turn_solve;
use neue_core::duel::search::turn_value::TurnValue;
use neue_core::duel::search::worlds::Prior;
use neue_core::duel::text::lookup::{self, Lookup, Search, Want};
use neue_core::duel::text::words;
use neue_core::duel::verbs::name_of;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use super::decks::stored;
use super::{Answer, Desk, Group, Reply, duel_words, ladder};
use crate::effects;
use crate::free_id;
use crate::library::{civil, now};
use crate::pages::duel::Duels;
use crate::pages::duel::setup;
use crate::pages::duel::with_ai::{Line, Opponent};
use crate::shell::{App, PageId};
use crate::work::{Asked as Stop, Came, Work};

/// The tools of the duel table.
pub(super) struct DuelTools;

/// An answer; or a refusal in words; or what broke down.
pub(super) type Said = Result<Answer, Why>;

/// Why there is no answer.
pub(super) enum Why {
    /// Said to Ai.
    Fail(String),
    /// What it threw.
    Threw(String),
}

impl From<Thrown> for Why {
    fn from(thrown: Thrown) -> Self {
        Why::Threw(thrown.what.to_string())
    }
}

impl From<Said> for Reply {
    fn from(said: Said) -> Self {
        match said {
            Ok(answer) => Reply::Done(answer),
            Err(Why::Fail(why)) => Reply::Done(Answer::fail(why)),
            Err(Why::Threw(why)) => Reply::Threw(why),
        }
    }
}

pub(super) fn fail<T>(why: impl Into<String>) -> Result<T, Why> {
    Err(Why::Fail(why.into()))
}

const TOOLS: [&str; 16] = [
    "duel_state",
    "duel_moves",
    "duel_solve",
    "duel_act",
    "duel_peek",
    "duel_log",
    "duel_setup",
    "duel_combo",
    "duel_ruling",
    "duel_watch",
    "duel_records",
    "duel_review",
    "duel_search",
    "duel_opponent",
    "duel_ladder",
    "value_propose",
];

impl Group for DuelTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !TOOLS.contains(&name) {
            return None;
        }
        let (ai, its_own) = (desk.name(), desk.mode() == Some(MODE_DUEL));
        let app = &mut *desk.app;
        // A table over the network is two people's: Ai neither reads nor moves either seat there.
        let networked = duels(app, |d, _| d.networked());
        if let Some(why) = ai_table::refusal(name, string(i, "action"), networked) {
            return Some(Answer::fail(why).into());
        }
        Some(match name {
            "duel_state" => duels(app, |d, app| state(d, app, i)).into(),
            "duel_moves" => duels(app, |d, app| moves(d, app, i)).into(),
            "duel_solve" => solve(app, i),
            "duel_act" => act(app, i),
            "duel_peek" => duels(app, |d, app| peek(d, app, i, &ai)).into(),
            "duel_log" => duels(app, |d, app| log(d, app, i)).into(),
            "duel_setup" => deal(app, i, &ai).into(),
            "duel_combo" => combo(app, i, its_own),
            "duel_ruling" => duels(app, |d, app| ruling(d, app, i)).into(),
            "duel_watch" => duels(app, |d, app| watch(d, app, i)).into(),
            "duel_records" => records(app, i, &ai).into(),
            "duel_review" => duels(app, |d, app| review(d, app, i)).into(),
            "duel_search" => search(app, i),
            "duel_ladder" => ladder::stands(app),
            "value_propose" => ladder::propose(app, i).into(),
            _ => opponent(app, i).into(),
        })
    }
}

fn duels<R>(app: &mut App, does: impl FnOnce(&mut Duels, &mut App) -> R) -> R {
    app.with(does)
}

fn string<'a>(i: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(i, key)
}

/// `string(key)?.trim()`, with nothing in it as none.
fn trimmed<'a>(i: &'a Object, key: &str) -> Option<&'a str> {
    string(i, key).map(kotlin::trim).filter(|s| !s.is_empty())
}

fn table(d: &Duels) -> Result<&DuelGame, Why> {
    let none = "There is no duel on the table: ask the person to start one (New duel).";
    d.game.as_ref().ok_or_else(|| Why::Fail(none.into()))
}

fn any(d: &Duels) -> Result<&DuelGame, Why> {
    d.game.as_ref().ok_or_else(|| Why::Fail("There is no duel on the table.".into()))
}

fn full(d: &Duels, app: &App) -> bool {
    d.ai_knows(app) == brief::FULL
}

/// `aiSeat()`: the seat Ai plays: the page's, or the only one at one player's table.
fn ai_seat(d: &Duels, app: &App) -> i32 {
    if d.game.as_ref().is_some_and(|g| g.state.solo) { 0 } else { app.settings().duel.ai_seat }
}

/// `seat(i)`: the seat Ai acts as: the one asked for, else its own.
fn seat_of(d: &Duels, app: &App, i: &Object) -> i32 {
    if d.game.as_ref().is_some_and(|g| g.state.solo) {
        return 0;
    }
    tool_spec::int(i, "seat").unwrap_or(app.settings().duel.ai_seat).clamp(0, 1)
}

/// `readerSeat(i)`: the seat it reads as: its own, unless the person let it know everything.
fn reader(d: &Duels, app: &App, i: &Object) -> i32 {
    if full(d, app) { seat_of(d, app, i) } else { ai_seat(d, app) }
}

/// `perspective(i)`: whose eyes it reads with: the person's setting, always; another view may be asked for only with all of it.
fn eyes(d: &Duels, app: &App, i: &Object) -> String {
    let known = [brief::FULL, brief::SELF, brief::OPPONENT, brief::AUTO];
    let asked = string(i, "perspective").filter(|p| full(d, app) && known.contains(p));
    asked.unwrap_or_else(|| d.ai_knows(app)).to_string()
}

/// The table in words, as `viewer` sees it from `seat`'s side.
fn described(d: &Duels, app: &App, viewer: Option<i32>, seat: i32, history: &[String]) -> Result<String, Why> {
    let g = any(d)?;
    let tally = d.tally(app, viewer);
    let with = Told { seat: Some(seat), tally: tally.as_deref(), rulings: Some(&d.rulings), history };
    Ok(brief::describe(&g.state, viewer, &d.pool(app), g.header.seed, &with)?)
}

fn state(d: &Duels, app: &App, i: &Object) -> Said {
    let g = table(d)?;
    let seat = reader(d, app, i);
    let eyes = eyes(d, app, i);
    let viewer = brief::viewer(&eyes, seat);
    let history = brief::turn_lines(g, viewer, &d.pool(app), brief::TURN_LINES)?;
    let mut said = described(d, app, viewer, seat, &history)?;
    if eyes == brief::AUTO {
        said += "\n\nKnowledge: auto \u{2014} duel_peek if a hidden card would change your play; every peek is logged.";
    }
    Ok(Answer::ok(said, "Read the duel table"))
}

fn moves(d: &Duels, app: &App, i: &Object) -> Said {
    let g = table(d)?;
    let (seat, state, pool) = (ai_seat(d, app), &g.state, d.pool(app));
    let only = match trimmed(i, "card") {
        None => None,
        Some(q) => {
            let how = Search { want: Want::Target, secret: g.header.seed, ..Search::default() };
            match lookup::lookup(q, state, seat, &pool, &how)? {
                Lookup::One(uid) => Some(uid),
                Lookup::Many(names) => {
                    let names = names.join(" or ");
                    return fail(format!("\u{201c}{q}\u{201d} could be {names}: give its coordinate."));
                }
                Lookup::None(missing) => return fail(missing.why),
            }
        }
    };
    let menu = duel_moves::menu(state, seat, &pool, g.header.seed, Asked { only, shortcuts: None, allow: None })?;
    if menu.is_empty() {
        let none = if only.is_some() { "No move for that card now." } else { "No moves now." };
        return Ok(Answer::ok(none, "Read the moves"));
    }
    let cap = tool_spec::int(i, "limit").and_then(|n| usize::try_from(n.clamp(10, 600)).ok());
    let said = duel_moves::words(&menu, cap.unwrap_or(duel_moves::CAP));
    let count: usize = menu.iter().map(|group| group.moves.len()).sum();
    let head = format!(
        "Your moves as {} \u{2014} each `op` exactly as duel_act takes it; add a zone to put a card elsewhere (s h2 m4):",
        words::seat_label(state, seat)
    );
    Ok(Answer::ok(format!("{head}\n{said}"), format!("Read {count} moves")))
}

fn log(d: &Duels, app: &App, i: &Object) -> Said {
    let g = any(d)?;
    let viewer = brief::viewer(&eyes(d, app, i), reader(d, app, i));
    let count = usize::try_from(tool_spec::int(i, "count").unwrap_or(40).clamp(1, 400)).unwrap_or(40);
    let lines = duel_words::log(g, viewer, &d.pool(app))?;
    let last = lines[lines.len().saturating_sub(count)..].join("\n");
    let said = if kotlin::is_blank(&last) { "Nothing has happened yet.".to_string() } else { last };
    Ok(Answer::ok(said, "Read the duel's log"))
}

// ---- worked out away from the window ---------------------------------------------------------------------------------

/// What a search is made from, on a thread of its own.
struct Input {
    record: String,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
    seat: i32,
    knows: &'static str,
}

impl Input {
    fn of(app: &App, g: &DuelGame, seat: i32, knows: &'static str) -> Self {
        let record = DuelCodec::encode(&g.record("", None, None, 0)).unwrap_or_default();
        Input { record, cards: app.builder.cards.clone(), root: app.folder.clone(), seat, knows }
    }

    fn game(&self) -> Result<DuelGame, String> {
        let record = DuelCodec::decode(&self.record).ok_or("the duel does not read")?;
        DuelGame::of(&record).map_err(|thrown| thrown.what.to_string())
    }
}

/// `does` on a thread of its own, which stops as the call is let go of; its answer, or what it threw.
pub(super) fn away(app: &App, does: impl FnOnce(&Stop) -> Result<Answer, String> + Send + 'static) -> Reply {
    let work = match Work::begin("a duel tool", app.waker.clone(), move |stop, tell| tell.say(does(stop))) {
        Ok(work) => work,
        Err(why) => return Reply::Threw(why),
    };
    Reply::Waits(Box::new(move |_| match work.next() {
        None => Poll::Pending,
        Some(Came::Found(said)) => Poll::Ready(said.into()),
        Some(Came::Died(why)) => Poll::Ready(Reply::Threw(why)),
        Some(Came::Over) => Poll::Ready(Reply::Threw("it ended without a word".into())),
    }))
}

fn knows(d: &Duels, app: &App) -> &'static str {
    if full(d, app) { brief::FULL } else { brief::SELF }
}

fn solve(app: &mut App, i: &Object) -> Reply {
    let budget = tool_spec::int(i, "budget").unwrap_or(DEFAULT_BUDGET).clamp(1_000, 200_000);
    let begun = duels(app, |d, app| {
        let g = table(d)?;
        let seat = ai_seat(d, app);
        if let Some(why) = turn_solve::refusal(g, seat) {
            return fail(why);
        }
        Ok(Input::of(app, g, seat, knows(d, app)))
    });
    match begun {
        Ok(input) => away(app, move |stop| solved(&input, budget, stop)),
        Err(why) => Reply::from(Err(why)),
    }
}

fn solved(input: &Input, budget: i32, stop: &Stop) -> Result<Answer, String> {
    let (g, seat, knows) = (input.game()?, input.seat, input.knows);
    let pool = &input.cards;
    let kit = effects::kit(input.root.as_ref(), pool);
    let stop = stop.clone();
    let settings = Settings { budget, cancelled: Rc::new(move || stop.stopped()), ..Settings::default() };
    let Some(s) = turn_solve::solve(&g, seat, &kit, knows, settings, None) else {
        let why = turn_solve::refusal(&g, seat);
        return Ok(Answer::fail(why.unwrap_or_else(|| "The turn could not be solved.".into())));
    };
    let r = &s.result;
    let name = |code: i32| pool.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |c| c.name.clone());
    let on = |uid: i32| s.fork.state.card(uid).map_or_else(|| "a card".to_string(), |c| name(c.code));
    let line = turn_line::words(&r.steps, seat, &name, &on, false);
    let seen = knows == brief::FULL;
    let mut out = format!(
        "Your best turn as {}, on the table as {}:\n",
        words::seat_label(&g.state, seat),
        if seen { "it is" } else { "your seat sees it" }
    );
    if line.is_empty() {
        out += &format!("{}\n", turn_solve::nothing(r.complete));
    }
    for (n, step) in (1..).zip(&line) {
        out += &format!("{n}. {step}\n");
    }
    let comes_to = r.parts.as_ref().map_or_else(|| "nothing to measure".to_string(), TurnValue::words);
    out += &format!("It comes to: {comes_to}.\n");
    if let Some(why) = &s.problem {
        out += &format!("It could not be played out to the end on the search's table: {why}\n");
    }
    out += match (r.complete, line.is_empty()) {
        (true, _) => "Every line was searched",
        (false, true) => "Not every line was searched",
        (false, false) => "The search was cut short: this is the best line it found",
    };
    out += &format!(" ({} engine moves, {} tables).\n", r.moves, r.positions);
    out += if seen { turn_solve::ASSUMES_SEEN } else { turn_solve::ASSUMES };
    out += "\nPlay it with duel_act, a step at a time; the effects' choices are yours to make as the line says.";
    Ok(Answer::ok(out, format!("Solved the turn: {} steps", line.len())))
}

fn search(app: &mut App, i: &Object) -> Reply {
    let asked = tool_spec::int(i, "seat").map(|s| s.clamp(0, 1));
    let begun = duels(app, |d, app| {
        let g = table(d)?;
        if g.state.solo {
            return fail("A one-player table has no other seat to search against: duel_solve plays a turn alone.");
        }
        // Another seat's search is dealt from that seat's eyes, its hand among them: only with full knowledge.
        let seat = asked.unwrap_or_else(|| ai_seat(d, app));
        if seat != ai_seat(d, app) && !full(d, app) {
            return fail(
                "You search from your own seat only: the other seat's search would read their hidden cards. Omit seat, or \
                 ask the person for full knowledge.",
            );
        }
        let (prior, named) = d.guess(app, seat, full(d, app));
        // Said alike whether or not it is the deck dealt to them, or the answer would tell which it is.
        let said = d.ai.opponent.as_ref().filter(|o| !full(d, app) && o.duel == g.header.id).map(|o| o.name.clone());
        Ok((Input::of(app, g, seat, knows(d, app)), prior, (named, said), d.version()))
    });
    let word = string(i, "strength").unwrap_or(&app.settings().duel.ai_strength).to_string();
    match begun {
        Ok((input, prior, (named, said), version)) => {
            let from = match (&prior, named) {
                _ if said.is_some() => format!(
                    "the deck you named, {} (from the field instead, if that is the very list dealt to them: it is not yours to \
                     read)",
                    said.unwrap_or_default()
                ),
                (Prior::Decklist { .. }, _) if input.knows == brief::FULL => {
                    "their list (you may see everything)".to_string()
                }
                (Prior::Decklist { .. }, named) => {
                    format!("the deck you named, {}", named.as_deref().unwrap_or("null"))
                }
                (Prior::Interaction(_), _) => "the field's hand traps as last read".to_string(),
                _ => "nothing (no field read and no deck named): their hidden cards do nothing".to_string(),
            };
            away(app, move |stop| searched(&input, &prior, &from, (Strength::of(&word), &version), stop))
        }
        Err(why) => Reply::from(Err(why)),
    }
}

fn searched(
    input: &Input,
    prior: &Prior,
    from: &str,
    (strength, version): (Strength, &SearchVersion),
    stop: &Stop,
) -> Result<Answer, String> {
    let (g, seat) = (input.game()?, input.seat);
    let kit = effects::kit(input.root.as_ref(), &input.cards);
    let stop = stop.clone();
    let ask = regret::Ask {
        value: TurnValue::new(version.weights),
        cancelled: Rc::new(move || stop.stopped()),
        chance: version.chance,
        hold: version.hold,
        ..regret::Ask::new(strength.worlds(), strength.moves())
    };
    let d = regret::decide(&Seen::of(&g, seat, &kit, input.knows), prior, &kit, &ask);
    let how = duel_words::Table { s: &g.state, seat, catalog: &kit.catalog, kit: &kit, secret: g.header.seed };
    let out = format!(
        "Search {} for {} at {}: {} worlds, their hidden cards guessed from {from}, {} engine moves.\n{}\nThese are the \
         search's numbers on its value of a turn's end, not certainty; play your choice with duel_act.",
        version.name(),
        words::seat_label(&g.state, seat),
        strength.label(),
        d.worlds.len(),
        d.moves,
        duel_words::decision(&d, &how)
    );
    let did = d.choice.as_ref().map(|c| format!("Searched: {}", how.root(&c.root)));
    Ok(Answer::ok(out, did.unwrap_or_else(|| "Searched: nothing valued".into())))
}

/// `duel_opponent`: the deck Ai names as the other seat's, for this duel.
fn opponent(app: &mut App, i: &Object) -> Said {
    duels(app, |d, _| any(d).map(|_| ()))?;
    if tool_spec::bool(i, "clear") == Some(true) {
        duels(app, |d, _| d.ai.opponent = None);
        return Ok(Answer::ok("Forgotten: the search guesses from the field again.", "Forgot the opponent's deck"));
    }
    let library = app.library.as_deref().and_then(|l| neue_store::decks::all(l).ok()).unwrap_or_default();
    let listed = || {
        let one = |d: &neue_store::decks::StoredDeck| format!("{} ({})", d.entry.named(), d.entry.id);
        format!(" The library: {}", library.iter().map(one).collect::<Vec<_>>().join("; "))
    };
    let id = match (trimmed(i, "deck_id"), trimmed(i, "name")) {
        (Some(id), _) => id.to_string(),
        (None, Some(name)) => {
            let n = playbook_search::norm(name);
            let named = |same: &dyn Fn(&str) -> bool| -> Vec<&str> {
                let all = library.iter().filter(|d| same(&playbook_search::norm(&d.entry.named())));
                all.map(|d| d.entry.id.as_str()).collect()
            };
            let mut hits = named(&|of| of == n);
            if hits.is_empty() {
                hits = named(&|of| of.contains(&n));
            }
            match hits[..] {
                [only] => only.to_string(),
                [] => return fail(format!("No deck of the library is called \u{201c}{name}\u{201d}.{}", listed())),
                _ => return fail(format!("\u{201c}{name}\u{201d} could be several decks.{}", listed())),
            }
        }
        (None, None) => return fail(format!("Name a deck by its id or name, or clear: true.{}", listed())),
    };
    let Some(deck) = stored(app, &id).map_err(Why::Threw)? else {
        return fail(format!("No deck {id}.{}", listed()));
    };
    let main: Vec<i32> = deck.entry.deck.main.iter().map(|c| c.0).collect();
    let name = deck.entry.named();
    if main.is_empty() {
        return fail(format!("\u{201c}{name}\u{201d} has no Main Deck."));
    }
    let count = main.len();
    let all = duels(app, |d, app| {
        let duel = d.game.as_ref().map(|g| g.header.id.clone()).unwrap_or_default();
        d.ai.opponent = Some(Opponent { duel, deck_id: Some(id.clone()), name: name.clone(), main });
        full(d, app)
    });
    let own = if all {
        ""
    } else {
        " If it is the very list dealt to them, that list is not yours to read, and the search guesses from the field."
    };
    Ok(Answer::ok(
        format!(
            "Named \u{201c}{name}\u{201d} as their deck for this duel: your playbook's notes on the matchup come with each cue \
             now, and the search guesses their hidden cards from it ({count} cards) \u{2014} in duel_search, and when Search \
             plays your seat. With full knowledge it reads their real list instead.{own}"
        ),
        format!("Named \u{201c}{name}\u{201d} as their deck"),
    ))
}

// ---- moves -----------------------------------------------------------------------------------------------------------

/// A line played out at the person's pace, and what is said of it at the end.
fn play_out(
    app: &mut App,
    line: Line,
    pace: i32,
    then: impl FnOnce(&Duels, &App, crate::pages::duel::with_ai::Played) -> Said + 'static,
) -> Reply {
    let plays = duels(app, |d, _| d.ai.plays());
    let pace = Duration::from_millis(u64::try_from(pace.max(0)).unwrap_or(0));
    let mut playing = Lined { line, waits: None };
    // The table's word that it is being played goes with this, however the line ends or is let go of.
    let mut plays = Some(plays);
    let mut then = Some(then);
    let mut end = move |app: &mut App, played: Result<crate::pages::duel::with_ai::Played, Thrown>| -> Reply {
        duels(app, |d, app| match (played, then.take()) {
            (Ok(played), Some(then)) => then(d, app, played).into(),
            (Err(thrown), _) => Reply::Threw(thrown.what.to_string()),
            (Ok(_), None) => Reply::Threw("it was over already".into()),
        })
    };
    Reply::Waits(Box::new(move |app| {
        loop {
            if let Some(wait) = &playing.waits {
                match wait.next() {
                    None => return Poll::Pending,
                    Some(Came::Over | Came::Died(_)) => playing.waits = None,
                    Some(Came::Found(())) => {}
                }
                continue;
            }
            let came = duels(app, |d, app| d.line_on(app, &mut playing.line));
            if !matches!(came, Ok(None)) {
                drop(plays.take());
            }
            match came {
                Err(thrown) => return Poll::Ready(end(app, Err(thrown))),
                Ok(Some(played)) => return Poll::Ready(end(app, Ok(played))),
                Ok(None) if pace.is_zero() => {}
                Ok(None) => {
                    let sleeps = move |_: &Stop, _: &crate::work::Tell<()>| std::thread::sleep(pace);
                    playing.waits = Work::begin("a line's pace", app.waker.clone(), sleeps).ok();
                }
            }
        }
    }))
}

/// A line being played, and the wait before its next step.
struct Lined {
    line: Line,
    waits: Option<Work<()>>,
}

fn act(app: &mut App, i: &Object) -> Reply {
    let ready = duels(app, |d, app| -> Result<(Vec<String>, i32, i32), Why> {
        let mine = ai_seat(d, app);
        let given = tool_spec::strings(i, "ops").into_iter().filter(|op| !kotlin::is_blank(op));
        // What Ai says into the duel's record never names its hidden cards: the record is what replays show.
        let said = |op: String| {
            let line = kotlin::trim(&op);
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let word = kotlin::lowercase(word);
            match &d.game {
                Some(g) if ["say", "chat", "note", "lock"].contains(&word.as_str()) => {
                    let told = secrets::redact(rest, &g.state, 1 - mine, mine, &d.pool(app));
                    format!("{word} {}", told.text)
                }
                _ => op,
            }
        };
        let ops: Vec<String> = given.map(said).collect();
        if ops.is_empty() {
            return fail("No ops to play.");
        }
        if ops.len() > MAX_ACTIONS {
            return fail(format!("That is too many moves at once: at most {MAX_ACTIONS}"));
        }
        let g = table(d)?;
        if d.replay.is_some() {
            return fail("A replay is open on the table; the person must close it first.");
        }
        let seat = seat_of(d, app, i);
        if seat != mine && !app.settings().duel.ai_both_seats {
            let (me, them) = (words::seat_label(&g.state, mine), words::seat_label(&g.state, seat));
            return fail(format!(
                "You play {me}. {them} is the person's: ask them to make that move, or to let you move both seats (Ai \u{b7} \
                 Combos \u{203a} Ai may move both seats). To move the phase on their turn, play the phase op as your own \
                 seat: it asks them."
            ));
        }
        Ok((ops, seat, mine))
    });
    let (ops, seat, mine) = match ready {
        Ok(ready) => ready,
        Err(why) => return Reply::from(Err(why)),
    };
    app.go(PageId::Duel, None);
    // A move in a phase gone by: put into the log where it belongs, everything after it folded on top.
    if let Some(at) = string(i, "at").filter(|at| !kotlin::is_blank(at)) {
        return duels(app, |d, app| into_the_past(d, app, at, &ops, seat)).into();
    }
    let settings = &app.settings().duel;
    let pace = tool_spec::int(i, "pace_ms").unwrap_or(settings.ai_pace).clamp(0, 5_000);
    // What it is told comes through its knowledge setting, always as its own seat, never the acting seat's eyes.
    let count = ops.len();
    let line = match duels(app, |d, app| {
        let viewer = brief::viewer(d.ai_knows(app), mine);
        d.line(app, &ops, seat, viewer)
    }) {
        Ok(line) => line,
        Err(thrown) => return Reply::Threw(thrown.what.to_string()),
    };
    let told = move |d: &Duels, app: &App, text: &str, done: usize| -> Said {
        let after = described(d, app, brief::viewer(d.ai_knows(app), mine), mine, &[])?;
        // Planned as the person's seat, a refusal could name their hidden cards: said plainly instead.
        let text = if seat != mine && done == 0 {
            "Nothing was played for their seat: say the move with #uids you can see, or ask them to make it."
        } else {
            text
        };
        let content = format!("{text}\n\nThe table now:\n{after}");
        Ok(if done == 0 {
            Answer { content, summary: "Could not play that".into(), is_error: true, ..Answer::default() }
        } else {
            Answer::ok(content, format!("Played {done} of {count} moves"))
        })
    };
    match line {
        Err(why) => duels(app, |d, app| told(d, app, &why, 0)).into(),
        Ok(line) => play_out(app, line, pace, move |d, app, played| told(d, app, &played.text, played.done)),
    }
}

fn into_the_past(d: &mut Duels, app: &App, at: &str, ops: &[String], seat: i32) -> Said {
    let Some((turn, phase)) = past::parse(at) else {
        return fail(format!("\u{201c}{at}\u{201d} is not a turn and phase: say it like 't2 ep'."));
    };
    let label = phase.label();
    let g = table(d)?;
    let Some(index) = past::index_in(&g.header, g.played(), turn, phase)? else {
        return fail(format!("Turn {turn}'s {label} Phase is now or still to come: play the moves without 'at'."));
    };
    let before = g.state_at(index)?;
    let actions: Vec<DuelAction> = {
        let pool = d.pool(app);
        let with = Playing { catalog: &pool, secret: g.header.seed, shortcuts: None, guess: None, over: true };
        let plan = combos::plan(&before, seat, ops, with)?;
        if let Some(why) = plan.problem {
            return fail(format!("Nothing was put in. {why}"));
        }
        let plan = combos::redacted(&before, seat, &plan, &pool)?;
        if let Some(why) = combos::reach(&before, seat, &plan)? {
            let words = "a player does not do that to a card they cannot see.";
            return fail(format!("Nothing was put in. {why}: {words}"));
        }
        plan.steps.into_iter().flat_map(|(_, actions)| actions).collect()
    };
    let index = i32::try_from(index).unwrap_or(i32::MAX);
    if !d.as_ai(false, |d| d.insert_past(app, index, &actions, Some(seat))) {
        let why = d.problem.clone().unwrap_or_else(|| "the table refused it".into());
        return fail(format!("Nothing was put in: {why}."));
    }
    let struck = duel_words::struck(table(d)?)?;
    let mine = ai_seat(d, app);
    let viewer = brief::viewer(d.ai_knows(app), mine);
    let after = described(d, app, viewer, mine, &[])?;
    let gone = if struck == 0 {
        String::new()
    } else {
        format!(" {struck} later move(s) no longer fit and are struck through in the log.")
    };
    Ok(Answer::ok(
        format!(
            "Put {} move(s) into turn {turn}'s {label} Phase: {}.{gone}\n\nThe table now:\n{after}",
            ops.len(),
            ops.join("; ")
        ),
        format!("Played into turn {turn}'s {label} Phase"),
    ))
}

fn peek(d: &mut Duels, app: &App, i: &Object, ai: &str) -> Said {
    let knowledge = d.ai_knows(app);
    if knowledge != brief::AUTO {
        return fail(format!(
            "Knowledge is {knowledge}, not auto: a peek is not yours to take. Play with what your seat can see."
        ));
    }
    let g = any(d)?;
    let seat = ai_seat(d, app);
    let them = 1 - seat;
    let Some(reason) = trimmed(i, "reason") else { return fail("Say why you need to look.") };
    let count = usize::try_from(tool_spec::int(i, "count").unwrap_or(1).clamp(1, 10)).unwrap_or(1);
    let (s, pool) = (&g.state, d.pool(app));
    let whose = words::possessive(&words::seat_name(s, them));
    let side = |seat: i32| usize::try_from(seat).ok().and_then(|i| s.seats.get(i));
    let top = |seat: i32| side(seat).map(|of| of.deck[..count.min(of.deck.len())].to_vec()).unwrap_or_default();
    let (what, uids) = match string(i, "what") {
        Some("their_hand") => (format!("{whose} hand"), side(them).map(|of| of.hand.to_vec()).unwrap_or_default()),
        Some("their_set") => {
            let down = |uid: &i32| s.card(*uid).is_some_and(|c| c.controller == them && !c.face_up());
            let cards: Vec<i32> = s.on_field().into_iter().filter(down).collect();
            (format!("{whose} set cards"), cards)
        }
        Some("their_deck_top") => (format!("the top {count} of {whose} deck"), top(them)),
        Some("my_deck_top") => (format!("the top {count} of its own deck"), top(seat)),
        _ => return fail("Look at their_hand, their_set, their_deck_top or my_deck_top."),
    };
    // The reason is read by the person: it never names Ai's own hidden cards.
    let said = secrets::redact(reason, s, them, seat, &pool).text;
    let note = format!("{ai} looked at {what}: {said}");
    drop(pool);
    let seen = match d.looks(app, &note, seat, |s| {
        uids.iter().filter_map(|uid| Some((*uid, s.card(*uid)?.clone()))).collect::<Vec<_>>()
    }) {
        Ok(seen) => seen,
        Err(why) => return fail(why),
    };
    let pool = d.pool(app);
    let seen = seen.iter().map(|(uid, c)| format!("#{uid} {}", name_of(&pool, c))).collect::<Vec<_>>().join(", ");
    let seen = if seen.is_empty() { "nothing" } else { &seen };
    Ok(Answer::ok(
        format!("You see {what}: {seen}. (Written in the log: \u{201c}{note}\u{201d}.)"),
        format!("Peeked at {what}"),
    ))
}

/// `duel_setup`: a new duel dealt, Ai at its seat by its name.
fn deal(app: &mut App, i: &Object, ai: &str) -> Said {
    type Dealt = (Option<String>, String, Deck);
    let deck = |app: &App, id: Option<&str>| -> Result<Dealt, Why> {
        let b = &app.builder;
        let Some(id) = id else { return Ok((b.deck_id.clone(), b.named(), b.deck.clone())) };
        match stored(app, id).map_err(Why::Threw)? {
            Some(d) => Ok((Some(d.entry.id.clone()), d.entry.named(), d.entry.deck)),
            None => fail(format!("No deck {id}.")),
        }
    };
    let mine = deck(app, string(i, "deck_id"))?;
    if mine.2.main.is_empty() {
        return fail(format!("{} has no Main Deck to draw from.", mine.1));
    }
    let solo = tool_spec::bool(i, "solo") == Some(true);
    let theirs = if solo { None } else { Some(deck(app, string(i, "opponent_deck_id").or(mine.0.as_deref()))?) };
    let prefs = &app.settings().duel;
    let rolls = !solo && prefs.opening_roll;
    let mut names = setup::seat_names(app);
    let at = usize::try_from(prefs.ai_seat).ok().filter(|_| !solo && app.settings().ai.enabled);
    if let Some(name) = at.and_then(|at| names.get_mut(at)) {
        *name = ai.to_string();
    }
    let across = match &theirs {
        Some((id, called, deck)) => setup::seat(&names[1], deck, id.clone(), called),
        None => SeatSetup { name: names[1].clone(), ..SeatSetup::default() },
    };
    let seats = vec![setup::seat(&names[0], &mine.2, mine.0, &mine.1), across];
    let header = setup::header(seats, solo, rolls);
    duels(app, |d, app| d.deals(app, &header, true));
    app.go(PageId::Duel, None);
    let against = theirs.map_or_else(|| ", one player's table".into(), |(_, name, _)| format!(" against {name}"));
    Ok(Answer::ok(
        format!("A new duel: {}{against}. Both shuffled, five drawn. duel_state to read it.", mine.1),
        "Started a duel",
    ))
}

// ---- combos ----------------------------------------------------------------------------------------------------------

/// `duel_combo`; `plays`: asked in the duel's own conversation.
fn combo(app: &mut App, i: &Object, plays: bool) -> Reply {
    let action = string(i, "action");
    let of = duels(app, |d, app| -> Result<(i32, String, ComboBook), Why> {
        // A combo is Ai's own seat's: recording or running the person's would read and move their hidden cards.
        let mine = ai_seat(d, app);
        let seat = if full(d, app) { seat_of(d, app, i) } else { mine };
        if action == Some("run") && seat != mine && !app.settings().duel.ai_both_seats {
            return fail("You run combos for your own seat; ask the person to play theirs.");
        }
        let at = |g: &DuelGame| {
            let seat = if g.state.solo { 0 } else { seat };
            usize::try_from(seat).ok().and_then(|seat| g.header.seats.get(seat)?.deck_id.clone())
        };
        let (asked, own) = (string(i, "deck_id").map(String::from), d.game.as_ref().and_then(at));
        if plays && d.across(app) {
            // Across the table from the person, its own deck's alone: another's could be the very deck it plays against, and
            // every other id is answered alike, or the answer would tell which that is.
            if asked.is_some() && asked != own {
                return fail("At this table the combos you read and keep are your own seat's deck's: omit deck_id.");
            }
            if own.is_none() {
                return fail("Your seat plays no saved deck, so it has no combos here.");
            }
        }
        let deck = asked.or(own);
        let Some(deck) = deck.or_else(|| app.builder.deck_id.clone()) else {
            return fail("Which deck? Give deck_id \u{2014} the deck must be saved in the library.");
        };
        let book = d.combos(&deck).map_err(|why| {
            Why::Fail(if matches!(action, Some("save" | "record")) { COMBOS_HELD.into() } else { why })
        })?;
        Ok((seat, deck, book))
    });
    let (seat, deck, book) = match of {
        Ok(of) => of,
        Err(why) => return Reply::from(Err(why)),
    };
    match action {
        Some("list") => combos_listed(&book).into(),
        Some("get") => named(&book, i).map(combo_read).into(),
        Some("save") => duels(app, |d, _| save(d, &deck, &book, i)).into(),
        Some("record") => duels(app, |d, app| record(d, app, seat, (&deck, &book), i)).into(),
        Some("run") => run(app, &book, seat, i),
        _ => Answer::fail("action is list, get, save, record or run.").into(),
    }
}

fn named<'a>(book: &'a ComboBook, i: &Object) -> Result<&'a Combo, Why> {
    let id = string(i, "combo_id");
    let found = book.combos.iter().find(|c| Some(c.id.as_str()) == id);
    found.ok_or_else(|| Why::Fail(format!("No combo {}.", id.unwrap_or("null"))))
}

fn combos_listed(book: &ComboBook) -> Answer {
    let one = |c: &Combo| {
        let needs = c.needs.join(", ");
        let needs = if kotlin::is_blank(&needs) { "nothing".to_string() } else { needs };
        let notes = if kotlin::is_blank(&c.notes) { String::new() } else { format!(" \u{2014} {}", c.notes) };
        format!("- {} (id {}): needs {needs}; {} steps{notes}", c.name, c.id, c.steps.len())
    };
    let all: Vec<String> = book.combos.iter().map(one).collect();
    let said = if all.is_empty() { "No combos kept for this deck yet.".to_string() } else { all.join("\n") };
    Answer::ok(said, format!("Listed {} combos", all.len()))
}

fn combo_read(c: &Combo) -> Answer {
    let steps: Vec<String> = (1..).zip(&c.steps).map(|(n, step)| format!("{n}. {step}")).collect();
    let said = format!("{}\nNeeds: {}\nSteps:\n{}\n{}", c.name, c.needs.join(", "), steps.join("\n"), c.notes);
    Answer::ok(said, format!("Read {}", c.name))
}

/// `DuelCombos.HELD`: a combo is not kept where the others could not be read.
const COMBOS_HELD: &str = "This deck's combos are there but could not be read just now, so nothing was written and they are \
                           as they were. Try again in a moment.";

/// `book` with `c` last, one of its id gone, kept.
fn put(d: &Duels, deck: &str, book: &ComboBook, c: Combo) -> Result<(), Why> {
    let mut combos: Vec<Combo> = book.combos.iter().filter(|o| o.id != c.id).cloned().collect();
    combos.push(c);
    d.save_combos(deck, &ComboBook { combos, version: book.version }).map_err(Why::Threw)
}

fn save(d: &Duels, deck: &str, book: &ComboBook, i: &Object) -> Said {
    let steps: Vec<String> =
        tool_spec::strings(i, "steps").into_iter().filter(|step| !kotlin::is_blank(step)).collect();
    if steps.is_empty() {
        return fail("A combo needs steps.");
    }
    // `#\d+`.
    let uid = |step: &String| step.split('#').skip(1).any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    if steps.iter().any(uid) {
        return fail("Name cards in a combo's steps, not #uids: uids change with every shuffle.");
    }
    let at = now();
    let given = string(i, "combo_id");
    let name = string(i, "name").unwrap_or("Combo").to_string();
    let c = Combo {
        id: given.unwrap_or_default().to_string(),
        name: name.clone(),
        deck_id: Some(deck.to_string()),
        needs: tool_spec::strings(i, "needs"),
        steps,
        notes: string(i, "notes").unwrap_or_default().to_string(),
        created: at,
    };
    let c = if given.is_some() { c } else { free_id::combo(book, c) };
    let id = c.id.clone();
    put(d, deck, book, c)?;
    Ok(Answer::ok(format!("Kept \u{201c}{name}\u{201d} (id {id}) with the deck."), "Kept a combo"))
}

fn record(d: &Duels, app: &App, seat: i32, (deck, book): (&str, &ComboBook), i: &Object) -> Said {
    let Some(g) = &d.game else { return fail("There is no duel to record from.") };
    let end = i32::try_from(g.cursor).unwrap_or(i32::MAX);
    let floor = i32::try_from(g.floor).unwrap_or(i32::MAX);
    let from = tool_spec::int(i, "from_entry").unwrap_or(floor).clamp(0, end);
    let to = tool_spec::int(i, "to_entry").unwrap_or(end).clamp(from, end);
    let (first, last) = (usize::try_from(from).unwrap_or(0), usize::try_from(to).unwrap_or(0));
    let start = g.state_at(first)?;
    let span = g.entries[first..last].iter().filter(|e| e.seat.is_none_or(|by| by == seat));
    let span: Vec<_> = span.cloned().collect();
    let pool = d.pool(app);
    // Named only where the seat knew the card.
    let reader = Reader { catalog: &pool, seat: Some(seat), secret: g.header.seed };
    let steps = combo_recorder::steps(&start, &span, reader)?;
    if steps.is_empty() {
        return fail(format!("Nothing in entries {from}\u{2013}{to} to record."));
    }
    let needs = combo_recorder::needs(&start, seat, &span, &pool)?;
    let at = now();
    let name = string(i, "name").unwrap_or("Recorded line").to_string();
    let notes = string(i, "notes").unwrap_or_default().to_string();
    let c = Combo { id: String::new(), name, deck_id: Some(deck.to_string()), needs, steps, notes, created: at };
    let c = free_id::combo(book, c);
    let Combo { id, name, needs, steps, .. } = &c;
    let said = format!(
        "Recorded \u{201c}{name}\u{201d} (id {id}): needs {}; {} steps:\n{}",
        needs.join(", "),
        steps.len(),
        steps.join("\n")
    );
    put(d, deck, book, c)?;
    Ok(Answer::ok(said, "Recorded a combo"))
}

fn run(app: &mut App, book: &ComboBook, seat: i32, i: &Object) -> Reply {
    let ready = duels(app, |d, app| -> Result<Combo, Why> {
        let g = any(d)?;
        let c = named(book, i)?.clone();
        let missing = combos::missing(&g.state, seat, &c.needs, &d.pool(app))?;
        if !missing.is_empty() {
            let missing = missing.join(", ");
            return fail(format!("{} needs {missing} in hand, which the hand does not hold.", c.name));
        }
        Ok(c)
    });
    let c = match ready {
        Ok(c) => c,
        Err(why) => return Reply::from(Err(why)),
    };
    app.go(PageId::Duel, None);
    let settings = &app.settings().duel;
    let pace = tool_spec::int(i, "pace_ms").unwrap_or(settings.ai_pace).clamp(0, 5_000);
    let line = duels(app, |d, app| {
        let viewer = brief::viewer(d.ai_knows(app), ai_seat(d, app));
        d.line(app, &c.steps, seat, viewer)
    });
    let name = c.name;
    let told = move |text: &str| Answer::ok(format!("{name}: {text}"), format!("Ran {name}"));
    match line {
        Err(thrown) => Reply::Threw(thrown.what.to_string()),
        Ok(Err(why)) => told(&why).into(),
        Ok(Ok(line)) => play_out(app, line, pace, move |_, _, played| Ok(told(&played.text))),
    }
}

// ---- rulings, watches, records and reviews ---------------------------------------------------------------------------

fn ruling(d: &mut Duels, app: &App, i: &Object) -> Said {
    match string(i, "action") {
        Some("list") => {
            let about = |card: Option<&String>| card.map(|c| format!("{c}: ")).unwrap_or_default();
            let one = |r: &neue_core::duel::house_rulings::HouseRuling| {
                format!("- {}: {}{}", r.id, about(r.card.as_ref()), r.text)
            };
            let all = d.rulings.rulings.iter().map(one).collect::<Vec<_>>().join("\n");
            let said = if all.is_empty() { "No house rulings kept yet.".to_string() } else { all };
            Ok(Answer::ok(said, "Listed house rulings"))
        }
        Some("save") => {
            let Some(text) = trimmed(i, "text") else { return fail("Say the ruling in text.") };
            let q = trimmed(i, "card");
            let found = match (q, &d.game) {
                (Some(q), Some(g)) => {
                    let how = Search { everywhere: true, ..Search::default() };
                    let pool = d.pool(app);
                    match lookup::lookup(q, &g.state, ai_seat(d, app), &pool, &how)? {
                        Lookup::One(uid) => g.state.card(uid).map(|c| (c.code, name_of(&pool, c))),
                        _ => None,
                    }
                }
                _ => None,
            };
            let code = found.as_ref().map(|(code, _)| *code).filter(|code| *code != 0);
            let card = found.map(|(_, name)| name).or_else(|| q.map(String::from));
            // Rulings that could not be read are never written over (B430), and one refused by the disk is not kept (B438).
            let r = match d.keep_ruling(code, card, text) {
                Ok(r) => r,
                Err(why) => return fail(why),
            };
            let about = r.card.map(|c| format!("{c}: ")).unwrap_or_default();
            Ok(Answer::ok(format!("Kept house ruling {}: {about}{}", r.id, r.text), "Kept a house ruling"))
        }
        Some("delete") => {
            let Some(id) = string(i, "id") else { return fail("Which ruling? Give its id (list shows them).") };
            if !d.rulings.rulings.iter().any(|r| r.id == id) {
                return fail(d.rulings_held().map_or_else(|| format!("No house ruling {id}."), String::from));
            }
            if !d.forget_ruling(id) {
                return fail(d.last_unsaid().unwrap_or("The ruling could not be forgotten."));
            }
            Ok(Answer::ok(format!("Forgot house ruling {id}."), "Forgot a house ruling"))
        }
        _ => fail("action is list, save or delete."),
    }
}

fn watch(d: &mut Duels, app: &App, i: &Object) -> Said {
    let (turn, active, solo) = any(d).map(|g| (g.state.turn, g.state.active, g.state.solo))?;
    let listed = |d: &mut Duels| {
        let all: Vec<String> = d.live_watches().iter().map(|w| format!("- {}", duel_triggers::describe(w))).collect();
        if all.is_empty() { "No watches.".to_string() } else { all.join("\n") }
    };
    match string(i, "action") {
        Some("list") => {
            let off = "\n(The person has turned response triggers off: watches do not fire.)";
            let off = if app.settings().duel.ai_triggers { "" } else { off };
            Ok(Answer::ok(format!("{}{off}", listed(d)), "Read its watches"))
        }
        Some("clear") => {
            let n = d.unwatch(tool_spec::int(i, "id"));
            let what = if n == 1 { "a watch".to_string() } else { format!("{n} watches") };
            Ok(Answer::ok(format!("Cleared {n} watch(es).\n{}", listed(d)), format!("Cleared {what}")))
        }
        Some("set") => {
            if solo {
                return fail("One player's table: there is no opponent to watch.");
            }
            let word = |key: &str| string(i, key).unwrap_or_default().to_string();
            let asked = Watch {
                id: 0,
                on: tool_spec::strings(i, "on"),
                by: word("by"),
                card: word("card"),
                phase: word("phase"),
                at_least: tool_spec::int(i, "at_least").unwrap_or(0),
                note: word("note"),
                once: tool_spec::bool(i, "once").unwrap_or(false),
                until: word("until"),
                turn,
                own: active == ai_seat(d, app),
            };
            let w = duel_triggers::make(&asked).map_err(Why::Fail)?;
            if d.watches() >= 12 {
                return fail(format!("You have 12 watches; clear some first.\n{}", listed(d)));
            }
            let kept = d.leave_watch(w);
            let said = format!("Watching: {}\n\nAll your watches:\n{}", duel_triggers::describe(&kept), listed(d));
            Ok(Answer::ok(said, "Set a watch"))
        }
        _ => fail("action is set, clear or list."),
    }
}

fn review(d: &mut Duels, app: &App, i: &Object) -> Said {
    d.load_reviews();
    d.load_replays();
    let name = |id: &str| {
        let found = d.library.replays.iter().find(|r| r.id == id);
        found.map_or_else(|| id.to_string(), |r| r.name.clone())
    };
    let books = &d.reviews.books;
    let Some(id) = trimmed(i, "replay") else {
        let said = review_words::list(books, &d.months(app), &name);
        return Ok(Answer::ok(said, format!("Read {} replay reviews", books.len())));
    };
    let Some(b) = d.review_of(id) else {
        return fail(format!("No review of '{id}' is kept. duel_review with no replay lists the reviewed ones."));
    };
    // What the person did in a duel Ai still plays, their Set cards by name too, is theirs until it ends.
    // Asked of the review itself first: it outlives a replay that was deleted; one from before it named its duel, of the replay.
    let of = d.library.replays.iter().find(|r| r.id == id).map(|r| r.duel.as_str());
    if [Some(b.duel.as_str()), of].into_iter().flatten().any(|of| plays_on(d.game.as_ref(), app, of)) {
        return fail(
            "This replay is of the duel in play, where Ai holds a seat: its review is the person's to read, not Ai's, until \
             the duel ends.",
        );
    }
    let all = tool_spec::bool(i, "all") == Some(true);
    Ok(Answer::ok(review_words::replay(b, &name(id), all), format!("Read the review of {}", name(id))))
}

/// `aiPlaysOn(duel)`: whether `duel` is the duel in play, `live`, still going, with Ai at one of its seats: what is kept of it
/// could name the person's hidden cards. Kotlin knows of the seat once the duel's page has been drawn too; here it is what the
/// settings say, and what the duel's own record does: turned off in the middle, Ai held it all the same.
pub(super) fn plays_on(live: Option<&DuelGame>, app: &App, duel: &str) -> bool {
    live.is_some_and(|g| {
        let settings = app.settings();
        let held = || g.entries.iter().any(|e| e.by.as_ref().is_some_and(|by| by.ai_seat.is_some()));
        let seated = settings.ai.enabled && !g.state.solo && (settings.duel.ai_plays || held());
        let going = g.state.conceded.is_none() && g.state.seats.iter().all(|seat| seat.lp > 0);
        seated && going && g.header.id == duel
    })
}

fn records(app: &App, i: &Object, ai: &str) -> Said {
    // `DuelRecords.read`: the newest first.
    let mut all = super::predict::results(app);
    all.sort_by_key(|r| std::cmp::Reverse(r.ended));
    let person = trimmed(i, "person");
    if let Some(person) = person {
        all.retain(|r| r.seats.iter().any(|s| kotlin::equals_ignore_case(kotlin::trim(&s.name), person)));
    }
    let all: Vec<DuelResult> = all.into_iter().map(told).collect();
    // Found by the name as it is kept, and said as it is told.
    let person = person.map(|p| if all.iter().any(typed) { one_line::quoted(p, NAMED) } else { p.to_string() });
    let all: Vec<DuelResult> = all.into_iter().map(|r| same_name(r, person.as_deref())).collect();
    let what_ifs = tool_spec::bool(i, "what_ifs") == Some(true);
    match string(i, "action").unwrap_or("summary") {
        "list" => {
            let count = usize::try_from(tool_spec::int(i, "count").unwrap_or(20).clamp(1, 200)).unwrap_or(20);
            let rows: Vec<String> =
                all.iter().filter(|r| what_ifs || !r.what_if).take(count).map(|r| line_of(app, r, ai)).collect();
            let said = if rows.is_empty() { "No finished duels kept yet.".to_string() } else { rows.join("\n") };
            Ok(Answer::ok(said, format!("Read {} duel records", rows.len())))
        }
        "summary" => {
            Ok(Answer::ok(duel_scores::summary(&all, person.as_deref(), ai, what_ifs), "Read the duel records"))
        }
        _ => fail("action is summary or list."),
    }
}

/// The longest name of a player or a deck that is said of a record, in characters.
const NAMED: usize = 60;

/// Whether its names were typed on another device: in the Lounge, or at a table of two.
fn typed(r: &DuelResult) -> bool {
    r.net || r.kind.as_deref() == Some(LOUNGE)
}

/// A record as it is told: names that came from another device in quotation marks, on one line.
fn told(mut r: DuelResult) -> DuelResult {
    if typed(&r) {
        for name in r.seats.iter_mut().flat_map(|s| [&mut s.name, &mut s.deck_name]).filter(|n| !kotlin::is_blank(n)) {
            *name = one_line::quoted(name, NAMED);
        }
    }
    r
}

/// Each duel of `person`'s under the one name they are told by.
fn same_name(mut r: DuelResult, person: Option<&str>) -> DuelResult {
    for s in &mut r.seats {
        let plain = one_line::quoted(&s.name, NAMED);
        if let Some(person) = person.filter(|p| kotlin::equals_ignore_case(p, &plain)) {
            s.name = person.to_string();
        }
    }
    r
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `recordLine(r)`: when, who against whom with which decks, who went first and how, who won and how, and the setting.
fn line_of(app: &App, r: &DuelResult, ai: &str) -> String {
    let at = |k: i32| usize::try_from(k).ok().and_then(|k| r.seats.get(k));
    let player = |k: i32| format!("Player {}", k.wrapping_add(1));
    let seat = |k: i32| {
        at(k).map_or_else(
            || player(k),
            |s| {
                let name = if kotlin::is_blank(&s.name) { player(k) } else { s.name.clone() };
                let deck = if kotlin::is_blank(&s.deck_name) {
                    String::new()
                } else {
                    format!(", {}", one_line::joined(&s.deck_name))
                };
                format!("{name} ({}{deck})", s.player)
            },
        )
    };
    let called = |k: i32| at(k).map_or_else(|| player(k), |s| s.name.clone());
    let (year, month, day) = civil((r.ended + (app.zone)(r.ended)).div_euclid(86_400_000));
    let month = usize::try_from(month - 1).ok().and_then(|m| MONTHS.get(m)).copied().unwrap_or_default();
    let mut first = format!("{} first", called(r.first));
    if r.first_by == ROLL {
        let thrown = |of: &Vec<i32>| of.iter().map(ToString::to_string).collect::<Vec<_>>().join("\u{2013}");
        let rolls = r.rolls.iter().map(thrown).collect::<Vec<_>>().join(", ");
        let by = r.chosen_by.as_ref().map(|by| format!(", chosen by the {by}")).unwrap_or_default();
        first += &format!(" (the dice: {rolls}{by})");
    }
    let won = match r.winner {
        Some(k) => format!("{} won by {}", called(k), if r.how == CONCEDE { "concession" } else { "life points" }),
        None if r.how == LIMIT => "a draw by limit".to_string(),
        None => "a draw".to_string(),
    };
    let at_it = r.ai.as_ref().map(|a| {
        let moved = if a.clean() { "" } else { ", a seat moved by the other side" };
        format!("; {ai} at seat {}, knowledge {}, {} peeks{moved}", a.seat, a.knows, a.peeks)
    });
    let whose = if r.net {
        "; networked".to_string()
    } else {
        r.eyes.as_ref().map(|eyes| format!("; the person's eyes: {eyes}")).unwrap_or_default()
    };
    let kind = match r.kind.as_deref() {
        None => String::new(),
        Some(AI_VS_AI) => {
            let engines = r.seats.iter().map(|s| s.engine().to_string()).collect::<Vec<_>>().join(" v ");
            let seed = r.seed.map_or_else(|| "null".to_string(), |seed| seed.to_string());
            let said = r.said.as_ref().map(|said| format!(" \u{b7} {said}")).unwrap_or_default();
            format!(" \u{b7} Ai vs Ai: {engines}, seed {seed}{said}")
        }
        Some(LOUNGE) => " \u{b7} in the Lounge".to_string(),
        Some(kind) => format!(" \u{b7} a {kind} table of an unreleased build, counted nowhere"),
    };
    format!(
        "{} \u{b7} {day} {month} {year} \u{b7} {} v {} \u{b7} {first} \u{b7} {won} in turn {}{}{whose}{}{kind}",
        r.id,
        seat(0),
        seat(1),
        r.turns,
        at_it.unwrap_or_default(),
        if r.what_if { " \u{b7} a what-if" } else { "" }
    )
}
