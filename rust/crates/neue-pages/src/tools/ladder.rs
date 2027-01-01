//! The app's own search on its ladder (`AiDuel`'s `ladder` and `propose`): how its versions stand, and value weights that Ai
//! proposes, kept as a version of their own and judged there before they ever play. The person plays the ladder, from Test
//! scores ([`crate::ai::ladder`]).

use neue_core::ai::eval::puzzles;
use neue_core::ai::tool_spec;
use neue_core::duel::search::ladder::ladder::COUNT;
use neue_core::duel::search::ladder::ladder_words;
use neue_core::duel::search::search_version::{self, PROPOSED};
use neue_core::duel::search::value_proposal;
use neue_core::json::Object;
use neue_core::kotlin::round_to_long;

use super::duel::{Said, Why, fail};
use super::{Answer, Reply};
use crate::ai::ladder;
use crate::pages::duel::store::Store;
use crate::shell::App;

/// How many proposals may wait for the ladder at once (`MAX_WAITING`).
const WAITING: usize = 3;

/// `duel_ladder`: read from its book, the puzzles beside it.
pub(super) fn stands(app: &App) -> Reply {
    let store = Store::new(app.folder.clone());
    super::duel::away(app, move |stop| {
        let ladder::Look { reading, roster } = ladder::kept(&store);
        let searched = ladder::puzzles_searched(|| stop.stopped()).ok_or("it was stopped")?;
        let small = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let solve = (small(ladder::puzzles_by_greedy()), small(searched));
        let words = ladder_words::of(&reading, &roster, Some(solve), small(puzzles::ALL.len()));
        let used = roster.in_use();
        let name = roster.of(&used).map_or_else(|| "Search".to_string(), |p| p.name);
        let line = reading.ratings.iter().find(|r| r.player == used).map_or_else(
            || match reading.older {
                0 => "The ladder: nothing played yet".to_string(),
                older => format!("The ladder: {older} games from before, none by the rules as they are now"),
            },
            |r| {
                let [elo, low, high] = [r.elo, r.low, r.high].map(round_to_long);
                format!("{name} {elo} ({low}\u{2013}{high}) over {} games", reading.games)
            },
        );
        Ok(Answer::ok(words, line))
    })
}

/// `value_propose`: kept as a version of its own.
pub(super) fn propose(app: &mut App, i: &Object) -> Said {
    let versions = ladder::versions(&Store::new(app.folder.clone()));
    let waiting = versions.iter().filter(|v| v.source == PROPOSED && v.verdict.is_none()).count();
    if waiting >= WAITING {
        return fail(format!(
            "{waiting} proposals wait for the ladder already: the person plays them from Test scores first."
        ));
    }
    let from = search_version::in_use(&versions);
    let given = tool_spec::obj(i, "weights");
    let weight = |given, key: &str| (key.to_string(), tool_spec::double(given, key).unwrap_or(f64::NAN));
    let weights: Vec<_> = given.map(|given| given.keys().map(|key| weight(given, key)).collect()).unwrap_or_default();
    let (hold, chance) = (tool_spec::double(i, "hold"), tool_spec::bool(i, "chance"));
    let why = tool_spec::string(i, "why").unwrap_or_default();
    let version = value_proposal::of(&from, &weights, hold, chance, why).map_err(Why::Fail)?;
    let kept = ladder::keep(app, version).map_err(Why::Threw)?;
    let (name, n) = (kept.name(), from.n);
    Ok(Answer::ok(
        format!(
            "Kept as {name}, made from v{n}: {}. It plays only once it beats v{n} on the ladder \u{2014} {COUNT} deals from \
             both seats, judged by the sign test (Test scores \u{203a} the app's own search \u{203a} Play). Most proposals do \
             not pass; the ladder says which.",
            kept.note
        ),
        format!("Proposed {name}"),
    ))
}
