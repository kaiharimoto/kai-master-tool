//! A deck's goals for the run that works on them (`goal`, `docs/IMPROVEMENTS.md` 127): read, and spoken of. Whether one is done is never the
//! run's to say.

use neue_core::ai::goal::judge;
use neue_core::ai::goal::manager::{self, GoalRun};
use neue_core::ai::goal::needs;
use neue_core::ai::goal::record::{self, Goal, GoalBook, Suggested, Wanted};
use neue_core::ai::goal_tools::{GOAL, PROOFS, SUGGEST};
use neue_core::ai::tool_spec;
use neue_core::ai::web::one_line;
use neue_core::json::Object;

use super::{Answer, Desk, Group, Reply, files};
use crate::goals;
use crate::library::now;

/// How much of a goal's words a line of the list shows.
const SHOWN: usize = 160;

/// The tool.
pub(super) struct Goals;

impl Group for Goals {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        (name == GOAL).then(|| Reply::from(answered(desk, i).unwrap_or_else(Answer::fail)))
    }
}

fn answered(desk: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    const NONE: &str = "This conversation works on no deck's goals.";
    const UNREAD: &str =
        "What is proven of the deck cannot be read just now, so nothing was read or kept. Try again in a moment.";
    // An agent's work is judged with its swarm's: its orchestrator alone speaks of the goal.
    let session = desk.talk.session.as_ref().filter(|_| desk.caller.agent.is_none()).ok_or(NONE)?;
    let path = manager::path(&session.id);
    let run =
        files::known(desk.app, &path)?.and_then(|text| manager::read(&text)).filter(|run| run.works).ok_or(NONE)?;
    if tool_spec::string(i, "deck_id") != Some(&run.deck) {
        return Err(format!("This run works on the goals of the deck {} alone.", one_line::quoted(&run.deck, SHOWN)));
    }
    // As this device has them: what a sync brought is told to no run.
    let look = goals::look_here(desk.app, &run.deck).ok_or(UNREAD)?;
    let mut book = manager::here(&goals::book(desk.app, &run.deck)?, &look, now());
    let ours = manager::told_of(&book, &run, &look);
    if tool_spec::string(i, "action") != Some(SUGGEST) {
        return Ok(Answer::ok(read(&ours, &run), "Read the deck's goals"));
    }
    let goal = ours.goals.get(&run.goal).ok_or("No goal is worked on just now: the app gives you the next one.")?;
    let said = |key: &str| tool_spec::string(i, key).map(str::to_string);
    let proves = tool_spec::objects(i, "proves");
    let says = Suggested {
        why: said("why"),
        next: said("next"),
        proves: (!proves.is_empty()).then(|| proves.into_iter().map(wanted).collect::<Result<_, _>>()).transpose()?,
        outside: desk.caller.within.read_outside,
    };
    if says == (Suggested { outside: says.outside, ..Suggested::default() }) {
        return Err("Say why it matters, what would prove it done, or what comes next.".to_string());
    }
    // What proves it is said of parts the app knows, and of nothing that is proven by then.
    let parts = needs::parts_of(&look.offers);
    let next = record::suggest(goal, &says, &parts, now())?;
    if next.measured != goal.measured {
        // First: a measure that is not kept leaves a run that counts less, and never one that counts what was there.
        files::write(desk.app, &path, &manager::write(&run.measured(&next, &look.facts, now())))?;
    }
    let told = judge::brief(&next);
    book.goals.insert(run.goal.clone(), next);
    goals::keep(desk.app, &book)?;
    Ok(Answer::ok(format!("Kept.\n{told}"), "Said more of the goal"))
}

fn wanted(o: &Object) -> Result<Wanted, String> {
    let kind = tool_spec::string(o, "kind").unwrap_or_default();
    if !PROOFS.contains(&kind) {
        let kind = one_line::quoted(kind, 40);
        return Err(format!("{kind} is no kind of proof the app can tell. It can tell {}.", PROOFS.join(", ")));
    }
    let of = tool_spec::string(o, "about").unwrap_or_default().to_string();
    Ok(Wanted { kind: kind.to_string(), of, count: tool_spec::int(o, "count").unwrap_or(1) })
}

/// The goal worked on, whole, then the others.
fn read(book: &GoalBook, run: &GoalRun) -> String {
    let now = book.goals.get(&run.goal).map_or_else(|| "No goal is worked on just now.".to_string(), judge::brief);
    let line = |g: &Goal| {
        let (has, of) = judge::progress(g);
        let why = g.ended.as_ref().map(|e| format!(" {}", one_line::flat(&e.why, SHOWN))).unwrap_or_default();
        format!("- {} ({}, {has} of {of} proven).{why}", one_line::flat(&g.words, SHOWN), judge::stands(g))
    };
    let others: Vec<String> = book.goals.iter().filter(|(id, _)| **id != run.goal).map(|(_, g)| line(g)).collect();
    if others.is_empty() { now } else { format!("{now}\n\nThe deck's other goals:\n{}", others.join("\n")) }
}
