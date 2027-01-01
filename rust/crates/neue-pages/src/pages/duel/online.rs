//! What two players at one table are told and asked (`DuelOnline.kt`): the table's own row, with what it waits on, and the part
//! of New duel that opens a table or joins one. Never a dialog over the table: it stays live, and talk never waits.

use std::rc::Rc;

use neue_core::duel::net::asked::ON_ITS_WAY;
use neue_core::duel::net::{duel_wire, pair_code};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Painter, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::chrome::{action, key_of, over};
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
const RESOLVE: &str = "duel:net:resolve";
const ALLOW: &str = "duel:net:allow";
const REFUSE: &str = "duel:net:refuse";
const LEAVE: &str = "duel:net:leave";
const AGAIN: &str = "duel:net:again";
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

/// `NetBar`, `across` pixels wide: `over` the table's top edge while something waits; on a phone a row of its own.
pub(super) fn bar(kit: &Kit, duels: &Duels, across: i32, over_table: bool) -> Option<Node> {
    let role = duels.net.role?;
    let (waiting, me) = (duels.waiting_for(), duels.my_seat());
    let asked = duels.net.asked.is_some_and(|seat| seat != me);
    if let Some(words) = duels.leaving() {
        return Some(leaving(kit, words, across, over_table));
    }
    let absent = duels.absent().or_else(|| duels.said_of_again());
    let slow = duels.on_its_way();
    if over_table && !asked && waiting.is_none() && absent.is_none() && !slow {
        return None;
    }
    // In a Lounge room the table is named for the room, and whoever asks is the other seat's player.
    let other = duels.state().filter(|_| duels.in_room()).and_then(|s| s.seats.get(usize::from(me == 0)));
    let them = other.map_or_else(|| duels.net.them(), |seat| seat.name.as_str());
    let plain = ActionStyle::default;
    let primary = || ActionStyle { primary: true, ..ActionStyle::default() };
    let code =
        duels.net.code.as_deref().filter(|_| role == Role::Host && (duels.net.peer.is_none() || duels.waits_again()));
    let mut said: Vec<Node> =
        code.map(|code| kit.words(code, true, false).outside(vec![key(code)])).into_iter().collect();
    let mut answers = Vec::new();
    if asked {
        said.push(kit.words(&format!("{them} asks to take back their last move"), true, false));
        answers.push(action(kit, REFUSE, "No", plain(), None));
        answers.push(action(kit, ALLOW, "Allow", primary(), None));
    } else if waiting == Some(me) {
        said.push(kit.words(&format!("{them} waits: respond, or pass"), true, false));
        answers.push(action(kit, RESPOND, "Respond", plain(), None));
        answers.push(action(kit, PASS, "Pass", plain(), None));
    } else if slow {
        said.push(kit.words(ON_ITS_WAY, true, false));
    } else if waiting.is_some() || absent.is_some() {
        // Nobody responds who is not there.
        let words = absent.unwrap_or_else(|| format!("Waiting for {them} to respond"));
        said.push(kit.words(&words, false, false));
        answers.extend(waiting.map(|_| action(kit, ANYWAY, "Go on anyway", plain(), None)));
        if duels.may_open_again() {
            answers.push(action(kit, AGAIN, "Open the table again", primary(), None));
        }
    }
    let mut room = vec![Modifier::Width(across), Modifier::HeightIn(kit.px(ROW), INFINITY)];
    if over_table {
        room.push(over(kit));
    } else if duels.can_leave() {
        answers.push(action(kit, LEAVE, "Leave", plain(), None));
    }
    let (before, after) = (kit.px(12.0), kit.px(4.0));
    room.push(Modifier::Padding(before, 0, after, 0));
    let label = (!duels.net.gone).then(|| kit.label("Online", waiting != Some(me)));
    let status = duels.net.status.as_deref().unwrap_or_default();
    // Of a match under way, how it stands says more than that it is played.
    let stands = duels.match_words().filter(|_| !duels.net.gone && status.starts_with("Playing "));
    let stands = stands.map(|words| format!("{them} \u{b7} {words}"));
    let status = line_of(kit, stands.as_deref().unwrap_or(status), false, false, 1);
    Some(line_or_two(kit, across - before - after, label, status, said, answers).outside(room))
}

/// The chain that stands at a networked table and waits for nobody: how it resolves, where the chain itself has no room to say it. After the
/// other player's pass nothing else told whose turn it was to do something.
pub(super) fn open_chain(kit: &Kit, duels: &Duels, across: i32) -> Option<Node> {
    duels.net.role.filter(|_| !duels.watching())?;
    duels.state().filter(|s| !s.chain.is_empty())?;
    let key = key_of(DeskAction::DuelResolve).filter(|_| !kit.touch);
    let words =
        key.map_or_else(|| "The chain is to be resolved".to_string(), |key| format!("{key} resolves the chain"));
    let said = vec![kit.words(&words, false, false), action(kit, RESOLVE, "Resolve", ActionStyle::default(), None)];
    let (before, after) = (kit.px(12.0), kit.px(4.0));
    let room = [Modifier::WidthIn(0, across), Modifier::HeightIn(kit.px(ROW), INFINITY), over(kit)];
    let padded = Modifier::Padding(before, 0, after, 0);
    Some(Node::row(kit.px(10.0), Bias::CENTER, said).outside(room.into_iter().chain([padded]).collect()))
}

/// `LineOrTwo`: `rest` in what the others leave of a line `width` pixels wide. Where they leave none, the answers have a line of
/// their own under what is asked, and `rest` is not said: on a phone the last of them had no width, so nobody could answer
/// (B960).
fn line_or_two(kit: &Kit, width: i32, label: Option<Node>, rest: Node, said: Vec<Node>, answers: Vec<Node>) -> Node {
    let gap = kit.px(10.0);
    let across = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width + gap;
    let taken: i32 = label.iter().chain(&said).chain(&answers).map(across).sum();
    if taken <= width {
        // No wider than its words, in all the room there is.
        let rest = Node::stack((Bias::START, Bias::CENTER), vec![rest]);
        let parts = label.into_iter().chain([rest.weighted(1.0, true)]).chain(said).chain(answers);
        return Node::row(gap, Bias::CENTER, parts.collect());
    }
    let asks = Node::row(gap, Bias::CENTER, label.into_iter().chain(said).collect());
    let answers = Node::stack((Bias::END, Bias::CENTER), vec![Node::row(gap, Bias::CENTER, answers)]);
    Node::column(0, Bias::START, vec![asks, answers.with(Modifier::FillMaxWidth)])
}

/// Asked of this player themselves, so before what the other waits on: the words on lines of their own, for a phone, and the
/// answer that keeps the duel last.
fn leaving(kit: &Kit, words: &str, across: i32, over_table: bool) -> Node {
    let stay = ActionStyle { primary: true, ..ActionStyle::default() };
    let presses =
        vec![action(kit, GO, "Leave the duel", ActionStyle::default(), None), action(kit, STAY, "Stay", stay, None)];
    let presses = kit.across(0, presses).outside(vec![kit.flush_start()]);
    let mut room = vec![Modifier::Width(across)];
    room.extend(over_table.then(|| over(kit)));
    room.push(Modifier::Padding(kit.px(12.0), kit.px(8.0), kit.px(4.0), 0));
    Node::column(0, Bias::START, vec![kit.words(words, true, false), presses]).outside(room)
}

/// What is pressed in the row is done; whether it was the row's.
pub(super) fn chose(app: &App, duels: &mut Duels, name: &str) -> bool {
    match name {
        RESPOND => duels.respond(app, true),
        PASS => duels.respond(app, false),
        ANYWAY => duels.go_on_anyway(),
        RESOLVE => {
            duels.resolve_chain(app, false);
        }
        ALLOW => duels.answer_take_back(app, true),
        REFUSE => duels.answer_take_back(app, false),
        LEAVE => duels.leave_table(),
        AGAIN => duels.opens_again(app),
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

/// Words to choose from; what does not fit a phone's width goes on to another line (B1470).
fn choices(kit: &Kit, name: &str, now: usize, options: &[String]) -> Node {
    let word = |(i, words): (usize, &String)| {
        kit.chosen_word(words, i == now, i == now).pressing(Press::new(format!("{name}{i}")))
    };
    let words = options.iter().enumerate().map(word).collect();
    Node::flow_across(0, Bias::CENTER, 0, words).outside(vec![kit.flush_start()])
}

/// How much of the other player's moves waits for this one, and the choices there are.
fn waits(app: &App) -> (usize, [String; 4]) {
    let now = WAITS.iter().position(|(key, _)| *key == app.settings().duel.windows).unwrap_or(WAITS.len());
    (now, WAITS.map(|(_, words)| words.to_string()))
}

/// The same to choose from in a room's page, each called `name` and its place.
pub(crate) fn waits_in_a_room(kit: &Kit, app: &App, name: &str) -> Node {
    let (now, options) = waits(app);
    choices(kit, name, now, &options)
}

/// The one at a place chosen. Whether there is one there.
pub(crate) fn waits_for(app: &mut App, at: usize) -> bool {
    let Some((key, _)) = WAITS.get(at) else { return false };
    app.update_settings(|s| s.duel.windows = (*key).to_string());
    true
}

/// `OnlineSetup`: a table opened, its code to share; or the code of one typed.
pub(super) fn setup(kit: &Kit, app: &App, with: &Setup<'_>) -> Vec<Node> {
    let settings = &app.settings().duel;
    let quiet = |words: &str| kit.words(words, false, true);
    let (now, wait) = waits(app);
    let after = PASSES.iter().position(|s| *s == settings.auto_pass).unwrap_or(PASSES.len());
    let words = PASSES.map(|s| if s == 0 { "Never".to_string() } else { format!("{s} s") });
    let mut parts = vec![
        labelled(
            kit,
            "Response windows",
            vec![
                choices(kit, WINDOWS, now, &wait),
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
    let row = kit.across(0, row).outside(vec![kit.flush_start()]);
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
            Modifier::Draw(Painter::still(Rc::new(move |canvas, r| matrix.draw(canvas, faces::skia_rect(r))))),
        ]));
    }
    let mut said = vec![
        kit.title(code, false).outside(vec![key(code)]),
        kit.words(
            "Read it out, or show the QR. The other player joins from New duel \u{203a} A friend \u{203a} Join their table, on the same Wi-Fi.",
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
    if at(WINDOWS).is_some_and(|i| waits_for(app, i)) {
    } else if let Some(after) = at(AFTER).and_then(|i| PASSES.get(i)) {
        app.update_settings(|s| s.duel.auto_pass = *after);
    } else {
        return false;
    }
    true
}
