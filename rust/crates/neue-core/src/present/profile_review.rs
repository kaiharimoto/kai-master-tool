//! `core/present/ProfileReview.kt`: a rehearsal's check of a talk: a figure that no longer follows from its list, a
//! chapter that changed, a picture that has not arrived. Never whether an opinion, a line or a ruling is right.
//!
//! Parity lane: `profile-review`.

use crate::kotlin;
use crate::present::ai::present_report;
use crate::present::play::present_show::CompiledShow;
use crate::present::present_model::{Element, Presentation, Slide};
use crate::present::profile_plan::{ProfileInputs, ZONES, list_stamp, picture_names, profile_facts, zone_name};
use crate::present::{copies_of, distinct, get, guide_profile, size};

/// `Finding`: what to look at, on a slide or on the whole of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The slide.
    pub slide: Option<i32>,
    /// What is wrong.
    pub message: String,
}

/// `uncovered(p)`: every card of every pile that no shown slide is about.
#[must_use]
pub fn uncovered(p: &Presentation) -> Vec<(&'static str, i32)> {
    let Some(deck) = &p.deck else { return Vec::new() };
    let about = |s: &Slide, zone: &str, id: i32| {
        let source = s.source.as_ref().filter(|r| r.zone == zone && r.focus == Some(id));
        !s.hidden && source.is_some() && s.elements.iter().any(|e| e.cards.contains(&id))
    };
    let mut out = Vec::new();
    for zone in ZONES {
        let ids = distinct(deck.section(zone).iter().copied());
        out.extend(ids.into_iter().filter(|id| !p.slides.iter().any(|s| about(s, zone, *id))).map(|id| (zone, id)));
    }
    out
}

/// `check(p, live, measuredText, mediaPresent)`: `live` is the deck and the guide as they are now, `measured_text` says
/// the words were measured as they are drawn, and `present` whether a picture's file is here.
#[must_use]
pub fn check(
    p: &Presentation,
    live: Option<&ProfileInputs<'_>>,
    measured_text: bool,
    present: &dyn Fn(&str) -> bool,
) -> Vec<Finding> {
    let show = CompiledShow::new(p.clone());
    let mut out = Vec::new();
    let mut whole = |message: String| out.push(Finding { slide: None, message });
    if show.first().is_none() {
        whole("No visible slides.".to_string());
    }
    if let Some(origin) = &p.profile {
        if p.deck.as_ref().map(list_stamp).as_ref() != Some(&origin.list_stamp) {
            whole("The embedded list changed. Check ratios and Extra Deck examples.".to_string());
        }
        if live.is_some_and(|live| live.list_stamp != origin.list_stamp) {
            whole(
                "The builder has a different Main, Extra or Side Deck. This profile keeps the earlier list."
                    .to_string(),
            );
        }
        if origin.expected_coverage {
            for (zone, id) in uncovered(p) {
                let name = live.and_then(|live| live.name(id)).map_or_else(|| id.to_string(), String::from);
                whole(format!("{} has no visible card slide for {name}.", zone_name(zone)));
            }
        }
    }
    let missing: Vec<String> = picture_names(p).into_iter().filter(|key| !present(key)).collect();
    if !missing.is_empty() {
        let n = missing.len();
        let files = if n == 1 { "1 picture file is".to_string() } else { format!("{n} picture files are") };
        whole(format!("{files} missing. Check sync or import the travel copy."));
    }
    let disputed = live.map(guide_profile::disputed_notes).unwrap_or_default();
    for (i, slide) in p.slides.iter().enumerate().filter(|(_, s)| !s.hidden) {
        let i = size(i);
        let mut flag = |message: String| out.push(Finding { slide: Some(i), message });
        for message in present_report::check_with(p, i, &show, measured_text) {
            let named = |e: &&Element| !kotlin::is_blank(&e.name) && message.starts_with(&e.id);
            let item = slide.elements.iter().find(named);
            flag(item.map_or(message.clone(), |e| format!("{}{}", e.name, &message[e.id.len()..])));
        }
        let absent = |e: &Element| e.kind == Element::IMAGE && e.media.as_ref().is_some_and(|m| missing.contains(m));
        if slide.elements.iter().any(absent) {
            flag("A picture on this slide has not arrived.".to_string());
        }
        let shown = |id: &String| p.slide(id).is_some_and(|s| !s.hidden);
        if slide.elements.iter().filter_map(|e| e.link.as_ref()).any(|id| !shown(id)) {
            flag("A linked slide is hidden or missing.".to_string());
        }
        if let Some(live) = live {
            let lost = |id: &i32| live.card(*id).is_none() && get(&p.card_media, id).is_none();
            if slide.elements.iter().flat_map(|e| &e.cards).any(lost) {
                flag("A card print is missing from this device.".to_string());
            }
        }
        check_source(p, slide, live, &mut flag, |zone, id| {
            disputed.iter().any(|((z, of), note)| *z == zone && *of == id && *note == slide.notes)
        });
    }
    out
}

/// What `check` asks of what a slide rests on.
fn check_source(
    p: &Presentation,
    slide: &Slide,
    live: Option<&ProfileInputs<'_>>,
    flag: &mut dyn FnMut(String),
    disputed: impl Fn(&str, i32) -> bool,
) {
    let Some(source) = &slide.source else { return };
    if !source.facts_stamp.is_empty() && source.facts_stamp != profile_facts(&slide.elements, &source.kind) {
        flag(
            match source.kind.as_str() {
                "link" => "The QR code or its label changed. Scan the code and check both addresses.",
                "side" => "The side plan changed. Check both piles and recount the swaps.",
                _ => "A generated value or print changed. Verify the figures against the list or rebuild this slide.",
            }
            .to_string(),
        );
    }
    if let (Some(focus), Some(deck)) = (source.focus, &p.deck) {
        let n = copies_of(deck.section(&source.zone), focus);
        if disputed(&source.zone, focus) {
            flag("This guide note came from a different copy count. Review it before speaking.".to_string());
        }
        if !slide.elements.iter().any(|e| e.cards.contains(&focus)) {
            flag("The card on screen has changed since the ratio was set.".to_string());
        }
        let said = slide.elements.iter().find(|e| e.name == "Copies").map(Element::plain_text);
        if source.copies != Some(n) || n == 0 || said != Some(n.to_string()) {
            flag(format!("The snapshot has {n} in the {}. Check the copy count.", zone_name(&source.zone)));
        }
    }
    let (Some(live), Some(origin)) = (live, &p.profile) else { return };
    for id in &source.chapters {
        let stood = get(&source.chapter_stamps, id).or_else(|| get(&origin.chapter_stamps, id));
        let now = live.chapter(id);
        if now.is_none() || get(&live.stamps, id) != stood {
            let title = now.map_or(id, |c| &c.title);
            flag(format!("Check the updated guide source for \u{201c}{title}\u{201d}."));
        }
    }
    if let (Some(total), Some(target)) = (source.total, source.target)
        && live.example(total, target, source.prior.as_ref(), source.focus).is_none()
    {
        flag("The current Extra Deck cannot pay this Cannons example.".to_string());
    }
}
