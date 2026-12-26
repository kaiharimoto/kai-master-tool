//! What stands on Present's page and over a duel's card called by its words, for the walk to press: a dialog there is a form, whose
//! things are called by their place in it, and the place moves with what the dialog holds.

use neue_kit::layout::Placed;

/// What is called by its words: a form's things are called by their place in it, and so are a duel card's verbs and answers.
const BY_WORDS: [&str; 3] = ["present:", "duel:verb:", "duel:shortcut:"];
/// The most characters of the words that make a name.
const LONGEST: usize = 32;

/// Each thing to press there that says something, as `say:<its first words>`, a `_` between them, and where it is.
/// Of two that say the same the first stands. One drawn away by a scroll has no height, and is left out.
pub fn on(page: &Placed) -> Vec<(String, [f32; 4])> {
    let readings = page.readings();
    let mut out: Vec<(String, [f32; 4])> = Vec::new();
    for (press, r) in page.presses() {
        if !BY_WORDS.iter().any(|of| press.name.starts_with(of)) || r[3] <= r[1] || r[2] <= r[0] {
            continue;
        }
        let within = |b: &[f32; 4]| {
            let (x, y) = (f32::midpoint(b[0], b[2]), f32::midpoint(b[1], b[3]));
            b[2] > b[0] && x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
        };
        // A form's own words come first. A card's verbs lie over the table, whose words under them are none of theirs.
        let said = if press.name.starts_with("duel:") {
            readings.iter().rfind(|reading| within(&reading.exact))
        } else {
            readings.iter().find(|reading| within(&reading.exact))
        };
        let Some(said) = said else { continue };
        let words: Vec<&str> = said.value.split_whitespace().collect();
        let name: String = words.join("_").chars().filter(|c| *c != '=').take(LONGEST).collect();
        let name = format!("say:{name}");
        if !words.is_empty() && !out.iter().any(|(other, _)| *other == name) {
            out.push((name, r));
        }
    }
    out
}

/// Where the last answer stands on the page, by how many letters its first line has: what somebody and Ai say to each other is never
/// in a log, the walk's no more than anyone's.
pub fn answer(page: &Placed, first_line: &str) -> Option<(String, [f32; 4])> {
    let first_line = Some(first_line).filter(|line| !line.is_empty())?;
    let shown = page.readings().into_iter().find(|reading| reading.value.starts_with(first_line))?;
    let r = shown.exact;
    (r[3] > r[1] && r[2] > r[0]).then(|| (format!("ai:answer:{}", first_line.chars().count()), r))
}

/// Where the page says that a deck was exported, by how many letters it says it in: the deck's name is its owner's.
pub fn exported(page: &Placed) -> Option<(String, [f32; 4])> {
    let shown = page.readings().into_iter().find(|reading| reading.value.starts_with("Exported "))?;
    let r = shown.exact;
    (r[3] > r[1] && r[2] > r[0]).then(|| (format!("note:exported:{}", shown.value.chars().count()), r))
}

#[cfg(test)]
mod tests {
    use neue_kit::fonts::Fonts;
    use neue_kit::kit::{ActionStyle, Kit};
    use neue_kit::layout::{Bias, Constraints, Node, measure};
    use neue_kit::press::Press;
    use neue_kit::tokens::{Look, tokens};

    use super::*;

    #[test]
    fn an_answer_is_found_and_none_of_its_words_told() {
        let fonts = Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *tokens().colors(Look::Light, false), 1.0);
        let page = measure(&kit.words("Three lanterns, all made up.", false, false), Constraints::up_to(900, 200));
        let (name, at) = answer(&page, "Three lanterns, all made up.").expect("it is there");
        assert!(name == "ai:answer:28" && at[3] > at[1], "{name}");
        assert!(answer(&page, "Four.").is_none() && answer(&page, "").is_none());
    }

    #[test]
    fn an_export_is_found_where_the_page_says_it_and_its_name_not_told() {
        let fonts = Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *tokens().colors(Look::Light, false), 1.0);
        let page = |says: &str| measure(&kit.words(says, false, false), Constraints::up_to(900, 200));
        let (name, at) = exported(&page("Exported deck.ydkx")).expect("it is there");
        assert!(name == "note:exported:18" && at[3] > at[1], "{name}");
        assert!(exported(&page("deck.ydkx could not be saved: no room")).is_none());
    }

    #[test]
    fn a_press_on_presents_page_is_called_by_what_it_says() {
        let fonts = Fonts::new().expect("the fonts");
        let kit = Kit::new(fonts, *tokens().colors(Look::Light, false), 1.0);
        let word = |says: &str, name: &str| kit.action(says, ActionStyle::default()).pressing(Press::new(name));
        let row = vec![
            word("Render again", "present:asked:1"),
            word("Render again", "present:asked:7"),
            word("Export", "deck:export"),
        ];
        let page = measure(&Node::row(8, Bias::START, row), Constraints::up_to(900, 200));
        let found = on(&page);
        assert_eq!(found.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["say:Render_again"]);
        assert_eq!(Some(found[0].1), page.press_at("present:asked:1"));
    }
}
