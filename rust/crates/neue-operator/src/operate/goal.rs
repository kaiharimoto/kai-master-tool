//! `desk_goal`: a deck's goals read, set and steered for the person, in Claude's own name ([`goal_seat`], over the record of improvement 127).
//!
//! Every change is made on the window's thread, as Ai's are. A goal of the person's is theirs, and nothing here calls one reached.

use neue_core::ai::goal::record::{self, Wanted};
use neue_core::ai::tool_spec;
use neue_core::ai::web::one_line;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::goal_seat::{self, Said};
use neue_pages::goals;

use super::{Operated, late, trimmed};
use crate::center::Center;

/// A deck's name in a line.
const NAME: usize = 80;

impl Center {
    pub(super) fn goal(&self, input: &Object) -> Operated {
        let op = trimmed(input, "op").ok_or("op is required.")?.to_string();
        if !["read", "set", "say", "drop", "again"].contains(&op.as_str()) {
            return Err(format!("No op {op}."));
        }
        for key in ["words", "why"] {
            if trimmed(input, key).is_some_and(|said| kotlin::length(said) > record::WORDS_MAX) {
                return Err(format!("At most {} characters of {key}.", record::WORDS_MAX));
            }
        }
        let (deck, name) = self.saved_deck(input)?;
        if op == "read" {
            let book = self.window().does(move |host| goals::book(&host.app, &deck)).map_err(late)??;
            return Ok(goal_seat::lines(&name, &book));
        }
        let now = self.at();
        let given = trimmed(input, "goal").map(str::to_string);
        let id = match (op.as_str(), given) {
            ("set", _) => format!("claude:{now}"),
            (_, Some(id)) => id,
            _ => return Err(format!("{op} needs a goal (op read lists them).")),
        };
        let said = |key: &str| trimmed(input, key).map(str::to_string);
        let proves = tool_spec::objects(input, "proves");
        let says = Said {
            words: said("words"),
            why: said("why"),
            proves: (!proves.is_empty()).then(|| proves.into_iter().map(wanted).collect()),
        };
        let (of, what) = (id.clone(), op.clone());
        let done = self.window().does(move |host| {
            goals::changed_at_the_desk(&mut host.app, &deck, |book, parts, print| match what.as_str() {
                "set" => goal_seat::set(book, &of, &says, parts, now),
                "say" => goal_seat::say(book, &of, &says, parts, now),
                "drop" => goal_seat::drop(book, &of, says.why.as_deref().unwrap_or_default(), print, now),
                _ => goal_seat::again(book, &of, now),
            })
        });
        let book = done.map_err(late)??;
        let words = book.goals.get(&id).map(|g| one_line::quoted(&g.words, NAME)).unwrap_or_default();
        let on = one_line::quoted(&name, NAME);
        let (did, then) = match op.as_str() {
            "set" => (
                "set a goal",
                "An Overnight crew on this deck works on it, after the owner's own and those set before it.",
            ),
            "say" => ("said more of a goal", "A run that works on it goes by this from its next answer on."),
            "drop" => (
                "put a goal aside",
                "A run that worked on it goes on to the next after its answer. op again takes it up again.",
            ),
            _ => ("took a goal up again", "What was tried for it stays, and counts no more against it."),
        };
        self.shows("a goal", format!("Claude {did} for {name}: {words}"));
        Ok(format!("You {did} for {on}: {id}, {words}. {then}"))
    }
}

fn wanted(o: &Object) -> Wanted {
    let said = |key: &str| tool_spec::string(o, key).unwrap_or_default().to_string();
    Wanted { kind: said("kind"), of: said("about"), count: tool_spec::int(o, "count").unwrap_or(1) }
}
