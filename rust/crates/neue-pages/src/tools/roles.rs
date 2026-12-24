//! What a crew's agents may be, and the packages of code Ai wrote for a deck, listed (`AiCrewTools`' `agent_roles` and
//! `AiCodeTools`' `code_list`). Starting an agent comes with the crews (R6.7d); a package is proposed, admitted and run by [`super::code`].

use neue_core::ai::code::{code_package, code_tools};
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::kotlin;

use super::{Answer, Desk, Group, Reply, files};
use crate::shell::App;

/// `agent_roles` and `code_list`.
pub(super) struct Roles;

impl Group for Roles {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        match name {
            "agent_roles" => {
                let crew = desk.caller.agent.is_some() || desk.talk.session.is_some();
                Some(if crew { roles() } else { Answer::fail(NO_CONVERSATION) }.into())
            }
            "code_list" => {
                let app = &*desk.app;
                let named = tool_spec::string(i, "deck_id").filter(|id| !kotlin::is_blank(id) && *id != "open");
                let Some(id) = named.or(app.builder.deck_id.as_deref()) else {
                    let why = "The builder's deck is not saved yet: a code library belongs to a saved deck.";
                    return Some(Answer::fail(why).into());
                };
                Some(packages(app, id).into())
            }
            _ => None,
        }
    }
}

const NO_CONVERSATION: &str = "Agents belong to a conversation: there is none yet.";

fn roles() -> Answer {
    let one = |r: &AgentRole| {
        let mut tools = r.tools.clone();
        tools.sort_by(|a, b| kotlin::compare(a, b));
        tools.dedup();
        let starts = if r.spawns.is_empty() { "none".to_string() } else { r.spawns.join(", ") };
        format!(
            "{}: {} Rounds: {} by default, at most {}. Starts agents: {starts}. Tools: {}.",
            r.name,
            r.summary,
            r.steps,
            r.most_steps,
            tools.join(", ")
        )
    };
    let each = agent_role::all().iter().map(one).collect::<Vec<_>>().join("\n\n");
    let said = format!(
        "{each}\n\nagent:<name>: an agent package of the open deck's code library (code_list lists them), admitted on this \
         device \u{2014} it only looks, with the tools and packages its recipe names."
    );
    Answer::ok(said, "Read the roles")
}

/// `CodeLibrary.list(deck)`: each package in use, what it is, and whether this device admitted that exact file.
fn packages(app: &App, deck: &str) -> Answer {
    let Some(manifest) = code_package::read_manifest(files::read(app, &code_package::manifest(deck)).as_deref()) else {
        return Answer::fail("The library's manifest could not be read.");
    };
    if manifest.in_use.0.is_empty() {
        return Answer::ok("This deck has no code yet: code_propose admits a package.", "No code yet");
    }
    let here = code_tools::read_admitted(files::read(app, &code_tools::admitted_path(deck)).as_deref());
    let mut in_use: Vec<(&String, &i32)> = manifest.in_use.0.iter().map(|(name, v)| (name, v)).collect();
    in_use.sort_by(|a, b| kotlin::compare(a.0, b.0));
    let row = |(name, version): &(&String, &i32)| {
        let text = files::read(app, &code_package::version(deck, name, **version));
        let state = match text.as_ref().map(|text| code_tools::admitted_here(&here, text)) {
            None => "file not here yet".to_string(),
            Some(Some(admission)) => format!("admitted here{}", admission.same_model_words()),
            Some(None) => "not admitted here yet (code_admit admits it)".to_string(),
        };
        let p = text.and_then(|text| code_package::read(Some(&text)));
        let (kind, summary) = p.map_or(("?".into(), String::new()), |p| (p.kind, p.summary));
        format!("{name}@{version} \u{2014} {kind}: {summary} ({state})")
    };
    let rows: Vec<String> = in_use.iter().map(row).collect();
    Answer::ok(rows.join("\n"), format!("{} packages", rows.len()))
}
