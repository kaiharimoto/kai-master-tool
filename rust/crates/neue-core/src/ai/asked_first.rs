//! What a call that waits for the person's yes would do, as its card says it: a line for each thing it was given.
//!
//! The yes is to what was shown, so **nothing it was given is left unsaid**: what has words of its own here has them, and all the rest is said by the
//! name the tool has for it. What somebody else wrote stands between the app's quotation marks. What is long is shown by its beginning and its end, with
//! how long it is; a key of the person's is held back, and that is said too.
//!
//! Held by `tests/asked_first.rs`: no Kotlin came before it.

use crate::ai::ai_settings;
use crate::ai::questions::reading;
use crate::ai::web::one_line;
use crate::ai::withheld;
use crate::ai::{text_of, units};
use crate::json::{self, Element, Object};
use crate::kotlin;

/// The most of one thing that is shown, in characters.
const MOST: usize = 300;
/// The same for a list of changes and for an address.
const MOST_LISTED: usize = 600;
/// All the lines together: with their title they have to fit what a phone is shown whole.
const ALL: usize = 1_300;
/// What an input's field may be called that holds what is nobody's to read.
const SECRET: [&str; 6] = ["password", "passcode", "passphrase", "secret", "token", "api_key"];

/// What a field is called on the card; the others by their own names.
const CALLED: &[(&str, &str)] = &[
    ("url", "Address"),
    ("query", "Asks for"),
    ("text", "Writes"),
    ("old_text", "Takes out"),
    ("ops", "Changes"),
    ("deck_id", "Deck"),
    ("web_id", "Web"),
    ("op", "Does"),
    ("action", "Does"),
];

fn called(key: &str) -> String {
    if let Some((_, words)) = CALLED.iter().find(|(of, _)| *of == key) {
        return (*words).to_string();
    }
    let words = one_line::flat(&key.replace('_', " "), 40);
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

/// `text` between the app's quotation marks: whole up to `most`, and else its beginning, at least `least` of it, and its end, and how long it is.
fn shown(text: &str, most: usize, least: usize) -> String {
    let flat = one_line::flat(text, usize::MAX);
    let signs = |text: &str| text.chars().filter(|c| !kotlin::is_whitespace_char(*c)).count();
    let all = units(&flat);
    let mut out = if all.len() <= most {
        reading::quote(&flat, usize::MAX)
    } else {
        let head = (most * 2 / 3).max(least.min(all.len()));
        let tail = all.len().saturating_sub(most / 3).max(head);
        format!(
            "{} \u{2026} {} ({} characters, the middle left out)",
            reading::quote(&text_of(&all[..head]), usize::MAX),
            reading::quote(&text_of(&all[tail..]), usize::MAX),
            all.len()
        )
    };
    let hidden = signs(text).saturating_sub(signs(&flat));
    if hidden > 0 {
        out += &format!(" (and {hidden} signs that do not show)");
    }
    out
}

/// How much of an address is its scheme and its host, which are never cut.
fn host(address: &str) -> usize {
    let after = address.find("://").map_or(0, |at| at + 3);
    let end = address[after..].find(['/', '?', '#']).map_or(address.len(), |at| after + at);
    kotlin::length(&address[..end])
}

/// A change of a deck's cards: "add 3 Card (side)".
fn op(o: &Object, here: &Here<'_>) -> Option<String> {
    let of = |key: &str| o.get(key).and_then(Element::content).filter(|words| !kotlin::is_blank(words));
    let (does, card) = (of("op")?, of("card")?);
    let card = (here.card)(card).unwrap_or_else(|| card.to_string());
    let count = of("count").unwrap_or(if does == "add" { "1" } else { "all" });
    let from = of("section").map(|section| format!(" ({section})")).unwrap_or_default();
    let to = of("to_section").map(|to| format!(" to {to}")).unwrap_or_default();
    let rest = o.keys().filter(|key| !["op", "card", "count", "section", "to_section"].contains(key));
    let rest: String = rest.filter_map(|key| Some(format!(", {key} {}", of(key)?))).collect();
    Some(format!("{does} {count} {card}{from}{to}{rest}"))
}

fn value(e: &Element, here: &Here<'_>) -> String {
    match e {
        Element::Array(all) => {
            let one = |e: &Element| match e {
                Element::Object(o) => op(o, here).unwrap_or_else(|| json::to_text(e)),
                other => other.content().map_or_else(|| json::to_text(other), ToString::to_string),
            };
            all.iter().map(one).collect::<Vec<_>>().join("; ")
        }
        other => other.content().map_or_else(|| json::to_text(other), ToString::to_string),
    }
}

/// What is known here of what a call names.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    /// What a setting is now, by its key.
    pub now: &'a dyn Fn(&str) -> Option<String>,
    /// The name of a card that is given by its number.
    pub card: &'a dyn Fn(&str) -> Option<String>,
}

/// What a call of `name` with `input` would do, a line each. `held` are the person's own keys, of which none is shown.
#[must_use]
pub fn lines(name: &str, input: &Object, held: &[String], here: &Here<'_>) -> Vec<String> {
    let back = |text: String| withheld::keys(&text, held);
    let mut out = Vec::new();
    let mut fields: Vec<(&str, &Element)> = input.entries().filter(|(_, v)| !matches!(v, Element::Null)).collect();
    if name == "set_setting"
        && let Some(key) = input.get("key").and_then(Element::content)
    {
        let about = ai_settings::DESCRIBED.iter().find(|(of, _)| *of == key).map(|(_, words)| format!(". {words}"));
        out.push(format!("Setting: {}{}", shown(&back(key.to_string()), MOST, 0), about.unwrap_or_default()));
        out.push(format!(
            "It is now: {}",
            (here.now)(key).map_or_else(|| "not known here".into(), |is| shown(&back(is), MOST, 0))
        ));
        let will = input.get("value").map(|v| value(v, here)).unwrap_or_default();
        out.push(format!("It would be: {}", shown(&back(will), MOST, 0)));
        fields.retain(|(k, _)| !["key", "value"].contains(k));
    }
    for (key, v) in fields {
        let label = called(key);
        if SECRET.iter().any(|secret| kotlin::lowercase(key).contains(secret)) {
            out.push(format!("{label}: held back"));
            continue;
        }
        let text = back(value(v, here));
        if kotlin::is_blank(&text) {
            continue;
        }
        let (most, least) = match key {
            "url" => (MOST_LISTED, host(&text) + 1),
            "ops" => (MOST_LISTED, 0),
            _ => (MOST, 0),
        };
        out.push(format!("{label}: {}", shown(&text, most, least)));
    }
    let mut room = ALL;
    let whole = out.iter().take_while(|line| {
        let long = kotlin::length(line) + 1;
        let fits = long <= room;
        room = room.saturating_sub(long);
        fits
    });
    let whole = whole.count();
    if whole < out.len() {
        let left: Vec<String> =
            out.drain(whole..).map(|line| line.split(':').next().unwrap_or_default().to_string()).collect();
        out.push(format!("Not shown for want of room: {}", one_line::flat(&left.join(", "), 200)));
    }
    out
}
