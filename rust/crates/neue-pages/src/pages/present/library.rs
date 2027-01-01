//! The library of presentations (`PresentLibrary`, `LibraryTile`): each on a tile, its first slide over its name.

use std::sync::Arc;

use neue_core::kotlin;
use neue_core::prep::dates;
use neue_core::present::present_model::{Presentation, style_name};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::ask::Ask as Question;
use super::new;
use crate::desk::Outcome;
use crate::parts::{self, Writing};
use crate::present::holder::Presentations;
use crate::present::marks;
use crate::present::stand::{self, Cards, Look, Place};
use crate::present::takes::Takes;
use crate::shell::{App, Drawn, Menu, Room, Row};

/// The page's scrolling box.
const LIST: &str = "scroll:present:library";
/// The field, and what the page itself does.
pub(super) const FIND: &str = "present:find";
const NEW: &str = "present:new";
const IMPORT: &str = "present:import";
/// A tile's, each with the presentation's id after it.
const TILE: &str = "present:tile:";
const OPEN: &str = "present:open:";
const SHOW: &str = "present:show:";
const OBS: &str = "present:obs:";
const MORE: &str = "present:more:";

/// The least a tile is wide, and what stands between them, in dp.
const LEAST: f32 = 318.0;
const BETWEEN: (f32, f32) = (16.0, 20.0);
/// From how many on they can be searched.
const SEARCHED: usize = 3;

/// Whether `query` is in a presentation's name, its creator, its deck's name, or a slide's title or section.
fn has(p: &Presentation, query: &str) -> bool {
    let query = kotlin::lowercase(query);
    let is = |words: &str| kotlin::lowercase(words).contains(&query);
    is(&p.name)
        || is(&p.creator)
        || p.deck.as_ref().is_some_and(|deck| is(&deck.name))
        || p.slides.iter().any(|slide| is(&slide.title) || slide.section.as_deref().is_some_and(is))
}

fn found(present: &Presentations, query: &str) -> Vec<Arc<Presentation>> {
    let words = kotlin::trim(query);
    let all = present.library.iter();
    all.filter(|p| kotlin::is_blank(words) || has(p, words)).cloned().collect()
}

/// How many slides, which deck where the name does not say it, how it is told, and when it changed.
fn details(p: &Presentation, zone: fn(i64) -> i64) -> String {
    let slides = if p.slides.len() == 1 { "1 slide".to_string() } else { format!("{} slides", p.slides.len()) };
    let deck = p.deck.as_ref().map(|deck| deck.name.clone());
    let told =
        |name: &String| !kotlin::is_blank(name) && !kotlin::lowercase(&p.name).contains(&kotlin::lowercase(name));
    let offset = i32::try_from(zone(p.updated_at) / 60_000).unwrap_or(0);
    let changed = dates::short(p.updated_at, offset, None);
    let changed = changed.split(',').next().unwrap_or_default().to_string();
    let style = if p.profile.is_some() { "Guide profile" } else { style_name(&p.style) };
    let said = [Some(slides), deck.filter(told), Some(style.to_string()), Some(changed)];
    said.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
}

fn makes(kit: &Kit, words: &str, name: &str, primary: bool) -> Node {
    kit.action(words, ActionStyle { primary, opens: true, ..ActionStyle::default() }).pressing(Press::new(name))
}

/// The page, `room` pixels.
pub(super) fn body(
    kit: &Kit,
    app: &App,
    present: &Presentations,
    room: Room,
    (query, writing): (&str, Option<&Writing>),
) -> Node {
    if !present.loaded {
        return Node::space();
    }
    if present.library.is_empty() {
        let line = "Start with your saved groups, card counts and guide. Or import an assistant outline (.json or .zip) or \
                    an editable travel copy (.neuepresent).";
        let does = vec![makes(kit, "New deck profile", NEW, true), makes(kit, "Import", IMPORT, false)];
        let does = kit.across(0, does).outside(vec![kit.flush_start()]);
        return parts::empty(kit, "No presentations yet.", line, Some(does));
    }
    let count = present.library.len();
    let count = if count == 1 { "1 presentation".to_string() } else { format!("{count} presentations") };
    let said = Node::column(0, Bias::START, vec![kit.title("Presentations", false), kit.words(&count, false, true)]);
    let does = [makes(kit, "Import", IMPORT, false), makes(kit, "New deck profile", NEW, true)];
    let head = std::iter::once(said.weighted(1.0, true)).chain(does).collect();
    let mut lines = vec![Node::row(0, Bias::CENTER, head).with(Modifier::FillMaxWidth)];
    if present.library.len() > SEARCHED || !query.is_empty() || writing.is_some() {
        let (said, caret) = parts::written(writing, FIND, query);
        let field = kit.field_typed(said, None, "Find a presentation, deck, creator or slide", caret, None);
        let inside = vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(FIND))];
        lines.push(field.outside(inside).named(FIND));
    }
    let found = found(present, query);
    if found.is_empty() {
        lines.push(kit.words("No matching presentations.", false, true));
    }
    let wide = room.width - 2 * kit.px(24.0);
    lines.push(tiles(kit, app, present, &found, (wide, room.height)).weighted(1.0, true));
    Node::column(kit.px(16.0), Bias::START, lines).with(Modifier::FillMaxSize).with(Modifier::Padding(
        kit.px(24.0),
        kit.px(16.0),
        kit.px(24.0),
        kit.px(16.0),
    ))
}

/// The tiles, as many to a row as fit; only the slides near what is in sight are drawn.
fn tiles(kit: &Kit, app: &App, present: &Presentations, all: &[Arc<Presentation>], room: (i32, i32)) -> Node {
    let columns = parts::columns(room.0, kit.px(LEAST), kit.px(BETWEEN.0));
    let (gap, from) = (kit.px(BETWEEN.1), app.scrolled(LIST));
    let mut top = 0;
    let mut rows = Vec::new();
    for row in all.chunks(columns.len()) {
        let words: Vec<Node> = row.iter().map(|p| words(kit, app, p)).collect();
        let tall = words.iter().zip(&columns).map(|(words, wide)| {
            stand::high(*wide) + kit.px(6.0) + measure(words, Constraints::up_to(*wide, INFINITY)).bounds.height
        });
        let tall = tall.max().unwrap_or(0);
        let seen = top + tall > from - room.1 && top < from + 2 * room.1;
        top += tall + gap;
        let tiles = row.iter().zip(words).zip(&columns).map(|((p, words), wide)| {
            let size = (*wide, stand::high(*wide));
            let slide = if seen { first(kit, app, present, p, size) } else { Node::space() };
            let press = Press::labelled(format!("{TILE}{}", p.id), format!("Open {}", p.name));
            let slide = slide.outside(vec![Modifier::Width(size.0), Modifier::Height(size.1), Modifier::Press(press)]);
            Node::column(kit.px(6.0), Bias::START, vec![slide, words]).with(Modifier::Width(*wide))
        });
        rows.push(Node::row(kit.px(BETWEEN.0), Bias::START, tiles.collect()));
    }
    Node::column(gap, Bias::START, rows)
        .with(Modifier::FillMaxWidth)
        .outside(vec![Modifier::VerticalScrolled(kit.px(24.0), from)])
        .named(LIST)
}

/// Its first slide that is not skipped, with its edge. A slide of the deck stands without its cards, as it does in Kotlin's.
fn first(kit: &Kit, app: &App, present: &Presentations, p: &Arc<Presentation>, size: (i32, i32)) -> Node {
    let shown = p.slides.iter().position(|slide| !slide.hidden).unwrap_or(0);
    let cards = Cards::new(kit, app, present, Place::Tile, p);
    let look = Look { bare: true, ..Look::default() };
    marks::edged(kit, stand::node(&cards, p, shown, size, &look), size, false)
}

/// What stands under a tile's slide.
fn words(kit: &Kit, app: &App, p: &Presentation) -> Node {
    let does = |words: &str, name: &str| {
        kit.action(words, ActionStyle::default()).pressing(Press::new(format!("{name}{}", p.id)))
    };
    let mut row = vec![does("Open", OPEN), does("Present", SHOW)];
    if !app.android {
        let caption = "Start in a separate slides window with private speaker notes";
        let press = Press::new(format!("{OBS}{}", p.id)).caption(caption);
        row.push(kit.action("OBS", ActionStyle::default()).pressing(press));
    }
    row.push(makes(kit, "More", &format!("{MORE}{}", p.id), false));
    let row = kit.across(0, row).outside(vec![kit.flush_start()]);
    let lines = |words: &str, medium: bool| {
        let role = if medium { Role::TextMedium } else { Role::Text };
        let colour = if medium { kit.colors.ink } else { kit.colors.quiet };
        kit.nu_text(words, role, colour, Some(2), TextAlign::Left)
    };
    Node::column(kit.px(6.0), Bias::START, vec![lines(&p.name, true), lines(&details(p, app.zone), false), row])
}

fn of(present: &Presentations, id: &str) -> Option<Arc<Presentation>> {
    present.library.iter().find(|p| p.id == id).cloned()
}

/// The presentation `id` opened, and shown at once when `show`, which is the audience's window too for a recorder.
fn open(app: &mut App, id: &str, show: Option<super::Start>) {
    let opened = app.with(|present: &mut Presentations, _| {
        let p = of(present, id);
        if let Some(p) = &p {
            present.open_it(p);
        }
        p.is_some()
    });
    if let Some(start) = show.filter(|_| opened) {
        super::present(app, start);
    }
}

/// Something of the library's pressed.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
    let is = |prefix: &str| name.strip_prefix(prefix);
    if name == NEW {
        new::open(app, None);
    } else if name == IMPORT {
        super::import(app);
    } else if let Some(id) = is(TILE).or_else(|| is(OPEN)) {
        open(app, id, None);
    } else if let Some(id) = is(SHOW) {
        open(app, id, Some(super::Start::default()));
    } else if let Some(id) = is(OBS) {
        open(app, id, Some(super::Start { recorder: true, ..super::Start::default() }));
    } else if let Some(id) = is(MORE) {
        app.menu = Some(more(id, drawn.below(name)));
    } else {
        return Outcome::default();
    }
    Outcome::done()
}

fn more(id: &str, at: (f32, f32)) -> Menu {
    let does = |key: &str, words: &str, deed: fn(&mut App, &Arc<Presentation>)| {
        let id = id.to_string();
        Row::new(key, words, move |app: &mut App| {
            if let Some(p) = app.held::<Presentations>().and_then(|present| of(present, &id)) {
                deed(app, &p);
            }
        })
    };
    let rows = vec![
        does("travel", "Export travel copy", super::travel),
        does("copy", "Duplicate", |app, p| {
            app.with(|present: &mut Presentations, _| present.duplicate(p));
        }),
        does("delete", "Delete", delete).apart(true),
    ];
    Menu::new("presentation", at, rows)
}

fn delete(app: &mut App, p: &Arc<Presentation>) {
    let id = p.id.clone();
    app.open_dialog(Question {
        title: format!("Delete {}?", p.name),
        words: "Its slides, notes and takes go. Its pictures stay until no presentation uses them.".into(),
        keep: "Keep it",
        does: "Delete it",
        deed: Box::new(move |app: &mut App| {
            app.with(|present: &mut Presentations, _| present.delete(&id));
            crate::drafts::forget(app, &id);
            app.with(|takes: &mut Takes, app| takes.delete_all(app, &id));
        }),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::kotlinx;

    fn talk(json: &str) -> Presentation {
        kotlinx::constant(json)
    }

    #[test]
    fn a_talk_is_found_by_its_deck_its_creator_and_a_slide_s_words() {
        let p = talk(
            r#"{"id":"p","name":"Regional","creator":"Someone","deck":{"name":"Lamp of Tin"},
                "slides":[{"id":"s","title":"The Opening","section":"Combos"}]}"#,
        );
        for query in ["regional", "SOME", "lamp", "opening", "combo"] {
            assert!(has(&p, query), "{query}");
        }
        assert!(!has(&p, "siding"));
    }

    #[test]
    fn a_tile_names_the_deck_only_where_its_name_does_not() {
        let line = |json: &str| details(&talk(json), |_| 0);
        assert_eq!(
            line(r#"{"id":"p","name":"Regional","deck":{"name":"Lamp of Tin"},"slides":[{"id":"s"}],"updatedAt":0}"#),
            "1 slide \u{b7} Lamp of Tin \u{b7} Spotlight \u{b7} 1 Jan"
        );
        assert_eq!(
            line(r#"{"id":"p","name":"lamp of tin deck profile","deck":{"name":"Lamp of Tin"},"updatedAt":0}"#),
            "0 slides \u{b7} Spotlight \u{b7} 1 Jan"
        );
    }
}
