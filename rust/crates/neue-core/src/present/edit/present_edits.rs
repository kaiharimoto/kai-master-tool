//! `core/present/edit/PresentEdits.kt`: every change to a presentation as a pure function, shared by the editor's clicks
//! and Ai's tools, and slides and elements copied as text ([`slide_clip`]). Nothing here knows about undo.
//!
//! Parity lane: `present-edits`.

use crate::deck::deck_groups::DeckGroups;
use crate::kotlin;
use crate::kotlin::random::Random;
use crate::kotlinx::Map;
use crate::model::deck::Deck;
use crate::present::present_model::{DeckFocus, DeckSnapshot, Element, Para, Presentation, RunStyle, Slide, SnapGroup};
use crate::present::slide_layouts::{self, present_ids};
use crate::present::stage::webcam_layout::WebcamZone;
use crate::present::{at, distinct, size};

/// What [`snapshot`] takes beside the deck and its groups.
#[derive(Debug, Clone, Default)]
pub struct Taken {
    /// The deck's name.
    pub name: String,
    /// The library deck it is.
    pub deck_id: Option<String>,
    /// How its groups are laid out.
    pub arrangement: String,
    /// The artwork chosen for each card.
    pub arts: Map<i32, i32>,
    /// The groups' palette.
    pub palette: i32,
    /// When.
    pub now: i64,
}

/// `snapshot(deck, groups, …)`: the deck as it stands, for a presentation to keep.
#[must_use]
pub fn snapshot(deck: &Deck, groups: &DeckGroups, taken: Taken) -> DeckSnapshot {
    let ids = |cards: &[crate::model::card::CardId]| cards.iter().map(|c| c.0).collect();
    let kept = |g: &&crate::deck::deck_groups::DeckGroup| SnapGroup {
        id: g.id.clone(),
        name: g.name.clone(),
        color: g.color,
        order: g.order,
    };
    DeckSnapshot {
        deck_id: taken.deck_id,
        name: taken.name,
        main: ids(&deck.main),
        extra: ids(&deck.extra),
        side: ids(&deck.side),
        groups: groups.ordered().iter().map(kept).collect(),
        assignments: Map(groups.assignments.iter().map(|(c, g)| (c.0, g.clone())).collect()),
        fitted: ids(&groups.fitted),
        arrangement: taken.arrangement,
        arts: taken.arts,
        palette: taken.palette,
        taken_at: taken.now,
    }
}

/// What a new presentation starts from.
#[derive(Debug, Clone)]
pub struct Beginning {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The deck it is about.
    pub deck: Option<DeckSnapshot>,
    /// How the deck is told.
    pub style: String,
    /// Its theme.
    pub theme: String,
    /// Its camera.
    pub webcam: WebcamZone,
    /// Who presents it.
    pub creator: String,
    /// When.
    pub now: i64,
}

/// `newProfile(…)`: a title, the whole deck, a slide for each group, the Extra and Side Decks, and an end card.
#[must_use]
pub fn new_profile(from: Beginning, random: &mut Random) -> Presentation {
    let mut title = slide_layouts::slide(slide_layouts::TITLE, random);
    title.title = "Title".to_string();
    let named = from.deck.as_ref().map(|d| d.name.as_str()).filter(|n| !kotlin::is_blank(n));
    let words = [
        named.unwrap_or(&from.name).to_string(),
        if kotlin::is_blank(&from.creator) {
            "Deck profile".to_string()
        } else {
            format!("Deck profile \u{b7} {}", from.creator)
        },
    ];
    for (e, words) in title.elements.iter_mut().zip(words) {
        // The layout's own style, the headline's size, kept; only the words change.
        e.paras = vec![Para::of(&words, first_style(e), Para::ALIGN_CENTER)];
    }
    let decked = from.deck.as_ref().is_some_and(|d| !d.is_empty());
    let mut p = Presentation {
        created_at: from.now,
        updated_at: from.now,
        style: from.style,
        deck: from.deck,
        theme: from.theme,
        webcam: from.webcam,
        creator: from.creator,
        slides: vec![title],
        ..Presentation::new(from.id, from.name)
    };
    if decked {
        p = steps_from_groups(p, random);
    }
    p.slides.push(Slide { title: "End card".to_string(), ..slide_layouts::slide(slide_layouts::END_CARD, random) });
    p
}

/// The style of an element's first run.
pub(crate) fn first_style(e: &Element) -> RunStyle {
    e.paras.first().and_then(|p| p.runs.first()).map_or_else(RunStyle::new, |r| r.style.clone())
}

/// The deck slides replaced by others, where the first of them stood, or after the first slide.
pub(crate) fn with_deck_slides(mut p: Presentation, steps: Vec<Slide>) -> Presentation {
    let first = p.slides.iter().position(|s| s.deck.is_some());
    p.slides.retain(|s| s.deck.is_none());
    // Nothing before the first deck slide is one, so its place among the rest is its own.
    let at = first.unwrap_or(p.slides.len().min(1));
    p.slides.splice(at..at, steps);
    p
}

/// `stepsFromGroups(p, random)`: the whole deck, each group in order, the cards in none, the Extra Deck and the Side
/// Deck, in place of the deck slides there were. Build-up ends on the whole deck.
#[must_use]
pub fn steps_from_groups(p: Presentation, random: &mut Random) -> Presentation {
    let Some(deck) = p.deck.clone() else { return p };
    let mut steps = Vec::new();
    let mut add = |title: &str, focus: DeckFocus| {
        steps.push(Slide {
            title: title.to_string(),
            layout: slide_layouts::DECK.to_string(),
            deck: Some(DeckFocus { title: title.to_string(), ..focus }),
            ..Slide::new(present_ids::next("s", random))
        });
    };
    let build_up = p.style == Presentation::STYLE_BUILD_UP;
    if !build_up {
        add("The deck", DeckFocus::whole());
    }
    let bare = deck.groups.is_empty();
    let cards = |cards: Vec<i32>| DeckFocus { cards, ..DeckFocus::new() };
    let held = deck.distinct();
    for g in deck.ordered() {
        if deck.assignments.0.iter().any(|(id, group)| *group == g.id && held.contains(id)) {
            add(&g.name, DeckFocus { groups: vec![g.id.clone()], ..DeckFocus::new() });
        }
    }
    let loose = |section: &[i32]| -> Vec<i32> {
        distinct(section.iter().copied()).into_iter().filter(|id| deck.group_of(*id).is_none()).collect()
    };
    let rest = loose(&deck.main);
    if !rest.is_empty() && !bare {
        add("The rest", cards(rest));
    }
    if bare && !deck.main.is_empty() {
        let main = vec![DeckSnapshot::SECTION_MAIN.to_string()];
        add("Main Deck", DeckFocus { sections: main, ..DeckFocus::whole() });
    }
    for (title, section) in [("Extra Deck", &deck.extra), ("Side Deck", &deck.side)] {
        let of_none = loose(section);
        if !of_none.is_empty() {
            add(title, cards(of_none));
        }
    }
    if build_up {
        add("The full deck", DeckFocus::whole());
    }
    with_deck_slides(p, steps)
}

// ---- slides ----------------------------------------------------------------------------------------------------------

/// `addSlide(p, slide, after)`: after a slide by its place, or at the end.
#[must_use]
pub fn add_slide(mut p: Presentation, slide: Slide, after: Option<i32>) -> Presentation {
    let n = size(p.slides.len());
    let to = after.unwrap_or(n - 1).wrapping_add(1).clamp(0, n);
    p.slides.insert(at(to), slide);
    p
}

/// `updateSlide(p, id, change)`.
#[must_use]
pub fn update_slide(mut p: Presentation, id: &str, mut change: impl FnMut(Slide) -> Slide) -> Presentation {
    p.slides = p.slides.into_iter().map(|s| if s.id == id { change(s) } else { s }).collect();
    p
}

/// `removeSlides(p, ids)`.
#[must_use]
pub fn remove_slides(mut p: Presentation, ids: &[String]) -> Presentation {
    p.slides.retain(|s| !ids.contains(&s.id));
    p
}

/// `duplicateSlides(p, ids, random)`: a copy straight after each original, with fresh ids throughout.
#[must_use]
pub fn duplicate_slides(mut p: Presentation, ids: &[String], random: &mut Random) -> Presentation {
    let mut out = Vec::with_capacity(p.slides.len() + ids.len());
    for s in p.slides {
        let copy = ids.contains(&s.id).then(|| fresh(&s, random));
        out.push(s);
        out.extend(copy);
    }
    p.slides = out;
    p
}

/// `fresh(slide, random)`: new ids for it, its elements and their builds.
#[must_use]
pub fn fresh(slide: &Slide, random: &mut Random) -> Slide {
    let mut groups = Vec::new();
    Slide {
        id: present_ids::next("s", random),
        elements: slide.elements.iter().map(|e| fresh_element(e, &mut groups, random)).collect(),
        ..slide.clone()
    }
}

/// `freshElement(e, groups, random)`: `groups` holds the new id each group already has.
#[must_use]
pub fn fresh_element(e: &Element, groups: &mut Vec<(String, String)>, random: &mut Random) -> Element {
    let mut out = e.clone();
    out.id = present_ids::next("e", random);
    out.group = e.group.as_ref().map(|g| {
        if let Some((_, known)) = groups.iter().find(|(old, _)| old == g) {
            return known.clone();
        }
        let made = present_ids::next("g", random);
        groups.push((g.clone(), made.clone()));
        made
    });
    for a in &mut out.animations {
        a.id = present_ids::next("a", random);
    }
    out
}

/// `moveSlides(p, ids, to)`: moved together, so the first stands at `to`.
#[must_use]
pub fn move_slides(mut p: Presentation, ids: &[String], to: i32) -> Presentation {
    let before = p.slides.iter().take(usize::try_from(to).unwrap_or(0)).filter(|s| !ids.contains(&s.id)).count();
    let (moving, mut rest): (Vec<Slide>, Vec<Slide>) = p.slides.into_iter().partition(|s| ids.contains(&s.id));
    rest.splice(before..before, moving);
    p.slides = rest;
    p
}

// ---- elements --------------------------------------------------------------------------------------------------------

/// `addElements(p, slideId, elements)`: on top.
#[must_use]
pub fn add_elements(p: Presentation, slide_id: &str, elements: &[Element]) -> Presentation {
    update_slide(p, slide_id, |mut s| {
        s.elements.extend_from_slice(elements);
        s
    })
}

/// `updateElements(p, slideId, ids, change)`: one a module made is marked edited, so a refresh leaves it.
#[must_use]
pub fn update_elements(
    p: Presentation,
    slide_id: &str,
    ids: &[String],
    change: impl Fn(Element) -> Element,
) -> Presentation {
    update_slide(p, slide_id, |mut s| {
        let made = s.module.is_some();
        let changed = |e: Element| {
            if !ids.contains(&e.id) {
                return e;
            }
            let e = change(e);
            Element { edited: e.edited || made, ..e }
        };
        s.elements = s.elements.into_iter().map(changed).collect();
        s
    })
}

/// `removeElements(p, slideId, ids)`.
#[must_use]
pub fn remove_elements(p: Presentation, slide_id: &str, ids: &[String]) -> Presentation {
    update_slide(p, slide_id, |mut s| {
        s.elements.retain(|e| !ids.contains(&e.id));
        s
    })
}

/// `duplicateElements(p, slideId, ids, offset, random)`: copies on top, nudged so they show, and their ids.
#[must_use]
pub fn duplicate_elements(
    p: Presentation,
    slide_id: &str,
    ids: &[String],
    offset: f32,
    random: &mut Random,
) -> (Presentation, Vec<String>) {
    let Some(slide) = p.slide(slide_id) else { return (p, Vec::new()) };
    let mut groups = Vec::new();
    let mut copies = Vec::new();
    for e in slide.elements.iter().filter(|e| ids.contains(&e.id)) {
        let mut e = fresh_element(e, &mut groups, random);
        let by = if e.anchor == Element::ANCHOR_STAGE { 0.02 } else { offset };
        e.x += by;
        e.y += by;
        copies.push(e);
    }
    let made = copies.iter().map(|e| e.id.clone()).collect();
    (add_elements(p, slide_id, &copies), made)
}

/// `FORWARD`.
pub const FORWARD: &str = "FORWARD";
/// `BACKWARD`.
pub const BACKWARD: &str = "BACKWARD";
/// `FRONT`.
pub const FRONT: &str = "FRONT";
/// `BACK`.
pub const BACK: &str = "BACK";

/// `order(p, slideId, ids, how)`: up or down the drawing order, the last on top.
#[must_use]
pub fn order(p: Presentation, slide_id: &str, ids: &[String], how: &str) -> Presentation {
    update_slide(p, slide_id, |mut s| {
        let picked = |e: &Element| ids.contains(&e.id);
        let list = &mut s.elements;
        match how {
            FRONT => list.sort_by_key(|e| picked(e)),
            BACK => list.sort_by_key(|e| !picked(e)),
            FORWARD => {
                for i in (1..list.len()).rev() {
                    if picked(&list[i - 1]) && !picked(&list[i]) {
                        list.swap(i - 1, i);
                    }
                }
            }
            BACKWARD => {
                for i in 1..list.len() {
                    if picked(&list[i]) && !picked(&list[i - 1]) {
                        list.swap(i - 1, i);
                    }
                }
            }
            _ => {}
        }
        s
    })
}

/// `group(p, slideId, ids, random)`: made one group.
#[must_use]
pub fn group(p: Presentation, slide_id: &str, ids: &[String], random: &mut Random) -> Presentation {
    if distinct(ids).len() < 2 {
        return p;
    }
    let g = present_ids::next("g", random);
    update_elements(p, slide_id, ids, |e| Element { group: Some(g.clone()), ..e })
}

/// `ungroup(p, slideId, ids)`.
#[must_use]
pub fn ungroup(p: Presentation, slide_id: &str, ids: &[String]) -> Presentation {
    update_elements(p, slide_id, ids, |e| Element { group: None, ..e })
}

/// `withGroups(slide, ids)`: widened to every element that shares a group with one of them: what a click selects.
#[must_use]
pub fn with_groups(slide: &Slide, ids: &[String]) -> Vec<String> {
    let groups: Vec<&String> =
        slide.elements.iter().filter(|e| ids.contains(&e.id)).filter_map(|e| e.group.as_ref()).collect();
    let sharing = slide.elements.iter().filter(|e| e.group.as_ref().is_some_and(|g| groups.contains(&g)));
    distinct(ids.iter().cloned().chain(sharing.map(|e| e.id.clone())))
}

/// `SlideClip`: elements and slides copied and pasted as text, so they travel by the ordinary clipboard between
/// presentations, windows and devices.
pub mod slide_clip {
    use crate::kotlinx::{self, Failure};
    use crate::present::present_codec::{JSON, geometry};
    use crate::present::present_model::{Element, Slide};

    /// `ELEMENTS`: what a copy of elements begins with.
    pub const ELEMENTS: &str = "NMTELEM1:";
    /// `SLIDES`: and one of slides.
    pub const SLIDES: &str = "NMTSLIDE1:";

    /// `elements(list)`.
    ///
    /// # Errors
    ///
    /// A float that is not finite.
    pub fn elements(list: &Vec<Element>) -> Result<String, Failure> {
        Ok(format!("{ELEMENTS}{}", kotlinx::encode(list, &JSON)?))
    }

    /// `slides(list)`.
    ///
    /// # Errors
    ///
    /// A float that is not finite.
    pub fn slides(list: &Vec<Slide>) -> Result<String, Failure> {
        Ok(format!("{SLIDES}{}", kotlinx::encode(list, &JSON)?))
    }

    /// `readElements(text)`: each one's place made sane; none when the text is not a copy of elements.
    #[must_use]
    pub fn read_elements(text: Option<&str>) -> Option<Vec<Element>> {
        let read: Vec<Element> = kotlinx::decode(text?.strip_prefix(ELEMENTS)?, &JSON).ok()?;
        Some(read.into_iter().map(geometry::sane).collect())
    }

    /// `readSlides(text)`.
    #[must_use]
    pub fn read_slides(text: Option<&str>) -> Option<Vec<Slide>> {
        let read: Vec<Slide> = kotlinx::decode(text?.strip_prefix(SLIDES)?, &JSON).ok()?;
        let sane = |s: Slide| Slide { elements: s.elements.into_iter().map(geometry::sane).collect(), ..s };
        Some(read.into_iter().map(sane).collect())
    }
}
