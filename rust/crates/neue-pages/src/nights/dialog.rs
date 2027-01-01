//! *Morning report*: what Ai's work came to while the person was away, on one page: the goal and how far, what changed, what waits, what is left, and what
//! is not known. The app's sentences stand first, and under each what it counts, in the words of whoever named it.
//!
//! **It is read in five minutes**: the person's own goal first, then what waits for them, then what changed. Where a sentence counts more than a few
//! things, they are shown a kind at a time, once asked for. What is taken back stays in its place, so the second click of two finds no other thing.

use std::collections::HashSet;

use neue_core::ai::goal::record::{self as goal, Goal};
use neue_core::ai::report::night::report::{Aim, CHANGED, CREW, GOAL, SWARM, TRAY, UNDONE, WAITS};
use neue_core::ai::report::night::taking::NAME;
use neue_core::ai::report::night::telling::{self, Count, Opens, Page, Said};
use neue_core::ai::web::one_line;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{Laid, Line, Nights, Shown};
use crate::ai::{crews, hands, swarm};
use crate::library::written_day;
use crate::shell::{After, App, Dialog, Note};
use crate::{goals, tray};

/// What opens it.
pub(crate) const OPEN: &str = "ai:nights";
/// Its title, and what the palette and a phone's More call it.
pub(crate) const TITLE: &str = "Morning report";
/// What the palette finds it by too.
pub(crate) const WORDS: &[&str] = &["night", "overnight", "what changed", "while I was away", "last night"];
/// The line in Ai's panel, while one was not read.
pub(crate) const LINE: &str = "Morning report";
/// Said once as one is made.
pub(crate) const MADE: &str = "A run of Ai\u{2019}s ended. What it came to is on one page.";
const CLOSE: &str = "nights:close";
const EARLIER: &str = "nights:earlier";
const LATER: &str = "nights:later";
const SEE: &str = "nights:see:";
const UNDO: &str = "nights:undo:";
/// How many things stand under a sentence without being asked for.
const FEW: usize = 5;
/// The goals beside the person's that are told one by one.
const GOALS_TOLD: usize = 2;
/// The person's word on a goal whose proof is there.
const REACHED: &str = "nights:reached:";
const NOT_YET: &str = "nights:not-yet:";
/// Their last word on one taken back.
const UNSAY: &str = "nights:unsay";
/// Then a part of the page and the kind of thing in it, a colon between them: shown, or put away again.
const SHOW: &str = "nights:show:";
/// After an Undo another does nothing for so long, in milliseconds: it was the second click of two.
const TWICE: i64 = 700;
/// The most things listed under one sentence.
pub(super) const MOST: usize = 40;

/// Said where there is none.
pub(super) const NONE: &str =
    "There is none yet. One is made whenever a swarm of yours ends, and each morning for Heavy Swarm.";

/// What of the reports does not read, in sentences.
pub(super) fn cannot_be_read(laid: &Laid) -> Vec<String> {
    let stuck = "What this device last told of cannot be read (ai/run/nights.json), so no new report is made here until it can. \
                 The file is left as it is.";
    let old = "The reports could not be read just now, so a newer one may be missing here.";
    let unread = match laid.unread {
        0 => None,
        1 => Some("1 report cannot be read by this version, and is left as it is.".to_string()),
        n => Some(format!("{n} reports cannot be read by this version, and are left as they are.")),
    };
    let of = [laid.old.then(|| old.to_string()), laid.stuck.then(|| stuck.to_string()), unread];
    of.into_iter().flatten().collect()
}

/// The dialog.
#[derive(Default)]
struct Report {
    /// The files of the page it shows, so that one that comes meanwhile moves nothing under the person; none until the newest are read.
    on: Vec<String>,
    /// Another dialog was opened over it, where the person may have answered something.
    left: bool,
    /// What [`Nights::asked`] was as it turned to the newest.
    asked: u64,
    /// The kind of thing whose list is on show, by its part of the page.
    open: Option<(String, String)>,
    /// The things of the page in the order they were first shown in, which nothing that becomes of them changes.
    order: Vec<String>,
    /// When Undo was pressed last, or a word on a goal given.
    undid: Option<i64>,
    /// The last word on a goal.
    called: Option<Called>,
}

/// Opened on the newest.
pub fn open(app: &mut App) {
    super::read_again(app);
    app.notes.over(MADE);
    let stands = app.top_dialog().is_some_and(|top| top.title(app) == TITLE);
    app.with(|nights: &mut Nights, _| {
        // They are on their way to being read, so nobody has to be told of them.
        nights.tells = false;
        nights.asked += 1;
    });
    if !stands {
        app.open_dialog(Report::default());
    }
}

/// The words of the line that opens it; none where every night was read.
pub(crate) fn line(app: &App) -> Option<String> {
    super::waits(app).then(|| LINE.to_string())
}

fn does(kit: &Kit, words: &str, press: String) -> Node {
    kit.action(words, ActionStyle::default()).pressing(Press::new(press))
}

/// A thing under its sentence: its name, what became of it, and what the person may do with it here.
fn thing(kit: &Kit, app: &App, line: &Line) -> Node {
    let row = &line.row;
    let (name, mut quiet) = row.words(app.assistant());
    quiet.extend(super::name_of(app, &row.deck));
    quiet.extend(
        Some(line.on.as_str()).filter(|on| !on.is_empty()).map(|on| format!("on {}", one_line::quoted(on, 60))),
    );
    let back = row.line.part == UNDONE;
    let mut parts = vec![kit.words(&name, false, back)];
    if !quiet.is_empty() {
        parts.push(kit.words(&quiet.join(" \u{b7} "), false, true));
    }
    let mut ways = Vec::new();
    if opens(line) {
        ways.push(does(kit, "See", format!("{SEE}{}", keyed(line))));
    }
    if is_goal(line) {
        ways.extend(calls(kit, line));
    }
    if line.undo.is_some() {
        ways.push(does(kit, "Undo", format!("{UNDO}{}", keyed(line))));
    } else if back {
        // In the place of its Undo and as high, so that nothing under it moves.
        ways.push(kit.action("Taken back", ActionStyle { disabled: true, ..ActionStyle::default() }));
    }
    parts.extend(row.elsewhere(line.opens).map(|words| kit.words(&words, false, true)));
    if !ways.is_empty() {
        parts.push(Node::flow(0, Along::Start, 0, ways).outside(vec![kit.flush_start()]));
    }
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// Whether a press here opens the record of `line`.
fn opens(line: &Line) -> bool {
    line.opens == Opens::Here && [CREW, SWARM, TRAY].contains(&line.row.line.from.kind.as_str())
}

/// What the person may call a goal.
fn calls(kit: &Kit, line: &Line) -> [Node; 2] {
    let way = |words, of| does(kit, words, format!("{of}{}", keyed(line)));
    [way("Reached", REACHED), way("Not yet", NOT_YET)]
}

/// Whether the goal `line` is of has a sentence of its own at the head of `page`, and is not one of the many that the app set by itself.
pub(super) fn stands_first(page: &Page, line: &Line) -> bool {
    let many = page.aims.iter().filter(|(_, a)| a.by == goal::APP).count() > GOALS_TOLD;
    page.aims.iter().any(|(deck, a)| is_of(line, deck, a) && !(many && a.by == goal::APP))
}

/// Whether `line` is of the goal `aim` of `deck`.
fn is_of(line: &Line, deck: &str, aim: &Aim) -> bool {
    line.row.deck == deck && line.row.item.as_ref().is_some_and(|i| i.id == aim.id)
}

/// Whether `line` is a goal of which the person says whether it is reached.
pub(super) fn is_goal(line: &Line) -> bool {
    line.row.line.part == WAITS && line.row.line.what == GOAL && line.opens == Opens::Here && line.row.item.is_some()
}

/// The person's word on a goal, as it stands on the page until that is closed, with what takes it back.
struct Called {
    deck: String,
    id: String,
    /// What it was, and what their word made of it.
    was: Goal,
    is: Goal,
}

impl Called {
    /// In the words of the goal's own file: a report may have come from elsewhere.
    fn words(&self) -> String {
        let of = telling::goal_called(&self.is.by, &one_line::flat(&self.is.words, NAME));
        if self.is.state == goal::OPEN {
            format!(
                "{of} You said \u{201c}Not yet\u{201d}. The goal is open again, and the next swarm on this deck goes on with it."
            )
        } else {
            format!("{of} You called it reached.")
        }
    }
}

/// What is answered by one press: where, what kind of thing, and of which record.
type Kind = (String, String, String);

/// Whether the write `line` is of is one of those the tray asks about (`asked`), or the draft is: it is answered there.
fn in_tray(app: &App, asked: &HashSet<(String, i32)>, line: &Line) -> bool {
    let (of, from) = (&line.row.line, &line.row.line.from);
    let n = || line.row.item.as_ref()?.id.parse().ok();
    if of.part == WAITS && from.kind == SWARM && of.what == "draft" {
        return opens(line) && line.row.item.as_ref().is_some_and(|i| tray::drafts::asks(app, &from.of, &i.id));
    }
    of.part == WAITS
        && from.kind == CREW
        && of.what == "write"
        && opens(line)
        && n().is_some_and(|n| asked.contains(&(from.of.clone(), n)))
}

/// The questions of the tray among `its`, and how many times the person is asked them ([`tray::turns`]).
fn asked_in(app: &App, its: &[&Line]) -> (usize, usize) {
    let id = |line: &&Line| line.row.item.as_ref().map(|i| i.id.clone()).unwrap_or_default();
    let all: Vec<(&str, String)> =
        its.iter().filter(|l| l.row.line.from.kind == TRAY).map(|l| (l.row.deck.as_str(), id(l))).collect();
    let named: Vec<(&str, &str)> = all.iter().map(|(deck, id)| (*deck, id.as_str())).collect();
    (all.len(), tray::turns(app, &named))
}

/// Whether `line` stands under the sentence of `part`: what was taken back of a swarm's stays where it stood.
fn stands_under(line: &Line, part: &str) -> bool {
    let back = line.row.line.part == UNDONE && line.row.line.from.kind == CREW;
    if back { part == CHANGED } else { line.row.line.part == part }
}

/// What a thing is by, whatever becomes of it.
fn place(line: &Line) -> String {
    let id = line.row.item.as_ref().map_or(line.row.line.from.of.as_str(), |i| i.id.as_str());
    format!("{}:{}:{}:{id}", line.row.on, line.row.deck, line.row.line.what)
}

fn column(kit: &Kit, parts: Vec<Node>) -> Node {
    Node::column(kit.px(tokens().grid.unit as f32), Bias::START, parts).with(Modifier::FillMaxWidth)
}

fn row_of(kit: &Kit, ways: Vec<Node>) -> Node {
    Node::flow(0, Along::Start, 0, ways).outside(vec![kit.flush_start()])
}

/// The goals nobody asked for by name, in a sentence.
fn others(aims: &[&Aim]) -> String {
    let of = |states: &[&str]| aims.iter().filter(|a| states.contains(&a.state.as_str())).count();
    let (done, given_up) = (of(&[goal::DONE]), of(&[goal::DROPPED]));
    let on = aims.len() - done - given_up;
    let each = [(done, "done"), (given_up, "given up"), (on, "not finished")];
    let each: Vec<String> = each.iter().filter(|(n, _)| *n > 0).map(|(n, how)| format!("{n} {how}")).collect();
    format!("The app then set {} goals more by itself: {}.", aims.len(), each.join(", "))
}

impl Report {
    /// Whether the list of `what` under the sentence of `part` is on show.
    fn is_open(&self, part: &str, what: &str) -> bool {
        self.open.as_ref().is_some_and(|(p, w)| p == part && w == what)
    }

    fn shows(&self, kit: &Kit, (part, what): (&str, &str), words: &str) -> Node {
        let words = if self.is_open(part, what) { format!("Hide {words}") } else { format!("Show {words}") };
        does(kit, &words, format!("{SHOW}{part}:{what}"))
    }

    /// The goals: the person's own, each whole, then those the app set, in one sentence where there are many.
    fn goals(&self, kit: &Kit, shown: &Shown) -> Vec<Node> {
        let said: Vec<&str> = shown.said.iter().filter(|s| s.part == GOAL).map(|s| s.words.as_str()).collect();
        let by_app = |i: usize| shown.page.aims.get(i).is_some_and(|(_, a)| a.by == goal::APP);
        let many = (0..said.len()).filter(|i| by_app(*i)).count() > GOALS_TOLD;
        let (own, set): (Vec<usize>, Vec<usize>) = (0..said.len()).partition(|i| !(many && by_app(*i)));
        // Where the person has just said of one what becomes of it, that stands in its place, with the way back.
        let is =
            |i: usize, c: &&Called| shown.page.aims.get(i).is_some_and(|(deck, a)| *deck == c.deck && a.id == c.id);
        let called = |i: usize| self.called.as_ref().filter(|c| is(i, c)).map(|c| Self::says(kit, c));
        // What may be said of it stands right under it, where the way back stands afterwards.
        let asks = |i: usize| {
            let (deck, aim) = shown.page.aims.get(i)?;
            let line = shown.calls.iter().find(|l| is_of(l, deck, aim))?;
            let ways = Node::flow(0, Along::Start, 0, calls(kit, line).into()).outside(vec![kit.flush_start()]);
            Some(column(kit, vec![kit.words(said[i], true, false), ways]))
        };
        let told = |i: &usize| called(*i).or_else(|| asks(*i)).unwrap_or_else(|| kit.words(said[*i], true, false));
        let mut out: Vec<Node> = own.iter().map(told).collect();
        if !set.is_empty() {
            let aims: Vec<&Aim> = set.iter().filter_map(|i| shown.page.aims.get(*i)).map(|(_, a)| a).collect();
            let mut parts = vec![kit.words(&others(&aims), false, false)];
            parts.push(row_of(kit, vec![self.shows(kit, (GOAL, ""), "them")]));
            if self.is_open(GOAL, "") {
                parts.extend(set.iter().map(|i| kit.words(said[*i], false, true)));
            }
            out.push(column(kit, parts));
        }
        let told = |c: &&Called| (0..said.len()).any(|i| own.contains(&i) && is(i, c));
        out.extend(self.called.as_ref().filter(|c| !told(c)).map(|c| Self::says(kit, c)));
        out
    }

    /// Their last word on a goal, and what takes it back.
    fn says(kit: &Kit, called: &Called) -> Node {
        let back = kit.action("Take it back", ActionStyle::default()).pressing(Press::new(UNSAY));
        let back = Node::flow(0, Along::Start, 0, vec![back]).outside(vec![kit.flush_start()]);
        column(kit, vec![kit.words(&called.words(), true, false), back])
    }

    /// Their word on the goal `id` of `deck`.
    fn says_of(&mut self, app: &mut App, (deck, id): (String, String), reached: bool) {
        match goals::says(app, &deck, &id, reached) {
            Ok((was, is)) => self.called = Some(Called { deck, id, was, is }),
            Err(why) => app.notes.say(Note::new(why)),
        }
        super::read_again(app);
    }

    /// Their last word taken back, and where that is refused it says why.
    fn unsays(&mut self, app: &mut App) {
        let Some(called) = self.called.take() else { return };
        if let Err(why) = goals::unsays(app, &called.deck, &called.id, (&called.was, &called.is)) {
            app.notes.say(Note::new(why));
        }
        super::read_again(app);
    }

    /// The things of `its` in the order they were first shown in, each once: what stands of a thing goes before what was taken back of it.
    fn ordered<'a>(&self, its: impl Iterator<Item = &'a Line>) -> Vec<&'a Line> {
        let all: Vec<&Line> = its.collect();
        let stands = |l: &&Line| all.iter().any(|o| o.row.line.part != UNDONE && place(o) == place(l));
        let mut its: Vec<&Line> = all.iter().copied().filter(|l| l.row.line.part != UNDONE || !stands(l)).collect();
        its.sort_by_key(|line| {
            let place = place(line);
            self.order.iter().position(|p| *p == place).unwrap_or(usize::MAX)
        });
        its
    }

    /// What is counted by the sentence of `part`: all of it where that is little, else a kind at a time once it is asked for.
    fn listed(&self, kit: &Kit, app: &App, part: &str, its: &[&Line]) -> Vec<Node> {
        let list = |its: &[&Line]| {
            let more = its.len().saturating_sub(MOST);
            let more = (more > 0).then(|| kit.words(&format!("{more} more."), false, true));
            let its = its.iter().take(MOST).map(|line| thing(kit, app, line));
            its.chain(more).collect::<Vec<Node>>()
        };
        if its.len() <= FEW {
            return list(its);
        }
        let mut kinds: Vec<&str> = Vec::new();
        for line in its {
            if !kinds.contains(&line.row.line.what.as_str()) {
                kinds.push(&line.row.line.what);
            }
        }
        let of = |what: &str| its.iter().filter(|l| l.row.line.what == what).copied().collect::<Vec<&Line>>();
        let ways = kinds.iter().map(|what| self.shows(kit, (part, what), &telling::some(of(what).len(), what)));
        let mut parts = vec![row_of(kit, ways.collect())];
        if let Some(what) = kinds.iter().find(|what| self.is_open(part, what)) {
            parts.extend(list(&of(what)));
        }
        parts
    }

    /// What waits for the person: a line and one press for all of a kind that are answered in one place, and each of the others by itself.
    fn waiting(kit: &Kit, app: &App, its: &[&Line]) -> Vec<Node> {
        let mut ways: Vec<Node> = Vec::new();
        let mut out: Vec<Node> = Vec::new();
        // The tray holds the questions of every deck; a swarm's writes stand in its own conversation, but where the tray asks about them.
        let asked = tray::writes::asked(app);
        let key = |line: &Line| {
            let from = &line.row.line.from;
            if from.kind == TRAY || in_tray(app, &asked, line) {
                return (TRAY.to_string(), String::new(), String::new());
            }
            (from.kind.clone(), line.row.line.what.clone(), from.of.clone())
        };
        // Each kind once, in the order they stand in, with all of its lines.
        let mut kinds: Vec<(Kind, Vec<&Line>)> = Vec::new();
        for line in its {
            let one = key(line);
            // One that opens nothing here stands by itself, and takes no other in.
            match kinds.iter_mut().find(|(kind, all)| *kind == one && opens(line) && opens(all[0])) {
                Some((_, all)) => all.push(line),
                None => kinds.push((one, vec![line])),
            }
        }
        for ((kind, ..), all) in &kinds {
            let [first, _, ..] = all[..] else {
                out.extend(all.iter().map(|line| thing(kit, app, line)));
                continue;
            };
            // What one swarm wrote is asked at once, so it is one question here as it is in the tray.
            let (questions, turns) = asked_in(app, all);
            let (many, what) = (all.len() - questions + turns, first.row.line.what.as_str());
            let alike = all.iter().all(|l| l.row.line.what == what);
            let words = match kind == TRAY {
                true if alike => format!("Answer {}", telling::some(many, what)),
                true => format!("Answer all {many}"),
                false => format!("See {}", telling::some(many, what)),
            };
            ways.push(does(kit, &words, format!("{SEE}{}", keyed(first))));
        }
        let ways = (!ways.is_empty()).then(|| row_of(kit, ways));
        ways.into_iter().chain(out).collect()
    }

    /// The page: the goals, what waits for the person, and then each other sentence with what it counts.
    fn page(&self, kit: &Kit, app: &App, shown: &Shown) -> Vec<Node> {
        let mut out = self.goals(kit, shown);
        // That nothing waits was not said beside a goal that did, and is not said as they answer that: the press stays where it was.
        let none = self.called.is_some() && shown.page.count(WAITS) == Count::Exactly(0);
        let waits = shown.said.iter().filter(|s| s.part == WAITS && !none);
        // What was taken back is told where it stood. The sentence of it stands for what has no such place, and would move all of the page.
        let back = shown.rows.iter().filter(|l| l.row.line.part == UNDONE);
        let in_place = back.clone().count() > 0 && back.clone().all(|l| stands_under(l, CHANGED));
        let told = |s: &&Said| s.part != WAITS && s.part != GOAL && !(s.part == UNDONE && in_place);
        let others = shown.said.iter().filter(told);
        for said in waits.chain(others) {
            let its: Vec<&Line> =
                shown.rows.iter().filter(|l| said.part == WAITS && l.row.line.part == WAITS).collect();
            let (questions, turns) = asked_in(app, &its);
            let words = if turns == questions {
                said.words.clone()
            } else {
                said.words.replacen(&telling::some(questions, "question"), &telling::some(turns, "question"), 1)
            };
            let mut parts = vec![kit.words(&words, true, false)];
            // A thing is under the sentence that counts it, and of no other.
            if telling::lists(said.part) {
                let its = self.ordered(shown.rows.iter().filter(|l| stands_under(l, said.part)));
                parts.extend(if said.part == WAITS {
                    Self::waiting(kit, app, &its)
                } else {
                    self.listed(kit, app, said.part, &its)
                });
            }
            out.push(column(kit, parts));
        }
        if shown.page.tells_runs() {
            let mut parts = vec![kit.label("Runs", true)];
            for (run, on) in &shown.page.runs {
                let words = telling::ran(run, &format!("{}, {}", written_day(app, run.begun), app.clock(run.begun)));
                parts.push(kit.words(&words, false, false));
                // Which device is worth a line where it was another.
                if shown.page.others.contains(on) {
                    parts.push(kit.words(&format!("On {}", one_line::quoted(on, 60)), false, true));
                }
            }
            out.push(column(kit, parts));
        }
        out
    }
}

impl Report {
    /// Whether what it is to show is still being read.
    fn waits(&self, app: &App) -> bool {
        self.on.is_empty() && app.held::<Nights>().is_some_and(Nights::reads)
    }

    /// Which page it shows: 0 for the newest.
    fn at(&self, app: &App) -> usize {
        let pages = app.held::<Nights>().map_or(&[][..], |n| &n.laid.pages);
        pages.iter().position(|page| page.paths == self.on).unwrap_or(0)
    }

    fn shown<'a>(&self, app: &'a App) -> Option<&'a Shown> {
        app.held::<Nights>().filter(|_| !self.waits(app))?.laid.pages.get(self.at(app))
    }

    fn turned(&mut self, app: &App, to: usize) {
        if let Some(page) = app.held::<Nights>().and_then(|n| n.laid.pages.get(to)) {
            self.on.clone_from(&page.paths);
        }
    }

    /// The thing that what follows `of` in the name of a press is of, where the page still has it.
    fn named<'a>(&self, app: &'a App, name: &str, of: &str) -> Option<&'a Line> {
        let key = name.strip_prefix(of)?;
        let shown = self.shown(app)?;
        shown.calls.iter().chain(&shown.rows).find(|line| keyed(line) == key)
    }
}

/// What a thing is by, whatever stands before it on the page: the record it is out of.
fn keyed(line: &Line) -> String {
    let (of, from) = (&line.row.line, &line.row.line.from);
    let item = line.row.item.as_ref().map(|i| i.id.as_str()).unwrap_or_default();
    format!("{}:{}:{}:{}:{item}", of.part, from.kind, from.n, from.of)
}

impl Dialog for Report {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let shown = self.shown(app)?;
        let (from, to) = (shown.page.from, shown.page.to);
        let (day, until) = (written_day(app, from), written_day(app, to));
        let until = if until == day { String::new() } else { format!("{until}, ") };
        let time = format!("From {day}, {} to {until}{}.", app.clock(from), app.clock(to));
        // Of nothing there is nobody to say who wrote it.
        if shown.page.is_quiet() {
            return Some(time);
        }
        let others: Vec<String> = shown.page.others.iter().map(|on| one_line::quoted(on, 60)).collect();
        Some(if others.is_empty() {
            format!("{time} The app made it from its own records; {} wrote none of it.", app.assistant())
        } else {
            format!("{time} Some of it came by a sync, as {} wrote it.", others.join(", "))
        })
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let nights = app.held::<Nights>();
        let mut parts = Vec::new();
        let wrong = nights.filter(|_| !self.waits(app)).map(|n| cannot_be_read(&n.laid)).unwrap_or_default();
        parts.extend(wrong.iter().map(|words| kit.words(words, false, false)));
        match self.shown(app) {
            Some(shown) => parts.extend(self.page(kit, app, shown)),
            None if !self.waits(app) && nights.is_some_and(|n| n.read) => {
                parts.push(kit.words(NONE, false, false));
            }
            None if !wrong.is_empty() => {}
            None => parts.push(kit.words("Reading\u{2026}", false, true)),
        }
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let pages = app.held::<Nights>().map_or(0, |n| n.laid.pages.len());
        let mut row = vec![does(kit, "Close", CLOSE.into())];
        if self.waits(app) {
            return row;
        }
        let at = self.at(app);
        if at + 1 < pages {
            row.push(does(kit, "Earlier", EARLIER.into()));
        }
        if at > 0 {
            row.push(does(kit, "Later", LATER.into()));
        }
        row
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        if std::mem::take(&mut self.left) {
            super::read_again(app);
        }
        // Taken in here as well: a reading that ends while nothing else moves lays the window out for nobody.
        let came = super::settle(app);
        super::stands(app);
        let asked = app.held::<Nights>().map_or(0, |nights| nights.asked);
        if self.asked != asked {
            self.asked = asked;
            self.on.clear();
        }
        // The newest once they are read; and it is seen while it is the one shown.
        if !self.waits(app) && self.at(app) == 0 {
            self.turned(app, 0);
            super::saw(app);
        }
        // What the page shows for the first time comes after what stood there already.
        let places: Vec<String> = self.shown(app).map_or_else(Vec::new, |s| s.rows.iter().map(place).collect());
        for place in places {
            if !self.order.contains(&place) {
                self.order.push(place);
            }
        }
        came
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CLOSE => return After::Closes,
            EARLIER => self.turned(app, self.at(app) + 1),
            LATER => self.turned(app, self.at(app).saturating_sub(1)),
            _ => {}
        }
        if let Some((part, what)) = name.strip_prefix(SHOW).and_then(|kind| kind.split_once(':')) {
            self.open = if self.is_open(part, what) { None } else { Some((part.to_string(), what.to_string())) };
            return After::Stays;
        }
        // The second click of two asks for nothing, whatever stands there by then: a thing written twice has an Undo again.
        let once = [UNDO, REACHED, NOT_YET, UNSAY].iter().any(|of| name.starts_with(of));
        if once && self.undid.replace(app.time).is_some_and(|at| app.time - at < TWICE) {
            return After::Stays;
        }
        if name == UNSAY {
            self.unsays(app);
            return After::Stays;
        }
        if let Some(line) = self.named(app, name, SEE) {
            let from = line.row.line.from.clone();
            if in_tray(app, &tray::writes::asked(app), line) {
                self.left = true;
                tray::dialog::open(app);
                return After::Stays;
            }
            match from.kind.as_str() {
                TRAY | SWARM => {
                    self.left = true;
                    if from.kind == TRAY { tray::dialog::open(app) } else { swarm::journal::open(app) }
                }
                _ => match hands::opens_kept(app, &from.of) {
                    Ok(()) => return After::Closes,
                    Err(why) => app.notes.say(Note::new(why)),
                },
            }
        } else if let Some((of, n)) =
            self.named(app, name, UNDO).and_then(|l| Some((l.row.line.from.of.clone(), l.undo?)))
        {
            // The crew's own review takes it back, by its own rule, and says why where it cannot.
            crews::block::undoes(app, &of, n);
        } else if let Some((line, reached)) = [(REACHED, true), (NOT_YET, false)]
            .into_iter()
            .find_map(|(of, reached)| Some((self.named(app, name, of).filter(|l| is_goal(l))?, reached)))
        {
            let id = line.row.item.as_ref().map(|i| i.id.clone()).unwrap_or_default();
            let deck = line.row.deck.clone();
            self.says_of(app, (deck, id), reached);
        }
        After::Stays
    }
}
