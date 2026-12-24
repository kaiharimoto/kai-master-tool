//! `core/present/PictureDetail.kt`: a crop that leaves the picture whole, and a close-up as two ordinary pictures that
//! change places on one click, so an older build draws them too.
//!
//! Parity lane: `profile-slides`.

use crate::kotlin::random::Random;
use crate::present::present_model::{Anim, Element, Slide};
use crate::present::slide_layouts::present_ids;

/// `valid(region)`: left, top, right and bottom inside the picture, and a hundredth of it at least a side.
#[must_use]
pub fn valid(region: &[f32]) -> bool {
    let &[left, top, right, bottom] = region else { return false };
    region.iter().all(|v| (0.0..=1.0).contains(v))
        && left <= 0.95
        && top <= 0.95
        && right - left >= 0.01
        && bottom - top >= 0.01
}

/// `Pairing`: a picture and its close-up.
#[derive(Debug, Clone, PartialEq)]
pub struct Pairing {
    /// The whole picture, leaving.
    pub first: Element,
    /// The close-up, coming in with it.
    pub last: Element,
}

/// `pair(slide, e)`: the crossfade `e` is one side of, while it still is one.
#[must_use]
pub fn pair(slide: &Slide, e: &Element) -> Option<Pairing> {
    if e.kind != Element::IMAGE || e.group.is_none() {
        return None;
    }
    let mates: Vec<&Element> = slide.elements.iter().filter(|it| it.group == e.group).collect();
    let [first, last] = mates[..] else { return None };
    #[allow(clippy::float_cmp)] // The same place, bit for bit but for a zero's sign, as Kotlin asks.
    let apart = first.x != last.x
        || first.y != last.y
        || first.w != last.w
        || first.h != last.h
        || first.rotation != last.rotation;
    if first.kind != Element::IMAGE
        || first.media.is_none()
        || last.kind != Element::IMAGE
        || last.media != first.media
        || last.name != "Close-up"
        || !valid(&last.crop)
        || apart
        || first.anchor != last.anchor
    {
        return None;
    }
    let ([a], [b]) = (&first.animations[..], &last.animations[..]) else { return None };
    let crossfade = a.kind == Anim::EXIT
        && b.kind == Anim::ENTRANCE
        && a.trigger == Anim::ON_CLICK
        && b.trigger == Anim::WITH_PREVIOUS
        && b.order == a.order.wrapping_add(1);
    crossfade.then(|| Pairing { first: first.clone(), last: last.clone() })
}

/// `reframe(slide, id, crop, reveal)`: a picture cropped, or shown whole and then its detail; a pair keeps its place
/// among the clicks.
///
/// # Errors
///
/// Why it cannot be, in Kotlin's words.
pub fn reframe(slide: &Slide, id: &str, crop: &[f32], reveal: bool, random: &mut Random) -> Result<Slide, String> {
    let selected = slide.element(id).ok_or("Required value was null.")?;
    if selected.kind != Element::IMAGE || selected.media.is_none() {
        return Err("Failed requirement.".to_string());
    }
    if !(valid(crop) || crop.is_empty() && !reveal) {
        return Err("Select a rectangle inside the picture.".to_string());
    }
    let pair = pair(slide, selected);
    let original = pair.as_ref().map_or(selected, |p| &p.first);
    let mut base = original.clone();
    if pair.is_some() {
        base.group = None;
        base.animations = Vec::new();
    }
    base.image_fit = Element::FIT_CONTAIN.to_string();
    let layers = if reveal {
        if base.group.is_some() || !base.animations.is_empty() {
            return Err("Choose a single picture with no builds.".to_string());
        }
        let kept = pair.as_ref().map(|p| (&p.first.animations[0], &p.last.animations[0]));
        let last = slide.elements.iter().flat_map(|e| &e.animations).map(|a| a.order).max().unwrap_or(-1);
        let order = kept.map_or(last.wrapping_add(1), |(leave, _)| leave.order);
        if !(0..i32::MAX).contains(&order) {
            return Err("Failed requirement.".to_string());
        }
        let group = match pair.as_ref().and_then(|p| p.first.group.clone()) {
            Some(group) => group,
            None => present_ids::next("g", random),
        };
        let (leave, show) = if let Some((leave, show)) = kept {
            (leave.clone(), show.clone())
        } else {
            let leave = Anim {
                kind: Anim::EXIT.to_string(),
                duration_ms: 180,
                order,
                ..Anim::new(present_ids::next("a", random))
            };
            let show = Anim {
                trigger: Anim::WITH_PREVIOUS.to_string(),
                duration_ms: 180,
                order: order + 1,
                ..Anim::new(present_ids::next("a", random))
            };
            (leave, show)
        };
        let close = pair.as_ref().map_or_else(|| present_ids::next("e", random), |p| p.last.id.clone());
        let group = Some(group);
        vec![
            Element { crop: Vec::new(), group: group.clone(), animations: vec![leave], ..base.clone() },
            Element {
                id: close,
                name: "Close-up".to_string(),
                crop: crop.to_vec(),
                group,
                animations: vec![show],
                ..base
            },
        ]
    } else {
        vec![Element { crop: crop.to_vec(), ..base }]
    };
    let gone = pair.as_ref().map(|p| p.last.id.as_str());
    let elements = slide.elements.iter().flat_map(|e| {
        if e.id == original.id {
            layers.clone()
        } else if Some(e.id.as_str()) == gone {
            Vec::new()
        } else {
            vec![e.clone()]
        }
    });
    Ok(Slide { elements: elements.collect(), ..slide.clone() })
}
