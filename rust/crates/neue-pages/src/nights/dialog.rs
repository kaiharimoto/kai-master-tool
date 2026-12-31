//! *Morning report*: what Ai's work came to while the person was away, on one page: the goal and how far, what changed, what waits, what is left, and what
//! is not known. The app's sentences stand first, and under each what it counts, in the words of whoever named it.

use neue_core::ai::report::night::report::{CREW, SWARM, TRAY};
use neue_core::ai::report::night::telling::{self, Opens};
use neue_core::ai::web::one_line;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{Laid, Line, Nights, Shown};
use crate::ai::{crews, hands, swarm};
use crate::library::written_day;
use crate::shell::{After, App, Dialog, Note};
use crate::tray;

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
    let mut parts = vec![kit.words(&name, false, false)];
    if !quiet.is_empty() {
        parts.push(kit.words(&quiet.join(" \u{b7} "), false, true));
    }
    let mut ways = Vec::new();
    if line.opens == Opens::Here && [CREW, SWARM, TRAY].contains(&row.line.from.kind.as_str()) {
        ways.push(does(kit, "See", format!("{SEE}{}", keyed(line))));
    }
    if line.undo.is_some() {
        ways.push(does(kit, "Undo", format!("{UNDO}{}", keyed(line))));
    }
    parts.extend(row.elsewhere(line.opens).map(|words| kit.words(&words, false, true)));
    if !ways.is_empty() {
        parts.push(Node::flow(0, Along::Start, 0, ways).outside(vec![kit.flush_start()]));
    }
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// A page: each sentence, and under it what it counts.
fn page(kit: &Kit, app: &App, shown: &Shown) -> Vec<Node> {
    let gap = kit.px(tokens().grid.unit as f32);
    let mut out = Vec::new();
    for said in &shown.said {
        let mut parts = vec![kit.words(&said.words, true, false)];
        // A thing is under the sentence that counts it, and of no other.
        let listed = telling::lists(said.part);
        let its: Vec<&Line> = shown.rows.iter().filter(|l| listed && l.row.line.part == said.part).collect();
        parts.extend(its.iter().take(MOST).map(|line| thing(kit, app, line)));
        let more = its.len().saturating_sub(MOST);
        if more > 0 {
            parts.push(kit.words(&format!("{more} more."), false, true));
        }
        out.push(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth));
    }
    if shown.page.tells_runs() {
        let mut parts = vec![kit.label("Runs", true)];
        for (run, on) in &shown.page.runs {
            let words = telling::ran(run, &format!("{}, {}", written_day(app, run.begun), app.clock(run.begun)));
            parts.push(kit.words(&words, false, false));
            parts.push(kit.words(&format!("On {}", one_line::quoted(on, 60)), false, true));
        }
        out.push(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth));
    }
    out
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
        self.shown(app)?.rows.iter().find(|line| keyed(line) == key)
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
            Some(shown) => parts.extend(page(kit, app, shown)),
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
        came
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CLOSE => return After::Closes,
            EARLIER => self.turned(app, self.at(app) + 1),
            LATER => self.turned(app, self.at(app).saturating_sub(1)),
            _ => {}
        }
        if let Some(line) = self.named(app, name, SEE) {
            let from = line.row.line.from.clone();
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
        }
        After::Stays
    }
}
