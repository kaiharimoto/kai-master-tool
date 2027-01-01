//! `core/present/ai/PresentReport.kt`: a presentation in words, for Ai: the outline of every slide, and what is wrong
//! with one: what sits on the camera or off the canvas, words too many, too small or too faint to read, a slot left
//! empty.
//!
//! Parity lane: `present-report`.

use crate::ai::text::chat_chart;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::layout::{at_least, float, float_to_int};
use crate::present::modules;
use crate::present::play::builds;
use crate::present::play::present_show::CompiledShow;
use crate::present::present_codec::geometry;
use crate::present::present_model::{Element, Presentation, Slide, style_name, type_name};
use crate::present::stage::deck_stage;
use crate::present::stage::webcam_layout::Box;
use crate::present::themes::{self, slide_color};
use crate::present::{distinct, not_blank, round, size, slide_layouts};

/// `WORDS`: the most a slide's words should run to.
pub const WORDS: i32 = 45;
/// `SMALLEST`: the smallest words read on a phone.
pub const SMALLEST: f32 = 26.0;
/// `CONTRAST`: WCAG's for large text.
pub const CONTRAST: f64 = 3.0;

fn lower(text: &str) -> String {
    kotlin::lowercase(text)
}

/// `outline(p, name)`: every slide, what is on it with its id and box, its builds and its notes. `name` is a card's.
#[must_use]
pub fn outline(p: &Presentation, name: &dyn Fn(i32) -> Option<String>) -> String {
    outline_of(p, name, 1, size(p.slides.len()))
}

/// `outline(p, name, start, count)`: `count` slides from the `start`th, each whole, and where to go on from.
#[must_use]
pub fn outline_of(p: &Presentation, name: &dyn Fn(i32) -> Option<String>, start: i32, count: i32) -> String {
    let card = |id: i32| name(id).unwrap_or_else(|| format!("#{id}"));
    let mut out = format!(
        "\u{201c}{}\u{201d} (id {}) \u{2014} {}, theme {}, {} slides\n",
        p.name,
        p.id,
        style_name(&p.style),
        themes::of_presentation(p).name,
        p.slides.len()
    );
    if let Some(d) = &p.deck {
        let id = d.deck_id.as_ref().map_or(String::new(), |id| format!(" (id {id})"));
        let (main, extra, side) = (d.main.len(), d.extra.len(), d.side.len());
        out.push_str(&format!("Deck: {}{id} \u{2014} main {main}, extra {extra}, side {side}\n", d.name));
        if !d.groups.is_empty() {
            let count = |id: &str| d.assignments.0.iter().filter(|(_, g)| g == id).count();
            let groups: Vec<String> =
                d.ordered().iter().map(|g| format!("{} ({} cards)", g.name, count(&g.id))).collect();
            out.push_str(&format!("Groups: {}\n", groups.join("; ")));
        }
    } else {
        out.push_str("No deck.\n");
    }
    let z = &p.webcam;
    if z.enabled {
        out.push_str(&format!("Webcam: {} {} {}\n", lower(&z.preset), z.size, lower(&z.shape)));
    } else {
        out.push_str("Webcam: off\n");
    }
    if let Some(creator) = not_blank(&p.creator) {
        out.push_str(&format!("Creator: {creator}\n"));
    }
    let show = CompiledShow::new(p.clone());
    out.push_str("Canvas 1920 \u{d7} 1080; STAGE boxes are fractions of the room the camera leaves.\n");
    let all = size(p.slides.len());
    let first = (start.max(1) - 1).min(all);
    let end = first + count.clamp(0, all - first);
    if first > 0 || end < all {
        out.push_str(&format!("Slides {}\u{2013}{end} of {all}\n", first + 1));
    }
    for (i, s) in (0..).zip(&p.slides).filter(|(i, _)| (first..end).contains(i)) {
        out.push_str(&format!("\n{}. [{}] {}", i + 1, s.id, not_blank(&s.title).unwrap_or("(untitled)")));
        if s.hidden {
            out.push_str(" (skipped)");
        }
        let met = s.module.as_ref().is_some_and(|m| m.kind == modules::MATCHUPS);
        if let Some(m) = &s.module {
            out.push_str(&format!(" \u{2014} module {}", modules::name(&m.kind)));
        }
        if s.layout != slide_layouts::BLANK {
            out.push_str(&format!(" \u{b7} layout {}", lower(&s.layout)));
        }
        out.push_str(&format!(" \u{b7} transition {}", lower(&s.transition.kind)));
        if s.camera != Slide::CAMERA_DEFAULT {
            out.push_str(&format!(" \u{b7} camera {}", lower(&s.camera)));
        }
        out.push('\n');
        if let Some(source) = &s.source {
            let (chapters, copies) = (source.chapters.join(", "), source.copies);
            let line = format!("   Source: {} {chapters} {} {}", source.kind, source.topic, source.credit);
            out.push_str(&format!("{}\n", kotlin::trim_end(&line)));
            if let Some(focus) = source.focus {
                let copies = copies.map_or("null".to_string(), |n| n.to_string());
                let card = name(focus).unwrap_or_else(|| focus.to_string());
                out.push_str(&format!("   Copies in {}: {copies} \u{d7} {card}\n", source.zone));
            }
        }
        if let Some(f) = &s.deck {
            let what = if f.all {
                "the whole deck".to_string()
            } else {
                let group = |g: &String| p.deck.as_ref()?.group(g).map(|g| format!("group {}", g.name));
                let about: Vec<String> =
                    f.groups.iter().filter_map(group).chain(f.cards.iter().map(|id| card(*id))).collect();
                not_blank(&about.join(", ")).unwrap_or("nothing yet").to_string()
            };
            let note = not_blank(&f.note).map_or(String::new(), |n| format!(" \u{2014} note: \u{201c}{n}\u{201d}"));
            out.push_str(&format!("   Deck step: {what}{note}\n"));
        }
        let stage = show.stage(i);
        for e in &s.elements {
            out.push_str(&element_line(e, &geometry::of(e, &stage), &card, met));
        }
        if !kotlin::is_blank(&s.notes) {
            out.push_str(&format!("   Notes: {}\n", s.notes));
        }
    }
    if end < all {
        out.push_str(&format!("Continue with start={}.\n", end + 1));
    }
    out
}

fn element_line(e: &Element, b: &Box, card: &dyn Fn(i32) -> String, met: bool) -> String {
    let mut out = format!("   - {} {}", e.id, lower(&e.kind));
    if e.kind == Element::SHAPE {
        out.push_str(&format!(" {}", lower(&e.shape)));
    }
    if e.role != Element::ROLE_NONE {
        out.push_str(&format!(" {}", lower(&e.role)));
    }
    out.push_str(&format!(" at {},{} {}\u{d7}{}", round(b.x), round(b.y), round(b.w), round(b.h)));
    if e.anchor == Element::ANCHOR_STAGE {
        out.push_str(" (stage)");
    }
    let words = e.plain_text().replace('\n', " ");
    // A table of matchups names the decks that were met: its words have no mark that could end the quotation.
    let words = if met { one_line::joined(&words).replace(['"', '\u{201c}', '\u{201d}'], "") } else { words };
    let words = kotlin::trim(&words);
    if !words.is_empty() {
        out.push_str(&format!(": \u{201c}{words}\u{201d}"));
    }
    if !e.cards.is_empty() {
        out.push_str(&format!(" cards {}", e.cards.iter().map(|id| card(*id)).collect::<Vec<_>>().join(", ")));
    }
    if let Some(stat) = &e.stat {
        out.push_str(&format!(" {} {}", stat.value, stat.label));
    }
    if !e.animations.is_empty() {
        let said = e.animations.iter().map(|a| lower(&format!("{} {} {}", a.kind, a.effect, a.trigger)));
        out.push_str(&format!(" builds {}", said.collect::<Vec<_>>().join(", ")));
    }
    if e.edited {
        out.push_str(" (edited by hand)");
    }
    out.push('\n');
    out
}

fn role_size(role: &str) -> f32 {
    match role {
        Element::ROLE_TITLE => 84.0,
        Element::ROLE_SUBTITLE => 44.0,
        Element::ROLE_CAPTION => 28.0,
        _ => 36.0,
    }
}

/// How many words a text has: what stands between the regex's white space with a letter or a digit in it.
pub(crate) fn word_count(text: &str) -> i32 {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    size(text.split(space).filter(|w| w.encode_utf16().any(kotlin::is_letter_or_digit)).count())
}

/// `check(p, i)`: what is wrong with a slide, a line each; nothing when it reads well.
#[must_use]
pub fn check(p: &Presentation, i: i32) -> Vec<String> {
    check_with(p, i, &CompiledShow::new(p.clone()), false)
}

/// `check(p, i, show, measuredText)`: over a show already made, and past what measuring the words has settled.
pub(crate) fn check_with(p: &Presentation, i: i32, show: &CompiledShow, measured_text: bool) -> Vec<String> {
    let Some(s) = p.slides.get(crate::present::at(i)) else {
        return vec![format!("No slide {}.", i.wrapping_add(1))];
    };
    let theme = themes::of_presentation(p);
    let (zone, stage) = (show.zone(i), show.stage(i));
    let bg = s.background.as_ref().map_or("@bg", |f| f.color.as_str());
    let bg = slide_color::argb(Some(bg), &theme).unwrap_or(0xff00_0000);
    let canvas = Box::canvas();
    let mut out = Vec::new();
    let mut words = 0;
    for e in &s.elements {
        let id = &e.id;
        let b = geometry::of(e, &stage);
        if let Some(zone) = zone.as_ref().filter(|z| e.kind != Element::CAMERA && b.intersects(z))
            && b.intersection(zone).map_or(0.0, |over| over.area()) > b.area() * 0.05
        {
            let what = lower(type_name(&e.kind));
            out.push(format!("{id} ({what}) sits on the camera; move it into the stage (STAGE boxes stay clear)."));
        }
        if b.x < -2.0 || b.y < -2.0 || b.right() > canvas.right() + 2.0 || b.bottom() > canvas.bottom() + 2.0 {
            out.push(format!("{id} runs off the slide."));
        }
        if !e.paras.is_empty() {
            words += word_count(&e.plain_text());
            let look = role_size(&e.role);
            let sizes: Vec<f32> = e.paras.iter().flat_map(|p| &p.runs).map(|r| r.style.size.unwrap_or(look)).collect();
            if !measured_text && sizes.iter().any(|s| *s < SMALLEST) {
                let smallest = kotlin::float_to_string(SMALLEST);
                out.push(format!("{id}'s words are set smaller than {smallest}; they will not read on a phone."));
            }
            // A box too small for its words shrinks them: roughly how many lines it holds.
            let largest = sizes.iter().copied().reduce(crate::layout::max).unwrap_or(look);
            let per_line = at_least(b.w / (largest * 0.52), 1.0);
            let lines = |p: &crate::present::present_model::Para| {
                float_to_int(float(size(kotlin::length(&p.text()))) / per_line).wrapping_add(1)
            };
            let lines = e.paras.iter().map(lines).fold(0, i32::wrapping_add);
            let fits = float_to_int(b.h / (largest * 1.25)).max(1);
            if !measured_text && float(lines) > float(fits) * 1.6 {
                out.push(format!(
                    "{id} holds about {lines} lines in a box for {fits}; its words will shrink a lot. Fewer words, or \
                     a bigger box."
                ));
            }
            let quiet = e.role == Element::ROLE_SUBTITLE || e.role == Element::ROLE_CAPTION;
            let own = e.paras.first().and_then(|p| p.runs.first()).and_then(|r| r.style.color.as_deref());
            let color = own.unwrap_or(if quiet { "@muted" } else { "@text" });
            let under = e.fill.as_ref().and_then(|f| slide_color::argb(Some(&f.color), &theme)).unwrap_or(bg);
            if let Some(contrast) = slide_color::argb(Some(color), &theme).map(|fg| slide_color::contrast(fg, under))
                && contrast < CONTRAST
            {
                let said = chat_chart::fixed(contrast, 1);
                out.push(format!(
                    "{id}'s words ({color}) are too close to what is behind them to read (contrast {said}:1)."
                ));
            }
        }
        if (e.kind == Element::CARD || e.kind == Element::CARDS) && e.cards.is_empty() {
            out.push(format!("{id} is a card slot with no cards in it."));
        }
        if e.kind == Element::IMAGE && e.media.is_none() {
            out.push(format!("{id} is a picture slot with no picture; the person has to add one, or remove it."));
        }
    }
    if words > WORDS {
        out.push(format!(
            "About {words} words on one slide; aim for under {WORDS}. Put the rest in the speaker notes."
        ));
    }
    if let Some(f) = &s.deck {
        if !f.all && f.is_empty() {
            out.push("This deck slide talks about nothing yet: give it groups or cards.".to_string());
        }
        if let Some(frame) = show.deck_frame(i, false) {
            if frame.cards.is_empty() && p.deck.as_ref().is_some_and(|d| !d.is_empty()) {
                out.push("The deck draws nothing on this slide.".to_string());
            }
            if zone.is_some_and(|z| frame.cards.iter().any(|c| c.place.intersects(&z))) {
                out.push("Cards are drawn under the camera.".to_string());
            }
        }
    }
    out.extend(show.cues(i).warning());
    let clicks = builds::compile(s).count() - 1;
    if clicks > 5 {
        out.push(format!("{clicks} clicks on one slide; three or fewer keep it moving."));
    }
    if kotlin::is_blank(&s.notes) && !s.hidden {
        out.push("No speaker notes yet.".to_string());
    }
    out
}

/// `deckWords(p, i, name)`: what a deck slide draws, in words: how many cards, how large, and which are lit.
#[must_use]
pub fn deck_words(p: &Presentation, i: i32, name: &dyn Fn(i32) -> Option<String>) -> Option<String> {
    let frame = CompiledShow::new(p.clone()).deck_frame(i, false)?;
    let lit = frame.cards.iter().filter(|c| c.emphasis > 0.5).filter_map(|c| deck_stage::id_of(&c.key));
    let names: Vec<String> = distinct(lit).into_iter().filter_map(name).collect();
    let mut out = format!("{} cards drawn, the largest {} wide", frame.cards.len(), round(frame.widest()));
    if !names.is_empty() {
        out.push_str(&format!("; lit: {}", names.join(", ")));
    }
    Some(out)
}
