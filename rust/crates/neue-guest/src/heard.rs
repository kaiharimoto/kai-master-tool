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
    // What scrolls may hold more than it is told: a reader has no wheel, so it goes on by a press.
    if let Some((by, most)) = said.scrolled {
        put("above", json!(by > 0));
        put("below", json!(by < most));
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
        "on" if said.scrolled.is_some() => Ask::On,
        "back" if said.scrolled.is_some() => Ask::Back,
        // A card is looked at where it is: only its press picks it out.
        "focus" if !matches!(said.does, Does::Hands(_)) || said.what == What::Field => Ask::Focus,
        _ => return None,
    };
    Some((said.does.clone(), ask))
}

#[cfg(test)]
mod tests {
    use super::{Numbers, Written, asked, page};
    use neue_kit::reader::{Does, PAGE, Said, What};
    use neue_pages::desk::Ask;
    use serde_json::json;

    fn a(id: u64, what: What, name: &str) -> Said {
        Said { id, what, name: name.into(), ..Said::default() }
    }

    fn of(inside: Vec<Said>) -> Said {
        Said { id: PAGE, inside, ..Said::default() }
    }

    /// What a thing is known by in the app is made of its name there: none of it reaches the browser, not in a number either.
    #[test]
    fn the_browser_is_told_the_words_and_no_name_or_number_of_the_apps_own() {
        let does = Does::Hands("duel:card:900000077".into());
        let also = Some("Target".to_string());
        let hidden = Said { also, does, ..a(900_000_077, What::Item, "A hidden card, in their hand, 1 of 5") };
        let mut numbers = Numbers::default();
        let said = of(vec![a(7_000_000_001, What::Heading, "Log"), hidden]);
        let told = page(&said, (Some(900_000_077), None), None, 1.0, &mut numbers);
        let words = told.to_string();
        assert!(!words.contains("900000077") && !words.contains("duel:") && !words.contains("7000000001"), "{words}");
        assert_eq!(told["on"], told["in"][1]["id"]);
        assert_eq!(
            (&told["in"][0]["id"], &told["in"][1]["id"], &told["in"][1]["is"]),
            (&json!(1), &json!(2), &json!("card"))
        );
        assert_eq!(asked(&said, &numbers, 2, "press"), Some((Does::Hands("duel:card:900000077".into()), Ask::Press)));
        assert_eq!(asked(&said, &numbers, 2, "other").map(|(_, ask)| ask), Some(Ask::Other));
        // Going over a card picks nothing out; a number nobody gave, and words, are nothing to press.
        assert_eq!(asked(&said, &numbers, 2, "focus"), None);
        assert_eq!((asked(&said, &numbers, 1, "press"), asked(&said, &numbers, 3, "press")), (None, None));
        // The same thing keeps its number.
        let again = page(&of(vec![said.inside[1].clone()]), (None, None), None, 1.0, &mut numbers);
        assert_eq!((&again["in"][0]["id"], &again["on"]), (&json!(2), &json!(null)));
    }

    /// A list that goes on past what it shows is gone on with by a press, and only that way.
    #[test]
    fn a_list_goes_on_by_a_press() {
        let does = Does::Scrolls("scroll:lobby".into());
        let list = Said {
            does: does.clone(),
            scrolled: Some((40, 90)),
            inside: vec![a(6, What::Words, "Rooms")],
            ..a(5, What::List, "")
        };
        let said = of(vec![list]);
        let mut numbers = Numbers::default();
        let told = page(&said, (None, None), None, 1.0, &mut numbers);
        assert_eq!((&told["in"][0]["above"], &told["in"][0]["below"]), (&json!(true), &json!(true)));
        assert_eq!(asked(&said, &numbers, 1, "on"), Some((does.clone(), Ask::On)));
        assert_eq!(asked(&said, &numbers, 1, "back"), Some((does, Ask::Back)));
        assert_eq!(asked(&said, &numbers, 2, "on"), None, "its words do not scroll");
    }

    /// A field that hides its words says how many there are and not what they are; another says its own, with the caret as a script
    /// counts letters.
    #[test]
    fn a_field_says_what_stands_in_it() {
        let field = |value: &str| Said { value: Some(value.into()), ..a(5, What::Field, "Passcode") };
        let told = |value: &str, text: &str, chosen, hides| {
            let written = Written { id: 5, text: text.into(), chosen, hides };
            page(&of(vec![field(value)]), (Some(5), None), Some(&written), 1.0, &mut Numbers::default())["in"][0]
                .clone()
        };
        let hidden = told("\u{2022}\u{2022}\u{2022}", "abc", (0, 3), true);
        assert!(!hidden.to_string().contains("abc") && hidden["hides"] == json!(true) && hidden["chosen"].is_null());
        assert_eq!(told("a\u{1f600}b", "a\u{1f600}b", (1, 5), false)["chosen"], json!([1, 3]));
    }

    /// A note says its action after its words, and what has faded or is only what it is not is not said.
    #[test]
    fn what_is_said_of_a_thing_is_what_it_is() {
        let note = Said { inside: vec![a(12, What::Button, "Undo")], ..a(11, What::Note, "Taken back.") };
        let list = Said {
            inside: vec![Said { on: Some(false), place: Some((0, 2)), ..a(14, What::Item, "One") }],
            ..a(13, What::List, "")
        };
        let told = page(&of(vec![note, list]), (None, None), None, 2.0, &mut Numbers::default());
        assert_eq!((&told["in"][0]["name"], &told["in"][0]["in"]), (&json!("Taken back. Undo"), &json!(null)));
        let one = &told["in"][1]["in"][0];
        assert!(told["in"][1]["above"].is_null(), "nothing of it is out of sight");
        assert_eq!(
            (&told["in"][1]["is"], &one["is"], &one["place"], &one["on"]),
            (&json!("items"), &json!("item"), &json!([1, 2]), &json!(null))
        );
    }
}
