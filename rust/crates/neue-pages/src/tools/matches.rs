//! Simulated matches, Ai's hands (`AiDuel.kt`'s `matchRequest` and `matchResults`, G2.1): a comparison by best-of-three matches
//! offered on the Mapper's page, where only the person begins it, and the comparisons kept read back. One that a swarm asks for waits in the
//! tray: the page is the person's (LATER 99).

use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::duel::matches::series::series_compare::{self, SeriesRun};
use neue_core::json::Object;
use neue_core::kotlin;

use neue_core::ai::tool_spec;

use super::learn::away;
use super::questions::asker;
use super::{Answer, Desk, Group, Reply};
use crate::mapper::Mappers;
use crate::mapper::series::{self, Series};
use crate::shell::{App, PageId};
use crate::tray::series_asked;
use crate::webs::{self, Webs};

/// The simulated matches' tools.
pub(super) struct MatchTools;

impl Group for MatchTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        Some(match name {
            "match_request" => request(desk, i).unwrap_or_else(Answer::fail).into(),
            "match_results" => results(desk.app, i),
            _ => return None,
        })
    }
}

fn given<'a>(i: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(i, key).map(kotlin::trim).filter(|word| !word.is_empty())
}

fn request(desk: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    let (other, cut, add) = (given(i, "deck_id"), tool_spec::int(i, "cut"), tool_spec::int(i, "add"));
    if other.is_none() && cut.is_none() && add.is_none() {
        return Err("Give a change (cut, add) or another deck's id.".into());
    }
    let beside = desk.caller.beside;
    // Of a swarm its own deck, whichever the person has open.
    let own = desk.caller.own_deck().filter(|_| beside).or_else(|| desk.app.builder.deck_id.clone());
    if beside && own.is_none() {
        return Err("No saved deck is open, and you are at work on none: a series plays a saved deck.".into());
    }
    if beside && other.is_some() && other == own.as_deref() {
        return Err("That is the deck you are at work on: name another to compare it with, or a change of it.".into());
    }
    let (by, outside) = (asker(desk), desk.caller.outside.clone());
    let app = &mut *desk.app;
    if own.is_none() {
        return Err("Open a saved deck in the builder first: a series plays the deck in the builder.".into());
    }
    let asked = if let Some(id) = other {
        webs::start(app);
        if app.held::<Webs>().is_none_or(|webs| webs.deck(id).is_none()) {
            return Err(format!("No library deck {id}."));
        }
        series::Asked::Deck(id.to_string())
    } else {
        series::Asked::Change(DeckChange::new(cut, add, tool_spec::int(i, "copies").unwrap_or(1).clamp(1, 3))?)
    };
    if let Some(own) = own.filter(|_| beside) {
        let (words, waits) = series_asked::asks(app, &own, &asked, (by, outside))?;
        let said =
            if waits { "Asks you about simulated matches, when you are there" } else { "You have answered that" };
        return Ok(Answer::ok(words, said));
    }
    // Going to a page closes what is open over it, so the dialog waits for the page.
    app.go(PageId::Mapper, None);
    app.with(|m: &mut Mappers, _| (m.comparing, m.matches) = (true, Some(asked)));
    Ok(Answer::ok(
        "The comparison is open on the Mapper page, set to simulated matches. The person sees the field, what the engine plays of each deck and the cost, and presses Play the matches if they want it. Read it with match_results once it has played.",
        "Offered simulated matches",
    ))
}

fn results(app: &mut App, i: &Object) -> Reply {
    let id = given(i, "id").map(String::from);
    let read = app.with(|s: &mut Series, _| s.reader());
    away(
        app,
        "the comparisons by simulated matches",
        move |_| read(),
        move |app, kept| {
            let (runs, playing) = app.with(|s: &mut Series, _| (s.beside(kept), s.playing().map(String::from)));
            told(&runs, playing.as_deref(), id.as_deref()).unwrap_or_else(Answer::fail).into()
        },
    )
}

fn told(runs: &[SeriesRun], playing: Option<&str>, id: Option<&str>) -> Result<Answer, String> {
    let plays = |run: &SeriesRun| playing == Some(&*run.id);
    if let Some(id) = id {
        let run = runs.iter().find(|run| run.id == id);
        let run = run.ok_or_else(|| format!("No comparison {id}. match_results with no id lists them."))?;
        let said = series_compare::words(run, &series_compare::read(run), plays(run));
        return Ok(Answer::ok(said, format!("Read the simulated matches {}", run.label)));
    }
    if runs.is_empty() {
        let said = "No comparison by simulated matches yet. Offer one with match_request.";
        return Ok(Answer::ok(said, "Read the simulated matches: none"));
    }
    let line = |run: &SeriesRun| {
        let (a, b) = (&run.name_a, &run.name_b);
        let label = if kotlin::is_blank(&run.label) { format!("{a} against {b}") } else { run.label.clone() };
        let headline = series_compare::headline(&series_compare::read(run), plays(run));
        format!("- {}: {label} \u{2014} {headline} ({} of {} matches)", run.id, run.played(), run.total())
    };
    let said = runs.iter().map(line).collect::<Vec<_>>().join("\n");
    Ok(Answer::ok(said, format!("Read {} comparisons by simulated matches", runs.len())))
}
