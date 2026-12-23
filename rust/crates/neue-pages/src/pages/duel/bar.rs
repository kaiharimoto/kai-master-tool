//! The duel's row in the window's bar (`DuelBarItems`, `PhoneDuelBar`) and the Table menu (`tableMenu`): how the table is
//! shown, whose seat it is, undo, the way to the command line, and full screen.

use neue_core::duel::state::DuelState;
use neue_core::duel::text::words;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::chrome::{can_concede, key_of};
use super::duels::{Drawer, Duels};
use crate::builder::Form;
use crate::shell::{App, Menu, PageId, Row};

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
pub(super) const SPEAK: &str = "duel:bar:speak";
pub(super) const LOG: &str = "duel:bar:log";
pub(super) const FULL: &str = "duel:bar:full";

/// A phone's two rows, dp: the actions, and the command line under them.
pub(super) const PHONE_ROWS: [f32; 3] = [48.0, 44.0, 44.0];

fn action(kit: &Kit, words: &str, style: ActionStyle, press: Press) -> Node {
    kit.action(words, style).pressing(press)
}

fn opens() -> ActionStyle {
    ActionStyle { opens: true, ..ActionStyle::default() }
}

/// The row's items, in order.
pub(super) fn items(kit: &Kit, app: &App, duels: Option<&Duels>, (narrow, phone): (bool, bool)) -> Vec<Node> {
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
    // under Table.
    let alone = game.and_then(Duels::state).is_some_and(|s| s.solo);
    let mut row = Vec::new();
    if alone {
        let tip = Press::new(HAND).tip("Shuffle the deck again and draw five", None);
        row.push(action(kit, "New hand", ActionStyle::default(), tip));
        // A phone has a row for the others.
        row.extend(duels.filter(|_| !phone).map(|d| hands(kit, d)).unwrap_or_default());
    }
    if !(alone && phone) {
        row.push(action(kit, new, opens(), tip));
    }
    if !phone || game.is_none() {
        let tip = Press::new(REPLAYS).tip("Keep this duel, or watch one again", None);
        row.push(action(kit, "Replays", opens(), tip));
    }
    if let Some((duels, s)) = game.and_then(|d| Some((d, d.state()?))) {
        let tip = Press::new(TABLE).tip("The table: its sides, whose eyes, which way their cards face", None);
        row.push(action(kit, "Table", opens(), tip));
        if !phone && !s.solo && !duels.networked() {
            let words = format!("Seat: {}", words::seat_name(s, duels.bottom));
            let press = Press::new(SEAT)
                .caption("Sit at the other seat")
                .tip("Sit at the other seat", key(DeskAction::DuelSwap).as_deref());
            row.push(action(kit, &words, ActionStyle::default(), press));
        }
        if duels.networked() {
            let words = format!("Online \u{b7} {}", duels.net.peer.as_deref().unwrap_or("waiting"));
            let words = super::table::line_of(kit, &words, false, false, 1);
            // On a phone the words give way, never the way to take a move back or the log after them.
            row.push(if phone { words.weighted(1.0, false) } else { words });
        }
        row.push(Node::space().with(Modifier::Width(kit.px(16.0))));
        if duels.networked() {
            // Asked only for what can be given: the other player is not bothered for a move that is their own.
            let mine = duels.last_move_is_mine();
            let style = ActionStyle { disabled: !mine, ..ActionStyle::default() };
            let press = Press::new(UNDO).unless(!mine, Some("The last move is not yours"));
            row.push(action(kit, "Ask to take back", style, press));
        } else {
            row.extend(undo_redo(kit, duels));
        }
        if phone {
            row.push(Node::space().weighted(1.0, true));
            let on = duels.drawer == Some(Drawer::Log);
            let style = ActionStyle { toggled: Some(on), ..ActionStyle::default() };
            row.push(action(kit, "Log", style, Press::new(LOG)));
        } else {
            row.push(command(kit, narrow).weighted(1.0, true));
            row.push(speak(kit, 28.0));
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

fn full_screen(kit: &Kit, app: &App) -> Node {
    let (words, tip) = if app.immersive() {
        ("Leave full screen", "Leave immersive mode")
    } else {
        ("Full screen", "Immersive mode: full screen, the bar out of the way")
    };
    let press = Press::new(FULL).tip(tip, key_of(DeskAction::Immersive).as_deref());
    action(kit, words, ActionStyle::default(), press)
}

fn undo_redo(kit: &Kit, duels: &Duels) -> [Node; 2] {
    let (undo, redo) = duels.game.as_ref().map_or((false, false), |g| (g.can_undo_move(), g.can_redo()));
    [(UNDO, "Undo", undo, "Nothing to take back"), (REDO, "Redo", redo, "Nothing to put back")].map(
        |(name, words, can, why)| {
            let style = ActionStyle { disabled: !can, ..ActionStyle::default() };
            action(kit, words, style, Press::new(name).unless(!can, Some(why)))
        },
    )
}

/// `SpotlightOpener`: a field at rest, its placeholder quiet and its key beside it.
fn command(kit: &Kit, short: bool) -> Node {
    let words = if short { "Type a command" } else { "Type a command \u{b7} s h2 m3 \u{b7} a m3 om1 \u{b7} hand" };
    let words = kit.words_line(words, true, skia_safe::textlayout::TextAlign::Left);
    let mut row = vec![words.with(Modifier::FillMaxWidth).weighted(1.0, true)];
    if !kit.touch {
        row.push(kit.keys("/"));
    }
    Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
        Modifier::HeightIn(kit.line(), INFINITY),
        Modifier::Press(Press::new(COMMAND).caption("Type a command")),
    ])
}

/// `DuelMic`: the word to hold to speak a command, quiet while nothing listens: spoken commands are not here yet.
fn speak(kit: &Kit, least: f32) -> Node {
    let pad = kit.px(8.0);
    let hold = key_of(DeskAction::DuelVoice).map(|k| format!("Hold {k}"));
    Node::row(0, Bias::CENTER, vec![kit.words_line("Speak", true, skia_safe::textlayout::TextAlign::Left)]).outside(
        vec![
            Modifier::HeightIn(kit.px(least), INFINITY),
            Modifier::Press(Press::new(SPEAK).caption("Hold to speak").tip("Hold to speak a command", hold.as_deref())),
            Modifier::Padding(pad, 0, pad, 0),
        ],
    )
}

/// Where one is, and which deck is on the table for one.
pub(super) fn phone_title(kit: &Kit, deck: &str) -> Node {
    let mut place: Vec<Node> = PageId::Duel.numeral().map(|n| kit.label(n, true)).into_iter().collect();
    place.push(kit.nu_text(PageId::Duel.title(), Role::Title, kit.colors.ink, Some(1), TextAlign::Left));
    place.push(kit.words_line(deck, true, TextAlign::Left).weighted(1.0, false));
    Node::row(kit.px((tokens().grid.unit * 2) as f32), Bias::CENTER, place)
}

/// `PhoneDuelBar`: a phone's own rows under the window's bar, `width` pixels wide.
pub(super) fn phone_rows(kit: &Kit, app: &App, duels: Option<&Duels>) -> Vec<Node> {
    let side = kit.px(12.0);
    let line = |height: f32, row: Vec<Node>| {
        Node::row(kit.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(kit.px(height)),
            Modifier::Padding(side, 0, side, 0),
        ])
    };
    let mut first = items(kit, app, duels, (true, true));
    let playing = duels.filter(|d| d.replay.is_none() && d.shown().is_some());
    if let Some(duels) = playing.filter(|_| app.builder.form == Form::Phone { tall: false }) {
        // Lying down the height is the cards': one row holds it all, with what is typed in the room that is left before the
        // log's word, which was last with a space before it.
        let log = first.pop();
        first.pop();
        if duels.state().is_some_and(|s| s.solo) {
            first.extend(hands(kit, duels).into_iter().take(2));
        }
        first.extend([command(kit, true).weighted(1.0, true), speak(kit, 36.0)]);
        first.extend(log);
        return vec![line(PHONE_ROWS[0], first)];
    }
    let mut rows = vec![line(PHONE_ROWS[0], first)];
    if duels.is_some_and(|d| d.shown().is_some()) {
        rows.push(line(PHONE_ROWS[1], vec![command(kit, true).weighted(1.0, true), speak(kit, 36.0)]));
        let solo = duels.filter(|d| d.replay.is_none() && d.state().is_some_and(|s| s.solo));
        let hands = solo.map(|d| hands(kit, d)).unwrap_or_default();
        rows.extend((!hands.is_empty()).then(|| line(PHONE_ROWS[2], hands)));
    }
    rows
}

/// The window's bar's row.
pub(super) fn bar(kit: &Kit, app: &App, duels: Option<&Duels>, narrow: bool) -> Node {
    let gap = kit.px(tokens().grid.gutter as f32);
    Node::row(gap, Bias::CENTER, items(kit, app, duels, (narrow, false))).with(Modifier::FillMaxWidth)
}

/// What a row of the Table menu that is not here yet says.
fn missing(key: &str, label: &str, what: &'static str) -> Row {
    Row::new(key, label, move |app: &mut App| app.missing(what))
}

/// `tableMenu`: the switches that change how the table is shown, not what is on it.
pub(super) fn table_menu(app: &App, duels: &Duels, s: &DuelState, at: (f32, f32)) -> Menu {
    let prefs = &app.settings().duel;
    let phone = app.builder.form.phone();
    // A phone has no keys to hint at.
    let hinted = |row: Row, a: DeskAction| match key_of(a).filter(|_| !phone) {
        Some(key) => row.hint(key),
        None => row,
    };
    let set = |key: &str, label: &str, change: fn(&mut neue_core::stored::generated::DuelPrefs)| {
        Row::new(key, label, move |app: &mut App| app.update_settings(|s| change(&mut s.duel)))
    };
    let online = duels.networked();
    let mut rows = Vec::new();
    if phone && s.solo {
        rows.push(Row::new("new", "New duel\u{2026}", super::setup::open));
    }
    if !s.solo && !online {
        let label = if prefs.two_sided { "One side of the table" } else { "Both sides of the table" };
        rows.push(hinted(set("sides", label, |d| d.two_sided = !d.two_sided), DeskAction::DuelSides));
        let all = prefs.knowledge == KNOW_ALL;
        let label = if all { "Only this seat's eyes" } else { "Both hands face-up" };
        rows.push(set("eyes", label, |d| {
            d.knowledge = if d.knowledge == KNOW_ALL { KNOW_SEAT } else { KNOW_ALL }.to_string();
        }));
    }
    if !s.solo {
        let label = if prefs.facing { "Their cards face you" } else { "Their cards face them" };
        rows.push(hinted(set("facing", label, |d| d.facing = !d.facing), DeskAction::DuelFacing));
    }
    if !s.solo && !online {
        let swap = Row::new("swap", "Sit at the other seat", |app: &mut App| {
            app.with(|duels: &mut Duels, app| {
                duels.swap(app);
                if let Some(why) = duels.problem.take() {
                    app.note(why);
                }
            });
        });
        rows.push(hinted(swap, DeskAction::DuelSwap));
    }
    let label = if prefs.coordinates { "Hide the coordinates" } else { "Show the coordinates" };
    rows.push(hinted(set("coordinates", label, |d| d.coordinates = !d.coordinates), DeskAction::DuelCoordinates));
    if !online {
        let label = if prefs.auto_draw { "Don't draw for each turn" } else { "Draw for each turn" };
        rows.push(set("draw", label, |d| d.auto_draw = !d.auto_draw));
        let label = if prefs.auto_effects { "Play every card by hand" } else { "Cards you've used play themselves" };
        rows.push(missing("effects", label, "Cards that play themselves"));
        let first = "New duels: the first seat goes first";
        let label = if prefs.opening_roll { first } else { "New duels: roll for who goes first" };
        rows.push(hinted(set("roll", label, |d| d.opening_roll = !d.opening_roll), DeskAction::DuelRoll));
    }
    let label = if prefs.speak { "Keep the moves silent" } else { "Say the moves aloud" };
    rows.push(missing("speak", label, "Moves said aloud"));
    let label = if prefs.voice_confirm { "Make spoken moves at once" } else { "Confirm spoken moves first" };
    rows.push(missing("confirm", label, "Speaking a command"));
    let label = if prefs.log_shown { "Hide the log and the card" } else { "Show the log and the card" };
    rows.push(set("log", label, |d| d.log_shown = !d.log_shown).apart(true));
    let drawer = |key: &str, label: &str, to: Drawer| {
        Row::new(key, label, move |app: &mut App| {
            app.with(|duels: &mut Duels, _| duels.drawer = Some(to));
        })
    };
    rows.push(drawer("card", "The card", Drawer::Card).hint("Read it large"));
    rows.push(drawer("chat", "Log and chat", Drawer::Log));
    if phone {
        let open = Row::new("replays", "Replays\u{2026}", |app: &mut App| {
            app.with(|duels: &mut Duels, app| super::library::open(app, duels));
        });
        rows.push(open.hint("Keep this duel, or watch one again"));
    }
    rows.push(if app.settings().ai.enabled {
        let label = format!("{} and combos\u{2026}", super::library::ai_name(app));
        Row::new("combos", label, super::seat_dialog::open)
    } else {
        missing("combos", "Combos\u{2026}", super::COMBOS)
    });
    let solve = Row::new("solve", "Solve this turn\u{2026}", |app: &mut App| {
        app.with(|duels: &mut Duels, app| super::solve::open(app, duels));
    });
    if !online {
        rows.push(hinted(solve, DeskAction::DuelSolve));
        rows.push(missing("puzzle", "Save as puzzle\u{2026}", "Saving a puzzle").hint("Solve it on the Mapper"));
    }
    let lounge = !app.builder.form.touch();
    if lounge {
        rows.push(missing("lounge", "The Lounge\u{2026}", "The Lounge").apart(true));
    }
    if can_concede(duels) {
        let concede = Row::new("concede", "Concede the duel", |app: &mut App| {
            app.with(|duels: &mut Duels, app| duels.run_line(app, "concede"));
        });
        rows.push(concede.hint("/concede").apart(true));
    }
    if online {
        let leave = Row::new("leave", "Leave the table", |app: &mut App| {
            app.with(|duels: &mut Duels, _| duels.leave_table());
        });
        rows.push(leave.apart(!lounge));
    }
    Menu::new("dueltable", at, rows)
}

/// `DuelPrefs.KNOW_ALL`, `KNOW_SEAT`.
const KNOW_ALL: &str = "all";
const KNOW_SEAT: &str = neue_core::duel::seats::KNOW_SEAT;
