//! `core/present/ai/PresentWriter.kt`: Ai's hands on a presentation: a list of operations applied in order, each checked,
//! through the same edits the editor's own clicks make. One failing operation stops the rest; what came before it stays,
//! and the caller keeps the whole batch as one undo.
//!
//! Parity lane: `present-writer`.

use std::slice::from_ref;

use crate::json::{Element as Json, Object};
use crate::kotlin;
use crate::kotlin::random::Random;
use crate::kotlinx;
use crate::present::edit::present_edits::{self, first_style};
use crate::present::play::present_show::CompiledShow;
use crate::present::present_codec::{self, geometry};
use crate::present::present_model::{
    Anim, DeckFocus, Element, Fill, Para, Presentation, Run, RunStyle, Slide, Stat, ThemeOverride, Transition,
    effect_name, trigger_name, type_name,
};
use crate::present::profile_reasons;
use crate::present::slide_layouts::{self, present_ids};
use crate::present::stage::webcam_layout::{Box, WebcamZone};
use crate::present::themes::{self, slide_fonts};
use crate::present::{Thrown, not_blank, put, size};

/// `ACTIONS`: the operations.
pub const ACTIONS: &[&str] = &[
    "set_props",
    "steps_from_groups",
    "set_steps",
    "add_slide",
    "edit_slide",
    "add_element",
    "update_element",
    "remove",
    "reorder",
    "duplicate_slide",
    "set_notes",
    "set_animation",
    "apply_theme",
];

/// `Context`: what an operation needs beside the presentation.
pub struct Context<'a> {
    /// A card's passcode by its name as printed, or a near miss.
    pub card: &'a dyn Fn(&str) -> Option<i32>,
    /// Where fresh ids come from.
    pub random: &'a mut Random,
}

/// `Result`: the presentation after the operations, what each did, and the slide the last was about.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The presentation.
    pub presentation: Presentation,
    /// A line an operation.
    pub lines: Vec<String>,
    /// Whether every one was made.
    pub ok: bool,
    /// The slide last touched.
    pub touched: Option<String>,
}

/// Why an operation is refused, in Kotlin's words, or what it throws past the writer's own refusals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// `Problem`: said to Ai, and the rest of the batch is left.
    Problem(String),
    /// What Kotlin's writer does not catch.
    Thrown(Thrown),
}

impl From<crate::kotlinx::Failure> for Refusal {
    fn from(failure: crate::kotlinx::Failure) -> Self {
        Refusal::Thrown(failure.into())
    }
}

type Tried<T> = Result<T, Refusal>;

fn fail<T>(message: impl Into<String>) -> Tried<T> {
    Err(Refusal::Problem(message.into()))
}

/// `apply(start, ops, ctx)`.
///
/// # Errors
///
/// An element of the presentation that kotlinx cannot write.
pub fn apply(start: &Presentation, ops: &[Object], ctx: &mut Context<'_>) -> Result<Written, Thrown> {
    let mut out = Written { presentation: start.clone(), lines: Vec::new(), ok: true, touched: None };
    for (n, op) in (1..).zip(ops) {
        let Some(action) = text(op, "action") else {
            out.lines.push(format!("Operation {n} has no action."));
            out.ok = false;
            return Ok(out);
        };
        match one(&out.presentation, action, op, ctx) {
            Ok(step) => {
                out.presentation = step.presentation;
                out.lines.push(format!("{n}. {}", step.line));
                out.touched = step.about.or(out.touched);
            }
            Err(Refusal::Problem(why)) => {
                out.lines.push(format!("Operation {n} ({action}): {why}"));
                out.ok = false;
                return Ok(out);
            }
            Err(Refusal::Thrown(thrown)) => return Err(thrown),
        }
    }
    Ok(out)
}

/// One operation made: the presentation after it, a line saying what it did, and the slide it is about.
struct Step {
    presentation: Presentation,
    line: String,
    about: Option<String>,
}

#[allow(clippy::unnecessary_wraps)] // What every operation answers with, as a refusal is.
fn step(presentation: Presentation, line: impl Into<String>, about: Option<&str>) -> Tried<Step> {
    Ok(Step { presentation, line: line.into(), about: about.map(String::from) })
}

/// Whether a word is one of a list, given back as the list's.
fn one_of<'a>(word: &str, list: &[&'a str]) -> Option<&'a str> {
    list.iter().find(|it| **it == word).copied()
}

#[allow(clippy::too_many_lines)] // Kotlin's one `when`, an operation after another.
fn one(p: &Presentation, action: &str, op: &Object, ctx: &mut Context<'_>) -> Tried<Step> {
    match action {
        "set_props" => set_props(p, op),
        "apply_theme" => {
            let Some(theme) = text(op, "theme") else { return fail("give a theme") };
            let theme = theme_of(theme)?;
            let line = format!("Theme: {}", theme.name);
            step(Presentation { theme: theme.id, theme_override: None, ..p.clone() }, line, None)
        }
        "steps_from_groups" => {
            if p.deck.is_none() {
                return fail("this presentation has no deck");
            }
            let next = present_edits::steps_from_groups(p.clone(), ctx.random);
            let n = next.slides.iter().filter(|s| s.deck.is_some()).count();
            step(next, format!("Made {n} deck slides from the deck's groups"), None)
        }
        "set_steps" => {
            let Some(deck) = &p.deck else { return fail("this presentation has no deck") };
            let Some(Json::Array(steps)) = op.get("steps") else {
                return fail("give steps: [{title, cards, groups, note}]");
            };
            let mut made = Vec::new();
            for s in steps.iter().filter_map(Json::as_object) {
                let focus = focus_of(s, p, ctx)?;
                made.push(Slide {
                    id: present_ids::next("s", ctx.random),
                    title: focus.title.clone(),
                    layout: slide_layouts::DECK.to_string(),
                    deck: Some(focus),
                    notes: text(s, "notes").unwrap_or_default().to_string(),
                    ..Slide::new("")
                });
            }
            if deck.is_empty() {
                return fail("the deck is empty");
            }
            let (line, about) = (format!("Set {} deck slides", made.len()), made.first().map(|s| s.id.clone()));
            step(present_edits::with_deck_slides(p.clone(), made), line, about.as_deref())
        }
        "add_slide" => add_slide(p, op, ctx),
        "edit_slide" => edit_slide(p, op, ctx),
        "set_notes" => {
            let (n, s) = slide(p, op)?;
            let Some(notes) = text(op, "notes") else { return fail("give notes") };
            let next = present_edits::update_slide(p.clone(), &s.id, |s| Slide { notes: notes.to_string(), ..s });
            step(next, format!("Speaker notes on slide {n}"), Some(&s.id))
        }
        "add_element" => {
            let (n, s) = slide(p, op)?;
            let Some(o) = op.get("element").and_then(Json::as_object) else {
                return fail("give element: {type, \u{2026}}");
            };
            let e = element_of(o, None, ctx, None)?;
            let line = format!("Added {} {} to slide {n}", kotlin::lowercase(type_name(&e.kind)), e.id);
            step(present_edits::add_elements(p.clone(), &s.id, &[e]), line, Some(&s.id))
        }
        "update_element" => {
            let (n, s) = slide(p, op)?;
            let old = element(op, n, s)?;
            let Some(patch) = op.get("patch").and_then(Json::as_object) else {
                return fail("give patch: the fields to change");
            };
            let stage = CompiledShow::new(p.clone()).stage(n - 1);
            let next = element_of(patch, Some(old), ctx, Some(&stage))?;
            let line = format!("Changed {} on slide {n}", old.id);
            step(
                present_edits::update_elements(p.clone(), &s.id, from_ref(&old.id), |_| next.clone()),
                line,
                Some(&s.id),
            )
        }
        "remove" => {
            let (n, s) = slide(p, op)?;
            if text(op, "element").is_some() {
                let id = element(op, n, s)?.id.clone();
                let line = format!("Removed {id}");
                return step(present_edits::remove_elements(p.clone(), &s.id, &[id]), line, Some(&s.id));
            }
            if p.slides.len() <= 1 {
                return fail("a presentation keeps one slide");
            }
            step(present_edits::remove_slides(p.clone(), from_ref(&s.id)), format!("Removed slide {n}"), None)
        }
        "reorder" => {
            let (_, s) = slide(p, op)?;
            let Some(to) = op.get("to").and_then(Json::int_or_null) else {
                return fail("give to: the slide number it moves to");
            };
            let at = to.wrapping_sub(1).clamp(0, size(p.slides.len()));
            step(
                present_edits::move_slides(p.clone(), from_ref(&s.id), at),
                format!("Moved slide to {to}"),
                Some(&s.id),
            )
        }
        "duplicate_slide" => {
            let (n, s) = slide(p, op)?;
            let next = present_edits::duplicate_slides(p.clone(), from_ref(&s.id), ctx.random);
            let copy = next.slides[next.index_of(&s.id).unwrap_or(0) + 1].id.clone();
            step(next, format!("Duplicated slide {n} as {copy}"), Some(&copy))
        }
        "set_animation" => set_animation(p, op, ctx),
        _ => fail(format!(
            "unknown action {action}; the actions are {}, add_module and refresh_module",
            ACTIONS.join(", ")
        )),
    }
}

fn set_props(p: &Presentation, op: &Object) -> Tried<Step> {
    let mut next = p.clone();
    if let Some(name) = text(op, "name") {
        next.name = name.to_string();
    }
    if let Some(s) = text(op, "style") {
        let Some(style) = style_of(s) else { return fail("style must be spotlight, slides or build_up") };
        next.style = style.to_string();
    }
    if let Some(theme) = text(op, "theme") {
        next.theme = theme_of(theme)?.id;
    }
    if let Some(creator) = text(op, "creator") {
        next.creator = creator.to_string();
    }
    if let Some(w) = op.get("webcam").and_then(Json::as_object) {
        next.webcam = webcam_of(next.webcam, w)?;
    }
    let mut over = next.theme_override.take();
    if let Some(colors) = op.get("colors").and_then(Json::as_object) {
        let colors_of = &mut over.get_or_insert_with(ThemeOverride::new).colors;
        for (token, color) in colors.entries() {
            let Some(color) = color.content() else {
                return fail(format!("a colour is one word, as #FF8800: colors.{token} is none"));
            };
            put(colors_of, token.to_string(), color.to_string());
        }
    }
    if let Some(f) = text(op, "heading_font") {
        over.get_or_insert_with(ThemeOverride::new).heading_font = Some(font_of(f)?);
    }
    if let Some(f) = text(op, "body_font") {
        over.get_or_insert_with(ThemeOverride::new).body_font = Some(font_of(f)?);
    }
    if let Some(flat) = flag(op, "flat") {
        over.get_or_insert_with(ThemeOverride::new).flat = Some(flat);
    }
    next.theme_override = over;
    let keys: Vec<&str> = op.keys().filter(|k| *k != "action").collect();
    step(next, format!("Set the presentation's {}", keys.join(", ")), None)
}

fn add_slide(p: &Presentation, op: &Object, ctx: &mut Context<'_>) -> Tried<Step> {
    let layout = text(op, "layout").and_then(|l| one_of(&kotlin::uppercase(l), &slide_layouts::ALL));
    let layout = layout.unwrap_or(slide_layouts::TITLE_BODY);
    let mut s = slide_layouts::slide(layout, ctx.random);
    if layout == slide_layouts::DECK && p.deck.is_none() {
        return fail("a deck slide needs the presentation's deck");
    }
    if let Some(title) = text(op, "title") {
        s.title = title.to_string();
    }
    if let Some(slots) = op.get("slots").and_then(Json::as_object) {
        s = fill_slots(s, slots, ctx)?;
    }
    if let Some(Json::Array(elements)) = op.get("elements") {
        for e in elements {
            let Some(o) = e.as_object() else { return fail("an element must be an object") };
            s.elements.push(element_of(o, None, ctx, None)?);
        }
    }
    if let Some(d) = op.get("deck").and_then(Json::as_object) {
        s.deck = Some(focus_of(d, p, ctx)?);
    }
    if let Some(notes) = text(op, "notes") {
        s.notes = notes.to_string();
    }
    if let Some(t) = op.get("transition") {
        s.transition = transition_of(t, s.transition)?;
    }
    if kotlin::is_blank(&s.title) {
        let title = s.elements.iter().find(|e| e.role == Element::ROLE_TITLE).map(Element::plain_text);
        s.title = crate::ai::take(&title.unwrap_or_default(), 60);
    }
    let after = if let Some(after) = text(op, "after") {
        slide_index(p, after)?
    } else {
        // Before the end card, when that is the last.
        let end = p.slides.last().is_some_and(|s| s.layout == slide_layouts::END_CARD);
        size(p.slides.len()) - 1 - i32::from(end)
    };
    let (id, title) = (s.id.clone(), not_blank(&s.title).unwrap_or(slide_layouts::name(layout)));
    let line = format!("Added slide \u{201c}{title}\u{201d} (id {id})");
    step(present_edits::add_slide(p.clone(), s, Some(after)), line, Some(&id))
}

fn edit_slide(p: &Presentation, op: &Object, ctx: &mut Context<'_>) -> Tried<Step> {
    let (n, s) = slide(p, op)?;
    let mut t = s.clone();
    if let Some(title) = text(op, "title") {
        t.title = title.to_string();
    }
    if let Some(notes) = text(op, "notes") {
        t.notes = notes.to_string();
    }
    if let Some(hidden) = flag(op, "hidden") {
        t.hidden = hidden;
    }
    if let Some(camera) = text(op, "camera") {
        t.camera = camera_of(camera)?;
    }
    if let Some(b) = op.get("background") {
        t.background = fill_of(b)?;
    }
    if let Some(transition) = op.get("transition") {
        t.transition = transition_of(transition, t.transition)?;
    }
    if let Some(d) = op.get("deck").and_then(Json::as_object) {
        t.deck = Some(focus_of(d, p, ctx)?);
    }
    if let Some(slots) = op.get("slots").and_then(Json::as_object) {
        t = fill_slots(t, slots, ctx)?;
    }
    step(present_edits::update_slide(p.clone(), &s.id, |_| t.clone()), format!("Changed slide {n}"), Some(&s.id))
}

fn set_animation(p: &Presentation, op: &Object, ctx: &mut Context<'_>) -> Tried<Step> {
    let (n, s) = slide(p, op)?;
    let id = element(op, n, s)?.id.clone();
    if flag(op, "clear") == Some(true) {
        let cleared = |e: Element| Element { animations: Vec::new(), ..e };
        let line = format!("Cleared {id}'s builds");
        return step(present_edits::update_elements(p.clone(), &s.id, &[id], cleared), line, Some(&s.id));
    }
    let word = |key: &str| kotlin::lowercase(text(op, key).unwrap_or_default());
    let kind = match word("kind").as_str() {
        "emphasis" => Anim::EMPHASIS,
        "exit" => Anim::EXIT,
        _ => Anim::ENTRANCE,
    };
    let effect = text(op, "effect")
        .map(kotlin::uppercase)
        .and_then(|e| one_of(&e, &Anim::ENTRANCE_EFFECTS).or_else(|| one_of(&e, &Anim::EMPHASIS_EFFECTS)))
        .unwrap_or(if kind == Anim::EMPHASIS { Anim::PULSE } else { Anim::RISE });
    let trigger = match word("trigger").as_str() {
        "with_previous" => Anim::WITH_PREVIOUS,
        "after_previous" => Anim::AFTER_PREVIOUS,
        _ => Anim::ON_CLICK,
    };
    let last = s.elements.iter().flat_map(|e| &e.animations).map(|a| a.order).max().unwrap_or(-1);
    let int = |key: &str| op.get(key).and_then(Json::int_or_null);
    let a = Anim {
        kind: kind.to_string(),
        effect: effect.to_string(),
        trigger: trigger.to_string(),
        duration_ms: int("duration_ms").unwrap_or(450),
        delay_ms: int("delay_ms").unwrap_or(0),
        order: last.wrapping_add(1),
        ..Anim::new(present_ids::next("a", ctx.random))
    };
    let line = format!("Build on {id}: {}, {}", effect_name(effect), kotlin::lowercase(trigger_name(trigger)));
    let built = |mut e: Element| {
        e.animations.push(a.clone());
        e
    };
    step(present_edits::update_elements(p.clone(), &s.id, &[id], built), line, Some(&s.id))
}

// ---- reading what Ai wrote -------------------------------------------------------------------------------------------

/// `str(key)`: a string, or a number or a word as it was written; none for null, a list or an object.
fn text<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    match o.get(key) {
        Some(Json::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// `bool(key)`: `true` or `false` in any case, quoted or not.
fn flag(o: &Object, key: &str) -> Option<bool> {
    let word = text(o, key)?;
    if kotlin::equals_ignore_case(word, "true") {
        Some(true)
    } else if kotlin::equals_ignore_case(word, "false") {
        Some(false)
    } else {
        None
    }
}

/// `floatOrNull`: a number quoted or not, one that is not finite too.
fn number(e: &Json) -> Option<f32> {
    match e {
        Json::Primitive { content, .. } => kotlin::to_float_or_null(content),
        _ => None,
    }
}

/// `styleOf(s)`: a style by the word Ai uses for it.
#[must_use]
pub fn style_of(s: &str) -> Option<&'static str> {
    match kotlin::lowercase(s).replace(['-', ' '], "_").as_str() {
        "spotlight" => Some(Presentation::STYLE_SPOTLIGHT),
        "slides" => Some(Presentation::STYLE_SLIDES),
        "build_up" | "buildup" => Some(Presentation::STYLE_BUILD_UP),
        _ => None,
    }
}

fn theme_of(name: &str) -> Tried<themes::Theme> {
    let Some(theme) = themes::named(name) else {
        let rest: Vec<&str> = themes::all().iter().skip(4).map(|t| t.id.as_str()).collect();
        return fail(format!("no theme {name}; they are neue, neue-ink, master, master-dark, {}", rest.join(", ")));
    };
    Ok(theme)
}

fn font_of(f: &str) -> Tried<String> {
    let lower = kotlin::lowercase(f);
    let known = |id: &&&str| **id == lower || kotlin::equals_ignore_case(slide_fonts::name(id), f);
    let Some(id) = slide_fonts::ALL.iter().find(known) else {
        return fail(format!("no face {f}; they are {}", slide_fonts::ALL.map(slide_fonts::name).join(", ")));
    };
    Ok((*id).to_string())
}

fn camera_of(c: &str) -> Tried<String> {
    let word = kotlin::uppercase(c);
    match word.as_str() {
        "DEFAULT" | "" => Ok(Slide::CAMERA_DEFAULT.to_string()),
        "HIDDEN" | "OFF" | "NONE" => Ok(Slide::CAMERA_HIDDEN.to_string()),
        _ if WebcamZone::PRESETS.contains(&word.as_str()) => Ok(word),
        _ => fail(format!("camera is default, hidden or a preset ({})", WebcamZone::PRESETS.join(", "))),
    }
}

/// `webcamOf(z, w)`: the camera's zone changed by Ai's `{enabled, preset, size, shape, fill, border}`.
///
/// # Errors
///
/// A preset or a shape there is not, said with those there are.
pub fn webcam_of(z: WebcamZone, w: &Object) -> Result<WebcamZone, Refusal> {
    let mut next = z;
    let word = |key: &str| text(w, key).map(kotlin::uppercase);
    if let Some(enabled) = flag(w, "enabled") {
        next.enabled = enabled;
    }
    if let Some(preset) = word("preset") {
        if !WebcamZone::PRESETS.contains(&preset.as_str()) {
            return fail(format!("preset is one of {}", WebcamZone::PRESETS.join(", ")));
        }
        next.preset = preset;
    }
    if let Some(size) = word("size") {
        // By its first letter: Large, or L.
        let sizes = [WebcamZone::SIZE_S, WebcamZone::SIZE_M, WebcamZone::SIZE_L];
        next.size = one_of(&crate::ai::take(&size, 1), &sizes).unwrap_or(WebcamZone::SIZE_M).to_string();
    }
    if let Some(shape) = word("shape") {
        if !WebcamZone::SHAPES.contains(&shape.as_str()) {
            return fail(format!("shape is one of {}", WebcamZone::SHAPES.join(", ")));
        }
        next.shape = shape;
    }
    if let Some(fill) = word("fill") {
        let fills = [WebcamZone::FILL_NONE, WebcamZone::FILL_THEME, WebcamZone::FILL_CHROMA];
        next.fill = one_of(&fill, &fills).unwrap_or(WebcamZone::FILL_THEME).to_string();
    }
    if let Some(border) = text(w, "border") {
        next.border = Some(border.to_string());
    }
    Ok(next)
}

/// A slide's place by its number or its id.
fn slide_index(p: &Presentation, wanted: &str) -> Tried<i32> {
    let n = size(p.slides.len());
    if let Some(i) = kotlin::to_int_or_null(wanted).filter(|i| (1..=n).contains(i)) {
        return Ok(i - 1);
    }
    match p.index_of(wanted) {
        Some(i) => Ok(size(i)),
        None => fail(format!("no slide {wanted} (give an id from present_state, or a number 1\u{2013}{n})")),
    }
}

/// The slide an operation names, and its number: the first of its id, as Kotlin counts it.
fn slide<'a>(p: &'a Presentation, op: &Object) -> Tried<(i32, &'a Slide)> {
    let Some(wanted) = text(op, "slide") else { return fail("give slide: its id or number") };
    let s = &p.slides[crate::present::at(slide_index(p, wanted)?)];
    Ok((size(p.index_of(&s.id).unwrap_or(0)) + 1, s))
}

fn element<'a>(op: &Object, n: i32, s: &'a Slide) -> Tried<&'a Element> {
    let Some(id) = text(op, "element") else { return fail("give element: its id") };
    match s.element(id) {
        Some(e) => Ok(e),
        None => fail(format!("slide {n} has no element {id}")),
    }
}

/// Cards by passcode or by name; every name that is no card is said at once.
fn cards_of(v: Option<&Json>, ctx: &Context<'_>) -> Tried<Vec<i32>> {
    let Some(Json::Array(list)) = v else { return Ok(Vec::new()) };
    let mut ids = Vec::new();
    let mut unknown = Vec::new();
    for e in list {
        let Some(content) = e.content() else { continue };
        let quoted = matches!(e, Json::Primitive { is_string: true, .. });
        match e.int_or_null().filter(|_| !quoted).or_else(|| (ctx.card)(content)) {
            Some(id) => ids.push(id),
            None => unknown.push(content),
        }
    }
    if unknown.is_empty() {
        return Ok(ids);
    }
    fail(format!("not cards: {} (search_cards finds the printed names)", unknown.join(", ")))
}

fn focus_of(o: &Object, p: &Presentation, ctx: &Context<'_>) -> Tried<DeckFocus> {
    let Some(deck) = &p.deck else { return fail("this presentation has no deck") };
    let mut groups = Vec::new();
    if let Some(Json::Array(named)) = o.get("groups") {
        for g in named {
            let Some(name) = g.content() else {
                return fail(format!("a group is its name: {} is none", crate::json::to_text(g)));
            };
            let Some(known) = deck.groups.iter().find(|g| g.id == name || kotlin::equals_ignore_case(&g.name, name))
            else {
                let names: Vec<&str> = deck.groups.iter().map(|g| g.name.as_str()).collect();
                return fail(format!("the deck has no group {name}; its groups are {}", names.join(", ")));
            };
            groups.push(known.id.clone());
        }
    }
    let cards = cards_of(o.get("cards"), ctx)?;
    let held = deck.distinct();
    let missing: Vec<String> = cards.iter().filter(|id| !held.contains(id)).map(ToString::to_string).collect();
    if !missing.is_empty() {
        return fail(format!(
            "not in the deck: card {} \u{2014} a deck slide talks about the deck's own cards",
            missing.join(", ")
        ));
    }
    let place = match kotlin::lowercase(text(o, "note_place").unwrap_or_default()).as_str() {
        "side" => DeckFocus::NOTE_SIDE,
        "bottom" | "under" => DeckFocus::NOTE_BOTTOM,
        "none" => DeckFocus::NOTE_NONE,
        _ => DeckFocus::NOTE_AUTO,
    };
    Ok(DeckFocus {
        all: flag(o, "all").unwrap_or(groups.is_empty() && cards.is_empty()),
        groups,
        cards,
        title: text(o, "title").unwrap_or_default().to_string(),
        note: text(o, "note").unwrap_or_default().to_string(),
        note_place: place.to_string(),
        ..DeckFocus::new()
    })
}

/// A fill from a colour or its own fields; none for null.
const A_FILL: &str = "a fill is a colour or {kind, color, stops, angle}";

fn fill_of(v: &Json) -> Tried<Option<Fill>> {
    match v {
        Json::Null => Ok(None),
        Json::Primitive { content, .. } => Ok(Some(Fill::solid(content))),
        Json::Object(_) => kotlinx::from_tree(v, &present_codec::JSON).map(Some).or_else(|_| fail(A_FILL)),
        Json::Array(_) => fail(A_FILL),
    }
}

fn transition_of(v: &Json, base: Transition) -> Tried<Transition> {
    if let Some(o) = v.as_object() {
        let kind = text(o, "kind").and_then(|k| one_of(&kotlin::uppercase(k), &Transition::KINDS));
        return Ok(Transition {
            kind: kind.map_or(base.kind, String::from),
            duration_ms: o.get("duration_ms").and_then(Json::int_or_null).unwrap_or(base.duration_ms),
            direction: text(o, "direction").map_or(base.direction, kotlin::uppercase),
        });
    }
    let Some(word) = v.content() else { return Ok(base) };
    match one_of(&kotlin::uppercase(word), &Transition::KINDS) {
        Some(kind) => Ok(Transition { kind: kind.to_string(), ..base }),
        None => fail(format!("a transition is one of {}", Transition::KINDS.join(", "))),
    }
}

/// The first element of a kind.
fn slot<'a>(s: &'a mut Slide, kind: &str) -> Option<&'a mut Element> {
    s.elements.iter_mut().find(|e| e.kind == kind)
}

/// The words of a profile's slide: its title, and a card's reason. Its figures and labels are no slots.
fn fill_profile(mut s: Slide, slots: &Object, about_a_card: bool) -> Tried<Slide> {
    let allowed: &[&str] = if about_a_card { &["title", "body", "left"] } else { &["title"] };
    if slots.keys().any(|key| !allowed.contains(&key)) || (slots.get("body").is_some() && slots.get("left").is_some()) {
        return fail(
            "Use a named element id from present_state for this profile layout. A card reason uses slots.body.",
        );
    }
    if let Some(title) = text(slots, "title") {
        let mut headings = s.elements.iter().filter(|e| e.role == Element::ROLE_TITLE && e.kind == Element::TEXT);
        let heading = headings.next().filter(|e| headings.next().is_none() && profile_reasons::can_edit(Some(e)));
        let Some(heading) = heading else { return fail("Edit the title element by id.") };
        let changed = profile_reasons::rewritten(heading, title);
        for e in s.elements.iter_mut().filter(|e| e.id == changed.id) {
            *e = changed.clone();
        }
        s.title = title.replace('\n', " ");
    }
    let Some(words) = text(slots, "body").or_else(|| text(slots, "left")) else { return Ok(s) };
    match profile_reasons::answer(&s, words, &s.notes) {
        Ok(slide) => Ok(slide),
        Err(_) => fail("The reason was locked, formatted or removed. Edit the explanation element by id."),
    }
}

/// `fillSlots`: a slide's placeholders filled by role, and its layout's card and number slots.
fn fill_slots(mut s: Slide, slots: &Object, ctx: &Context<'_>) -> Tried<Slide> {
    if let Some(source) = &s.source {
        let about_a_card = source.focus.is_some();
        return fill_profile(s, slots, about_a_card);
    }
    let role = |s: &Slide, role: &str, nth: usize| {
        s.elements.iter().enumerate().filter(|(_, e)| e.role == role).map(|(i, _)| i).nth(nth)
    };
    let set_text = |s: &mut Slide, i: Option<usize>, words: Option<&str>| {
        if let (Some(e), Some(words)) = (i.map(|i| &mut s.elements[i]), words) {
            e.paras = paras_of(words, &first_style(e), &first_align(e));
        }
    };
    for (key, name) in
        [("title", Element::ROLE_TITLE), ("subtitle", Element::ROLE_SUBTITLE), ("caption", Element::ROLE_CAPTION)]
    {
        let i = role(&s, name, 0);
        set_text(&mut s, i, text(slots, key));
    }
    let bodies = [role(&s, Element::ROLE_BODY, 0), role(&s, Element::ROLE_BODY, 1)];
    set_text(&mut s, bodies[0], text(slots, "body").or(text(slots, "left")));
    set_text(&mut s, bodies[1], text(slots, "right"));
    if let Some(v) = slots.get("cards") {
        let ids = cards_of(Some(v), ctx)?;
        if let Some(e) = slot(&mut s, Element::CARDS) {
            e.cards = ids;
        }
    }
    if let Some(v) = slots.get("card") {
        let listed = Json::Array(vec![v.clone()]);
        let mut ids = cards_of(Some(if matches!(v, Json::Array(_)) { v } else { &listed }), ctx)?;
        ids.truncate(1);
        if let Some(e) = slot(&mut s, Element::CARD) {
            e.cards = ids;
        }
    }
    if let Some(n) = slots.get("number").and_then(Json::as_object)
        && let Some(e) = slot(&mut s, Element::STAT)
    {
        let of = |key: &str| text(n, key).unwrap_or_default();
        e.stat = Some(Stat::of(of("value"), of("label"), of("sub")));
    }
    if let Some(title) = text(slots, "title") {
        s.title = title.to_string();
    }
    Ok(s)
}

fn first_align(e: &Element) -> String {
    e.paras.first().map_or(Para::ALIGN_LEFT.to_string(), |p| p.align.clone())
}

/// Lines as paragraphs, one that begins with a dash or a dot a bullet.
fn paras_of(text: &str, style: &RunStyle, align: &str) -> Vec<Para> {
    let para = |line: &str| {
        let trimmed = kotlin::trim_start(line);
        let bullet = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("\u{2022} "));
        Para {
            runs: vec![Run { text: bullet.unwrap_or(line).to_string(), style: style.clone() }],
            align: align.to_string(),
            list: if bullet.is_some() { Para::LIST_BULLET } else { Para::LIST_NONE }.to_string(),
            ..Para::new()
        }
    };
    text.split('\n').map(para).collect()
}

const EASY: [&str; 10] = ["text", "cards", "box", "color", "size", "bold", "align", "fill", "font", "italic"];

/// `elementOf(o, start, ctx, stage)`: an element from Ai's JSON: the stored fields as they are, and a few easier to
/// write (`text`, `cards` by name, `box`, `color`, `size`, `bold`, `align`, a `fill` as a colour). Over `start` when it
/// changes one.
///
/// # Errors
///
/// It does not read, or names what there is not.
pub fn element_of(
    o: &Object,
    start: Option<&Element>,
    ctx: &mut Context<'_>,
    stage: Option<&Box>,
) -> Result<Element, Refusal> {
    // The geometry given, by the box or by its own keys: numbers past 1 are canvas units.
    let boxed: Option<Vec<f32>> = match o.get("box") {
        Some(Json::Array(b)) => Some(b.iter().filter_map(number).collect()),
        _ => None,
    };
    let own = ["x", "y", "w", "h"].iter().filter_map(|k| o.get(k).and_then(number));
    let canvas = boxed.iter().flatten().copied().chain(own).any(|v| v.abs() > 1.01);
    // Canvas units over a placeholder anchored to the stage: turned into canvas units first, so the numbers given land
    // as written, not as hundreds of stages.
    let mut base = start.cloned();
    if let Some(b) = &mut base
        && b.anchor == Element::ANCHOR_STAGE
        && canvas
        && text(o, "anchor").is_none()
    {
        match stage {
            Some(stage) => *b = geometry::to_canvas(b, stage),
            None => b.anchor = Element::ANCHOR_CANVAS.to_string(),
        }
    }
    let mut raw = Object::default();
    for (k, v) in o.entries().filter(|(k, _)| !EASY.contains(k)) {
        raw.put(k, v.clone());
    }
    let merged = if let Some(base) = &base {
        present_codec::merge(&present_codec::element(base)?, &raw)
    } else {
        let mut merged = Object::default();
        merged.put("id", Json::string(present_ids::next("e", ctx.random)));
        for (k, v) in raw.entries() {
            merged.put(k, v.clone());
        }
        merged
    };
    let Some(mut e) = present_codec::element_of(&Json::Object(merged)) else {
        return fail("that element does not read; its fields are the ones present_state shows");
    };
    e.kind = kotlin::uppercase(&e.kind);
    if let Some(base) = base {
        e.id = base.id;
    } else if !Element::TYPES.contains(&e.kind.as_str()) {
        return fail(format!("type is one of {}", Element::TYPES.join(", ")));
    }
    if let Some([x, y, w, h]) = boxed.as_deref() {
        (e.x, e.y, e.w, e.h) = (*x, *y, *w, *h);
    }
    if let Some(words) = text(o, "text") {
        e.paras = paras_of(words, &first_style(&e), &first_align(&e));
    }
    if let Some(cards) = o.get("cards") {
        e.cards = cards_of(Some(cards), ctx)?;
    }
    // JSON has no such number: a presentation that held one would never be saved again.
    let size = o.get("size").and_then(number);
    if size.is_some_and(|size| !size.is_finite()) {
        let said = text(o, "size").unwrap_or_default();
        return fail(format!("size is a number of canvas units, as 48; {said} is none"));
    }
    let font = text(o, "font").map(font_of).transpose()?;
    for style in e.paras.iter_mut().flat_map(|p| &mut p.runs).map(|r| &mut r.style) {
        if let Some(color) = text(o, "color") {
            style.color = Some(color.to_string());
        }
        if let Some(size) = size {
            style.size = Some(size);
        }
        if let Some(bold) = flag(o, "bold") {
            style.weight = Some(if bold { 700 } else { 400 });
        }
        if let Some(italic) = flag(o, "italic") {
            style.italic = italic;
        }
        if font.is_some() {
            style.font.clone_from(&font);
        }
    }
    if let Some(align) = text(o, "align") {
        let align = match kotlin::lowercase(align).as_str() {
            "center" | "centre" => Para::ALIGN_CENTER,
            "right" => Para::ALIGN_RIGHT,
            _ => Para::ALIGN_LEFT,
        };
        for p in &mut e.paras {
            p.align = align.to_string();
        }
    }
    if let Some(fill) = o.get("fill") {
        e.fill = fill_of(fill)?;
    }
    let small = [e.x, e.y, e.w, e.h].iter().all(|v| *v <= 1.01);
    if e.anchor == Element::ANCHOR_CANVAS && small && (o.get("box").is_some() || o.get("w").is_some()) {
        // Fractions given without saying so: of the stage, as the layouts are.
        e.anchor = Element::ANCHOR_STAGE.to_string();
    }
    if e.kind == Element::CARD && e.cards.len() > 1 {
        e.kind = Element::CARDS.to_string();
    }
    Ok(geometry::sane(e))
}
