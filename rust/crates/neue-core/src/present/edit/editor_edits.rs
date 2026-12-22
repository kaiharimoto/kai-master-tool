//! `core/present/edit/EditorEdits.kt`: the editor's own edits: what Undo restyle puts back, the creator's name on the
//! slides, where something inserted lands, a deck retold in another style, a number typed into a field, and the slides
//! picked in the sorter ([`SlidePicks`]).
//!
//! Parity lane: `present-edits`.

use crate::kotlin;
use crate::layout::{at_least, coerce, min};
use crate::present::edit::present_edits;
use crate::present::present_model::{Chart, ChartSeries, Element, Para, Presentation, Run, RunStyle, Slide};
use crate::present::slide_layouts;
use crate::present::stage::webcam_layout::Box;
use crate::present::{Thrown, distinct, size};

/// `restoreLook(now, before)`: `now` with the look of `before` put back, matched by id: the theme, each slide's
/// background, each element's fills, lines, shadows, rounding and chart colours, and its words' faces and colours.
/// Everything else stays: slides added since, words typed, notes, order and deletions.
#[must_use]
pub fn restore_look(now: &Presentation, before: &Presentation) -> Presentation {
    let mut out = now.clone();
    out.theme.clone_from(&before.theme);
    out.theme_override.clone_from(&before.theme_override);
    for s in &mut out.slides {
        let Some(old) = before.slides.iter().rfind(|o| o.id == s.id) else { continue };
        s.background.clone_from(&old.background);
        for e in &mut s.elements {
            if let Some(from) = old.elements.iter().rfind(|o| o.id == e.id) {
                look_of(from, e);
            }
        }
    }
    out
}

/// An item of an older list by its place, else the last.
fn beside<T>(old: &[T], i: usize) -> Option<&T> {
    old.get(i).or(old.last())
}

fn look_of(from: &Element, onto: &mut Element) {
    onto.fill.clone_from(&from.fill);
    onto.stroke.clone_from(&from.stroke);
    onto.shadow.clone_from(&from.shadow);
    onto.corner = from.corner;
    for (i, p) in onto.paras.iter_mut().enumerate() {
        let Some(old) = beside(&from.paras, i) else { continue };
        for (j, r) in p.runs.iter_mut().enumerate() {
            if let Some(old) = beside(&old.runs, j) {
                run_look_of(old, r);
            }
        }
    }
    if let (Some(Chart { series, .. }), Some(old)) = (&mut onto.chart, &from.chart) {
        for (k, s) in series.iter_mut().enumerate() {
            s.color = old.series.get(k).and_then(|ChartSeries { color, .. }| color.clone());
        }
    }
}

fn run_look_of(from: &Run, onto: &mut Run) {
    let f = from.style.clone();
    let RunStyle { font, color, highlight, weight, tracking, caps, .. } = f;
    onto.style = RunStyle { font, weight, color, highlight, tracking, caps, ..onto.style.clone() };
}

/// `creatorLine(creator)`: the title slide's line under the deck's name.
#[must_use]
pub fn creator_line(creator: &str) -> String {
    if kotlin::is_blank(creator) {
        "Deck profile".to_string()
    } else {
        format!("Deck profile \u{b7} {}", kotlin::trim(creator))
    }
}

/// `setCreator(p, name)`: the creator's name, written where the old one was on the title and end slides: the line the
/// profile was made with, and the old name wherever it stands as a word.
#[must_use]
pub fn set_creator(p: &Presentation, name: &str) -> Presentation {
    let mut out = p.clone();
    if p.creator == name {
        return out;
    }
    let (old, line, new_line) = (kotlin::trim(&p.creator), creator_line(&p.creator), creator_line(name));
    let named = |s: &&mut Slide| [slide_layouts::TITLE, slide_layouts::END_CARD].contains(&s.layout.as_str());
    let paras = out.slides.iter_mut().filter(named).flat_map(|s| &mut s.elements).flat_map(|e| &mut e.paras);
    for r in paras.flat_map(|p: &mut Para| &mut p.runs) {
        if r.text == line {
            r.text.clone_from(&new_line);
        } else if kotlin::length(old) >= 2 && !kotlin::is_blank(name) {
            r.text = replace_word(&r.text, old, kotlin::trim(name));
        }
    }
    out.creator = name.to_string();
    out
}

/// `replaceWord(text, word, by)`: every one that stands as a whole word.
#[must_use]
pub fn replace_word(text: &str, word: &str, by: &str) -> String {
    if word.is_empty() {
        return text.to_string();
    }
    let joins = |unit: Option<u16>| unit.is_some_and(kotlin::is_letter_or_digit);
    let mut out = String::new();
    let mut from = 0;
    for (i, found) in text.match_indices(word) {
        let before = text[..i].encode_utf16().last();
        let after = text[i + found.len()..].encode_utf16().next();
        out.push_str(&text[from..i]);
        out.push_str(if joins(before) || joins(after) { word } else { by });
        from = i + found.len();
    }
    out.push_str(&text[from..]);
    out
}

/// `placeIn(stage, w, h, fill)`: a box centred on the stage and shrunk, never grown, to that share of it.
#[must_use]
pub fn place_in(stage: &Box, w: f32, h: f32, fill: f32) -> Box {
    let k = min(1.0, min(stage.w * fill / at_least(w, 1.0), stage.h * fill / at_least(h, 1.0)));
    let (w, h) = (w * k, h * k);
    Box::new(stage.cx() - w / 2.0, stage.cy() - h / 2.0, w, h)
}

/// `retell(p, style)`: told in another style, its whole-deck step moved with it: Build-up ends on the whole deck, the
/// others open with it.
#[must_use]
pub fn retell(p: Presentation, style: &str) -> Presentation {
    if style == p.style {
        return p;
    }
    let deck: Vec<usize> = (0..p.slides.len()).filter(|i| p.slides[*i].deck.is_some()).collect();
    let told = Presentation { style: style.to_string(), ..p };
    let (Some(first), Some(last)) = (deck.first(), deck.last()) else { return told };
    if deck.len() < 2 {
        return told;
    }
    let whole = |i: usize| told.slides[i].deck.as_ref().is_some_and(|f| f.all && f.sections.is_empty());
    let id = |i: usize| [told.slides[i].id.clone()];
    let build_up = style == Presentation::STYLE_BUILD_UP;
    if build_up && whole(*first) && !whole(*last) {
        let (moving, to) = (id(*first), size(*last) + 1);
        present_edits::move_slides(told, &moving, to)
    } else if !build_up && whole(*last) && !whole(*first) {
        let (moving, to) = (id(*last), size(*first));
        present_edits::move_slides(told, &moving, to)
    } else {
        told
    }
}

/// `deckSlides(p)`: how many deck slides "Slides from groups" would replace.
#[must_use]
pub fn deck_slides(p: &Presentation) -> usize {
    p.slides.iter().filter(|s| s.deck.is_some()).count()
}

/// `deckSlidesHoldWork(p)`: whether any of them holds work of the person's own.
#[must_use]
pub fn deck_slides_hold_work(p: &Presentation) -> bool {
    p.slides.iter().any(|s| {
        s.deck
            .as_ref()
            .is_some_and(|d| !kotlin::is_blank(&s.notes) || !kotlin::is_blank(&d.note) || !s.elements.is_empty())
    })
}

/// `number(text, min, max)`: the number typed, held within its bounds, or none when it is not one yet.
///
/// # Errors
///
/// The bounds are upside down, where Kotlin throws.
pub fn number(text: &str, min: f32, max: f32) -> Result<Option<f32>, Thrown> {
    let read = kotlin::to_float_or_null(&kotlin::trim(text).replace(',', "."));
    let Some(v) = read.filter(|v| v.is_finite()) else { return Ok(None) };
    if min > max {
        return Err(Thrown::IllegalArgument);
    }
    Ok(Some(coerce(v, min, max)))
}

/// `SlidePicks`: the slides picked in the sorter: the one in view, and the others picked with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlidePicks {
    /// The slide in view.
    pub current: String,
    /// The others, each once.
    pub picked: Vec<String>,
}

impl SlidePicks {
    /// `SlidePicks(current)`.
    #[must_use]
    pub fn one(id: &str) -> Self {
        Self { current: id.to_string(), picked: Vec::new() }
    }

    /// A slide in view and a set it is taken out of.
    fn of(id: &str, set: impl IntoIterator<Item = String>) -> Self {
        Self { current: id.to_string(), picked: distinct(set.into_iter().filter(|it| it != id)) }
    }

    /// `all(order)`: every picked slide, the one in view included, in the show's order.
    #[must_use]
    pub fn all(&self, order: &[String]) -> Vec<String> {
        order.iter().filter(|id| **id == self.current || self.picked.contains(id)).cloned().collect()
    }

    /// `click(order, id, range, toggle)`: with Shift the run from the one in view, with Ctrl one in or out.
    #[must_use]
    pub fn click(&self, order: &[String], id: &str, range: bool, toggle: bool) -> Self {
        let place = |id: &str| order.iter().position(|it| it == id);
        if range {
            return match (place(&self.current), place(id)) {
                (Some(a), Some(b)) => Self::of(id, order[a.min(b)..=a.max(b)].iter().cloned()),
                _ => Self::one(id),
            };
        }
        if !toggle {
            return Self::one(id);
        }
        let mut set = distinct(self.picked.iter().chain([&self.current]).cloned());
        if let Some(i) = set.iter().position(|it| it == id) {
            set.remove(i);
            let next = order.iter().find(|it| set.contains(it)).cloned();
            return Self::of(next.as_deref().unwrap_or(id), set);
        }
        Self::of(id, set)
    }
}
