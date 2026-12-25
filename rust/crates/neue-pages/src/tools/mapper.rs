//! Gameplay Mapper, Ai's hands (`AiMapper.kt`): a deck's library and starter table read, a run on the page's own holder, its
//! presets, two versions compared, a card measured without it, stress tests, the ratios searched and the person's puzzles
//! solved. A run is the page's: it is seen there, one at a time, and goes on when whoever asked for it is let go of.

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::{mapper_tools, tool_spec};
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::goldfish::words::{count, pct};
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::board_query::{self, BoardPreset, pareto};
use neue_core::duel::mapper::board_read::MORE_IS_BETTER;
use neue_core::duel::mapper::compare::ablation::{self, Copies};
use neue_core::duel::mapper::compare::paired::HandAnswer;
use neue_core::duel::mapper::compare::ratio_search::{self, Swap};
use neue_core::duel::mapper::compare::version_compare::{self, DeckChange, MapCache};
use neue_core::duel::mapper::compare::{compare_words, paired};
use neue_core::duel::mapper::map_deal::MapDeal;
use neue_core::duel::mapper::map_search;
use neue_core::duel::mapper::map_work::{MapEnd, MapPlan};
use neue_core::duel::mapper::mapper_files::MapperPresets;
use neue_core::duel::mapper::puzzle::{map_puzzle, puzzle_solve};
use neue_core::duel::mapper::stress::stress_run;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet};
use neue_core::duel::mapper::{mapper, mapper_report, mapper_words};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;

use super::learn::away;
use super::{Answer, Desk, Group, Reply};
use crate::effects::{self, Effects, Recipe};
use crate::library::now;
use crate::mapper::puzzles::Puzzles;
use crate::mapper::runs::{Ask, COMPARE_HANDS, RUN_BUDGET, Running, Sizes, WITHOUT_HANDS, crew};
use crate::mapper::{Mappers, Side};
use crate::pages::duel::duels::Duels;
use crate::pages::mapper::ratios::field_hold;
use crate::shell::App;

/// The Mapper's tools.
pub(super) struct MapperTools;

/// Hands Ai deals when it does not say: a run it starts is seen through in a minute or two.
const AI_HANDS: i32 = 100;
const AI_MOST: i32 = 2_000;
/// Boards listed for one hand.
const ONE_HAND_BOARDS: usize = 8;
/// Changed hands listed in a comparison's answer.
const CHANGED_SHOWN: usize = 12;
/// Boards a stress test Ai starts tests, in the library's order.
const AI_BOARDS: i32 = 30;

/// What a run's answer is once another deck was opened before it ended.
const ELSEWHERE: &str = "Another deck was opened while it ran: what it kept is with the deck it was of. Open that deck and \
                         read it with mapper_library.";

const UNREAD: &str = "The deck's boards could not be read.";

/// What comes of a call: a reply, or why it is refused.
type Go = Result<Reply, String>;

impl Group for MapperTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let app = &mut *desk.app;
        Some(go(match name {
            "mapper_library" => library(app, i),
            "mapper_starters" => starters(app, i),
            "mapper_map" => map(app, i),
            "mapper_preset" => preset(app, i),
            "deck_compare" => compare(app, i),
            "mapper_ablate" => ablate(app, i),
            "mapper_stress" => stress(app, i),
            "deck_ratios" => ratios(app, i),
            "mapper_solve" => Ok(solve(app, i)),
            _ => return None,
        }))
    }
}

fn go(came: Go) -> Reply {
    came.unwrap_or_else(|why| Answer::fail(why).into())
}

#[allow(clippy::unnecessary_wraps)]
fn ok(content: impl Into<String>, did: impl Into<String>) -> Go {
    Ok(Answer::ok(content, did).into())
}

// ---- what every one of them asks -------------------------------------------------------------------------------------

/// `nameOf`: a card by its name, or its number.
fn names(pool: &Arc<CardIndex>) -> impl Fn(i32) -> String + 'static {
    let pool = pool.clone();
    move |code| pool.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |card| card.name.clone())
}

pub(super) fn card(app: &App, word: &str) -> Option<i32> {
    match card_words::resolve(word, &app.builder.cards) {
        Resolved::Found { card, .. } => Some(card.id.0),
        Resolved::Unknown { .. } => None,
    }
}

fn known(app: &App, word: &str) -> Result<i32, String> {
    card(app, word).ok_or_else(|| format!("No card \u{201c}{word}\u{201d}."))
}

fn side(first: bool) -> &'static str {
    if first { "going first" } else { "going second" }
}

fn first(i: &Object) -> bool {
    tool_spec::bool(i, "second") != Some(true)
}

fn seed(i: &Object) -> Option<i64> {
    tool_spec::int(i, "seed").map(i64::from)
}

fn listed(words: impl Iterator<Item = String>) -> String {
    words.collect::<Vec<_>>().join(", ")
}

/// `idOf`: a deck by its id, the builder's for "open" or none; none when that one is not saved.
pub(super) fn id_of(app: &App, i: &Object) -> Option<String> {
    let asked = tool_spec::string(i, "deck_id").filter(|id| !kotlin::equals_ignore_case(id, "open"));
    asked.map(String::from).or_else(|| app.builder.deck_id.clone())
}

fn open_deck(app: &App, else_: &str) -> Result<String, String> {
    app.builder.deck_id.clone().ok_or_else(|| else_.to_string())
}

fn mappers<R>(app: &mut App, does: impl FnOnce(&mut Mappers, &mut App) -> R) -> R {
    app.with(does)
}

fn said(app: &mut App) -> Option<String> {
    mappers(app, |m, _| m.said.clone())
}

/// `prepared(id)`: `then`, once the deck's files are read and the written effects with them.
fn prepared(app: &mut App, id: String, then: impl FnOnce(&mut App) -> Go + 'static) -> Reply {
    app.with(|_: &mut Effects, _| ());
    mappers(app, |m, app| m.open(app, Some(&id)));
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app| {
        let effects = app.held::<Effects>().is_some_and(|e| e.loaded || e.problem.is_some());
        let (ours, reading) = mappers(app, |m, _| ((m.deck_id() == Some(&*id)).then(|| m.loaded()), m.is_reading()));
        match ours {
            Some(true) if effects => Poll::Ready(go(then.take().map_or(Err(UNREAD.into()), |then| then(app)))),
            Some(true) => Poll::Pending,
            Some(false) if reading => Poll::Pending,
            _ => Poll::Ready(Answer::fail(UNREAD).into()),
        }
    }))
}

/// `job.join()`: `then`, once the run `begun` has said its last word; none begun is refused in the holder's words.
fn ran(app: &mut App, begun: Option<Running>, not: &str, then: impl FnOnce(&mut App) -> Go + 'static) -> Go {
    let Some(run) = begun else { return Err(said(app).unwrap_or_else(|| not.to_string())) };
    let mut then = Some(then);
    Ok(Reply::Waits(Box::new(move |app| {
        if mappers(app, |m, _| m.still(&run)) {
            return Poll::Pending;
        }
        Poll::Ready(go(then.take().map_or(Err(UNREAD.into()), |then| then(app))))
    })))
}

/// The builder's deck as it is dealt, and the kit it is dealt with.
fn deck_and_kit(app: &mut App) -> (GoldfishDeck, Rc<GoldfishKit>) {
    let kit = app.with(|e: &mut Effects, app| e.kit(app));
    (effects::goldfish_deck(app), kit)
}

fn recipe(app: &mut App) -> Recipe {
    app.with(|e: &mut Effects, app| e.recipe(app))
}

/// `files(id)`: `then` with a deck's sides, second and first, and its presets: the page's when it is the deck read there, else
/// from the disk.
fn files(app: &mut App, id: &str, then: impl FnOnce(&mut App, [Side; 2], &MapperPresets) -> Go + 'static) -> Go {
    let here = mappers(app, |m, _| {
        let ours = m.deck_id() == Some(id) && m.loaded();
        ours.then(|| ([m.side_going(false).clone(), m.side_going(true).clone()], m.presets().clone()))
    });
    if let Some((sides, presets)) = here {
        return then(app, sides, &presets);
    }
    let read = mappers(app, |m, _| m.reader(id));
    Ok(away(app, "the Mapper's files", move |_| read(), move |app, (sides, presets)| go(then(app, sides, &presets))))
}

fn of([second, first]: [Side; 2], going_first: bool) -> Side {
    if going_first { first } else { second }
}

/// Each problem of a query on a line of its own.
fn lines(problems: &[String]) -> String {
    problems.iter().flat_map(|p| ["\n", p]).collect()
}

// ---- reading ---------------------------------------------------------------------------------------------------------

fn library(app: &mut App, i: &Object) -> Go {
    let id = id_of(app, i).ok_or("Save the deck first: its boards are kept with it.")?;
    let i = i.clone();
    files(app, &id, move |app, sides, presets| {
        let (first, name) = (first(&i), names(&app.builder.cards));
        let Side { library: lib, run, unreadable, .. } = of(sides, first);
        if !unreadable.is_empty() {
            return Err(format!("{} could not be read by this version.", unreadable.join(", ")));
        }
        if let Some(key) = tool_spec::string(&i, "board") {
            let whole = lib.boards.iter().find(|b| b.key == key);
            let board = whole.or_else(|| lib.boards.iter().find(|b| b.key.starts_with(key)));
            let board = board.ok_or_else(|| format!("No board {key} in the library {}.", side(first)))?;
            let run = run.as_ref().filter(|r| r.deck == lib.deck);
            return ok(mapper_report::board(board, run, &name), "Read a board of the library");
        }
        let named = match tool_spec::string(&i, "preset") {
            None => BoardPreset::default(),
            Some(asked) => {
                let all = presets.all();
                let is = |p: &&BoardPreset| kotlin::equals_ignore_case(&p.name, asked) || p.id == asked;
                all.iter().find(is).cloned().ok_or_else(|| {
                    format!("No preset \u{201c}{asked}\u{201d}: {}.", listed(all.iter().map(|p| p.name.clone())))
                })?
            }
        };
        let (query, problems) = mapper_tools::query(&i, &named, |word| card(app, word));
        let limit = usize::try_from(tool_spec::int(&i, "limit").unwrap_or(8).clamp(1, 40)).unwrap_or(8);
        let text = mapper_report::library(&lib, run.as_ref(), &query, limit, &name) + &lines(&problems);
        ok(text, format!("Read the board library {}", side(first)))
    })
}

fn starters(app: &mut App, i: &Object) -> Go {
    let id = id_of(app, i).ok_or("Save the deck first: its boards are kept with it.")?;
    let only = tool_spec::string(i, "card").map(|word| known(app, word)).transpose()?;
    let first = first(i);
    let shown = move |app: &mut App, ran: bool| {
        let id = id;
        let read = move |app: &mut App, sides: [Side; 2], _: &MapperPresets| {
            let Side { library, starters, .. } = of(sides, first);
            let Some(t) = starters else {
                return ok(
                    format!("No starter table {} yet: map it with run: true.", side(first)),
                    "Read the starter table",
                );
            };
            let told = if ran { said(app).map(|s| format!("{s}\n")).unwrap_or_default() } else { String::new() };
            let name = names(&app.builder.cards);
            let table = mapper_report::starters(&t.rows, t.first, t.stopped, &library, only, &name);
            ok(told + &table, format!("Read the starter table {}", side(first)))
        };
        files(app, &id, read)
    };
    if tool_spec::bool(i, "run") != Some(true) {
        return shown(app, false);
    }
    if id_of(app, i) != app.builder.deck_id {
        return Err("A run maps the builder's deck: open_deck it first.".into());
    }
    let pairs = tool_spec::bool(i, "pairs") != Some(false);
    let open = open_deck(app, UNREAD)?;
    Ok(prepared(app, open, move |app| {
        let (deck, _) = deck_and_kit(app);
        let begun = mappers(app, |m, app| {
            let sizes = Sizes { pairs, ..Sizes::default() };
            m.asked_as((first, None), sizes, |m| m.start_starters(app, &deck, first))
        });
        ran(app, begun, "The starter table could not start.", move |app| shown(app, true))
    }))
}

// ---- mapping ---------------------------------------------------------------------------------------------------------

fn map(app: &mut App, i: &Object) -> Go {
    let id = open_deck(app, "Save the deck first: its boards are kept with it.")?;
    if tool_spec::string(i, "deck_id").is_some_and(|d| !kotlin::equals_ignore_case(d, "open") && d != id) {
        return Err("A run maps the builder's deck: open_deck it first.".into());
    }
    let (first, seed) = (first(i), seed(i).unwrap_or(1));
    let words = tool_spec::strings(i, "cards");
    let hands = tool_spec::int(i, "hands").unwrap_or(AI_HANDS).clamp(1, AI_MOST);
    Ok(prepared(app, id.clone(), move |app| {
        if !words.is_empty() {
            return one_hand(app, &words, first, seed);
        }
        let (deck, _) = deck_and_kit(app);
        let was = mappers(app, |m, _| m.side_going(first).run.clone());
        let begun = mappers(app, |m, app| {
            m.asked_as((first, Some(seed)), Sizes::default(), |m| m.start_hands(app, &deck, hands, first))
        });
        ran(app, begun, "The run could not start.", move |app| {
            // Its deck's own, whichever is open by now; and one that kept nothing leaves the run before it, which is not its answer.
            files(app, &id, move |app, sides, _| {
                let Some(run) = of(sides, first).run.filter(|run| Some(run) != was.as_ref()) else {
                    return Err(said(app).unwrap_or_else(|| "The run kept nothing.".into()));
                };
                // What was mapped and could not be kept is said to be so.
                let failed = said(app).filter(|s| s.starts_with("The run failed")).map(|s| format!("\n{s}"));
                ok(
                    mapper_report::run(&run) + &failed.unwrap_or_default() + "\nRead the library with mapper_library.",
                    format!("Mapped {} dealt hands", count(run.hands)),
                )
            })
        })
    }))
}

/// One hand named, mapped off the window's thread and kept nowhere.
fn one_hand(app: &mut App, words: &[String], first: bool, seed: i64) -> Go {
    let (deck, kit) = deck_and_kit(app);
    let cards = words.iter().map(|w| known(app, w).map(|c| kit.canonical(c))).collect::<Result<Vec<_>, _>>()?;
    let (recipe, name) = (recipe(app), app.builder.cards.clone());
    let mapped = move |stop: &crate::work::Asked| {
        let (kit, name, stop) = (recipe.kit(), names(&name), stop.clone());
        let part = |inert: bool| {
            let mut of: Vec<i32> = cards.iter().copied().filter(|c| kit.inert(*c) == inert).collect();
            of.sort_unstable();
            of
        };
        let (engine, fodder) = (part(false), part(true));
        let idle = engine.is_empty();
        let deal = MapDeal { hand: engine, first, seed, fodder };
        let canonical = |of: &[i32]| of.iter().map(|c| kit.canonical(*c)).collect::<Vec<_>>();
        let (main, extra) = (canonical(&deck.main), canonical(&deck.extra));
        let plan = MapPlan::new(main, extra, &kit, RUN_BUDGET, map_search::DEFAULT_DEPTH, map_search::none());
        let done = plan.map(&deal, Rc::new(move || stop.stopped()));
        let fronts = BoardLibrary::default().admits(&done.ends, false);
        let mut best: Vec<&MapEnd> = fronts.iter().collect();
        best.sort_by_key(|e| std::cmp::Reverse((e.traits.interruptions, e.traits.negates, e.traits.hand)));
        best.truncate(ONE_HAND_BOARDS);
        let hand = cards.iter().map(|c| name(*c)).collect::<Vec<_>>().join(" + ");
        let few = |n: usize| count(i32::try_from(n).unwrap_or(i32::MAX));
        let mut out = format!(
            "The hand {hand} {}: {} end boards, {} fields",
            side(first),
            few(done.ends.len()),
            few(fronts.len())
        );
        if !done.complete {
            out += " (not searched to the end: there may be more)";
        }
        let _ = write!(out, ", {} engine moves.", count(done.moves));
        let points: Vec<Vec<f64>> =
            best.iter().map(|e| MORE_IS_BETTER.iter().map(|t| e.traits.get(t).unwrap_or(0.0)).collect()).collect();
        let front = pareto::front(&points);
        for (n, e) in best.iter().enumerate() {
            let on = if front.contains(&n) { " (front)" } else { "" };
            let _ = write!(
                out,
                "\n{}. {}{on}\n   {}\n   {}",
                n + 1,
                mapper_words::traits(&e.traits, None),
                mapper_words::cards(&e.cards, &name),
                mapper_words::line(&e.line, &name)
            );
        }
        if fronts.len() > best.len() {
            let _ = write!(out, "\n\u{2026} {} more fields.", fronts.len() - best.len());
        }
        if idle {
            out += "\nNo card of this hand has a written effect the mapper trusts: it plays nothing.";
        }
        out
    };
    Ok(away(app, "one hand mapped", mapped, |_, text| Answer::ok(text, "Mapped one hand").into()))
}

fn preset(app: &mut App, i: &Object) -> Go {
    let id = open_deck(app, "Save the deck first: presets are kept with it.")?;
    let i = i.clone();
    Ok(prepared(app, id, move |app| {
        let kept = mappers(app, |m, _| m.presets().presets.clone());
        let is = |p: &&BoardPreset, name: &str| kotlin::equals_ignore_case(&p.name, name);
        let refused = |app: &mut App| Err(said(app).unwrap_or_else(|| "It could not be kept.".into()));
        if let Some(name) = tool_spec::string(&i, "remove") {
            let p = kept.iter().find(|p| is(p, name) || p.id == name);
            let p = p.ok_or_else(|| format!("No preset \u{201c}{name}\u{201d}."))?;
            if p.by != board_query::AI {
                return Err(format!("\u{201c}{}\u{201d} is the person's preset: only they delete it.", p.name));
            }
            if !mappers(app, |m, _| m.delete_preset(&p.id)) {
                return refused(app);
            }
            return ok(format!("Deleted your preset \u{201c}{}\u{201d}.", p.name), "Deleted a mapper preset");
        }
        let name = tool_spec::string(&i, "name").ok_or("Give the preset a name.")?;
        let same = kept.iter().find(|p| is(p, name));
        if let Some(theirs) = same.filter(|p| p.by != board_query::AI) {
            return Err(format!("\u{201c}{}\u{201d} is the person's preset: name yours differently.", theirs.name));
        }
        let (query, problems) = mapper_tools::query(&i, &BoardPreset::default(), |word| card(app, word));
        let p = BoardPreset {
            id: same.map(|p| p.id.clone()).unwrap_or_default(),
            name: name.to_string(),
            why: tool_spec::string(&i, "why").unwrap_or_default().to_string(),
            ..query
        };
        if !mappers(app, |m, _| m.put_ai_preset(p.clone())) {
            return refused(app);
        }
        let query = mapper_report::query(&p, &names(&app.builder.cards));
        ok(
            format!("Kept \u{201c}{name}\u{201d} as your preset and put it on page 10: {query}.{}", lines(&problems)),
            format!("Kept a mapper preset: {name}"),
        )
    }))
}

// ---- two versions ----------------------------------------------------------------------------------------------------

/// `askOf(i)`: a board that passes the filters given, else at least so many interruptions.
fn ask_of(app: &App, i: &Object) -> (Ask, Vec<String>) {
    let (query, problems) = mapper_tools::query(i, &BoardPreset::default(), |word| card(app, word));
    if query.filters.is_empty() {
        return (Ask::Interruptions(tool_spec::int(i, "interruptions").unwrap_or(1).clamp(1, 5)), problems);
    }
    let name = format!("a board passing {}", mapper_report::query(&query, &names(&app.builder.cards)));
    (Ask::Preset(BoardPreset { name, ..query }), problems)
}

/// The version a comparison is made with, and its words.
fn variant(app: &App, i: &Object, a: &GoldfishDeck, kit: &GoldfishKit) -> Result<(GoldfishDeck, String), String> {
    if let Some(id) = tool_spec::string(i, "variant_deck_id") {
        let s = super::decks::stored(app, id)?.ok_or_else(|| format!("No saved deck {id}."))?;
        let (d, codes) = (&s.entry.deck, |of: &[CardId]| of.iter().map(|c| c.0).collect::<Vec<_>>());
        let deck = GoldfishDeck {
            id: Some(s.entry.id.clone()),
            fingerprint: super::decks::print(&app.builder.cards, d),
            name: s.entry.name.clone(),
            ..GoldfishDeck::new(codes(&d.main), codes(&d.extra))
        };
        return Ok((deck, format!("against {}", s.entry.name)));
    }
    let named = |o: &Object, key: &str| {
        tool_spec::string(o, key).map(|word| known(app, word).map(|c| kit.canonical(c))).transpose()
    };
    let mut changes = Vec::new();
    for o in tool_spec::objects(i, "changes") {
        let (out, into) = (named(o, "out")?, named(o, "into")?);
        if out.is_none() && into.is_none() {
            return Err("Each change names out, into or both.".into());
        }
        changes.push(DeckChange::new(out, into, tool_spec::int(o, "copies").unwrap_or(1).clamp(1, 3))?);
    }
    if changes.is_empty() {
        return Err("Give the change (changes) or another deck (variant_deck_id).".into());
    }
    let extra = |c: i32| app.builder.cards.by_id(CardId(c)).is_some_and(Card::is_extra_deck);
    let deck = version_compare::apply(a, &changes, &extra).ok_or("The deck does not hold that many copies to cut.")?;
    let name = names(&app.builder.cards);
    let each = |c: &DeckChange| {
        let cut = c.out.map(|code| format!("cut {} {}", c.copies, name(code)));
        let add = c.into.map(|code| format!("add {} {}", c.copies, name(code)));
        listed(cut.into_iter().chain(add))
    };
    Ok((deck, changes.iter().map(each).collect::<Vec<_>>().join("; ")))
}

fn reached(a: HandAnswer) -> &'static str {
    match a {
        HandAnswer::Yes => "yes",
        HandAnswer::No => "no",
        HandAnswer::Undecided => "undecided",
    }
}

fn compare(app: &mut App, i: &Object) -> Go {
    let id = open_deck(app, "Save the deck first: a comparison is made on the builder's deck.")?;
    let i = i.clone();
    Ok(prepared(app, id, move |app| {
        let (first, seed) = (first(&i), seed(&i).unwrap_or(1));
        let most = tool_spec::int(&i, "hands").unwrap_or(COMPARE_HANDS).clamp(100, 4_000);
        let (a, kit) = deck_and_kit(app);
        let (ask, problems) = ask_of(app, &i);
        let (b, label) = variant(app, &i, &a, &kit)?;
        let name = names(&app.builder.cards);
        let begun = mappers(app, |m, app| {
            let sizes = Sizes { compared: most, ..Sizes::default() };
            m.asked_as((first, Some(seed)), sizes, |m| m.start_compare(app, &a, &b, &label, &ask))
        });
        if begun.is_none() {
            let busy = mappers(app, |m, _| m.busy());
            let guard = mappers(app, |m, _| m.compared()?.result.as_ref()?.guard.clone());
            if let Some(refused) = guard.filter(|g| !busy && !g.ok()) {
                return Err(compare_words::refused(&refused, &name));
            }
        } else {
            mappers(app, |m, _| m.comparing = true);
        }
        ran(app, begun, "The comparison could not start.", move |app| {
            let Some(r) = mappers(app, |m, _| m.compared()?.result.clone()) else {
                return Err(said(app).unwrap_or_else(|| "The comparison kept nothing.".into()));
            };
            let mut out = format!("Compared {}, seed {seed}: {label}.\n", side(first));
            for line in compare_words::all(&r, &ask.name(), "the change", &name) {
                out += &line;
                out.push('\n');
            }
            if !r.changed.is_empty() {
                out += "Hands that changed (k: as it is \u{2192} with the change):\n";
                for ch in r.changed.iter().take(CHANGED_SHOWN) {
                    let hand = listed(ch.hand_b.iter().map(|c| name(*c)));
                    let _ = writeln!(out, "  {}: {} \u{2192} {} \u{b7} {hand}", ch.k + 1, reached(ch.a), reached(ch.b));
                }
                if r.changed.len() > CHANGED_SHOWN {
                    let _ = writeln!(out, "  \u{2026} {} more, on page 10.", r.changed.len() - CHANGED_SHOWN);
                }
            }
            let _ = write!(out, "Scripts library {}.", mapper::scripts(&a, &kit));
            ok(out + &lines(&problems), format!("Compared: {} points", paired::points(r.paired.difference())))
        })
    }))
}

fn less(copies: Copies) -> &'static str {
    if copies == Copies::All { "cut whole" } else { "less one copy" }
}

fn ablate(app: &mut App, i: &Object) -> Go {
    let id = open_deck(app, "Save the deck first.")?;
    let i = i.clone();
    Ok(prepared(app, id, move |app| {
        let first = first(&i);
        let (deck, kit) = deck_and_kit(app);
        let copies = if tool_spec::string(&i, "copies") == Some("all") { Copies::All } else { Copies::One };
        let hands = tool_spec::int(&i, "hands").unwrap_or(WITHOUT_HANDS).clamp(50, 2_000);
        let (ask, _) = ask_of(app, &i);
        let word = match super::must(&i, "card") {
            Ok(word) => kotlin::trim(word),
            Err(thrown) => return Ok(Reply::Threw(thrown)),
        };
        if kotlin::equals_ignore_case(word, "engine") {
            return each_card(app, &deck, &kit, ask, (first, copies, hands));
        }
        let code = kit.canonical(known(app, word)?);
        // The page's maps are its runs' alone, one at a time: a card measured here maps into a cache of its own.
        if let Some(run) = mappers(app, |m, _| m.running().cloned()) {
            return Err(format!("{} already: wait for it, or ask the person to stop it.", run.kind.words()));
        }
        let (recipe, pool, seed) = (recipe(app), app.builder.cards.clone(), seed(&i).unwrap_or(1));
        let measured = move |stop: &crate::work::Asked| {
            let (kit, name, crew, stop) = (recipe.kit(), names(&pool), crew(&recipe), stop.clone());
            let stop: Rc<dyn Fn() -> bool> = Rc::new(move || stop.stopped());
            let set = ablation::Settings { first, seed, hands, budget: RUN_BUDGET, stop, crew };
            let row = ablation::run(&deck, code, copies, &ask.read(), &kit, &mut MapCache::default(), &set);
            let row = row.ok_or_else(|| format!("{} is not in the deck.", name(code)))?;
            let c = &row.comparison;
            if let Some(refused) = c.guard.as_ref().filter(|g| !g.ok()) {
                return Err(compare_words::refused(refused, &name));
            }
            let p = &c.paired;
            let mut out = format!(
                "{} {} (a blank in its place), {}, {} hands dealt both ways; asked {}:\nWith it {}, without it {}: {} \
                 points (95 %: {}).\n{} hands lose it without the card.",
                name(code),
                less(copies),
                side(first),
                count(p.hands()),
                ask.name(),
                pct(p.a()),
                pct(p.b()),
                paired::points(p.difference()),
                compare_words::interval(p.interval()),
                row.bricks().len()
            );
            let lost = c.kinds_lost();
            if !lost.is_empty() {
                let each: Vec<String> = lost.iter().take(4).map(|t| mapper_words::traits(t, None)).collect();
                let _ = write!(out, " Kinds of board no hand reaches without it: {}.", each.join("; "));
            }
            let _ = write!(out, "\nScripts library {}.", mapper::scripts(&deck, &kit));
            Ok((out, format!("Without {}: {} points", name(code), paired::points(p.difference()))))
        };
        Ok(away(app, "a card measured without it", measured, |_, came: Result<(String, String), String>| {
            came.map_or_else(Answer::fail, |(out, did)| Answer::ok(out, did)).into()
        }))
    }))
}

/// Every engine card measured without it, on the page.
fn each_card(
    app: &mut App,
    deck: &GoldfishDeck,
    kit: &GoldfishKit,
    ask: Ask,
    (first, copies, hands): (bool, Copies, i32),
) -> Go {
    let scripts = mapper::scripts(deck, kit);
    let begun = mappers(app, |m, app| {
        let sizes = Sizes { without: hands, copies, ..Sizes::default() };
        m.asked_as((first, None), sizes, |m| m.start_without(app, deck, &ask))
    });
    ran(app, begun, "It could not start.", move |app| {
        let mut rows = mappers(app, |m, _| m.without().map(|w| w.rows.clone()).unwrap_or_default());
        if rows.is_empty() {
            return Err(said(app).unwrap_or_else(|| "Nothing was measured.".into()));
        }
        rows.sort_by(|a, b| b.worth().total_cmp(&a.worth()));
        let name = names(&app.builder.cards);
        let mut out = format!(
            "Each engine card {}, {}, on {} hands each; asked {}:\n",
            less(copies),
            side(first),
            count(hands),
            ask.name()
        );
        for r in &rows {
            let p = &r.comparison.paired;
            let _ = writeln!(
                out,
                "  {}: {} points without it (95 %: {}), {} hands lose it",
                name(r.card),
                paired::points(-p.difference()),
                compare_words::interval(p.interval()),
                r.bricks().len()
            );
        }
        ok(format!("{out}Scripts library {scripts}."), format!("Measured {} cards without them", rows.len()))
    })
}

// ---- stress ----------------------------------------------------------------------------------------------------------

fn stress(app: &mut App, i: &Object) -> Go {
    let id = open_deck(app, "Save the deck first: its boards and suite are kept with it.")?;
    let i = i.clone();
    Ok(prepared(app, id, move |app| {
        let first = first(&i);
        let (deck, kit) = deck_and_kit(app);
        let name = names(&app.builder.cards);
        let words = tool_spec::strings(&i, "cards");
        if words.is_empty() {
            return suite(app, first, &kit, &name);
        }
        let mut cards = words.iter().map(|w| known(app, w).map(|c| kit.canonical(c))).collect::<Result<Vec<_>, _>>()?;
        cards.sort_unstable();
        cards.dedup();
        let key = stress_suite::key_of(&cards);
        let called = stress_suite::words(&key, &name);
        let kept = mappers(app, |m, _| m.suite().by_key(&key).cloned());
        let is_kept = kept.is_some();
        let set = kept.unwrap_or_else(|| StressSet {
            by: stress_suite::AI.into(),
            why: tool_spec::string(&i, "why").unwrap_or_default().to_string(),
            at: now(),
            ..StressSet::new(cards)
        });
        let put = |app: &mut App| {
            let put = is_kept || mappers(app, |m, _| m.put_set(&set));
            if put { Ok(()) } else { Err(said(app).unwrap_or_else(|| "It could not be kept.".into())) }
        };
        if tool_spec::bool(&i, "propose") == Some(true) {
            if is_kept {
                return ok(format!("{called} is in the suite already."), "Read the stress suite");
            }
            put(app)?;
            let said = format!("Added {called} to the suite as yours; the person keeps or removes it.");
            return ok(said, "Proposed a stress set");
        }
        let missing = stress_run::missing(&set, &kit);
        if !missing.is_empty() {
            return Err(format!(
                "Not written yet: {}. A card with no written effect cannot answer, so nothing was tested: offer it with \
                 fx_request.",
                listed(missing.iter().map(|c| name(*c)))
            ));
        }
        let lib = mappers(app, |m, _| m.side_going(first).library.clone());
        if lib.live().is_empty() {
            return Err(format!(
                "The library {} has no boards: map the starters first (mapper_starters with run: true).",
                side(first)
            ));
        }
        put(app)?;
        let most = tool_spec::int(&i, "boards").unwrap_or(AI_BOARDS);
        let most = usize::try_from(most).unwrap_or(1).clamp(1, stress_run::MOST_BOARDS);
        // The page's order where that is the side on show.
        let on_show = mappers(app, |m, _| {
            let shown = || m.ordered().iter().filter(|r| !r.entry.stale).map(|r| r.entry.key.clone()).collect();
            (m.first == first).then(shown)
        });
        let mut keys: Vec<String> = on_show.unwrap_or_else(|| lib.live().iter().map(|b| b.key.clone()).collect());
        keys.truncate(most);
        let begun = mappers(app, |m, app| {
            m.asked_as((first, None), Sizes::default(), |m| m.start_stress(app, &deck, &set, &keys))
        });
        let of_deck = app.builder.deck_id.clone();
        ran(app, begun, "The stress test could not start.", move |app| {
            if mappers(app, |m, _| m.deck_id() != of_deck.as_deref()) {
                return Err(ELSEWHERE.into());
            }
            let report = mappers(app, |m, _| m.stress_report_going(&key, first).cloned());
            let Some(report) = report else {
                return Err(said(app).unwrap_or_else(|| "The stress test kept nothing.".into()));
            };
            let only = tool_spec::string(&i, "card").map(|w| known(app, w).map(|c| kit.canonical(c))).transpose()?;
            let after = mappers(app, |m, _| m.side_going(first).library.clone());
            ok(stress_run::report(&report, &after, &called, &name, only), format!("Stress tested through {called}"))
        })
    }))
}

/// The suite read: whose each set is, what of it is not written, and what the library keeps through it.
fn suite(app: &mut App, first: bool, kit: &GoldfishKit, name: &dyn Fn(i32) -> String) -> Go {
    let (sets, lib) = mappers(app, |m, _| (m.suite().sets.clone(), m.side_going(first).library.clone()));
    let did = "Read the stress suite";
    if sets.is_empty() {
        return ok("The suite is empty: give cards to test a set, or propose one.", did);
    }
    let mut out = format!("The stress suite {}:", side(first));
    for s in &sets {
        let key = s.key();
        let _ = write!(out, "\n- {}", stress_suite::words(&key, name));
        if s.by == stress_suite::AI {
            let why = if kotlin::is_blank(&s.why) { "proposed" } else { &s.why };
            let _ = write!(out, " (yours: {why})");
        }
        let missing = stress_run::missing(s, kit);
        if !missing.is_empty() {
            let _ = write!(out, " \u{2014} not written yet: {}", listed(missing.iter().map(|c| name(*c))));
        }
        let _ = write!(out, "\n  {}", stress_run::kept(&lib, &key));
        if let Some(hands) = mappers(app, |m, _| m.stress_report_going(&key, first).map(|r| r.hands.len())) {
            let _ = write!(out, " Starters tested this session: {hands}.");
        }
    }
    ok(out, did)
}

// ---- the ratios ------------------------------------------------------------------------------------------------------

fn ratios(app: &mut App, i: &Object) -> Go {
    let id = open_deck(app, "Save the deck first: the ratios are searched on the builder's deck.")?;
    let i = i.clone();
    Ok(prepared(app, id, move |app| {
        let (deck, kit) = deck_and_kit(app);
        let name = names(&app.builder.cards);
        if tool_spec::bool(&i, "run") != Some(true) {
            return last_search(app, &deck, &name);
        }
        let first = first(&i);
        let hands = tool_spec::int(&i, "hands").unwrap_or(ratio_search::HANDS).clamp(100, 2_000);
        let ask = Ask::Interruptions(tool_spec::int(&i, "interruptions").unwrap_or(1).clamp(1, 5));
        let mut given = Vec::new();
        for o in tool_spec::objects(&i, "swaps") {
            let named = |key: &str| {
                let word = tool_spec::string(o, key).ok_or("Each swap names add and cut.")?;
                known(app, word).map(|c| kit.canonical(c))
            };
            let (add, cut) = (named("add")?, named("cut")?);
            if add == cut {
                return Err("A swap adds one card and cuts another.".into());
            }
            given.push(Swap { add, cut });
        }
        let rules = app.builder.rules();
        let allowed = |code: i32| {
            let card = app.builder.cards.by_id(CardId(code));
            card.map_or(3, |card| i32::try_from(rules.status_of(card).max_copies()).unwrap_or(3))
        };
        // Ai's own swaps are held to the rules the default list keeps: engine for engine, within the rules in force.
        let admitted = ratio_search::admit(&given, &deck, &kit, &allowed, ratio_search::CAP);
        let refused: Vec<String> =
            admitted.refused.iter().map(|r| format!("\n- {}", ratio_search::refused_words(r, &name))).collect();
        if !given.is_empty() && admitted.swaps.is_empty() {
            return Err(format!("No swap asked can be searched:{}", refused.concat()));
        }
        let swaps = if admitted.swaps.is_empty() {
            let most = tool_spec::int(&i, "most").and_then(|n| usize::try_from(n.max(1)).ok());
            let most = most.unwrap_or(ratio_search::MOST).clamp(1, ratio_search::CAP);
            ratio_search::swaps(&deck, &kit, &allowed, most)
        } else {
            admitted.swaps
        };
        drop(rules);
        let fields = tool_spec::bool(&i, "field") != Some(false);
        let held = mappers(app, |m, app| field_hold(app, m)).filter(|held| fields && !held.sets.is_empty());
        let alone = fields && held.is_none();
        let begun = mappers(app, |m, app| {
            m.asked_as((first, None), Sizes::default(), |m| m.start_ratios(app, &deck, swaps, &ask, held, hands))
        });
        ran(app, begun, "The search could not start.", move |app| {
            let Some(r) = mappers(app, |m, _| m.ratios()?.result.clone()) else {
                return Err(said(app).unwrap_or_else(|| "The search kept nothing.".into()));
            };
            let mut out = ratio_search::words(&r, &name);
            if !refused.is_empty() {
                let _ = write!(out, "\nRefused, not searched ({}):{}", refused.len(), refused.concat());
            }
            if alone {
                out += "\nThe stress suite holds none of the field's interruptions the engine can play: the goldfish \
                        alone. mapper_stress proposes sets; the field's are added on the Stress tab.";
            }
            let _ = write!(out, "\nScripts library {}.", mapper::scripts(&deck, &kit));
            ok(out, format!("Ratios: {} of {} better", r.better().len(), r.steps.len()))
        })
    }))
}

fn last_search(app: &mut App, deck: &GoldfishDeck, name: &dyn Fn(i32) -> String) -> Go {
    let Some(shown) = mappers(app, |m, _| m.ratios().cloned()) else {
        return ok("No search of the ratios has run on this deck yet. With run: true, one runs now.", "No search yet");
    };
    let Some(r) = &shown.result else {
        return ok(
            format!(
                "A search is going: {} of {} swaps compared so far. Each is called once all are.",
                shown.steps.len(),
                shown.swaps.len()
            ),
            "Search going",
        );
    };
    let stale = !shown.print.is_empty() && shown.print != deck.fingerprint;
    let stale = if stale { "\nThe deck has changed since: these numbers are of the version searched." } else { "" };
    ok(ratio_search::words(r, name) + stale, format!("Ratios: {} better", r.better().len()))
}

// ---- puzzles ---------------------------------------------------------------------------------------------------------

/// `mapper_solve`: the person's puzzles listed, or one solved now on the page's own holder, its answer kept.
fn solve(app: &mut App, i: &Object) -> Reply {
    app.with(|_: &mut Effects, _| ());
    app.with(|z: &mut Puzzles, _| z.load());
    let id = tool_spec::string(i, "id").filter(|id| !kotlin::is_blank(id)).map(String::from);
    let mut waiting = Some(id);
    Reply::Waits(Box::new(move |app| {
        if !app.held::<Effects>().is_some_and(|e| e.loaded || e.problem.is_some()) {
            return Poll::Pending;
        }
        Poll::Ready(go(match waiting.take() {
            Some(Some(id)) => solve_one(app, &id),
            _ => puzzles(app),
        }))
    }))
}

fn puzzles(app: &mut App) -> Go {
    let name = names(&app.builder.cards);
    let rows = app.with(|z: &mut Puzzles, app| {
        let row = |p: &map_puzzle::MapPuzzle| {
            let verdict = p.answer.as_ref().map_or_else(|| "Not solved yet.".to_string(), puzzle_solve::words);
            let stale = if z.stale(app, p) { " (The written effects changed since.)" } else { "" };
            format!(
                "- {}: \"{}\" \u{2014} goal: {}. {}. {verdict}{stale}",
                p.id,
                p.title,
                p.goal.words(&name),
                map_puzzle::position(p)
            )
        };
        z.all().iter().map(row).collect::<Vec<_>>()
    });
    if rows.is_empty() {
        let none =
            "No puzzles are saved. The person saves one from the Duel page: Table\u{2026} \u{203a} Save as puzzle.";
        return ok(none, "No puzzles");
    }
    ok(format!("The person's puzzles:\n{}", rows.join("\n")), format!("{} puzzles", rows.len()))
}

/// Whether a duel is the one still in play, where Ai holds a seat: what is kept of it (a puzzle's position, a replay's review, a
/// drill made of one) names cards the person holds or has Set. Kotlin knows of the seat once the duel's page has been drawn; here it is what the settings say, and what the duel's own
/// record does: turned off in the middle, Ai held it all the same.
pub(super) fn in_play(app: &App, id: &str) -> bool {
    let live = app.held::<Duels>().and_then(|d| d.game.as_ref());
    live.is_some_and(|g| {
        let settings = app.settings();
        let held = || g.entries.iter().any(|e| e.by.as_ref().is_some_and(|by| by.ai_seat.is_some()));
        let seated = settings.ai.enabled && !g.state.solo && (settings.duel.ai_plays || held());
        let going = g.state.conceded.is_none() && g.state.seats.iter().all(|seat| seat.lp > 0);
        seated && going && g.header.id == id
    })
}

fn solve_one(app: &mut App, id: &str) -> Go {
    let puzzle = app.held::<Puzzles>().and_then(|z| z.by_id(id)).cloned();
    let puzzle = puzzle.ok_or_else(|| format!("No puzzle has the id {id}: mapper_solve with no id lists them."))?;
    if let Some(why) = puzzle_solve::refusal(&puzzle) {
        return Err(why);
    }
    if in_play(app, &puzzle.record.header.id) {
        return Err(
            "This puzzle is from the duel in play, where Ai holds a seat: it is solved on the Puzzles tab, not by \
                    Ai, until the duel ends."
                .into(),
        );
    }
    if app.held::<Puzzles>().and_then(Puzzles::solving).is_some_and(|other| other != id) {
        return Err("Another puzzle is being solved on page 10: wait for it, or the person stops it.".into());
    }
    app.with(|z: &mut Puzzles, app| z.solve(app, id));
    let id = id.to_string();
    Ok(Reply::Waits(Box::new(move |app| {
        if app.held::<Puzzles>().and_then(Puzzles::solving) == Some(&*id) {
            return Poll::Pending;
        }
        Poll::Ready(go(solved(app, &id)))
    })))
}

fn solved(app: &App, id: &str) -> Go {
    let z = app.held::<Puzzles>();
    let not = || z.and_then(|z| z.problem.clone()).unwrap_or_else(|| "It could not be solved.".into());
    let got = z.filter(|z| z.solving().is_none() && z.solved_now(id)).and_then(|z| z.by_id(id)).ok_or_else(not)?;
    let a = got.answer.as_ref().ok_or_else(not)?;
    let mut out = format!(
        "\"{}\" \u{2014} goal: {}.\n{}",
        got.title,
        got.goal.words(&names(&app.builder.cards)),
        puzzle_solve::words(a)
    );
    if !a.line.is_empty() {
        out += "\nThe line:";
        for (k, step) in a.line.iter().enumerate() {
            let _ = write!(out, "\n{}. {step}", k + 1);
        }
    }
    let _ = write!(
        out,
        "\n{} ({} engine moves, {} tables).\nAssumes: {}",
        if a.complete { "Every line was searched" } else { "The search was cut short" },
        a.moves,
        a.positions,
        puzzle_solve::assumes(got)
    );
    if let Some(why) = z.and_then(|z| z.problem.as_ref()) {
        let _ = write!(out, "\n{why}");
    }
    let verdicts = [puzzle_solve::Verdict::Solved, puzzle_solve::Verdict::None, puzzle_solve::Verdict::Unknown];
    ok(out, verdicts.into_iter().find(|v| v.name() == a.verdict).map_or("Solved", |v| v.words()))
}
