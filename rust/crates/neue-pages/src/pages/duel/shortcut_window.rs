//! The Shortcut window drawn (`ShortcutWindow.kt`): the table dimmed but for what a question lights on it, the marks on that,
//! and the window: its head, one of the seven bodies a question has, and its foot. And the strip Shift Q asks on, while a
//! written link stands. What each press does is [`super::shortcuts`]'.
//!
//! What it names is what the eyes at the table's screen may see ([`Duels::names_it`]), not what the seat that chooses
//! has.

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{Pile, Place, Zone};
use neue_core::duel::effects::fx_engine::{self, Cards, Decision, FxSource, Purpose};
use neue_core::duel::shortcut_asking::{Given, Placement};
use neue_core::duel::state::PileKind;
use neue_core::duel::text::shortcut_line::ShortcutAsk;
use neue_core::duel::text::shortcut_window::{self, Body, Chip, CrumbState, Group, Table};
use neue_core::duel::text::{position_glyphs, words};
use neue_core::duel::verbs::DuelCatalog;
use neue_core::input::cursor_target::{CursorMode, CursorTarget};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::layout::duel_layout::{CARD_RATIO, DuelLayout};
use neue_core::layout::slot::Slot;
use neue_kit::kit::{ActionStyle, Kit, LINE, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::chrome::{action, chip, glyph, key_of, over};
use super::duels::Duels;
use super::marks::{self, Lit};
use super::rails::keys;
use super::scene::{Scene, seen_box};
use super::shortcuts::Choosing;
use super::table::{Layers, View, boxed, line_of};
use crate::cursor;
use crate::faces;
use crate::parts;
use crate::shell::App;

/// Over the cards and the verb strip, below a carried card.
const DIM_Z: f32 = 86.0;
const MARK_Z: f32 = 86.5;
const WINDOW_Z: f32 = 87.0;
/// The widest the list of a card's Shortcuts is.
const WHICH_W: f32 = 340.0;
/// The room between a card and the list that stands beside it.
const BESIDE: f32 = 6.0;
/// A pick cell's room beside its card: the card's padding and the name's longest word under it.
const CELL_ROOM: f32 = 30.0;
/// The most of the picking strip that stands before it scrolls.
const PICKS_HIGH: f32 = 300.0;
/// How faint a card that cannot be picked now is.
const NOT_OFFERED: f32 = 0.3;

/// The window, and what is pressed in it.
pub(super) const WINDOW: &str = "duel:shortcut:";
/// The field an answer is typed in, and the one a card is named in.
pub(super) const TYPE: &str = "duel:shortcut:type";
pub(super) const NAME: &str = "duel:shortcut:name";
const BACK: &str = "back";
const ENTER: &str = "enter";
const ANSWER: &str = "answer:";
const PICK: &str = "pick:";
const LET_GO: &str = "drop:";
const POSITION: &str = "position:";
const ROW: &str = "row:";
const EARLIER: &str = "earlier:";
const LATER: &str = "later:";
const DECLARE: &str = "declare:";
/// The strip Shift Q asks on.
const STRIP: &str = "duel:resolve:";

/// The card a question is for: the one using the effect, else the one asked about.
fn source_of(c: &Choosing) -> Option<i32> {
    effect_of(&c.question).map(|e| e.uid).or_else(|| c.asking.uid())
}

fn effect_of(q: &Decision) -> Option<&FxSource> {
    match q {
        Decision::Cards(c) => c.effect.as_ref(),
        Decision::Zone { effect, .. }
        | Decision::Position { effect, .. }
        | Decision::YesNo { effect, .. }
        | Decision::Option { effect, .. }
        | Decision::Declare { effect, .. } => effect.as_ref(),
        Decision::Order { .. } => None,
    }
}

/// What the question lights, each thing with its place: `litOf`.
#[derive(Default)]
struct Shown {
    cards: Vec<(i32, Slot)>,
    piles: Vec<(Pile, Slot, usize)>,
    zones: Vec<(Zone, Slot)>,
    closed: Vec<(String, Slot)>,
    source: Option<Slot>,
}

#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn lit_of(scene: &Scene, c: &Choosing) -> Shown {
    let frame = |uid: i32| scene.shown(uid).map(seen_box);
    let (s, l) = (&scene.state, &scene.layout);
    let mut lit = Shown { source: source_of(c).and_then(frame), ..Shown::default() };
    match &c.question {
        Decision::Cards(q) => {
            lit.cards = q.among.iter().filter_map(|u| Some((*u, frame(*u)?))).collect();
            // A pile holding candidates is lit with their count, open or shut.
            for uid in &q.among {
                let Some(Place::Pile(p)) = s.place_of(*uid) else { continue };
                let pile = Pile { at: None, ..p };
                if pile.kind == PileKind::Hand {
                    continue;
                }
                if let Some(at) = lit.piles.iter().position(|(of, ..)| *of == pile) {
                    lit.piles[at].2 += 1;
                } else if let Some(slot) = l.pile(pile.seat, pile.kind) {
                    lit.piles.push((pile, slot, 1));
                }
            }
        }
        Decision::Zone { among, closed, .. } => {
            lit.zones = among.iter().filter_map(|z| Some((*z, l.zone(*z)?))).collect();
            lit.closed = closed.iter().filter_map(|(z, why)| Some((why.clone(), l.zone(*z)?))).collect();
        }
        _ => {}
    }
    lit
}

/// The coordinate of a candidate, for the seat its places are read from.
fn coord(v: &View<'_>, uid: i32, seat: i32) -> String {
    shortcut_window::coord(v.state(), uid, seat, v.duels.secret()).unwrap_or_default()
}

fn picks_word(q: &Cards) -> &'static str {
    if q.purpose == Purpose::Target { "Target" } else { "Pick" }
}

/// What the pointer over something the question lights is told: its name, its box in dp and its caption.
pub(super) fn pointed(duels: &Duels, scene: &Scene, (x, y): (f32, f32)) -> Option<(String, Slot, CursorTarget)> {
    let c = duels.choosing()?;
    let lit = lit_of(scene, c);
    let over = |slot: &Slot| slot.contains(x, y);
    let bounds = |s: &Slot| neue_core::input::cursor_target::CursorBox { x: s.left, y: s.top, w: s.width, h: s.height };
    let says = |slot: &Slot, words: String, emphasis: bool| CursorTarget {
        caption: Some(words),
        emphasis,
        ..CursorTarget::new(CursorMode::Pointer, bounds(slot))
    };
    if let Decision::Cards(q) = &c.question {
        // What stands over the rest is the last there: a card of an open pile over the pile.
        if let Some((pile, slot, _)) = lit.piles.iter().rfind(|(_, slot, _)| over(slot))
            && matches!(pile.kind, PileKind::Gy | PileKind::Banished)
        {
            let name = format!("duel:lit:pile:{}:{:?}", pile.seat, pile.kind);
            return Some((name, *slot, says(slot, "Open it as a row".into(), false)));
        }
        let (uid, slot) = lit.cards.iter().rfind(|(_, slot)| over(slot))?;
        let at = shortcut_window::coord(&scene.state, *uid, c.asking.seat, duels.secret()).unwrap_or_default();
        let words = format!("{} \u{b7} {at}", picks_word(q));
        return Some((format!("duel:lit:card:{uid}"), *slot, says(slot, words, true)));
    }
    if let Some((z, slot)) = lit.zones.iter().find(|(_, slot)| over(slot)) {
        let position = position_glyphs::word(standing(c));
        let words = format!("Place \u{b7} {} \u{b7} {position}", shortcut_window::zone_label(z, c.asking.seat));
        return Some((format!("duel:lit:zone:{z:?}"), *slot, says(slot, words, false)));
    }
    let (why, slot) = lit.closed.iter().find(|(_, slot)| over(slot))?;
    let shut = CursorTarget { reason: Some(why.clone()), ..CursorTarget::new(CursorMode::No, bounds(slot)) };
    Some((format!("duel:lit:closed:{}:{}", slot.left, slot.top), *slot, shut))
}

/// The position the card being placed has now.
fn standing(c: &Choosing) -> CardPosition {
    let first = if let Decision::Zone { positions, .. } = &c.question { positions.first().copied() } else { None };
    c.position.or(first).unwrap_or(CardPosition::FaceUpAtk)
}

/// `ShortcutLayer`: the marks on the table and the window, while a Shortcut asks.
pub(super) fn draw(v: &View<'_>, out: &mut Layers<'_>) {
    resolve_strip(v, out);
    let Some(c) = v.duels.choosing() else { return };
    let lit = lit_of(v.scene, c);
    let placed = c.asking.placed(&c.asked);
    let marks = marked(v, out, c, &lit, &placed);
    window(v, out, c, &marks, &placed);
}

/// `ShortcutMarks`: what stands on the table for the question.
fn marked(v: &View<'_>, out: &mut Layers<'_>, c: &Choosing, lit: &Shown, placed: &[Placement]) -> Lit {
    let (kit, l, seat) = (v.kit, v.layout(), c.asking.seat);
    let mut marks = Lit {
        cards: lit.cards.iter().map(|(_, slot)| *slot).collect(),
        piles: lit.piles.iter().map(|(_, slot, _)| *slot).collect(),
        zones: lit.zones.iter().map(|(_, slot)| *slot).collect(),
        closed: lit.closed.iter().map(|(_, slot)| *slot).collect(),
        source: lit.source,
        placed: placed.iter().filter_map(|p| l.zone(p.zone)).collect(),
        ..Lit::default()
    };
    match &c.question {
        Decision::Cards(q) => {
            let picked = c.picks.iter().enumerate().filter_map(|(k, i)| {
                let uid = q.among.get(usize::try_from(*i).ok()?)?;
                lit.cards.iter().find(|(u, _)| u == uid).map(|(_, slot)| (k + 1, *slot))
            });
            for (number, slot) in picked {
                let mark = faces::count_mark(kit, &number.to_string(), true);
                out.put(MARK_Z, (slot.left - 3.0, slot.top - 3.0), mark);
                if q.purpose == Purpose::Target {
                    marks.aimed.push(slot);
                }
            }
            for (pile, slot, n) in &lit.piles {
                let word = match pile.kind {
                    PileKind::Deck => "in Deck",
                    PileKind::Gy => "in GY",
                    PileKind::Banished => "banished",
                    PileKind::Extra => "in Extra",
                    PileKind::Hand => "in hand",
                };
                // At the pile's head, clear of its own count at the foot.
                let said = held(kit, kit.label(&format!("{n} {word}"), false), 4.0);
                let said = Node::stack((Bias::CENTER, Bias::START), vec![said]);
                let size = [Modifier::Width(kit.px(slot.width)), Modifier::Height(kit.px(slot.height))];
                let down = Modifier::Padding(0, kit.px(3.0), 0, 0);
                out.put(MARK_Z, (slot.left, slot.top), said.outside(size.into_iter().chain([down]).collect()));
            }
        }
        Decision::Zone { .. } => {
            marks.focused = lit.zones.get(c.cursor).map(|(_, slot)| *slot);
            let size = if is_phone(v) { 20.0 } else { 30.0 };
            for (i, (z, slot)) in lit.zones.iter().enumerate() {
                let key = kit.label(&shortcut_window::zone_key(z), i != c.cursor);
                let glyph = marks::position_glyph(kit, standing(c), size, kit.colors.ink);
                let both = Node::column(kit.px(3.0), Bias::CENTER, vec![glyph, held(kit, key, 5.0)]);
                out.put(MARK_Z, (slot.left, slot.top), boxed(kit, *slot, vec![both]));
            }
        }
        _ => {}
    }
    for p in placed {
        let Some(slot) = l.zone(p.zone) else { continue };
        let name = v.duels.choice_name(v.app, p.card, seat);
        let name = kit.nu_text(&name, Role::Label, kit.colors.ink, Some(2), TextAlign::Center);
        let mut there: Vec<Node> =
            p.position.map(|p| marks::position_glyph(kit, p, 16.0, kit.colors.ink)).into_iter().collect();
        there.push(held(kit, name, 2.0));
        let inside = Node::stack((Bias::CENTER, Bias::CENTER), vec![Node::column(0, Bias::CENTER, there)]);
        let edge = kit.px(3.0);
        out.put(
            MARK_Z,
            (slot.left, slot.top),
            inside.outside(vec![
                Modifier::Width(kit.px(slot.width)),
                Modifier::Height(kit.px(slot.height)),
                Modifier::Padding(edge, edge, edge, edge),
            ]),
        );
    }
    let veil = Node::space().with(Modifier::Draw(marks::shortcut_marks(kit, marks.clone())));
    let size = vec![Modifier::Width(kit.px(l.width)), Modifier::Height(kit.px(l.height))];
    out.put(DIM_Z, (0.0, 0.0), veil.outside(size));
    marks
}

/// Words held over the table, `across` dp of room either side.
fn held(kit: &Kit, words: Node, across: f32) -> Node {
    let pad = kit.px(across);
    words.outside(vec![over(kit), Modifier::Padding(pad, 0, pad, 0)])
}

fn is_phone(v: &View<'_>) -> bool {
    v.app.builder.form.phone()
}

/// Whether a question is asked on a phone: lying down it takes the column beside the table, and upright there is none.
pub(super) fn beside_the_table(app: &App, duels: &Duels) -> bool {
    app.builder.form.phone() && duels.choosing().is_some()
}

/// Where a question on a phone lying down stands, the card's column: it has no edge a sheet could stand on and leave the table seen
/// (B998).
fn aside(v: &View<'_>) -> Option<Slot> {
    v.layout().inspector.filter(|_| beside_the_table(v.app, v.duels))
}

/// `ShortcutPrompt`: the window, where it stands.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn window(v: &View<'_>, out: &mut Layers<'_>, c: &Choosing, lit: &Lit, placed: &[Placement]) {
    let (kit, l, phone) = (v.kit, v.layout(), is_phone(v));
    let body = shortcut_window::body(&c.question, c.which);
    let aside = aside(v);
    // There an answer is typed on the line of the way back. While the soft keyboard is up, which leaves little more than that
    // line, the question gives up its room to what was typed, and the whole width is the window's: the table is under the keys.
    let named = body == Body::Declare && c.declares_name();
    let typed_here = aside.is_some() && (named || c.typed.is_some() && body != Body::Declare);
    let raised = typed_here && v.app.ime > 0;
    let width = match body {
        _ if raised => l.width,
        _ if aside.is_some() => aside.map_or(0.0, |room| room.width),
        _ if phone => l.width,
        Body::Which => WHICH_W.min(l.width - 8.0),
        _ => l.field.width.min(l.width),
    };
    let across = kit.px(width) - 2 * kit.px(12.0);
    let small = aside.is_some();
    let mut rows = Vec::new();
    match body {
        Body::Which => rows.push(which_body(v, c)),
        Body::Option => rows.push(option_body(kit, c)),
        Body::YesNo => rows.push(yes_no_body(kit, c)),
        Body::Pick => rows.extend(c.cards().map(|q| pick_body(v, c, q, phone)).unwrap_or_default()),
        Body::Place => rows.extend(place_body(v, c, placed, phone, small)),
        Body::Position => rows.extend(position_body(v, c)),
        Body::Order => rows.extend(order_body(v, c)),
        Body::Declare if typed_here => {}
        Body::Declare => rows.extend(declare_body(v, c)),
    }
    let (x, y) = (kit.px(12.0), kit.px(if small { 4.0 } else { 10.0 }));
    // Over the soft keyboard, which stands on the window's edge as the table does (B1060).
    let clear = l.height - v.app.ime as f32 / kit.density;
    let high = aside.map_or(l.height, |room| room.height).min(clear - aside.map_or(0.0, |room| room.top)).max(0.0);
    let high = ((if raised { clear } else { high }) * kit.density).round() as i32;
    let gap = kit.px(if small { 4.0 } else { 8.0 });
    let foot = foot(v, c, body, (phone, across), typed_here);
    rows.insert(0, head(v, c, small));
    let tall = |node: &Node| measure(node, Constraints::up_to(across, INFINITY)).bounds.height + gap;
    let scrolls = |name: String, (gap, rows): (i32, Vec<Node>), most: i32| {
        Node::column(gap, Bias::START, rows).outside(vec![
            Modifier::Named(name.clone()),
            Modifier::FillMaxWidth,
            Modifier::HeightIn(0, most.max(0)),
            Modifier::VerticalScrolled(0, v.app.scrolled(&name)),
        ])
    };
    // A place of its own for every question.
    let place = format!("scroll:duel:shortcut:{}:{body:?}", c.asked.len());
    if typed_here {
        let half = (aside.map_or(0.0, |room| room.height) - 64.0) / if named { 2.0 } else { 1.0 };
        rows = if raised { Vec::new() } else { vec![scrolls(place.clone(), (gap, rows), kit.px(half))] };
        rows.extend(foot);
        if named {
            let left = high - 2 * y - rows.iter().map(tall).sum::<i32>();
            rows.push(scrolls(format!("{place}:names"), (0, declare_rows(v, c, !raised)), left));
        }
    } else {
        if phone {
            // The buttons are always in sight, whatever the letters are, and the question scrolls with what it asks.
            let left = high - 2 * y - foot.iter().map(tall).sum::<i32>();
            rows = vec![scrolls(place, (gap, rows), left)];
        }
        rows.extend(foot);
    }
    let node = Node::column(gap, Bias::START, rows).outside(vec![
        Modifier::HeightIn(if raised { high } else { 0 }, high),
        Modifier::Width(across + 2 * x),
        over(kit),
        Modifier::Named("duel:shortcut".into()),
        Modifier::Press(Press::hold()),
        Modifier::Padding(x, y, x, y),
    ]);
    let px = kit.density;
    let tall = measure(&node, Constraints::up_to(INFINITY, INFINITY)).bounds.height as f32 / px;
    let table = table_of(l);
    let slot = match (aside, lit.source.filter(|_| body == Body::Which && !phone)) {
        _ if raised => Slot { left: 0.0, top: 0.0, width, height: tall },
        (Some(room), _) => room,
        (None, Some(anchor)) => {
            let place = source_of(c).and_then(|uid| v.state().place_of(uid));
            let in_hand = matches!(place, Some(Place::Pile(p)) if p.kind == PileKind::Hand);
            shortcut_window::beside(&table, &anchor, width, tall, in_hand, BESIDE)
        }
        (None, None) => {
            let on = shortcut_window::on_table(&c.question);
            let slot = shortcut_window::place(&table, &lit.all(), tall, on, phone).slot;
            Slot { top: slot.top.min(clear - tall).max(0.0), ..slot }
        }
    };
    out.put_px(WINDOW_Z, (kotlin_round(slot.left * px), kotlin_round(slot.top * px)), node);
}

/// What the core places the window by.
fn table_of(l: &DuelLayout) -> Table {
    Table {
        width: l.width,
        height: l.height,
        field: l.field,
        near_hand: l.pile(l.bottom, PileKind::Hand),
        far_hand: l.pile(1 - l.bottom, PileKind::Hand),
        two_sided: l.two_sided,
        far_hand_folded: l.far_hand_folded,
    }
}

/// The question in one sentence, its hidden cards none it names.
fn sentence(v: &View<'_>, c: &Choosing) -> String {
    let told = v.duels.told(v.app, &c.question, c.asking.seat);
    shortcut_window::sentence(&told, v.state(), c.asking.seat, &v.pool())
}

/// `Head`: the card, who and which, the sentence; the step, its parts and the count.
fn head(v: &View<'_>, c: &Choosing, small: bool) -> Node {
    let (kit, s, seat) = (v.kit, v.state(), c.asking.seat);
    let source = source_of(c);
    let named = source.is_some_and(|uid| v.duels.names_it(v.app, uid, seat));
    let inst = source.and_then(|uid| s.card(uid));
    let label = effect_of(&c.question).map(|e| e.label.as_str());
    let verified = inst.zip(label).is_some_and(|(inst, label)| {
        let asked = if let ShortcutAsk::Use { effect, .. } = &c.asking.ask { effect.clone() } else { None };
        let sc = v.duels.shortcuts();
        let of = |sc: &neue_core::duel::shortcuts::Shortcuts| {
            let written =
                || sc.book.script(inst.code)?.effects.iter().find(|e| e.label == label).map(|e| e.id.to_string());
            asked.or_else(written).is_some_and(|id| sc.is_verified(inst.code, &id))
        };
        sc.is_some_and(|sc| of(&sc))
    });
    let name = inst.filter(|_| named).map(|inst| v.name_of(inst));
    let who = shortcut_window::who(name.as_deref(), label.filter(|_| named && !c.which));
    let step = shortcut_window::step(&c.question).map(|step| kit.label(&step, true));
    let crumbs = shortcut_window::crumbs(&c.question, &c.asked, c.which);
    let crumbs = crumbs.iter().map(|crumb| kit.label(crumb.word, crumb.state != CrumbState::Now));
    let picked = i32::try_from(c.picks.len()).unwrap_or(i32::MAX);
    let count = c.cards().map(|_| shortcut_window::count(&c.question, picked));
    if small {
        // In the card's column the question comes first, has the whole width and is never cut, whatever the letters are, and the
        // small words wrap under it. The card is ringed on the table, and that is enough.
        let mut line = vec![kit.label(&who, false)];
        line.extend((!verified).then(|| kit.label("Unverified", true)));
        line.extend(step);
        line.extend(crumbs);
        line.extend(count.map(|count| kit.label(&count, false)));
        let line = Node::flow_plain(kit.px(8.0), 0, line);
        let asks = kit.words(&sentence(v, c), true, false);
        return Node::column(kit.px(2.0), Bias::START, vec![asks, line]);
    }
    let mut line = vec![kit.nu_text(&who, Role::Label, kit.colors.ink, Some(1), TextAlign::Left).weighted(1.0, false)];
    if !verified {
        line.push(kit.label("Unverified", true));
    }
    let gap = kit.px(8.0);
    let said = vec![Node::row(gap, Bias::CENTER, line), line_of(kit, &sentence(v, c), true, false, 3)];
    let mut aside = Vec::new();
    aside.extend(step);
    aside.push(Node::row(gap, Bias::START, crumbs.collect()));
    aside.extend(count.map(|count| kit.title(&count, false)));
    let mut row = Vec::new();
    row.extend(source.map(|uid| thumb(v, uid, seat, 30.0, 0)));
    row.push(Node::column(kit.px(2.0), Bias::START, said).weighted(1.0, true));
    row.push(Node::column(0, Bias::END, aside));
    Node::row(kit.px(10.0), Bias::START, row)
}

/// `Foot`: why Enter waits or what did not match, the field an answer is typed in, and the row of Back, the keys and Enter's
/// words, which say the answer exactly.
fn foot(v: &View<'_>, c: &Choosing, body: Body, (phone, across): (bool, i32), typed_here: bool) -> Vec<Node> {
    let (kit, seat) = (v.kit, c.asking.seat);
    let mut rows: Vec<Node> = c.hint.iter().map(|hint| kit.words(hint, false, false)).collect();
    let mut field = c.typed.as_ref().filter(|_| body != Body::Declare).map(|typed| {
        let (text, caret) = parts::written(v.writing, TYPE, typed);
        kit.dense_typed(text, "gy1, om2, m3, yes, 2", caret)
            .outside(vec![Modifier::Press(Press::field(TYPE)), Modifier::Named(TYPE.into())])
    });
    // On a phone lying down the way back and the field are one line: the soft keyboard leaves no more.
    let here = if typed_here { field.take().or_else(|| Some(declare_field(v, c))) } else { None };
    if let Some(field) = field {
        rows.push(Node::row(kit.px(8.0), Bias::CENTER, vec![kit.label("Type", false), field.weighted(1.0, true)]));
    }
    let asked: Vec<Decision> = c.asked.iter().map(|d| v.duels.told(v.app, d, seat)).collect();
    let last = shortcut_window::last_words(&c.asking, &asked, v.state(), seat, &v.pool());
    let back = shortcut_window::back(&c.asking, last.as_deref());
    // A phone keeps Back short; its words are the pointer's.
    let short = if phone { back.split(':').next().unwrap_or(&back) } else { &back };
    let back = action(kit, &name(BACK, ""), short, ActionStyle::default(), Some(&back));
    let mut answer = Vec::new();
    if !matches!(body, Body::Declare | Body::YesNo) {
        let say = |uid: Option<i32>| v.duels.choice_name(v.app, uid, seat);
        let (picked, zone, waits) = match &c.question {
            Decision::Cards(q) => {
                let count = i32::try_from(c.picks.len()).unwrap_or(i32::MAX);
                let uid = |i: &i32| usize::try_from(*i).ok().and_then(|i| q.among.get(i)).copied();
                (c.picks.iter().map(|i| say(uid(i))).collect(), None, shortcut_window::waiting(q, count))
            }
            Decision::Zone { among, card, .. } => {
                let zone = among.get(c.cursor).map(|z| shortcut_window::zone_label(z, seat));
                (vec![say(*card)], zone, None)
            }
            Decision::Option { among, .. } => (among.get(c.cursor).cloned().into_iter().collect(), None, None),
            _ => (Vec::new(), None, None),
        };
        let words = shortcut_window::enter(&c.question, &picked, zone.as_deref(), c.position);
        let style = ActionStyle { primary: true, disabled: waits.is_some(), ..ActionStyle::default() };
        let press = Press::new(name(ENTER, "")).unless(waits.is_some(), waits.as_deref());
        answer.push(kit.action(&words, style).pressing(press));
        answer.extend(keys(kit, "Enter"));
    }
    // Where one line does not hold Back and the answer, the answer goes on the next (B238); the keys give way before that.
    // In the card's column of a phone lying down the height is the question's, so there it keeps to one.
    if let Some(field) = here {
        let mut row = vec![back, field.weighted(1.0, true)];
        row.extend(answer.into_iter().map(|said| said.weighted(1.0, false)));
        rows.push(Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![Modifier::FillMaxWidth, kit.flush_start()]));
        return rows;
    }
    let asks = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
    if aside(v).is_some() || asks(&back) + answer.iter().map(asks).sum::<i32>() <= across + kit.px(8.0) {
        let known = keys(kit, &shortcut_window::keys(body, cfg!(target_os = "macos"))).filter(|_| !phone);
        let between = Node::stack((Bias::END, Bias::CENTER), known.into_iter().collect());
        let mut row = vec![back, between.weighted(1.0, true)];
        row.extend(answer);
        rows.push(Node::row(0, Bias::CENTER, row).outside(vec![Modifier::FillMaxWidth, kit.flush_start()]));
    } else {
        let lines = vec![back, Node::row(0, Bias::CENTER, answer)];
        rows.push(Node::column(0, Bias::START, lines).outside(vec![kit.flush_start()]));
    }
    rows
}

/// What a press in the window is called.
fn name(what: &str, at: impl std::fmt::Display) -> String {
    format!("{WINDOW}{what}{at}")
}

/// `Thumb`: a card's face, small: its art where the pool has it, its name in a box where it does not, its back unseen.
fn thumb(v: &View<'_>, uid: i32, seat: i32, width: f32, said: i32) -> Node {
    let kit = v.kit;
    let size = (width, width * CARD_RATIO);
    let sized = vec![Modifier::Width(kit.px(size.0)), Modifier::Height(kit.px(size.1))];
    let Some(inst) = v.state().card(uid) else { return Node::space().outside(sized) };
    let sees = v.duels.names_it(v.app, uid, seat);
    match v.card(inst).filter(|_| sees) {
        Some(card) => parts::small(kit, v.app, faces::Slot::Said(1000 + said), card, size),
        None if sees => marks::token_face(kit, &v.name_of(inst), inst.token, width).outside(sized),
        None => Node::space().with(Modifier::Draw(crate::card_back::back(1.0))).outside(sized),
    }
}

/// A row's number, in its own column.
fn number(kit: &Kit, words: &str, quiet: bool, wide: f32) -> Node {
    Node::stack((Bias::START, Bias::START), vec![kit.label(words, quiet)]).with(Modifier::Width(kit.px(wide)))
}

/// `WhichBody`: every Shortcut of the card's, numbered as a menu's entries; those the rules refuse now quiet, with why.
fn which_body(v: &View<'_>, c: &Choosing) -> Node {
    let kit = v.kit;
    let options = c.asking.uid().map(|uid| v.duels.options(uid)).unwrap_or_default();
    let mut legal = 0;
    let mut rows = Vec::new();
    for o in options.iter() {
        let k = legal;
        legal += usize::from(o.legal);
        let on = o.legal && k == c.cursor;
        let mut line = vec![line_of(kit, &o.label, on, !o.legal, 1)];
        if !o.verified {
            line.push(kit.label("Unverified", true));
        }
        let gap = kit.px(8.0);
        let mut said = vec![Node::row(gap, Bias::CENTER, line)];
        if !kotlin::is_blank(&o.needs) {
            said.push(kit.nu_text(&o.needs, Role::Label, kit.colors.quiet, Some(2), TextAlign::Left));
        }
        let why = o.why.as_deref().unwrap_or("Not now");
        let press = if o.legal {
            Press::new(name(ANSWER, k)).caption(format!("Use {}", o.label))
        } else {
            said.push(line_of(kit, &format!("{why} \u{b7} by hand: Activate"), false, true, 2));
            Press::new(name("not:", rows.len())).unless(true, Some(why))
        };
        let number_said = if o.legal { (k + 1).to_string() } else { String::new() };
        let mark = cursor::focus_mark(kit, on).outside(vec![Modifier::Padding(0, kit.px(5.0), 0, 0)]);
        let row =
            vec![mark, number(kit, &number_said, true, 16.0), Node::column(0, Bias::START, said).weighted(1.0, true)];
        let down = kit.px(4.0);
        rows.push(Node::row(gap, Bias::START, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(press),
            Modifier::Padding(0, down, 0, down),
        ]));
    }
    Node::column(0, Bias::START, rows).outside(vec![Modifier::FillMaxWidth])
}

/// `OptionBody`: an option of the effect's own: numbered entries.
fn option_body(kit: &Kit, c: &Choosing) -> Node {
    let Decision::Option { among, .. } = &c.question else { return Node::space() };
    let row = |(i, option): (usize, &String)| {
        let on = i == c.cursor;
        let row = vec![
            cursor::focus_mark(kit, on),
            number(kit, &(i + 1).to_string(), true, 16.0),
            line_of(kit, option, on, false, 2),
        ];
        let down = kit.px(2.0);
        Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.px(LINE), INFINITY),
            Modifier::Press(Press::new(name(ANSWER, i)).caption(option)),
            Modifier::Padding(0, down, 0, down),
        ])
    };
    let rows = among.iter().enumerate().map(row).collect();
    Node::column(0, Bias::START, rows).outside(vec![Modifier::FillMaxWidth])
}

/// `YesNoBody`: yes or no; a waiting trigger's is Use or Skip: the yes last and primary, each with its key.
fn yes_no_body(kit: &Kit, c: &Choosing) -> Node {
    let trigger = matches!(c.question, Decision::YesNo { by: Some(_), .. });
    let (no, yes) = if trigger { ("Skip", "Use") } else { ("No", "Yes") };
    let last = ActionStyle { primary: true, ..ActionStyle::default() };
    let mut row = vec![action(kit, &name(ANSWER, 0), no, ActionStyle::default(), None)];
    row.extend(keys(kit, "N"));
    row.push(Node::space().with(Modifier::Width(kit.px(16.0))));
    row.push(action(kit, &name(ANSWER, 1), yes, last, None));
    row.extend(keys(kit, "Y"));
    Node::row(0, Bias::CENTER, row).outside(vec![Modifier::FillMaxWidth, kit.flush_start()])
}

/// `Cell`: a candidate: the card, its pick's number, its name and where it is; the copies of a hidden pile are one.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn cell(v: &View<'_>, c: &Choosing, q: &Cards, indices: &[usize], phone: bool) -> Node {
    let (kit, seat) = (v.kit, c.chooser());
    let first = indices[0];
    let uid = q.among[first];
    let index = |i: usize| i32::try_from(i).unwrap_or(i32::MAX);
    let picked = indices.iter().find_map(|i| c.picks.iter().position(|p| *p == index(*i)));
    let still = fx_engine::still_legal(q, &c.picks);
    let offered = picked.is_some() || indices.iter().any(|i| still.contains(&index(*i)));
    let wide = if phone { 40.0 } else { 46.0 };
    let (w, h) = (kit.px(wide), kit.px(wide * CARD_RATIO));
    let mut on = vec![((0, 0), thumb(v, uid, seat, wide, index(first) + 1))];
    if let Some(at) = picked {
        on.push(((0, 0), faces::count_mark(kit, &(at + 1).to_string(), true)));
    }
    if indices.len() > 1 {
        let copies = faces::count_mark(kit, &format!("\u{d7}{}", indices.len()), false);
        let size = measure(&copies, Constraints::up_to(INFINITY, INFINITY)).bounds;
        on.push(((w - size.width, h - size.height), copies));
    }
    if indices.contains(&c.cursor) {
        on.push(((kit.px(-10.0), kit.px(2.0)), cursor::focus_mark_on_card(kit)));
    }
    let pad = kit.px(6.0);
    if picked.is_some() {
        // Its line is over what is on the card.
        on.push(((0, 0), Node::space().outside(vec![faces::lined(kit), Modifier::Width(w), Modifier::Height(h)])));
    }
    let (at, marks) = on.into_iter().unzip();
    let mut chain = vec![Modifier::Padding(pad, pad, pad, pad)];
    if !offered {
        chain.push(Modifier::Alpha(NOT_OFFERED));
    }
    chain.extend([Modifier::Width(w), Modifier::Height(h)]);
    let mut rows = vec![Node::place(at, marks).outside(chain)];
    let named = v.duels.choice_name(v.app, Some(uid), seat);
    // On a phone the card's face names it; the cell keeps its coordinate.
    if !phone {
        let tone = if offered { kit.colors.ink } else { kit.colors.quiet };
        rows.push(kit.nu_text(&named, Role::Label, tone, Some(2), TextAlign::Center));
    }
    let coord = coord(v, uid, seat);
    let caption = format!("{} \u{b7} {coord}", picks_word(q));
    rows.push(kit.label(&coord, true));
    let mut press = Press { emphasis: true, ..Press::new(name(PICK, first)).caption(caption) };
    if phone {
        // Whoever listens sees no face, and every card of a deck has the deck's own coordinate (B1700).
        let copies = (indices.len() > 1).then(|| format!(", {} copies", indices.len()));
        let picked = picked.map(|at| format!(", picked {}", at + 1));
        press =
            press.told([format!("{named}, {coord}"), copies.unwrap_or_default(), picked.unwrap_or_default()].concat());
    }
    Node::column(kit.px(2.0), Bias::CENTER, rows)
        .outside(vec![Modifier::Width(kit.px(wide + CELL_ROOM)), Modifier::Press(press)])
}

/// The cells of a place: the copies of a card in a hidden pile are one, elsewhere each stands, so that the copy is chosen.
fn cells(v: &View<'_>, q: &Cards, group: &Group) -> Vec<Vec<usize>> {
    if !matches!(&group.place, Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra)) {
        return group.indices.iter().map(|i| vec![*i]).collect();
    }
    let mut cells: Vec<(Option<i32>, Vec<usize>)> = Vec::new();
    for i in &group.indices {
        let code = v.state().card(q.among[*i]).map(|card| card.code);
        match cells.iter_mut().find(|(of, _)| *of == code) {
            Some((_, copies)) => copies.push(*i),
            None => cells.push((code, vec![*i])),
        }
    }
    cells.into_iter().map(|(_, copies)| copies).collect()
}

/// Whether what is chosen among is for eyes that are not at the screen: only that it happens is said.
pub(super) fn hidden(app: &App, duels: &Duels, c: &Choosing) -> bool {
    let viewers = duels.viewers(app);
    c.cards().is_some_and(|q| q.hidden) && !viewers.is_empty() && !viewers.contains(&c.chooser())
}

/// `PickBody`: every candidate in one strip, by place in the effect's order; a target's picks as words under it.
fn pick_body(v: &View<'_>, c: &Choosing, q: &Cards, phone: bool) -> Vec<Node> {
    let (kit, s, seat) = (v.kit, v.state(), c.chooser());
    if hidden(v.app, v.duels, c) {
        let who = if s.seat(seat).is_ok() { words::seat_name(s, seat) } else { "They".into() };
        let does = if q.purpose == Purpose::Target { "are choosing" } else { "are searching" };
        let words = format!("{who} {does} \u{b7} {} to choose from", q.among.len());
        return vec![kit.words(&words, false, false)];
    }
    let groups = shortcut_window::groups(q, s, seat);
    let mut rows = Vec::new();
    let empty = |g: &&Group| g.indices.is_empty();
    if phone && groups.iter().any(|g| g.indices.is_empty()) {
        let none = |g: &Group| format!("{} \u{b7} {}", g.head, g.none.as_deref().unwrap_or("none"));
        let words: Vec<String> = groups.iter().filter(empty).map(none).collect();
        rows.push(line_of(kit, &words.join(" \u{b7} "), false, true, 2));
    }
    let gap = kit.px(6.0);
    let place = |(at, g): (usize, &Group)| {
        let mut head = vec![kit.label(&g.head, g.indices.is_empty())];
        head.extend(g.coord.as_ref().map(|at| kit.label(at, true)));
        head.push(kit.label(&g.indices.len().to_string(), true));
        let mut inside = vec![Node::row(gap, Bias::CENTER, head)];
        if g.indices.is_empty() {
            inside.push(line_of(kit, g.none.as_deref().unwrap_or("none"), false, true, 2));
        } else {
            let cells = cells(v, q, g);
            // Which of how many it is: of cards the choosing seat may not see it is all there is to say.
            let place = |at: usize| Is::a(What::Button).place(at, cells.len());
            let cells = cells.iter().enumerate().map(|(at, of)| cell(v, c, q, of, phone).is(place(at))).collect();
            inside.push(Node::row(gap, Bias::START, cells));
        }
        // Each place a group of its own, apart by space.
        let start = if at == 0 { 0 } else { kit.px(24.0) };
        Node::column(kit.px(4.0), Bias::START, inside).outside(vec![Modifier::Padding(start, 0, 0, 0)])
    };
    let groups = groups.iter().filter(|g| !phone || !g.indices.is_empty());
    let places: Vec<Node> = groups.enumerate().map(place).collect();
    rows.push(if phone {
        let name = "scroll:across:duel:picks";
        Node::row(0, Bias::START, places).outside(vec![
            Modifier::Named(name.into()),
            Modifier::FillMaxWidth,
            Modifier::HorizontalScrolled(v.app.scrolled(name)),
        ])
    } else {
        let name = "scroll:duel:picks";
        Node::flow_across(0, Bias::START, kit.px(8.0), places).outside(vec![
            Modifier::Named(name.into()),
            Modifier::FillMaxWidth,
            Modifier::HeightIn(0, kit.px(PICKS_HIGH)),
            Modifier::VerticalScrolled(0, v.app.scrolled(name)),
        ])
    });
    if !c.picks.is_empty() && q.purpose == Purpose::Target {
        let picked = |(k, i): (usize, &i32)| {
            let uid = usize::try_from(*i).ok().and_then(|i| q.among.get(i)).copied();
            let row = vec![
                kit.label(&(k + 1).to_string(), false),
                line_of(kit, &v.duels.choice_name(v.app, uid, seat), false, false, 1),
                kit.label(&uid.map(|uid| coord(v, uid, seat)).unwrap_or_default(), true),
                kit.words("\u{d7}", false, false),
            ];
            Node::row(gap, Bias::CENTER, row).outside(vec![
                Modifier::HeightIn(kit.px(LINE), INFINITY),
                Modifier::Press(Press::new(name(LET_GO, i)).caption("Let it go")),
                Modifier::Padding(0, 0, kit.px(8.0), 0),
            ])
        };
        let picks = c.picks.iter().enumerate().map(picked).collect();
        rows.push(Node::flow_across(gap, Bias::START, kit.px(4.0), picks));
    }
    rows
}

/// `PositionChips`: the positions, a glyph and its word each: the chosen in medium, one the rules forbid quiet with why.
fn position_chips(v: &View<'_>, c: &Choosing, card: Option<i32>, allowed: &[CardPosition], big: bool) -> Node {
    let kit = v.kit;
    // In the card's column a third of the width is too little for a word: each is as wide as it is, and wraps.
    let shares = big && aside(v).is_none();
    let link = card
        .and_then(|uid| v.state().card(uid))
        .is_some_and(|inst| v.pool().info(inst.code).is_some_and(|info| info.link));
    // What a card nobody at the screen sees may not be is its own to say.
    let link = link && card.is_some_and(|uid| v.duels.names_it(v.app, uid, c.asking.seat));
    let gap = kit.px(8.0);
    let one = |chip: &Chip| {
        let on = chip.allowed && Some(chip.position) == c.position;
        let tone = if chip.allowed { kit.colors.ink } else { kit.colors.quiet };
        let mut head = vec![line_of(kit, chip.word, on, !chip.allowed, 1)];
        head.extend(keys(kit, chip.key));
        let mut said = vec![Node::row(kit.px(6.0), Bias::CENTER, head)];
        said.extend(chip.why.map(|why| kit.label(why, true)));
        let row = vec![
            marks::position_glyph(kit, chip.position, if big { 24.0 } else { 20.0 }, tone),
            Node::column(0, Bias::START, said),
        ];
        let press = Press { shows_words: true, ..Press::new(name(POSITION, chip.word)).caption(chip.word) };
        let least = if big { kit.px(44.0) } else { kit.px(LINE) };
        let along = if shares { Along::At(Bias::CENTER) } else { Along::Start };
        let node = Node::row_along(gap, along, Bias::CENTER, row).outside(vec![
            Modifier::HeightIn(least, INFINITY),
            Modifier::Press(press.unless(!chip.allowed, chip.why)),
            Modifier::Padding(gap, 0, gap, 0),
        ]);
        if shares { node.weighted(1.0, true) } else { node }
    };
    let chips = shortcut_window::chips(allowed, link).iter().map(one).collect();
    let chips = if aside(v).is_some() { Node::flow_plain(gap, 0, chips) } else { Node::row(gap, Bias::START, chips) };
    chips.outside(vec![Modifier::FillMaxWidth])
}

/// `PlaceBody`: the cards to place in their order, the positions, and how a zone is chosen: the zones are lit on the table.
fn place_body(v: &View<'_>, c: &Choosing, placed: &[Placement], phone: bool, small: bool) -> Vec<Node> {
    let Decision::Zone { among, card, positions, .. } = &c.question else { return Vec::new() };
    let (kit, seat) = (v.kit, c.asking.seat);
    // The cards picked for this summon, in the order they will be placed.
    let summon = |d: &Decision| matches!(d, Decision::Cards(q) if q.purpose == Purpose::Summon);
    let picked = c.asked.iter().rposition(summon).and_then(|at| {
        let (Decision::Cards(q), Given::Pick(answer)) = (c.asked.get(at)?, c.asking.given.get(at)?) else {
            return None;
        };
        let uid = |i: &i32| usize::try_from(*i).ok().and_then(|i| q.among.get(i)).copied();
        Some(answer.iter().filter_map(uid).collect::<Vec<i32>>()).filter(|queue| !queue.is_empty())
    });
    let queue = picked.unwrap_or_else(|| card.iter().copied().collect());
    let mut rows = Vec::new();
    let gap = kit.px(6.0);
    // The head names the one placed now, and the zones the ones that are: beside a low table the queue is left out.
    if !small && (queue.len() > 1 || !placed.is_empty()) {
        let mut row = Vec::new();
        for (i, uid) in queue.iter().enumerate() {
            let done = placed.iter().find(|p| p.card == Some(*uid));
            let now = *card == Some(*uid) && done.is_none();
            let state = if let Some(done) = done {
                let zone = format!("Placed \u{b7} {}", shortcut_window::zone_label(&done.zone, seat));
                let mut line = vec![kit.label(&zone, true)];
                line.extend(done.position.map(|p| marks::position_glyph(kit, p, 12.0, kit.colors.quiet)));
                Node::row(kit.px(4.0), Bias::CENTER, line)
            } else {
                kit.label(if now { "Placing now" } else { "Next" }, !now)
            };
            let name = line_of(kit, &v.duels.choice_name(v.app, Some(*uid), seat), now, !now, 1);
            let said = i32::try_from(i).unwrap_or(0) + 1;
            let both = vec![thumb(v, *uid, seat, 22.0, said), Node::column(0, Bias::START, vec![name, state])];
            row.push(Node::row(kit.px(8.0), Bias::CENTER, both));
            if i + 1 < queue.len() {
                row.push(kit.label("\u{2192}", true));
            }
        }
        rows.push(Node::row(gap, Bias::CENTER, row));
    }
    rows.push(position_chips(v, c, *card, positions, phone));
    let how = if phone {
        "Tap a lit zone".to_string()
    } else {
        let keys: Vec<String> = among.iter().map(shortcut_window::zone_key).collect();
        format!("Click a lit zone, or press its number: {}", keys.join(" \u{b7} "))
    };
    rows.push(line_of(kit, &how, false, true, 2));
    rows
}

/// `PositionBody`: a position asked alone: the three, large.
fn position_body(v: &View<'_>, c: &Choosing) -> Option<Node> {
    let Decision::Position { card, among, .. } = &c.question else { return None };
    Some(position_chips(v, c, Some(*card), among, true))
}

/// `OrderBody`: several Shortcuts waiting: their order on the chain.
fn order_body(v: &View<'_>, c: &Choosing) -> Vec<Node> {
    let told = v.duels.told(v.app, &c.question, c.asking.seat);
    let Decision::Order { labels, .. } = &told else { return Vec::new() };
    let (kit, links) = (v.kit, v.state().chain.len());
    let row = |(k, i): (usize, &i32)| {
        let on = k == c.cursor;
        let label = usize::try_from(*i).ok().and_then(|i| labels.get(i));
        let label = label.cloned().unwrap_or_else(|| format!("Trigger {}", i + 1));
        let row = vec![
            cursor::focus_mark(kit, on),
            number(kit, &format!("L{}", links + k + 1), !on, 34.0),
            line_of(kit, &label, on, false, 1).weighted(1.0, true),
            glyph(kit, &name(EARLIER, k), "\u{2191}", "Earlier", None),
            glyph(kit, &name(LATER, k), "\u{2193}", "Later", None),
        ];
        Node::row(kit.px(8.0), Bias::CENTER, row)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::new(name(ROW, k)).caption("Choose it"))])
    };
    let rows = c.order.iter().enumerate().map(row).collect();
    let how = "They go on the chain in this order: the last resolves first.";
    vec![Node::column(0, Bias::START, rows).outside(vec![Modifier::FillMaxWidth]), kit.words(how, false, true)]
}

/// `DeclareBody`: a card named, from a search of all there are; or a Type, an Attribute or a Level from a short list.
fn declare_body(v: &View<'_>, c: &Choosing) -> Vec<Node> {
    let Decision::Declare { among, .. } = &c.question else { return Vec::new() };
    let kit = v.kit;
    if !c.declares_name() {
        let on = shortcut_window::declared(among, c.typed.as_deref(), c.cursor);
        let word = |i: usize| {
            let w = &among[i];
            let style = ActionStyle { primary: Some(i) == on, ..ActionStyle::default() };
            action(kit, &name(ANSWER, i), w, style, Some(&format!("Declare {w}")))
        };
        let words = shortcut_window::offered(among, c.typed.as_deref()).into_iter().map(word).collect();
        return vec![Node::flow_across(0, Bias::START, 0, words).outside(vec![kit.flush_start()])];
    }
    let mut body = vec![declare_field(v, c)];
    body.extend(declare_rows(v, c, true));
    body
}

/// `DeclareField`: the field a name is typed in.
fn declare_field(v: &View<'_>, c: &Choosing) -> Node {
    let (text, caret) = parts::written(v.writing, NAME, c.typed.as_deref().unwrap_or_default());
    let field = v.kit.field_typed(text, None, "Any card's name", caret, None);
    field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME)), Modifier::Named(NAME.into())])
}

/// `DeclareRows`: the names that answer what is typed, and with `told` how many there are.
fn declare_rows(v: &View<'_>, c: &Choosing, told: bool) -> Vec<Node> {
    let Decision::Declare { among, open, .. } = &c.question else { return Vec::new() };
    let kit = v.kit;
    let rows = v.duels.declared(v.app);
    let n = among.len();
    let how = if *open {
        format!("Any card that exists may be named \u{b7} {n} on the table")
    } else {
        format!("{} of {n} you can name", rows.len())
    };
    let row = |(i, r): (usize, &super::shortcuts::Declared)| {
        let on = i == c.cursor;
        let row = vec![
            cursor::focus_mark(kit, on),
            number(kit, &(i + 1).to_string(), true, 16.0),
            line_of(kit, &r.name, on, false, 1).weighted(1.0, true),
            kit.label(&r.kind, true),
        ];
        Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.px(LINE), INFINITY),
            Modifier::Press(Press::new(name(DECLARE, i)).caption(format!("Declare {}", r.name))),
        ])
    };
    let rows = rows.iter().enumerate().map(row).collect();
    let mut out = Vec::new();
    out.extend(told.then(|| kit.label(&how, true)));
    out.push(Node::column(0, Bias::START, rows).outside(vec![Modifier::FillMaxWidth]));
    out
}

/// `ResolveStrip`: Shift Q while a written link stands: by hand, or each written link as it is written.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn resolve_strip(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, l, n) = (v.kit, v.layout(), v.state().chain.len());
    if !v.duels.choice.resolve_strip || n == 0 {
        return;
    }
    let hand = l.pile(l.bottom, PileKind::Hand).unwrap_or(l.field);
    let by = |what: &str, words: &str, key: Option<&str>, strong| {
        chip(kit, format!("{STRIP}{what}"), words, key, strong, false)
    };
    let row = vec![
        kit.label(&format!("Resolve the whole chain ({n})"), false).weighted(1.0, true),
        by("hand", "By hand", Some("Enter"), true),
        by("shortcut", "By Shortcut", key_of(DeskAction::DuelShortcut).as_deref(), false),
        by("cancel", "Cancel", Some("Esc"), false),
    ];
    let (x, y) = (kit.px(8.0), kit.px(4.0));
    let top = (hand.top - if is_phone(v) { 64.0 } else { 48.0 }).max(0.0);
    let strip = Node::row(kit.px(6.0), Bias::CENTER, row).outside(vec![
        Modifier::Width(kit.px(l.field.width)),
        over(kit),
        Modifier::Named("duel:resolve".into()),
        Modifier::Press(Press::hold()),
        Modifier::Padding(x, y, x, y),
    ]);
    out.put(WINDOW_Z, (l.field.left, top), strip);
}

/// What is pressed in the window, or on the strip. Whether it was any of it.
pub(super) fn chose(app: &App, duels: &mut Duels, pressed: &str) -> bool {
    if let Some(what) = pressed.strip_prefix(STRIP) {
        match what {
            "hand" => {
                duels.resolve_by_hand(app);
            }
            "shortcut" => {
                duels.resolve_by_shortcut(app, true);
            }
            _ => duels.choice.resolve_strip = false,
        }
        return true;
    }
    let Some(what) = pressed.strip_prefix(WINDOW) else { return false };
    let at = |prefix: &str| what.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok());
    let index = |i: usize| i32::try_from(i).unwrap_or(i32::MAX);
    if what == BACK {
        duels.choice_back(app);
    } else if what == ENTER {
        duels.confirm_choice(app);
    } else if let Some(i) = at(ANSWER) {
        duels.stand_on(i);
        duels.answer_choice(app, &[index(i)]);
    } else if let Some(i) = at(PICK) {
        press_cell(duels, i);
    } else if let Some(i) = at(LET_GO) {
        duels.toggle_pick(index(i));
    } else if let Some(word) = what.strip_prefix(POSITION) {
        let position = CardPosition::ENTRIES.iter().copied().find(|p| position_glyphs::word(*p) == word);
        if let Some(position) = position {
            duels.choose_position(app, position);
        }
    } else if let Some(i) = at(ROW) {
        duels.stand_on(i);
    } else if let Some((i, by)) = at(EARLIER).map(|i| (i, -1)).or_else(|| at(LATER).map(|i| (i, 1))) {
        duels.stand_on(i);
        duels.move_order(by);
    } else if let Some(i) = at(DECLARE) {
        duels.declare(app, i);
    }
    true
}

/// A cell pressed, by its first candidate: the next of its copies is taken, or its last let go.
fn press_cell(duels: &mut Duels, first: usize) {
    let index = |i: usize| i32::try_from(i).unwrap_or(i32::MAX);
    let (Some(c), Some(s)) = (duels.choosing(), duels.state()) else { return };
    let Some(q) = c.cards() else { return };
    let groups = shortcut_window::groups(q, s, c.chooser());
    let Some(group) = groups.iter().find(|g| g.indices.contains(&first)) else { return };
    let hidden = matches!(&group.place, Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra));
    let code = |i: usize| q.among.get(i).and_then(|uid| s.card(*uid)).map(|card| card.code);
    let copies: Vec<i32> = if hidden {
        group.indices.iter().copied().filter(|i| code(*i) == code(first)).map(index).collect()
    } else {
        vec![index(first)]
    };
    let still = fx_engine::still_legal(q, &c.picks);
    let taken = |i: &&i32| c.picks.contains(*i);
    let offered = copies.iter().any(|i| c.picks.contains(i) || still.contains(i));
    let next = copies.iter().find(|i| !taken(i)).filter(|_| offered || q.max == 1);
    if let Some(i) = next.or_else(|| copies.iter().rfind(taken)).copied() {
        duels.toggle_pick(i);
    }
}
