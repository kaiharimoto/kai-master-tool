//! Several cards, one move, and the chain by keys (`DuelPicks.kt`): the selection's badges and its bar, the ordering strip,
//! a link's menu and what a link's card targets.

use neue_core::duel::action::DuelAction;
use neue_core::duel::selection;
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::layout::duel_layout::{CARD_RATIO, DuelSpot};
use neue_core::layout::slot::Slot;
use neue_kit::kit::Role;
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::chrome::{band, chip, key_of, over, verb_key, verb_words};
use super::duels::Duels;
use super::marks;
use super::rails::keys;
use super::scene::seen_box;
use super::table::{Layers, View};
use crate::faces::{self, Shown};
use crate::shell::App;

/// Over the open pile, the arrows and the score column; under a carried card.
const PICKS_Z: f32 = 86.0;
/// Between two cards of the ordering strip, and round them, dp.
pub(super) const ORDER_GAP: f32 = 10.0;

/// A card of the ordering strip, by its place, and what is pressed in the bars.
pub(super) const ORDER_CARD: &str = "duel:order:card:";
const ORDER: &str = "duel:order:";
const OUT: &str = "duel:sel:out:";
const DOES: &str = "duel:sel:verb:";
const CLEAR: &str = "duel:sel:clear";
const LINK: &str = "duel:link:";
const AIM_CANCEL: &str = "duel:target:cancel";

const KEYS: &str = "\u{2191} \u{2193} choose \u{b7} Enter \u{b7} Esc";

/// `selectionVerbs`: what every selected card can do together, for the selection's bar and its keys.
pub(super) fn selection_verbs(app: &App, duels: &Duels) -> Vec<DuelVerb> {
    let Some(s) = duels.state() else { return Vec::new() };
    let uids: Vec<i32> = duels.selection.iter().copied().filter(|u| s.card(*u).is_some()).collect();
    selection::verbs(s, &uids, &duels.pool(app), &|u| duels.seat_for(u), &|_| true, &|u| duels.sees(app, u))
}

/// `SelectionBadges`: each selected card's place in the selection, on the card as it lies.
pub(super) fn badges(v: &View<'_>, out: &mut Layers<'_>) {
    let picked = v.duels.ordering.as_ref().map_or(&v.duels.selection, |o| &o.order);
    if picked.len() < 2 {
        return;
    }
    for (i, uid) in picked.iter().enumerate() {
        let Some(f) = v.shown(*uid) else { continue };
        let at = seen_box(&f);
        let mark = faces::count_mark(v.kit, &format!("{}/{}", i + 1, picked.len()), true);
        out.put(f.z + 0.5, (at.left + 3.0, at.top + 3.0), mark);
    }
}

/// How much of a box another covers.
fn covered(a: Slot, b: Slot) -> f32 {
    let w = a.right().min(b.right()) - a.left.max(b.left);
    let h = a.bottom().min(b.bottom()) - a.top.max(b.top);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

/// `SelectionBar`: with two cards or more selected, a band over the near hand lists them in the order picked, each by name
/// when the table's eyes see it, and every verb they all take.
pub(super) fn bar(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let uids: Vec<i32> = v.duels.selection.iter().copied().filter(|u| s.card(*u).is_some()).collect();
    if uids.len() < 2 || v.duels.ordering.is_some() {
        return;
    }
    let verbs = selection_verbs(v.app, v.duels);
    let cursor = v.duels.sel_cursor.map(|c| c.min(verbs.len().saturating_sub(1)));
    let hand = l.pile(l.bottom, PileKind::Hand).unwrap_or(l.field);
    let (pad, line) = (kit.px(8.0), kit.px(24.0));
    let inset = Modifier::Padding(pad, 0, pad, 0);
    let count = kit.label(&format!("{} selected", uids.len()), false);
    let mut cards = vec![
        Node::stack((Bias::START, Bias::CENTER), vec![count])
            .outside(vec![inset.clone(), Modifier::HeightIn(line, INFINITY)]),
    ];
    for (i, uid) in uids.iter().enumerate() {
        let label = v.label(*uid);
        let mut said = vec![
            kit.label(&(i + 1).to_string(), true),
            kit.nu_text(&label.name, Role::Text, kit.colors.ink, Some(1), TextAlign::Left),
        ];
        said.extend(label.coord.iter().map(|at| kit.label(at, true)));
        cards.push(Node::row(kit.px(4.0), Bias::CENTER, said).outside(vec![
            Modifier::HeightIn(line, INFINITY),
            Modifier::Press(Press::new(format!("{OUT}{i}")).caption("Take it out")),
            inset.clone(),
        ]));
    }
    let mut does = Vec::new();
    if verbs.is_empty() {
        let none = "Nothing they can all do together: take one out, or act on each.";
        does.push(kit.words(none, false, true).outside(vec![inset.clone()]));
    }
    for (i, verb) in verbs.iter().enumerate() {
        let words = match verb {
            DuelVerb::DeckTop => "Top of Deck, in order\u{2026}".to_string(),
            DuelVerb::DeckBottom => "Bottom of Deck, in order\u{2026}".into(),
            DuelVerb::Target => "Target each".into(),
            _ => verb_words(*verb, s, true),
        };
        let key = verb_key(*verb);
        does.push(chip(kit, format!("{DOES}{i}"), &words, key.as_deref(), cursor == Some(i), false));
    }
    does.push(chip(kit, CLEAR.into(), "Clear", Some("Esc"), false, false));
    let mut rows = vec![Node::flow(0, Along::Start, 0, cards), Node::flow(0, Along::Start, 0, does)];
    if cursor.is_some() {
        rows.extend(keys(kit, KEYS).map(|does| does.outside(vec![inset])));
    }
    let down = kit.px(4.0);
    let bar = Node::column(0, Bias::START, rows).outside(vec![
        Modifier::Width(kit.px(l.field.width)),
        over(kit),
        Modifier::Named("duel:sel".into()),
        Modifier::Padding(0, down, 0, down),
    ]);
    let px = kit.density;
    let height = measure(&bar, Constraints::up_to(INFINITY, INFINITY)).bounds.height as f32 / px;
    // Its foot on the near hand's top edge, or its head at the field's top: whichever covers less of what is picked and of
    // an open pile.
    let (low, high) = ((hand.top - height - 4.0).max(0.0), l.field.top + 4.0);
    let covers = |top: f32| {
        let held = Slot { left: l.field.left, top, width: l.field.width, height };
        let strip = v.scene.ground.map_or(0.0, |g| covered(g, held));
        let picked: f64 =
            v.duels.selection.iter().filter_map(|u| v.shown(*u)).map(|f| f64::from(covered(seen_box(&f), held))).sum();
        strip * 4.0 + picked as f32
    };
    let top = if covers(high) < covers(low) { high } else { low };
    out.put_px(PICKS_Z, (kotlin_round(l.field.left * px), kotlin_round(top * px)), bar);
}

/// How wide a card of the ordering strip is.
pub(super) fn order_card(l: &neue_core::layout::duel_layout::DuelLayout, n: usize) -> f32 {
    let n = n as f32;
    ((l.field.width - ORDER_GAP * 2.0 - ORDER_GAP * (n - 1.0)) / n).min(l.card * 0.85).max(28.0)
}

/// `OrderingStrip`: several cards going onto a Deck, laid in a row as they will stand in it, top first, each with its
/// number.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn ordering(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let Some(o) = &v.duels.ordering else { return };
    let order: Vec<i32> = o.order.iter().copied().filter(|u| s.card(*u).is_some()).collect();
    let n = order.len();
    if n == 0 {
        return;
    }
    let card_w = order_card(l, n);
    let width = (card_w * n as f32 + ORDER_GAP * (n as f32 - 1.0) + ORDER_GAP * 2.0).max(l.field.width.min(600.0));
    let left = l.field.left + (l.field.width - width) / 2.0;
    let key = |a: DeskAction| key_of(a);
    let head = Node::row(
        0,
        Bias::CENTER,
        vec![
            kit.label(selection::order_head(o.bottom), false).weighted(1.0, true),
            chip(kit, format!("{ORDER}top"), "Top", key(DeskAction::DuelDeckTop).as_deref(), !o.bottom, false),
            chip(kit, format!("{ORDER}bottom"), "Bottom", key(DeskAction::DuelDeckBottom).as_deref(), o.bottom, false),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, Modifier::HeightIn(kit.px(26.0), INFINITY)]);
    let reads = if o.bottom {
        format!("1 stands highest, {n} is the Deck's bottom card")
    } else {
        format!("1 is the Deck's new top card, {n} the lowest of them")
    };
    let earlier = key(DeskAction::DuelOrderEarlier).unwrap_or_else(|| "Alt \u{2190}".into());
    let later = key(DeskAction::DuelOrderLater).unwrap_or_else(|| "Alt \u{2192}".into());
    let hint = format!("{reads} \u{b7} \u{2190} \u{2192} choose \u{b7} {earlier} {later} move \u{b7} drag");
    let hint = kit.nu_text(&hint, Role::Label, kit.colors.quiet, Some(2), TextAlign::Left);
    let (w, h) = (kit.px(card_w), kit.px(card_w * CARD_RATIO));
    let mut laid = Vec::new();
    for (i, uid) in order.iter().enumerate() {
        let Some(inst) = s.card(*uid) else { continue };
        let sees = v.sees(*uid);
        let there = i == o.cursor;
        let inward = if there { kit.px(3.0) } else { 0 };
        let padded = Modifier::Padding(inward, inward, inward, inward);
        let face = match v.card(inst).filter(|_| sees) {
            Some(card) => {
                let slot = faces::Slot::Table(-100 - i32::try_from(i).unwrap_or(0));
                let shown = Shown { corner: v.app.builder.plainly(card), ..Shown::default() };
                faces::face(kit, &v.app.faces, slot, card, w - 2 * inward, h - 2 * inward, shown).outside(vec![padded])
            }
            None if sees => marks::token_face(kit, &v.name(inst), true, card_w),
            None => Node::space().outside(vec![
                padded,
                Modifier::Draw(faces::back(&v.app.faces, *uid)),
                Modifier::FillMaxSize,
            ]),
        };
        let mut boxed =
            Node::stack((Bias::START, Bias::START), vec![face, faces::count_mark(kit, &(i + 1).to_string(), true)])
                .outside(vec![Modifier::Width(w), Modifier::Height(h)]);
        if there {
            boxed = boxed.outside(vec![faces::lined(kit)]);
        }
        let said = kit.label(&v.label(*uid).name, !there);
        let mut one = Node::column(kit.px(3.0), Bias::CENTER, vec![boxed, said])
            .outside(vec![Modifier::Width(w), Modifier::Named(format!("{ORDER_CARD}{i}"))]);
        if let Some((at, by)) = v.hands.sliding().filter(|(at, _)| *at == i) {
            debug_assert_eq!(at, i);
            one = Node::place(vec![(kotlin_round(by * kit.density), 0)], vec![one]).outside(vec![Modifier::Width(w)]);
        }
        laid.push(one);
    }
    let cards = Node::row_along(kit.px(ORDER_GAP), Along::At(Bias::CENTER), Bias::START, laid)
        .outside(vec![Modifier::FillMaxWidth]);
    let put = if o.bottom { "Put them on the bottom" } else { "Put them on top" };
    let foot = Node::flow(
        kit.px(6.0),
        Along::Start,
        kit.px(4.0),
        vec![
            chip(kit, format!("{ORDER}put"), put, Some("Enter"), true, false),
            chip(kit, format!("{ORDER}random"), "Random order", key(DeskAction::DuelReveal).as_deref(), false, false),
            chip(
                kit,
                format!("{ORDER}shuffle"),
                "Shuffle in",
                key(DeskAction::DuelDeckShuffle).as_deref(),
                false,
                false,
            ),
            chip(kit, format!("{ORDER}cancel"), "Cancel", Some("Esc"), false, false),
        ],
    );
    let pad = kit.px(ORDER_GAP);
    let strip = Node::column(kit.px(4.0), Bias::START, vec![head, hint, cards, foot]).outside(vec![
        Modifier::Width(kit.px(width)),
        over(kit),
        Modifier::Named("duel:order".into()),
        Modifier::Padding(pad, pad, pad, pad),
    ]);
    let px = kit.density;
    let height = measure(&strip, Constraints::up_to(INFINITY, INFINITY)).bounds.height as f32;
    // In the middle of the field, over it, as an open pile lies.
    let top = (l.field.top + (l.field.height - height / px) / 2.0).max(0.0);
    out.put_px(PICKS_Z, (kotlin_round(left * px), kotlin_round(top * px)), strip);
}

/// `LinkItem`: what Enter offers on a link in the chain's well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LinkItem {
    Resolve,
    /// The newest link's own written effect, its choices asked in the Shortcut window.
    ResolveWritten,
    ResolveAll,
    Negate,
    Target,
    Read,
    /// A finger's hold on the well only: the mouse's right-click, which a finger has not.
    Clear,
}

impl LinkItem {
    fn label(self) -> &'static str {
        match self {
            LinkItem::Resolve => "Resolve",
            LinkItem::ResolveWritten => "Resolve as written",
            LinkItem::ResolveAll => "Resolve the whole chain",
            LinkItem::Negate => "Negate",
            LinkItem::Target => "Target with it",
            LinkItem::Read => "Read it",
            LinkItem::Clear => "Clear the chain",
        }
    }

    fn key(self) -> Option<String> {
        match self {
            LinkItem::Resolve => key_of(DeskAction::DuelResolve),
            LinkItem::ResolveAll => key_of(DeskAction::DuelResolveAll),
            _ => None,
        }
    }
}

/// The items of the link whose menu is open.
pub(super) fn open_items(d: &Duels) -> Option<(usize, Vec<LinkItem>)> {
    let (i, s) = (d.chain_menu?, d.state()?);
    let link = i32::try_from(i + 1).ok()?;
    let written = i + 1 == s.chain.len() && d.shortcuts().is_some_and(|sc| sc.written(s, link));
    Some((i, link_items(s, i, written, d.chain_menu_by_hold)))
}

/// `linkItems`: only the newest link resolves, and as written where a Shortcut made it; a negated link is not negated twice;
/// `clear` for a finger's hold.
fn link_items(s: &DuelState, i: usize, written: bool, clear: bool) -> Vec<LinkItem> {
    let Some(link) = s.chain.get(i) else { return Vec::new() };
    let mut items = Vec::new();
    if i + 1 == s.chain.len() {
        items.push(LinkItem::Resolve);
        if written {
            items.push(LinkItem::ResolveWritten);
        }
        if s.chain.len() > 1 {
            items.push(LinkItem::ResolveAll);
        }
    }
    if !link.negated {
        items.push(LinkItem::Negate);
    }
    if link.uid.is_some_and(|u| s.card(u).is_some()) {
        items.push(LinkItem::Target);
        items.push(LinkItem::Read);
    }
    if clear {
        items.push(LinkItem::Clear);
    }
    items
}

/// `runLinkItem`: a link's item done; the menu goes.
pub(super) fn run_link_item(app: &App, duels: &mut Duels, i: usize, item: LinkItem) {
    let uid = duels.state().and_then(|s| s.chain.get(i)).and_then(|link| link.uid);
    duels.chain_menu = None;
    match item {
        LinkItem::Resolve => {
            duels.resolve_chain(app, false);
        }
        LinkItem::ResolveWritten => {
            duels.resolve_by_shortcut(app, false);
        }
        LinkItem::ResolveAll => {
            duels.resolve_all(app);
        }
        LinkItem::Negate => {
            duels.negate(app, i32::try_from(i).unwrap_or(0) + 1);
        }
        LinkItem::Target => {
            duels.link_target = uid;
            duels.problem = None;
        }
        LinkItem::Read => {
            if uid.is_some() {
                duels.inspected = uid;
            }
        }
        LinkItem::Clear => {
            duels.act(app, &[DuelAction::ChainClear], None);
        }
    }
}

/// `ChainMenu`: a link's menu, beside the well.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn chain_menu(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let Some((i, items)) = open_items(v.duels) else { return };
    let (Some(well), Some(link)) = (l.get(DuelSpot::Chain), s.chain.get(i)) else { return };
    if items.is_empty() {
        return;
    }
    let cursor = v.duels.chain_cursor.min(items.len() - 1);
    let name = match link.uid.and_then(|u| s.card(u)) {
        Some(card) if v.sees(card.uid) => v.name(card),
        Some(_) => "a set card".into(),
        None if kotlin::trim(&link.note).is_empty() => "an effect".into(),
        None => link.note.to_string(),
    };
    let pad = kit.px(8.0);
    let inset = Modifier::Padding(pad, 0, pad, 0);
    let head = format!("Chain Link {} \u{b7} {name}", i + 1);
    let head = kit.nu_text(&head, Role::Label, kit.colors.ink, Some(2), TextAlign::Left);
    let mut rows = vec![head.outside(vec![inset.clone()])];
    for (k, item) in items.iter().enumerate() {
        rows.push(chip(kit, format!("{LINK}{k}"), item.label(), item.key().as_deref(), k == cursor, true));
    }
    rows.extend(keys(kit, KEYS).map(|does| does.outside(vec![inset])));
    let down = kit.px(4.0);
    let menu = Node::column(0, Bias::START, rows).outside(vec![
        Modifier::Width(kit.px(220.0)),
        over(kit),
        Modifier::Padding(0, down, 0, down),
    ]);
    let size = measure(&menu, Constraints::up_to(INFINITY, INFINITY)).bounds;
    let px = kit.density;
    let (w, h, gap) = (size.width as f32, size.height as f32, 6.0 * px);
    let right = well.right() * px + gap;
    let x = if right + w <= l.width * px { right } else { well.left * px - gap - w };
    let y = (well.top * px).clamp(0.0, (l.height * px - h).max(0.0));
    out.put_px(PICKS_Z, (kotlin_round(x).max(0), kotlin_round(y)), menu);
}

/// `LinkTargetBand`: a link's card waiting for what it targets.
pub(super) fn link_target_band(v: &View<'_>, out: &mut Layers<'_>, from: i32) {
    let Some(card) = v.state().card(from) else { return };
    let does = if v.kit.touch { "tap a card" } else { "click a card, or walk to it and Enter" };
    band(v, out, &format!("Target with {}: {does}", v.name(card)), (AIM_CANCEL, "Stop targeting"));
}

/// What is pressed in the bars over the table is done. Whether it was any of it.
pub(super) fn chose(app: &App, duels: &mut Duels, name: &str) -> bool {
    let at = |prefix: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok());
    if let Some(i) = at(OUT) {
        if let Some(uid) = duels.selection.get(i).copied() {
            duels.toggle_select(uid);
        }
    } else if let Some(i) = at(DOES) {
        if let Some(verb) = selection_verbs(app, duels).get(i).copied() {
            duels.verb_all(app, verb, None);
        }
    } else if let Some((i, k)) = duels.chain_menu.zip(at(LINK)) {
        let items = open_items(duels).map(|(_, items)| items).unwrap_or_default();
        if let Some(item) = items.get(k).copied() {
            run_link_item(app, duels, i, item);
        }
    } else if name == CLEAR {
        duels.clear_selection();
    } else if name == AIM_CANCEL {
        duels.link_target = None;
    } else {
        match name.strip_prefix(ORDER) {
            Some("top") => duels.order_to(false),
            Some("bottom") => duels.order_to(true),
            Some("put") => {
                duels.commit_ordering(app);
            }
            Some("random") => {
                duels.order_random(app);
            }
            Some("shuffle") => {
                duels.order_shuffle(app);
            }
            Some("cancel") => duels.ordering = None,
            _ => return false,
        }
    }
    true
}
