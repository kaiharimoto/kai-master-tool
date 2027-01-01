//! Ai's side of the duel's conversation as the log beside the table shows it (`aiLines`, `NeueTableAi`): what it said, its
//! hidden cards put as "a card", and, with Thinking on, how it thought and what it did.

use neue_core::ai::chat::{Part, Role};
use neue_core::ai::check::fact_check::{self, Check, Claim};
use neue_core::duel::ai::secrets::Redacted;
use neue_core::kotlin;
use neue_core::stored::generated::AiPrefs;
use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use super::answer::Sheet;
use super::rows::Reply;
use super::state::AiState;
use super::talk::Talk;
use crate::shell::App;

/// A line of Ai's in the log.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Said {
    /// What it said, as the person may read it.
    Reply(Reply),
    /// How it thought; or its words as it wrote them, where they named a card nobody showed the person.
    Thought { text: String, live: bool },
    /// What it did.
    Did { summary: String, is_error: bool },
    /// The check of what it just said.
    Checked { check: Check, turn: usize },
    /// The person's words that were queued while it worked, which reach the log only here.
    Queued(String),
}

/// Where the log's checks are opened by, past every row of the panel's own.
const PAST: usize = 1 << 24;

/// What a press on a thought of the log's says after its own beginning, before the thought.
pub(super) const LOG: &str = "log:";

/// `aiLines`: what the conversation says, each with when.
pub(crate) fn lines(
    ai: &AiState,
    prefs: &AiPrefs,
    thinking: bool,
    redact: &dyn Fn(&str) -> Redacted,
) -> Vec<(i64, Said)> {
    let Some(session) = ai.session() else { return Vec::new() };
    let unchecked = ai.not_checked(prefs);
    let mut out = Vec::new();
    for (i, turn) in session.turns.iter().enumerate() {
        let mut say = |said: Said| out.push((turn.at, said));
        let did = |summary: &str, name: &str, is_error: bool| Said::Did {
            summary: if kotlin::is_blank(summary) { name } else { summary }.to_string(),
            is_error,
        };
        if turn.role == Role::User {
            if turn.is_tool_results() {
                if thinking {
                    turn.tool_results().iter().for_each(|r| say(did(&r.summary, &r.name, r.is_error)));
                }
                turn.person_words().into_iter().for_each(|words| say(Said::Queued(words)));
            } else if turn.has_queued() {
                // Otherwise the person's words are in the log already, as they said them.
                Some(turn.person_text())
                    .filter(|t| !kotlin::is_blank(t))
                    .into_iter()
                    .for_each(|t| say(Said::Queued(t)));
            }
            continue;
        }
        if thinking {
            for part in &turn.parts {
                if let Part::Reasoning(of) = part {
                    say(Said::Thought { text: of.text.clone(), live: false });
                }
            }
            for part in &turn.parts {
                if let Part::Activity(of) = part {
                    say(did(&of.summary, &of.name, of.is_error));
                }
            }
        }
        let text = turn.text();
        if kotlin::is_blank(&text) {
            continue;
        }
        let shown = redact(&text);
        if shown.changed() && thinking {
            say(Said::Thought { text: format!("Private \u{2014} as written: {text}"), live: false });
        }
        say(Said::Reply(Reply::new(shown.text, None, i)));
        if let Some(check) =
            session.checks.iter().rev().chain(unchecked.iter()).find(|c| usize::try_from(c.turn) == Ok(i))
        {
            let put = |claim: &Claim| Claim {
                claim: redact(&claim.claim).text,
                correction: redact(&claim.correction).text,
                ..claim.clone()
            };
            let check = Check { claims: check.claims.iter().map(put).collect(), ..check.clone() };
            say(Said::Checked { check, turn: i });
        }
    }
    out
}

/// What is arriving now, under the log's last line.
pub(crate) fn arriving(ai: &AiState, thinking: bool, redact: &dyn Fn(&str) -> String) -> Vec<Said> {
    let live = &ai.live;
    let mut out = Vec::new();
    if thinking {
        if !kotlin::is_blank(&live.reasoning) {
            out.push(Said::Thought { text: live.reasoning.clone(), live: true });
        }
        out.extend(live.activity.iter().map(|did| Said::Did {
            summary: if kotlin::is_blank(&did.summary) { did.name.clone() } else { did.summary.clone() },
            is_error: did.is_error,
        }));
    }
    if !live.written.is_empty() {
        out.push(Said::Reply(Reply::new(redact(&live.written), None, usize::MAX)));
    }
    out
}

/// How much of it there is, by which a reader at the log's end follows it.
pub(crate) fn arrived(ai: &AiState) -> usize {
    kotlin::length(&ai.live.written) / 120
}

/// What it is doing, in words; and what it waits on, when it says.
pub(crate) fn doing(ai: &AiState) -> Option<String> {
    ai.live.working.clone().or_else(|| ai.live.status.clone())
}

fn talk<T>(kit: &Kit, app: &App, ai: &AiState, width: i32, draws: impl FnOnce(&Talk<'_>) -> T) -> T {
    let sheet = Sheet {
        kit,
        pool: &app.builder.cards,
        names: &ai.names,
        faces: &app.faces,
        corner: &|card| app.builder.listed(card),
        phone: app.builder.form.phone(),
        pictured: false,
    };
    draws(&Talk { sheet, ai, app, width })
}

/// Its still mark, which says who it is.
pub(crate) fn mark(kit: &Kit, app: &App) -> Node {
    super::face::mark(kit, app, 18.0, app.assistant())
}

/// A line of Ai's drawn, `width` pixels wide.
pub(crate) fn draw(kit: &Kit, app: &App, said: &Said, width: i32) -> Node {
    let Some(ai) = app.held::<AiState>() else { return Node::space() };
    talk(kit, app, ai, width, |talk| match said {
        Said::Reply(reply) => talk.reply_in("log", PAST, reply),
        Said::Thought { text, live } => talk.thought(text, &format!("{LOG}{}", super::talk::thought_key(text)), *live),
        Said::Did { summary, is_error } => talk.did(summary, *is_error),
        Said::Checked { check, turn } => talk.check(PAST + turn, check, fact_check::AGAINST_TABLE),
        Said::Queued(words) => kit.words(words, false, false),
    })
}

/// Whether what is folded or opened by hand sets a line another way: by what its height is kept.
pub(crate) fn opened(app: &App, said: &Said) -> bool {
    let Some(ai) = app.held::<AiState>() else { return false };
    match said {
        Said::Thought { text, live } => super::talk::unfolded(ai, app, text, *live),
        Said::Checked { turn, .. } => ai.opened.contains(&(PAST + turn)),
        _ => false,
    }
}

/// The question Ai waits on, its first answers numbered for the digit keys.
pub(crate) fn question(kit: &Kit, app: &App, width: i32) -> Option<Node> {
    let ai = app.held::<AiState>()?;
    let ask = ai.asks.as_ref()?;
    Some(talk(kit, app, ai, width, |talk| talk.asks(ask, kit.has_keys())))
}
