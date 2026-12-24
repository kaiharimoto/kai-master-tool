//! `core/present/ProfileReasons.kt`: the choice behind a card's slide: its pile, its copies, the question its speaker
//! answers and the answer. A question is the editor's alone and never stands on a slide.
//!
//! Parity lane: `profile-review`.

use crate::kotlin;
use crate::present::present_model::{DeckSnapshot, Element, Para, Presentation, Run, RunStyle, Slide};
use crate::present::{copies_of, not_blank, profile_plan, size};

/// `Choice`: a card in one pile, on its slide.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<'a> {
    /// The slide's place.
    pub index: i32,
    /// The slide.
    pub slide: &'a Slide,
    /// The card.
    pub id: i32,
    /// Its pile.
    pub zone: &'a str,
    /// How many copies the pile holds.
    pub copies: i32,
}

/// `explanation(s)`: the one text element the reason stands in.
#[must_use]
pub fn explanation(s: &Slide) -> Option<&Element> {
    let mut found = s.elements.iter().filter(|e| e.name == "Explanation" && e.kind == Element::TEXT);
    let one = found.next();
    if found.next().is_some() { None } else { one }
}

impl Choice<'_> {
    /// `title`: the slide's, else the card's as it is named there, else its number.
    #[must_use]
    pub fn title(&self) -> String {
        if let Some(title) = not_blank(&self.slide.title) {
            return title.to_string();
        }
        let named = self.slide.elements.iter().find(|e| e.cards.contains(&self.id)).map(|e| e.name.as_str());
        named.and_then(not_blank).map_or_else(|| self.id.to_string(), String::from)
    }

    /// `field`: where the answer stands.
    #[must_use]
    pub fn field(&self) -> Option<&Element> {
        explanation(self.slide)
    }

    /// `answer`.
    #[must_use]
    pub fn answer(&self) -> String {
        self.field().map(Element::plain_text).unwrap_or_default()
    }

    /// `empty`: neither an answer nor notes.
    #[must_use]
    pub fn unanswered(&self) -> bool {
        kotlin::is_blank(&self.answer()) && kotlin::is_blank(&self.slide.notes)
    }

    /// `question`.
    #[must_use]
    pub fn question(&self) -> &'static str {
        match (self.zone, self.copies) {
            (DeckSnapshot::SECTION_SIDE, _) => "Which matchup earns this slot? What comes out for it?",
            (DeckSnapshot::SECTION_EXTRA, _) => "When does this slot matter? What do I lose if I spend it early?",
            (_, 1) => "How do I get to this one copy? What would a second cost?",
            (_, 2) => "When do I want the second copy? What would I cut for a third?",
            (_, 3) => "Why do I want it in my opener? What happens if I draw two?",
            _ => "What does this count let me do?",
        }
    }

    /// `label`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}    /    {} \u{d7} {}", profile_plan::zone_name(self.zone), self.copies, self.title())
    }
}

/// `choices(p)`: every shown slide about one card that still holds it.
#[must_use]
pub fn choices<'p>(p: &'p Presentation) -> Vec<Choice<'p>> {
    let choice = |(i, slide): (usize, &'p Slide)| {
        let source = slide.source.as_ref()?;
        let id = source.focus?;
        if slide.hidden || !slide.elements.iter().any(|e| e.cards.contains(&id)) {
            return None;
        }
        let held = p.deck.as_ref().map(|d| copies_of(d.section(&source.zone), id));
        let copies = held.or(source.copies).unwrap_or(0);
        Some(Choice { index: size(i), slide, id, zone: &source.zone, copies })
    };
    p.slides.iter().enumerate().filter_map(choice).collect()
}

/// `canEdit(e)`: whether plain words can take the place of its own without losing how they are set.
#[must_use]
pub fn can_edit(e: Option<&Element>) -> bool {
    let Some(e) = e else { return false };
    let bare = |p: &Para| Para { runs: Vec::new(), ..p.clone() };
    let mut paras = e.paras.iter().map(bare);
    let first = paras.next();
    let mut styles = e.paras.iter().flat_map(|p| &p.runs).map(|r| &r.style);
    let style = styles.next();
    !e.locked
        && e.kind == Element::TEXT
        && paras.all(|p| Some(&p) == first.as_ref())
        && styles.all(|s| Some(s) == style)
}

/// The words, a paragraph a line, set as the element's first was.
pub(crate) fn rewritten(e: &Element, words: &str) -> Element {
    let base = e.paras.first().cloned().unwrap_or_else(Para::new);
    let style = base.runs.first().map_or_else(RunStyle::new, |r| r.style.clone());
    let para = |line: &str| Para { runs: vec![Run { text: line.to_string(), style: style.clone() }], ..base.clone() };
    Element { paras: kotlin::lines(words).into_iter().map(para).collect(), ..e.clone() }
}

/// `answer(s, words, notes)`: the slide with its reason and its notes said.
///
/// # Errors
///
/// The reason was locked, set by hand or taken away.
pub fn answer(s: &Slide, words: &str, notes: &str) -> Result<Slide, String> {
    let mut next = Slide { notes: notes.to_string(), ..s.clone() };
    let e = explanation(s);
    if words == e.map(Element::plain_text).unwrap_or_default() {
        return Ok(next);
    }
    let Some(e) = e.filter(|e| can_edit(Some(e))) else {
        return Err("Edit the custom explanation on the slide.".to_string());
    };
    let updated = rewritten(e, words);
    for old in next.elements.iter_mut().filter(|it| it.id == e.id) {
        *old = updated.clone();
    }
    Ok(next)
}
