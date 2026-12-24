//! What the engine can play of a deck (`effects/Coverage.kt`, `EffectsApp.kt`'s `CardArt`): the line that stands beside every
//! share, and unfolded, the deck small with the cards that do nothing dimmed, and the way to have them written. One part for
//! the Mapper, the goldfish and the Effects app.
//!
//! Writing an effect is Ai's work and the person's own ask. Neither is in this version yet, and a press here says so.

use neue_core::duel::mapper::compare::deck_coverage::DeckCoverage;
use neue_core::model::card::CardId;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::Effects;
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::shell::App;

/// What its own presses begin with.
pub(crate) const COVERAGE: &str = "coverage:";
const WHICH: &str = "coverage:which";
const CARD: &str = "coverage:card:";
pub(crate) const WRITE: &str = "coverage:write";

/// How many cards that do nothing are named.
const NAMED: usize = 6;

/// `CoverageStrip`.
pub(crate) fn strip(kit: &Kit, app: &App, coverage: &DeckCoverage) -> Node {
    let gap = kit.px(8.0);
    let open = app.held::<Effects>().is_some_and(|e| e.unfolded.as_ref() == Some(coverage));
    let inert = coverage.inert.len();
    let words = if inert == 0 {
        format!("{}.", coverage.words())
    } else {
        let are = if inert == 1 { "is" } else { "are" };
        format!("{}: {inert} {are} played as inert, so every share is at least what it says.", coverage.words())
    };
    let words = kit.nu_text(&words, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
    let mut line = vec![words.weighted(1.0, false)];
    if inert > 0 {
        let act = kit.action(if open { "Fold" } else { "Which" }, ActionStyle::default());
        line.push(act.pressing(Press::new(WHICH)));
    }
    let mut parts = vec![Node::row(kit.px(12.0), Bias::CENTER, line)];
    if open && inert > 0 {
        let width = if app.builder.form.phone() { 30.0 } else { 36.0 };
        let art = coverage.cards.iter().map(|code| {
            card_art(kit, app, *code, width, coverage.inert.contains(code), ("Open", &format!("{CARD}{code}")))
        });
        let named: Vec<String> = coverage
            .inert
            .iter()
            .take(NAMED)
            .map(|code| {
                let copies = coverage.copies.iter().find(|(c, _)| c == code).map_or(1, |(_, n)| *n);
                format!("{} ×{copies}", crate::mapper::runs::name(app, *code))
            })
            .collect();
        let more = if inert > NAMED { ", …" } else { "" };
        parts.push(kit.label("The deck, the inert cards dimmed", false));
        parts.push(Node::flow(kit.px(4.0), Along::Start, kit.px(4.0), art.collect()));
        parts.push(kit.words(&format!("Most copies first: {}{more}", named.join(", ")), false, false));
        parts.push(write_these(kit, inert, WRITE));
    }
    Node::column(gap, Bias::START, parts)
}

/// `WriteThese`: an ask to have `n` cards written, called `name`.
pub(crate) fn write_these(kit: &Kit, n: usize, name: &str) -> Node {
    let words = if n <= 1 { "Write it".to_string() } else { format!("Write these {n}") };
    let act = kit.action(&words, ActionStyle::default()).pressing(Press::new(name));
    act.outside(vec![kit.flush_start()])
}

/// What a press that asks for an effect to be written says, until it can be.
pub(crate) fn not_written(app: &mut App) {
    app.missing("Having an effect written");
}

/// `CardArt`: a card's art, `width` dp wide, which a press opens or whatever `caption` says; a card the pool does not know is
/// a box with its number.
pub(crate) fn card_art(
    kit: &Kit,
    app: &App,
    code: i32,
    width: f32,
    dimmed: bool,
    (caption, name): (&str, &str),
) -> Node {
    let press = Press::new(name).caption(caption);
    let Some(face) = thumb(kit, app, code, width) else {
        let (w, h) = size(kit, width);
        let said = kit.nu_text(&code.to_string(), Role::Label, kit.colors.quiet, Some(3), TextAlign::Left);
        let pad = kit.px(4.0);
        let chain =
            [Modifier::Width(w), Modifier::Height(h), Modifier::Press(press), Modifier::Padding(pad, pad, pad, pad)];
        return said.outside(chain.into());
    };
    let mut chain = Vec::new();
    if dimmed {
        chain.push(Modifier::Alpha(0.45));
    }
    chain.push(Modifier::Press(Press { emphasis: true, ..press }));
    face.outside(chain)
}

/// A card `width` dp wide in pixels: as tall as its picture, a pixel begun a whole one.
pub(crate) fn size(kit: &Kit, width: f32) -> (i32, i32) {
    let w = kit.px(width);
    (w, (w as f32 / CARD_RATIO).ceil() as i32)
}

/// The same art and nothing to press; none for a card the pool does not know.
pub(crate) fn thumb(kit: &Kit, app: &App, code: i32, width: f32) -> Option<Node> {
    let card = app.builder.cards.by_id(CardId(code))?;
    let (w, h) = size(kit, width);
    let shown = Shown { corner: app.builder.listed(card), ..Shown::default() };
    Some(faces::face(kit, &app.faces, Slot::Zone(code, width as i32), card, w, h, shown))
}

/// One of its presses. Whether it was.
pub(crate) fn chose(app: &mut App, name: &str, coverage: impl FnOnce(&App) -> Option<DeckCoverage>) -> bool {
    if !name.starts_with(COVERAGE) {
        return false;
    }
    if let Some(code) = name.strip_prefix(CARD).and_then(|code| code.parse().ok()) {
        app.desk.viewing = Some(CardId(code));
    } else if name == WRITE {
        not_written(app);
    } else {
        let of = coverage(app);
        app.with(|e: &mut Effects, _| e.unfolded = if e.unfolded == of { None } else { of });
    }
    true
}
