//! What a check found, in a person's words. The check is Ai's too, which goes by an element's mark and its colour's name; a person
//! goes by what stands on the slide: its name, its first words, or what it is.

use neue_core::kotlin;
use neue_core::present::present_model::{self, Element, Presentation, Slide};
use neue_core::present::profile_review::Finding;

/// What a person knows `e` by: its name, its first words, or what it is and which of them.
fn called(slide: &Slide, e: &Element) -> String {
    if !kotlin::is_blank(&e.name) {
        return e.name.clone();
    }
    let words = e.plain_text();
    let first = kotlin::trim(kotlin::lines(&words).first().copied().unwrap_or_default());
    if !first.is_empty() {
        let short: String = first.chars().take(40).collect();
        let more = if short.len() < first.len() { "\u{2026}" } else { "" };
        return format!("\u{201c}{}{more}\u{201d}", kotlin::trim(&short));
    }
    let what = if e.kind == Element::CARDS {
        "row of cards".to_string()
    } else {
        kotlin::lowercase(present_model::type_name(&e.kind))
    };
    let alike: Vec<&Element> = slide.elements.iter().filter(|other| other.kind == e.kind).collect();
    let which = alike.iter().position(|other| other.id == e.id).unwrap_or(0) + 1;
    if alike.len() > 1 { format!("The {what} ({which} of {})", alike.len()) } else { format!("The {what}") }
}

/// The element of `slide` that `message` begins with, by its mark or its name, and the rest of it.
fn about<'e, 'm>(slide: &'e Slide, message: &'m str) -> Option<(&'e Element, &'m str)> {
    let begins = |name: &str| {
        let rest = message.strip_prefix(name).filter(|_| !kotlin::is_blank(name))?;
        rest.starts_with([' ', '\'']).then_some(rest)
    };
    let of = |e: &'e Element| begins(&e.id).or_else(|| begins(&e.name)).map(|rest| (e, rest));
    slide.elements.iter().filter_map(of).min_by_key(|(_, rest)| rest.len())
}

/// `finding` as it is shown.
pub(super) fn said(p: &Presentation, finding: &Finding) -> Finding {
    let slide = finding.slide.and_then(|i| p.slides.get(usize::try_from(i).ok()?));
    let Some((e, rest)) = slide.and_then(|slide| about(slide, &finding.message)) else { return finding.clone() };
    let name = slide.map(|slide| called(slide, e)).unwrap_or_default();
    let named = !kotlin::is_blank(&e.name);
    let message = if rest.starts_with(" is a card slot") && !named {
        "A card slot has no cards in it.".to_string()
    } else if rest.starts_with(" is a picture slot") {
        let what = if named { name } else { "A picture slot".to_string() };
        format!("{what} has no picture. Add one, or remove it.")
    } else if rest.contains(" sits on the camera; ") {
        format!("{name} is under the camera. Move it clear of it.")
    } else if let Some((_, of)) = rest.split_once(") are too close to what is behind them") {
        format!("{name}: the words are too close to what is behind them{of}")
    } else {
        format!("{name}{}", rest.replace(" lines in a box for ", " lines in a box with room for "))
    };
    Finding { slide: finding.slide, message }
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::{Para, RunStyle};
    use neue_core::present::profile_review;

    use super::*;

    fn talk(elements: Vec<Element>) -> Presentation {
        let slide = Slide { elements, notes: "Said".into(), ..Slide::new("s") };
        Presentation { slides: vec![slide], ..Presentation::new("p", "P") }
    }

    fn told(p: &Presentation) -> Vec<String> {
        profile_review::check(p, None, true, &|_| true).iter().map(|finding| said(p, finding).message).collect()
    }

    fn words(id: &str, text: &str, color: Option<&str>) -> Element {
        let style = RunStyle { color: color.map(String::from), ..RunStyle::new() };
        let paras = vec![Para::of(text, style, Para::ALIGN_LEFT)];
        Element { w: 900.0, h: 300.0, paras, ..Element::new(id, Element::TEXT) }
    }

    #[test]
    fn no_mark_of_the_app_s_own_is_shown() {
        let off = |e: Element| Element { x: 1900.0, y: 10.0, w: 400.0, h: 200.0, ..e };
        let p = talk(vec![
            Element::new("e6sry7ug3", Element::CARD),
            Element { name: "Boss".into(), ..Element::new("e1", Element::CARD) },
            Element::new("e2", Element::IMAGE),
            off(words("e3", "Open on one card", None)),
            off(Element { cards: vec![900_000_001], ..Element::new("e4", Element::CARDS) }),
            words("e5", "Hard to see", Some("@bg")),
        ]);
        let all = told(&p);
        for line in [
            "A card slot has no cards in it.",
            "Boss is a card slot with no cards in it.",
            "A picture slot has no picture. Add one, or remove it.",
            "\u{201c}Open on one card\u{201d} runs off the slide.",
            "The row of cards runs off the slide.",
        ] {
            assert!(all.iter().any(|own| own == line), "{line}: {all:#?}");
        }
        let close = all.iter().find(|line| line.contains("too close")).expect("its colour");
        assert!(
            close.starts_with("\u{201c}Hard to see\u{201d}: the words are too close to what is behind them to read")
        );
        for e in &p.slides[0].elements {
            assert!(all.iter().all(|line| !line.contains(&e.id) && !line.contains('@')), "{}: {all:#?}", e.id);
        }
    }

    #[test]
    fn of_two_alike_it_says_which() {
        let off = |id: &str, x: f32| Element { x, w: 400.0, h: 200.0, ..Element::new(id, Element::SHAPE) };
        let p = talk(vec![off("a", 10.0), off("ab", 1900.0)]);
        assert_eq!(told(&p), ["The shape (2 of 2) runs off the slide."]);
    }

    #[test]
    fn words_that_only_begin_as_a_mark_does_are_left_as_they_are() {
        let mut p = talk(vec![Element { w: 100.0, h: 100.0, ..Element::new("N", Element::SHAPE) }]);
        p.slides[0].notes = String::new();
        assert_eq!(told(&p), ["No speaker notes yet."]);
    }

    #[test]
    fn of_two_names_the_longer_is_the_one_meant() {
        let off = |id: &str, name: &str, x: f32| Element {
            x,
            w: 400.0,
            h: 200.0,
            name: name.into(),
            ..Element::new(id, Element::SHAPE)
        };
        let p = talk(vec![off("a", "Boss", 10.0), off("b", "Boss two", 1900.0)]);
        let finding = Finding { slide: Some(0), message: "Boss two runs off the slide.".into() };
        let slide = &p.slides[0];
        assert_eq!(
            about(slide, &finding.message).map(|(e, rest)| (e.id.as_str(), rest)),
            Some(("b", " runs off the slide."))
        );
        assert_eq!(told(&p), ["Boss two runs off the slide."]);
    }
}
