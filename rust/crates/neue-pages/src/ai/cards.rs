//! An answer's cards laid out as a player reads them (`CardLayouts.kt`): a list as art, a deck as a decklist, a change as what
//! goes out over what comes in, a combo as a line of cards down the page, and an end board as the field. A press on any of
//! them opens it large.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::proposals::proposals::ProposalOp;
use neue_core::ai::text::chat_markdown::{CardGroup, CardLine, ChatBoard, Slot as Zone, Step};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::Role;
use neue_kit::layout::{Along, Bias, Modifier, Node};
use skia_safe::textlayout::TextAlign;

use super::answer::{Sheet, opens};
use super::chart::{empty_zone, whole};
use crate::builder::CARD_RATIO;
use crate::faces::{self, Shown, Slot};
use crate::pages::duel::set_tag;

/// How faint a card is that is going out, or set.
const FAINT: f32 = 0.5;

/// `cardNamed`: a card named in an answer, by its passcode, its exact name or the nearest one.
fn looked_up(pool: &CardIndex, name: &str) -> Option<CardId> {
    let code = kotlin::to_int_or_null(kotlin::trim(name));
    let exact = code.and_then(|code| pool.by_id(CardId(code))).or_else(|| pool.by_name(name));
    let found = exact.or_else(|| match card_words::resolve(name, pool) {
        Resolved::Found { card, .. } => Some(card),
        Resolved::Unknown { .. } => None,
    });
    found.map(|card| card.id)
}

/// What was found by name, in the pool it was looked for in.
type Found = (Option<Arc<CardIndex>>, HashMap<String, Option<CardId>>);

/// The cards the answers on screen have named, by how each was written: looked up once for a pool, since the nearest name to
/// one the pool does not know is asked of the whole of it.
#[derive(Default)]
pub struct Names(RefCell<Found>);

impl Names {
    /// The card of `pool` that `name` means.
    pub fn of<'p>(&self, pool: &'p Arc<CardIndex>, name: &str) -> Option<&'p Card> {
        let mut kept = self.0.borrow_mut();
        if !kept.0.as_ref().is_some_and(|of| Arc::ptr_eq(of, pool)) {
            *kept = (Some(Arc::clone(pool)), HashMap::new());
        }
        let id = match kept.1.get(name) {
            Some(known) => *known,
            None => *kept.1.entry(name.to_string()).or_insert(looked_up(pool, name)),
        };
        id.and_then(|id| pool.by_id(id))
    }
}

fn count(group: &CardGroup) -> i32 {
    group.lines.iter().map(|line| line.count).sum()
}

/// How a card of an answer is drawn beside its art.
#[derive(Clone, Copy, Default)]
struct How<'m> {
    /// Fainter: it is going out.
    dimmed: bool,
    /// What stands in its corner: `−` or `+`.
    mark: Option<&'m str>,
    /// Set face-down.
    set: bool,
}

impl Sheet<'_> {
    /// `cardWidth`: how wide a card is, in pixels, `across` of them to a row of `room`, between the two.
    fn card_width(&self, room: i32, across: i32, (least, most): (f32, f32)) -> f32 {
        let density = self.kit.density;
        let share = (room as f32 - 4.0 * density * (across - 1) as f32) / across as f32;
        share.max(least * density).min(most * density)
    }

    /// `ChatCard`: one card, `width` pixels across; a name the pool does not know is that name in its place, quiet.
    fn card(&self, name: &str, width: f32, how: How<'_>) -> Node {
        let kit = self.kit;
        let (wide, tall) = (whole(width), whole(width / CARD_RATIO));
        let boxed = |content: Vec<Node>| {
            Node::stack((Bias::START, Bias::START), content)
                .outside(vec![Modifier::Width(wide), Modifier::Height(tall)])
        };
        let Some(card) = self.names.of(self.pool, name) else {
            let inset = kit.px(4.0);
            let words = kit.nu_text(name, Role::Label, kit.colors.quiet, Some(5), TextAlign::Left);
            return boxed(vec![words.outside(vec![Modifier::Padding(inset, inset, inset, inset)])]);
        };
        let shown = Shown { corner: (self.corner)(card), ..Shown::default() };
        let face = faces::face(kit, self.faces, Slot::Answered(card.id.0), card, wide, tall, shown);
        let mut chain = Vec::new();
        if how.dimmed || how.set {
            chain.push(Modifier::Alpha(FAINT));
        }
        chain.push(Modifier::Press(opens(card)));
        let mut parts = vec![face.outside(chain)];
        if how.set {
            let middle = Node::stack((Bias::CENTER, Bias::CENTER), vec![set_tag(kit)]);
            parts.push(middle.with(Modifier::Width(wide)).with(Modifier::Height(tall)));
        }
        parts.extend(how.mark.map(|mark| faces::count_mark(kit, mark, true)));
        boxed(parts)
    }

    /// The card `name` alone, `width` pixels across, as it stands among words.
    pub(super) fn small(&self, name: &str, width: f32) -> Node {
        self.card(name, width, How::default())
    }

    /// `GroupHead`: a label over a group of cards, and how many there are.
    fn head(&self, label: &str, count: Option<i32>) -> Node {
        let mut words = vec![self.kit.label(label, false)];
        words.extend(count.map(|count| self.kit.label(&count.to_string(), true)));
        Node::row(self.kit.px(8.0), Bias::CENTER, words).with(Modifier::FillMaxWidth)
    }

    /// `Copies`: every copy as its art, wrapping.
    fn copies(&self, lines: &[CardLine], width: f32, how: How<'_>) -> Node {
        let every = lines.iter().flat_map(|line| (0..line.count).map(|_| self.card(&line.name, width, how)));
        let gap = self.kit.px(4.0);
        Node::flow(gap, Along::Start, gap, every.collect())
    }

    /// `CardsBlock`: a list of cards, under the labels the answer gave them.
    pub(super) fn cards(&self, groups: &[CardGroup], room: i32) -> Node {
        let width = self.card_width(room, if self.phone { 5 } else { 6 }, (44.0, 72.0));
        let mut parts = Vec::new();
        for group in groups {
            if !group.label.is_empty() {
                parts.push(self.head(&group.label, Some(count(group))));
            }
            parts.push(self.copies(&group.lines, width, How::default()));
        }
        Node::column(self.kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// The cards a question is about, as their art.
    pub(super) fn about(&self, cards: &[CardId], room: i32) -> Node {
        let line = |id: &CardId| Some(CardLine { count: 1, name: self.pool.by_id(*id)?.name.clone() });
        self.cards(&[CardGroup { label: String::new(), lines: cards.iter().filter_map(line).collect() }], room)
    }

    /// A proposal's cards: each of `sides` that has any, under what it is called, one of each card and how many.
    pub(super) fn sides(&self, sides: &[(&str, Vec<&ProposalOp>)], room: i32) -> Node {
        let kit = self.kit;
        let width = self.card_width(room, if self.phone { 5 } else { 6 }, (40.0, 64.0));
        let gap = kit.px(4.0);
        let mut parts = Vec::new();
        for (label, ops) in sides.iter().filter(|(_, ops)| !ops.is_empty()) {
            parts.push(kit.label(label, false));
            let cards = ops.iter().map(|op| {
                let copies = op.count.filter(|count| *count > 1).map(|count| format!("\u{d7}{count}"));
                self.card(&op.card, width, How { mark: copies.as_deref(), ..How::default() })
            });
            parts.push(Node::flow(gap, Along::Start, gap, cards.collect()));
        }
        Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// The cards of an offer to write effects, each of `groups` that has any under what it is called; the last cost nothing.
    pub(super) fn offered(&self, groups: [(&str, &[i32]); 3], room: i32) -> Node {
        let kit = self.kit;
        let width = self.card_width(room, if self.phone { 5 } else { 6 }, (40.0, 64.0));
        let gap = kit.px(4.0);
        let mut parts = Vec::new();
        for (at, (label, codes)) in groups.iter().enumerate().filter(|(_, (_, codes))| !codes.is_empty()) {
            let count = kit.label(&codes.len().to_string(), true);
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, vec![kit.label(label, false), count]));
            let how = How { dimmed: at == 2, ..How::default() };
            let cards = codes.iter().map(|code| self.card(&code.to_string(), width, how)).collect();
            parts.push(Node::flow(gap, Along::Start, gap, cards));
        }
        Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// `DeckBlock`: a decklist, section by section, ten across as one is read.
    pub(super) fn deck(&self, sections: &[CardGroup], room: i32) -> Node {
        let kit = self.kit;
        let pad = kit.px(10.0);
        let width = self.card_width(room - 2 * pad, 10, (28.0, 60.0));
        let counts: Vec<String> = sections.iter().map(|group| count(group).to_string()).collect();
        let head = vec![kit.label("Decklist", false), kit.label(&counts.join(" \u{b7} "), true)];
        let mut parts = vec![Node::row(kit.px(8.0), Bias::CENTER, head)];
        for group in sections {
            parts.push(self.head(&group.label, Some(count(group))));
            parts.push(self.copies(&group.lines, width, How::default()));
        }
        Node::column(kit.px(8.0), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)])
    }

    /// `CompareBlock`: what goes out, fainter and marked −, over what comes in, marked +.
    pub(super) fn compare(&self, (out, into): (&CardGroup, &CardGroup), room: i32) -> Node {
        let kit = self.kit;
        let width = self.card_width(room, if self.phone { 5 } else { 7 }, (40.0, 64.0));
        let mut parts = Vec::new();
        for (group, sign, or, dimmed) in [(out, "\u{2212}", "Out", true), (into, "+", "In", false)] {
            if group.lines.is_empty() {
                continue;
            }
            let label = if group.label.is_empty() { or } else { &group.label };
            parts.push(self.head(&format!("{label}  {sign}{}", count(group)), None));
            parts.push(self.copies(&group.lines, width, How { dimmed, mark: Some(sign), set: false }));
        }
        let net = count(into) - count(out);
        if net != 0 {
            let words =
                if net > 0 { format!("The deck grows by {net}.") } else { format!("The deck shrinks by {}.", -net) };
            parts.push(kit.words(&words, false, true));
        }
        Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// `LineBlock`: a combo down the page, a step a row: its number, the card it turns on, and what happens.
    pub(super) fn line(&self, steps: &[Step]) -> Node {
        let kit = self.kit;
        let width = (if self.phone { 40.0 } else { 46.0 }) * kit.density;
        let row = |(i, step): (usize, &Step)| {
            let below = if i + 1 == steps.len() { 0 } else { kit.px(8.0) };
            let number = Node::stack((Bias::CENTER, Bias::START), vec![kit.label(&format!("{:02}", i + 1), false)])
                .outside(vec![Modifier::Width(kit.px(20.0)), Modifier::Padding(0, kit.px(2.0), 0, 0)]);
            let mut parts = vec![number];
            let mut words = Vec::new();
            if let Some(card) = &step.card {
                parts.push(self.card(card, width, How::default()));
                words.push(kit.words_line(card, true, TextAlign::Left));
            }
            words.push(self.text(&step.action));
            let words = Node::column(kit.px(2.0), Bias::START, words);
            parts.push(words.outside(vec![Modifier::Padding(0, kit.px(2.0), 0, 0)]).weighted(1.0, true));
            Node::row(kit.px(10.0), Bias::START, parts)
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, 0, 0, below)])
        };
        Node::column(0, Bias::START, steps.iter().enumerate().map(row).collect()).with(Modifier::FillMaxWidth)
    }

    /// `BoardBlock`: the field as it is laid out, the Extra Monster Zones over the second and fourth columns, and the hand,
    /// the GY and the banished under it.
    pub(super) fn board(&self, board: &ChatBoard, room: i32) -> Node {
        let kit = self.kit;
        let pad = kit.px(10.0);
        // Six columns: the Field Zone, then the five zones of each row.
        let width = self.card_width(room - 2 * pad, 6, (30.0, 58.0));
        let size = (whole(width), whole(width / CARD_RATIO));
        let zone = |zone: Option<&Zone>, field: bool| match zone {
            Some(zone) => self.card(&zone.name, width, How { set: zone.set, ..How::default() }),
            None => empty_zone(kit, size, field),
        };
        let nothing = || Node::space().with(Modifier::Width(size.0));
        let gap = kit.px(4.0);
        let row = |zones: Vec<Node>| Node::row(gap, Bias::START, zones);
        let mut parts = Vec::new();
        if board.extra_monsters.iter().any(Option::is_some) {
            let extra = |i: usize| zone(board.extra_monsters.get(i).and_then(Option::as_ref), false);
            parts.push(row(vec![nothing(), nothing(), extra(0), nothing(), extra(1), nothing()]));
        }
        let every = |zones: &[Option<Zone>]| zones.iter().map(|of| zone(of.as_ref(), false)).collect::<Vec<_>>();
        parts.push(row(std::iter::once(nothing()).chain(every(&board.monsters)).collect()));
        let field = zone(board.field.as_ref(), true);
        parts.push(row(std::iter::once(field).chain(every(&board.spells)).collect()));
        for (label, pile) in [("Hand", &board.hand), ("GY", &board.graveyard), ("Banished", &board.banished)] {
            if !pile.is_empty() {
                parts.push(self.head(label, Some(pile.iter().map(|line| line.count).sum())));
                parts.push(self.copies(pile, width * 0.8, How::default()));
            }
        }
        Node::column(kit.px(6.0), Bias::START, parts)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)])
    }
}
