//! What stands beside the table (`DuelRails.kt`, `DuelPlayArea.kt`): the card read, this turn's counts and locks, the keys,
//! and over the table's top edge what it waits on or that the duel has ended.

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::fx_asks::DUEL;
use neue_core::duel::state::{CardInst, DuelState};
use neue_core::duel::text::{hand_words, words};
use neue_core::duel::verbs::DuelVerb;
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskScope};
use neue_core::kotlin;
use neue_core::layout::duel_layout::CARD_RATIO;
use neue_core::model::card::Card;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::around;
use super::chrome::{action, chip, glyph, key_of, over, over_words};
use super::duels::{Aim, Duels};
use super::marks;
use super::net_games;
use super::own_match;
use super::table::{View, line_of};
use crate::faces::{self, Shown};
use crate::shell::App;

/// The inspector's least art, dp: big enough to know the card, small enough that its text needs no scrolling.
const LEAST_ART: f32 = 150.0;
/// The bands over the table's top edge stand this far down.
pub(super) const BAND_TOP: f32 = 4.0;

/// What somebody new to it does not know of the table: nothing happens by itself.
pub(super) const YOU_MOVE: &str = "You move the cards and do what they say. Neue keeps the zones and the count.";

/// What is pressed beside the table.
/// `NeueTable.afterDuel`.
const AFTER: &str = "New duel starts another; Undo takes it back.";
pub(super) const KEYS: &str = "duel:keys";
pub(super) const DETACH: &str = "duel:detach:";
pub(super) const SHORTCUT: &str = "duel:use:";
pub(super) const FORGET: &str = "duel:ruling:";
pub(super) const LIFT: &str = "duel:lock:";
pub(super) const GO_ON: &str = "duel:ask:yes";
/// The Lounge's lobby opened from a room's duel that is over.
pub(super) const LOBBY: &str = "duel:over:lobby";
pub(super) const NOT_YET: &str = "duel:ask:no";
/// The box the card's words scroll in.
pub(super) const READ: &str = "scroll:duel:card";

/// `DuelInspector`: the card read, and the keys pinned under it. `tall` is the rail's height, none in a drawer, which has no
/// height to share.
pub(super) fn inspector(v: &View<'_>, width: i32, tall: Option<i32>) -> Node {
    let kit = v.kit;
    let (pad, gap) = (kit.px(12.0), kit.px(8.0));
    let read = v.duels.reading(v.app).and_then(|u| v.state().card(u));
    let rows = if v.duels.spectating() {
        watcher_rows(v.duels.matches.running())
    } else if v.duels.replay.is_some() {
        replay_rows()
    } else {
        key_rows()
    };
    let keys = key_cheat(kit, v.app.settings().duel.keys_shown, &rows);
    let high = |keys| measure(keys, Constraints::up_to(width, INFINITY)).bounds.height;
    let keys_high = keys.as_ref().map_or(0, high);
    let room = tall.map(|t| t - keys_high - 2 * pad);
    let inside = if let Some(inst) = read {
        card(v, inst, width - 2 * pad, room)
    } else {
        // In a drawer it stands over the table already.
        let first = (tall.is_some() && around::to_be_moved(v.app, v.duels)).then(|| kit.words(YOU_MOVE, false, false));
        let how = [kit.section("The card"), kit.words(hand_words::read(kit.touch), false, true)];
        first.into_iter().chain(how).collect()
    };
    let body = Node::column(gap, Bias::START, inside)
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(pad, pad, pad, pad)]);
    let body = if tall.is_some() {
        body.outside(vec![
            Modifier::Named(READ.into()),
            Modifier::FillMaxWidth,
            Modifier::VerticalScrolled(0, v.app.scrolled(READ)),
        ])
        .weighted(1.0, true)
    } else {
        body
    };
    Node::column(0, Bias::START, std::iter::once(body).chain(keys).collect()).outside(vec![Modifier::Width(width)])
}

/// `InspectedCard`: the art and the words under it. The words are measured first and the art takes what height they leave.
fn card(v: &View<'_>, inst: &CardInst, width: i32, room: Option<i32>) -> Vec<Node> {
    let kit = v.kit;
    let gap = kit.px(8.0);
    let mut said = words_of(v, inst);
    // On a phone lying down the art fills the rail's height, and a name under it is out of sight. Not Kotlin's.
    let name = (room.is_some() && v.app.builder.form.phone()).then(|| said.remove(0));
    let words = Node::column(gap, Bias::START, said).outside(vec![Modifier::Width(width)]);
    let high = |node: &Node| measure(node, Constraints::up_to(width, INFINITY)).bounds.height;
    let words_high = high(&words) + name.as_ref().map_or(0, |name| high(name) + gap);
    let least = kit.px(LEAST_ART).min(width);
    #[allow(clippy::cast_possible_truncation)] // Kotlin cuts the pixels off.
    let art_w = room.map_or(least, |room| {
        let spare = (room - words_high - gap) as f32;
        ((spare / CARD_RATIO) as i32).clamp(least, width)
    });
    let art_h = kotlin_round(art_w as f32 * CARD_RATIO);
    let sees = v.reads(inst.uid);
    let sized = vec![Modifier::Width(art_w), Modifier::Height(art_h)];
    let art = match v.card(inst).filter(|_| sees) {
        Some(card) => {
            let shown = Shown { shines: true, corner: v.app.builder.plainly(card), ..Shown::default() };
            faces::face(kit, &v.app.faces, faces::Slot::Table(-1), card, art_w, art_h, shown)
        }
        None if sees => marks::token_face(kit, &v.name_of(inst), inst.token, art_w as f32 / kit.density).outside(sized),
        None => Node::space().with(Modifier::Draw(faces::back(&v.app.faces, -1))).outside(sized),
    };
    let art = Node::place(vec![((width - art_w) / 2, 0)], vec![art])
        .outside(vec![Modifier::Width(width), Modifier::Height(art_h)]);
    name.into_iter().chain([art, words]).collect()
}

/// A monster's level and figures, on a line.
fn figures(card: &Card) -> Option<String> {
    let atk = card.atk?;
    let rank = if card.frame_type.contains("xyz") { "Rank" } else { "Level" };
    let level = card.level.map(|level| format!("{rank} {level}"));
    let link = card.link_value.map(|link| format!("Link {link}"));
    let def = card.def.filter(|_| card.link_value.is_none()).map_or(String::new(), |def| format!(" / DEF {def}"));
    let said = level.filter(|_| card.link_value.is_none()).or(link).into_iter().chain([format!("ATK {atk}{def}")]);
    Some(said.collect::<Vec<String>>().join(" \u{b7} "))
}

/// `InspectedWords`: its name, its text, the rulings agreed about it and what is under it.
fn words_of(v: &View<'_>, inst: &CardInst) -> Vec<Node> {
    let (kit, s) = (v.kit, v.state());
    let sees = v.reads(inst.uid);
    let title = if sees { v.name_of(inst) } else { "A face-down card".into() };
    let mut out =
        vec![kit.nu_text(&title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left).is(Is::a(What::Heading))];
    if sees && inst.token && (inst.atk.is_some() || inst.def.is_some()) {
        let number = |n: Option<i32>| n.map_or_else(|| "?".to_string(), |n| n.to_string());
        out.push(kit.words(&format!("ATK {} / DEF {}", number(inst.atk), number(inst.def)), true, false));
    }
    if let Some(card) = v.card(inst).filter(|_| sees) {
        // A phone's table is too small for the figures on its cards, and beside it nothing else says them.
        if v.layout().drawers {
            out.extend(figures(card).map(|words| kit.words(&words, true, false)));
        }
        out.push(kit.words(&card.description, false, false));
        let b = &v.app.builder;
        out.extend(b.effect.as_ref().map(|written| {
            let parts = vec![kit.section("Effect as code"), written.node(kit, &b.cards, card, DUEL)];
            Node::column(kit.px(6.0), Bias::START, parts)
        }));
    }
    if sees {
        out.extend(shortcuts_of(v, inst.uid));
    }
    if sees && inst.code != 0 {
        for r in v.duels.rulings.for_code(inst.code) {
            let said = Node::column(0, Bias::START, vec![kit.label("Ruling", false), kit.words(&r.text, false, false)]);
            let forget = glyph(kit, &format!("{FORGET}{}", r.id), "\u{d7}", "Forget the ruling", None);
            out.push(Node::row(0, Bias::START, vec![said.weighted(1.0, true), forget]));
        }
    }
    if !inst.under.is_empty() {
        out.push(kit.label(&format!("Materials \u{b7} {}", inst.under.len()), false));
        for m in &inst.under {
            let name = s.card(*m).map(|c| v.name(c)).unwrap_or_default();
            let row = vec![
                line_of(kit, &name, false, false, 2).weighted(1.0, true),
                chip(kit, format!("{DETACH}{m}"), "Detach", None, false, false),
            ];
            out.push(Node::row(kit.px(8.0), Bias::CENTER, row));
        }
    }
    if v.duels.attaching == Some(inst.uid) {
        out.push(kit.words("Now click the monster it goes under. Esc to stop.", false, true));
    }
    out
}

/// A card's written effects by their short names: what each needs, and why the rules refuse it now where they do.
fn shortcuts_of(v: &View<'_>, uid: i32) -> Vec<Node> {
    let kit = v.kit;
    let options = v.duels.options(uid);
    if options.is_empty() {
        return Vec::new();
    }
    let key = key_of(DeskAction::DuelShortcut);
    let mut out = vec![kit.label(&format!("Shortcut \u{b7} {}", options.len()), false)];
    for (i, o) in options.iter().enumerate() {
        if o.legal {
            let words = if o.verified { o.label.clone() } else { format!("{} \u{b7} unverified", o.label) };
            let key = key.as_deref().filter(|_| i == 0);
            out.push(chip(kit, format!("{SHORTCUT}{i}"), &words, key, false, true));
        } else {
            let why = o.why.as_deref().unwrap_or("not now");
            out.push(line_of(kit, &format!("{}: {why} \u{b7} by hand: Activate", o.label), false, true, 2));
        }
        if !kotlin::is_blank(&o.needs) {
            out.push(kit.nu_text(&o.needs, Role::Label, kit.colors.quiet, Some(2), TextAlign::Left));
        }
    }
    out
}

/// `TurnTally`: this turn's counts and the locks written down, each with a way to lift it; nothing where there is nothing.
pub(super) fn turn_tally(v: &View<'_>, viewer: Option<i32>) -> Vec<Node> {
    let (kit, s) = (v.kit, v.state());
    let Some(tally) = v.duels.tally(v.app, viewer) else { return Vec::new() };
    let mut lines = tally.words(s);
    lines.truncate(lines.len().saturating_sub(tally.locks.len()));
    if lines.is_empty() && s.locks.is_empty() {
        return Vec::new();
    }
    let mut inside = vec![kit.section("This turn")];
    inside.extend(lines.iter().map(|line| line_of(kit, line, false, false, 2)));
    for lock in s.locks.iter() {
        let words = format!("Locked: {}, {}", lock.text, words::until_words(&lock.until));
        let lift = glyph(kit, &format!("{LIFT}{}", lock.id), "\u{d7}", "Lift the lock", None);
        let row = vec![line_of(kit, &words, false, false, 3).weighted(1.0, true), lift];
        inside.push(Node::row(0, Bias::START, row));
    }
    let (x, y) = (kit.px(12.0), kit.px(6.0));
    let counts =
        Node::column(0, Bias::START, inside).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)]);
    vec![counts, Node::space().with(Modifier::Height(kit.px(12.0)))]
}

/// The keys the inspector's foot lists, and what each does there, the arrows first.
pub(super) fn key_rows() -> Vec<(String, &'static str)> {
    let rows = [
        (DeskAction::DuelDefault, "Default"),
        (DeskAction::DuelSummon, "Summon"),
        (DeskAction::DuelSet, "Set"),
        (DeskAction::DuelActivate, "Activate"),
        (DeskAction::DuelGrave, "To GY"),
        (DeskAction::DuelBanish, "Banish"),
        (DeskAction::DuelHand, "To hand"),
        (DeskAction::DuelDraw, "Draw"),
        (DeskAction::DuelNextPhase, "Next phase"),
        (DeskAction::DuelEndTurn, "End turn"),
        (DeskAction::DuelCommand, "Command"),
        (DeskAction::Undo, "Undo"),
        (DeskAction::DuelFocusAct, "Act on the focus"),
        (DeskAction::DuelPick, "Pick up"),
        (DeskAction::DuelCoordinates, "Coordinates"),
    ];
    let key = |a: DeskAction| {
        let row =
            desk_shortcuts::ALL.iter().find(|r| r.action == a && (r.scope == DeskScope::Duel || a == DeskAction::Undo));
        row.map(|r| desk_shortcuts::kbd(&r.chord, cfg!(target_os = "macos")))
    };
    let arrows = ("\u{2190} \u{2191} \u{2192} \u{2193}".to_string(), "Walk the table");
    std::iter::once(arrows).chain(rows.into_iter().filter_map(|(a, does)| Some((key(a)?, does)))).collect()
}

/// `watcherRows`: the keys whoever watches a match has: Esc, the arrows to read its cards, and the coordinates. A player's
/// would only be refused.
fn watcher_rows(running: bool) -> Vec<(String, &'static str)> {
    let esc = if running { "Stop the match" } else { "Back to your duel" };
    let rest = key_rows().into_iter().filter(|(_, does)| ["Walk the table", "Coordinates"].contains(does));
    super::chrome::key_of(DeskAction::Dismiss).map(|key| (key, esc)).into_iter().chain(rest).collect()
}

/// The keys a replay has on the table: a player's do nothing there.
fn replay_rows() -> Vec<(String, &'static str)> {
    let rows = [
        (DeskAction::ReplayBack, "Step back"),
        (DeskAction::ReplayForward, "Step on"),
        (DeskAction::ReplayBackPhase, "Phase back"),
        (DeskAction::ReplayForwardPhase, "Phase on"),
        (DeskAction::ReplayBackTurn, "Turn back"),
        (DeskAction::ReplayForwardTurn, "Turn on"),
        (DeskAction::ReplayStart, "The start"),
        (DeskAction::ReplayEnd, "The end"),
        (DeskAction::ReplayPlay, "Play or pause"),
        (DeskAction::ReplayBranch, "What if"),
        (DeskAction::ReplayDelete, "Cut the step"),
        (DeskAction::DuelSolve, "Solve the turn"),
    ];
    let key = |a: DeskAction| {
        let row = desk_shortcuts::ALL.iter().find(|r| r.action == a && r.scope == DeskScope::Replay);
        row.map(|r| desk_shortcuts::kbd(&r.chord, cfg!(target_os = "macos")))
    };
    rows.into_iter().filter_map(|(a, does)| Some((key(a)?, does))).collect()
}

/// `Keys`: a key's name, where there are keys to press.
pub(super) fn keys(kit: &Kit, words: &str) -> Option<Node> {
    kit.has_keys().then(|| kit.keys(words))
}

/// `KeyCheat`: the keys that matter most, two to a row, and the word that folds them away; none where there are none to press
/// (B123).
fn key_cheat(kit: &Kit, shown: bool, rows: &[(String, &'static str)]) -> Option<Node> {
    if !kit.has_keys() {
        return None;
    }
    let (word, caption) = if shown { ("Hide", "Hide the keys") } else { ("Show", "Show the keys") };
    let head = Node::row(
        0,
        Bias::CENTER,
        vec![kit.section("Keys").weighted(1.0, true), action(kit, KEYS, word, ActionStyle::default(), Some(caption))],
    )
    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(kit.px(12.0), 0, kit.px(4.0), 0)]);
    let mut inside = vec![Node::space().with(Modifier::Height(kit.px(12.0))), head];
    if shown {
        let gap = kit.px(8.0);
        let one = |(chord, does): &(String, &'static str)| {
            let key = keys(kit, chord).map(|key| key.outside(vec![Modifier::WidthIn(kit.px(44.0), INFINITY)]));
            let words = line_of(kit, does, false, false, 1);
            Node::row(gap, Bias::CENTER, key.into_iter().chain([words]).collect()).weighted(1.0, true)
        };
        let lines = rows.chunks(2).map(|pair| {
            let mut row: Vec<Node> = pair.iter().map(one).collect();
            if pair.len() == 1 {
                row.push(Node::space().weighted(1.0, true));
            }
            Node::row(gap, Bias::START, row)
        });
        let pad = kit.px(12.0);
        inside.push(Node::column(0, Bias::START, lines.collect()).outside(vec![Modifier::Padding(
            pad,
            0,
            pad,
            kit.px(10.0),
        )]));
    }
    Some(Node::column(0, Bias::START, inside).with(Modifier::FillMaxWidth))
}

/// `ProposalBar`: the other seat asks to move on, for the turn player to answer.
pub(super) fn proposal(kit: &Kit, duels: &Duels, s: &DuelState, width: i32) -> Option<Node> {
    let p = s.proposal.as_ref()?;
    let what = if p.end {
        "end the turn".to_string()
    } else {
        format!("go to the {} Phase", p.phase.map_or("null", |phase| phase.label()))
    };
    // On one screen it answers for the turn player; over the network only the turn player's own does, and never a watcher's.
    let answers = !duels.between_two() || !duels.watching() && duels.my_seat() == s.active;
    let words = if answers {
        format!("{} asks to {what}", words::seat_name(s, p.seat))
    } else {
        format!("Waiting for {} to answer: {what}", words::seat_name(s, s.active))
    };
    let mut row = vec![line_of(kit, &words, answers, false, 1).weighted(1.0, true)];
    if answers {
        row.push(action(kit, GO_ON, "Go on", ActionStyle::default(), None));
        row.push(action(kit, NOT_YET, "Not yet", ActionStyle::default(), None));
    }
    Some(Node::row(0, Bias::CENTER, row).outside(vec![
        Modifier::Width(width),
        Modifier::HeightIn(kit.px(40.0), INFINITY),
        over(kit),
        Modifier::Padding(kit.px(12.0), 0, kit.px(4.0), 0),
    ]))
}

/// `DuelOverBar`: who won, and how, and what comes `after`, the one sentence under the other where they do not fit side by side.
pub(super) fn over_bar(
    kit: &Kit,
    (duels, app): (&Duels, &App),
    s: &DuelState,
    end: (Option<i32>, &str),
    (width, height): (i32, i32),
) -> Node {
    let (x, y) = (kit.px(12.0), kit.px(8.0));
    let mut words = vec![kit.words(&over_words(s, end), true, false)];
    let after = match &duels.net.room {
        // At the desk the lobby is a window, and a press away.
        Some(room) if !app.guest => room.after().map(|_| "End it in the lobby to play again."),
        Some(room) => room.after(),
        // A room says its own; neither is offered to who watches a match of Ai's.
        None => (!duels.networked() && !duels.spectating()).then_some(AFTER),
    };
    words.extend(after.map(|after| kit.words(after, false, true)));
    if after.is_some() && duels.net.room.is_some() && !app.guest {
        words.push(action(kit, LOBBY, "The lobby", ActionStyle { opens: true, ..ActionStyle::default() }, None));
    }
    let first = Node::flow(kit.px(12.0), Along::Start, 0, words);
    let mut offers = net_games::offers(kit, duels, app);
    offers.extend(own_match::offers(kit, duels));
    let held = if offers.is_empty() {
        first
    } else {
        Node::column(0, Bias::START, std::iter::once(first).chain(offers).collect())
    };
    held.outside(vec![
        Modifier::WidthIn(0, width),
        Modifier::HeightIn(0, height),
        over(kit),
        Modifier::Padding(x, y, x, y),
    ])
}

/// What is pressed beside the table is done; whether it was one of these.
pub(super) fn chose(app: &mut App, duels: &mut Duels, name: &str) -> bool {
    if let Some(uid) = name.strip_prefix(DETACH).and_then(|n| n.parse().ok()) {
        duels.verb(app, uid, DuelVerb::Detach, Aim::default());
    } else if let Some(i) = name.strip_prefix(SHORTCUT).and_then(|n| n.parse::<usize>().ok()) {
        let used = duels.reading(app).and_then(|uid| Some((uid, duels.options(uid).get(i)?.effect.clone())));
        if let Some((uid, effect)) = used {
            duels.use_shortcut(app, uid, Some(&effect));
        }
    } else if let Some(id) = name.strip_prefix(FORGET) {
        duels.forget_ruling(id);
    } else if let Some(id) = name.strip_prefix(LIFT).and_then(|n| n.parse().ok()) {
        duels.do_one(app, DuelAction::Unlock(action::Unlock { id }));
    } else {
        match name {
            KEYS => app.update_settings(|s| s.duel.keys_shown = !s.duel.keys_shown),
            GO_ON => {
                duels.answer_proposal(app, true);
            }
            NOT_YET => {
                duels.answer_proposal(app, false);
            }
            _ => return false,
        }
    }
    true
}
