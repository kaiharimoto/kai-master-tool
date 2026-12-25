//! Ai's stated chances (`AiPredict`): `predict` keeps one about something the app will see end, and the app, never Ai, scores it.

use neue_core::ai::brain::brain_items::{self, BrainItem, BrainState};
use neue_core::ai::predict::predictions::{self, DUEL, Prediction, ROUND};
use neue_core::ai::tool_spec;
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_core::duel::text::words;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::prep::pct;

use super::{Answer, Desk, Group, Reply, brain, files, units};
use crate::library::{new_id, now};
use crate::pages::duel::Duels;
use crate::prep::{self, Prep};
use crate::shell::App;

/// The tool for a chance.
pub(super) struct Predict;

impl Group for Predict {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        (name == "predict").then(|| predict(desk, i).map_or_else(|why| Answer::fail(why).into(), Reply::from))
    }
}

/// `readResults()`: every finished duel's result.
pub(super) fn results(app: &App) -> Vec<DuelResult> {
    let dir = format!("duel/{}", duel_results::FOLDER);
    prep::files(app, &dir).iter().filter_map(|(_, text)| duel_results::decode(text)).collect()
}

/// `AiState.predictions()`: every one Ai has said, each open one settled against what the app has seen end, and written back
/// when any was.
pub(super) fn all(app: &mut App) -> Result<Vec<Prediction>, String> {
    let read = predictions::read(files::read(app, predictions::PATH).as_deref());
    settled(app, read)
}

fn settled(app: &mut App, read: Vec<Prediction>) -> Result<Vec<Prediction>, String> {
    if !read.iter().any(Prediction::open) {
        return Ok(read);
    }
    let duels = results(app);
    let settled = app.with(|prep: &mut Prep, _| {
        let doc = prep.doc();
        predictions::settle(&read, &duels, &doc.games, &doc.events, now())
    });
    if settled != read {
        files::write(app, predictions::PATH, &predictions::write(&settled)?)?;
    }
    Ok(settled)
}

/// `percent(x)`: "70 %".
fn percent(x: f64) -> String {
    pct(x).replace('%', " %")
}

/// What is said of a call: the answer, or the refusal in words, or the way it broke down.
fn predict(desk: &mut Desk<'_>, i: &Object) -> Result<Result<Answer, String>, String> {
    let raw = tool_spec::double(i, "chance").ok_or("Say the chance, from 0 to 1.")?;
    let chance = if raw > 1.0 && raw <= 100.0 { raw / 100.0 } else { raw };
    if !(0.0..=1.0).contains(&chance) {
        let raw = kotlin::double_to_string(raw);
        return Err(format!("A chance is from 0 to 1, or a percentage: {raw} is neither."));
    }
    let app = &mut *desk.app;
    let connection = desk.talk.run_connection.clone().or_else(|| app.settings().ai.connection().cloned());
    let (connection, model) = connection.map(|c| (c.id, c.model)).unwrap_or_default();
    let said = tool_spec::string(i, "words").map(|w| units(kotlin::trim(w), 200)).unwrap_or_default();
    let or = |else_: String| if kotlin::is_blank(&said) { else_ } else { said.clone() };
    let base = Prediction {
        id: format!("p-{}", &new_id()[..12]),
        at: now(),
        chance,
        connection,
        model,
        ..neue_core::kotlinx::constant("{}")
    };
    let (mut p, played) = match tool_spec::string(i, "about") {
        Some(DUEL) => {
            let game =
                app.with(|duels: &mut Duels, _| duels.game.as_ref().map(|g| (g.header.clone(), g.state.clone())));
            let (header, table) = game.ok_or("No duel is in play to say anything about.")?;
            let seat = tool_spec::int(i, "seat").filter(|s| (0..=1).contains(s));
            let seat = seat.ok_or("Say the seat you say wins: 0 or 1, as duel_state numbers them.")?;
            if results(app).iter().any(|r| r.duel == header.id && !r.what_if) {
                return Err("That duel is over: a chance is said before it is decided.".into());
            }
            let words = or(format!("{} wins", words::seat_label(&table, seat)));
            let own = usize::try_from(app.settings().duel.ai_seat).ok().and_then(|at| header.seats.get(at));
            let own = own.and_then(|seat| seat.deck_id.clone());
            let turn = Some(table.turn);
            (Prediction { about: DUEL.into(), target: header.id, seat: Some(seat), words, turn, ..base }, own)
        }
        Some(ROUND) => {
            let (doc, active) = app.with(|prep: &mut Prep, _| (prep.doc().clone(), prep.active().cloned()));
            let named = doc.event(tool_spec::string(i, "event_id")).cloned();
            let event = named
                .or_else(|| active.clone())
                .ok_or("There is no event in Prep to say a round of: set one first (set_event).")?;
            let n = tool_spec::int(i, "round").filter(|n| *n >= 1).ok_or("Say the round's number.")?;
            let words = or(format!("the person wins round {n} at {}", event.name));
            let target = predictions::round_target(&event.id, n);
            let p = Prediction { about: ROUND.into(), target, words, ..base };
            let known = predictions::settle(std::slice::from_ref(&p), &[], &doc.games, &doc.events, p.at);
            if !known.iter().all(Prediction::open) {
                let at = &event.name;
                return Err(format!(
                    "Round {n} at {at} is already decided by the games logged: a chance is said before."
                ));
            }
            (p, active.and_then(|e| e.deck_id))
        }
        _ => return Err("about is duel or round.".into()),
    };
    // How much of what Ai knows of the deck in play stood checked as it spoke.
    let known = played.and_then(|id| Some(brain::read(app, &id)?.items(app)));
    let checked = |items: Vec<BrainItem>| {
        let of = items.iter().filter(|b| b.layer == brain_items::PLAYBOOK && b.state == BrainState::Checked);
        i32::try_from(of.count()).unwrap_or(i32::MAX)
    };
    p.brain_checked = known.map(checked);
    Ok(kept(app, &p))
}

fn kept(app: &mut App, p: &Prediction) -> Result<Answer, String> {
    // One more is written with all there are: refused where they cannot be read.
    let read = files::known_as(app, predictions::PATH, predictions::read_or_none)?;
    let mut all = settled(app, read)?;
    all.push(p.clone());
    files::write(app, predictions::PATH, &predictions::write(&all)?)?;
    let mine: Vec<Prediction> = all.into_iter().filter(|q| q.model == p.model).collect();
    let on = if kotlin::is_blank(&p.model) { String::new() } else { format!(" on {}", p.model) };
    let (chance, words) = (percent(p.chance), &p.words);
    Ok(Answer::ok(
        format!(
            "Kept: {chance} that {words}. The app scores it when it sees how it went.\nYour record{on}: {}",
            predictions::words(&mine)
        ),
        format!("Predicted {chance}: {words}"),
    ))
}
