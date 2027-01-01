//! What the editor's keys, menus and buttons do (`EditorActions.kt` and the insertions of `PresentEditor.kt`): one function each,
//! so a key and the menu under a right-click do the same thing to the same presentation. Each says what is to be said of it.

use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::present::edit::present_edits::{self, slide_clip};
use neue_core::present::edit::{editor_edits, rich_text};
use neue_core::present::placeholders;
use neue_core::present::play::present_show::CompiledShow;
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::{
    DeckFocus, DeckSnapshot, Element, Fill, Para, Presentation, RunStyle, Slide, Stroke, type_name,
};
use neue_core::present::slide_layouts::{self, present_ids};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::Box;
use neue_core::ydk::deck_exports;

use super::holder::{Presentations, Tab};

/// What is said once it is done; nothing for most.
pub type Said = Option<String>;

/// [`Said`], out of plain words.
macro_rules! said {
    ($words:literal) => {
        Some($words.to_string())
    };
}

/// `newElementId()`.
pub fn new_element(present: &mut Presentations, kind: &str) -> Element {
    Element::new(present_ids::next("e", present.random()), kind)
}

/// The slide in view changed by `change`, one step of Undo called `label`.
pub fn on_slide(present: &mut Presentations, label: &str, coalesce: Option<&str>, change: impl FnMut(Slide) -> Slide) {
    let Some(id) = present.slide().map(|slide| slide.id.clone()) else { return };
    present.edit(label, coalesce, |p, _| present_edits::update_slide(p, &id, change));
}

/// The elements `ids` of the slide in view changed by `change`.
pub fn on_elements(
    present: &mut Presentations,
    ids: &[String],
    label: &str,
    coalesce: Option<&str>,
    change: impl Fn(Element) -> Element,
) {
    let Some(id) = present.slide().map(|slide| slide.id.clone()) else { return };
    present.edit(label, coalesce, |p, _| present_edits::update_elements(p, &id, ids, change));
}

/// The elements selected.
pub fn selected(present: &Presentations) -> Vec<&Element> {
    let elements = present.slide().map_or(&[][..], |slide| &slide.elements);
    elements.iter().filter(|e| present.selection.contains(&e.id)).collect()
}

/// `copy(h)`: what is selected, else the slides picked in the sorter or the one in view, kept here and as the words that put them
/// on the system's clipboard, with what is said of it. None when there is nothing to copy.
pub fn copy(present: &mut Presentations) -> Option<(String, String)> {
    let elements: Vec<Element> = selected(present).into_iter().cloned().collect();
    if !elements.is_empty() {
        let words = if elements.len() == 1 { "Copied".to_string() } else { format!("Copied {}", elements.len()) };
        let text = slide_clip::elements(&elements).ok()?;
        (present.clipboard, present.clipboard_slides) = (elements, Vec::new());
        return Some((text, words));
    }
    let picked = present.picked_slides();
    let open = present.open()?;
    let slides: Vec<Slide> = picked.iter().filter_map(|id| open.slide(id)).cloned().collect();
    let words = match slides.len() {
        0 => return None,
        1 => "Copied the slide".to_string(),
        n => format!("Copied {n} slides"),
    };
    let text = slide_clip::slides(&slides).ok()?;
    (present.clipboard, present.clipboard_slides) = (Vec::new(), slides);
    Some((text, words))
}

/// `paste(h)`: what was copied, onto the slide in view: elements nudged so they show, or slides after it. Whether there was
/// anything.
pub fn paste(present: &mut Presentations) -> bool {
    let Some(slide) = present.slide() else { return false };
    let at = present.slide_index();
    if !present.clipboard.is_empty() {
        let same = present.clipboard.iter().all(|e| slide.element(&e.id).is_some());
        let slide = slide.id.clone();
        let mut groups = Vec::new();
        let taken = std::mem::take(&mut present.clipboard);
        let fresh = |e: &Element| {
            let mut e = present_edits::fresh_element(e, &mut groups, present.random());
            if same {
                let by = if e.anchor == Element::ANCHOR_STAGE { 0.02 } else { 24.0 };
                e.x += by;
                e.y += by;
            }
            e
        };
        let copies: Vec<Element> = taken.iter().map(fresh).collect();
        present.edit("Paste", None, |p, _| present_edits::add_elements(p, &slide, &copies));
        present.selection = copies.iter().map(|e| e.id.clone()).collect();
        present.clipboard = copies;
        return true;
    }
    if present.clipboard_slides.is_empty() {
        return false;
    }
    let taken = present.clipboard_slides.clone();
    let fresh: Vec<Slide> = taken.iter().map(|slide| present_edits::fresh(slide, present.random())).collect();
    let last = fresh.last().map(|slide| slide.id.clone());
    present.edit("Paste slides", None, |p, _| {
        let after = i32::try_from(at).unwrap_or(0);
        (after..).zip(fresh).fold(p, |p, (after, slide)| present_edits::add_slide(p, slide, Some(after)))
    });
    present.turn_to(last.as_deref());
    true
}

/// `duplicate(h)`: the selection, which the next drag carries; or the slides picked.
pub fn duplicate(present: &mut Presentations) {
    let Some(slide) = present.slide().map(|slide| slide.id.clone()) else { return };
    if !present.selection.is_empty() {
        let ids = present.selection.clone();
        let mut made = Vec::new();
        present.edit("Duplicate", None, |p, random| {
            let (p, copies) = present_edits::duplicate_elements(p, &slide, &ids, 24.0, random);
            made = copies;
            p
        });
        present.selection = made;
        present.just_duplicated = true;
        return;
    }
    duplicate_slides(present, &present.picked_slides());
    let next = present.open().and_then(|p| p.slides.get(p.index_of(&slide)? + 1)).map(|slide| slide.id.clone());
    present.turn_to(next.as_deref());
}

/// `ids` duplicated, each beside itself.
pub fn duplicate_slides(present: &mut Presentations, ids: &[String]) {
    let label = if ids.len() == 1 { "Duplicate slide".into() } else { format!("Duplicate {} slides", ids.len()) };
    present.edit(&label, None, |p, random| present_edits::duplicate_slides(p, ids, random));
    present.picked.clear();
}

/// `deleteSelection(h)`: what is selected; the camera picked, which is hidden on this slide; or, only when the sorter was pressed
/// last, the slides picked there. One Backspace after a click on the canvas once took the whole slide.
pub fn delete(present: &mut Presentations) -> Said {
    let slide = present.slide()?.id.clone();
    if !present.selection.is_empty() {
        let ids = std::mem::take(&mut present.selection);
        present.edit("Delete", None, |p, _| present_edits::remove_elements(p, &slide, &ids));
        return None;
    }
    if present.camera_picked {
        on_slide(present, "Hide the camera here", None, |slide| camera_at(slide, Slide::CAMERA_HIDDEN));
        present.camera_picked = false;
        return said!("The camera is hidden on this slide: the Slide tab brings it back");
    }
    if present.sorter_focused {
        delete_slides(present)
    } else {
        said!("Select something to delete, or a slide in the list")
    }
}

/// A slide with its camera at one of the named places.
pub fn camera_at(slide: Slide, place: &str) -> Slide {
    Slide { camera: place.to_string(), camera_box: None, ..slide }
}

/// `deleteSlides(h)`: those picked in the sorter, or the one in view; a presentation keeps one.
pub fn delete_slides(present: &mut Presentations) -> Said {
    let ids = present.picked_slides();
    let count = present.open()?.slides.len();
    if ids.len() >= count {
        return said!("A presentation keeps one slide");
    }
    let at = present.slide_index();
    let label = if ids.len() == 1 { "Delete slide".into() } else { format!("Delete {} slides", ids.len()) };
    present.edit(&label, None, |p, _| present_edits::remove_slides(p, &ids));
    let next = present.open().and_then(|p| p.slides.get(at).or(p.slides.last())).map(|slide| slide.id.clone());
    present.turn_to(next.as_deref());
    present.picked.clear();
    None
}

/// The next thing on the slide selected in the order they are stacked, or the one before, round at the ends, with the group it is in
/// (B1614). Whether there is any.
pub fn step(present: &mut Presentations, on: bool) -> bool {
    let Some(slide) = present.slide() else { return false };
    let all: Vec<String> = slide.elements.iter().map(|e| e.id.clone()).collect();
    if all.is_empty() {
        return false;
    }
    let held = |id: &String| present.selection.contains(id);
    // On from the last of what is selected, and back from the first of it, so a group is one stop.
    let next = if on {
        all.iter().rposition(held).map_or(0, |at| (at + 1) % all.len())
    } else {
        all.iter().position(held).map_or(all.len() - 1, |at| (at + all.len() - 1) % all.len())
    };
    present.selection = present.group_of(&all[next]);
    (present.camera_picked, present.sorter_focused) = (false, false);
    true
}

/// The words selected written in, as two clicks on them do. Whether there are any.
pub fn write(present: &mut Presentations) -> bool {
    let [one] = selected(present)[..] else { return false };
    let words = [Element::TEXT, Element::SHAPE].contains(&one.kind.as_str()) && !one.locked;
    if words {
        present.writing = Some(one.id.clone());
    }
    words
}

/// `selectAll(h)`.
pub fn select_all(present: &mut Presentations) {
    present.selection =
        present.slide().map(|slide| slide.elements.iter().map(|e| e.id.clone()).collect()).unwrap_or_default();
}

/// `reorder(h, how)`: up or down the slide's order, by one of [`present_edits`]' words.
pub fn reorder(present: &mut Presentations, how: &str) {
    let Some(slide) = present.slide().map(|slide| slide.id.clone()) else { return };
    let ids = present.selection.clone();
    if !ids.is_empty() {
        present.edit("Order", None, |p, _| present_edits::order(p, &slide, &ids, how));
    }
}

/// `group(h, on)`.
pub fn group(present: &mut Presentations, on: bool) {
    let Some(slide) = present.slide().map(|slide| slide.id.clone()) else { return };
    let ids = present.selection.clone();
    if ids.is_empty() {
        return;
    }
    if on {
        present.edit("Group", None, |p, random| present_edits::group(p, &slide, &ids, random));
    } else {
        present.edit("Ungroup", None, |p, _| present_edits::ungroup(p, &slide, &ids));
    }
}

/// `setLocked(h, locked)`.
pub fn lock(present: &mut Presentations, locked: bool) {
    let ids = present.selection.clone();
    on_elements(present, &ids, if locked { "Lock" } else { "Unlock" }, None, |e| Element { locked, ..e });
}

/// `nudge(h, dx, dy)`: the selection or the camera a step along, or with neither the slide before or after.
pub fn nudge(present: &mut Presentations, dx: f32, dy: f32) {
    let (Some(open), Some(slide)) = (present.open(), present.slide()) else { return };
    let at = present.slide_index();
    if present.selection.is_empty() && present.camera_picked {
        let Some(zone) = slide_camera::zone(open, slide) else { return };
        let to = Box::new(zone.x + dx, zone.y + dy, zone.w, zone.h);
        on_slide(present, "Move the camera", Some("nudge"), |slide| slide_camera::moved(slide, &to));
        return;
    }
    if present.selection.is_empty() {
        let next = if dx + dy > 0.0 { at.checked_add(1) } else { at.checked_sub(1) };
        let next = next.and_then(|next| open.slides.get(next)).map(|slide| slide.id.clone());
        if next.is_some() {
            present.turn_to(next.as_deref());
        }
        return;
    }
    let stage = stage(open, at);
    let ids = present.selection.clone();
    on_elements(present, &ids, "Nudge", Some("nudge"), |e| {
        if e.locked {
            return e;
        }
        let b = geometry::of(&e, &stage);
        geometry::place(&e, &Box::new(b.x + dx, b.y + dy, b.w, b.h), &stage)
    });
}

/// The room the camera leaves on slide `at`.
fn stage(open: &Presentation, at: usize) -> Box {
    CompiledShow::new(open.clone()).stage(i32::try_from(at).unwrap_or(0))
}

/// Bold, italic or underlined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Weight 700.
    Bold,
    /// Slanted.
    Italic,
    /// Underlined.
    Underline,
}

impl Mark {
    fn on(self, style: &RunStyle) -> bool {
        match self {
            Mark::Bold => style.weight.unwrap_or(0) >= 700,
            Mark::Italic => style.italic,
            Mark::Underline => style.underline,
        }
    }

    fn set(self, style: RunStyle, on: bool) -> RunStyle {
        match self {
            Mark::Bold => RunStyle { weight: Some(if on { 700 } else { 400 }), ..style },
            Mark::Italic => RunStyle { italic: on, ..style },
            Mark::Underline => RunStyle { underline: on, ..style },
        }
    }
}

/// `textStyle(h, …)`: on the words selected while they are written in place (`span`, in UTF-16 units; all of them when it is
/// empty), else on every word of what is selected. On everywhere already, it comes off.
pub fn mark(present: &mut Presentations, mark: Mark, span: (i32, i32)) {
    if let Some(id) = present.writing.clone() {
        let Some(e) = present.slide().and_then(|slide| slide.element(&id)) else { return };
        let all = i32::try_from(kotlin::length(&rich_text::flatten(&e.paras).0)).unwrap_or(i32::MAX);
        let (start, end) = if span.0 == span.1 { (0, all) } else { (span.0.min(span.1), span.0.max(span.1)) };
        let on = !mark.on(&rich_text::style_of(&e.paras, start, end));
        on_elements(present, &[id], "Style", None, |e| Element {
            paras: rich_text::restyle(&e.paras, start, end, |style| mark.set(style, on)),
            ..e
        });
        return;
    }
    let words: Vec<&Element> = selected(present).into_iter().filter(|e| !e.paras.is_empty()).collect();
    if words.is_empty() {
        return;
    }
    let on = !words.iter().flat_map(|e| &e.paras).flat_map(|p| &p.runs).all(|run| mark.on(&run.style));
    let ids: Vec<String> = words.iter().map(|e| e.id.clone()).collect();
    on_elements(present, &ids, "Style", None, |mut e| {
        for run in e.paras.iter_mut().flat_map(|p| &mut p.runs) {
            run.style = mark.set(run.style.clone(), on);
        }
        e
    });
}

/// `toggleFocusCard(h, slide, id)`: a card in or out of what a deck slide talks about.
pub fn toggle_focus(present: &mut Presentations, id: i32) {
    on_slide(present, "Focus", None, |slide| {
        let deck = slide.deck.clone().map(|mut focus| {
            if focus.cards.contains(&id) {
                focus.cards.retain(|card| *card != id);
            } else {
                focus.cards.push(id);
            }
            DeckFocus { all: false, ..focus }
        });
        Slide { deck, ..slide }
    });
}

// ---- what is put on a slide

/// `insertElement(h, e, edit)`: on top of the slide in view and selected, its words being written when it is `edit`ed.
pub fn insert(present: &mut Presentations, e: Element, edit: bool) {
    let Some(slide) = present.slide().map(|slide| slide.id.clone()) else { return };
    let label = format!("Add {}", kotlin::lowercase(type_name(&e.kind)));
    let id = e.id.clone();
    present.edit(&label, None, |p, _| present_edits::add_elements(p, &slide, &[e]));
    present.selection = vec![id.clone()];
    present.camera_picked = false;
    present.tab = Tab::Element;
    if edit {
        present.writing = Some(id);
    }
}

/// `insertSized(h, e, edit)`: at its own size, in the room the camera leaves, shrunk to fit and never under it.
pub fn insert_sized(present: &mut Presentations, e: Element, edit: bool) {
    let Some(open) = present.open() else { return };
    let b = editor_edits::place_in(&stage(open, present.slide_index()), e.w, e.h, FILL);
    let anchor = Element::ANCHOR_CANVAS.to_string();
    insert(present, Element { x: b.x, y: b.y, w: b.w, h: b.h, anchor, ..e }, edit);
}

/// How much of the room something put on a slide takes at most (`placeIn`'s own).
const FILL: f32 = 0.9;

/// Text, its words selected to be written over.
pub fn insert_text(present: &mut Presentations) {
    let e = new_element(present, Element::TEXT);
    let paras = vec![Para::of("Text", RunStyle::new(), Para::ALIGN_LEFT)];
    insert_sized(present, Element { w: 800.0, h: 160.0, paras, role: Element::ROLE_BODY.into(), ..e }, true);
}

/// One of the shapes.
pub fn insert_shape(present: &mut Presentations, kind: &str) {
    let line = kind == Element::SHAPE_LINE || kind == Element::SHAPE_ARROW_LINE;
    let e = Element {
        w: 400.0,
        h: if line { 20.0 } else { 300.0 },
        shape: kind.to_string(),
        corner: if kind == Element::SHAPE_ROUNDED { 32.0 } else { 0.0 },
        fill: (!line).then(|| Fill::solid("@accent")),
        stroke: line.then(|| Stroke { color: "@line".into(), width: 6.0, ..Stroke::new() }),
        ..new_element(present, Element::SHAPE)
    };
    insert_sized(present, e, false);
}

/// The whole deck in a picture of it, over all the room there is.
pub fn insert_deck(present: &mut Presentations) {
    let e = new_element(present, Element::DECK);
    let anchor = Element::ANCHOR_STAGE.to_string();
    insert(present, Element { w: 1.0, h: 1.0, anchor, focus: Some(DeckFocus::whole()), ..e }, false);
}

/// A number, a table or a chart, waiting for its own.
pub fn insert_figure(present: &mut Presentations, kind: &str) {
    let e = new_element(present, kind);
    let e = match kind {
        Element::STAT => Element { w: 800.0, h: 420.0, stat: Some(placeholders::stat()), ..e },
        Element::TABLE => Element { w: 1200.0, h: 420.0, table: placeholders::table(), ..e },
        _ => Element { w: 1200.0, h: 600.0, chart: Some(placeholders::chart()), ..e },
    };
    insert_sized(present, e, false);
}

/// The deck's own code, for whoever watches to scan.
pub fn insert_code(present: &mut Presentations) {
    let Some(code) = present.open().and_then(|p| p.deck.as_ref()).map(code_of) else { return };
    let e = new_element(present, Element::QR);
    insert_sized(present, Element { w: 400.0, h: 400.0, qr: Some(code), ..e }, false);
}

/// `code(p)`: a deck's `ydke://` address.
pub fn code_of(deck: &DeckSnapshot) -> String {
    let ids = |of: &[i32]| of.iter().map(|id| CardId(*id)).collect();
    deck_exports::ydke_encode(&Deck { main: ids(&deck.main), extra: ids(&deck.extra), side: ids(&deck.side) })
}

/// `addPictureBytes(h, bytes, extension)`: a picture kept with the presentation and put on the slide in its own shape.
pub fn insert_picture(present: &mut Presentations, bytes: Vec<u8>, extension: &str) -> Said {
    let (name, (wide, high)) = match present.put_media(bytes, extension) {
        Ok(kept) => kept,
        Err(why) => return Some(why),
    };
    let shape = wide as f32 / high.max(1) as f32;
    let w = (600.0 * shape).min(900.0);
    let e = new_element(present, Element::IMAGE);
    insert_sized(present, Element { w, h: w / shape, media: Some(name), ..e }, false);
    None
}

/// `addSlide(h, layout)`: after the one in view.
pub fn add_slide(present: &mut Presentations, layout: &str) -> Said {
    let open = present.open()?;
    let (decked, webcam, at) = (open.deck.is_some(), open.webcam.enabled, present.slide_index());
    // A slide of the deck with no deck to show is a blank one.
    let of = if layout == slide_layouts::DECK && !decked { slide_layouts::BLANK } else { layout };
    let slide = slide_layouts::slide(of, present.random());
    let id = slide.id.clone();
    present.edit("New slide", None, |p, _| present_edits::add_slide(p, slide, i32::try_from(at).ok()));
    present.turn_to(Some(&id));
    present.selection.clear();
    present.picked.clear();
    if layout == slide_layouts::CAMERA_BIG && !webcam {
        return said!("The webcam is off: turn it on in the Theme tab to give it this room");
    }
    None
}

/// `pickCamera(h)`: the camera picked on the slide in view, to be dragged where it should stand here: the webcam turned on first
/// when it is off, in one step, and brought back where it was hidden.
pub fn pick_camera(present: &mut Presentations) -> Said {
    let slide = present.slide()?.id.clone();
    present.edit("Camera", None, |mut p, _| {
        p.webcam.enabled = true;
        present_edits::update_slide(p, &slide, |s| {
            if s.camera == Slide::CAMERA_HIDDEN { Slide { camera: Slide::CAMERA_DEFAULT.into(), ..s } } else { s }
        })
    });
    present.selection.clear();
    present.camera_picked = true;
    present.tab = Tab::Element;
    said!("Drag the camera where it should stand on this slide")
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::Run;

    use super::super::files::Files;
    use super::*;
    use crate::shell::Waker;

    fn holder() -> Presentations {
        let mut present = Presentations::new(Files::default(), Waker::default());
        let word = |id: &str, x: f32| Element {
            x,
            y: 10.0,
            paras: vec![Para::of("Made-up words", RunStyle::new(), Para::ALIGN_LEFT)],
            ..Element::new(id, Element::TEXT)
        };
        let slide = |id: &str| Slide { elements: vec![word("a", 0.0), word("b", 500.0)], ..Slide::new(id) };
        let deck = DeckSnapshot { main: vec![1, 1, 2], ..DeckSnapshot::new() };
        let slides = vec![slide("s1"), slide("s2"), slide("s3")];
        present.create(Presentation { slides, deck: Some(deck), ..Presentation::new("p", "P") });
        present
    }

    fn ids(present: &Presentations) -> Vec<String> {
        present.open().expect("open").slides.iter().map(|slide| slide.id.clone()).collect()
    }

    fn place(present: &Presentations, id: &str) -> (i32, i32) {
        let e = present.slide().and_then(|slide| slide.element(id)).expect("the element");
        (e.x as i32, e.y as i32)
    }

    #[test]
    fn what_is_copied_is_pasted_beside_itself_and_at_its_place_elsewhere() {
        let mut present = holder();
        present.selection = vec!["a".into()];
        let (text, words) = copy(&mut present).expect("copied");
        assert_eq!(words, "Copied");
        assert_eq!(slide_clip::read_elements(Some(&text)).expect("read back").len(), 1);
        assert!(paste(&mut present));
        let new = present.selection[0].clone();
        assert_eq!((new == "a", place(&present, &new)), (false, (24, 34)));
        paste(&mut present);
        assert_eq!(place(&present, &present.selection[0].clone()), (48, 58), "and again beside that");
        present.turn_to(Some("s2"));
        paste(&mut present);
        assert_eq!(place(&present, &present.selection[0].clone()), (48, 58));
    }

    #[test]
    fn slides_picked_in_the_sorter_are_copied_and_pasted_after_the_one_in_view() {
        let mut present = holder();
        present.picked = vec!["s3".into()];
        assert_eq!(copy(&mut present).expect("copied").1, "Copied 2 slides");
        assert!(paste(&mut present));
        let order = ids(&present);
        assert_eq!((order.len(), order[0].as_str(), order[3].as_str()), (5, "s1", "s2"));
        assert_eq!(present.slide_index(), 2, "the last of them");
        let mut nothing = Presentations::new(Files::default(), Waker::default());
        assert!(copy(&mut nothing).is_none() && !paste(&mut nothing));
    }

    #[test]
    fn delete_takes_a_slide_only_from_the_sorter() {
        let mut present = holder();
        assert_eq!(delete(&mut present).as_deref(), Some("Select something to delete, or a slide in the list"));
        assert_eq!(ids(&present).len(), 3);
        present.sorter_focused = true;
        present.turn_to(Some("s2"));
        assert_eq!(delete(&mut present), None);
        assert_eq!((ids(&present), present.slide_index()), (vec!["s1".to_string(), "s3".into()], 1));
        delete(&mut present);
        assert_eq!((ids(&present), present.slide_index()), (vec!["s1".to_string()], 0), "the last takes its place");
        assert_eq!(delete(&mut present).as_deref(), Some("A presentation keeps one slide"));
        present.undo();
        present.turn_to(Some("s3"));
        present.picked = vec!["s1".into()];
        assert_eq!(delete(&mut present).as_deref(), Some("A presentation keeps one slide"));
        present.camera_picked = true;
        assert!(delete(&mut present).expect("said").starts_with("The camera is hidden"));
        assert_eq!(present.slide().expect("a slide").camera, Slide::CAMERA_HIDDEN);
        present.selection = vec!["a".into()];
        delete(&mut present);
        assert_eq!(present.slide().expect("a slide").elements.len(), 1);
    }

    #[test]
    fn an_arrow_moves_what_is_selected_else_turns_the_slide() {
        let mut present = holder();
        nudge(&mut present, 0.0, -2.0);
        assert_eq!(present.slide_index(), 0, "nothing before the first");
        nudge(&mut present, 20.0, 0.0);
        assert_eq!(present.slide_index(), 1);
        present.selection = vec!["a".into(), "b".into()];
        on_elements(&mut present, &["b".into()], "Lock", None, |e| Element { locked: true, ..e });
        nudge(&mut present, 2.0, 0.0);
        nudge(&mut present, 20.0, 0.0);
        assert_eq!((place(&present, "a"), place(&present, "b")), ((22, 10), (500, 10)));
        present.undo();
        assert_eq!(place(&present, "a"), (0, 10), "a run of nudges is one step");
        present.selection.clear();
        assert_eq!(pick_camera(&mut present).as_deref(), Some("Drag the camera where it should stand on this slide"));
        let before =
            slide_camera::zone(present.open().expect("open"), present.slide().expect("a slide")).expect("a zone");
        nudge(&mut present, -20.0, 0.0);
        let after = present.slide().and_then(|slide| slide.camera_box.clone()).expect("a box of its own");
        assert_eq!((before.x - after.x) as i32, 20);
    }

    #[test]
    fn a_mark_comes_off_where_it_is_on_everywhere() {
        let mut present = holder();
        present.selection = vec!["a".into(), "b".into()];
        let bold = |present: &Presentations| -> Vec<bool> {
            let slide = present.slide().expect("a slide");
            slide
                .elements
                .iter()
                .flat_map(|e| &e.paras)
                .flat_map(|p| &p.runs)
                .map(|r| Mark::Bold.on(&r.style))
                .collect()
        };
        mark(&mut present, Mark::Bold, (0, 0));
        assert_eq!(bold(&present), [true, true]);
        present.writing = Some("a".into());
        mark(&mut present, Mark::Bold, (7, 0));
        assert_eq!(bold(&present), [false, true, true], "the words selected alone");
        mark(&mut present, Mark::Italic, (3, 3));
        let runs: Vec<Run> = present.slide().expect("a slide").elements[0].paras[0].runs.clone();
        assert!(runs.iter().all(|run| run.style.italic), "all of them where none is");
        present.writing = None;
        mark(&mut present, Mark::Bold, (0, 0));
        mark(&mut present, Mark::Bold, (0, 0));
        let slide = present.slide().expect("a slide");
        let weights = slide.elements.iter().flat_map(|e| &e.paras).flat_map(|p| &p.runs).map(|r| r.style.weight);
        assert!(weights.clone().all(|weight| weight == Some(400)), "{:?}", weights.collect::<Vec<_>>());
    }

    #[test]
    fn what_is_put_on_a_slide_is_selected_and_never_under_the_camera() {
        let mut present = holder();
        pick_camera(&mut present);
        insert_shape(&mut present, Element::SHAPE_ELLIPSE);
        let (open, slide) = (present.open().expect("open"), present.slide().expect("a slide"));
        let zone = slide_camera::zone(open, slide).expect("a zone");
        let e = selected(&present)[0].clone();
        assert!(!Box::new(e.x, e.y, e.w, e.h).intersects(&zone));
        assert_eq!((present.tab, present.camera_picked, present.steps().0), (Tab::Element, false, Some("Add shape")));
        insert_text(&mut present);
        assert_eq!(present.writing.as_ref(), present.selection.first());
        for kind in [Element::STAT, Element::TABLE, Element::CHART] {
            insert_figure(&mut present, kind);
            assert_eq!(selected(&present)[0].kind, kind);
        }
        insert_code(&mut present);
        assert!(selected(&present)[0].qr.as_ref().is_some_and(|code| code.starts_with("ydke://")));
        insert_deck(&mut present);
        assert_eq!(selected(&present)[0].anchor, Element::ANCHOR_STAGE);
        assert_eq!(
            insert_picture(&mut present, vec![1, 2, 3], "png").as_deref(),
            Some("That is not a picture Neue can read.")
        );
    }

    #[test]
    fn a_new_slide_comes_after_the_one_in_view() {
        let mut present = holder();
        present.turn_to(Some("s2"));
        assert_eq!(add_slide(&mut present, slide_layouts::TITLE_BODY), None);
        assert_eq!((present.slide_index(), ids(&present).len()), (2, 4));
        assert!(add_slide(&mut present, slide_layouts::CAMERA_BIG).expect("said").starts_with("The webcam is off"));
        duplicate(&mut present);
        assert_eq!((present.slide_index(), ids(&present).len()), (4, 6));
        // Picked in the sorter, they are let go of once there are two of each: the next is of the one in view alone.
        present.picked = vec!["s1".into(), "s2".into()];
        duplicate(&mut present);
        assert_eq!((ids(&present).len(), present.picked.len()), (9, 0));
        duplicate(&mut present);
        assert_eq!(ids(&present).len(), 10);
    }

    #[test]
    fn every_thing_on_a_slide_is_selected_what_is_locked_with_it() {
        let mut present = holder();
        on_elements(&mut present, &["b".into()], "Lock", None, |e| Element { locked: true, ..e });
        select_all(&mut present);
        assert_eq!(present.selection, ["a", "b"]);
    }

    #[test]
    fn a_card_goes_in_and_out_of_what_a_deck_slide_talks_about() {
        let mut present = holder();
        on_slide(&mut present, "Deck", None, |slide| Slide { deck: Some(DeckFocus::whole()), ..slide });
        let focus = |present: &Presentations| present.slide().and_then(|slide| slide.deck.clone()).expect("a focus");
        toggle_focus(&mut present, 2);
        assert_eq!((focus(&present).cards, focus(&present).all), (vec![2], false));
        toggle_focus(&mut present, 2);
        assert!(focus(&present).cards.is_empty());
    }
}
