//! `core/ai/crew/CrewEnds.kt`: why a crew's work ended, in words for the diagnostic log and a note: names and reasons only.
//!
//! Parity lane: `crew-words`.

use super::crew_fold::{CrewSnapshot, TaskState, TaskView};
use crate::ai::web::one_line;
use crate::kotlin;

/// `CrewEnds.WHY_MAX`: the longest reason kept.
pub const WHY_MAX: usize = 240;

/// `CrewEnds.taskLine(crew, t, provider, model)`: one task's end; the served model wins over the setting.
#[must_use]
pub fn task_line(crew: &str, t: &TaskView, provider: &str, model: &str) -> String {
    let ran = [t.served.as_str(), &t.model, model].into_iter().find(|m| !kotlin::is_blank(m)).unwrap_or("its default");
    let provider = if kotlin::is_blank(provider) { "?" } else { provider };
    let why = kotlin::trim(&t.why);
    // A task's reason may be a model's words: quoted, one line.
    let why = if why.is_empty() { String::new() } else { format!(": {}", one_line::quoted(why, WHY_MAX)) };
    format!(
        "crew {crew} \u{b7} task {} ({}) on {provider} \u{b7} {} \u{b7} {}{why}",
        t.id,
        t.role,
        one_line::of(ran, one_line::MAX, false),
        t.state.word()
    )
}

/// `CrewEnds.stopped(s)`: why the crew stopped short of finishing; none when every task is done.
#[must_use]
pub fn stopped(s: &CrewSnapshot) -> Option<String> {
    if s.limit.is_some() {
        return s.limit.clone();
    }
    let mut short =
        s.tasks.iter().filter(|t| matches!(t.state, TaskState::Failed | TaskState::Cancelled | TaskState::Stopped));
    let first = short.next()?;
    let why = kotlin::trim(&first.why);
    let why = if why.is_empty() { first.state.word().to_string() } else { one_line::quoted(why, WHY_MAX) };
    let more = short.count();
    let more = if more > 0 { format!(" (and {more} more)") } else { String::new() };
    Some(format!("{} {} {}: {why}{more}", first.role, first.id, first.state.word()))
}

/// `CrewEnds.crewLine(crew, s)`: the crew's own end, its tasks counted by state.
#[must_use]
pub fn crew_line(crew: &str, s: &CrewSnapshot) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for t in &s.tasks {
        match counts.iter_mut().find(|(word, _)| *word == t.state.word()) {
            Some((_, n)) => *n += 1,
            None => counts.push((t.state.word(), 1)),
        }
    }
    let how = stopped(s).map_or_else(|| "finished".to_string(), |why| format!("stopped: {why}"));
    let counts: Vec<String> = counts.iter().map(|(word, n)| format!("{n} {word}")).collect();
    let tasks = if counts.is_empty() { String::new() } else { format!(" \u{b7} tasks {}", counts.join(", ")) };
    format!("crew {crew} {how}{tasks}")
}
