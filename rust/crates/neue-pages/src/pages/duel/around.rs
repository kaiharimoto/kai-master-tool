//! What stands round the table (`DuelPlayArea.kt`, `DuelPage.kt`): the card and the log beside it, the same as drawers where
//! the window is narrow, the other seat's ask and the duel's end over its top edge, the opening roll, and the page before
//! there is a duel.

use neue_core::duel::action::DuelAction;
use neue_core::duel::log::DuelEntry;
use neue_core::duel::record::duel_results;
use neue_core::duel::text::{hand_words, words};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::clear_of;
use neue_core::layout::duel_layout::DuelSpot;
use neue_core::layout::slot::Slot;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;

use super::bar::{NEW, REPLAYS};
use super::chrome::{action, glyph, key_of, over};
use super::duels::{Drawer, Duels};
use super::shortcut_window;
use super::table::{Layers, View, line_of};
use super::{log, online, rails};
use crate::parts;
use crate::shell::App;

pub(super) const TAB: &str = "duel:tab:";
pub(super) const SHUT: &str = "duel:drawer:close";
pub(super) const VEIL: &str = "duel:drawer:veil";
pub(super) const TEST: &str = "duel:test";
pub(super) const FIRST: &str = "duel:opening:first";
pub(super) const SECOND: &str = "duel:opening:second";
/// Sits at the other seat, whose roll or choice it is.
pub(super) const ACROSS: &str = "duel:opening:across";

/// The opening roll's panel, dp: its width, the height it is taken for, and the room above a table it stands in.
const PANEL_W: f32 = 300.0;
const PANEL_H: f32 = 120.0;
const PANEL_ROOM: f32 = 170.0;
/// Over the arrows, and under the dice that roll across it.
const PANEL_Z: f32 = super::dice::DICE_Z - 1.0;
/// How near the table's edge the panel may stand, dp.
const EDGE: f32 = 4.0;
/// Where the words of the rows over the table begin, dp.
const IN_LINE: f32 = 12.0;
/// The log in a drawer, dp.
const LOG_DRAWER: f32 = 480.0;

/// The page before there is a duel.
pub(super) fn empty(kit: &Kit, app: &App) -> Node {
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let first = ActionStyle { primary: true, ..ActionStyle::default() };
    let row = vec![
        action(kit, REPLAYS, "Replays", opens, None),
        action(kit, NEW, "Set up a duel", opens, None),
        action(kit, TEST, "Test hand", first, None),
    ];
    let does = if kit.touch { "tap it for what it can do" } else { "right-click it" };
    let about = format!(
        "Shuffle a deck and draw: one player's table to test a deck, or two to duel across a table. Every card moves by \
         hand \u{2014} drag it, {does}, or type what you would say."
    );
    let said = parts::empty(kit, "No duel yet.", &about, Some(kit.across(0, row).with(kit.flush_start())));
    parts::empty_scrolls(kit, app, said)
}

/// What takes the cover off.
pub(super) const COVER: &str = "duel:cover";

/// Whose turn it is to look, and what takes the cover off: read on it, and told to a listener as the table turns.
pub(super) fn cover_words(duels: &Duels, touch: bool) -> [String; 2] {
    let next = usize::try_from(duels.bottom).ok().and_then(|at| duels.shown()?.header.seats.get(at));
    let who = next.map_or("", |seat| seat.name.as_str());
    let does = if touch { "Tap" } else { "Press Enter, or click," };
    [format!("{who}\u{2019}s turn to look."), format!("{does} when you are the only one here.")]
}

/// The table between two people at one screen: whose look it is, over everything of the duel, and nothing of it said.
pub(super) fn cover(kit: &Kit, duels: &Duels, size: (i32, i32)) -> Node {
    let [who, does] = cover_words(duels, kit.touch);
    let said = parts::empty(kit, &who, &does, None);
    Node::stack((Bias::CENTER, Bias::CENTER), vec![said]).outside(vec![
        Modifier::Width(size.0),
        Modifier::Height(size.1),
        Modifier::Press(Press::labelled(COVER, "Show the table")),
    ])
}

/// Everything round the table, over it, in the order it stands: each with its corner in pixels of the table's own room.
pub(super) fn round(v: &View<'_>, (width, height): (i32, i32), log_tab: bool) -> Vec<((i32, i32), Node)> {
    let (kit, l) = (v.kit, v.layout());
    let viewer = if let [one] = v.scene.viewers.as_slice() { Some(*one) } else { None };
    let boxed = |b: &Slot| ((kit.px(b.left), kit.px(b.top)), (kit.px(b.width), kit.px(b.height)));
    // How much of what ends `foot` pixels down the soft keyboard stands over.
    let covered = |foot: i32| v.app.ime - (height - foot);
    let mut out = Vec::new();
    // What is read beside the table is not drawn under a question that stands there, nor beside it where it is put away.
    let asked = shortcut_window::beside_the_table(v.app, v.duels);
    let shown = v.app.settings().duel.log_shown;
    if let Some((at, (w, h))) = l.inspector.as_ref().filter(|_| !asked).map(boxed) {
        let covered = covered(at.1 + h);
        out.push((at, if l.log_in_inspector { tabbed(v, viewer, (w, h), (log_tab, covered)) } else { card(v, w, h) }));
    }
    if let Some((at, size)) = l.log.as_ref().filter(|_| shown).map(boxed) {
        out.push((at, log::rail(v, viewer, size, covered(at.1 + size.1))));
    }
    waited_for(v, height, &mut out);
    // Over all of these: what the table waits on is read again once the drawer is closed, and never lies over its Close.
    if let Some(drawer) = v.duels.drawer.filter(|_| l.drawers) {
        out.push(((0, 0), drawn_out(v, viewer, (width, height), drawer)));
    }
    out
}

/// Whether who moves the cards is still to be said (IMPROVEMENTS 111): at a person's own table for one, as it was dealt, until a card of it
/// is moved, and again where that is undone. Not where written effects play themselves, for there it is not so.
pub(super) fn to_be_moved(app: &App, duels: &Duels) -> bool {
    let own = duels.replay.is_none() && duels.origin.is_none() && !duels.networked() && !duels.looks_on();
    let moved = |e: &DuelEntry| matches!(e.action, DuelAction::Move(_) | DuelAction::Token(_));
    let game = duels.game.as_ref().filter(|_| own && !app.settings().duel.auto_effects);
    game.is_some_and(|g| g.header.solo && g.header.start.is_none() && !g.played().iter().any(moved))
}

/// What is said first beside a table for one, where no card is read beside it: over the table, or else before its first row, where that row
/// begins further in than the others. None where the words have room in neither.
fn said_first(v: &View<'_>) -> Option<((i32, i32), Node)> {
    let (kit, l) = (v.kit, v.layout());
    let least = |of: &mut dyn Iterator<Item = f32>| of.fold(f32::INFINITY, f32::min);
    let top = least(&mut l.spots.iter().map(|(_, slot)| slot.top));
    let under = least(&mut l.spots.iter().map(|(_, slot)| slot.top).filter(|t| *t > top));
    let first = least(&mut l.spots.iter().filter(|(_, slot)| slot.top <= top).map(|(_, slot)| slot.left));
    let (edge, high) = (IN_LINE, top - rails::BAND_TOP);
    let over = Slot { left: edge, top: rails::BAND_TOP, width: l.width - 2.0 * edge, height: high };
    let left = l.field.left.max(edge);
    let before = Slot { left, top, width: first - left - 2.0 * EDGE, height: under - top };
    let rooms = [over, before].into_iter().filter(|room| room.width > 0.0 && room.height.is_finite());
    // Large letters give way where there is little room, down to their own size, as they do over an empty part of a deck.
    let own = kit.text_scale.max(1.0);
    let sizes = (0..=8).map(|step| own - (own - 1.0) * step as f32 / 8.0);
    sizes.flat_map(|scale| rooms.clone().map(move |room| (scale, room))).find_map(|(scale, room)| {
        let wide = kit.px(room.width);
        let said = kit.clone().with_text(scale).words(rails::YOU_MOVE, false, false);
        let said = said.outside(vec![Modifier::Width(wide)]);
        let most = neue_kit::layout::Constraints::up_to(wide, INFINITY);
        let high = neue_kit::layout::measure(&said, most).bounds.height;
        (high <= kit.px(room.height)).then(|| ((kit.px(room.left), kit.px(room.top)), said))
    })
}

/// What the table waits on, over its top edge.
fn waited_for(v: &View<'_>, height: i32, out: &mut Vec<((i32, i32), Node)>) {
    let (kit, l) = (v.kit, v.layout());
    let at = (kit.px(l.field.left), kit.px(rails::BAND_TOP));
    let across = kit.px(l.phases.right() - l.field.left);
    // What a networked table waits on, over its top edge: never a row that pushes the cards down. The other seat's ask
    // stands over it, as Kotlin has them.
    if !v.app.builder.form.phone() {
        out.extend(online::bar(kit, v.duels, across, true).map(|node| (at, node)));
    }
    // A replay neither asks nor ends.
    if v.duels.replay.is_some() {
        return;
    }
    if !v.duels.spectating() {
        out.extend(rails::proposal(kit, v.duels, v.state(), across).map(|node| (at, node)));
    }
    // Upright on a phone a card's moves come as high as these words, and the first of them is the way to read it.
    let moves = v.layout().drawers && v.duels.verbs_shown() && v.duels.inspected.is_some();
    if l.inspector.is_none() && !moves && to_be_moved(v.app, v.duels) {
        out.extend(said_first(v));
    }
    let end = v.duels.ended_here().or_else(|| duel_results::ending(v.state()));
    if let Some(end) = end.filter(|_| !moves) {
        out.push((at, rails::over_bar(kit, (v.duels, v.app), v.state(), end, (across, height))));
    }
}

fn card(v: &View<'_>, width: i32, height: i32) -> Node {
    rails::inspector(v, width, Some(height)).outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

/// The one rail there is room for: the card read, or the log with the soft keyboard over `covered` pixels of its foot.
fn tabbed(v: &View<'_>, viewer: Option<i32>, (width, height): (i32, i32), (log_tab, covered): (bool, i32)) -> Node {
    let kit = v.kit;
    let tabs = ["Card", "Log"].into_iter().enumerate().map(|(i, words)| {
        let on = (i == 1) == log_tab;
        let word = kit.chosen_word(words, on, on).pressing(Press::new(format!("{TAB}{i}")));
        Node::row(0, Bias::CENTER, vec![word])
    });
    let (start, top) = (kit.px(4.0), kit.px(8.0));
    let row = Node::row(0, Bias::CENTER, tabs.collect()).outside(vec![Modifier::Padding(start, top, 0, 0)]);
    let used = neue_kit::layout::measure(&row, neue_kit::layout::Constraints::up_to(INFINITY, INFINITY)).bounds.height;
    // Under a soft keyboard the log's box alone may be all there is room for.
    let boxed = log_tab && covered > 0 && height - used - covered < kit.px(log::HEADED);
    let used = if boxed { 0 } else { used };
    let rest = (height - used).max(0);
    let shown = if log_tab { log::rail(v, viewer, (width, rest), covered) } else { card(v, width, rest) };
    let parts = if boxed { vec![shown] } else { vec![row, shown] };
    Node::column(0, Bias::START, parts).outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

/// `NuDrawer` over the play area: the card or the log at its right, the rest receding behind it.
fn drawn_out(v: &View<'_>, viewer: Option<i32>, (width, height): (i32, i32), drawer: Drawer) -> Node {
    let (kit, grid) = (v.kit, tokens().grid);
    let px = |dp: i32| kit.px(dp as f32);
    let wide = kotlin_round(width as f32 * 0.85).min(px(800));
    let title = if drawer == Drawer::Card { "The card" } else { "Log" };
    let header = Node::row(
        0,
        Bias::START,
        vec![
            Node::column(0, Bias::START, vec![kit.label(title, false)]).weighted(1.0, true),
            glyph(kit, SHUT, "\u{d7}", "Close", None),
        ],
    )
    .outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Padding(px(grid.margin), px(grid.margin), px(grid.unit * 2), px(grid.line)),
    ]);
    let inside = match drawer {
        // A long text runs past a phone's foot: the drawer is scrolled to its end (B1033).
        Drawer::Card => rails::inspector(v, wide, None)
            .outside(vec![
                Modifier::Named(rails::READ.into()),
                Modifier::FillMaxWidth,
                Modifier::VerticalScrolled(0, v.app.scrolled(rails::READ)),
            ])
            .weighted(1.0, true),
        Drawer::Log => {
            let head =
                neue_kit::layout::measure(&header, neue_kit::layout::Constraints::up_to(wide, height)).bounds.height;
            let log = kit.px(LOG_DRAWER);
            log::rail(v, viewer, (wide, log), v.app.ime - (height - head - log))
        }
    };
    let sheet = Node::column(0, Bias::START, vec![header, inside]).outside(vec![
        Modifier::Press(Press::hold()),
        Modifier::Width(wide),
        Modifier::Height(height),
    ]);
    let sheet = sheet.is(Is::a(What::Dialog).called(title));
    // A card is read on plain paper: over the table its words stood among other words, and pictures among pictures.
    let ground = match drawer {
        Drawer::Card => Ground::Paper(kit.colors.paper),
        Drawer::Log => Ground::Veil(kit.colors.veil),
    };
    let veil = Node::space().outside(vec![
        Modifier::Press(Press::new(VEIL)),
        Modifier::Width(width),
        Modifier::Height(height),
        Modifier::Ground(ground),
    ]);
    Node::place(vec![(0, 0), (width - wide, 0)], vec![veil, sheet])
        .outside(vec![Modifier::Width(width), Modifier::Height(height)])
}

/// The way to the other seat, where this screen shows one seat's table at a time and what is waited for is the other's to do.
/// Not Kotlin's, where the Tab key alone leads there and nothing says so.
fn across(v: &View<'_>) -> Option<Node> {
    let there = v.duels.sits_at_either(v.app);
    let tip = key_of(DeskAction::DuelSwap).filter(|_| v.kit.has_keys());
    let press = Press::new(ACROSS).tip("Sit at the other seat", tip.as_deref());
    let way = || v.kit.action("Sit at the other seat", ActionStyle::default()).pressing(press);
    there.then(|| Node::row(0, Bias::START, vec![way()]).with(v.kit.flush_start()))
}

/// `OpeningPanel`: who has thrown what, and the winner's choice, once each seat's dice have come to rest: the log has the
/// numbers at once, the table lets them land first. It stands clear of where they come to rest.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn opening(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, s, l) = (v.kit, v.state(), v.layout());
    let Some(o) = s.opening.as_ref().filter(|o| !o.decided() && v.duels.replay.is_none()) else { return };
    let Some(chain) = l.get(DuelSpot::Chain) else { return };
    let (left, wide) = l.over_table(PANEL_W, EDGE);
    let above = l.spots.iter().map(|(_, b)| b.top).fold(f32::INFINITY, f32::min);
    let top = if above.is_finite() && above >= PANEL_ROOM {
        (above - PANEL_ROOM) / 2.0 + EDGE
    } else {
        (chain.center_y() - PANEL_H / 2.0).max(EDGE)
    };
    let may = |seat: i32| v.duels.may_roll(v.app, seat, v.scene.both);
    let head = if o.round > 1 { format!("Opening roll \u{b7} round {}", o.round) } else { "Opening roll".to_string() };
    let mut rows = vec![kit.label(&head, true)];
    let of = |seat: i32| usize::try_from(seat).ok().and_then(|i| o.dice.get(i)).cloned().unwrap_or_default();
    let settled = |seat: i32| !of(seat).is_empty() && !v.dice.borrow().rolling(seat);
    let both = settled(0) && settled(1);
    for seat in [1 - l.bottom, l.bottom].into_iter().filter(|seat| l.two_sided || *seat == l.bottom) {
        let words = match of(seat).as_slice() {
            [] => "To throw".to_string(),
            _ if !settled(seat) => "Rolling\u{2026}".to_string(),
            [a, b] => format!("{a} + {b} = {}", a + b),
            more => more.iter().sum::<i32>().to_string(),
        };
        let name = line_of(kit, &words::seat_name(s, seat), false, false, 1);
        let row = vec![name.outside(vec![Modifier::Width(kit.px(110.0))]), kit.label(&words, !settled(seat))];
        rows.push(Node::row(kit.px(8.0), Bias::CENTER, row));
    }
    if let Some(winner) = o.winner.filter(|_| both) {
        let name = words::seat_name(s, winner);
        rows.push(line_of(kit, &format!("{name} wins the roll: first or second?"), false, false, 2));
        rows.push(if may(winner) {
            let primary = ActionStyle { primary: true, ..ActionStyle::default() };
            let row = vec![
                action(kit, SECOND, "Go second", ActionStyle::default(), None),
                action(kit, FIRST, "Go first", primary, None),
            ];
            Node::row(kit.px(8.0), Bias::START, row).with(kit.flush_start())
        } else {
            kit.words(&format!("{name} chooses."), false, true)
        });
        rows.extend((!may(winner)).then(|| across(v)).flatten());
    } else if o.tied && both {
        let sum: i32 = of(0).iter().sum();
        rows.push(kit.words(&format!("A tie at {sum}: both throw again."), false, false));
    } else if (0..2).any(|seat| o.waits_on(seat) && may(seat)) {
        let key = key_of(DeskAction::DuelRoll).filter(|_| kit.has_keys());
        rows.push(kit.words(&hand_words::roll(kit.touch, key.as_deref()), false, true));
    } else if let Some(way) = across(v).filter(|_| settled(l.bottom) && o.waits_on(1 - l.bottom)) {
        let name = words::seat_name(s, 1 - l.bottom);
        rows.push(line_of(kit, &format!("{name} throws from the other seat."), false, true, 2));
        rows.push(way);
    }
    let (x, y) = (kit.px(12.0), kit.px(8.0));
    let panel = Node::column(kit.px(6.0), Bias::START, rows).outside(vec![
        Modifier::Width(kit.px(wide)),
        over(kit),
        Modifier::Named("duel:opening".into()),
        Modifier::Padding(x, y, x, y),
    ]);
    let high =
        neue_kit::layout::measure(&panel, neue_kit::layout::Constraints::up_to(INFINITY, INFINITY)).bounds.height;
    let want = Slot { left, top, width: wide, height: high as f32 / kit.density };
    let (from, room) = l.over_table(f32::MAX, EDGE);
    let within = Slot { left: from, top: EDGE, width: room, height: l.height - 2.0 * EDGE };
    let at = clear_of::place(want, &super::dice::come_to_rest(v), within);
    out.put(PANEL_Z, (at.left, at.top), panel);
}
