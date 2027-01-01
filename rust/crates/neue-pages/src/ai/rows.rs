//! A conversation as the rows it is drawn in (`AiChat.kt`'s `rows` and `joinSteps`): the person's words, Ai's, and a line for
//! each thing Ai did.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::chat::{AiSession, Image, Part, Role};
use neue_core::ai::check::fact_check::{self, Check};
use neue_core::ai::crew::{crew_carry_on, schedules};
use neue_core::ai::operator_words;
use neue_core::ai::proposals::proposals::{self, Proposal};
use neue_core::ai::text::chat_markdown::{self, Block};
use neue_core::duel::ai::cue;
use neue_core::duel::effects::fx_asks::FxOffer;
use neue_core::kotlin;

use crate::tools::CHANGED_NOTHING;

/// Who a message on the person's side of the page is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// The person.
    You,
    /// The person, while Ai worked, read where it stands.
    Queued,
    /// Claude at the desk, for the person: never their words.
    Claude,
}

/// An answer: its words, what they are read as, and what a check of it found.
#[derive(Debug, Clone)]
pub struct Reply {
    /// Its words, as the model wrote them.
    pub text: String,
    /// What the check of it found.
    pub check: Option<Check>,
    /// Its place among the conversation's turns.
    pub turn: usize,
    blocks: OnceCell<Rc<Vec<Block>>>,
    named: OnceCell<Rc<Vec<String>>>,
}

impl Reply {
    pub(super) fn new(text: String, check: Option<Check>, turn: usize) -> Self {
        Reply { text, check, turn, blocks: OnceCell::new(), named: OnceCell::new() }
    }

    /// Its blocks, read the first time it is drawn.
    pub fn blocks(&self) -> Rc<Vec<Block>> {
        Rc::clone(self.blocks.get_or_init(|| Rc::new(chat_markdown::parse(&self.text, false))))
    }

    /// The cards it names, in order.
    pub fn named(&self) -> Rc<Vec<String>> {
        Rc::clone(self.named.get_or_init(|| Rc::new(chat_markdown::cards(&self.text))))
    }
}

impl PartialEq for Reply {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.check == other.check
    }
}

impl Entry {
    /// The pictures of a message of the person's.
    pub(super) fn pictures(&self) -> &[Image] {
        match self {
            Entry::Person { images, .. } => images,
            _ => &[],
        }
    }
}

/// One thing drawn in the conversation (`Entry`).
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// Words on the person's side.
    Person {
        /// What they say.
        text: String,
        /// What they showed.
        images: Vec<Image>,
        /// Whose they are.
        who: Who,
    },
    /// Ai's words.
    Reply(Reply),
    /// What Ai did.
    Line {
        /// In words.
        summary: String,
        /// Whether it failed.
        is_error: bool,
        /// A change to the deck: how many after it in the conversation are said alike.
        change: Option<usize>,
    },
    /// What it thought.
    Thought(String),
    /// A change to the deck, proposed (`deck_propose`).
    Proposed(Box<Proposal>),
    /// Cards whose effects it offers to write (`fx_request`).
    Request(Box<FxOffer>),
    /// Where the summary begins: what is above is sent as it, not as itself.
    Summarized {
        /// The summary.
        summary: String,
        /// Whether it is an earlier conversation's.
        carried: bool,
    },
}

fn line(summary: String, is_error: bool) -> Entry {
    Entry::Line { summary, is_error, change: None }
}

/// What the tool called `name` did, in a line; a change to the deck is known for one.
fn deed(name: &str, summary: &str, is_error: bool) -> Entry {
    let words = if kotlin::is_blank(summary) { name } else { summary }.to_string();
    let edits = name.strip_prefix("mcp__neue__").unwrap_or(name) == "edit_deck";
    let change = (edits && !is_error && words != CHANGED_NOTHING).then_some(0);
    Entry::Line { summary: words, is_error, change }
}

/// What a tool answered, as a row: the card of an offer or a proposal where it holds one, else its line.
fn answered(name: &str, content: &str, summary: &str, is_error: bool) -> Entry {
    let offer = name == "fx_request" && !is_error;
    if let Some(offer) = offer.then(|| FxOffer::read(content)).flatten() {
        return Entry::Request(Box::new(offer));
    }
    let proposal = name.strip_prefix("mcp__neue__").unwrap_or(name) == "deck_propose" && !is_error;
    if let Some(p) = proposal.then(|| proposals::read(content)).flatten() {
        return Entry::Proposed(Box::new(p));
    }
    deed(name, summary, is_error)
}

/// The conversation as its rows.
pub fn rows(session: &AiSession) -> Vec<Entry> {
    let mut out = Vec::new();
    let summary = || session.summary.clone();
    let summarized = usize::try_from(session.summarized).unwrap_or(0);
    let told = !kotlin::is_blank(&session.summary);
    if session.carried_from.is_some() && told {
        out.push(Entry::Summarized { summary: summary(), carried: true });
    }
    for (i, turn) in session.turns.iter().enumerate() {
        if i == summarized && summarized > 0 && told {
            out.push(Entry::Summarized { summary: summary(), carried: false });
        }
        let text = turn.text();
        if turn.role == Role::Assistant {
            for part in &turn.parts {
                if let Part::Reasoning(of) = part {
                    out.push(Entry::Thought(of.text.clone()));
                }
            }
            for part in &turn.parts {
                if let Part::Activity(of) = part {
                    out.push(deed(&of.name, &of.summary, of.is_error));
                }
            }
            if !kotlin::is_blank(&text) {
                let check = session.checks.iter().rev().find(|c| usize::try_from(c.turn) == Ok(i)).cloned();
                out.push(Entry::Reply(Reply::new(text, check, i)));
            }
            continue;
        }
        let person = |text: &str, who: Who| Entry::Person { text: text.to_string(), images: Vec::new(), who };
        if turn.is_tool_results() {
            // The person's words read with these results stand after them, below.
            out.extend(turn.tool_results().iter().map(|r| answered(&r.name, &r.content, &r.summary, r.is_error)));
        } else if turn.has_queued() {
            // Below, too.
        } else if turn.by == crew_carry_on::BY {
            // The app's line, never the person's words, and so is a brief its clock put in.
            out.push(line(format!("The app: {}", text.strip_prefix(crew_carry_on::LEAD).unwrap_or(&text)), false));
        } else if turn.by == cue::BY {
            out.push(line(format!("The app: {text}"), false));
        } else if turn.by == schedules::BY {
            out.push(line(format!("Scheduled: {text}"), false));
        } else if turn.by == operator_words::BY {
            if !kotlin::is_blank(&text) {
                out.push(person(text.strip_prefix(operator_words::LEAD).unwrap_or(&text), Who::Claude));
            }
        } else if !kotlin::is_blank(&text) || !turn.images().is_empty() {
            let images = turn.images().into_iter().cloned().collect();
            out.push(Entry::Person { text, images, who: Who::You });
        }
        if turn.has_queued() {
            out.extend(turn.person_words().iter().map(|words| person(words, Who::Queued)));
        }
    }
    let mut alike: HashMap<String, usize> = HashMap::new();
    for row in out.iter_mut().rev() {
        if let Entry::Line { summary, change: Some(later), .. } = row {
            let seen = alike.entry(summary.clone()).or_default();
            *later = *seen;
            *seen += 1;
        }
    }
    join_steps(out)
}

/// Steps that went well, one after another, on one line; a failed one stands alone, and a change to the deck, which has its Undo.
fn join_steps(rows: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for row in rows {
        if let (
            Entry::Line { summary: more, is_error: false, change: None },
            Some(Entry::Line { summary, is_error: false, change: None }),
        ) = (&row, out.last_mut())
        {
            summary.push_str(" \u{b7} ");
            summary.push_str(more);
        } else {
            out.push(row);
        }
    }
    out
}

/// `FactCheck.summary(check, against)`: the line under a checked answer.
pub fn check_line(check: &Check, against: &str) -> String {
    fact_check::summary(check, against)
}
