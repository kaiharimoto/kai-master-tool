//! `MatchDialog.kt` and `CompanionDeck.kt`'s chooser: what a tap on the board opens over it.

use neue_core::companion::cards;
use neue_core::companion::session::{self, CompanionSession, LifeChange, Player, ROUNDS, RoundTimer};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::text::Caret;
use skia_safe::textlayout::TextAlign;

use super::board::history_line;
use super::{Companion, Decks, Dialog, Field, Panel, at_least, dialog, says, span};
use crate::builder::BuilderState;

const PLAIN: ActionStyle = ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };
const OPENS: ActionStyle = ActionStyle { opens: true, ..PLAIN };
const PRIMARY: ActionStyle = ActionStyle { primary: true, ..PLAIN };

/// The companion's looks, by the word a match keeps: none is the app's own.
pub const LOOKS: [(Option<&str>, &str, &str); 4] = [
    (None, "c:look:app", "App"),
    (Some("light"), "c:look:light", "Light"),
    (Some("dark"), "c:look:dark", "Dark"),
    (Some("material"), "c:look:material", "Material"),
];

/// A total's three operations, and the names of their taps.
pub const OPERATIONS: [(LifeChange, &str); 3] =
    [(LifeChange::Subtract, "c:op:subtract"), (LifeChange::Add, "c:op:add"), (LifeChange::Set, "c:op:set")];

/// The pad's keys, a row a line; each is a tap `c:key:<key>`.
pub const KEYS: [[&str; 3]; 4] = [["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], ["Delete", "0", "00"]];

/// The tap of a pad's key.
pub const KEY: &str = "c:key:";

/// The tap of a round's length, in minutes.
pub const ROUND: &str = "c:minutes:";

/// The tap of a deck in the chooser: the builder's, or a saved one by its id.
pub const CHOOSE: &str = "c:choose:";

fn action(kit: &Kit, name: &str, words: &str, style: ActionStyle) -> Node {
    kit.action(words, style).named(name)
}

/// The options of a choice in a row, each named for its tap; spread over the row when it is a phone's (`fill`).
fn choices(kit: &Kit, options: impl IntoIterator<Item = (String, String, bool)>, fill: bool) -> Node {
    let options = options.into_iter().map(|(name, words, chosen)| {
        let option = kit.chosen_word(&words, chosen, chosen).named(name);
        if fill { option.weighted(1.0, true) } else { option }
    });
    let row = Node::row(0, Bias::CENTER, options.collect());
    if fill { row.with(Modifier::FillMaxWidth) } else { row }
}

fn under(kit: &Kit, node: Node, top: f32, bottom: f32) -> Node {
    node.outside(vec![Modifier::Padding(0, kit.px(top), 0, kit.px(bottom))])
}

/// The board's dialog open: `MatchDialog`.
pub(super) fn panel(
    kit: &Kit,
    companion: &Companion,
    session: &CompanionSession,
    panel: Panel,
    page: (i32, i32),
) -> Node {
    let cancel = || action(kit, "c:cancel", "Cancel", PLAIN);
    let done = || action(kit, "c:cancel", "Done", PLAIN);
    let plain = |title, description, body, footer| Dialog { title, description, width: span(5), body, footer };
    match panel {
        Panel::Options => {
            let body = options(kit, companion, session);
            dialog(kit, companion, plain("Duel companion", None, body, vec![done()]), page)
        }
        Panel::Timer => dialog(kit, companion, set_time(kit, companion, &session.timer), page),
        Panel::Life(player) => {
            let title = format!("{} \u{b7} Life points", player.label());
            dialog(kit, companion, life_pad(kit, companion, session, player, &title), page)
        }
        Panel::History => {
            let mut body: Vec<Node> = (0..session.history.len()).rev().map(|i| history_line(kit, session, i)).collect();
            body.push(kit.words("Game 1 \u{b7} Both at 8000", false, true));
            let undo = ActionStyle { disabled: session.history.is_empty(), ..PLAIN };
            let footer = vec![action(kit, "c:undo", "Undo", undo), done()];
            dialog(kit, companion, plain("Life point history", None, body, footer), page)
        }
        Panel::NextGame => {
            let words = "Both players return to 8000 LP. The timer, notes and history stay in place.";
            let footer = vec![cancel(), action(kit, "c:begin-game", "Next game", PRIMARY)];
            dialog(kit, companion, plain("Next game?", Some(words), Vec::new(), footer), page)
        }
        Panel::NewMatch => {
            let words = format!(
                "Reset the timer to {} minutes, restore both players to 8000 LP and clear the history. Your notes stay \
                 on this device.",
                session.timer.minutes
            );
            let footer = vec![cancel(), action(kit, "c:begin-match", "New match", PRIMARY)];
            dialog(kit, companion, plain("Start a new match?", Some(&words), Vec::new(), footer), page)
        }
    }
}

/// More (`MatchOptions`): the companion's look, the timer, a new match, and the shortcut where the launcher takes one.
fn options(kit: &Kit, companion: &Companion, session: &CompanionSession) -> Vec<Node> {
    let looks = LOOKS.map(|(word, name, words)| (name.to_string(), words.to_string(), session.look.as_deref() == word));
    let flush = |node: Node| node.outside(vec![kit.flush_start()]);
    let mut out = vec![
        kit.label("Appearance for this screen", false),
        flush(choices(kit, looks, false)),
        under(kit, kit.label("Match", false), 24.0, 0.0),
        flush(action(kit, "c:time", "Set timer", OPENS)),
        flush(action(kit, "c:new-match", "New match", OPENS)),
    ];
    if companion.pinnable {
        out.push(under(kit, kit.label("Home screen", false), 24.0, 0.0));
        out.push(flush(action(kit, "c:pin", "Add shortcut", OPENS)));
        if let Some(asked) = companion.pinned {
            let words = if asked {
                "Confirm the shortcut when your launcher asks."
            } else {
                "Your launcher could not add the shortcut."
            };
            out.push(kit.words(words, false, true));
        }
    }
    out
}

/// A field of the dialog on show, `modifier` its width: with its caret while it has the keys.
fn field(kit: &Kit, companion: &Companion, which: Field, value: &str, label: Option<&str>, placeholder: &str) -> Node {
    let typing = companion.field == Some(which);
    kit.field_typed(
        value,
        label,
        placeholder,
        typing.then(|| Caret::at(companion.caret)),
        companion.composing.filter(|_| typing),
    )
    .outside(vec![Modifier::FillMaxWidth])
    .named(which.name())
}

/// Time (`SetTime`): the round's minutes, typed or chosen, and a minute added taken back.
fn set_time<'a>(kit: &Kit, companion: &Companion, timer: &RoundTimer) -> Dialog<'a> {
    let minutes = session::amount(&companion.minutes).filter(|m| (1..=session::MOST_MINUTES).contains(m));
    let rounds = ROUNDS.map(|m| (format!("{ROUND}{m}"), m.to_string(), minutes == Some(m)));
    let mut body = vec![
        field(kit, companion, Field::Minutes, &companion.minutes, Some("Minutes"), ""),
        choices(kit, rounds, true),
    ];
    if minutes.is_none() {
        body.push(kit.words("Enter 1 to 999 minutes.", false, false));
    }
    if timer.extension > 0 {
        body.push(action(kit, "c:shorter", "Remove 1 added minute", PLAIN).outside(vec![kit.flush_start()]));
    }
    if !timer.fresh() {
        body.push(kit.words("Reset stops the timer and clears elapsed time and added minutes.", false, true));
    }
    body.push(kit.words("New matches use this duration. The timer keeps counting below zero.", false, true));
    let save = if timer.fresh() { "Save" } else { "Reset timer" };
    let footer = vec![
        action(kit, "c:cancel", "Cancel", PLAIN),
        action(kit, "c:save-time", save, ActionStyle { disabled: minutes.is_none(), ..PRIMARY }),
    ];
    Dialog { title: "Round timer", description: None, width: span(5), body, footer }
}

/// What the pad would make of a total: none while its amount is no amount.
pub fn after(companion: &Companion, session: &CompanionSession, player: Player) -> Option<i32> {
    session::amount(&companion.digits).map(|amount| companion.operation.result(session.totals().of(player), amount))
}

/// A total's pad (`LifePad`): what it would be, taken off, added or set, by keys of the pad's own or the keyboard's.
fn life_pad<'a>(
    kit: &Kit,
    companion: &Companion,
    session: &CompanionSession,
    player: Player,
    title: &'a str,
) -> Dialog<'a> {
    let before = session.totals().of(player);
    let after = after(companion, session, player);
    let shown = after.map_or(format!("{before} LP"), |after| format!("{before} \u{2192} {after} LP"));
    let operations = OPERATIONS
        .map(|(operation, name)| (name.to_string(), operation.label().to_string(), operation == companion.operation));
    let mut body = vec![
        kit.nu_text(&shown, Role::Title, kit.colors.ink, Some(2), TextAlign::Left),
        choices(kit, operations, true),
        field(kit, companion, Field::Amount, &companion.digits, None, "Amount"),
    ];
    if !companion.digits.is_empty() && after.is_none() {
        body.push(kit.words("Amount too large.", false, false));
    }
    for keys in KEYS {
        let keys = keys.map(|key| {
            kit.action(key, PLAIN)
                .outside(vec![at_least(kit.px(48.0))])
                .named(format!("{KEY}{key}"))
                .weighted(1.0, true)
        });
        body.push(Node::row(0, Bias::START, keys.into()).with(Modifier::FillMaxWidth));
    }
    let changed = after.is_some_and(|after| after != before);
    let footer = vec![
        action(kit, "c:cancel", "Cancel", PLAIN),
        action(kit, "c:apply", "Apply", ActionStyle { disabled: !changed, ..PRIMARY }),
    ];
    Dialog { title, description: None, width: span(3), body, footer }
}

/// The deck chooser over the Cards page: the builder's deck, then every saved one.
pub(super) fn chooser(
    kit: &Kit,
    companion: &Companion,
    session: &CompanionSession,
    builder: &BuilderState,
    page: (i32, i32),
) -> Node {
    let entries = companion.decks.entries();
    let mut body = Vec::new();
    if entries.len() > 6 || !companion.find.is_empty() {
        body.push(field(kit, companion, Field::FindDeck, &companion.find, None, "Find a saved deck"));
    }
    let chosen = session.saved_deck_id.as_deref();
    let name = |name: &str| if kotlin::is_blank(name) { "Untitled deck".to_string() } else { name.to_string() };
    body.push(choice(
        kit,
        CHOOSE,
        &name(&builder.name),
        &format!("In builder \u{b7} Main {}", builder.deck.main.len()),
        chosen.is_none(),
    ));
    body.push(under(kit, kit.label("Saved decks", false), 24.0, 8.0));
    let matching = cards::matching(entries, &companion.find);
    match &companion.decks {
        Decks::Opening => body.push(kit.words("Opening decks\u{2026}", false, true)),
        Decks::Failed => body.push(action(kit, "c:again", "Try again", PLAIN).outside(vec![kit.flush_start()])),
        Decks::Open(all) if all.is_empty() => body.push(kit.words("No saved decks.", false, true)),
        Decks::Open(_) if matching.is_empty() => body.push(kit.words("No matching decks.", false, true)),
        Decks::Open(_) => {}
    }
    for entry in matching {
        let detail = cards::detail(entry, entries, (companion.zone)(entry.updated_at));
        body.push(choice(
            kit,
            &format!("{CHOOSE}{}", entry.id),
            &name(&entry.name),
            &detail,
            chosen == Some(entry.id.as_str()),
        ));
    }
    let footer = vec![action(kit, "c:cancel", "Cancel", PLAIN)];
    let chooser = Dialog { title: "Choose a deck", description: None, width: span(5), body, footer };
    dialog(kit, companion, chooser, page)
}

/// A deck in the chooser (`DeckChoice`): its name, and which it is under it.
fn choice(kit: &Kit, tap: &str, name: &str, detail: &str, active: bool) -> Node {
    let detail = if active { format!("Selected \u{b7} {detail}") } else { detail.to_string() };
    let detail = kit.nu_text(&detail, Role::Label, kit.colors.quiet, Some(2), TextAlign::Left);
    let pad = kit.px(8.0);
    let column = Node::column(0, Bias::START, vec![kit.words(name, active, false), detail]).outside(vec![
        Modifier::FillMaxWidth,
        at_least(kit.px(48.0)),
        Modifier::Padding(0, pad, 0, pad),
    ]);
    says(column, tap, name)
}
