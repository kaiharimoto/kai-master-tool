//! The duel's table drawn (`DuelTable.kt`, `DuelCards.kt`): its frames, its cards as they lie, and everything that stands on
//! them or over them. Drawing reads the scene and changes nothing; what a press does is the arbiter's (`super::hands`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use neue_core::duel::action::{PING_NO, PING_OK, PING_WAIT, Place, Zone};
use neue_core::duel::drop::{self, DeckPart, DropSpot, Held};
use neue_core::duel::seats::DuelSeats;
use neue_core::duel::selection;
use neue_core::duel::state::{CardInst, DuelState, PileKind, ZoneKind};
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::duel::view::DuelSight;
use neue_core::input::triangle_cursor;
use neue_core::layout::duel_focus::{self, FocusSlot};
use neue_core::layout::duel_frames::{CardFrame, CardLook, Z_STRIP};
use neue_core::layout::duel_layout::{CARD_RATIO, DuelLayout, DuelSpot};
use neue_core::layout::slot::Slot;
use neue_core::model::card::{Card, CardId};
use neue_core::stored::generated::NeuePreferences;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Turned, measure};
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::chrome::{self, over};
use super::dice::{self, Dice};
use super::duels::{Duels, Pool};
use super::glide::{Drawn, Glides};
use super::hands::Hands;
use super::marks::{self, Shaft, Stats};
use super::picks;
use super::scene::{Scene, seen_box};
use super::shortcut_window;
use super::spotlight;
use crate::cursor;
use crate::faces::{self, Shown};
use crate::parts::Writing;
use crate::shell::App;

/// A card this wide has room for its numbers.
const PLATE_LEAST: f32 = 40.0;
/// A card's picture inside its frame, of its width.
const FRAME_INSET: f32 = 0.065;
/// How strong the back is over the face of a card its viewer knows is Set.
const SET_BACK: f32 = 0.5;
/// How far a card shrinks, and how faint it goes, over a Deck's three places.
const OVER_DECK: f32 = 0.45;
/// The table's layers past the frames' own.
const COORDS_Z: f32 = 6.0;
const FOCUS_Z: f32 = 70.0;
const CARRIED_Z: f32 = 100.0;
/// What the hands know a card by, its number after it, and a pile, its seat and its name after it; and where the arrows stand
/// on nothing.
pub(super) const CARD: &str = "duel:card:";
pub(super) const PILE: &str = "duel:pile:";
pub(super) const FOCUS: &str = "duel:focus";
/// The focus's tag, a Label and its room, dp.
const TAG_H: f32 = 20.0;
/// The room either side of a pile's count, dp.
const COUNT_PAD: f32 = 4.0;

/// What the table is drawn from.
pub(super) struct View<'a> {
    pub kit: &'a Kit,
    pub app: &'a App,
    pub duels: &'a Duels,
    pub scene: &'a Scene,
    pub hands: &'a Hands,
    pub glides: &'a RefCell<Glides>,
    pub dice: &'a RefCell<Dice>,
    /// The field being written.
    pub writing: Option<&'a Writing>,
    /// Concede has been pressed and is asked about.
    pub conceding: bool,
    /// The log's words, as last read.
    pub log: &'a RefCell<super::log::Kept>,
}

impl View<'_> {
    pub fn state(&self) -> &DuelState {
        &self.scene.state
    }

    pub fn layout(&self) -> &DuelLayout {
        &self.scene.layout
    }

    pub fn pool(&self) -> Pool<'_> {
        self.duels.pool(self.app)
    }

    /// Whether the table's eyes see a card.
    pub fn sees(&self, uid: i32) -> bool {
        self.scene.viewers.iter().any(|who| DuelSight::sees(self.state(), uid, Some(*who)))
    }

    /// Whether a card is read by name to the person (`readBy`): the table's eyes see it, or it lies in the open pile and is
    /// their own, whose face is drawn there though nobody "sees" a Deck (B920). A card this table was never told is not.
    pub fn reads(&self, uid: i32) -> bool {
        let (s, viewers) = (self.state(), &self.scene.viewers);
        let own = || DuelSeats::shown(s, uid, viewers, self.duels.strip);
        self.sees(uid) || (!viewers.is_empty() && s.card(uid).is_none_or(|c| c.code != 0) && own())
    }

    /// A card's name for the table's eyes; where they do not see it, that it is Set.
    pub fn name(&self, card: &CardInst) -> String {
        if self.sees(card.uid) { verbs::name_of(&self.pool(), card) } else { "a set card".into() }
    }

    /// A card's name, whoever sees it: only ever asked where that is already known.
    pub fn name_of(&self, card: &CardInst) -> String {
        verbs::name_of(&self.pool(), card)
    }

    /// The card of the pool a card on the table is; none for a token with no card of its own.
    pub fn card(&self, inst: &CardInst) -> Option<&Card> {
        if inst.token && inst.code == 0 { None } else { self.app.builder.cards.by_id(CardId(inst.code)) }
    }

    /// A card as the selection's words say it.
    pub fn label(&self, uid: i32) -> selection::Label {
        let (viewer, secret) = (self.duels.bottom, self.duels.secret());
        selection::label(self.state(), uid, self.sees(uid), &self.pool(), viewer, secret)
    }

    /// A card's frame as it is drawn: the carried card where the pointer holds it, an open pile's cards gone while one
    /// carried out of it looks for a place.
    pub fn drawn(&self, f: &CardFrame) -> CardFrame {
        let Some(c) = &self.hands.carry else { return *f };
        if f.uid == c.uid {
            let l = self.layout();
            return CardFrame {
                x: c.x - c.grab.0,
                y: c.y - c.grab.1,
                w: l.card,
                h: l.card_height,
                rotation: 0.0,
                z: CARRIED_Z,
                shown: true,
                ..*f
            };
        }
        CardFrame { shown: f.shown && !(c.left && f.in_strip), ..*f }
    }

    /// The frame of a card that is shown.
    pub fn shown(&self, uid: i32) -> Option<CardFrame> {
        self.scene.frame(uid).map(|f| self.drawn(f)).filter(|f| f.shown)
    }
}

/// What stands on the table, each thing at its layer: drawn from the lowest up, and in the order it came where two share one.
pub(super) struct Layers<'a> {
    kit: &'a Kit,
    items: Vec<(f32, (i32, i32), Node)>,
}

impl<'a> Layers<'a> {
    pub fn new(kit: &'a Kit) -> Self {
        Layers { kit, items: Vec::new() }
    }

    /// Something at a place in dp.
    pub fn put(&mut self, z: f32, (x, y): (f32, f32), node: Node) {
        self.put_px(z, (self.kit.px(x), self.kit.px(y)), node);
    }

    /// Something at a place in pixels.
    pub fn put_px(&mut self, z: f32, at: (i32, i32), node: Node) {
        self.items.push((z, at, node));
    }

    /// All of it, as one node.
    pub fn stacked(mut self) -> Node {
        self.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (at, nodes) = self.items.into_iter().map(|(_, at, node)| (at, node)).unzip();
        Node::place(at, nodes)
    }
}

/// The whole table.
pub(super) fn draw(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let carried = v.hands.carry.is_some();
    let left = v.hands.carry.as_ref().is_some_and(|c| c.left);
    let size = |node: Node| node.outside(vec![Modifier::Width(kit.px(l.width)), Modifier::Height(kit.px(l.height))]);
    let px = kit.density;
    let frames = l.spots.iter().filter(|(spot, _)| !matches!(spot, DuelSpot::Hand(_)));
    let frames = frames.map(|(_, b)| [b.left * px, b.top * px, b.width * px, b.height * px]).collect();
    out.put(0.0, (0.0, 0.0), size(Node::space().with(Modifier::Draw(marks::outlines(kit, frames)))));
    pile_labels(v, out);
    // Only where there are keys to press: on a phone they were "Sh…" in every zone.
    let keys = !v.app.builder.form.touch() || v.app.keyboard;
    if let Some(p) = v.duels.placed.filter(|p| keys && v.duels.now() < p.until) {
        zone_numbers(v, out, &p);
    }
    cards(v, out);
    if let Some((seat, kind)) = v.duels.strip.filter(|_| !left) {
        chrome::strip_ground(v, out, seat, kind);
    }
    chrome::shuffle_offer(v, out);
    if !carried {
        if v.duels.verbs_shown() && v.duels.selection.len() < 2 && v.duels.choosing().is_none() {
            chrome::verb_strip(v, out);
        }
        picks::badges(v, out);
        picks::bar(v, out);
        picks::ordering(v, out);
    }
    if v.app.settings().duel.coordinates {
        coordinates(v, out);
    }
    if !carried {
        focus_ring(v, out);
    }
    chrome::chain_well(v, out);
    picks::chain_menu(v, out);
    if let Some(from) = v.duels.link_target {
        picks::link_target_band(v, out, from);
    }
    let shafts = arrows(v);
    if !shafts.is_empty() {
        let z = if v.duels.strip.is_some() { Z_STRIP - 1.0 } else { 50.0 };
        out.put(z, (0.0, 0.0), size(Node::space().with(Modifier::Draw(marks::arrows(kit, shafts)))));
    }
    pings(v, out);
    drop_hint(v, out);
    if let Some(b) = v.hands.boxed {
        let edge = marks::border(kit, 1.0, kit.colors.ink);
        out.put(60.0, (b.left, b.top), boxed(kit, b, Vec::new()).with(edge));
    }
    chrome::score_column(v, out);
    chrome::phase_strip(v, out);
    if let Some(attacker) = v.duels.attacking.filter(|a| s.card(*a).is_some()) {
        chrome::attack_band(v, out, attacker);
    }
    if !carried {
        chrome::battle_chip(v, out);
    }
    if let Some(seat) = v.duels.lp_pad {
        chrome::lp_pad(v, out, seat);
    }
    dice::draw(v, out);
    if !carried {
        shortcut_window::draw(v, out);
    }
    spotlight::dim(v, out);
}

/// A box of a slot's size, what is in it in its middle.
pub(super) fn boxed(kit: &Kit, slot: Slot, inside: Vec<Node>) -> Node {
    Node::stack((Bias::CENTER, Bias::CENTER), inside)
        .outside(vec![Modifier::Width(kit.px(slot.width)), Modifier::Height(kit.px(slot.height))])
}

/// A word held over the table, `across` and `down` dp of room round it.
pub(super) fn tagged(kit: &Kit, words: &str, quiet: bool, across: f32, down: f32) -> Node {
    let (x, y) = (kit.px(across), kit.px(down));
    kit.label(words, quiet).outside(vec![over(kit), Modifier::Padding(x, y, x, y)])
}

/// How large this device's letters are where nobody asked for larger.
fn own_letters(v: &View<'_>) -> f32 {
    let form = v.app.builder.form;
    NeuePreferences::own_text_scale(form.touch(), form.phone())
}

/// The kit a pile's words are set with: larger letters no larger than keeps `word` whole in `room`, wide and high in dp, since a pile
/// cannot grow and its count would hide it (B1376); never under their own size.
fn on_pile(v: &View<'_>, word: &str, (wide, high): (f32, f32)) -> Kit {
    let own = own_letters(v);
    if v.kit.text_scale <= own {
        return v.kit.clone();
    }
    let whole =
        |kit: &Kit| kit.width_of(word, Role::Label) <= kit.px(wide) && kit.tall(Role::Label) <= high * kit.density;
    if whole(v.kit) {
        return v.kit.clone();
    }
    let (mut from, mut to) = (own, v.kit.text_scale);
    for _ in 0..5 {
        let half = f32::midpoint(from, to);
        if whole(&v.kit.clone().with_text(half)) { from = half } else { to = half }
    }
    v.kit.clone().with_text(from)
}

/// `PileLabels`: each pile's name over its frame when it is empty, and its count beneath it.
fn pile_labels(v: &View<'_>, out: &mut Layers<'_>) {
    for (spot, slot) in &v.layout().spots {
        let DuelSpot::Pile(seat, kind) = spot else { continue };
        let n = v.state().seat(*seat).map_or(0, |st| st.pile(*kind).len());
        if n > 0 {
            // Two figures whatever it holds, so that both ends of the table are counted in one size, over half the card at most.
            let kit = &on_pile(v, "00", (slot.width - 2.0 * COUNT_PAD, slot.height / 2.0));
            let words = n.to_string();
            // A pile too narrow for its figures and the room beside them, the other seat's on a phone lying down, gives up the room:
            // figures a hair too wide for theirs are not drawn at all.
            let spare = (kit.px(slot.width) - kit.width_of(&words, Role::Label)).max(0) / 2;
            let count = tagged(kit, &words, false, COUNT_PAD.min(spare as f32 / kit.density), 0.0);
            let count = Node::stack((Bias::END, Bias::END), vec![count]);
            let count = count.outside(vec![Modifier::Width(kit.px(slot.width)), Modifier::Height(kit.px(slot.height))]);
            out.put(3.0, (slot.left, slot.top), pile_told(v, count, *seat, *kind, n));
            continue;
        }
        let kit = &on_pile(v, "Extra", (slot.width, slot.height));
        let name = match kind {
            PileKind::Deck => "Deck",
            PileKind::Extra => "Extra",
            PileKind::Gy => "GY",
            PileKind::Banished if kit.width_of("Banished", Role::Label) <= kit.px(slot.width - 4.0) => "Banished",
            PileKind::Banished => "Ban",
            PileKind::Hand => "Hand",
        };
        let over = kit.width_of(name, Role::Label) - kit.px(slot.width);
        let label = kit.label(name, true);
        // Nor is a short name a hair too wide, where larger letters left the table less room.
        let hair = v.kit.text_scale > own_letters(v) && (1..=kit.px(2.0)).contains(&over);
        let label = if hair { label.outside(vec![Modifier::Unbounded]) } else { label };
        let empty = boxed(kit, *slot, vec![label]);
        out.put(0.0, (slot.left, slot.top), pile_told(v, empty, *seat, *kind, 0));
    }
}

/// `ZoneNumbers`: for a moment after a card is placed, the number each free zone answers to.
fn zone_numbers(v: &View<'_>, out: &mut Layers<'_>, placed: &super::duels::Placed) {
    let free = |kind: ZoneKind| v.state().free_zones(placed.seat, kind).unwrap_or_default();
    let mut zones = free(placed.kind);
    if placed.kind == ZoneKind::Monster {
        zones.extend(free(ZoneKind::Emz));
    }
    for z in zones {
        let Some(slot) = v.layout().zone(z) else { continue };
        let key = match z.kind {
            ZoneKind::Emz => if z.index == 0 { "6" } else { "7" }.to_string(),
            ZoneKind::Spell => format!("Shift {}", z.index + 1),
            _ => (z.index + 1).to_string(),
        };
        out.put(40.0, (slot.left, slot.top), boxed(v.kit, slot, vec![tagged(v.kit, &key, false, 6.0, 2.0)]));
    }
}

/// A monster's battle numbers, face-up in a Monster Zone.
fn stats(v: &View<'_>, inst: &CardInst) -> Option<Stats> {
    let zone = matches!(v.state().place_of(inst.uid), Some(Place::Zone(z))
        if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz));
    if !inst.face_up() || !zone {
        return None;
    }
    let number = |n: Option<i32>| n.map_or_else(|| "?".to_string(), |n| n.to_string());
    if inst.token && (inst.atk.is_some() || inst.def.is_some()) {
        return Some(Stats::new(number(inst.atk), Some(number(inst.def)), inst.defense()));
    }
    let card = v.card(inst)?;
    Some(Stats::new(card.atk?.to_string(), card.def.map(|d| d.to_string()), inst.defense()))
}

/// The reader's place for the `nth` thing told of the table, and for what stands on it.
pub(super) fn read(nth: usize) -> i32 {
    i32::try_from(nth).unwrap_or(i32::MAX / 4).saturating_mul(2)
}

/// Whose a place is, before its name: nothing for the table's own seat, and in a hand dealt alone.
fn whose(v: &View<'_>, seat: i32) -> &'static str {
    if v.state().solo || seat == v.duels.bottom { "" } else { "their " }
}

/// A zone in words, for who cannot see where it is.
fn zone_said(v: &View<'_>, z: Zone, seat: i32) -> String {
    let whose = whose(v, seat);
    match z.kind {
        ZoneKind::Monster => format!("{whose}Monster Zone {}", z.index + 1),
        ZoneKind::Spell => format!("{whose}Spell and Trap Zone {}", z.index + 1),
        ZoneKind::Field => format!("{whose}Field Zone"),
        ZoneKind::Emz => {
            let left = (z.index == 0) == (v.duels.bottom == 0);
            format!("{whose}Extra Monster Zone on the {}", if left { "left" } else { "right" })
        }
    }
}

/// A pile in words: its name, and how many are in it.
fn pile_said(v: &View<'_>, seat: i32, kind: PileKind, n: usize) -> String {
    let count = if n == 0 { "empty".to_string() } else { n.to_string() };
    let theirs = if whose(v, seat).is_empty() { "" } else { "Their " };
    format!("{theirs}{}, {count}", kind.label())
}

/// A pile's box as a screen reader has it, which knows it by its place and not by the card on top of it.
fn pile_told(v: &View<'_>, node: Node, seat: i32, kind: PileKind, n: usize) -> Node {
    let name = format!("{PILE}{seat}:{}", kind.label());
    let also = if kind == PileKind::Deck { "Draw" } else { "Open" };
    let is = Is::a(What::Item).called(pile_said(v, seat, kind, n)).hands(&name, also);
    // After the cards of the zones and the hands.
    let at = i32::MAX / 2 + seat;
    node.outside(vec![Modifier::Read(at), Modifier::Is(Box::new(is)), Modifier::Named(name)])
}

/// A card as a screen reader has it: what it is to the table's eyes, where it lies, and what a press and a right-click do.
fn told(v: &View<'_>, f: &CardFrame, inst: &CardInst, selected: bool) -> Is {
    let s = v.state();
    let place = s.place_of(inst.uid);
    if matches!(place, Some(Place::Pile(p)) if p.kind != PileKind::Hand && !f.in_strip) {
        // The top of a pile is the pile.
        return Is::a(What::Words).called("");
    }
    let mut words = vec![match f.look {
        CardLook::Back => "A hidden card".to_string(),
        _ => verbs::name_of(&v.pool(), inst),
    }];
    words.extend((f.look == CardLook::Set).then(|| "Set".to_string()));
    let whose = match place {
        Some(Place::Zone(_)) => whose(v, inst.controller),
        Some(Place::Pile(p)) => whose(v, p.seat),
        _ => "",
    };
    match place {
        Some(Place::Zone(z)) => {
            if f.look != CardLook::Set && !inst.face_up() {
                words.push("face-down".into());
            }
            words.extend(inst.defense().then(|| "in Defense Position".to_string()));
            words.push(zone_said(v, z, inst.controller));
        }
        Some(Place::Pile(p)) => {
            // Where it is among those shown: another's hidden hand is in no order of its own.
            let same = |own: &&CardFrame| {
                own.in_strip == f.in_strip
                    && matches!(s.place_of(own.uid), Some(Place::Pile(at)) if at.seat == p.seat && at.kind == p.kind)
            };
            let row: Vec<&CardFrame> = v.scene.frames.iter().filter(same).collect();
            let at = row.iter().position(|own| own.uid == f.uid).map_or(0, |at| at + 1);
            let of = if p.kind == PileKind::Hand { "hand" } else { p.kind.label() };
            words.push(format!("in {}{of}, {at} of {}", if whose.is_empty() { "" } else { whose }, row.len()));
        }
        Some(Place::Under(host)) => {
            let host = s.card(host.host).map(|host| v.name(host)).unwrap_or_default();
            words.push(format!("under {host}"));
        }
        _ => {}
    }
    let stats = stats(v, inst).filter(|_| f.look == CardLook::Face);
    words.extend(stats.map(|st| st.said()));
    let also = caption(v.app, v.duels, v.scene, f).unwrap_or_else(|| "Open".into());
    Is::a(What::Item).called(words.join(", ")).on(selected).hands(format!("{CARD}{}", f.uid), &also)
}

/// How wide a monster's plate is, in dp, on a card `w` wide lying at `rotation`: the box it fills as it lies, inside its frame.
fn plate_width(w: f32, rotation: f32) -> f32 {
    (if rotation % 180.0 == 0.0 { w } else { w * CARD_RATIO }) - w * FRAME_INSET * 2.0
}

/// A row of Monster Zones: its cards, and the numbers and the plate's width of each.
type Row = (Vec<i32>, Vec<(Stats, f32)>);

/// The numbers on every monster's plate, by its card, each row of Monster Zones (a seat's, and the Extra Monster Zones) in one
/// size. A card drawn as its back has none.
fn plates(v: &View<'_>) -> BTreeMap<i32, Stats> {
    let s = v.state();
    let mut rows: BTreeMap<i32, Row> = BTreeMap::new();
    for f in v.scene.frames.iter().filter(|f| f.look != CardLook::Back) {
        let Some(numbers) = s.card(f.uid).and_then(|inst| stats(v, inst)) else { continue };
        let Some(Place::Zone(z)) = s.place_of(f.uid) else { continue };
        let (uids, row) = rows.entry(if z.kind == ZoneKind::Emz { -1 } else { z.seat }).or_default();
        uids.push(f.uid);
        row.push((numbers, plate_width(f.w, f.rotation)));
    }
    let sized = |(uids, mut row): Row| {
        marks::plate_row(v.kit, &mut row);
        uids.into_iter().zip(row.into_iter().map(|(numbers, _)| numbers))
    };
    rows.into_values().flat_map(sized).collect()
}

/// Every card, as it lies.
fn cards(v: &View<'_>, out: &mut Layers<'_>) {
    let s = v.state();
    let plates = plates(v);
    for (nth, f) in v.scene.frames.iter().enumerate() {
        let Some(inst) = s.card(f.uid) else { continue };
        let at = v.drawn(f);
        let carry = v.hands.carry.as_ref().filter(|c| c.uid == f.uid);
        let over_deck = carry.is_some_and(super::hands::Carry::over_deck);
        let link = s.chain.iter().rposition(|link| link.uid == Some(f.uid));
        let drawn = v.glides.borrow_mut().aim(&at, carry.is_some(), over_deck, link);
        if !at.shown {
            continue;
        }
        let about = carry.filter(|_| over_deck).map_or((0.5, 0.5), |c| {
            let l = v.layout();
            ((c.grab.0 / l.card).clamp(0.0, 1.0), (c.grab.1 / l.card_height).clamp(0.0, 1.0))
        });
        let node = card(v, &at, (inst, plates.get(&f.uid)), drawn, about).outside(vec![Modifier::Read(read(nth))]);
        out.put(at.z, (drawn.x, drawn.y), node);
    }
}

/// `TableCard`: one card, its picture, its back or its name, its numbers and its marks, turned as it lies.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn card(v: &View<'_>, f: &CardFrame, (inst, stats): (&CardInst, Option<&Stats>), at: Drawn, about: (f32, f32)) -> Node {
    let (kit, d) = (v.kit, v.duels);
    let (w, h) = (kit.px(at.w), kit.px(at.w * CARD_RATIO));
    let held = Some(f.uid);
    let selected = d.selection.contains(&f.uid) || [d.attaching, d.attacking, d.picked, d.link_target].contains(&held);
    let known = v.card(inst).filter(|_| f.look != CardLook::Back);
    let mut on: Vec<((i32, i32), Node)> = Vec::new();
    let back = |draw| Node::space().with(Modifier::Width(w)).with(Modifier::Height(h)).with(Modifier::Draw(draw));
    match (f.look, known) {
        (CardLook::Back, _) => on.push(((0, 0), back(faces::back(&v.app.faces, f.uid)))),
        (_, Some(card)) => {
            // A set card's own face shows through its back, and shines through nothing.
            let corner = v.app.builder.plainly(card);
            let shown = Shown { selected, shines: f.look != CardLook::Set, corner, ..Shown::default() };
            let mut face = faces::face(kit, &v.app.faces, faces::Slot::Table(f.uid), card, w, h, shown);
            // A card of the table is one box, read where it is drawn: only the builder's has another round it.
            if let Some(round) =
                face.modifiers.iter().position(|m| matches!(m, Modifier::Describes(_))).filter(|_| selected)
            {
                face.modifiers.remove(round);
            }
            on.push(((0, 0), face));
        }
        (_, None) => {
            let face = marks::token_face(kit, &v.name(inst), inst.token, at.w);
            on.push(((0, 0), face.outside(vec![Modifier::Width(w), Modifier::Height(h)])));
        }
    }
    if f.look == CardLook::Set {
        on.push(((0, 0), back(crate::card_back::back(SET_BACK))));
        on.push(((0, 0), marks::set_tag(kit)));
    }
    if selected && known.is_none() {
        let line = Node::space().with(Modifier::Width(w)).with(Modifier::Height(h)).with(faces::lined(kit));
        on.push(((0, 0), line));
    }
    // A card too small for a plate has its numbers read where it is drawn all the same.
    if let Some(stats) = stats.filter(|_| f.look != CardLook::Back && at.w < PLATE_LEAST) {
        let read = Node::space().with(Modifier::Width(w)).with(Modifier::Height(h));
        on.push(((0, 0), read.with(Modifier::Describes(stats.said()))));
    }
    let stats = stats.filter(|_| f.look != CardLook::Back && at.w >= PLATE_LEAST);
    if let Some(stats) = stats {
        on.push(((0, 0), plate_on(kit, stats, at, f.rotation, (w, h))));
    }
    let counters: i32 = inst.counters.0.iter().map(|(_, n)| n).sum();
    if counters > 0 {
        let mark = faces::count_mark(kit, &counters.to_string(), true);
        let wide = measure(&mark, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
        on.push(((w - wide + kit.px(2.0), kit.px(-2.0)), mark));
    }
    if !inst.under.is_empty() {
        let mark = faces::count_mark(kit, &inst.under.len().to_string(), false);
        let high = measure(&mark, Constraints::up_to(INFINITY, INFINITY)).bounds.height;
        let top = if stats.is_some() { 0 } else { h - high };
        on.push(((kit.px(-2.0), top + kit.px(2.0)), mark));
    }
    let (places, nodes) = on.into_iter().unzip();
    let mut chain = vec![Modifier::Width(w), Modifier::Height(h)];
    let scale = (1.0 + at.raised) * (1.0 - (1.0 - OVER_DECK) * at.small);
    if at.turned != 0.0 || (scale - 1.0).abs() > f32::EPSILON {
        chain.push(Modifier::Turned(Turned { degrees: at.turned, scale, about }));
    }
    if at.small > 0.0 {
        chain.push(Modifier::Alpha(1.0 - (1.0 - OVER_DECK) * at.small));
    }
    chain.push(Modifier::Is(Box::new(told(v, f, inst, selected))));
    chain.push(Modifier::Named(format!("{CARD}{}", f.uid)));
    Node::place(places, nodes).outside(chain)
}

/// `PlateOn`: a monster's numbers the right way up at its foot, however the card is turned; at its head when it stands on its
/// head, so they are nearest whoever it faces.
fn plate_on(kit: &Kit, stats: &Stats, at: Drawn, rotation: f32, (w, h): (i32, i32)) -> Node {
    let (wide, high) = (at.w, at.w * CARD_RATIO);
    let across = rotation % 180.0 != 0.0;
    let headlong = (135.0..=225.0).contains(&rotation.rem_euclid(360.0));
    let (box_w, box_h) = if across { (high, wide) } else { (wide, high) };
    let inset = wide * FRAME_INSET;
    let plate = marks::plate(kit, stats);
    let (side, end) = (kit.px(inset), kit.px(inset * 1.15));
    let (align, room) = if headlong && !across {
        (Bias::START, Modifier::Padding(side, end, side, 0))
    } else {
        (Bias::END, Modifier::Padding(side, 0, side, end))
    };
    let (bw, bh) = (kit.px(box_w), kit.px(box_h));
    let inner = Node::stack((Bias::CENTER, align), vec![plate.outside(vec![room])])
        .outside(vec![Modifier::Width(bw), Modifier::Height(bh)]);
    // Compose rounds half of the room left up, and what is too big for its box is cut short of its middle.
    let middle = |outer: i32, inner: i32| if outer < inner { (outer - inner) / 2 } else { (outer - inner + 1) / 2 };
    let mut chain = vec![Modifier::Width(w), Modifier::Height(h)];
    if at.turned != 0.0 {
        chain.push(Modifier::Turned(Turned::by(-at.turned)));
    }
    Node::place(vec![(middle(w, bw), middle(h, bh))], vec![inner]).outside(chain)
}

/// What a right-click does to a card, or a click while an attack waits, for the pointer's caption (`CardWords.caption`).
pub(super) fn caption(app: &App, duels: &Duels, scene: &Scene, f: &CardFrame) -> Option<String> {
    let (s, uid) = (&scene.state, f.uid);
    let pool = duels.pool(app);
    let place = s.place_of(uid);
    if let Some(attacker) = duels.attacking.filter(|a| *a != uid && !f.in_strip) {
        let spot = match place {
            Some(Place::Zone(z)) => Some(DropSpot::Zone(z)),
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => Some(DropSpot::Hand(p.seat, 0)),
            _ => None,
        };
        let intent = drop::intent(s, attacker, spot, &pool, Held::default()).ok()?;
        return super::hands::attack_of(&intent).map(|_| intent.label.clone());
    }
    let (in_hand, in_deck) = match place {
        Some(Place::Pile(p)) => (p.kind == PileKind::Hand, p.kind == PileKind::Deck),
        _ => (false, false),
    };
    if f.in_strip || in_hand || matches!(place, Some(Place::Zone(_))) {
        let seat = duels.seat_for(uid);
        let plays = if f.in_strip {
            DuelSeats::strip_plays(s, seat, duels.bottom, scene.both)
        } else {
            s.solo || seat == duels.bottom
        };
        let verb = if plays { duels.default_verb(app, uid, seat) } else { DuelVerb::Target };
        return Some(verb.label().to_string());
    }
    Some(if in_deck { "Draw" } else { "Open" }.to_string())
}

/// The target arrows, and the last attack's until its battle is applied.
fn arrows(v: &View<'_>) -> Vec<Shaft> {
    let (s, l, px) = (v.state(), v.layout(), v.kit.density);
    let at = |slot: Slot| (slot.center_x() * px, slot.center_y() * px);
    let centre = |uid: i32| v.shown(uid).map(|f| (f.center_x() * px, f.center_y() * px));
    let mut out = Vec::new();
    for a in s.arrows.iter() {
        let from = a.from.and_then(centre).unwrap_or_else(|| at(l.score_of(a.seat).unwrap_or(l.turn)));
        for to in a.to.iter().filter_map(|t| centre(*t)) {
            out.push(Shaft { from, to, under: 5.0, line: 2.0, head: 12.0, half: 0.45 });
        }
    }
    // Until its battle is applied (B1077).
    if let Some(attack) = v.duels.attack_shown() {
        let to = match attack.target {
            Some(t) => centre(t).filter(|_| matches!(s.place_of(t), Some(Place::Zone(_)))),
            None => l.score_of(1 - attack.seat).or_else(|| l.pile(1 - attack.seat, PileKind::Hand)).map(at),
        };
        if let (Some(from), Some(to)) = (centre(attack.attacker), to) {
            out.push(Shaft { from, to, under: 9.0, line: 4.0, head: 20.0, half: 0.5 });
        }
    }
    out
}

/// `Pings`: for three seconds, a frame round what was pointed at and the word, in ink.
fn pings(v: &View<'_>, out: &mut Layers<'_>) {
    let kit = v.kit;
    for (p, _) in v.duels.pings() {
        let card = p.uid.and_then(|u| v.shown(u)).map(|f| Slot { left: f.x, top: f.y, width: f.w, height: f.h });
        let pile = match &p.place {
            Some(Place::Pile(at)) => v.layout().pile(at.seat, at.kind),
            _ => None,
        };
        let Some(slot) = card.or(pile) else { continue };
        let round = slot.inflated(5.0);
        let edge = marks::border(kit, 3.0, kit.colors.ink);
        out.put(80.0, (round.left, round.top), boxed(kit, round, Vec::new()).with(edge));
        let word = match p.kind.as_str() {
            PING_OK => "OK?",
            PING_NO => "No",
            PING_WAIT => "Wait",
            _ => "Look",
        };
        // On the foot of a card there is no room under, as in the near hand (B124).
        let word = tagged(kit, word, false, 6.0, 2.0);
        let high = measure(&word, Constraints::up_to(INFINITY, INFINITY)).bounds.height as f32 / kit.density;
        let top = (slot.bottom() + 6.0).min(v.layout().height - high);
        out.put(81.0, (slot.left, top), word);
    }
}

/// `DropHint`: under a carried card, the spot it will land in, framed, and what it will do there in words.
fn drop_hint(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, l) = (v.kit, v.layout());
    let Some(c) = v.hands.carry.as_ref().filter(|c| !c.intent.none()) else { return };
    let slot = match c.spot {
        Some(DropSpot::Zone(z)) => l.zone(z),
        Some(DropSpot::Pile(seat, kind, _)) => l.pile(seat, kind),
        Some(DropSpot::Hand(seat, _)) => l.pile(seat, PileKind::Hand),
        Some(DropSpot::Chain) => l.get(DuelSpot::Chain),
        Some(DropSpot::Score(seat)) => l.score_of(seat),
        None => None,
    };
    let Some(slot) = slot else { return };
    let round = slot.inflated(3.0);
    let strong = marks::border(kit, 2.0, kit.colors.ink);
    out.put(90.0, (round.left, round.top), boxed(kit, round, Vec::new()).with(strong.clone()));
    if let Some(DropSpot::Pile(_, _, Some(part))) = c.spot {
        let third = slot.height / 3.0;
        for (i, p) in [DeckPart::Top, DeckPart::Shuffle, DeckPart::Bottom].into_iter().enumerate() {
            let on = p == part;
            let at = Slot { top: slot.top + third * i as f32, height: third, ..slot };
            let edge = if on { strong.clone() } else { marks::border(kit, 1.0, kit.colors.quiet) };
            let word = match p {
                DeckPart::Top => "Top",
                DeckPart::Shuffle => "Shuffle",
                DeckPart::Bottom => "Bottom",
            };
            out.put(90.0, (at.left, at.top), boxed(kit, at, vec![tagged(kit, word, !on, 4.0, 0.0)]).with(edge));
        }
    }
    // Where they can be read whole, clear of the card and the hand that carry them there (B1076).
    let words = tagged(kit, &c.intent.label, false, 6.0, 2.0);
    let room = Constraints::up_to(kit.px(l.width), kit.px(l.height));
    let size = measure(&words, room).bounds;
    let size = (size.width as f32 / kit.density, size.height as f32 / kit.density);
    let card = Slot { left: c.x - c.grab.0, top: c.y - c.grab.1, width: l.card, height: l.card_height };
    let at = l.drop_words(&slot, size, (!c.over_deck()).then_some(card), (c.x, c.y));
    out.put(91.0, (at.left, at.top), words);
}

/// `FocusRing`: where the arrows stand: a mark at the card's corner and its tag above it: the coordinate, the card's name when
/// the table's eyes may see it, and what Enter will do there while something waits.
fn focus_ring(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, d) = (v.kit, v.state(), v.duels);
    let Some(focus) = d.focus().filter(|_| d.by_keys()) else { return };
    let Some(at) = v.scene.box_of(d, focus) else { return };
    let uid = v.scene.uid_at(d, focus).ok().flatten();
    let what = uid.and_then(|u| s.card(u)).map(|inst| {
        if v.reads(inst.uid) {
            return v.name_of(inst);
        }
        match s.place_of(inst.uid) {
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => "in hand",
            Some(Place::Zone(_)) => "set",
            _ => "face-down",
        }
        .to_string()
    });
    let count = match focus {
        FocusSlot::Pile(seat, kind) => s.seat(seat).ok().map(|st| st.pile(kind).len().to_string()),
        _ => None,
    };
    let waiting = d.picked.or(d.attacking).filter(|w| s.card(*w).is_some() && Some(*w) != uid);
    let does = waiting.and_then(|w| {
        let spot = super::wiring::spot_of(d, focus, w);
        let shown = (d.picked == Some(w) && d.picked_shown) || d.shows(v.app, w);
        let held = Held { unseen: !shown, ..Held::default() };
        let intent = drop::intent(&v.scene.state, w, Some(spot), &v.pool(), held).ok()?;
        Some(if intent.none() { "nothing to do here".into() } else { format!("Enter: {}", intent.label) })
    });
    let link = match focus {
        FocusSlot::Link(i) if d.chain_menu.is_none() => {
            let negated = usize::try_from(i).ok().and_then(|i| s.chain.get(i)).is_some_and(|link| link.negated);
            Some(if negated { "negated \u{b7} Enter" } else { "Enter: resolve, negate, target" }.to_string())
        }
        _ => None,
    };
    let told_at = does.clone();
    let parts = [Some(duel_focus::label(focus, d.bottom)), count, what, does.or(link)];
    let text = parts.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
    let mark = (at.left - triangle_cursor::FOCUS_GAP - triangle_cursor::FOCUS_W).max(0.0);
    out.put(FOCUS_Z, (mark, at.top + 2.0), cursor::focus_mark_on_card(kit));
    let above = at.top - 4.0 - TAG_H;
    let top = if above >= 0.0 { above } else { at.bottom() + 4.0 };
    // What is there tells of itself; a place with nothing on it is told by the ring.
    let is = match focus {
        FocusSlot::Zone(z) if uid.is_none() => {
            Is::a(What::Item).called(format!("{}, empty", zone_said(v, z, z.seat))).hands(FOCUS, "")
        }
        _ => Is::a(What::Words).called(told_at.unwrap_or_default()),
    };
    let tag =
        tagged(kit, &text, false, 6.0, 2.0).outside(vec![Modifier::Is(Box::new(is)), Modifier::Named(FOCUS.into())]);
    out.put(FOCUS_Z + 1.0, (at.left.max(0.0), top), tag);
}

/// `Coordinates`: every place's coordinate at its top left corner, faint, as a chessboard's edge.
fn coordinates(v: &View<'_>, out: &mut Layers<'_>) {
    let (s, d) = (v.state(), v.duels);
    let shape = d.focus_shape();
    let cells = duel_focus::cells(s, d.bottom, &shape).unwrap_or_default();
    let mut slots: Vec<FocusSlot> = cells.iter().map(|c| c.slot).filter(|c| !matches!(c, FocusSlot::Link(_))).collect();
    if let Some((seat, kind)) = d.strip {
        let n = s.seat(seat).map_or(0, |st| st.pile(kind).len());
        slots.extend((0..i32::try_from(n).unwrap_or(0)).map(|i| FocusSlot::PileCard(seat, kind, i)));
    }
    for slot in slots {
        let at = match slot {
            FocusSlot::Zone(z) => v.layout().zone(z),
            FocusSlot::Pile(seat, kind) => v.layout().pile(seat, kind),
            _ => {
                let uid = v.scene.uid_at(d, slot).ok().flatten();
                uid.and_then(|u| v.shown(u)).map(|f| seen_box(&f))
            }
        };
        let Some(at) = at else { continue };
        let z = if matches!(slot, FocusSlot::PileCard(..)) { Z_STRIP + 1.0 } else { COORDS_Z };
        let word = duel_focus::label(slot, d.bottom);
        out.put(z, (at.left + 2.0, at.top + 2.0), tagged(v.kit, &word, true, 2.0, 0.0));
    }
}

/// Words cut to a line, in Text, as the table's rails write them.
pub(super) fn line_of(kit: &Kit, words: &str, medium: bool, quiet: bool, lines: usize) -> Node {
    let role = if medium { Role::TextMedium } else { Role::Text };
    let tone = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(words, role, tone, Some(lines), TextAlign::Left)
}
