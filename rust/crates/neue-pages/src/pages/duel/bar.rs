//! The duel's row in the window's bar (`DuelBarItems`, `OwnDuelRows`) and the Table menu (`tableMenu`): how the table is
//! shown, whose seat it is, undo, the way to the command line, and full screen.

use neue_core::duel::lounge::lounge_wire::{LoungeWire, RoomSet};
use neue_core::duel::state::DuelState;
use neue_core::duel::text::words;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::duel_layout::LogPlace;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::chrome::{can_concede, key_of};
use super::duels::{Drawer, Duels};
use super::match_bar;
use super::voice::{Phase, Voice};
use crate::ai::hearing;
use crate::builder::Form;
use crate::lounge::client::Client;
use crate::shell::{App, Menu, Row};

pub(super) const NEW: &str = "duel:bar:new";
pub(super) const HAND: &str = "duel:bar:hand";
pub(super) const HAND_BEFORE: &str = "duel:bar:hand:before";
pub(super) const HAND_AFTER: &str = "duel:bar:hand:after";
const FIRST_HAND: &str = "This is the first hand";
const LAST_HAND: &str = "This is the last hand drawn";
pub(super) const REPLAYS: &str = "duel:bar:replays";
pub(super) const TABLE: &str = "duel:bar:table";
pub(super) const SEAT: &str = "duel:bar:seat";
pub(super) const UNDO: &str = "duel:bar:undo";
pub(super) const REDO: &str = "duel:bar:redo";
pub(super) const COMMAND: &str = "duel:bar:command";
pub(super) const SPEAK: &str = "hold:duel:speak";
pub(super) const LOG: &str = "duel:bar:log";
pub(super) const FULL: &str = "duel:bar:full";

/// How wide a phone lying down is that has its two rows in one, dp.
const ONE_ROW: f32 = 720.0;
/// A phone's two rows, dp: the actions, and the command line under them.
pub(super) const PHONE_ROWS: (f32, f32) = (48.0, 44.0);

fn action(kit: &Kit, words: &str, style: ActionStyle, press: Press) -> Node {
    kit.action(words, style).pressing(press)
}

fn opens() -> ActionStyle {
    ActionStyle { opens: true, ..ActionStyle::default() }
}

/// How much room the row has: short words, a phone's, and one whose last words would have none (B238).
#[derive(Debug, Clone, Copy)]
pub(super) struct Fit {
    pub narrow: bool,
    pub phone: bool,
    pub crowded: bool,
}

/// The window's width, dp, under which the command line has a row of its own under the bar and the seat and Replays are in the
/// Table menu: at a table, at another's, in a Lounge room, and beside a match watched. More as the letters are larger.
const CROWDED: [f32; 4] = [1_040.0, 1_080.0, 1_200.0, 1_560.0];

/// Whether the bar's last words would have no room in a window `width` pixels wide.
pub(super) fn crowded(kit: &Kit, duels: Option<&Duels>, width: i32) -> bool {
    let Some(d) = duels.filter(|d| d.shown().is_some() && d.replay.is_none()) else { return false };
    let least = if d.spectating() {
        CROWDED[3]
    } else if d.net.room.is_some() {
        CROWDED[2]
    } else {
        CROWDED[usize::from(d.networked())]
    };
    (width as f32 / kit.density) < least * kit.text_scale
}

/// The hands before and after the one on the table, and which it is. Only once there is a second one; then both, each in its
/// place, so that two presses in one place do one thing.
fn hands(kit: &Kit, duels: &Duels) -> Vec<Node> {
    let Some(which) = duels.which_hand() else { return Vec::new() };
    let (before, after) = duels.other_hands();
    let turn = |name: &str, words: &str, there: bool, why: &'static str| {
        let style = ActionStyle { disabled: !there, ..ActionStyle::default() };
        action(kit, words, style, Press::new(name).unless(!there, Some(why)))
    };
    vec![
        turn(HAND_BEFORE, "Previous hand", before, FIRST_HAND),
        turn(HAND_AFTER, "Next hand", after, LAST_HAND),
        kit.label(&which, true),
    ]
}

/// The row's items, in order.
pub(super) fn items(kit: &Kit, app: &App, duels: Option<&Duels>, fit: Fit) -> Vec<Node> {
    let Fit { narrow, phone, crowded } = fit;
    if duels.is_some_and(|d| d.replay.is_some()) {
        let mut row = vec![kit.label("Replay", true), Node::space().weighted(1.0, true)];
        row.extend((!phone).then(|| full_screen(kit, app)));
        return row;
    }
    let game = duels.filter(|d| d.shown().is_some());
    let new = if phone || narrow { "New" } else { "New duel" };
    let key = |a: DeskAction| key_of(a);
    let tip =
        Press::new(NEW).caption("New duel").tip("Start again with new decks", key(DeskAction::DuelNew).as_deref());
    // A table for one is a test hand: the next one is a press away. A phone has room for one of the two, and keeps New duel
    // under Table. Not Kotlin's (`docs/usability/test-hand.md`).
    let alone = game.and_then(Duels::state).is_some_and(|s| s.solo);
    let mut row = Vec::new();
    if alone {
        let tip = Press::new(HAND).tip("Shuffle the deck again and draw five", None);
        row.push(action(kit, "New hand", ActionStyle::default(), tip));
        // An upright phone has a row for the others; lying down they are here, and the two words say enough.
        let lying = app.builder.form == (Form::Phone { tall: false });
        let round = duels.filter(|_| !phone || lying).map(|d| hands(kit, d)).unwrap_or_default();
        row.extend(round.into_iter().take(if lying { 2 } else { 3 }));
    }
    if !(alone && phone) {
        row.push(action(kit, new, opens(), tip));
    }
    if !(phone || crowded) || game.is_none() {
        let tip = Press::new(REPLAYS).tip("Keep this duel, or watch one again", None);
        row.push(action(kit, "Replays", opens(), tip));
    }
    if let Some((duels, s)) = game.and_then(|d| Some((d, d.state()?))) {
        let tip = Press::new(TABLE).tip("The table: its sides, whose eyes, which way their cards face", None);
        row.push(action(kit, "Table", opens(), tip));
        // Watching a match there is no seat of the person's to sit at, and nothing of theirs to take back.
        if !phone && !crowded && !s.solo && !duels.networked() && !duels.spectating() {
            let words = format!("Seat: {}", words::seat_name(s, duels.bottom));
            let way = other_seat(app, duels);
            let press = Press::new(SEAT).caption(way).tip(way, key(DeskAction::DuelSwap).as_deref());
            row.push(action(kit, &words, ActionStyle::default(), press));
        }
        if let Some(words) = duels.own_match_words().filter(|_| !phone && !crowded) {
            row.push(super::table::line_of(kit, &words, false, true, 1));
        }
        if duels.networked() {
            let words = duels.who_is_there();
            let words = super::table::line_of(kit, &words, false, false, 1);
            // The words give way where there is little room, never the way to take a move back or the log after them.
            row.push(if phone || crowded { words.weighted(1.0, false) } else { words });
        }
        if !phone {
            row.extend(super::room::who_hears(kit, duels));
        }
        // "New hand" is longer than "New", and a phone's row holds the Log's word as well.
        if !(alone && phone) {
            row.push(Node::space().with(Modifier::Width(kit.px(16.0))));
        }
        if duels.networked() {
            let left = duels.left();
            let style = ActionStyle { disabled: left, ..ActionStyle::default() };
            let press = Press::new(UNDO).unless(left, Some("This table was left"));
            row.push(action(kit, "Ask to take back", style, press));
        } else {
            row.extend(undo_redo(kit, duels));
        }
        if phone {
            if duels.networked() {
                row.push(Node::space().weighted(1.0, true));
                row.extend(phone_log(kit, duels));
            }
        } else {
            if crowded {
                row.push(Node::space().weighted(1.0, true));
            } else if duels.spectating() {
                row.extend(match_bar::status(kit, duels));
            } else {
                row.push(command(kit, narrow).weighted(1.0, true));
                row.push(speak(kit, app, &duels.voice, 28.0));
            }
            let shown = app.settings().duel.log_shown;
            let (caption, tip) = if shown {
                ("Hide the log and the card", "Put the log and the card away: the table takes their room")
            } else {
                ("Show the log and the card", "Bring back the log and the card")
            };
            let style = ActionStyle { toggled: Some(shown), ..ActionStyle::default() };
            row.push(action(kit, "Log", style, Press::new(LOG).caption(caption).tip(tip, None)));
        }
    } else {
        row.push(Node::space().weighted(1.0, true));
    }
    row.extend((!phone).then(|| full_screen(kit, app)));
    row
}

fn full_screen(kit: &Kit, app: &App) -> Node {
    let (words, tip) = if app.immersive() {
        ("Leave full screen", "Back to a window")
    } else {
        ("Full screen", "The table alone, the bar out of the way")
    };
    let press = Press::new(FULL).tip(tip, key_of(DeskAction::Immersive).as_deref());
    action(kit, words, ActionStyle::default(), press)
}

fn undo_redo(kit: &Kit, duels: &Duels) -> [Node; 2] {
    let watching = duels.spectating();
    let game = duels.game.as_ref().filter(|_| !watching);
    let (undo, redo) = game.map_or((false, false), |g| (g.can_undo_move(), g.can_redo()));
    let why = |words| if watching { "Ai vs Ai is on the table" } else { words };
    let undoes = (UNDO, "Undo", undo, why("Nothing to take back"));
    [undoes, (REDO, "Redo", redo, why("Nothing to put back"))].map(|(name, words, can, why)| {
        let style = ActionStyle { disabled: !can, ..ActionStyle::default() };
        action(kit, words, style, Press::new(name).unless(!can, Some(why)))
    })
}

/// `SpotlightOpener`: a field at rest, its placeholder quiet and its key beside it.
fn command(kit: &Kit, short: bool) -> Node {
    let words = if short { "Type a command" } else { "Type a command \u{b7} s h2 m3 \u{b7} a m3 om1 \u{b7} hand" };
    let words = kit.words_line(words, true, skia_safe::textlayout::TextAlign::Left);
    let mut row = vec![words.with(Modifier::FillMaxWidth).weighted(1.0, true)];
    if kit.has_keys() {
        row.push(kit.keys("/"));
    }
    Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
        Modifier::HeightIn(kit.line(), INFINITY),
        Modifier::Press(Press {
            label: Some("Type a command".into()),
            ..Press::new(COMMAND).caption("Type a command")
        }),
    ])
}

/// `DuelMic`: the word to hold to speak a command, which says what it does while it is held; quiet where nothing hears.
pub(super) fn speak(kit: &Kit, app: &App, voice: &Voice, least: f32) -> Node {
    let fetched = hearing::fetched(app);
    let (pad, off) = (kit.px(8.0), !voice.hears() || fetched.is_some());
    let on = voice.held || voice.phase == Phase::Listening;
    let deaf = match fetched {
        Some(here) if voice.hears() => format!("Downloading the speech model \u{b7} {here}%"),
        _ => "No microphone could be found".to_string(),
    };
    let words = match voice.phase {
        _ if on => "Listening",
        Phase::Writing => "Writing",
        _ => "Speak",
    };
    let tip = match voice.phase {
        _ if off => &deaf,
        Phase::Listening => "Listening \u{b7} let go to send",
        Phase::Writing => "Writing out what you said",
        _ => "Hold to speak a command",
    };
    let mut row = vec![super::table::line_of(kit, words, on, off, 1)];
    if on {
        row.push(kit.label(&format!("{} %", voice.percent()), true));
    }
    let hold = key_of(DeskAction::DuelVoice).map(|k| format!("Hold {k}"));
    let press = Press::new(SPEAK).caption("Hold to speak").tip(tip, hold.as_deref());
    Node::row(kit.px(6.0), Bias::CENTER, row).outside(vec![
        Modifier::HeightIn(kit.px(least), INFINITY),
        Modifier::Press(press.unless(off, Some(&deaf))),
        Modifier::Padding(pad, 0, pad, 0),
    ])
}

/// `PhoneLog`: a phone's Log; beside the table it is there already, and the word would do nothing.
fn phone_log(kit: &Kit, duels: &Duels) -> Option<Node> {
    let style = ActionStyle { toggled: Some(duels.log_open()), ..ActionStyle::default() };
    (duels.log_place() != Some(LogPlace::Rail)).then(|| action(kit, "Log", style, Press::new(LOG)))
}

/// `OwnDuelRows`: a phone's own rows under the window's bar; in a crowded window the second alone, what is typed or watched.
pub(super) fn own_rows(kit: &Kit, app: &App, duels: Option<&Duels>, width: i32) -> Vec<Node> {
    let phone = app.builder.form.phone();
    // In a window it stands on the bar's own margin.
    let side = kit.px(if phone { 12.0 } else { tokens().grid.margin as f32 });
    let line = |height: f32, row: Vec<Node>| {
        Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(kit.px(height)),
            Modifier::Padding(side, 0, side, 0),
        ])
    };
    let mut rows = Vec::new();
    if phone {
        let fit = Fit { narrow: true, phone: true, crowded: false };
        // Log goes on a line of its own where larger letters leave it no room (B238); at another's table the words give way.
        let mut row = vec![Node::row(kit.px(8.0), Bias::CENTER, items(kit, app, duels, fit))];
        let own = duels.filter(|d| d.shown().is_some() && d.replay.is_none() && !d.networked());
        // Lying down the height is the cards': one player's table has it all in one row, where that is wide enough. A table for two
        // keeps its log beside it, which larger cards would leave no room.
        let wide = width as f32 / kit.density >= ONE_ROW && kit.text_scale <= 1.0;
        let lying = app.builder.form == (Form::Phone { tall: false });
        if let Some(d) = own
            .filter(|d| lying && wide && d.state().is_some_and(|s| s.solo) && match_bar::phone(kit, d, side).is_none())
        {
            let mut one = items(kit, app, duels, fit);
            one.extend([command(kit, true).weighted(1.0, true), speak(kit, app, &d.voice, 36.0)]);
            one.extend(phone_log(kit, d));
            return vec![line(PHONE_ROWS.0, one)];
        }
        // A match watched beside its rows has the log at hand in them: a second Log stood on a line of its own.
        let there = |d: &&Duels| d.spectating() && d.log_place() == Some(LogPlace::Tab);
        row.extend(own.filter(|d| !there(d)).and_then(|d| phone_log(kit, d)));
        let flow = Node::flow(0, Along::Between, 0, row).with(Modifier::FillMaxWidth);
        rows.push(Node::stack((Bias::START, Bias::CENTER), vec![flow]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.px(PHONE_ROWS.0), INFINITY),
            Modifier::Padding(side, 0, side, 0),
        ]));
    }
    if let Some(watched) = duels.filter(|d| d.replay.is_none()).and_then(|d| match_bar::phone(kit, d, side)) {
        rows.push(watched);
    } else if let Some(d) = duels.filter(|d| d.shown().is_some()) {
        rows.push(line(PHONE_ROWS.1, vec![command(kit, true).weighted(1.0, true), speak(kit, app, &d.voice, 36.0)]));
        let round = if app.builder.form == (Form::Phone { tall: true }) { hands(kit, d) } else { Vec::new() };
        rows.extend((!round.is_empty()).then(|| line(PHONE_ROWS.1, round)));
    }
    rows
}

/// The window's bar's row.
pub(super) fn bar(kit: &Kit, app: &App, duels: Option<&Duels>, fit: Fit) -> Node {
    let gap = kit.px(tokens().grid.gutter as f32);
    Node::row(gap, Bias::CENTER, items(kit, app, duels, fit)).with(Modifier::FillMaxWidth)
}

/// Whose cards a watcher of a room looks at.
fn sights(duels: &Duels) -> Vec<Row> {
    let row = |(i, (words, _)): (usize, &(&str, &[i32]))| {
        let watches = move |app: &mut App| app.with(|duels: &mut Duels, _| duels.sees_as(i));
        Row::new(format!("sight{i}"), *words, watches).chosen(duels.watch_sight() == i)
    };
    if duels.watching() { super::room::SIGHTS.iter().enumerate().map(row).collect() } else { Vec::new() }
}

/// The rows of the Table menu that ask Ai, or the search, for something.
fn ai_rows(app: &App, duels: &Duels, online: bool, rows: &mut Vec<Row>) {
    let hinted = |row: Row, a: DeskAction| match key_of(a) {
        Some(key) => row.hint(key),
        None => row,
    };
    let ai = &app.settings().ai;
    let label = if ai.enabled {
        format!("{} and combos\u{2026}", super::library::ai_name(app))
    } else {
        "Combos\u{2026}".into()
    };
    rows.push(Row::new("combos", label, |app: &mut App| {
        app.with(|duels: &mut Duels, app| super::combos::open(app, duels));
    }));
    let solve = Row::new("solve", "Solve this turn\u{2026}", |app: &mut App| {
        app.with(|duels: &mut Duels, app| super::solve::open(app, duels));
    });
    if !online {
        rows.push(hinted(solve, DeskAction::DuelSolve));
        let puzzle =
            Row::new("puzzle", "Save as puzzle\u{2026}", |app: &mut App| crate::pages::mapper::save_puzzle(app));
        rows.push(puzzle.hint("Solve it on the Mapper"));
    }
    if !online && ai.enabled && !duels.matches.running() {
        let watch = Row::new("aivsai", "Ai vs Ai\u{2026}", super::match_dialog::open);
        rows.push(watch.hint("Watch two Ai players duel"));
    }
}

/// At a Lounge room's table, for whoever holds the Lounge: Ai let in or kept out, as on the room's own page.
fn room_ai(app: &App, duels: &Duels) -> Option<Row> {
    duels.net.room.as_ref()?;
    let client = app.held::<Client>()?;
    let room = client.member().filter(|member| member.host).and_then(|_| client.room())?;
    let label = if room.ai { "Keep Ai out of this room" } else { "Let Ai into this room" };
    let set = RoomSet {
        room: room.id.clone(),
        ai: Some(!room.ai),
        public_only: None,
        best_of: None,
        legal_only: None,
        ai_strength: None,
    };
    Some(Row::new("room-ai", label, move |app: &mut App| {
        app.with(|client: &mut Client, _| client.ask(LoungeWire::RoomSet(set.clone())));
    }))
}

/// `tableMenu`: the switches that change how the table is shown, not what is on it.
/// `replays` where the bar has no room for them.
pub(super) fn table_menu(app: &App, duels: &Duels, s: &DuelState, at: (f32, f32), replays: bool) -> Menu {
    let prefs = &app.settings().duel;
    let hinted = |row: Row, a: DeskAction| match key_of(a) {
        Some(key) => row.hint(key),
        None => row,
    };
    let set = |key: &str, label: &str, change: fn(&mut neue_core::stored::generated::DuelPrefs)| {
        Row::new(key, label, move |app: &mut App| app.update_settings(|s| change(&mut s.duel)))
    };
    let online = duels.networked();
    let mut rows = Vec::new();
    // A phone's bar has "New hand" in its place.
    if app.builder.form.phone() && s.solo {
        rows.push(Row::new("new", "New duel\u{2026}", super::setup::open));
    }
    if !s.solo && !online {
        let label = if prefs.two_sided { "One side of the table" } else { "Both sides of the table" };
        rows.push(hinted(set("sides", label, |d| d.two_sided = !d.two_sided), DeskAction::DuelSides));
        // Dealt to two who share the screen, whose eyes it is seen by and that it is covered is settled.
        let (all, settled) = (prefs.knowledge == KNOW_ALL, duels.is_shared());
        if !settled {
            let label = if all { "Only this seat's eyes" } else { "Both hands face-up" };
            rows.push(set("eyes", label, |d| {
                d.knowledge = if d.knowledge == KNOW_ALL { KNOW_SEAT } else { KNOW_ALL }.to_string();
            }));
        }
        if !all && !settled {
            let label = if duels.covers() { "Turn the table without a cover" } else { "Cover the table as it turns" };
            rows.push(Row::new("cover", label, |app: &mut App| {
                app.with(|duels: &mut Duels, app| duels.turn_cover(app));
            }));
        }
    }
    if !s.solo {
        let label = if prefs.facing { "Their cards face you" } else { "Their cards face them" };
        rows.push(hinted(set("facing", label, |d| d.facing = !d.facing), DeskAction::DuelFacing));
    }
    if !s.solo && !online {
        let swap = Row::new("swap", other_seat(app, duels), |app: &mut App| {
            super::library::told(app, |duels, app| duels.swap(app));
        });
        rows.push(hinted(swap, DeskAction::DuelSwap));
    }
    rows.extend(sights(duels));
    let label = if prefs.coordinates { "Hide the coordinates" } else { "Show the coordinates" };
    rows.push(hinted(set("coordinates", label, |d| d.coordinates = !d.coordinates), DeskAction::DuelCoordinates));
    if !online {
        let label = if prefs.auto_draw { "Don't draw for each turn" } else { "Draw for each turn" };
        rows.push(set("draw", label, |d| d.auto_draw = !d.auto_draw));
        let label = if prefs.auto_effects { "Play every card by hand" } else { "Cards you've used play themselves" };
        rows.push(set("effects", label, |d| d.auto_effects = !d.auto_effects));
        let first = "New duels: the first seat goes first";
        let label = if prefs.opening_roll { first } else { "New duels: roll for who goes first" };
        rows.push(hinted(set("roll", label, |d| d.opening_roll = !d.opening_roll), DeskAction::DuelRoll));
    }
    let label = if prefs.speak { "Keep the moves silent" } else { "Say the moves aloud" };
    rows.push(set("speak", label, |d| d.speak = !d.speak));
    let label = if prefs.voice_confirm { "Make spoken moves at once" } else { "Confirm spoken moves first" };
    rows.push(set("confirm", label, |d| d.voice_confirm = !d.voice_confirm));
    let label = if prefs.log_shown { "Hide the log and the card" } else { "Show the log and the card" };
    rows.push(set("log", label, |d| d.log_shown = !d.log_shown).apart(true));
    let drawer = |key: &str, label: &str, to: Drawer| {
        Row::new(key, label, move |app: &mut App| {
            app.with(|duels: &mut Duels, _| duels.read(to));
            // A card is read from its first word, however far down the last one was left.
            app.scrolls.remove(super::rails::READ);
        })
    };
    // Both beside the table, they are there to read already.
    if duels.log_place() != Some(LogPlace::Rail) {
        rows.push(drawer("card", "The card", Drawer::Card).hint("Read it large"));
        rows.push(drawer("chat", "Log and chat", Drawer::Log));
    }
    if replays {
        let open = Row::new("replays", "Replays\u{2026}", |app: &mut App| {
            app.with(|duels: &mut Duels, app| super::library::open(app, duels));
        });
        rows.push(open.hint("Keep this duel, or watch one again"));
    }
    ai_rows(app, duels, online, &mut rows);
    let lounge = crate::lounge::center::available(app);
    if lounge {
        let label = if duels.net.room.is_some() { "The Lounge's lobby\u{2026}" } else { "The Lounge\u{2026}" };
        rows.push(Row::new("lounge", label, crate::lounge::desk::open).apart(true));
    }
    rows.extend(room_ai(app, duels));
    if can_concede(duels) {
        let concede = Row::new("concede", "Concede the duel", |app: &mut App| {
            app.with(|duels: &mut Duels, app| duels.run_line(app, "concede"));
        });
        rows.push(concede.hint("/concede").apart(true));
    }
    if online && duels.can_leave() {
        let leave = Row::new("leave", "Leave the table", |app: &mut App| {
            app.with(|duels: &mut Duels, _| duels.leave_table());
        });
        rows.push(leave.apart(!lounge));
    }
    Menu::new("dueltable", at, rows)
}

/// The way to the other seat: one's own two, or the next of two who share the screen.
fn other_seat(app: &App, duels: &Duels) -> &'static str {
    if duels.takes_turns(app) { "Hand over" } else { "Sit at the other seat" }
}

/// `DuelPrefs.KNOW_ALL`, `KNOW_SEAT`.
pub(super) const KNOW_ALL: &str = "all";
pub(super) const KNOW_SEAT: &str = neue_core::duel::seats::KNOW_SEAT;
