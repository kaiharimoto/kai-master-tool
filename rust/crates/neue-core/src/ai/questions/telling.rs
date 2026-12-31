//! What the tray says: to Ai as it asks and as it goes on, and to a report of what a time brought.

use crate::ai::crew::proven_alone;
use crate::ai::questions::asking::Held;
use crate::ai::questions::cards;
use crate::ai::questions::reading;
use crate::ai::questions::siding;
use crate::ai::questions::tray::{self, Event, Question, State, Tray};
use crate::ai::remote::remote_feed::Ask;
use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::sync::sha256;

/// The most of the answered questions Ai is told of at once; the rest are counted.
pub const MOST_TOLD: usize = 40;

/// What the model reads of having asked. `tray` is the one it asked in.
#[must_use]
pub fn held(tray: &Tray, held: &Held) -> String {
    match held {
        Held::New(tray, id) => {
            format!(
                "Held as {id}. The person answers when they are there. Go on with other work, and write nothing that rests on it until then.{}",
                tray.get(id).map(|q| beside(tray, q)).unwrap_or_default()
            )
        }
        Held::Waits(_, id, whole) => {
            let new = if *whole {
                "What was new of your evidence is with it."
            } else {
                "It has as much evidence as is shown, so not all of yours is with it."
            };
            format!("That question waits already, as {id}. {new} Go on with other work.")
        }
        Held::Answered(state, id) => {
            let said = tray.get(id).map(|q| line(tray, q)).unwrap_or_default();
            let not_yet = tray.get(id).is_some_and(|q| is_plan(q) && !is_done(tray, q));
            let rest = match state {
                State::Yes if not_yet => "Go by the plan that stands until it is done.",
                State::Yes => "Go by it.",
                _ => "It is not asked again. Go by it.",
            };
            format!("The person has answered that. {said}. {rest}")
        }
        Held::Alike(ids) => {
            let like: Vec<String> =
                ids.iter().filter_map(|id| tray.get(id)).map(|q| format!("- {}", line(tray, q))).collect();
            format!(
                "Nothing was held. It reads like what was asked before:\n{}\nIf it is the same, go by that. If it is another question, ask again and say in `unlike` how it differs: the person sees that.",
                like.join("\n")
            )
        }
        Held::Refused(why) => why.clone(),
    }
}

/// What Ai is told of the noes that stand beside `q`: once, as it is held.
fn beside(tray: &Tray, q: &Question) -> String {
    let noes = q.like.iter().filter_map(|id| tray.get(id)).filter(|o| tray.state(o) == State::No);
    let noes: Vec<String> = noes.map(|o| format!("- {}", line(tray, o))).collect();
    if noes.is_empty() || q.does.as_ref().is_some_and(|deed| deed.kind != cards::KIND) {
        return String::new();
    }
    let how = if cards::says_nothing(q) {
        " You did not say how this is another, and they are shown that too: ask it once more in the same words with `unlike` to say it."
    } else {
        ""
    };
    format!("\nThey see beside it what they have said no to:\n{}{how}", noes.join("\n"))
}

/// The person's own words with an answer, quoted: they are theirs, and no order of the app's.
fn because(answer: &Event) -> String {
    if kotlin::is_blank(&answer.words) { String::new() } else { format!(", {}", one_line::quoted(&answer.words, 600)) }
}

fn is_plan(q: &Question) -> bool {
    q.does.as_ref().is_some_and(|d| d.kind == siding::KIND)
}

fn is_done(tray: &Tray, q: &Question) -> bool {
    siding::tried(tray, q).is_some_and(|e| e.kind == tray::DONE)
}

/// What came of a yes to a siding plan: until it is done the old one stands, and Ai goes by what stands.
fn done(tray: &Tray, q: &Question) -> String {
    match siding::tried(tray, q) {
        _ if !is_plan(q) => String::new(),
        Some(e) if e.kind == tray::DONE => ", and the plan was changed".into(),
        Some(e) => {
            format!(", and it could not be done, so the plan was not changed: {}", one_line::quoted(&e.words, 400))
        }
        None => ", and it is not done yet, so the plan is not changed".into(),
    }
}

/// A question of `tray` in a line, with where it stands. The claim of one that was asked after reading outside the app is read out once the person
/// has said yes to those very words, and by its id alone till then.
#[must_use]
pub fn line(tray: &Tray, q: &Question) -> String {
    let stands = match (tray.state(q), tray.answer(q)) {
        (State::Yes, Some(a)) => format!("the person said yes{}{}", because(a), done(tray, q)),
        (State::No, Some(a)) => format!("the person said no{}", because(a)),
        (State::Dropped, _) => "it needs no answer any more".to_string(),
        _ => "it waits for the person".to_string(),
    };
    if q.state() != State::Yes && !q.outside.is_empty() {
        return format!("one that came from outside the app [{}]: {stands}", q.id);
    }
    format!("{} [{}]: {stands}", one_line::quoted(&q.claim, 400), q.id)
}

/// A deck's tray as Ai reads it: what was answered, the newest first, then what waits. None where there is nothing.
#[must_use]
pub fn known(tray: &Tray) -> Option<String> {
    let mut answered: Vec<&Question> = tray.all().filter(|q| tray.answer(q).is_some()).collect();
    answered.sort_by_key(|q| std::cmp::Reverse(tray.answer(q).map(|a| a.at)));
    let open = tray.open();
    if answered.is_empty() && open.is_empty() {
        return None;
    }
    let lines = |of: &[&Question]| of.iter().map(|q| format!("- {}", line(tray, q))).collect::<Vec<_>>().join("\n");
    let mut parts = Vec::new();
    if !answered.is_empty() {
        let shown = &answered[..answered.len().min(MOST_TOLD)];
        let more = answered.len() - shown.len();
        let more = if more == 0 { String::new() } else { format!("\n({more} older answers more)") };
        parts.push(format!("The person's answers. Go by them, and ask none of them again:\n{}{more}", lines(shown)));
    }
    // Ai can do nothing about these, and a night may leave hundreds.
    let (wrote, open): (Vec<&Question>, Vec<&Question>) =
        open.into_iter().partition(|q| q.does.as_ref().is_some_and(|d| d.kind == tray::WROTE));
    if !wrote.is_empty() {
        parts.push(format!(
            "The app asks the person of {} more that swarms wrote after reading outside. Write nothing that rests on those.",
            wrote.len()
        ));
    }
    if !open.is_empty() {
        parts.push(format!("Waiting for the person. Write nothing that rests on them:\n{}", lines(&open)));
    }
    Some(parts.join("\n\n"))
}

/// What a time brought to a tray, for a report and for a goal: the questions of each kind, in the order they were asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Brought {
    /// Asked in it.
    pub asked: Vec<String>,
    /// Answered in it, and the answer still stands.
    pub answered: Vec<String>,
    /// Dropped in it, with nobody's answer.
    pub dropped: Vec<String>,
    /// What waits now, whenever it was asked, as the person gets them.
    pub waiting: Vec<String>,
}

/// What the time from `from` up to `to` brought.
#[must_use]
pub fn brought(tray: &Tray, from: i64, to: i64) -> Brought {
    let within = |at: i64| (from..to).contains(&at);
    let ids = |is: &dyn Fn(&Question) -> bool| tray.all().filter(|q| is(q)).map(|q| q.id.clone()).collect();
    let dropped = |q: &Question| {
        q.state() == State::Dropped
            && q.events.iter().rev().find(|e| e.kind == tray::DROPPED).is_some_and(|e| within(e.at))
    };
    Brought {
        asked: ids(&|q| within(q.at)),
        answered: ids(&|q| tray.answer(q).is_some_and(|a| within(a.at))),
        dropped: ids(&dropped),
        waiting: tray.open().into_iter().map(|q| q.id.clone()).collect(),
    }
}

/// How the count of what waits is said: "1 question", "3 questions".
#[must_use]
pub fn count(n: usize) -> String {
    format!("{n} question{}", if n == 1 { "" } else { "s" })
}

/// The claim as the title of a prompt on a phone, never longer than `most`.
#[must_use]
pub fn title(q: &Question, most: usize) -> String {
    take(&q.claim, most)
}

/// What a letter that answers several at once is about, in place of a question's id.
pub const SEVERAL: &str = "@";

/// What `n` things that are asked of at once are called.
#[must_use]
pub fn several(n: usize) -> String {
    format!("What a swarm wrote after reading outside the app is right: {n} things")
}

/// Over the question of what a swarm wrote: how much of it the app proved, so that it stays, how many `wait` for the person, which are in as well until they
/// say, and how much of those was proved too and found no room (`over`). `adds`: all that waits was put in, and nothing taken out or changed. None where
/// nothing was kept by itself.
#[must_use]
pub fn went_in(inside: usize, over: usize, (wait, adds): (usize, bool)) -> Option<String> {
    let is = if adds { "in" } else { "done" };
    let mut said = match (inside, wait) {
        (0, _) => return None,
        (1, 0) => "1 was proved and is in.".to_string(),
        (n, 0) => format!("{n} were proved and are in."),
        (1, _) => "1 was proved and stays in.".to_string(),
        (n, _) => format!("{n} were proved and stay in."),
    };
    match wait {
        0 => {}
        // One question may hold several entries, so it is not counted as one of them.
        1 => said += &format!(" The rest is {is} too, until you say."),
        n => said += &format!(" The other {n} are {is} too, until you say."),
    }
    if over > 0 && wait > 0 {
        let were = if over == 1 { "was" } else { "were" };
        said +=
            &format!(" Of that, {over} {were} proved as well: a run keeps {} at most by itself.", proven_alone::MOST);
    }
    Some(said)
}

/// What its Undo is called: how many it is of, for those that wait are in as well.
#[must_use]
pub fn undoes(inside: usize) -> String {
    if inside == 1 { "Undo the proved one".to_string() } else { format!("Undo the {inside} proved") }
}

/// What came of taking out again what went in by itself: how many are `out`, those that are `another` by now, and what could not be done.
#[must_use]
pub fn went_out(out: usize, another: &[String], failed: &[String]) -> String {
    let mut said = if out == 0 { "None was taken out.".to_string() } else { format!("{out} taken out again.") };
    if !another.is_empty() {
        let all: Vec<String> = another.iter().map(|words| reading::quote(words, 160)).collect();
        let (is, stay) = if all.len() == 1 { ("is", "it stays") } else { ("are", "they stay") };
        let (n, all) = (all.len(), all.join("; "));
        said += &format!(
            " {n} {is} not as written any more, so {stay} as {stay_as}: {all}.",
            stay_as = if n == 1 { "it is" } else { "they are" }
        );
    }
    for why in failed {
        said += &format!("\nNot done: {why}");
    }
    said
}

/// Each of the several `a` lists, as an answer to them names it: its id and the print of what was shown of it. None where one was not shown whole,
/// or `a` is one by itself.
#[must_use]
pub fn listed(a: &Ask) -> Option<Vec<(String, String)>> {
    let one = |a: &Ask| Some((a.question.as_ref()?.id.clone(), print_ask(a)?));
    if a.parts.is_empty() { None } else { a.parts.iter().map(one).collect() }
}

/// A question of the tray as the phone is shown it: everything that is on its screen, and the change as data beneath it. None for one that is not
/// shown whole.
#[must_use]
pub fn print_ask(a: &Ask) -> Option<String> {
    let own: Vec<String> = match listed(a) {
        Some(all) => all.into_iter().map(|(id, print)| format!("{id}/{print}")).collect(),
        None => vec![a.question.as_ref()?.print()],
    };
    let title = Some(&a.title).filter(|title| !title.is_empty());
    let parts = [&a.deck, &a.deck_name].into_iter().chain(&own).chain([&a.change]).chain(title).chain(&a.earlier);
    let parts: Vec<String> = parts.map(|part| format!("{}:{part}", part.len())).collect();
    Some(sha256::hex_text(&parts.concat()))
}
