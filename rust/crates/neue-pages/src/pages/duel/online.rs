//! What two players at one table are told and asked (`DuelOnline.kt`): the table's own row, with what it waits on, and the part
//! of New duel that opens a table or joins one. Never a dialog over the table: it stays live, and talk never waits.

use std::rc::Rc;

use neue_core::duel::net::{duel_wire, pair_code};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, Painter};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::chrome::{action, over};
use super::duels::Duels;
use super::net::Role;
use super::table::line_of;
use crate::faces;
use crate::parts::{Writing, written};
use crate::qr::QrMatrix;
use crate::shell::App;

const RESPOND: &str = "duel:net:respond";
const PASS: &str = "duel:net:pass";
const ANYWAY: &str = "duel:net:anyway";
const ALLOW: &str = "duel:net:allow";
const REFUSE: &str = "duel:net:refuse";
const LEAVE: &str = "duel:net:leave";
const GO: &str = "duel:net:go";
const STAY: &str = "duel:net:stay";

pub(super) const OPEN: &str = "duel:setup:open";
pub(super) const JOIN: &str = "duel:setup:join";
pub(super) const CODE: &str = "duel:setup:code";
const WINDOWS: &str = "duel:setup:windows:";
const AFTER: &str = "duel:setup:pass:";

/// The row's least height, dp.
const ROW: f32 = 40.0;
/// The code's picture, dp a side.
const QR: f32 = 120.0;
/// How long a window waits before it passes by itself, in seconds: never, or one of these.
const PASSES: [i32; 4] = [0, 5, 10, 20];
/// `Windows.ALL`, each as `windowsLabel` says it.
const WAITS: [(&str, &str); 4] = [
    (duel_wire::OFF, "Never wait for me"),
    (duel_wire::ACTIVATIONS, "Their activations wait"),
    (duel_wire::SUMMONS, "Activations and summons wait"),
    (duel_wire::ALWAYS, "Every move waits"),
];

/// `NetBar`: over the table's top edge while something waits, `over_table` pixels wide; on a phone a row of its own.
pub(super) fn bar(kit: &Kit, duels: &Duels, over_table: Option<i32>) -> Option<Node> {
    let role = duels.net.role?;
    let (waiting, me) = (duels.waiting_for(), duels.my_seat());
    let asked = duels.net.asked.is_some_and(|seat| seat != me);
    if let Some(words) = duels.leaving() {
        return Some(leaving(kit, words, over_table));
    }
    if over_table.is_some() && !asked && waiting.is_none() {
        return None;
    }
    // In a Lounge room the table is named for the room, and whoever asks is the other seat's player.
    let other = duels.state().filter(|_| duels.in_room()).and_then(|s| s.seats.get(usize::from(me == 0)));
    let them = other.map_or_else(|| duels.net.them(), |seat| seat.name.as_str());
    let plain = ActionStyle::default;
    let primary = || ActionStyle { primary: true, ..ActionStyle::default() };
    let status = duels.net.status.as_deref().unwrap_or_default();
    let mut row = Vec::new();
    row.extend((!duels.net.gone).then(|| kit.label("Online", waiting != Some(me))));
    row.push(line_of(kit, status, false, false, 1).with(Modifier::FillMaxWidth).weighted(1.0, true));
    let code = duels.net.code.as_deref().filter(|_| role == Role::Host && duels.net.peer.is_none());
    row.extend(code.map(|code| kit.words(code, true, false).outside(vec![key(code)])));
    if asked {
        row.push(kit.words(&format!("{them} asks to take back their last move"), true, false));
        row.push(action(kit, REFUSE, "No", plain(), None));
        row.push(action(kit, ALLOW, "Allow", primary(), None));
    } else if waiting == Some(me) {
        row.push(kit.words(&format!("{them} waits: respond, or pass"), true, false));
        row.push(action(kit, RESPOND, "Respond", plain(), None));
        row.push(action(kit, PASS, "Pass", plain(), None));
    } else if waiting.is_some() {
        row.push(kit.words(&format!("Waiting for {them} to respond"), false, false));
        row.push(action(kit, ANYWAY, "Go on anyway", plain(), None));
    }
    let mut room = vec![over_table.map_or(Modifier::FillMaxWidth, Modifier::Width)];
    room.push(Modifier::HeightIn(kit.px(ROW), INFINITY));
    if over_table.is_some() {
        room.push(over(kit));
    } else if duels.can_leave() {
        row.push(action(kit, LEAVE, "Leave", plain(), None));
    }
    room.push(Modifier::Padding(kit.px(12.0), 0, kit.px(4.0), 0));
    Some(Node::row(kit.px(10.0), Bias::CENTER, row).outside(room))
}

/// Asked of this player themselves, so before what the other waits on: the words on lines of their own, for a phone, and the
/// answer that keeps the duel last.
fn leaving(kit: &Kit, words: &str, over_table: Option<i32>) -> Node {
    let stay = ActionStyle { primary: true, ..ActionStyle::default() };
    let presses =
        vec![action(kit, GO, "Leave the duel", ActionStyle::default(), None), action(kit, STAY, "Stay", stay, None)];
    let presses = Node::row(0, Bias::CENTER, presses).outside(vec![kit.flush_start()]);
    let mut room = vec![over_table.map_or(Modifier::FillMaxWidth, Modifier::Width)];
    room.extend(over_table.map(|_| over(kit)));
    room.push(Modifier::Padding(kit.px(12.0), kit.px(8.0), kit.px(4.0), 0));
    Node::column(0, Bias::START, vec![kit.words(words, true, false), presses]).outside(room)
}

/// What is pressed in the row is done; whether it was the row's.
pub(super) fn chose(app: &App, duels: &mut Duels, name: &str) -> bool {
    match name {
        RESPOND => duels.respond(app, true),
        PASS => duels.respond(app, false),
        ANYWAY => duels.go_on_anyway(),
        ALLOW => duels.answer_take_back(app, true),
        REFUSE => duels.answer_take_back(app, false),
        LEAVE => duels.leave_table(),
        GO => duels.answers_leaving(true),
        STAY => duels.answers_leaving(false),
        _ => return false,
    }
    true
}

/// Which part of New duel this is.
pub(super) struct Setup<'a> {
    pub hosting: bool,
    /// The code as it is typed, and its field when it has the keys.
    pub code: &'a str,
    pub writing: Option<&'a Writing>,
}

fn labelled(kit: &Kit, label: &str, held: Vec<Node>) -> Node {
    let mut said = vec![kit.label(label, false)];
    said.extend(held);
    Node::column(0, Bias::START, said)
}

fn choices(kit: &Kit, name: &str, now: usize, options: &[String]) -> Node {
    let words = options
        .iter()
        .enumerate()
        .map(|(i, words)| kit.chosen_word(words, i == now, i == now).pressing(Press::new(format!("{name}{i}"))));
    Node::row(0, Bias::CENTER, words.collect()).outside(vec![kit.flush_start()])
}

/// `OnlineSetup`: a table opened, its code to share; or the code of one typed.
pub(super) fn setup(kit: &Kit, app: &App, with: &Setup<'_>) -> Vec<Node> {
    let settings = &app.settings().duel;
    let quiet = |words: &str| kit.words(words, false, true);
    let waits = WAITS.iter().position(|(key, _)| *key == settings.windows).unwrap_or(WAITS.len());
    let after = PASSES.iter().position(|s| *s == settings.auto_pass).unwrap_or(PASSES.len());
    let words = PASSES.map(|s| if s == 0 { "Never".to_string() } else { format!("{s} s") });
    let mut parts = vec![
        labelled(
            kit,
            "Response windows",
            vec![
                choices(kit, WINDOWS, waits, &WAITS.map(|(_, words)| words.to_string())),
                quiet(
                    "When the other player's move opens a window, the table holds for your Respond or Pass. Chat, pings \
                     and Thinking never wait.",
                ),
            ],
        ),
        labelled(kit, "Pass by myself after", vec![choices(kit, AFTER, after, &words)]),
    ];
    let net = app.held::<Duels>().map(|d| &d.net);
    let status = |role: Role| net.filter(|n| n.role == Some(role)).and_then(|n| n.status.as_deref());
    if with.hosting {
        let code = net.filter(|n| n.role == Some(Role::Host)).and_then(|n| n.code.as_deref());
        parts.push(match code {
            Some(code) => labelled(kit, "The table's code", vec![shared(kit, code, status(Role::Host))]),
            None => Node::column(
                0,
                Bias::START,
                vec![
                    quiet(
                        "Opens this device to the local network for one other player. Your deck sits at your seat; theirs \
                         comes with them.",
                    ),
                    kit.action("Open the table", ActionStyle { primary: true, ..ActionStyle::default() })
                        .pressing(Press::new(OPEN))
                        .outside(vec![kit.flush_start()]),
                ],
            ),
        });
        return parts;
    }
    let (said, caret) = written(with.writing, CODE, with.code);
    let field = kit
        .field_typed(said, Some("The table's code"), "K7Q2-M9XA-3FBCP", caret, None)
        .outside(vec![Modifier::FillMaxWidth, key(said), Modifier::Press(Press::field(CODE))])
        .named(CODE);
    let none = pair_code::decode(with.code).is_none();
    let style = ActionStyle { primary: true, disabled: none, ..ActionStyle::default() };
    let press = Press::new(JOIN).unless(none, Some("Type the code the host shows"));
    let mut row = vec![kit.action("Join the table", style).pressing(press)];
    let unit = kit.px(tokens().grid.unit as f32);
    row.extend(status(Role::Guest).map(|s| kit.words(s, false, false).with(Modifier::Padding(unit, 0, unit, 0))));
    let row = Node::row(0, Bias::CENTER, row).outside(vec![kit.flush_start()]);
    parts.push(Node::column(0, Bias::START, vec![field, row]).with(Modifier::FillMaxWidth));
    parts
}

/// Whoever sees a table's code may sit down at it.
fn key(code: &str) -> Modifier {
    Modifier::HoldsKey(code.to_string())
}

/// The code as a figure, and as a picture another device reads: content, black on white, with no frame of its own.
fn shared(kit: &Kit, code: &str, status: Option<&str>) -> Node {
    let mut row = Vec::new();
    if let Some(matrix) = QrMatrix::of(&pair_code::qr(code)) {
        let matrix = Rc::new(matrix);
        row.push(Node::space().outside(vec![
            Modifier::Width(kit.px(QR)),
            Modifier::Height(kit.px(QR)),
            key(code),
            Modifier::Draw(Painter(Rc::new(move |canvas, r| matrix.draw(canvas, faces::skia_rect(r))))),
        ]));
    }
    let mut said = vec![
        kit.title(code, false).outside(vec![key(code)]),
        kit.words(
            "Read it out, or show the QR. The other player joins from New duel \u{203a} Join, on the same Wi-Fi.",
            false,
            true,
        ),
    ];
    said.extend(status.map(|status| kit.words(status, false, false)));
    row.push(Node::column(0, Bias::START, said));
    Node::row(kit.px(tokens().grid.gutter as f32), Bias::CENTER, row)
}

/// A choice of the dialog's part made; whether it was one of these.
pub(super) fn chose_setup(app: &mut App, name: &str) -> bool {
    let at = |from: &str| name.strip_prefix(from).and_then(|i| i.parse::<usize>().ok());
    if let Some((key, _)) = at(WINDOWS).and_then(|i| WAITS.get(i)) {
        app.update_settings(|s| s.duel.windows = (*key).to_string());
    } else if let Some(after) = at(AFTER).and_then(|i| PASSES.get(i)) {
        app.update_settings(|s| s.duel.auto_pass = *after);
    } else {
        return false;
    }
    true
}
