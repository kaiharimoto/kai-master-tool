//! The page for a screen reader. A browser's reader is told of elements, and a canvas has none: so what the kit says stands on the
//! page ([`Said`]) is written out for the script, which lays an element over each thing where it is drawn, unseen (`page.js`). What
//! a reader asks of one comes back here by its number, and is done as the hand it stands for would do it.
//!
//! The app's windows tell the same through `AccessKit` (`neue-host`'s `reader`).

use neue_kit::reader::{Does, Said, What};
use neue_pages::desk::Ask;
use serde_json::{Map, Value, json};

/// What a reader asked, as the page takes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// Something of a thing.
    Of(Does, Ask),
    /// These words in a field, in place of what it says.
    Write(Does, String),
}

fn word(what: What) -> &'static str {
    match what {
        What::Words => "words",
        What::Heading => "heading",
        What::Picture => "picture",
        What::Button => "button",
        What::Opens => "opens",
        What::Switch => "switch",
        What::Choice => "choice",
        What::MenuItem => "menuitem",
        What::Field => "field",
        What::Item => "item",
        What::List => "list",
        What::Dialog => "dialog",
        What::Menu => "menu",
        What::Note => "note",
    }
}

/// A number as the script keeps it: its own numbers are not whole that far.
fn number(id: u64) -> String {
    format!("{id:x}")
}

/// One thing and what stands in it; what is not so is not said.
fn told(said: &Said) -> Value {
    let mut out = Map::new();
    let mut put = |name: &str, value: Value| drop(out.insert(name.to_string(), value));
    put("id", number(said.id).into());
    put("what", word(said.what).into());
    put("name", said.name.as_str().into());
    // Whole pixels: a card that glides is not told anew for a hair's breadth.
    put("at", said.at.iter().map(|at| at.round() as i64).collect::<Vec<_>>().into());
    if let Some(more) = &said.more {
        put("more", more.as_str().into());
    }
    if let Some(value) = &said.value {
        put("value", value.as_str().into());
    }
    if let Some(on) = said.on {
        put("on", on.into());
    }
    if let Some(level) = said.level {
        put("level", level.into());
    }
    if said.off {
        put("off", true.into());
    }
    if let Some((at, of)) = said.place {
        put("place", json!([at + 1, of]));
    }
    if let Some((by, most)) = said.scrolled {
        put("above", (by > 0).into());
        put("below", (by < most).into());
    }
    if matches!(said.does, Does::Press(_) | Does::Hands(_)) && !said.off {
        put("press", true.into());
        if let Some(also) = &said.also {
            put("also", also.as_str().into());
        }
    }
    if !said.inside.is_empty() {
        put("in", said.inside.iter().map(told).collect::<Vec<_>>().into());
    }
    Value::Object(out)
}

/// `page` for the script, the keys on `on`, and on `among` of what a field searches.
pub fn written(page: &Said, on: Option<u64>, among: Option<u64>, held: bool) -> String {
    let inside: Vec<Value> = page.inside.iter().map(told).collect();
    json!({ "on": on.map(number), "among": among.map(number), "held": held, "in": inside }).to_string()
}

/// The number of what the keys are on, by the name of its press or what the page's own hands know it by; else the newest thing open
/// over the page, which is where the reader is until the keys stand somewhere in it.
pub fn focused(page: &Said, name: Option<&str>) -> Option<u64> {
    let all = page.all();
    let on = name.and_then(|name| {
        all.iter().find(|said| matches!(&said.does, Does::Press(own) | Does::Hands(own) if own == name))
    });
    on.or_else(|| all.iter().rfind(|said| matches!(said.what, What::Dialog | What::Menu))).map(|said| said.id)
}

/// What is asked of the thing numbered `id`; none for what is not there any more, or cannot be asked of it.
pub fn asked(page: &Said, id: &str, ask: &str, text: &str) -> Option<Asked> {
    let said = page.find(u64::from_str_radix(id, 16).ok()?)?;
    let does = said.does.clone();
    if said.off || does == Does::Nothing {
        return None;
    }
    let ask = match ask {
        "press" => Ask::Press,
        "other" => Ask::Other,
        // A card is looked at where it is: only its press picks it out.
        "focus" if matches!(does, Does::Hands(_)) && said.what != What::Field => return None,
        "focus" => Ask::Focus,
        "show" => Ask::Show,
        "on" => Ask::On,
        "back" => Ask::Back,
        "write" if said.what == What::Field => return Some(Asked::Write(does, text.to_string())),
        _ => return None,
    };
    Some(Asked::Of(does, ask))
}
