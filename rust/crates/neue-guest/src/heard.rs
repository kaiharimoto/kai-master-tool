//! The page as a screen reader in the browser is told it: what [`neue_kit::reader`] says stands on it, as the script keeps it in
//! elements nobody sees (`web/heard.js`), and what is asked of one of them, in ours. The page itself is one picture, of which a
//! reader hears its name and nothing else.
//!
//! Nothing here is made until a friend asks for it: a browser says to no page that a reader is there.

use neue_kit::reader::{Does, PAGE, Said, What};
use neue_pages::desk::Ask;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The field being written in: its number, its words, what is chosen of them as byte offsets with the caret last, and whether they
/// are hidden.
pub struct Written {
    pub id: u64,
    pub text: String,
    pub chosen: (usize, usize),
    pub hides: bool,
}

/// The numbers the script knows the page's things by, from 1 in the order they came: the page's own are made of names, and nothing of
/// a card is to be read off an element's number.
#[derive(Default)]
pub struct Numbers {
    of: BTreeMap<u64, u32>,
}

impl Numbers {
    fn of(&mut self, id: u64) -> u32 {
        let next = self.of.len() as u32 + 1;
        *self.of.entry(id).or_insert(next)
    }

    /// The thing the script knows by `number`.
    fn known(&self, number: u32) -> Option<u64> {
        self.of.iter().find(|(_, own)| **own == number).map(|(id, _)| *id)
    }
}

/// What an element is, by the name `heard.js` has for it.
fn what(said: &Said, listed: bool) -> &'static str {
    match said.what {
        What::Words => "words",
        What::Heading => "heading",
        What::Picture => "picture",
        What::Button => "button",
        What::Opens => "opens",
        What::Switch => "switch",
        What::Choice => "choice",
        What::MenuItem => "line",
        What::Field => "field",
        What::Item if listed => "item",
        // A browser drops one of a list that stands in none: a card on the table, which is pressed for what it can do.
        What::Item => "card",
        What::List if said.inside.iter().any(|inner| inner.what == What::Item) => "items",
        What::List => "list",
        What::Dialog => "dialog",
        What::Menu => "menu",
        What::Note => "note",
    }
}

/// How many of a script's letters are before the byte `at` of `text`: it counts a letter past the first 65,536 as two.
fn letters(text: &str, at: usize) -> usize {
    text.char_indices().take_while(|(from, _)| *from < at).map(|(_, c)| c.len_utf16()).sum()
}

/// The whole of `page`, its places in a browser's own pixels, `density` of ours each; the keys on `on` or on nothing, and `among` the
/// row that a field which keeps them is at.
pub fn page(
    page: &Said,
    (on, among): (Option<u64>, Option<u64>),
    written: Option<&Written>,
    density: f32,
    numbers: &mut Numbers,
) -> Value {
    let of = page.inside.iter().map(|inner| told(inner, false, written, density, numbers)).collect::<Vec<_>>();
    let mut there = |id: Option<u64>| id.filter(|id| *id != PAGE && page.find(*id).is_some()).map(|id| numbers.of(id));
    json!({ "do": "page", "on": there(on), "among": there(among.filter(|row| Some(*row) != on)), "in": of })
}

fn told(said: &Said, listed: bool, written: Option<&Written>, density: f32, numbers: &mut Numbers) -> Value {
    let [left, top, right, bottom] = said.at.map(|v| (v / density).round() as i64);
    let mut node =
        json!({ "id": numbers.of(said.id), "is": what(said, listed), "at": [left, top, right - left, bottom - top] });
    let mut put = |key: &str, value: Value| node[key] = value;
    let mut name = said.name.clone();
    if said.what == What::Note {
        // Said whole, its action after its words (B1513): what comes into a page is told in no order.
        let words = std::iter::once(said.name.as_str()).chain(said.inside.iter().map(|own| own.name.as_str()));
        name = words.map(|words| words.trim_end_matches('.')).collect::<Vec<_>>().join(". ");
    }
    if !name.is_empty() {
        put("name", json!(name));
    }
    let more = said.more.clone().or_else(|| (said.what == What::Dialog).then(|| said.words()));
    if let Some(more) = more.filter(|more| !more.is_empty()) {
        put("more", json!(more));
    }
    // One that is not picked out says nothing of it (B1512).
    if let Some(on) = said.on.filter(|on| *on || said.what != What::Item) {
        put("on", json!(on));
    }
    if let Some(level) = said.level {
        put("level", json!(level));
    }
    if said.off {
        put("off", json!(true));
    }
    if let Some((at, of)) = said.place {
        put("place", json!([at + 1, of]));
    }
    if said.what == What::Field {
        put("value", json!(said.value.as_deref().unwrap_or_default()));
        if let Some(written) = written.filter(|written| written.id == said.id) {
            put("hides", json!(written.hides));
            if said.value.as_deref() == Some(written.text.as_str()) {
                let (from, at) = written.chosen;
                put("chosen", json!([letters(&written.text, from), letters(&written.text, at)]));
            }
        }
    }
    if !said.inside.is_empty() && said.what != What::Note {
        let lists = said.what == What::List;
        put("in", said.inside.iter().map(|inner| told(inner, lists, written, density, numbers)).collect());
    }
    node
}

/// What is asked of `page` by `ask` of the element numbered `number`; none of what is not there any more, or cannot be asked of it.
pub fn asked(page: &Said, numbers: &Numbers, number: u32, ask: &str) -> Option<(Does, Ask)> {
    let said = page.find(numbers.known(number)?)?;
    if said.off || said.does == Does::Nothing {
        return None;
    }
    let ask = match ask {
        "press" => Ask::Press,
        "other" if said.also.is_some() => Ask::Other,
        // A card is looked at where it is: only its press picks it out.
        "focus" if !matches!(said.does, Does::Hands(_)) || said.what == What::Field => Ask::Focus,
        _ => return None,
    };
    Some((said.does.clone(), ask))
}
