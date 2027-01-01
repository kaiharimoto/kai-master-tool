//! What stands round the cards (`DuelChrome.kt`): the life points, the turn and its phases, the chain's well, the band of a
//! waiting attack, what a battle comes to, an open pile's head, the verbs beside a card and the life points' pad.

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{Place, Zone};
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::record::duel_results::{self, ending};
use neue_core::duel::seats::DuelSeats;
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::text::shortcut_window;
use neue_core::duel::text::words;
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::input::desk_shortcuts::{self, DeskAction};
use neue_core::kotlin;
use neue_core::layout::duel_focus::FocusSlot;
use neue_core::layout::duel_frames::{STRIP_HEAD, Z_CHAIN, Z_STRIP};
use neue_core::layout::duel_layout::{DuelLayout, DuelSpot, PHASE_MIN, PHASE_SPACING, PhaseBox, PhaseKind};
use neue_core::layout::slot::Slot;
use neue_core::stored::generated::NeuePreferences;
use neue_kit::grounds::Ground;
use neue_kit::kit::Role;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::duels::Duels;
use super::rails::keys;
use super::scene::seen_box;
use super::table::{Layers, View};
use crate::builder::Form;
use crate::parts;
use crate::shell::App;
use crate::shell::Row;

/// Three lines of the score's block, two without the mark, dp.
const SCORE_LINES: f32 = 60.0;
const SCORE_TWO: f32 = 44.0;
/// A deck's name under the life points of a table for one: at most so many lines, and so far from what is beside it.
const DECK_LINES: usize = 3;
const DECK_EDGE: f32 = 8.0;
/// A chain well tall enough for a link's name on two lines and its keys under it.
const CHAIN_ROOMY: f32 = 100.0;
/// The most links the well writes.
const CHAIN_LINKS: usize = 6;
const BATTLE_CHIP_W: f32 = 176.0;
/// The verb strip's width: the longest verb and its key.
const VERB_STRIP_W: f32 = 168.0;
/// The verb strip's layer: over everything the table draws but a card being carried and the drop's highlight.
const VERB_Z: f32 = 85.0;
/// The band over the near hand: over the coin and the die too, whose home at a desk reaches into it (B921).
const BAND_Z: f32 = super::dice::DICE_Z + 1.0;
const LP_PAD_W: f32 = 340.0;
const LP_PAD_H: f32 = 92.0;
/// A finger's pad: a line's × and changes a line high.
const LP_PAD_H_TOUCH: f32 = 120.0;
const LP_PAD_CONCEDE: f32 = 40.0;
const LP_PAD_LINE: f32 = 36.0;
/// `TouchMetrics.ICON`: the least a finger's glyph is, dp.
const TOUCH_ICON: f32 = 40.0;
/// `TouchMetrics.MENU_ROW`.
const TOUCH_ROW: f32 = 44.0;

/// What is pressed on the table's own chrome, by name.
pub(super) const SCORE: &str = "duel:score:";
pub(super) const PHASE: &str = "duel:phase:";
pub(super) const PHASE_NOW: &str = "duel:phase:now";
pub(super) const STRIP: &str = "duel:strip:";
pub(super) const VERB: &str = "duel:verb:";
pub(super) const LP: &str = "duel:lp:";
pub(super) const SHUFFLE: &str = "duel:shuffle";
pub(super) const ATTACK_CANCEL: &str = "duel:attack:cancel";
pub(super) const BATTLE_APPLY: &str = "duel:battle:apply";
pub(super) const BATTLE_NO: &str = "duel:battle:no";
pub(super) const CONCEDE: &str = "duel:concede";
pub(super) const CONCEDE_NO: &str = "duel:concede:no";
pub(super) const CONCEDE_YES: &str = "duel:concede:yes";
/// The box the life points' pad's words are typed in.
pub(super) const LP_FIELD: &str = "duel:lp:field";
/// The changes a press each makes, and what each says.
pub(super) const LP_CHIPS: [&str; 6] = ["-1000", "-500", "-100", "+500", "+1000", "/2"];

/// Words that may stand a little past the column's edge rather than be cut.
fn unbounded(words: Node) -> Node {
    words.outside(vec![Modifier::Unbounded])
}

/// Held on the live ground, over the page for a moment (`holdOver`).
pub(crate) fn over(kit: &Kit) -> Modifier {
    Modifier::Ground(Ground::Over(kit.colors.paper))
}

/// A chord as this computer writes it.
pub(super) fn key_of(action: DeskAction) -> Option<String> {
    desk_shortcuts::chord_for(action).map(|chord| desk_shortcuts::kbd(&chord, cfg!(target_os = "macos")))
}

/// The key a verb answers to.
pub(super) fn verb_key(verb: DuelVerb) -> Option<String> {
    neue_core::duel::text::letters::keys().iter().find(|(v, _)| *v == verb).and_then(|(_, a)| key_of(*a))
}

/// A verb's words where it stands: Activate while a chain stands is a response, and says so.
pub(super) fn verb_words(verb: DuelVerb, s: &DuelState, several: bool) -> String {
    match verb {
        DuelVerb::Activate if !s.chain.is_empty() && several => "Chain them".into(),
        DuelVerb::Activate if !s.chain.is_empty() => format!("Chain it (link {})", s.chain.len() + 1),
        _ => verb.label().into(),
    }
}

/// `VerbChip`: a verb as a menu's entry, `name` its press: medium when it is the one Enter does, its key in Label quiet where
/// there are keys to press. `wide` fills its column.
pub(super) fn chip(kit: &Kit, name: String, label: &str, key: Option<&str>, strong: bool, wide: bool) -> Node {
    let role = if strong { Role::TextMedium } else { Role::Text };
    let mut said = vec![kit.nu_text(label, role, kit.colors.ink, Some(1), TextAlign::Left).weighted(1.0, false)];
    if let Some(key) = key.filter(|_| !kit.touch) {
        said.push(kit.label(key, true));
    }
    let pad = kit.px(8.0);
    let least = if kit.touch { kit.px(TOUCH_ROW) } else { kit.px(24.0) };
    let mut outside = vec![
        Modifier::HeightIn(least, INFINITY),
        // Its key beside it is no part of its name.
        Modifier::Press(Press { label: Some(label.into()), ..Press::new(name).caption(label) }),
        Modifier::Padding(pad, 0, pad, 0),
    ];
    if wide {
        outside.insert(0, Modifier::FillMaxWidth);
    }
    Node::row(pad, Bias::CENTER, said).outside(outside)
}

/// How wide a [`chip`] is that is not cut, whether the keys are on it or not.
fn chip_asks(kit: &Kit, label: &str, key: Option<&str>) -> i32 {
    let words = kit.width_of(label, Role::TextMedium).max(kit.width_of(label, Role::Text));
    let key = key.filter(|_| !kit.touch).map_or(0, |key| kit.width_of(key, Role::Label) + kit.px(8.0));
    words + key + 2 * kit.px(8.0) + 1
}

/// An action called `name`, its caption its words or `caption`.
pub(super) fn action(kit: &Kit, name: &str, label: &str, style: ActionStyle, caption: Option<&str>) -> Node {
    let mut press = Press::new(name);
    if let Some(caption) = caption {
        press = press.caption(caption);
    }
    kit.action(label, style).pressing(press)
}

/// A glyph called `name`, which says `label`.
pub(super) fn glyph(kit: &Kit, name: &str, glyph: &str, label: &str, off: Option<&str>) -> Node {
    kit.glyph(glyph, off.is_some(), false).pressing(Press::labelled(name, label).unless(off.is_some(), off))
}

/// Whether a click on a seat's life points would declare the waiting attack directly.
pub(super) fn aimed(duels: &Duels, s: &DuelState, seat: i32) -> bool {
    duels.attacking.is_some_and(|a| {
        let by = duels.seat_for(a);
        seat != by && verbs::can_attack(s, by, a)
    })
}

/// Whether the letters are larger than this form sets them at itself.
fn enlarged(v: &View<'_>) -> bool {
    let form = v.app.builder.form;
    v.kit.text_scale > NeuePreferences::own_text_scale(form.touch(), form.phone())
}

/// The kit the score column's words are set with: larger letters no larger than keeps `words` whole beside the table and each stack
/// of them within its box, since the column cannot grow and End turn has to be read (B1241;
/// `phaseLetters`).
fn beside(v: &View<'_>, words: &[(&str, Role)], stacks: &[(&[Role], f32)]) -> Kit {
    let (kit, l, larger) = (v.kit, v.layout(), enlarged(v));
    let room = l.log.map_or(l.width, |log| log.left) - l.turn.left;
    let whole = |kit: &Kit| {
        let high = |stack: &[Role]| stack.iter().map(|role| kit.tall(*role)).sum::<f32>();
        // At its own size "End turn" stands a little into the log's margin.
        let edge = if larger { -DECK_EDGE / 2.0 } else { l.log.map_or(0.0, |_| DECK_EDGE / 2.0) };
        let room = kit.px(room + edge);
        words.iter().all(|(word, role)| kit.width_of(word, *role) <= room)
            && !(larger && stacks.iter().any(|(stack, tall)| high(stack) > tall * kit.density))
    };
    if kit.text_scale <= 1.0 || whole(kit) {
        return kit.clone();
    }
    let (mut from, mut to) = (1.0, kit.text_scale);
    for _ in 0..5 {
        let half = f32::midpoint(from, to);
        if whole(&kit.clone().with_text(half)) { from = half } else { to = half }
    }
    kit.clone().with_text(from)
}

/// `ScoreColumn`: each seat's name and life points at its own end of the column, the seat whose turn it is in ink, and the
/// turn between.
pub(super) fn score_column(v: &View<'_>, out: &mut Layers<'_>) {
    let (s, l) = (v.state(), v.layout());
    for seat in 0..2 {
        let (Some(slot), Ok(st)) = (l.score_of(seat), s.seat(seat)) else { continue };
        let top = seat != l.bottom;
        let mark = if s.conceded == Some(seat) {
            Some("Conceded".to_string())
        } else if s.thinking.0.contains(&seat) {
            Some("Thinking".to_string())
        } else if l.far_hand_folded && top {
            Some(format!("Hand {}", st.hand.len()))
        } else {
            None
        };
        // A shorter block grows past its slot away from the table's middle, so the turn and the phases keep their places.
        let grow = (if mark.is_some() { SCORE_LINES } else { SCORE_TWO } - slot.height).max(0.0);
        // A table for one has no players to tell apart: what is asked there is which deck this is (B189).
        let deck = v.duels.deck_at(seat).filter(|_| s.solo);
        let need = if mark.is_some() { SCORE_LINES } else { SCORE_TWO };
        let y = match (&deck, top) {
            // Its name takes what lines it needs: the life points keep their place, and it goes on under them.
            (Some(_), _) => slot.top + slot.height + grow - need,
            (None, true) => slot.top - grow,
            (None, false) => slot.top,
        };
        let points = st.lp.to_string();
        let said = [(points.as_str(), Role::Title), (mark.as_deref().unwrap_or_default(), Role::Label)];
        let stack: &[Role] =
            if mark.is_some() { &[Role::Label, Role::Title, Role::Label] } else { &[Role::Label, Role::Title] };
        let kit = &beside(v, &said, &[(stack, slot.height + grow)]);
        let lines = if mark.is_none() && grow == 0.0 { 2 } else { 1 };
        let tone = if s.active == seat { kit.colors.ink } else { kit.colors.quiet };
        let words = |name: &str, lines| kit.nu_text(name, Role::Label, tone, Some(lines), TextAlign::Left);
        let head = match &deck {
            Some(deck) => {
                let room = l.log.map_or(l.width, |log| log.left) - slot.left - DECK_EDGE;
                unbounded(words(deck, DECK_LINES).outside(vec![Modifier::WidthIn(0, kit.px(room.max(slot.width)))]))
            }
            None => unbounded(words(&words::seat_name(s, seat), lines)),
        };
        let points = unbounded(kit.title(&points, false));
        let foot = mark.map(|m| unbounded(kit.label(&m, true)));
        let said: Vec<Node> = if top {
            [Some(head), Some(points), foot].into_iter().flatten().collect()
        } else {
            [Some(points), foot, Some(head)].into_iter().flatten().collect()
        };
        let along = Along::At(if top || deck.is_some() { Bias::START } else { Bias::END });
        let does = if aimed(v.duels, s, seat) { "Attack directly" } else { "Change LP" };
        let tall = match &deck {
            Some(_) => Modifier::HeightIn(kit.px(need), INFINITY),
            None => Modifier::Height(kit.px(slot.height + grow)),
        };
        let mut outside = vec![Modifier::Width(kit.px(slot.width)), tall];
        // The life points of others' duel are read, never changed.
        if !v.duels.looks_on() {
            outside.push(Modifier::Press(Press::new(format!("{SCORE}{seat}")).caption(does)));
        }
        out.put(30.0, (slot.left, y), Node::column_along(0, along, Bias::START, said).outside(outside));
    }
    // A short column folds the turn into the phase now.
    if !l.phases_compact() {
        let t = l.turn;
        let turn = format!("Turn {}", s.turn);
        let kit = &beside(v, &[(&turn, Role::Label)], &[(&[Role::Label], t.height)]);
        out.put(30.0, (t.left, t.top), in_slot(kit, t, vec![unbounded(kit.label(&turn, false))]));
    }
}

/// Words at the start of a slot, in the middle of its height.
fn in_slot(kit: &Kit, slot: Slot, said: Vec<Node>) -> Node {
    Node::column_along(0, Along::At(Bias::CENTER), Bias::START, said)
        .outside(vec![Modifier::Width(kit.px(slot.width)), Modifier::Height(kit.px(slot.height))])
}

/// The boxes of a short column for larger letters, or for one whose three are lower than a press may be (a phone lying down, B1257),
/// and how many lines the phase now has: each as tall as its words ask at their own
/// size and the rest shared; where that is more than there is, the phase next is left out, which the phase now's menu has, and then
/// the turn over the phase (B1241).
fn boxes_by_words(l: &DuelLayout) -> (Vec<PhaseBox>, usize) {
    const TWO: f32 = 36.0;
    const ONE: f32 = 20.0;
    let room = l.phases.bottom() - l.turn.top;
    let (now, next, end) = (PhaseKind::Now, PhaseKind::Next, PhaseKind::End);
    let all: [&[(PhaseKind, f32)]; 3] =
        [&[(now, TWO), (next, TWO), (end, ONE)], &[(now, TWO), (end, ONE)], &[(now, ONE), (end, ONE)]];
    let spare = |boxes: &[(PhaseKind, f32)]| {
        room - boxes.iter().map(|(_, tall)| tall).sum::<f32>() - PHASE_SPACING * (boxes.len() - 1) as f32
    };
    let boxes = all.into_iter().find(|boxes| spare(boxes) >= 0.0).unwrap_or(all[2]);
    let more = spare(boxes) / boxes.len() as f32;
    let mut top = l.turn.top;
    let laid = boxes.iter().map(|(kind, tall)| {
        let slot = Slot { left: l.phases.left, top, width: l.phases.width, height: tall + more };
        top += slot.height + PHASE_SPACING;
        PhaseBox { kind: *kind, slot, phase: None }
    });
    (laid.collect(), if boxes[0].1 < TWO { 1 } else { 2 })
}

/// `PhaseStrip`: the phases in the score column, in words: the phase now in Medium, the ones behind it quiet; or, on a short
/// column, the phase now with the turn, the phase next, and End turn.
pub(super) fn phase_strip(v: &View<'_>, out: &mut Layers<'_>) {
    let s = v.state();
    let short = v.layout().phases_compact();
    let own = v.layout().phase_boxes();
    // Nor are their own boxes as tall as two lines on a phone lying down.
    let low = v.app.builder.form == (Form::Phone { tall: false }) || own.iter().any(|b| b.slot.height < PHASE_MIN);
    let (boxes, lines) = if short && (enlarged(v) || low) { boxes_by_words(v.layout()) } else { (own, 2) };
    let ends = if s.solo { "Next turn" } else { "End turn" };
    // One size for the whole column, the longest of its words the one that decides.
    let turn = format!("Turn {}", s.turn);
    let now_words = format!("{}{}", s.phase.label(), if v.duels.looks_on() { "" } else { "\u{2026}" });
    let said: Vec<(&str, Role)> = DuelPhase::ENTRIES
        .iter()
        .map(|p| (p.label(), Role::TextMedium))
        .chain([(ends, Role::Text), (turn.as_str(), Role::Label)])
        .chain(short.then_some((now_words.as_str(), Role::TextMedium)))
        .collect();
    let stacks: Vec<(&[Role], f32)> = boxes
        .iter()
        .map(|b| match b.kind {
            PhaseKind::Now if lines == 1 => (&[Role::TextMedium][..], b.slot.height),
            PhaseKind::Now | PhaseKind::Next => (&[Role::Label, Role::Text][..], b.slot.height),
            PhaseKind::Phase | PhaseKind::End => (&[Role::Text][..], b.slot.height),
        })
        .collect();
    let kit = &beside(v, &said, &stacks);
    // The phases of others' duel are its players': quiet, and nothing to press.
    let watching = v.duels.looks_on();
    let line = |words: &str, medium: bool, quiet: bool| {
        let role = if medium { Role::TextMedium } else { Role::Text };
        let tone = if quiet { kit.colors.quiet } else { kit.colors.ink };
        unbounded(kit.nu_text(words, role, tone, Some(1), TextAlign::Left))
    };
    for b in boxes {
        let (name, caption, said) = match b.kind {
            PhaseKind::Phase => {
                let p = b.phase.unwrap_or(DuelPhase::Draw);
                let on = s.phase == p;
                let behind = !on && ordinal(p) < ordinal(s.phase);
                (format!("{PHASE}{}", ordinal(p)), p.label().to_string(), vec![line(p.label(), on, watching || behind)])
            }
            PhaseKind::Now => {
                let turn = unbounded(kit.label(&turn, true));
                let now = line(&now_words, true, watching);
                let said = if lines == 1 { vec![now] } else { vec![turn, now] };
                (PHASE_NOW.into(), format!("{} Phase \u{b7} every phase", s.phase.label()), said)
            }
            PhaseKind::Next => {
                // In the End Phase the next thing is the other player's turn.
                let ends = s.phase == DuelPhase::End;
                let next = s.phase.next();
                let (head, foot) = if ends { ("End", "turn") } else { ("Next", next.label()) };
                let caption = if ends { "End turn".to_string() } else { format!("Next phase: {}", next.label()) };
                (format!("{PHASE}next"), caption, vec![unbounded(kit.label(head, true)), line(foot, false, watching)])
            }
            PhaseKind::End => (format!("{PHASE}end"), "End turn".to_string(), vec![line(ends, false, watching)]),
        };
        let slot = in_slot(kit, b.slot, said);
        let press = Modifier::Press(Press::new(name).caption(caption));
        out.put(30.0, (b.slot.left, b.slot.top), if watching { slot } else { slot.with(press) });
    }
}

/// A phase's place in the turn.
pub(super) fn ordinal(phase: DuelPhase) -> usize {
    DuelPhase::ENTRIES.iter().position(|p| *p == phase).unwrap_or(0)
}

/// `phaseMenu`: every phase, and End turn, from the phase now's name on a short column.
pub(super) fn phase_menu(s: &DuelState) -> Vec<Row> {
    let short = ["DP", "SP", "M1", "BP", "M2", "EP"];
    let mut rows: Vec<Row> = Vec::new();
    for (phase, short) in DuelPhase::ENTRIES.iter().copied().zip(short) {
        let now = phase == s.phase;
        rows.push(
            Row::new(format!("phase:{}", ordinal(phase)), format!("{} Phase", phase.label()), move |app: &mut App| {
                app.with::<Duels, _>(|duels, app| duels.go_phase(app, Some(phase), false));
            })
            .hint(if now { "now" } else { short })
            .unless(now, "The phase now"),
        );
    }
    rows.push(
        Row::new("phase:end", "End turn", |app: &mut App| {
            app.with::<Duels, _>(|duels, app| duels.go_phase(app, None, true));
        })
        .apart(true),
    );
    rows
}

/// A band over the near hand, while something waits for what it is aimed at: its words, and a way out for a finger.
pub(super) fn band(v: &View<'_>, out: &mut Layers<'_>, words: &str, cancel: (&str, &str)) {
    let (kit, l) = (v.kit, v.layout());
    let hand = l.pile(l.bottom, PileKind::Hand).unwrap_or(l.field);
    let mut row = vec![kit.nu_text(words, Role::Text, kit.colors.ink, Some(2), TextAlign::Left).weighted(1.0, true)];
    // A finger taps, and has no Esc to be told of.
    if !kit.touch {
        row.push(kit.keys("Esc"));
    }
    row.push(action(kit, cancel.0, "Cancel", ActionStyle::default(), Some(cancel.1)));
    out.put(
        BAND_Z,
        (l.field.left, hand.top),
        Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::Width(kit.px(l.field.width)),
            over(kit),
            Modifier::Padding(kit.px(8.0), 0, 0, 0),
        ]),
    );
}

/// `AttackBand`: which monster waits for what it attacks, and what to click.
pub(super) fn attack_band(v: &View<'_>, out: &mut Layers<'_>, attacker: i32) {
    let Some(card) = v.state().card(attacker) else { return };
    let name = v.name(card);
    let does = if v.kit.touch { "tap" } else { "click" };
    let words = format!("Attacking with {name}: {does} a monster, or their life points for a direct attack");
    band(v, out, &words, (ATTACK_CANCEL, "Stop attacking"));
}

/// `BattleChip`: after an attack is declared, what the printed numbers say the battle comes to, as one press.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn battle_chip(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let pool = v.pool();
    let Some(outcome) = v.duels.battle_owed(v.app) else { return };
    if v.duels.applies_its_own(v.app, outcome.attack.seat) {
        return;
    }
    // Beside the life points it changes, in the column's middle when it changes none.
    let anchor = outcome.damaged.and_then(|seat| l.score_of(seat)).unwrap_or(l.turn);
    let words = DuelBattle::words(s, &outcome, &pool)
        .iter()
        .map(|w| kit.nu_text(w, Role::TextMedium, kit.colors.ink, Some(2), TextAlign::Left))
        .collect();
    let (across, down) = (kit.px(8.0), kit.px(4.0));
    let said = Node::column(0, Bias::START, words)
        .outside(vec![
            Modifier::Press(Press::new(BATTLE_APPLY).caption("Apply battle")),
            Modifier::Padding(across, down, across, down),
        ])
        .weighted(1.0, true);
    let chip = Node::row(0, Bias::START, vec![said, glyph(kit, BATTLE_NO, "\u{d7}", "Not this time", None)])
        .outside(vec![Modifier::Width(kit.px(BATTLE_CHIP_W)), over(kit)]);
    let size = measure(&chip, Constraints::up_to(INFINITY, INFINITY)).bounds;
    let (w, h, px) = (size.width as f32, size.height as f32, kit.density);
    let x = (anchor.left * px - l.gap * px - w).max(0.0);
    let y = if outcome.damaged == Some(l.bottom) { anchor.bottom() * px - h } else { anchor.top * px };
    let y = y.clamp(0.0, (l.height * px - h).max(0.0));
    out.put_px(Z_STRIP + 3.0, (x as i32, y as i32), chip);
}

/// Where a link's card is now, as the well and its menu say it.
fn where_now(s: &DuelState, uid: Option<i32>) -> Option<String> {
    match s.place_of(uid?)? {
        Place::Pile(p) => Some(p.kind.label().to_string()),
        Place::Zone(z) => {
            let zone: Zone = z;
            let name = words::zone_name(&zone, None);
            Some(name.strip_prefix("the ").map_or(name.clone(), str::to_string))
        }
        _ => None,
    }
}

/// `ChainWell`: the chain written down, newest at the bottom, each link with where its card is now, named only for the eyes
/// the table is drawn through.
pub(super) fn chain_well(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s) = (v.kit, v.state());
    let Some(slot) = v.layout().get(DuelSpot::Chain) else { return };
    let mut said = vec![kit.label("Chain", s.chain.is_empty())];
    let focused = match v.duels.focus() {
        Some(FocusSlot::Link(i)) if v.duels.by_keys() => usize::try_from(i).ok(),
        _ => v.duels.chain_menu,
    };
    let first = s.chain.len().saturating_sub(CHAIN_LINKS);
    let several = s.chain.len() - first > 1;
    for (i, link) in s.chain.iter().enumerate().skip(first) {
        let card = link.uid.and_then(|u| s.card(u));
        let name = match card {
            None if kotlin::trim(&link.note).is_empty() => "Effect".to_string(),
            None => link.note.to_string(),
            Some(c) if v.sees(c.uid) => v.name(c),
            Some(_) => "A set card".to_string(),
        };
        let at = where_now(s, link.uid).map(|w| format!(" \u{b7} {w}")).unwrap_or_default();
        let negated = if link.negated { " \u{b7} negated" } else { "" };
        let role = if focused == Some(i) { Role::TextMedium } else { Role::Text };
        // A link alone has room for its name on two lines; a longer chain, one each.
        let lines = if !several && slot.height >= CHAIN_ROOMY { 2 } else { 1 };
        let words = format!("{}  {name}{at}{negated}", i + 1);
        said.push(kit.nu_text(&words, role, kit.colors.ink, Some(lines), TextAlign::Left));
    }
    if !s.chain.is_empty() && s.chain.len() <= 2 && slot.height >= CHAIN_ROOMY {
        said.extend(key_of(DeskAction::DuelResolve).and_then(|k| keys(kit, &format!("{k} resolves"))));
        said.extend(key_of(DeskAction::DuelResolveAll).and_then(|k| keys(kit, &format!("{k} all"))));
    }
    let pad = kit.px(4.0);
    out.put(
        Z_CHAIN,
        (slot.left, slot.top),
        Node::column(0, Bias::START, said).outside(vec![
            Modifier::Width(kit.px(slot.width)),
            Modifier::Height(kit.px(slot.height)),
            Modifier::Named("duel:chain".into()),
            Modifier::Padding(pad, pad, pad, pad),
        ]),
    );
}

/// `StripGround`: the ground of an open pile, over the field, with its name, its rows when it scrolls, and a way to close it.
pub(super) fn strip_ground(v: &View<'_>, out: &mut Layers<'_>, seat: i32, kind: PileKind) {
    let kit = v.kit;
    let Some(ground) = v.scene.ground else { return };
    let held = Modifier::Ground(Ground::Paper(kit.colors.paper));
    let mut inside = Vec::new();
    let start = Modifier::Padding(kit.px(8.0), 0, 0, 0);
    if !kit.touch {
        inside.push(strip_head(v, seat, kind, kit.px(ground.width - 8.0)).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(kit.px(STRIP_HEAD)),
            start.clone(),
        ]));
    }
    out.put(
        Z_STRIP - 0.5,
        (ground.left, ground.top),
        Node::stack((Bias::START, Bias::START), inside).outside(vec![
            Modifier::Width(kit.px(ground.width)),
            Modifier::Height(kit.px(ground.height)),
            Modifier::Named("duel:strip".into()),
            held.clone(),
        ]),
    );
    if kit.touch {
        // A finger's head is a line's height: it stands up out of the ground's top where the table has room, else over its
        // first row's top edge, and keeps its presses from the table under it.
        let top = (ground.top - (TOUCH_ICON - STRIP_HEAD)).max(0.0);
        out.put(
            Z_STRIP + 0.5,
            (ground.left, top),
            strip_head(v, seat, kind, kit.px(ground.width - 8.0)).outside(vec![
                Modifier::Width(kit.px(ground.width)),
                Modifier::HeightIn(kit.px(TOUCH_ICON), INFINITY),
                held,
                Modifier::Press(Press::hold()),
                start,
            ]),
        );
    }
}

/// The open pile's head, in a row `room` pixels wide.
fn strip_head(v: &View<'_>, seat: i32, kind: PileKind, room: i32) -> Node {
    let (kit, s) = (v.kit, v.state());
    let n = s.seat(seat).map(|st| st.pile(kind).len()).unwrap_or_default();
    let head = format!("{} \u{b7} {} \u{b7} {n}", words::seat_name(s, seat), kind.label());
    let mut row = vec![kit.label(&head, false).weighted(1.0, true)];
    if let Some(grid) = v.scene.grid(Some((seat, kind))).filter(neue_core::layout::duel_frames::StripGrid::scrolls) {
        let last = grid.rows - grid.visible_rows;
        let first = v.duels.strip_row.clamp(0, last);
        let rows = format!("Rows {} to {} of {}", first + 1, first + grid.visible_rows, grid.rows);
        row.push(kit.label(&rows, true).weighted(1.0, false));
        let off = |off: bool, why: &'static str| off.then_some(why);
        row.push(glyph(kit, "duel:strip:earlier", "\u{2191}", "Earlier rows", off(first == 0, "The first rows")));
        row.push(glyph(kit, "duel:strip:later", "\u{2193}", "Later rows", off(first >= last, "The last rows")));
    }
    if kind == PileKind::Deck {
        let does = |words, caption| action(kit, "duel:strip:shuffle", words, ActionStyle::default(), caption);
        let close = glyph(kit, "duel:strip:close", "\u{d7}", "Close", None);
        let wide = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
        // What the pile is called has an even share with it, where that is all its words; on a phone it is not, and "S…" says
        // nothing (B1403): they come first there, and are fewer before they are cut.
        let glyphs: i32 = row.iter().filter(|node| node.weight.is_none()).chain([&close]).map(wide).sum();
        let shares = i32::try_from(row.iter().filter(|node| node.weight.is_some()).count()).unwrap_or(0);
        let whole = does("Shuffle and close", None);
        row.push(match wide(&whole) {
            its if its <= (room - glyphs) / (shares + 1) => whole.weighted(1.0, false),
            its if its <= room - glyphs => whole,
            _ => does("Shuffle", Some("Shuffle and close")),
        });
        row.push(close);
        return Node::row(0, Bias::CENTER, row);
    }
    row.push(glyph(kit, "duel:strip:close", "\u{d7}", "Close", None));
    Node::row(0, Bias::CENTER, row)
}

/// `ShuffleOffer`: a deck looked through and closed: "Shuffle" stands on its foot for a few seconds, as wide as the card or, where
/// that is a phone's, as its word (B1403), inside the table.
pub(super) fn shuffle_offer(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, l) = (v.kit, v.layout());
    let Some(slot) = v.duels.offer_shuffle.and_then(|(seat, _)| v.layout().pile(seat, PileKind::Deck)) else { return };
    let shuffle = action(kit, SHUFFLE, "Shuffle", ActionStyle::default(), Some("Shuffle the Deck"));
    let size = measure(&shuffle, Constraints::up_to(INFINITY, INFINITY)).bounds;
    let (wide, tall) = (size.width as f32 / kit.density, size.height as f32 / kit.density);
    let wide = wide.max(slot.width);
    let left = (slot.left + (slot.width - wide) / 2.0).min(l.width - wide).max(0.0);
    out.put(
        45.0,
        (left, (slot.bottom() - 26.0).min(l.height - tall).max(0.0)),
        Node::stack((Bias::CENTER, Bias::CENTER), vec![shuffle]).outside(vec![
            Modifier::Width(kit.px(wide)),
            Modifier::HeightIn(kit.px(26.0), INFINITY),
            over(kit),
        ]),
    );
}

/// The verbs the strip offers for a card, and whether the person plays it or only points at it: the obvious verb first, then
/// the rest; Target first for a card that is not theirs. Its last item, after the verbs, is Point at it.
pub(super) struct VerbMenu {
    pub uid: i32,
    pub verbs: Vec<DuelVerb>,
    pub mine: bool,
}

impl VerbMenu {
    /// The verbs and Point at it.
    pub fn size(&self) -> usize {
        self.verbs.len() + 1
    }
}

/// One list for the pointer's strip and the keyboard's menu. None for a room's watcher, who has no moves there.
pub(super) fn verb_menu(app: &App, duels: &Duels, uid: i32, both: bool) -> Option<VerbMenu> {
    if duels.watching() {
        return None;
    }
    let s = duels.state()?;
    s.card(uid)?;
    let actor = duels.seat_for(uid);
    let open = matches!((s.place_of(uid), duels.strip), (Some(Place::Pile(p)), Some((seat, kind)))
        if p.seat == seat && p.kind == kind);
    let mine = s.solo || actor == duels.bottom || (open && DuelSeats::strip_plays(s, actor, duels.bottom, both));
    let (shown, own) = (duels.shows(app, uid), duels.own_deck(app, uid));
    let mut offered = verbs::offered_to(s, actor, uid, &duels.pool(app), duels.offers(app, uid).as_deref(), shown, own);
    if !mine {
        offered.retain(|v| *v != DuelVerb::Target);
        offered.insert(0, DuelVerb::Target);
    }
    (!offered.is_empty()).then_some(VerbMenu { uid, verbs: offered, mine })
}

/// `VerbStrip`: what the selected card can do, standing beside it: right of the card where there is room, else left; above a
/// card in the hand, or below it, and never over it.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn verb_strip(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let Some(uid) = v.duels.inspected.filter(|u| s.card(*u).is_some()) else { return };
    let Some(f) = v.scene.shown(uid) else { return };
    let menu = verb_menu(v.app, v.duels, uid, v.scene.both);
    let cursor = menu.as_ref().and_then(|menu| v.duels.verb_cursor.map(|i| i.min(menu.size() - 1)));
    let mut rows = Vec::new();
    // Upright on a phone the inspector is a drawer, and a finger has no other way to it from the card.
    if kit.touch && l.drawers && (menu.is_some() || v.duels.watching()) {
        // Which card it is, for whoever may know it: its picture alone is small in a hand, and *Read it* was three presses.
        if let Some(card) = s.card(uid).filter(|_| v.reads(uid)) {
            let name = kit.nu_text(&v.name_of(card), Role::Label, kit.colors.ink, Some(2), TextAlign::Left);
            let (side, up, down) = (kit.px(8.0), kit.px(12.0), kit.px(4.0));
            let name = name.is(Is::a(What::Heading)).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Named(format!("{VERB}name")),
                Modifier::Press(Press::hold()),
                Modifier::Padding(side, up, side, down),
            ]);
            rows.push(name);
        }
        rows.push(chip(kit, format!("{VERB}read"), "Read it", None, false, true));
    }
    // As wide as its longest words and their key ask for, where the table has it: three rows were cut beside an empty table (B1874).
    let mut asks = 0;
    if let Some(menu) = &menu {
        for (i, verb) in menu.verbs.iter().enumerate() {
            let strong = cursor.map_or(i == 0, |c| c == i);
            let (words, key) = (verb_words(*verb, s, false), verb_key(*verb));
            asks = asks.max(chip_asks(kit, &words, key.as_deref()));
            rows.push(chip(kit, format!("{VERB}{i}"), &words, key.as_deref(), strong, true));
        }
        let point = menu.verbs.len();
        rows.push(chip(kit, format!("{VERB}{point}"), "Point at it", Some("Alt click"), cursor == Some(point), true));
    }
    if rows.is_empty() {
        return;
    }
    if cursor.is_some() {
        let pad = kit.px(8.0);
        let does = keys(kit, "\u{2191} \u{2193} choose \u{b7} Enter \u{b7} Esc");
        rows.extend(does.map(|does| does.outside(vec![Modifier::Padding(pad, 0, pad, 0)])));
    }
    let px = kit.density;
    let down = kit.px(4.0);
    let name = v.duels.menu_scroll();
    let wide = asks.clamp(kit.px(VERB_STRIP_W), kit.px(l.width.max(VERB_STRIP_W)));
    let inside = Node::column(0, Bias::START, rows).with(Modifier::Padding(0, down, 0, down));
    let size = measure(&inside, Constraints::up_to(wide, INFINITY)).bounds;
    let anchor = seen_box(f);
    let in_hand = matches!(s.place_of(uid), Some(Place::Pile(p)) if p.kind == PileKind::Hand);
    let [left, top, width, height] = [anchor.left, anchor.top, anchor.width, anchor.height].map(|v| v * px);
    let menu = (wide as f32, size.height as f32);
    let table = (l.width * px, l.height * px);
    let slot = shortcut_window::menu(table, &Slot { left, top, width, height }, menu, in_hand, px);
    let at = (slot.left as i32, slot.top as i32);
    let strip = inside.outside(vec![
        Modifier::HeightIn(0, slot.height as i32),
        Modifier::Width(wide),
        over(kit),
        Modifier::Named(name.clone()),
        Modifier::VerticalScrolled(0, v.app.scrolled(&name)),
    ]);
    // It is read with the card it is of, not after the whole table.
    let nth = v.scene.frames.iter().position(|own| own.uid == uid);
    let strip = strip.outside(nth.map(|nth| Modifier::Read(super::table::read(nth) + 1)).into_iter().collect());
    out.put_px(VERB_Z, at, strip);
}

/// `lpPadSlot`: where the life points' pad stands: beside the score it changes, level with its top for the far seat, its
/// bottom for the near.
/// `letters` is how many times their size words are: a third larger, the changes have the room they ask for, and a line more
/// where the table is too narrow for it (B238).
pub(super) fn lp_pad_slot(l: &DuelLayout, seat: i32, touch: bool, letters: f32) -> Slot {
    let anchor = l.score_of(seat).unwrap_or(l.turn);
    let base = if touch { LP_PAD_H_TOUCH } else { LP_PAD_H };
    // Your own seat's pad has a row more: Concede.
    let asks = LP_PAD_W * letters.max(1.0);
    let width = asks.min(l.width.max(LP_PAD_W));
    let more = if asks > width { LP_PAD_LINE } else { 0.0 };
    let height = if seat == l.bottom { base + LP_PAD_CONCEDE } else { base } + more;
    let top = if seat == l.bottom { anchor.bottom() - height } else { anchor.top };
    Slot { left: (anchor.left - 8.0 - width).max(0.0), top, width, height }
}

/// `LpPad`: type a change to a seat's life points, or press one.
pub(super) fn lp_pad(v: &View<'_>, out: &mut Layers<'_>, seat: i32) {
    let (kit, s) = (v.kit, v.state());
    let at = lp_pad_slot(v.layout(), seat, kit.touch, kit.text_scale);
    let lp = s.seat(seat).map(|st| st.lp).unwrap_or_default();
    let (text, caret) = parts::written(v.writing, LP_FIELD, &v.duels.lp_typed);
    let field = kit.dense_typed(text, "-1000", caret).outside(vec![
        Modifier::Press(Press::field(LP_FIELD).told("Life points, or a change to them")),
        Modifier::Named(LP_FIELD.into()),
    ]);
    let mut rows = vec![Node::row(
        kit.px(8.0),
        Bias::CENTER,
        vec![
            kit.label(&format!("{} \u{b7} {lp}", words::seat_name(s, seat)), false),
            field.weighted(1.0, true),
            glyph(kit, "duel:lp:close", "\u{d7}", "Close", None),
        ],
    )];
    let changes = LP_CHIPS.map(|change| {
        let (label, caption) = if change == "/2" {
            ("Half", "Halve the life points".to_string())
        } else {
            (change, format!("{change} LP"))
        };
        action(kit, &format!("{LP}{change}"), label, ActionStyle::default(), Some(&caption))
    });
    rows.push(Node::flow(0, Along::Between, 0, changes.into()).outside(vec![kit.flush_start()]));
    // Where the life points are, the way out of the duel: your own seat's.
    if seat == v.layout().bottom && can_concede(v.duels) {
        rows.push(concede(kit, v.conceding));
    }
    let pad = kit.px(8.0);
    out.put(
        70.0,
        (at.left, at.top),
        Node::column(kit.px(4.0), Bias::START, rows).outside(vec![
            Modifier::Width(kit.px(at.width)),
            Modifier::Height(kit.px(at.height)),
            over(kit),
            Modifier::Named("duel:lp".into()),
            Modifier::Press(Press::hold()),
            Modifier::Padding(pad, pad, pad, pad),
        ]),
    );
}

/// Whether the duel has ended, whichever way.
pub(super) fn is_over(s: &DuelState) -> bool {
    s.conceded.is_some() || ending(s).is_some()
}

/// `Duels.canConcede`: a duel of two that is still on.
pub(crate) fn can_concede(duels: &Duels) -> bool {
    duels.replay.is_none()
        && !duels.spectating()
        && !duels.left()
        && !duels.watching()
        && duels.state().is_some_and(|s| !s.solo && s.conceded.is_none() && ending(s).is_none())
}

/// `ConcedeButton`: asked on its own line, the verb last and in Medium.
fn concede(kit: &Kit, sure: bool) -> Node {
    if !sure {
        let asks = ActionStyle { opens: true, ..ActionStyle::default() };
        return action(kit, CONCEDE, "Concede", asks, None).outside(vec![kit.flush_start()]);
    }
    let pad = kit.px(8.0);
    let last = ActionStyle { primary: true, ..ActionStyle::default() };
    let row = vec![
        kit.nu_text("Concede the duel?", Role::Text, kit.colors.ink, Some(1), TextAlign::Left)
            .outside(vec![Modifier::Padding(pad, 0, pad, 0)]),
        action(kit, CONCEDE_NO, "Keep playing", ActionStyle::default(), None),
        action(kit, CONCEDE_YES, "Concede", last, None),
    ];
    Node::row(0, Bias::CENTER, row).outside(vec![kit.flush_start()])
}

/// `duelOverWords`: the words for a duel that has ended.
pub(super) fn over_words(s: &DuelState, (winner, how): (Option<i32>, &str)) -> String {
    let name = |seat: i32| words::seat_name(s, seat);
    match winner {
        Some(seat) if how == duel_results::CONCEDE => {
            format!("{} conceded: {} wins the duel.", name(1 - seat), name(seat))
        }
        Some(seat) => format!("{} wins the duel: {}'s life points are 0.", name(seat), name(1 - seat)),
        None => "A draw: both players' life points are 0.".into(),
    }
}
