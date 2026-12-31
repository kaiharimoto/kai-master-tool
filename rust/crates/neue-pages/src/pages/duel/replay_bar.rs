//! A replay's controls, in place of the duel's (`DuelReplay.kt`'s `ReplayBar`): back and on a step, a phase or a turn; it
//! plays either way at a speed; the step just played taken out, a note written here, or the duel played on from here. Under
//! them the timeline, where a press or a drag goes there.

use neue_core::duel::coach::review::Judged;
use neue_core::duel::replay::replays::ReplayUnit;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;

use super::charts::{self, Timeline};
use super::chrome::key_of;
use super::duels::Duels;
use super::replays::{Replay, SPEEDS};
use super::reviews::{ReviewView, mark_of};
use super::table::line_of;
use crate::library::fixed;
use crate::parts::{self, Writing, written};
use crate::shell::App;

/// The timeline's own box, in which every press is the arbiter's.
pub(super) const TIMELINE: &str = "duel:replay:timeline";
/// What a press on it does.
pub(super) const GO_HERE: &str = "Go here";
/// The note's field.
pub(super) const NOTE_FIELD: &str = "duel:replay:note:field";
/// What everything pressed in the bar begins with.
pub(super) const BAR: &str = "duel:replay:";
const NOTE: &str = "duel:replay:note";
/// The page's width, in dp, under which it has a phone's lines: Close was off the end of a small tablet's with large letters.
pub(super) const LINES: f32 = 600.0;
const SPEED: &str = "duel:replay:speed:";

/// The page's width, in dp, under which a decision's sentence has lines of its own.
const JUDGED: f32 = 480.0;

/// The rows, dp: a desk's one, each of a phone's three, and the timeline.
const ROW: f32 = 48.0;
const PHONE_ROW: f32 = 44.0;
const TIMELINE_H: f32 = 28.0;
/// The bar's sides, dp.
const SIDE: f32 = 12.0;

/// What is written at this moment, and the field when it has the keys; none while nothing is.
pub(super) type Noting<'a> = Option<(&'a str, Option<&'a Writing>)>;

/// What stands round the replay itself, which its bar is drawn from.
pub(super) struct Around<'a> {
    /// The page's width, in pixels.
    pub width: i32,
    pub phone: bool,
    /// It stands beside the table, in the card's column.
    pub beside: bool,
    pub noting: Noting<'a>,
    /// Why its turn cannot be solved from here.
    pub unsolved: Option<String>,
    /// Its review, for a replay that is kept.
    pub review: Option<ReviewView>,
    /// What Ai is called.
    pub ai: &'a str,
}

fn press(name: &str) -> Press {
    Press::new(format!("{BAR}{name}"))
}

fn plain(kit: &Kit, name: &str, label: &str, press_tip: &str, key: Option<DeskAction>) -> Node {
    kit.action(label, ActionStyle::default()).pressing(press(name).tip(press_tip, key.and_then(key_of).as_deref()))
}

/// The steps, shared by the desk's one row and the phone's second.
fn steps(kit: &Kit, r: &Replay, phone: bool) -> Vec<Node> {
    let glyph = |name: &str, glyph: &str, words: &str, key: DeskAction| {
        let press = Press::labelled(format!("{BAR}{name}"), words).tip(words, key_of(key).as_deref());
        kit.glyph(glyph, false, false).pressing(press)
    };
    let mut row = vec![
        glyph("turn-back", "\u{ab}", "A turn back", DeskAction::ReplayBackTurn),
        glyph("back", "\u{2039}", "A step back", DeskAction::ReplayBack),
    ];
    if !phone {
        let style = ActionStyle { toggled: Some(r.playing < 0), ..ActionStyle::default() };
        row.push(kit.action("Back", style).pressing(press("backwards").caption("Play backwards")));
    }
    let primary = ActionStyle { primary: true, ..ActionStyle::default() };
    let play = if r.playing > 0 { "Pause" } else { "Play" };
    row.push(kit.action(play, primary).pressing(press("play").tip("Play", key_of(DeskAction::ReplayPlay).as_deref())));
    row.push(glyph("on", "\u{203a}", "A step on", DeskAction::ReplayForward));
    row.push(glyph("turn-on", "\u{bb}", "A turn on", DeskAction::ReplayForwardTurn));
    row
}

fn edits(kit: &Kit, r: &Replay, around: &Around<'_>) -> Vec<Node> {
    let none = r.at == 0;
    let cut = press("cut")
        .tip("Take out the step just played", key_of(DeskAction::ReplayDelete).as_deref())
        .unless(none, Some("At the start: nothing played to cut"));
    let from = if around.phone { "From here" } else { "Play from here" };
    let unsolved = around.unsolved.as_deref();
    let solve = press("solve")
        .tip(
            "Solve from here: the best turn the written effects allow, for the seat whose turn it is",
            key_of(DeskAction::DuelSolve).as_deref(),
        )
        .unless(unsolved.is_some(), unsolved);
    let mut row = vec![
        kit.action("Cut step", ActionStyle { disabled: none, ..ActionStyle::default() }).pressing(cut),
        plain(kit, "branch", from, "What if: play on from here as a duel of its own", Some(DeskAction::ReplayBranch)),
    ];
    if let Some(review) = &around.review {
        row.extend(reviewing(kit, review, around.ai));
    }
    let style = ActionStyle { disabled: unsolved.is_some(), ..ActionStyle::default() };
    row.push(kit.action("Solve", style).pressing(solve));
    row
}

/// Review and what it found, or how far it is and Stop.
fn reviewing(kit: &Kit, review: &ReviewView, ai: &str) -> Vec<Node> {
    if let Some((done, of)) = review.progress {
        let figure = (of > 0).then(|| format!("{done} of {of}"));
        let stop = kit.action("Stop", ActionStyle::default()).pressing(press("review-stop"));
        return vec![kit.working("Reviewing", figure.as_deref()), stop];
    }
    let tip = if review.stale {
        "The replay was edited since its review: review it again to mark its steps"
    } else {
        "Review: every decision weighed by the app's own search from that seat's view, marked ?!, ? or ??"
    };
    let mut row = vec![plain(kit, "review", if review.reviewed { "Review again" } else { "Review" }, tip, None)];
    if review.lessons > 0 {
        let tip =
            format!("{ai}'s own mistakes in this duel, as lessons for its playbook: you keep the ones worth keeping");
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let teach = kit.action(&format!("Teach {ai} {}", review.lessons), opens);
        row.push(teach.pressing(press("teach").tip(&tip, None)));
    }
    row
}

/// A drop in points, whole where it is.
pub(super) fn points(x: f64) -> String {
    let whole = x.trunc();
    if (x - whole).abs() < f64::EPSILON { format!("{whole:.0}") } else { fixed(x, 1) }
}

/// `Judgement`: the decision just played, its mark and what it gave up, what was better, and the line. To eyes that do not see
/// the seat it was made from, only what it gave up.
fn judgement(kit: &Kit, j: &Judged, sees: bool, narrow: bool) -> Node {
    let (x, y) = (kit.px(SIDE), kit.px(6.0));
    let said = match &j.why {
        Some(why) => vec![kit.words(&format!("Not judged: {why}."), false, true)],
        None => judged(kit, j, sees, narrow),
    };
    Node::column(0, Bias::START, said).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)])
}

/// `narrow` where the sentence has no room between its mark and the way to the better line: it was left a figure wide, and that way
/// ran off the edge.
fn judged(kit: &Kit, j: &Judged, sees: bool, narrow: bool) -> Vec<Node> {
    let mark = mark_of(j);
    let drop = points(j.drop);
    let mut words = if mark.is_some() {
        format!("{drop} points of win chance given up")
    } else {
        format!("Fine: {drop} points of win chance given up at most")
    };
    if sees {
        words = format!("{words} \u{b7} played {}", j.played);
        if j.best != j.played {
            words = format!("{words} \u{b7} better: {}", j.best);
        }
    }
    let mut row = Vec::new();
    row.extend(mark.map(|m| kit.label(&format!("{} {}", m.sign(), m.words()), false)));
    if !narrow {
        row.push(line_of(kit, &words, false, false, 2).weighted(1.0, true));
    }
    if mark.is_some() && sees {
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        row.push(kit.action("Show the better line", goes).pressing(press("better")));
    }
    let mut said = if narrow {
        let flow = Node::flow(kit.px(8.0), Along::Between, 0, row).with(Modifier::FillMaxWidth);
        vec![flow, kit.words(&words, false, false)]
    } else {
        vec![Node::row(kit.px(8.0), Bias::CENTER, row).with(Modifier::FillMaxWidth)]
    };
    if mark.is_some() && sees && !j.line.is_empty() {
        said.push(line_of(kit, &format!("The search's line: {}", j.line.join(" \u{b7} ")), false, true, 2));
    }
    if !j.complete {
        let words = "Not every line was searched within the budget: the numbers are its best estimate.";
        said.push(kit.words(words, false, true));
    }
    said
}

/// A replay not in the library is put there by the person alone.
fn keep(kit: &Kit, r: &Replay) -> Option<Node> {
    let tip = "Keep it with your replays: until then it is only on screen";
    (!r.kept).then(|| plain(kit, "keep", "Keep", tip, None))
}

fn note(kit: &Kit, noting: Noting<'_>) -> Node {
    let Some((text, writing)) = noting else {
        return kit.action("Note", ActionStyle::default()).pressing(Press::new(NOTE));
    };
    let (said, caret) = written(writing, NOTE_FIELD, text);
    kit.dense_typed(said, "A note at this moment", caret).pressing(Press::field(NOTE_FIELD))
}

fn close(kit: &Kit) -> Node {
    kit.action("Close", ActionStyle::default()).pressing(press("close"))
}

/// `ReplayBar`.
pub(super) fn bar(kit: &Kit, r: &Replay, around: &Around<'_>) -> Node {
    let (phone, noting) = (around.phone, around.noting);
    let side = kit.px(SIDE);
    let line = |height: f32, gap: f32, row: Vec<Node>| {
        Node::row(kit.px(gap), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(kit.px(height)),
            Modifier::Padding(side, 0, side, 0),
        ])
    };
    let head = kit.label("Replay", true);
    let name = line_of(kit, r.name(), false, false, 1);
    let stands = kit.label(&format!("{} of {}", r.at, r.record.entries.len()), true);
    let gap = || Node::space().weighted(1.0, true);
    // Where a line holds little, what is said of the moment comes before what is done with the replay.
    let judged = around.review.as_ref().is_some_and(|review| review.here.is_some());
    let narrow = around.beside || phone && (kit.text_scale > 1.0 || judged && parts::under(kit, around.width, JUDGED));
    let (mut rows, mut last) = (Vec::new(), None);
    if phone {
        let mut first = vec![head, name.with(Modifier::FillMaxWidth).weighted(1.0, true)];
        first.extend(keep(kit, r));
        first.push(close(kit));
        rows.push(line(PHONE_ROW, 6.0, first));
        let mut second = steps(kit, r, true);
        second.extend([gap(), stands]);
        rows.push(line(PHONE_ROW, 4.0, second));
        let written = note(kit, noting);
        if noting.is_some() {
            rows.push(line(PHONE_ROW, 6.0, vec![written.with(Modifier::FillMaxWidth).weighted(1.0, true)]));
        } else {
            // Solve was the last of a row that held too much (B237): what does not fit goes on the next line.
            let mut third = vec![written];
            third.extend(edits(kit, r, around));
            let flow = Node::flow(kit.px(6.0), Along::Start, 0, third);
            let edits = Node::stack((Bias::START, Bias::CENTER), vec![flow]).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::HeightIn(kit.px(PHONE_ROW), INFINITY),
                Modifier::Padding(side, 0, side, 0),
            ]);
            // Beside the table they stand over the judgement, which a finger draws up: nothing said that they were under it.
            if narrow && !(around.beside && kit.text_scale <= 1.0) {
                last = Some(edits);
            } else {
                rows.push(edits);
            }
        }
    } else {
        let wide = if r.kept { 180.0 } else { 300.0 };
        let mut start = vec![head, name.outside(vec![Modifier::Width(kit.px(wide))])];
        start.extend(steps(kit, r, false));
        let speeds = SPEEDS.iter().enumerate().map(|(i, speed)| {
            let words = if *speed < 1.0 { "0.5\u{d7}".to_string() } else { format!("{speed:.0}\u{d7}") };
            let on = r.speed.total_cmp(speed).is_eq();
            kit.chosen_word(&words, on, on).pressing(Press::new(format!("{SPEED}{i}")))
        });
        start.extend([Node::row(0, Bias::CENTER, speeds.collect()), stands]);
        let field = note(kit, noting);
        let wide = Modifier::Width(kit.px(220.0));
        let mut end = vec![if noting.is_some() { field.outside(vec![wide]) } else { field }];
        end.extend(edits(kit, r, around));
        end.extend(keep(kit, r));
        end.push(close(kit));
        // Where one line does not hold them all, the replay's steps and what is done with it have a line each: Close was the last
        // of a row, and nothing else closes a replay (B237).
        let row = parts::ends(kit, around.width - 2 * side, kit.px(6.0), start, Node::space(), end);
        rows.push(Node::stack((Bias::START, Bias::CENTER), vec![row]).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.px(ROW), INFINITY),
            Modifier::Padding(side, 0, side, 0),
        ]));
    }
    let drawn = charts::timeline(
        kit,
        &Timeline {
            entries: &r.record.entries,
            at: r.at,
            refused: &r.refused,
            marks: &r.marks,
            review: around.review.as_ref().map(|r| r.marks.clone()).unwrap_or_default(),
        },
    );
    rows.push(Node::space().outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(TIMELINE_H)),
        Modifier::Padding(side, 0, side, 0),
        Modifier::Named(TIMELINE.into()),
        Modifier::Draw(drawn),
        Modifier::FillMaxSize,
    ]));
    let review = around.review.as_ref();
    rows.extend(review.and_then(|r| Some(judgement(kit, r.here.as_ref()?, r.sees, narrow))));
    rows.extend(last);
    Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth)
}

/// Where along the replay a press at `x` pixels goes, the timeline's box standing from `left` to `right`.
pub(super) fn along(r: &Replay, x: f32, (left, right): (f32, f32)) -> usize {
    let steps = r.record.entries.len() as f32;
    if right <= left { 0 } else { ((x - left) / (right - left) * steps).max(0.0) as usize }
}

/// What the bar asks of the page, past the replay itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// Nothing: it is done.
    Nothing,
    /// The note's field, on the page.
    Note,
    /// The keys in the note's field.
    Write,
    /// The turn solved from here.
    Solve,
    /// The replay reviewed.
    Review,
    /// The better line of the decision just played.
    Better,
    /// Ai's mistakes as lessons.
    Teach,
}

/// What is pressed in the bar is done; none where it was not the bar's.
pub(super) fn chose(app: &App, duels: &mut Duels, name: &str) -> Option<Asked> {
    if name == NOTE_FIELD {
        return Some(Asked::Write);
    }
    if let Some(speed) = name.strip_prefix(SPEED).and_then(|i| SPEEDS.get(i.parse::<usize>().ok()?)) {
        duels.speed(*speed);
        return Some(Asked::Nothing);
    }
    match name.strip_prefix(BAR)? {
        "note" => return Some(Asked::Note),
        "solve" => return Some(Asked::Solve),
        "review" => return Some(Asked::Review),
        "review-stop" => duels.stop_review(),
        "better" => return Some(Asked::Better),
        "teach" => return Some(Asked::Teach),
        "turn-back" => duels.step(ReplayUnit::Turn, false),
        "back" => duels.step(ReplayUnit::Group, false),
        "backwards" => duels.play(-1),
        "play" => duels.play(1),
        "on" => duels.step(ReplayUnit::Group, true),
        "turn-on" => duels.step(ReplayUnit::Turn, true),
        "cut" => duels.delete_step(),
        "branch" => duels.branch(app),
        "keep" => duels.keep_open(),
        "close" => duels.close_replay(),
        _ => return None,
    }
    Some(Asked::Nothing)
}

/// The replay's keys (`runDuel` with a replay open), which stand for every one of the table's.
pub(super) fn run(app: &App, duels: &mut Duels, action: DeskAction) {
    match action {
        DeskAction::ReplayBack => duels.step(ReplayUnit::Group, false),
        DeskAction::ReplayForward => duels.step(ReplayUnit::Group, true),
        DeskAction::ReplayBackPhase => duels.step(ReplayUnit::Phase, false),
        DeskAction::ReplayForwardPhase => duels.step(ReplayUnit::Phase, true),
        DeskAction::ReplayBackTurn => duels.step(ReplayUnit::Turn, false),
        DeskAction::ReplayForwardTurn => duels.step(ReplayUnit::Turn, true),
        DeskAction::ReplayStart => duels.seek(0),
        DeskAction::ReplayEnd => duels.seek(usize::MAX),
        DeskAction::ReplayPlay => duels.play(1),
        DeskAction::ReplayDelete => duels.delete_step(),
        DeskAction::ReplayBranch => duels.branch(app),
        _ => {}
    }
}
