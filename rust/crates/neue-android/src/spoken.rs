//! What stands on Present's page called by its words, for the walk to press: a dialog there is a form, whose things are called
//! by their place in it, and the place moves with what the dialog holds.

use neue_kit::layout::Placed;

/// The most characters of the words that make a name.
const LONGEST: usize = 32;

/// Each thing to press on Present's page that says something, as `say:<its first words>`, a `_` between them, and where it is.
/// Of two that say the same the first stands. One drawn away by a scroll has no height, and is left out.
pub fn on(page: &Placed) -> Vec<(String, [f32; 4])> {
    let readings = page.readings();
    let mut out: Vec<(String, [f32; 4])> = Vec::new();
    for (press, r) in page.presses() {
        if !press.name.starts_with("present:") || r[3] <= r[1] || r[2] <= r[0] {
            continue;
        }
        let within = |b: &[f32; 4]| {
            let (x, y) = (f32::midpoint(b[0], b[2]), f32::midpoint(b[1], b[3]));
            b[2] > b[0] && x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
        };
        let Some(said) = readings.iter().find(|reading| within(&reading.exact)) else { continue };
        let words: Vec<&str> = said.value.split_whitespace().collect();
        let name: String = words.join("_").chars().filter(|c| *c != '=').take(LONGEST).collect();
        let name = format!("say:{name}");
        if !words.is_empty() && !out.iter().any(|(other, _)| *other == name) {
            out.push((name, r));
        }
    }
    out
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
