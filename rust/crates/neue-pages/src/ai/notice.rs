//! What a phone's notification says of Ai: what it does while the app is out of sight, and that it answered (`WorkNotice`, as
//! `AiState` and `finish` ask it). The window reads both, and puts them where the system shows them.

use neue_core::ai::chat::{AiSession, ChatTurn, MODE_DUEL, Role};
use neue_core::ai::work_notice;
use neue_core::kotlin;

use super::AiState;
use crate::menus::Ask;
use crate::pages::duel::{ai_name, as_the_log_says};
use crate::shell::{App, Note};
use crate::tools::units;

/// While it answers: the notification's title, and what it is doing.
pub fn at_work(app: &App) -> Option<(String, String)> {
    let ai = app.held::<AiState>().filter(|ai| ai.running())?;
    Some(work_notice::working(ai_name(app), ai.doing()))
}

/// What is said on coming back to an answer that ended with nobody looking, where Android told nobody: once, until notifications are on
/// again and off once more.
pub fn untold(app: &mut App) {
    let words = format!(
        "{} finished while you were away. Android could not tell you: Neue's notifications are off.",
        ai_name(app)
    );
    app.notes.say(Note::new(words).with("Turn on", |app| app.asked.push(Ask::NoticeLeave)).lasting(12_000));
}

/// The end of an answer nobody has been told of: the title, and its first line or what stopped it. Said once.
pub fn answered(app: &mut App) -> Option<(String, String)> {
    app.held::<AiState>().filter(|ai| ai.ended.is_some())?;
    let ended = app.with(|ai: &mut AiState, _| ai.ended.take())?;
    Some(work_notice::answered(ai_name(app), ended.said.as_deref(), ended.problem.as_deref()))
}

/// An answer that ended by itself.
pub(super) struct Ended {
    said: Option<String>,
    problem: Option<String>,
}

impl Ended {
    /// At its own table it says no more there than the log writes of its words (`firstLineOf`).
    pub(super) fn of(app: &mut App, session: Option<&AiSession>, problem: Option<&str>) -> Self {
        let said = session.and_then(|s| {
            let words = answer(s)?;
            Some(first_line(&if s.mode == MODE_DUEL { as_the_log_says(app, words) } else { words }))
        });
        Self { said, problem: problem.map(str::to_string) }
    }
}

/// The first line of the last answer in the conversation on show, which an emulator's walk looks for on the page.
pub fn last_answer(app: &App) -> Option<String> {
    last_line(app.held::<AiState>()?.session()?)
}

/// `AiSession.answer()`: Ai's last words since anybody spoke to it: none where its answer had none, never the answer before that.
pub(super) fn answer(session: &AiSession) -> Option<String> {
    let since = session.turns.iter().rev().take_while(|t| t.role == Role::Assistant || t.is_tool_results());
    since.filter(|t| t.role == Role::Assistant).map(ChatTurn::text).find(|words| !kotlin::is_blank(words))
}

fn last_line(session: &AiSession) -> Option<String> {
    answer(session).map(|words| first_line(&words))
}

/// `AiState.firstLine(text)`: a reply's first line in plain words, with no markdown and no card's brackets.
fn first_line(text: &str) -> String {
    let plain = |line: &str| {
        let line = kotlin::trim(line).trim_start_matches(['#', '-', '*', '>', ' ']);
        let line = ["[[", "]]", "**", "`"].iter().fold(line.to_string(), |line, mark| line.replace(mark, ""));
        kotlin::trim(&line).to_string()
    };
    let first = kotlin::lines(text).into_iter().map(plain).find(|line| !line.is_empty() && !line.starts_with('|'));
    units(&first.unwrap_or_default(), 160)
}

#[cfg(test)]
mod tests {
    use super::first_line;

    #[test]
    fn a_replys_first_line_is_plain_words() {
        assert_eq!(
            first_line("\n| a | b |\n## **Play** [[Made-up Lantern]] `first`\nThen"),
            "Play Made-up Lantern first"
        );
        assert_eq!((first_line(""), first_line(&"a".repeat(200)).len()), (String::new(), 160));
    }
}
