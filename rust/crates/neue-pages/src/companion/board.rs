//! `MatchBoard.kt`, and `DuelCompanion.kt`'s notes and Standby: the round clock, both totals with their quick changes, what
//! changed last, and the ways on. A tap's name is what it does: `c:start`, `c:me:-500`, `c:cards`.

use neue_core::companion::session::{CompanionSession, Player, round_time};
use neue_core::prep::policy::ON_PAPER;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, Modifier, Node};
use neue_kit::text::Caret;
use skia_safe::textlayout::TextAlign;

use super::{Companion, Dialog, Field, Panel, at_least, dialog, dialogs, line, over, says, span};

/// A life total's four quick changes: the name its tap has, and its words.
pub const QUICK: [(&str, &str); 4] =
    [("-500", "\u{2212}500"), ("-1000", "\u{2212}1000"), ("+500", "+500"), ("half", "Half")];

/// A player's word in a tap's name.
pub fn key(player: Player) -> &'static str {
    match player {
        Player::Me => "me",
        Player::Other => "other",
    }
}

fn action(kit: &Kit, name: &str, words: &str, style: ActionStyle) -> Node {
    kit.action(words, style).named(name)
}

const PLAIN: ActionStyle = ActionStyle { primary: false, toggled: None, opens: false, goes: false, disabled: false };
const OPENS: ActionStyle = ActionStyle { opens: true, ..PLAIN };
const GOES: ActionStyle = ActionStyle { goes: true, ..PLAIN };

/// The match board on a page of this size, in pixels.
pub(super) fn board(kit: &Kit, companion: &Companion, session: &CompanionSession, page: (i32, i32)) -> Node {
    let px = |dp: f32| kit.px(dp);
    let wide = page.0 as f32 / kit.density;
    let split = wide >= 736.0;
    let inset = if wide < 600.0 { 16.0 } else { 24.0 };
    let measure = if split { span(8) } else { span(5) };
    let bar = Node::row(
        0,
        Bias::CENTER,
        vec![
            says(kit.glyph("\u{d7}", false, false), "c:close", "Close Duel companion").outside(vec![kit.flush_start()]),
            line(kit, "Duel companion", true, false, TextAlign::Left).weighted(1.0, true),
            action(kit, "c:standby", "Standby", PLAIN),
            action(kit, "c:more", "More", OPENS),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, at_least(px(48.0))]);
    let mut parts = vec![bar];
    if let Some(problem) = &companion.problem {
        parts.push(kit.words(problem, false, true));
    }
    parts.push(middle(kit, companion, session, split).weighted(1.0, true));
    let ways = Node::flow(
        0,
        Along::Between,
        0,
        vec![
            action(kit, "c:cards", "Cards", GOES).outside(vec![kit.flush_start()]),
            action(kit, "c:notes", "Notes", GOES),
            action(kit, "c:next-game", "Next game", OPENS),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, at_least(px(48.0))]);
    parts.push(ways);
    let column = Node::column(0, Bias::START, parts).outside(vec![
        Modifier::WidthIn(0, px(measure + inset * 2.0)),
        Modifier::FillMaxSize,
        Modifier::Padding(px(inset), 0, px(inset), 0),
    ]);
    let under = Node::stack((Bias::CENTER, Bias::START), vec![column]).with(Modifier::FillMaxSize);
    over(under, companion.panel.map(|panel| dialogs::panel(kit, companion, session, panel, page)))
}

/// The clock, the totals and the last changes: one under another, or the clock and the changes beside the totals where the
/// board is wide; in the middle of what the bars leave, scrolling where they do not fit.
fn middle(kit: &Kit, companion: &Companion, session: &CompanionSession, split: bool) -> Node {
    let (kit, session, now, by) = (kit.clone(), session.clone(), companion.now, companion.scrolls.board);
    Node::build((Bias::START, Bias::START), move |room: Constraints| {
        let px = |dp: f32| kit.px(dp);
        let gap = px(if room.max_height as f32 / kit.density >= 520.0 { 48.0 } else { 24.0 });
        let clock = clock(&kit, &session, session.timer.seconds_at(now));
        let recent = recent(&kit, &session);
        // It keeps what a player at an event keeps on paper, and says so (B1887).
        let paper = kit.words(ON_PAPER, false, true);
        let parts = if split {
            let beside = Node::column(gap, Bias::START, vec![clock, recent]).weighted(3.0, true);
            let both = Node::row(px(32.0), Bias::CENTER, vec![beside, life(&kit, &session).weighted(4.0, true)]);
            Node::column(px(8.0), Bias::START, vec![both, paper])
        } else {
            let life = life(&kit, &session).outside(vec![Modifier::FillMaxWidth]);
            Node::column_along(
                gap,
                Along::At(Bias::CENTER),
                Bias::START,
                vec![clock, life, Node::column(px(16.0), Bias::START, vec![recent, paper])],
            )
        };
        parts.outside(vec![
            Modifier::Named("s:board".to_string()),
            Modifier::FillMaxWidth,
            Modifier::VerticalScrolled(px(30.0), by),
            at_least(room.max_height),
            Modifier::Padding(0, px(24.0), 0, px(24.0)),
        ])
    })
    .with(Modifier::FillMaxWidth)
}

/// The round clock (`RoundClock`): its state in words, the time with what a tap does to it, a minute more, and Time.
fn clock(kit: &Kit, session: &CompanionSession, seconds: i64) -> Node {
    let px = |dp: f32| kit.px(dp);
    let timer = &session.timer;
    let extra = if timer.extension > 0 { format!(" \u{b7} +{} min", timer.extension) } else { String::new() };
    let state = if seconds < 0 { "Over time" } else { "Round timer" };
    let operation = if timer.running() {
        "Pause"
    } else if timer.banked_ms > 0 {
        "Resume"
    } else {
        "Start"
    };
    let time = round_time(seconds);
    let run = Node::row(px(16.0), Bias::CENTER, vec![kit.title(&time, false), kit.words(operation, true, false)])
        .with(at_least(px(48.0)));
    let row = Node::row(
        0,
        Bias::CENTER,
        vec![
            says(run, "c:start", format!("{operation} timer, {time}")).weighted(1.0, true),
            action(kit, "c:longer", "+1 min", PLAIN),
            action(kit, "c:time", "Time", OPENS),
        ],
    )
    .with(Modifier::FillMaxWidth);
    Node::column(0, Bias::START, vec![kit.label(&format!("{state}{extra}"), false), row]).with(Modifier::FillMaxWidth)
}

/// Both totals (`LifePoints`), each over its four quick changes.
fn life(kit: &Kit, session: &CompanionSession) -> Node {
    let px = |dp: f32| kit.px(dp);
    let totals = session.totals();
    let player = |who: Player| {
        let life = totals.of(who);
        let mut total = vec![kit.title(&life.to_string(), false)];
        if life < 100_000 {
            total.push(line(kit, "Change\u{2026}", false, true, TextAlign::Right).weighted(1.0, true));
        }
        let change = Node::column(
            0,
            Bias::START,
            vec![kit.label(who.label(), false), Node::row(0, Bias::CENTER, total).with(Modifier::FillMaxWidth)],
        )
        .outside(vec![Modifier::FillMaxWidth, at_least(px(72.0))]);
        let mut parts =
            vec![says(change, format!("c:life:{}", key(who)), format!("{}, {life} life points", who.label()))];
        for pair in QUICK.chunks(2) {
            let quick = pair.iter().map(|(name, words)| {
                let word = Node::row(0, Bias::CENTER, vec![kit.words(words, false, false)]).with(at_least(px(48.0)));
                says(word, format!("c:{}:{name}", key(who)), format!("{} \u{b7} {words} LP", who.label()))
                    .weighted(1.0, true)
            });
            parts.push(Node::row(0, Bias::START, quick.collect()).with(Modifier::FillMaxWidth));
        }
        Node::column(0, Bias::START, parts).weighted(1.0, true)
    };
    Node::row(px(16.0), Bias::START, Player::ENTRIES.map(player).into())
}

/// The game, and the last two changes of the match (`RecentChanges`).
fn recent(kit: &Kit, session: &CompanionSession) -> Node {
    let px = |dp: f32| kit.px(dp);
    let changed = !session.history.is_empty();
    let head = Node::row(
        0,
        Bias::CENTER,
        vec![
            kit.label(&format!("Game {}", session.totals().game), false).weighted(1.0, true),
            action(kit, "c:history", "History", ActionStyle { disabled: !changed, ..OPENS }),
            action(kit, "c:undo", "Undo", ActionStyle { disabled: !changed, ..PLAIN }),
        ],
    )
    .with(Modifier::FillMaxWidth);
    let mut lines = Vec::new();
    if !changed {
        lines.push(kit.words("Tap a total to change life points.", false, true));
    }
    let last = session.history.len();
    lines.extend((last.saturating_sub(2)..last).rev().map(|i| history_line(kit, session, i)));
    let lines = Node::column(0, Bias::START, lines).outside(vec![Modifier::FillMaxWidth, at_least(px(48.0))]);
    Node::column(0, Bias::START, vec![head, lines]).with(Modifier::FillMaxWidth)
}

/// One change of the match: what the clock showed, and the change in words (`HistoryLine`).
pub(super) fn history_line(kit: &Kit, session: &CompanionSession, i: usize) -> Node {
    let seconds = session.history.get(i).map_or(0, |entry| entry.seconds);
    let words = kit.words(&session.description(i), false, i + 1 != session.history.len());
    Node::row(kit.px(16.0), Bias::CENTER, vec![kit.words(&round_time(seconds), false, true), words.weighted(1.0, true)])
        .outside(vec![Modifier::FillMaxWidth, at_least(kit.px(24.0))])
}

/// The match's notes (`MatchNotes`): one field that fills the page under what it is.
pub(super) fn notes(kit: &Kit, companion: &Companion, session: &CompanionSession, page: (i32, i32)) -> Node {
    let px = |dp: f32| kit.px(dp);
    let bar = Node::row(
        0,
        Bias::CENTER,
        vec![
            action(kit, "c:home", "Back", PLAIN).outside(vec![kit.flush_start()]),
            kit.words("Match notes", true, false).weighted(1.0, true),
            action(kit, "c:clear-notes", "Clear", ActionStyle { disabled: session.notes.is_empty(), ..OPENS }),
        ],
    )
    .outside(vec![Modifier::FillMaxWidth, at_least(px(48.0))]);
    let said = companion.problem.as_deref().unwrap_or("Saved on this device. Notes stay between matches.");
    let mut inside = Vec::new();
    if session.notes.is_empty() {
        inside.push(kit.words("Write a note\u{2026}", false, true));
    }
    let typing = companion.field == Some(Field::Notes);
    let text =
        kit.typed(&session.notes, typing.then(|| Caret::at(companion.caret)), companion.composing.filter(|_| typing));
    inside.push(text.outside(vec![Modifier::Silent, Modifier::FillMaxWidth]));
    let field = Node::stack((Bias::START, Bias::START), inside)
        .with(Modifier::VerticalScrolled(px(30.0), companion.scrolls.notes))
        .outside(vec![
            Modifier::Padding(0, px(24.0), 0, px(24.0)),
            Modifier::FillMaxWidth,
            Modifier::FillMaxHeight,
            Modifier::Named(Field::Notes.name().to_string()),
            Modifier::Describes("Match notes".to_string()),
            Modifier::Editable(session.notes.clone()),
            Modifier::Named("s:notes".to_string()),
        ])
        .weighted(1.0, true);
    let column = Node::column(0, Bias::START, vec![bar, kit.words(said, false, true), field]).outside(vec![
        Modifier::WidthIn(0, px(span(6))),
        Modifier::FillMaxSize,
        Modifier::Padding(px(16.0), 0, px(16.0), 0),
    ]);
    let under = Node::stack((Bias::CENTER, Bias::START), vec![column])
        .outside(vec![Modifier::FillMaxSize, Modifier::Padding(0, 0, 0, companion.ime)]);
    let question = companion.clearing.then(|| {
        dialog(
            kit,
            companion,
            Dialog {
                title: "Clear match notes?",
                description: Some(
                    "This removes all notes from this device. Your timer and life points stay as they are.",
                ),
                width: span(5),
                body: Vec::new(),
                footer: vec![
                    action(kit, "c:cancel", "Cancel", PLAIN),
                    action(kit, "c:clear", "Clear notes", ActionStyle { primary: true, ..PLAIN }),
                ],
            },
            page,
        )
    });
    over(under, question)
}

/// Standby: both totals and how to come back, quiet on Dark, and nothing that moves.
pub(super) fn standby(kit: &Kit, session: &CompanionSession) -> Node {
    let px = |dp: f32| kit.px(dp);
    let totals = session.totals();
    let player = |who: Player| {
        let total = kit.nu_text(&totals.of(who).to_string(), Role::Title, kit.colors.quiet, Some(1), TextAlign::Left);
        Node::column(0, Bias::START, vec![kit.label(who.label(), true), total])
    };
    let row = Node::row(px(48.0), Bias::START, Player::ENTRIES.map(player).into());
    let column = Node::column_along(
        px(24.0),
        Along::At(Bias::CENTER),
        Bias::CENTER,
        vec![row, kit.label("Tap to return", true)],
    )
    .with(Modifier::FillMaxSize);
    says(column, "c:wake", "Return to match")
}

/// The panel a total's tap opens, by the name of its box.
pub fn life_panel(name: &str) -> Option<Panel> {
    let who = name.strip_prefix("c:life:")?;
    Player::ENTRIES.into_iter().find(|p| key(*p) == who).map(Panel::Life)
}
