//! `core/present/play/Morph.kt`: the Morph transition. An element arriving that has a partner on the slide leaving
//! travels from where its partner stood; every other fades.
//!
//! Parity lane: `present-show`.

use crate::kotlin;
use crate::layout::coerce;
use crate::present::play::builds::ElementState;
use crate::present::present_codec::geometry;
use crate::present::present_model::{Element, Slide};
use crate::present::stage::webcam_layout::Box;

/// `Partner`: an element arriving, the one it comes from, and both their boxes on the canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct Partner {
    /// The element leaving.
    pub from: String,
    /// The element arriving.
    pub to: String,
    /// Where the first stood.
    pub from_box: Box,
    /// Where the second stands.
    pub to_box: Box,
}

type Rule = fn(&Element, &Element) -> bool;

/// What makes two elements partners, in this order: one key, one id and kind, one kind and the same words, two titles.
const RULES: [Rule; 4] = [
    |a, b| a.morph_key.is_some() && a.morph_key == b.morph_key,
    |a, b| a.id == b.id && a.kind == b.kind,
    |a, b| {
        let words = a.plain_text();
        a.kind == b.kind && !kotlin::is_blank(&words) && words == b.plain_text()
    },
    |a, b| [a, b].iter().all(|e| e.kind == Element::TEXT && e.role == Element::ROLE_TITLE),
];

/// `pairs(leaving, leavingStage, arriving, arrivingStage)`: each element of the slide leaving taken once.
#[must_use]
pub fn pairs(leaving: &Slide, leaving_stage: &Box, arriving: &Slide, arriving_stage: &Box) -> Vec<Partner> {
    let mut free: Vec<&Element> = leaving.elements.iter().collect();
    let mut out: Vec<Partner> = Vec::new();
    for rule in RULES {
        for e in &arriving.elements {
            if out.iter().any(|p| p.to == e.id) {
                continue;
            }
            let Some(i) = free.iter().position(|it| rule(it, e)) else { continue };
            let partner = free.remove(i);
            out.push(Partner {
                from: partner.id.clone(),
                to: e.id.clone(),
                from_box: geometry::of(partner, leaving_stage),
                to_box: geometry::of(e, arriving_stage),
            });
        }
    }
    out
}

/// `travel(p, t)`: how an arriving element stands at eased progress `t`, 0 where its partner was and 1 home.
#[must_use]
pub fn travel(p: &Partner, t: f32) -> ElementState {
    let k = 1.0 - coerce(t, 0.0, 1.0);
    let (a, b) = (&p.from_box, &p.to_box);
    let ratio = if b.w > 0.0 && b.h > 0.0 && a.w > 0.0 && a.h > 0.0 { ((a.w / b.w) * (a.h / b.h)).sqrt() } else { 1.0 };
    ElementState {
        dx: (a.cx() - b.cx()) * k,
        dy: (a.cy() - b.cy()) * k,
        scale: 1.0 + (ratio - 1.0) * k,
        ..ElementState::SHOWN
    }
}
