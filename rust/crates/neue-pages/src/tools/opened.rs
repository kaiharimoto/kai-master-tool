//! What is open, as Ai was last told of it (B1649). Most of its tools mean the deck that is open where they name none, and the person may open
//! another while it answers: what it then writes would go to a deck it was told nothing of. The first such call is refused, naming both, and
//! from there on Ai has been told. What it opens itself it knows.

use neue_core::ai::chat::MODE_DUEL;
use neue_core::ai::crew::scope_targets;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::question_tools;
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::stored::generated::DeckWeb;

use super::policy::{self, Judged};
use super::{Host, Talk};
use crate::shell::App;
use crate::webs::Webs;

/// Stands for whatever is open, to see whether a call is about that.
const WHATEVER: &str = "\u{0}open";
/// The actions of the app's that change the open deck.
const ACTS: [&str; 7] =
    ["SAVE", "UNDO", "REDO", "POOL_ADD", "POOL_ADD_TO_SIDE", "REMOVE_SELECTED", "GROUP_ARRANGEMENT"];
/// The tools whose answer says what is open, where they are asked of no other deck.
const SAYS: [&str; 2] = ["app_state", "get_deck"];

/// A deck or a web: its id, where it has one, and its name.
type Named = (Option<String>, String);

/// What is open in one moment: the deck on the builder, the web in view, and whose notes are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    deck: Named,
    web: Option<Named>,
    notes: Option<Named>,
}

/// What of it a call is about, where it names nothing itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum About {
    Deck,
    Web,
    Notes,
}

impl Opened {
    pub(crate) fn now(app: &mut App) -> Self {
        let web = policy::web_in_view(app, None);
        let web = web.map(|id| {
            let name = app.with(|webs: &mut Webs, _| webs.library().by_id(Some(&id)).map(DeckWeb::named));
            (Some(id), name.unwrap_or_default())
        });
        let notes = policy::scope(app).filter(|s| matches!(s.kind, MemoryKind::Deck | MemoryKind::Web));
        let notes = notes.map(|s| (Some(s.path()), s.name));
        Self { deck: (app.builder.deck_id.clone(), app.builder.named()), web, notes }
    }

    fn of(&self, about: About) -> Option<&Named> {
        match about {
            About::Deck => Some(&self.deck),
            About::Web => self.web.as_ref(),
            About::Notes => self.notes.as_ref(),
        }
    }
}

/// Whether `is` is still what `was`: a deck saved for the first time meanwhile is, by the name it had.
fn same(was: &Named, is: &Named) -> bool {
    was.0 == is.0 && (was.0.is_some() || was.1 == is.1) || was.0.is_none() && was.1 == is.1
}

/// What a write is about that names none; none for one that is about nothing open.
fn means(spec: &ToolSpec, input: &Object) -> Option<About> {
    let name = spec.name.as_str();
    let given = |key: &str| tool_spec::string(input, key).map(kotlin::trim);
    match name {
        // The one writes a file of it, and the other files a question with it.
        "export_deck" | question_tools::HOLD => return Some(About::Deck),
        "run_action" => {
            let acts = given("action").is_some_and(|a| ACTS.iter().any(|of| kotlin::equals_ignore_case(of, a)));
            return acts.then_some(About::Deck);
        }
        "memory" if given("scope") == Some("deck") => return Some(About::Notes),
        _ => {}
    }
    if !policy::writes(spec, input) {
        return None;
    }
    let targets = scope_targets::of(name, input, Some(WHATEVER), Some(WHATEVER)).unwrap_or_default();
    let is = |kind: &str| targets.iter().any(|t| *t == format!("{kind}:{WHATEVER}"));
    // One that may name a deck and does not means the open one, whatever it is declared to touch.
    let may = spec.schema.get("properties").and_then(Element::as_object).is_some_and(|p| p.get("deck_id").is_some());
    let unnamed = may && given("deck_id").is_none_or(|id| id.is_empty() || kotlin::equals_ignore_case(id, "open"));
    if is("web") {
        Some(About::Web)
    } else if is("deck") || unnamed {
        Some(About::Deck)
    } else {
        None
    }
}

fn said(of: Option<&Named>) -> String {
    match of {
        Some((Some(id), name)) if !id.contains('/') => format!("\u{201c}{name}\u{201d} (id {id})"),
        Some((_, name)) => format!("\u{201c}{name}\u{201d}"),
        None => "nothing".to_string(),
    }
}

/// The conversation on the panel whose own answer asks for `j`, outside a swarm, a duel and a run that keeps to a deck of its own.
fn asks_here<'a>(talk: &'a Talk, j: &Judged) -> Option<&'a str> {
    let c = &j.caller;
    let another = c.agent.is_some() || c.study.is_some() || c.read_back.is_some() || c.operator.is_some() || c.lab;
    let session = talk.session.as_ref().filter(|s| s.mode != MODE_DUEL && !s.pins_guide())?;
    (!another && c.about.is_none()).then_some(&session.id)
}

impl Host {
    /// Ai is told what is open with a message of `conversation`.
    pub(crate) fn told_what_is_open(&mut self, app: &mut App, conversation: &str) {
        self.talk.opened = Some((conversation.to_string(), Opened::now(app)));
    }

    /// Why `j` is refused, once: it means what is open, and that is another than Ai was last told.
    pub(super) fn opened_meanwhile(&mut self, app: &mut App, j: &Judged, spec: &ToolSpec) -> Option<String> {
        let here = asks_here(&self.talk, j)?;
        let (_, was) = self.talk.opened.as_ref().filter(|(of, _)| of == here)?;
        if self.crews.profile_of(here).is_some() {
            return None;
        }
        let about = means(spec, &j.input)?;
        let now = Opened::now(app);
        let (before, after) = (was.of(about), now.of(about));
        let stays = match (before, after) {
            (Some(was), Some(is)) => same(was, is),
            // The notes of a deck that had no id are there once it was saved.
            (None, _) => about == About::Notes && same(&was.deck, &now.deck) || after.is_none(),
            (Some(_), None) => false,
        };
        if stays {
            return None;
        }
        let what = if about == About::Web { "web" } else { "deck" };
        let why = format!(
            "Nothing was done: the person opened something else while you were answering. The last {what} you were told of is {}, and {} is \
             open now. If you mean the one that is open, ask for this again. If you mean the other, name it by its id where the tool takes \
             one, or tell the person: what they opened is not yours to change for it.",
            said(before),
            said(after)
        );
        self.talk.opened = Some((here.to_string(), now));
        Some(why)
    }

    /// What `j` itself opened, and what its answer says is open, Ai knows: `before` is how it stood as the tool began.
    pub(super) fn knows_what_it_opened(&mut self, app: &mut App, j: &Judged, before: &Opened) {
        let Some(here) = asks_here(&self.talk, j).map(str::to_string) else { return };
        let Some((of, was)) = &mut self.talk.opened else { return };
        if *of != here {
            return;
        }
        let now = Opened::now(app);
        let asked = tool_spec::string(&j.input, "deck_id").is_some();
        if SAYS.contains(&j.call.name.as_str()) && !asked {
            *was = now;
            return;
        }
        if now.deck != before.deck {
            was.deck = now.deck;
        }
        if now.web != before.web {
            was.web = now.web;
        }
        if now.notes != before.notes {
            was.notes = now.notes;
        }
    }
}

#[cfg(test)]
mod tests {
    use neue_core::ai::ai_tools;
    use neue_core::json;

    use super::*;

    #[test]
    fn what_goes_by_the_open_deck_is_known() {
        let of = |name: &str, input: &str| {
            let Ok(Element::Object(input)) = json::parse(input) else { panic!("{input}") };
            means(ai_tools::named(name).expect("a tool"), &input)
        };
        for (name, input) in [
            ("edit_deck", "{}"),
            ("save_deck", "{}"),
            ("export_deck", "{}"),
            ("playbook_write", r#"{"deck_id":"open"}"#),
            ("set_siding_plan", r#"{"deck_id":" "}"#),
            ("log_game", "{}"),
            ("hold_question", "{}"),
            ("memory", r#"{"action":"add","scope":"guide"}"#),
            ("run_action", r#"{"action":"undo"}"#),
        ] {
            assert!(of(name, input) == Some(About::Deck), "{name} {input}");
        }
        assert!(of("memory", r#"{"action":"add","scope":"deck"}"#) == Some(About::Notes));
        assert!(of("set_web_notes", "{}") == Some(About::Web));
        // What names its own, writes of nobody's deck, or only reads.
        for (name, input) in [
            ("playbook_write", r#"{"deck_id":"d-1"}"#),
            ("set_web_notes", r#"{"web_id":"w-1"}"#),
            ("memory", r#"{"action":"add","scope":"user"}"#),
            ("new_deck", "{}"),
            ("get_deck", "{}"),
            ("hand_odds", "{}"),
            ("run_action", r#"{"action":"GO_DECKS"}"#),
        ] {
            assert!(of(name, input).is_none(), "{name} {input}");
        }
    }
}
