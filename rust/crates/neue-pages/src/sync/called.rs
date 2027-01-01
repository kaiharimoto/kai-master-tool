//! What a file that travels is to the person: what is said of one is said of the thing, by the name they gave it, and never by where it lies
//! (B1752).

use std::collections::HashMap;

use neue_core::ai::memory::ai_memory::safe_id;

use crate::library::{self, named};
use crate::shell::App;
use crate::webs::Webs;

/// What `path` is.
pub(super) fn called(app: &App, path: &str) -> String {
    let (folder, rest) = path.split_once('/').unwrap_or(("", path));
    let names = library::names(app);
    match folder {
        "webs" => web(app, rest),
        "ai" => of_ais(rest, &names),
        "duel" => of_the_duel(rest, &names),
        "effects" => of_effects(rest, &names),
        "present" => "A presentation".to_string(),
        "world" => "A file of Ai's World".to_string(),
        "art" => "Your own picture of a card".to_string(),
        "deckversions" => of(&names, "An earlier version", first(rest)),
        "shootout" => of(&names, "The Shootout", first(rest)),
        "decks" => of(&names, "A deck", first(rest)),
        _ if path == super::window::PREP => "Prep".to_string(),
        _ => "The settings".to_string(),
    }
}

fn web(app: &App, rest: &str) -> String {
    let id = first(rest);
    let web = app.held::<Webs>().and_then(|webs| webs.library().webs.iter().find(|web| web.id == id));
    web.map_or_else(|| "A web".to_string(), |web| format!("The web \u{201c}{}\u{201d}", named(&web.name)))
}

/// A file of Ai's folder, `rest` below it.
fn of_ais(rest: &str, names: &HashMap<String, String>) -> String {
    if rest == "SOUL.md" {
        return "Ai's voice".to_string();
    }
    let (folder, rest) = rest.split_once('/').unwrap_or(("", rest));
    let deck = first(rest);
    match folder {
        "skills" => format!("Ai's skill \u{201c}{deck}\u{201d}"),
        "sessions" => "A conversation with Ai".to_string(),
        "proposals" => of(names, "What Ai proposes for the cards", deck),
        "seminars" => of(names, "A seminar", deck),
        "guides" | "guide-recovery" => of(names, "The guide", deck),
        "playbooks" => of(names, "The playbook", deck),
        "reports" => of(names, "A Fine Tuning report", deck),
        "goals" => of(names, "The list of goals", deck),
        "nights" => of(names, "The report of a night", deck),
        "code" => of(names, "A piece of Ai's own code", deck),
        "crewhistory" => "The record of a finished crew".to_string(),
        "replays" => "One of your DuelingBook replays".to_string(),
        "images" => "A picture shown to Ai".to_string(),
        _ => "Something Ai keeps".to_string(),
    }
}

fn of_the_duel(rest: &str, names: &HashMap<String, String>) -> String {
    let (folder, rest) = rest.split_once('/').unwrap_or(("", rest));
    match (folder, rest) {
        ("", "rulings.json") => "The table's list of house rulings".to_string(),
        ("", "ladder.json") | ("search", _) => "What the app's own players are rated".to_string(),
        ("replays", _) => "A replay".to_string(),
        ("records", _) => "The record of a duel".to_string(),
        ("combos", deck) => of(names, "The book of combos", first(deck)),
        ("coach", _) => "The review of a replay".to_string(),
        ("series", _) => "A match of two versions of a deck".to_string(),
        ("puzzles", _) => "A puzzle".to_string(),
        _ => "Something of the duel's".to_string(),
    }
}

fn of_effects(rest: &str, names: &HashMap<String, String>) -> String {
    match rest.split_once('/') {
        Some(("mapper", deck)) => of(names, "What the Gameplay Mapper holds", first(deck)),
        Some(("goldfish", deck)) => of(names, "What the goldfish came to", first(deck)),
        None if rest == "asked.json" => "The list of card effects asked for".to_string(),
        None if rest == "played.json" => "Your marks on card effects".to_string(),
        _ => "A card's effect".to_string(),
    }
}

/// The first part of a path, without an ending: most often a deck's id.
fn first(rest: &str) -> &str {
    let part = rest.split('/').next().unwrap_or(rest);
    part.split_once('.').map_or(part, |(name, _)| name)
}

/// `what`, of the deck whose files go by `id`: by its name, where it is here.
fn of(names: &HashMap<String, String>, what: &str, id: &str) -> String {
    let deck = names.iter().find(|(deck, _)| *deck == id || safe_id(deck) == id);
    deck.map_or_else(|| format!("{what} of a deck"), |(_, name)| format!("{what} of \u{201c}{}\u{201d}", named(name)))
}
