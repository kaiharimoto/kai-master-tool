//! The duel's keys (`DuelWiring.kt`): the table is the key table's own (`desk_shortcuts`' Duelling rows), and what each row
//! does is here: the ordering strip's while it is open, the focus's, a verb on the card the keys act on, a zone's number,
//! and the rest. Esc and Back put away one layer at a time.

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::drop::{self, DropSpot, Held};
use neue_core::duel::state::ZoneKind;
use neue_core::duel::text::letters;
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskScope};
use neue_core::layout::duel_focus::{Dir, FocusSlot};

use super::at_table::Want;
use super::chrome::{VerbMenu, verb_menu};
use super::duels::{Aim, Duels};
use super::hands::attack_of;
use super::matches::ON_THE_TABLE;
use super::net::WATCHING;
use super::picks::{open_items, run_link_item, selection_verbs};
use super::scene::plays_both;
use crate::shell::App;

/// The zone a digit names, and its kind.
fn zone_of(action: DeskAction) -> Option<(ZoneKind, i32)> {
    Some(match action {
        DeskAction::DuelZone1 => (ZoneKind::Monster, 0),
        DeskAction::DuelZone2 => (ZoneKind::Monster, 1),
        DeskAction::DuelZone3 => (ZoneKind::Monster, 2),
        DeskAction::DuelZone4 => (ZoneKind::Monster, 3),
        DeskAction::DuelZone5 => (ZoneKind::Monster, 4),
        DeskAction::DuelZoneS1 => (ZoneKind::Spell, 0),
        DeskAction::DuelZoneS2 => (ZoneKind::Spell, 1),
        DeskAction::DuelZoneS3 => (ZoneKind::Spell, 2),
        DeskAction::DuelZoneS4 => (ZoneKind::Spell, 3),
        DeskAction::DuelZoneS5 => (ZoneKind::Spell, 4),
        DeskAction::DuelZoneEmzLeft => (ZoneKind::Emz, 0),
        DeskAction::DuelZoneEmzRight => (ZoneKind::Emz, 1),
        DeskAction::DuelZoneField => (ZoneKind::Field, 0),
        _ => return None,
    })
}

/// The verb a key is.
fn verb_of(action: DeskAction) -> Option<DuelVerb> {
    match action {
        DeskAction::DuelDefault => return Some(DuelVerb::Default),
        DeskAction::DuelShortcut => return Some(DuelVerb::Shortcut),
        _ => {}
    }
    letters::keys().into_iter().find(|(_, key)| *key == action).map(|(verb, _)| verb)
}

/// What a key asks of the page, past the table itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// Nothing.
    Nothing,
    /// The setup dialog.
    Setup,
    /// The log's box takes the keys.
    Chat,
}

/// Whether an action is one of the duel's own, or of the Shortcut window's over it.
pub(super) fn answers(action: DeskAction) -> bool {
    window_key(action) || in_scope(action, DeskScope::Duel) || in_scope(action, DeskScope::Replay)
}

fn in_scope(action: DeskAction, scope: DeskScope) -> bool {
    desk_shortcuts::ALL.iter().any(|row| row.action == action && row.scope == scope)
}

/// `DuelShortcuts.ACTIONS`: one of the Shortcut window's own keys. Its Undo is the table's, which takes a choice back.
fn window_key(action: DeskAction) -> bool {
    action != DeskAction::Undo && in_scope(action, DeskScope::ShortcutWindow)
}

/// `runDuel`: one of the duel's keys, on the table.
pub(super) fn run(app: &mut App, duels: &mut Duels, action: DeskAction) -> Asked {
    if action == DeskAction::DuelNew {
        return Asked::Setup;
    }
    // From the replay's step too.
    if action == DeskAction::DuelSolve {
        super::solve::open(app, duels);
        return Asked::Nothing;
    }
    if duels.replay.is_some() {
        super::replay_bar::run(app, duels, action);
        return Asked::Nothing;
    }
    let Some(s) = duels.state().cloned() else { return Asked::Nothing };
    // The Shortcut window has its own keys while it asks.
    if window_key(action) {
        duels.choice_key(app, action);
        return Asked::Nothing;
    }
    // Shift Q's strip: Enter resolves by hand, U by Shortcut, and any other key puts it away and does what it does.
    if duels.choice.resolve_strip {
        match action {
            DeskAction::DuelFocusAct | DeskAction::DuelResolveAll => {
                duels.resolve_by_hand(app);
                return Asked::Nothing;
            }
            DeskAction::DuelShortcut => {
                duels.resolve_by_shortcut(app, true);
                return Asked::Nothing;
            }
            _ => duels.choice.resolve_strip = false,
        }
    }
    if duels.ordering.is_some() && ordering(app, duels, action) {
        return Asked::Nothing;
    }
    if let Some(asked) = focus(app, duels, action) {
        return asked;
    }
    if let Some(verb) = verb_of(action) {
        verb_key(app, duels, verb);
        return Asked::Nothing;
    }
    if let Some((kind, index)) = zone_of(action) {
        zone_key(app, duels, kind, index);
        return Asked::Nothing;
    }
    let bottom = duels.bottom;
    match action {
        DeskAction::DuelDraw => {
            duels.act(app, &[DuelAction::Draw(action::Draw { seat: bottom, n: 1 })], Some(bottom));
        }
        DeskAction::DuelShuffle => {
            duels.shuffle(app, bottom);
        }
        DeskAction::DuelNextPhase => {
            let end = s.phase == DuelPhase::End;
            duels.go_phase(app, (!end).then(|| s.phase.next()), end);
        }
        DeskAction::DuelEndTurn => {
            duels.go_phase(app, None, true);
        }
        // A match of Ai's is watched: no press in the pad would be taken, so it does not open.
        DeskAction::DuelLp if duels.spectating() => duels.refuse(ON_THE_TABLE),
        DeskAction::DuelLp if duels.watching() => duels.refuse(WATCHING),
        DeskAction::DuelLp => duels.lp_pad = if duels.lp_pad.is_none() { Some(bottom) } else { None },
        DeskAction::DuelThink => {
            let on = !s.thinking.0.contains(&bottom);
            duels.act(app, &[DuelAction::Thinking(action::Thinking { seat: bottom, on })], Some(bottom));
        }
        DeskAction::DuelCommand => duels.open_spotlight("", Mode::Typing),
        // What was picked of Ai's question is sent before the box is written in.
        DeskAction::DuelChat if duels.answer_picked(app) => {}
        DeskAction::DuelChat => return Asked::Chat,
        DeskAction::DuelAiAnswer => duels.cue_by_key(app, false),
        DeskAction::DuelAiCatchUp => duels.cue_by_key(app, true),
        DeskAction::DuelPass => {
            duels.pass(app);
        }
        DeskAction::DuelSides => app.update_settings(|s| s.duel.two_sided = !s.duel.two_sided),
        DeskAction::DuelSwap => duels.swap(app),
        DeskAction::DuelFacing => app.update_settings(|s| s.duel.facing = !s.duel.facing),
        DeskAction::DuelResolve => {
            duels.resolve_chain(app, false);
        }
        DeskAction::DuelResolveAll => {
            duels.resolve_all(app);
        }
        DeskAction::DuelSelect => {
            duels.select_focused(app);
        }
        DeskAction::DuelRoll => {
            // The other's, once one's own have been thrown, where they are this person's or this screen's to throw.
            let both = plays_both(app, duels);
            let waits = duels.state().and_then(|s| s.opening.clone());
            let owed =
                |seat: &i32| waits.as_ref().is_some_and(|o| o.waits_on(*seat)) && duels.may_roll(app, *seat, both);
            let seat = [bottom, 1 - bottom].into_iter().find(owed).unwrap_or(bottom);
            duels.throw_dice(app, seat, None);
        }
        DeskAction::DuelStow => {
            duels.stow_chance(app, duels.bottom, None);
        }
        DeskAction::DuelVoice => duels.voice_toggle(app),
        _ => {}
    }
    Asked::Nothing
}

/// A zone's key: an answer to Ai's question, the card the keys have put there, or the card just placed put there instead.
fn zone_key(app: &mut App, duels: &mut Duels, kind: ZoneKind, index: i32) {
    let placing = duels.placed.filter(|p| duels.now() < p.until);
    // While Ai's question stands in the log a digit answers it, unless a card was just placed.
    if placing.is_none() && digit_of(kind, index).is_some_and(|n| duels.answer_digit(app, n)) {
        return;
    }
    if placing.is_none() && duels.by_keys() {
        if let Some(uid) = duels.key_target(app) {
            place_by_key(app, duels, uid, kind, index);
        }
        return;
    }
    // Shift and a number is a Spell & Trap Zone; a plain number is the zone of the kind just placed in.
    let spell = kind == ZoneKind::Monster && duels.placed.is_some_and(|p| p.kind == ZoneKind::Spell);
    duels.replace(app, if spell { ZoneKind::Spell } else { kind }, index);
}

/// The digit that chooses a zone, of those that choose an answer too.
fn digit_of(kind: ZoneKind, index: i32) -> Option<usize> {
    let index = usize::try_from(index).ok()?;
    match kind {
        ZoneKind::Monster => Some(index + 1),
        ZoneKind::Emz => (index == 0).then_some(6),
        _ => None,
    }
}

/// A verb's key: every card selected where the pointer's card is one of them, else the card the keys act on.
fn verb_key(app: &App, duels: &mut Duels, verb: DuelVerb) {
    let among = duels.by_keys() || duels.hovered.is_none_or(|u| duels.selection.contains(&u));
    if duels.selection.len() > 1 && among && verb != DuelVerb::Attack {
        duels.verb_all(app, verb, None);
        return;
    }
    let Some(uid) = duels.key_target(app) else { return };
    let Some(s) = duels.state().cloned().filter(|s| s.card(uid).is_some()) else { return };
    let open = duels.strip.is_some_and(
        |(seat, kind)| matches!(s.place_of(uid), Some(Place::Pile(p)) if p.seat == seat && p.kind == kind),
    );
    let mine = s.solo || duels.seat_for(uid) == duels.bottom || (open && plays_both(app, duels));
    if verb == DuelVerb::Target || (verb == DuelVerb::Default && !mine) {
        let seat = Some(duels.bottom);
        duels.verb(app, uid, DuelVerb::Target, Aim { seat, ..Aim::default() });
    } else {
        duels.verb(app, uid, verb, Aim::default());
    }
}

/// `dismissDuel`: one layer put away, from the top. Whether there was one.
pub(super) fn dismiss(app: &App, duels: &mut Duels) -> bool {
    let d = duels;
    // The Spotlight stands over everything on the table.
    if d.spot.open.is_some() {
        d.close_spotlight();
        return true;
    }
    // The Shortcut window: its field, then an open pile, then one choice back, then the whole use let go.
    if d.choosing().is_some() {
        d.choice_back(app);
        return true;
    }
    if std::mem::take(&mut d.choice.resolve_strip) {
        return true;
    }
    if d.lp_pad.take().is_some()
        || d.ordering.take().is_some()
        || d.chain_menu.take().is_some()
        || d.link_target.take().is_some()
        || d.sel_cursor.take().is_some()
        || d.attaching.take().is_some()
        || d.attacking.take().is_some()
        || d.drawer.take().is_some()
    {
        return true;
    }
    if d.verbs_shown() && d.verb_cursor.is_some() {
        d.show_verbs(false);
    } else if d.strip.is_some() {
        d.close_strip();
    } else if d.picked.take().is_some() {
    } else if d.verbs_shown() {
        d.show_verbs(false);
    } else if d.matches.running() {
        // A match watched: Esc is Stop while it runs, then the way back to the person's own duel.
        d.matches.stop();
    } else if d.spectating() {
        d.close_match();
    } else if d.answers_here(app) {
        // Ai thinking at the table, and the moves it was playing out with it.
        d.ai.wants.push(Want::Stop);
        if d.plays_out() {
            d.stop_playing();
        }
    } else if d.plays_out() {
        d.stop_playing();
    } else if !d.selection.is_empty() || d.selecting {
        d.clear_selection();
    } else if d.replay.is_some() {
        d.close_replay();
    } else if d.focus().is_some() {
        d.clear_focus();
    } else {
        return false;
    }
    true
}

/// Whether Esc or Back would put anything of the table away.
pub(super) fn dismisses(app: &App, d: &Duels) -> bool {
    d.spot.open.is_some()
        || d.choosing().is_some()
        || d.choice.resolve_strip
        || d.lp_pad.is_some()
        || d.ordering.is_some()
        || d.chain_menu.is_some()
        || d.link_target.is_some()
        || d.sel_cursor.is_some()
        || d.attaching.is_some()
        || d.attacking.is_some()
        || d.drawer.is_some()
        || d.verbs_shown()
        || d.strip.is_some()
        || d.picked.is_some()
        || d.spectating()
        || d.answers_here(app)
        || d.plays_out()
        || !d.selection.is_empty()
        || d.selecting
        || d.replay.is_some()
        || d.focus().is_some()
}

fn moved(at: usize, back: bool, n: usize) -> usize {
    if back { at.saturating_sub(1) } else { (at + 1).min(n.saturating_sub(1)) }
}

/// `runFocus`: the focus's keys: the arrows, a row's ends, Enter, Shift Enter and the coordinates; none for any other.
fn focus(app: &mut App, d: &mut Duels, action: DeskAction) -> Option<Asked> {
    let up = action == DeskAction::DuelFocusUp;
    let down = action == DeskAction::DuelFocusDown;
    let across = matches!(action, DeskAction::DuelFocusLeft | DeskAction::DuelFocusRight);
    if up || down {
        let items = open_items(d).map(|(_, items)| items).unwrap_or_default();
        if !items.is_empty() {
            d.chain_cursor = moved(d.chain_cursor, up, items.len());
            return Some(Asked::Nothing);
        }
    }
    if (up || down || across)
        && d.selection.len() > 1
        && let Some(at) = d.sel_cursor
    {
        let n = selection_verbs(app, d).len();
        if n > 0 {
            d.sel_cursor = Some(moved(at, up || action == DeskAction::DuelFocusLeft, n));
        }
        return Some(Asked::Nothing);
    }
    match action {
        DeskAction::DuelFocusUp | DeskAction::DuelFocusDown => match d.verb_cursor.filter(|_| d.verbs_shown()) {
            Some(at) => match menu(app, d) {
                None => d.show_verbs(false),
                Some(menu) => d.verb_cursor = Some(moved(at, up, menu.size())),
            },
            None => d.walk(app, if up { Dir::Up } else { Dir::Down }),
        },
        DeskAction::DuelFocusLeft => d.walk(app, Dir::Left),
        DeskAction::DuelFocusRight => d.walk(app, Dir::Right),
        DeskAction::DuelFocusRowStart => d.walk_row(app, false),
        DeskAction::DuelFocusRowEnd => d.walk_row(app, true),
        DeskAction::DuelFocusAct => return Some(enter(app, d)),
        DeskAction::DuelPick => pick(app, d),
        DeskAction::DuelCoordinates => app.update_settings(|s| s.duel.coordinates = !s.duel.coordinates),
        _ => return None,
    }
    Some(Asked::Nothing)
}

/// The verbs the menu beside the card read lists.
fn menu(app: &App, d: &Duels) -> Option<VerbMenu> {
    verb_menu(app, d, d.inspected?, plays_both(app, d))
}

/// `spotAt`: where a card put down at a slot of the grid lands, as a drop there would.
pub(super) fn spot_of(d: &Duels, slot: FocusSlot, uid: i32) -> DropSpot {
    match slot {
        FocusSlot::Zone(z) if z.kind == ZoneKind::Emz => DropSpot::Zone(Zone { seat: d.seat_for(uid), ..z }),
        FocusSlot::Zone(z) => DropSpot::Zone(z),
        FocusSlot::Pile(seat, kind) | FocusSlot::PileCard(seat, kind, _) => DropSpot::Pile(seat, kind, None),
        FocusSlot::HandCard(seat, index) => DropSpot::Hand(seat, index),
        FocusSlot::Link(_) => DropSpot::Chain,
    }
}

/// `enterOnFocus`: Enter: the item chosen in a menu; an attack, an attach or an aim waiting, made here; the card picked up put
/// down here; a pile opened on its first card; a card's verbs as a menu. With no focus, the log's box.
#[allow(clippy::too_many_lines)] // Kotlin's one `when`, in its order.
fn enter(app: &mut App, d: &mut Duels) -> Asked {
    let Some(s) = d.state().cloned() else { return Asked::Nothing };
    if let Some((i, items)) = open_items(d) {
        match items.get(d.chain_cursor) {
            Some(item) => run_link_item(app, d, i, *item),
            None => d.chain_menu = None,
        }
        return Asked::Nothing;
    }
    if let Some(at) = d.sel_cursor.filter(|_| d.selection.len() > 1) {
        let verb = selection_verbs(app, d).get(at).copied();
        d.sel_cursor = None;
        if let Some(verb) = verb {
            d.verb_all(app, verb, None);
        }
        return Asked::Nothing;
    }
    let Some(focus) = d.focus().filter(|_| d.by_keys()) else { return Asked::Chat };
    if let Some(at) = d.verb_cursor.filter(|_| d.verbs_shown()) {
        match menu(app, d) {
            None => d.show_verbs(false),
            Some(menu) => run_verb_item(app, d, &menu, at),
        }
        return Asked::Nothing;
    }
    let say = |app: &mut App, words: &str| app.note(words);
    let uid = d.focus_uid(app);
    if let Some(from) = d.link_target {
        match uid.filter(|u| *u != from && !matches!(focus, FocusSlot::Link(_))) {
            Some(uid) => {
                d.target_from_link(app, uid);
            }
            None => say(app, "Walk to the card it targets, then Enter. Esc to stop."),
        }
    } else if let FocusSlot::Link(i) = focus {
        if !s.chain.is_empty() {
            d.chain_menu = Some(usize::try_from(i).unwrap_or(0).min(s.chain.len() - 1));
            d.chain_cursor = 0;
            d.chain_menu_by_hold = false;
        }
    } else if let Some(attacker) = d.attacking {
        let intent = drop::intent(&s, attacker, Some(spot_of(d, focus, attacker)), &d.pool(app), Held::default());
        match intent.ok().as_ref().and_then(attack_of).map(|a| a.target) {
            Some(target) => {
                d.attack(app, target);
            }
            None => say(app, "Not something to attack: their monster, or their hand to attack directly. Esc to stop."),
        }
    } else if let Some(card) = d.attaching {
        match uid.filter(|u| *u != card && matches!(focus, FocusSlot::Zone(_))) {
            Some(host) => {
                d.verb(app, card, DuelVerb::Attach, Aim { host: Some(host), ..Aim::default() });
            }
            None => say(app, "Walk to the monster it goes under, then Enter. Esc to stop."),
        }
    } else if let Some(card) = d.picked {
        put_down(app, d, card, focus);
    } else if let FocusSlot::Pile(seat, kind) = focus {
        if d.strip != Some((seat, kind)) {
            d.open_pile(seat, kind);
        }
        if s.seat(seat).is_ok_and(|st| !st.pile(kind).is_empty()) {
            d.focus_on(app, Some(FocusSlot::PileCard(seat, kind, 0)));
        }
    } else if let Some(uid) = uid {
        d.inspected = Some(uid);
        if d.selection.len() > 1 && d.selection.contains(&uid) {
            d.show_verbs(false);
            d.sel_cursor = Some(0);
        } else {
            d.selection = vec![uid];
            d.show_verbs(true);
            d.verb_cursor = Some(0);
        }
    } else {
        say(app, "Empty. Shift Enter picks a card up; Enter here puts it down.");
    }
    Asked::Nothing
}

/// A screen reader's press on a place of the table: the arrows are put there, and Enter does what it does there.
pub(super) fn enter_at(app: &mut App, d: &mut Duels, slot: FocusSlot) {
    // It asked for the card, not for the verb or the link a menu open now stands on.
    d.show_verbs(false);
    d.chain_menu = None;
    d.sel_cursor = None;
    d.focus_on(app, Some(slot));
    enter(app, d);
}

/// The card picked up put down at the focus.
fn put_down(app: &mut App, d: &mut Duels, card: i32, focus: FocusSlot) {
    let Some(s) = d.state().cloned() else { return };
    if s.card(card).is_none() {
        d.picked = None;
        return;
    }
    let spot = Some(spot_of(d, focus, card));
    let held = Held { actor: d.drag_actor(), unseen: !d.picked_shown && !d.shows(app, card), ..Held::default() };
    let intent = drop::intent(&s, card, spot, &d.pool(app), held).unwrap_or_default();
    if intent.none() {
        app.note("Nothing to do with it there");
    } else if d.act(app, &intent.actions, Some(d.seat_for(card))) {
        d.picked = None;
        d.inspected = Some(card);
    }
}

/// `runVerbItem`: a verb of the menu, or past them all, the card pointed at.
pub(super) fn run_verb_item(app: &App, d: &mut Duels, menu: &VerbMenu, at: usize) {
    d.show_verbs(false);
    match menu.verbs.get(at) {
        None => {
            let kind = action::PING_LOOK.to_string();
            d.do_one(app, DuelAction::Ping(action::Ping { seat: d.bottom, kind, uid: Some(menu.uid), place: None }));
        }
        Some(DuelVerb::Target) if !menu.mine => {
            let seat = Some(d.bottom);
            d.verb(app, menu.uid, DuelVerb::Target, Aim { seat, ..Aim::default() });
        }
        Some(verb) => {
            d.verb(app, menu.uid, *verb, Aim::default());
        }
    }
    if d.selecting {
        d.clear_selection();
    }
}

/// `pickFocus`: the focused card picked up, or put back.
fn pick(app: &mut App, d: &mut Duels) {
    if !d.by_keys() {
        d.walk(app, Dir::Up);
        return;
    }
    let Some(uid) = d.focus_uid(app) else {
        app.note("Nothing here to pick up");
        return;
    };
    d.show_verbs(false);
    d.picked_shown = d.shows(app, uid);
    d.picked = if d.picked == Some(uid) { None } else { Some(uid) };
}

/// `placeByKey`: the focused card into the zone a number names.
fn place_by_key(app: &mut App, d: &mut Duels, uid: i32, kind: ZoneKind, index: i32) {
    let Some(s) = d.state().cloned() else { return };
    let seat = d.seat_for(uid);
    if !s.solo && seat != d.bottom {
        app.note("That card is the other seat's");
        return;
    }
    if matches!(s.place_of(uid), Some(Place::Zone(_))) {
        let spot = Some(DropSpot::Zone(Zone { seat, kind, index }));
        let held = Held { unseen: !d.shows(app, uid), ..Held::default() };
        let intent = drop::intent(&s, uid, spot, &d.pool(app), held).unwrap_or_default();
        if intent.none() {
            app.note("Nothing to do with it there");
        } else {
            d.act(app, &intent.actions, Some(seat));
        }
        return;
    }
    let pool = d.pool(app);
    let wants = verbs::zone_kind(&s, seat, uid, d.default_verb(app, uid, seat), &pool);
    let spell = kind == ZoneKind::Monster && wants == Some(ZoneKind::Spell);
    let zone = Some(Zone { seat, kind: if spell { ZoneKind::Spell } else { kind }, index });
    d.verb(app, uid, DuelVerb::Default, Aim { zone, ..Aim::default() });
}

/// `runOrdering`: the ordering strip's keys while it is open. False for a key it leaves alone.
fn ordering(app: &App, d: &mut Duels, action: DeskAction) -> bool {
    match action {
        DeskAction::DuelFocusLeft | DeskAction::DuelFocusUp => d.order_cursor(-1),
        DeskAction::DuelFocusRight | DeskAction::DuelFocusDown => d.order_cursor(1),
        DeskAction::DuelFocusRowStart => d.order_cursor(-1000),
        DeskAction::DuelFocusRowEnd => d.order_cursor(1000),
        DeskAction::DuelOrderEarlier => d.order_move(-1, None),
        DeskAction::DuelOrderLater => d.order_move(1, None),
        DeskAction::DuelFocusAct => {
            d.commit_ordering(app);
        }
        DeskAction::DuelDeckTop => d.order_to(false),
        DeskAction::DuelDeckBottom => d.order_to(true),
        DeskAction::DuelDeckShuffle => {
            d.order_shuffle(app);
        }
        DeskAction::DuelReveal => {
            d.order_random(app);
        }
        _ => return false,
    }
    true
}
