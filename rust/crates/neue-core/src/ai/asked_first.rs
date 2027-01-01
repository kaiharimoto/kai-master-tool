//! What a call that waits for the person's yes would do, as its card says it: a line for each thing it was given.
//!
//! The yes is to what was shown, so **nothing it was given is left unsaid**: what has words of its own here has them, and all the rest is said by the
//! name the tool has for it. What somebody else wrote stands between the app's quotation marks. What is long is shown by its beginning and its end, with
//! how long it is; a key of the person's is held back, and that is said too.
//!
//! Held by `tests/asked_first.rs`: no Kotlin came before it.

use crate::ai::questions::reading;
use crate::ai::web::one_line;
use crate::ai::withheld;
use crate::ai::{ai_settings, ai_tools, tool_spec};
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

/// What a field of the tool's own is called; anything else the call gave a name of its own, which is quoted and said to be none of the tool's.
fn called(key: &str, own: bool) -> String {
    if !own {
        return format!("{} (not a field of this tool)", reading::quote(key, 60));
    }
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

/// A change of a deck's cards: "add 3 Card (side)". The numbers are the ones the change goes by: one where none is given, and all of them to remove.
/// What else stands in it is said after it as it was given.
fn op(o: &Object, here: &Here<'_>) -> Option<String> {
    let of = |key: &str| tool_spec::string(o, key).filter(|words| !kotlin::is_blank(words));
    let (does, card) = (of("op")?, of("card")?);
    let (card, written) = (here.card)(card).unwrap_or_else(|| (card.to_string(), None));
    let given = tool_spec::int(o, "count");
    let count = given.or(written).map(|n| n.to_string());
    let count = count.unwrap_or_else(|| if does == "remove" { "all" } else { "1" }.to_string());
    let from = of("section").map(|section| format!(" ({section})")).unwrap_or_default();
    let to = of("to_section").map(|to| format!(" to {to}")).unwrap_or_default();
    let said = |key: &str| match key {
        "op" | "card" => true,
        "count" => given.is_some(),
        "section" | "to_section" => of(key).is_some(),
        _ => false,
    };
    let mut out = format!("{does} {count} {card}{from}{to}");
    for (key, v) in o.entries().filter(|(key, _)| !said(key)) {
        out.extend([", ", key, ": ", &json::to_text(v)]);
    }
    Some(out)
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
        Element::Null => String::new(),
        other => other.content().map_or_else(|| json::to_text(other), ToString::to_string),
    }
}

/// A card's name, and how many of it where a number was written with it.
pub type Named = (String, Option<i32>);

/// What is known here of what a call names.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    /// What a setting is now, by its key.
    pub now: &'a dyn Fn(&str) -> Option<String>,
    /// The name of the card that words of a change mean, and how many of it where the words say so.
    pub card: &'a dyn Fn(&str) -> Option<Named>,
}

/// Said of what was given with nothing in it: that is what clears a thing.
const NOTHING: &str = "nothing (it is given as empty)";

/// What the tool `name` has as its own fields, in its order.
fn fields_of(name: &str) -> Vec<&'static str> {
    let spec = ai_tools::all().iter().find(|spec| spec.name == name);
    match spec.and_then(|spec| spec.schema.get("properties")) {
        Some(Element::Object(fields)) => fields.keys().collect(),
        _ => Vec::new(),
    }
}

/// Whether a field of the tool's own holds what is nobody's to read: by a whole word of its name.
fn secret(key: &str) -> bool {
    let key = format!("_{key}_");
    SECRET.iter().any(|secret| key.contains(&format!("_{secret}_")))
}

/// What a call of `name` with `input` would do, a line each: the tool's own fields in its own order, then whatever else came with it. `held` are the
/// person's own keys, of which none is shown.
#[must_use]
pub fn lines(name: &str, input: &Object, held: &[String], here: &Here<'_>) -> Vec<String> {
    let back = |text: String| withheld::keys(&text, held);
    let quoted = |text: String, most: usize, least: usize| {
        if kotlin::is_blank(&text) { NOTHING.to_string() } else { shown(&text, most, least) }
    };
    let own = fields_of(name);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut fields: Vec<(&str, &Element)> = own.iter().filter_map(|key| Some((*key, input.get(key)?))).collect();
    fields.extend(input.entries().filter(|(key, _)| !own.contains(key)));
    if name == "set_setting"
        && let Some(key) = input.get("key").and_then(Element::content)
    {
        let about = ai_settings::DESCRIBED.iter().find(|(of, _)| *of == key).map(|(_, words)| format!(". {words}"));
        let setting = quoted(back(key.to_string()), MOST, 0);
        out.push(("Setting".into(), format!("{setting}{}", about.unwrap_or_default())));
        let now = (here.now)(key).map_or_else(|| "not known here".into(), |is| quoted(back(is), MOST, 0));
        out.push(("It is now".into(), now));
        let will = input.get("value").map_or_else(|| "not said".into(), |v| quoted(back(value(v, here)), MOST, 0));
        out.push(("It would be".into(), will));
        fields.retain(|(k, _)| !["key", "value"].contains(k));
    }
    for (key, v) in fields {
        let mine = own.contains(&key);
        let label = called(key, mine);
        if mine && secret(key) {
            out.push((label, "held back".into()));
            continue;
        }
        let text = back(value(v, here));
        let (most, least) = match key {
            "url" => (MOST_LISTED, host(&text) + 1),
            "ops" => (MOST_LISTED, 0),
            _ => (MOST, 0),
        };
        out.push((label, quoted(text, most, least)));
    }
    let mut room = ALL;
    let fits = out.iter().take_while(|(label, said)| {
        let long = kotlin::length(label) + kotlin::length(said) + 3;
        let fits = long <= room;
        room = room.saturating_sub(long);
        fits
    });
    let (fits, all) = (fits.count(), out.len());
    let mut lines: Vec<String> = out[..fits].iter().map(|(label, said)| format!("{label}: {said}")).collect();
    if fits < all {
        // The tool's own by name, and however many came beside them by their number: a name of the call's own could fill the line.
        let theirs = out[fits..].iter().filter(|(label, _)| label.starts_with('\u{201c}')).count();
        let mut left: Vec<String> =
            out[fits..].iter().map(|(label, _)| label.clone()).filter(|label| !label.starts_with('\u{201c}')).collect();
        left.extend((theirs > 0).then(|| format!("{theirs} that are not fields of this tool")));
        lines.push(format!("Not shown for want of room: {}", left.join(", ")));
    }
    lines
}
