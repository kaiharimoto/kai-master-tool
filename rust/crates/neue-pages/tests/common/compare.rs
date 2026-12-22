//! A page's shot held to the studio's: the whole window and every word of it, within the bounds the frame's are held to.

use std::collections::BTreeSet;

use neue_specimen::page;
use neue_specimen::picture::Picture;

use super::decks::{Shot, folder_of};
use super::{Read, covering, milli, ours, pixels, semantics_at};

/// Whether a word is a time or a day, which the studio's say of the moment they are shot.
fn dated(words: &str) -> bool {
    let day = |part: &str| part.len() == 10 && part.bytes().filter(|b| *b == b'-').count() == 2;
    words == "Just now" || words.contains(" ago") || words.split(' ').any(day)
}

/// How `ours` is drawn against `theirs` within `area`; words where it is past the bound.
pub fn past(theirs: &Picture, ours: &Picture, area: [i32; 4], whole: bool) -> Option<String> {
    let raster = page::compare_within(theirs, ours, area.map(|v| v as u32)).expect("compared");
    let within = if whole { raster.within_bound() } else { raster.element_within_bound() };
    (!within).then(|| format!("{area:?}: {raster:?}"))
}

/// What the studio's picture of `shot` and ours do not share, and where ours is drawn past the bound; nothing while it has not
/// drawn it.
pub fn window(shot: &Shot) -> Vec<String> {
    let Some(theirs) = shot.studio(&shot.name) else { return Vec::new() };
    let scene = shot.scene();
    let size = scene.framed.size;
    let drawn = scene.framed.drawn();
    let whole = |area: [i32; 4]| past(&theirs, &drawn, area, true).map(|why| format!("{}: {why}", shot.name));
    // The trees read what stands behind a dialog too, so where that is not judged the dialog is held by its pixels.
    if let Some(parts) = shot.parts() {
        return parts.into_iter().filter_map(whole).collect();
    }
    let edge = milli([size.0, size.1, size.0, size.1]);
    let shows = |r: &Read| r.2[0] < r.2[2] && r.2[1] < r.2[3] && !dated(&r.1);
    let within = |(property, words, b): Read| (property, words, [0, 1, 2, 3].map(|i| b[i].clamp(0, edge[i])));
    let read = |all: Vec<Read>| -> BTreeSet<Read> { all.into_iter().map(within).filter(shows).collect() };
    let semantics = semantics_at(&folder_of(&shot.page).join(format!("{}.semantics.jsonl", shot.name)));
    let (kotlin, rust) = (read(semantics.into_iter().collect()), read(ours(&scene.framed.lay_out())));
    let said = |who: &str, r: &Read| format!("{}: {who} {} {:?} at {}", shot.name, r.0, r.1, pixels(r.2));
    let mut wrong: Vec<String> = kotlin.difference(&rust).map(|r| said("the studio has", r)).collect();
    wrong.extend(rust.difference(&kotlin).map(|r| said("we have", r)));
    // A code's modules are not the studio's ([`Shot::parts`]): only the words round it are held to them.
    if !shot.name.starts_with("qr") {
        wrong.extend(whole([0, 0, size.0, size.1]));
    }
    let words = kotlin.iter().filter(|r| r.0 == "Text");
    wrong.extend(
        words.filter_map(|r| past(&theirs, &drawn, covering(r.2), false)).map(|w| format!("{}: {w}", shot.name)),
    );
    wrong
}
