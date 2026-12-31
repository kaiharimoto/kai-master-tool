//! What a crew is told here that Kotlin's was not, for the tests held to Kotlin's own recordings: the question tray's tools and
//! sentences are left out of what is compared, each by its name, so that anything else that differs still falls.

/// The tools only this app has, the tray's offered to a crew's own conversation and to its agents, and a draft of a rule to the first
/// alone. Each is left out once.
pub const TOOLS: [&str; 3] = ["hold_question", "held_questions", "rule_draft"];
/// What an agent's brief says of the tray, and what Kotlin's says there.
pub const SAID: [(&str, &str); 2] = [
    (" What only the person can settle goes in hold_question first.\n", "\n"),
    ("- Never guess: what only the person can settle goes in hold_question, and you go on without it.\n", ""),
];

/// A brief as Kotlin says it, and which of [`SAID`] was in it.
pub fn as_kotlin_says(brief: &str) -> (String, Vec<&'static str>) {
    let mut said = brief.to_string();
    let mut found = Vec::new();
    for (here, kotlins) in SAID {
        if said.contains(here) {
            said = said.replacen(here, kotlins, 1);
            found.push(here);
        }
    }
    (said, found)
}
