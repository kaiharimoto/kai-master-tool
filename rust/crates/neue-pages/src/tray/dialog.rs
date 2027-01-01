//! *Your yes or no*: what Ai is unsure of, one question at a time, and what the person answered, each of which they can take back.
//!
//! What is answered is what is drawn: a press carries the print of the question as it was laid out, and one that has more to it by now is
//! shown again.

use std::cell::RefCell;

use neue_core::ai::crew::crew_review::LATER as UNDER;
use neue_core::ai::questions::cards;
use neue_core::ai::questions::reading;
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{self, Point, Question, State};
use neue_core::ai::remote::remote_feed::Ask as Shown;
use neue_core::kotlin;
use neue_kit::kit::Role;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::drafts::{self, HeldDraft};
use super::{Hand, Left, Of, Trays, deeds};
use crate::ai::{AiState, apart, hands};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{self, After, App, Dialog, Field, Note};
use neue_core::ai::questions::siding::KIND;

/// What opens it.
pub(crate) const OPEN: &str = "ai:tray";
/// Its title, and what the palette and a phone's More call it.
pub(crate) const TITLE: &str = "Your yes or no";
/// What the palette finds it by too.
pub(crate) const WORDS: &[&str] = &["questions", "answer", "unsure", "tray", "waiting for me"];
/// Over the field of the person's own words.
pub(crate) const REASON: &str = "Your reason, if you want to give one";
/// Said of a question on show that somebody or something else has settled.
pub(crate) const GONE: &str = "This one needs no answer from you any more.";
const CLOSE: &str = "tray:close";
/// What the advisor kept, undid and held, where an answer to a draft is looked at again.
const JOURNAL: &str = "tray:journal";
const WHY: &str = "tray:why";
const YES: &str = "tray:yes:";
const NO: &str = "tray:no:";
const LATER: &str = "tray:later:";
const BACK: &str = "tray:back:";
/// *Never again* on the plan it wanted; then the question.
const NEVER: &str = "tray:never:";
const DO: &str = "tray:do:";
const ANSWERED: &str = "tray:answered";
const WAITING: &str = "tray:waiting";
const NEXT: &str = "tray:next";
/// One of several opened, or shut again, by its id.
const OPENS: &str = "tray:open:";
const SINGLY: &str = "tray:singly";
const BACK_ALL: &str = "tray:back-all";
/// What went in by itself of a run taken out again: then the run and its deck.
const OUT: &str = "tray:out:";
const OLDER: &str = "tray:older";
/// The conversation that asks opened, by its id.
const TALK: &str = "tray:talk:";

/// So many answers are listed, and as many more each time they are asked for.
const MOST: usize = 60;

/// Of so many runs it is told at once what went in by itself, the newest.
const RUNS: usize = 5;

/// What is on show: its deck, and the ids of the questions in it.
type Key = (String, Vec<String>);

/// The dialog.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Each is a thing of its own that they did.
struct Ask {
    /// What is on show, once it was drawn. It stays until the person asks for the next: nothing that comes meanwhile takes its
    /// place under their hand, and a second press in the same place answers none they have not read.
    on: RefCell<Option<Key>>,
    /// It as it was last drawn while it waited, under its deck's line: it stands so after the answer too, to be read again, and so that nothing under the
    /// person's hand moves.
    drawn: RefCell<Option<(String, Shown)>>,
    /// The person's words with their answer to that one, while they are written.
    why: String,
    writing: Option<Writing>,
    /// What came of the last press.
    said: Option<String>,
    /// They put it off.
    put_off: bool,
    /// What came of one answer to several, once it was given.
    did: Option<super::Did>,
    /// Whether they want those singly that are asked at once.
    singly: bool,
    /// Those of several that they opened, by their ids.
    opened: Vec<String>,
    /// How many times older answers were asked for.
    older: usize,
    /// What came of taking out what went in by itself, by its run and its deck.
    out: Vec<((String, String), String)>,
    /// Whether the answers are on show and not the question.
    answered: bool,
    /// It was opened for one question: with that answered they go back to where they came from.
    alone: bool,
    /// The answer before this question, in one line over it.
    given: Option<Given>,
    /// When that was given: for a moment nothing that came in its place can be pressed, but *Close* and the field.
    rests: Option<i64>,
    /// The answer this press gave, where there is nothing more to say of it here.
    gave: Option<Given>,
    /// What they put off since this was opened, which does not come again by itself.
    later: Vec<String>,
    /// The draft of Heavy Swarm's on show in the place of a question, by its key.
    draft: RefCell<Option<String>>,
}

/// An answer just given, as it stands over the next question.
struct Given {
    deck: String,
    ids: Vec<String>,
    /// What was asked, and what they said.
    line: String,
    /// What came of it, where it was one answer to several.
    did: Option<super::Did>,
    /// Whether it can be taken back.
    back: bool,
    /// Where a rule against the like of it can be made, by how the press for that names it.
    never: Option<String>,
    /// Whether it is to a draft of Heavy Swarm's: the journal turns it round.
    journal: bool,
}

/// How long the question that came in the place of one rests, in milliseconds: the second click of two answers nothing.
const TWICE: i64 = 700;
/// The answer over the question taken back.
const UNSAYS: &str = "tray:back:given";

/// How many questions are left, beside the name of the deck; nothing for the last one.
fn left_of(all: usize) -> String {
    if all == 1 { String::new() } else { format!(" \u{b7} {all} left") }
}

/// What the tray said in a note as it closed.
#[derive(Default)]
struct Noted(String);

impl shell::Held for Noted {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// Says `note`, and knows it for the tray's.
pub(super) fn notes(app: &mut App, note: Note) {
    app.with(|noted: &mut Noted, _| noted.0 = note.words().to_string());
    app.notes.say(note);
}

/// The dialog open, and nothing of what it said before over it: that would stand on its presses, and open a second one over this.
fn opens(app: &mut App, ask: Ask) {
    let said = app.with(|noted: &mut Noted, _| std::mem::take(&mut noted.0));
    if !said.is_empty() {
        app.notes.over(&said);
    }
    app.open_dialog(ask);
}

/// Opened: on what waits, or on what was answered where nothing does.
pub(crate) fn open(app: &mut App) {
    super::ready(app);
    super::read_again(app);
    let answered = count(app) == 0;
    opens(app, Ask { answered, ..Ask::default() });
}

/// Opened on the question `id` of `deck` where it still waits, and on those that are asked at once with it.
pub(crate) fn open_on(app: &mut App, deck: &str, id: &str) {
    super::ready(app);
    super::read_again(app);
    // With those it is asked together with.
    let with = waiting(app, false).into_iter().find(|(of, all)| of.deck == deck && all.iter().any(|q| q.id == id));
    let Some(ids) = with.map(|(_, all)| all.iter().map(|q| q.id.clone()).collect()) else { return open(app) };
    opens(app, Ask { on: RefCell::new(Some((deck.to_string(), ids))), alone: true, ..Ask::default() });
}

/// How many questions wait: those of the trays, and what a swarm beside the panel asks in its own conversation.
pub(crate) fn count(app: &App) -> usize {
    super::waiting(app) + drafts::asked(app).len() + apart::asks(app).len()
}

/// The words of the line that opens it; none where nothing waits.
pub(crate) fn line(app: &App) -> Option<String> {
    let waits = count(app);
    (waits > 0).then(|| format!("{} for you", telling::count(waits)))
}

fn trays(app: &App) -> &[Of] {
    app.held::<Trays>().map_or(&[], |trays| &trays.all)
}

/// What waits, in turn: the open deck's first, then the others', each deck's own in its order.
fn waiting(app: &App, singly: bool) -> Vec<(&Of, Vec<&Question>)> {
    let open = app.builder.deck_id.as_deref();
    let (here, others): (Vec<&Of>, Vec<&Of>) = trays(app).iter().partition(|of| Some(of.deck.as_str()) == open);
    let all = here.into_iter().chain(others);
    let (mut put_off, mut waits): (Vec<_>, Vec<_>) = all
        .flat_map(|of| super::items(app, of, singly).into_iter().map(move |all| (of, all)))
        .partition(|(_, all)| all.iter().all(|q| q.put_off().is_some()));
    put_off.sort_by_key(|(_, all)| all.iter().filter_map(|q| q.put_off()).min());
    waits.append(&mut put_off);
    waits
}

/// A question, as a press names it.
fn at(of: &Of, q: &Question) -> String {
    format!("{}/{}/{}", q.id, q.print(), of.deck)
}

/// What is on show, as a press names it: several by the print of their list as it was drawn.
fn at_all(of: &Of, all: &[&Question], shown: Option<&Shown>) -> String {
    match all {
        [q] => at(of, q),
        _ => format!("{}/{}/{}", telling::SEVERAL, shown.and_then(telling::print_ask).unwrap_or_default(), of.deck),
    }
}

/// The deck, the id and the print a press names.
fn named(at: &str) -> Option<(String, String, String)> {
    let mut parts = at.splitn(3, '/');
    let (id, print, deck) = (parts.next()?, parts.next()?, parts.next()?);
    Some((deck.to_string(), id.to_string(), print.to_string()))
}

fn does(kit: &Kit, words: &str, press: String) -> Node {
    kit.action(words, ActionStyle::default()).pressing(Press::new(press))
}

/// A part of the question: its label over what it holds.
pub(super) fn part(kit: &Kit, label: &str, inside: Vec<Node>) -> Node {
    let mut parts = vec![kit.label(label, true)];
    parts.extend(inside);
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

fn points(kit: &Kit, all: &[Point], none: &str) -> Vec<Node> {
    if all.is_empty() {
        return vec![kit.words(none, false, true)];
    }
    let gap = kit.px(tokens().grid.unit as f32);
    let one = |p: &Point| {
        let from = Some(p.from.as_str()).filter(|from| !kotlin::is_blank(from));
        let outside = p.outside.then_some("read outside the app");
        let source: Vec<&str> = from.into_iter().chain(outside).collect();
        let mut lines = vec![kit.words(&p.text, false, false)];
        if !source.is_empty() {
            lines.push(kit.words(&source.join(" \u{b7} "), false, true));
        }
        Node::column(0, Bias::START, lines).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, 0, 0, gap)])
    };
    all.iter().map(one).collect()
}

/// Everything the person decides by: at this window, and on a phone that its desk shows it to.
pub(crate) fn question(kit: &Kit, name: &str, shown: &Shown) -> Vec<Node> {
    let Some(q) = &shown.question else { return Vec::new() };
    let mut parts = vec![kit.words(&q.claim, true, false)];
    let (from, rest) = read_from(kit, "Asked", q.outside.iter().map(String::as_str).collect());
    parts.extend(from);
    if let Some(yes) = q.lapsed() {
        let said = "You said yes to it before it stood like this, so it is asked once more.";
        parts.push(kit.words(said, false, false));
        let new: Vec<Node> = q.since(yes).iter().map(|p| kit.words(&p.text, false, false)).collect();
        parts.push(if new.is_empty() {
            let said = "What is new came from another device, and was there before your yes was heard of.";
            kit.words(said, false, true)
        } else {
            part(kit, "New since then", new)
        });
    }
    // It waits, and what an earlier yes did stands somewhere all the same.
    if let Some(e) = q.became().filter(|e| e.kind != tray::UNDONE) {
        let said = if e.kind == tray::DONE {
            format!("It was done on {} for an earlier yes, and stands there.", e.on)
        } else if e.words == UNDER {
            "What your yes let in stands until the later change to the same place is decided.".to_string()
        } else {
            format!("On {} it could not be done or undone: {}", e.on, e.words)
        };
        parts.push(kit.words(&said, false, false));
    }
    // The app asks of a write by itself, with what the tool did and no reason of Ai's.
    if q.does.as_ref().is_none_or(|deed| deed.kind != super::writes::KIND) {
        parts.push(part(kit, &format!("Why {name} thinks so"), vec![kit.words(&q.why, false, false)]));
    }
    if !(q.pro.is_empty() && q.con.is_empty()) {
        parts.push(part(kit, "For", points(kit, &q.pro, "Nothing was given for it.")));
        parts.push(part(kit, "Against", points(kit, &q.con, "Nothing was given against it.")));
    }
    // Ai's word for what it would do then, where the app itself does nothing.
    let label = if deeds::does_nothing(q) {
        format!("What {name} would do then")
    } else if q.does.as_ref().is_some_and(|deed| deed.kind == super::writes::KIND) {
        "What your answer does".into()
    } else {
        "A yes changes".into()
    };
    parts.push(part(kit, &label, vec![kit.words(&q.changes, false, false)]));
    if !shown.change.is_empty() {
        parts.push(part(kit, "The change itself", vec![kit.words(&shown.change, false, false)]));
    }
    // What the person said to the like of it, before Ai's word on how this is another.
    if !shown.earlier.is_empty() {
        let earlier = shown.earlier.iter().map(|words| kit.words(words, false, false)).collect();
        parts.push(part(kit, "Like it, asked before", earlier));
    }
    let unlike = if cards::says_nothing(q) { "It did not say." } else { &q.unlike };
    if !kotlin::is_blank(unlike) {
        parts.push(part(kit, &format!("How this is another, says {name}"), vec![kit.words(unlike, false, false)]));
    }
    parts.extend(rest);
    parts
}

/// The most places read outside the app that stand under a title.
const FROM: usize = 3;

/// What was read outside the app before it, to stand under the title, and all of it for the end where that is more than fits there.
pub(super) fn read_from(kit: &Kit, did: &str, mut from: Vec<&str>) -> (Option<Node>, Option<Node>) {
    from.sort_unstable();
    from.dedup();
    if from.is_empty() {
        return (None, None);
    }
    let first = reading::sources(&from[..from.len().min(FROM)]);
    let more = from.len().saturating_sub(FROM);
    let more = if more == 0 { ".".to_string() } else { format!("; and {more} more, named at the end.") };
    let top = kit.words(&format!("{did} after reading outside the app: {first}{more}"), false, true);
    let all = || kit.words(&format!("All that was read: {}.", reading::sources(&from)), false, true);
    (Some(top), (from.len() > FROM).then(all))
}

/// What speaks against one of several, in its list and in what a phone's owner signs.
pub(crate) fn against(p: &Point) -> String {
    let from = Some(p.from.as_str()).filter(|from| !kotlin::is_blank(from));
    from.map_or_else(|| format!("Against it: {}", p.text), |from| format!("Against it, by {from}: {}", p.text))
}

/// Several that are asked of at once: a line for each, by what it is called, and under it, once it was `opened`, all of it as it is read out. `press`
/// begins the name of what opens one. At this window, and on a phone.
pub(crate) fn several(kit: &Kit, shown: &Shown, opened: &[String], press: &str) -> Vec<Node> {
    let (mut all, rest): (Vec<&Shown>, Vec<&Shown>) =
        shown.parts.iter().partition(|a| a.question.as_ref().is_some_and(|q| !q.con.is_empty()));
    let spoken = all.len();
    all.extend(rest);
    let outside = all.iter().filter_map(|a| a.question.as_ref()).flat_map(|q| &q.outside).map(String::as_str);
    let (from, rest) = read_from(kit, "Written", outside.collect());
    let mut parts = vec![kit.words(&shown.title, true, false)];
    parts.extend(from);
    parts.push(kit.words(&shown.change, false, false));
    // Those stand first, and it is said before any of them: a long list has its end out of sight.
    parts.extend((spoken > 0).then(|| kit.words(&spoken_against(spoken), false, false)));
    let one = |a: &&Shown| {
        let q = a.question.as_ref()?;
        let open = opened.contains(&q.id);
        let words = if open { "Close it" } else { "Read it" };
        let opens = does(kit, words, format!("{press}{}", q.id));
        // The press is as high as a finger needs, and its word in the middle of that: the title's first line stands beside it.
        let down = (((kit.line() as f32 - kit.tall(Role::Text)) / 2.0).round() as i32).max(0);
        let name = kit.words(&a.title, false, false).outside(vec![Modifier::Padding(0, down, 0, 0)]);
        let name = Node::weighted(name, 1.0, true);
        let mut lines = vec![Node::row(kit.px(8.0), Bias::START, vec![name, opens]).with(Modifier::FillMaxWidth)];
        // What speaks against it stands there unopened: a yes to all of them is a yes to this one with it.
        lines.extend(q.con.iter().map(|p| kit.words(&against(p), false, false)));
        if open {
            lines.push(kit.words(&a.change, false, false));
        }
        Some(Node::column(0, Bias::START, lines).with(Modifier::FillMaxWidth))
    };
    parts.extend(all.iter().filter_map(one));
    parts.extend(rest);
    parts
}

/// How many of a list something speaks against.
fn spoken_against(n: usize) -> String {
    if n == 1 {
        "Something speaks against 1 of them. It stands first.".to_string()
    } else {
        format!("Something speaks against {n} of them. They stand first.")
    }
}

/// What this device still has to do or undo about `q`, to press.
fn left(kit: &Kit, app: &App, of: &Of, q: &Question) -> Option<Node> {
    // What waits for a later write is done by itself.
    let left =
        super::left(&app.held::<Trays>()?.doing, &of.tray, &of.deck, q).filter(|_| !super::writes::waits(app, q))?;
    let words = if left == Left::ToDo { "Do it now" } else { "Undo it now" };
    Some(does(kit, words, format!("{DO}{}", at(of, q))))
}

/// Laid out, and neither seen nor read.
fn hidden(node: Node) -> Node {
    Node::stack((Bias::START, Bias::START), vec![node]).outside(vec![Modifier::Alpha(0.0), Modifier::Silent])
}

/// `said` in the room of the longest that may be said to `q`, so that nothing moves by which answer it was, nor by an answer at all.
pub(crate) fn roomy(kit: &Kit, name: &str, q: &Question, said: &str) -> Node {
    let longest = hidden(kit.words(&yes(name, q), false, false));
    Node::stack((Bias::START, Bias::START), vec![longest, kit.words(said, false, false)]).with(Modifier::FillMaxWidth)
}

/// What stands under the question: the field for the person's reason while it waits, and what was said to it afterwards. Both are laid out and one is
/// seen, so the dialog is as high before the answer as after it, and the second click of two finds the same place.
pub(crate) fn beneath(waits: bool, field: Node, over: Node) -> Node {
    let (field, over) = if waits { (field, hidden(over)) } else { (hidden(field), over) };
    Node::stack((Bias::START, Bias::START), vec![field, over]).with(Modifier::FillMaxWidth)
}

/// Said once the person has said yes to `q`: that the app did nothing by it, where that is so.
pub(crate) fn yes(name: &str, q: &Question) -> String {
    if deeds::does_nothing(q) { format!("Yes. {name} goes by it from now on.") } else { "You said yes.".to_string() }
}

/// What was said to the question on show, the way back, and the next: to press only once it was said.
fn over(kit: &Kit, app: &App, of: &Of, q: &Question, (waits, why, last): (bool, Option<&str>, bool)) -> Node {
    let back = format!("You took your yes back. {}", super::writes::WAITS);
    let said = match of.tray.state(q) {
        State::Yes => yes(app.assistant(), q),
        State::No if super::writes::waits(app, q) => format!("You said no. {}", super::writes::WAITS),
        State::Open | State::Dropped if super::writes::waits(app, q) => back.clone(),
        State::No => "You said no. It is not asked again.".to_string(),
        State::Open => "It comes after all the others now.".to_string(),
        State::Dropped => GONE.to_string(),
    };
    let said = why.map_or_else(|| said.clone(), |why| format!("{said} {why}"));
    let press = |words: &str, name: String| {
        if waits { kit.action(words, ActionStyle::default()) } else { does(kit, words, name) }
    };
    let mut row = Vec::new();
    if waits || q.answer().is_some() && !deeds::lasts(q) {
        row.push(press("Take it back", format!("{BACK}{}", at(of, q))));
    }
    if !waits {
        row.extend(left(kit, app, of, q));
        // A no is to this one change. A rule against the like of it is theirs to make.
        let sided = q.does.as_ref().is_some_and(|d| d.kind == KIND) && of.tray.state(q) == State::No;
        row.extend(sided.then(|| does(kit, "Never again", format!("{NEVER}{}", at(of, q)))));
    }
    row.push(if last { nothing_else(kit, app) } else { press("Next", NEXT.into()) });
    let mut words = vec![roomy(kit, app.assistant(), q, &said)];
    // As high as the longest of what may be said, before and after.
    words.extend(super::writes::would_wait(app, q).then(|| hidden(kit.words(&back, false, false))));
    let parts = vec![
        Node::stack((Bias::START, Bias::START), words).with(Modifier::FillMaxWidth),
        Node::flow(0, Along::Start, 0, row).outside(vec![kit.flush_start()]),
    ];
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// What was said to several, the way back, and the next.
fn over_all(kit: &Kit, app: &App, did: Option<&super::Did>, (put_off, last): (bool, bool), waits: bool) -> Node {
    let press = |words: &str, name: &str| {
        if waits { kit.action(words, ActionStyle::default()) } else { does(kit, words, name.into()) }
    };
    let said = match did {
        Some(did) => did.words(),
        None if put_off => "They come after all the others now.".to_string(),
        None if waits => String::new(),
        None => GONE.to_string(),
    };
    let mut row = Vec::new();
    if waits || did.is_some_and(|did| did.yes && !did.ids.is_empty()) {
        row.push(press("Take it back", BACK_ALL));
    }
    row.push(if last { nothing_else(kit, app) } else { press("Next", NEXT) });
    let parts =
        vec![kit.words(&said, false, false), Node::flow(0, Along::Start, 0, row).outside(vec![kit.flush_start()])];
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

impl Ask {
    fn came_out(&self, run: &str, deck: &str) -> Option<&str> {
        self.out.iter().find(|((of, at), _)| of == run && at == deck).map(|(_, words)| words.as_str())
    }

    /// Over a question of what a swarm wrote: how much of it is in already.
    fn over_it(&self, kit: &Kit, app: &App, (of, shown): (&Of, &Shown), q: &Question) -> Option<Node> {
        let run = super::writes::run(q)?;
        let inside = super::writes::inside(app, &run, &of.deck);
        let over = usize::try_from(shown.over).unwrap_or(0);
        let words = telling::went_in(inside, over, (shown.parts.len().max(1), !shown.mixed));
        head(kit, (words, inside), self.came_out(&run, &of.deck), (&run, &of.deck))
    }

    /// What went in by itself of the runs whose question is not on show: it is told whether or not anything of them waits.
    fn went_in(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let on = if self.answered { None } else { self.on_show(app) };
        let on = on.and_then(|(of, all, _)| Some((super::writes::run(all.first()?)?, of.deck.clone())));
        let mut all: Vec<(String, String)> = self.out.iter().map(|(of, _)| of.clone()).collect();
        all.extend(super::writes::went_in(app).into_iter().filter(|of| self.came_out(&of.0, &of.1).is_none()));
        let one = |(run, deck): (String, String)| {
            let name = super::name_of(app, &deck)?;
            let inside = super::writes::inside(app, &run, &deck);
            let words = telling::went_in(inside, 0, (0, true));
            let head = head(kit, (words, inside), self.came_out(&run, &deck), (&run, &deck))?;
            let of = kit.words(&format!("What a swarm wrote of {name}:"), false, true);
            Some(Node::column(0, Bias::START, vec![of, head]).with(Modifier::FillMaxWidth))
        };
        all.into_iter().filter(|of| Some(of) != on.as_ref()).filter_map(one).take(RUNS).collect()
    }

    /// What is on show, and whether it waits for the person's answer: what was, else the first that waits. Of several only those that wait still, and
    /// nothing that came since: that is asked after them.
    fn on_show<'a>(&self, app: &'a App) -> Option<(&'a Of, Vec<&'a Question>, bool)> {
        let on = self.on.borrow().clone();
        if self.draft.borrow().is_some() {
            return None;
        }
        let (of, mut all) = match &on {
            Some((deck, ids)) => {
                let of = trays(app).iter().find(|of| of.deck == *deck)?;
                (of, ids.iter().filter_map(|id| of.tray.get(id)).collect::<Vec<_>>())
            }
            None => waiting(app, self.singly).into_iter().next()?,
        };
        let over = self.put_off || self.did.is_some();
        let waits = !over && all.iter().any(|q| of.tray.state(q) == State::Open);
        if waits && all.len() > 1 {
            all.retain(|q| of.tray.state(q) == State::Open);
        }
        if all.is_empty() {
            return None;
        }
        if waits || on.is_none() {
            *self.on.borrow_mut() = Some((of.deck.clone(), all.iter().map(|q| q.id.clone()).collect()));
        }
        Some((of, all, waits))
    }

    fn waits(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let all = waiting(app, self.singly);
        let drafts = drafts::asked(app).len();
        let Some((of, those, waits)) = self.on_show(app) else {
            if let Some(draft) = self.draft_on(app) {
                return self.drafted(kit, app, draft, all.len() + drafts);
            }
            let gone = self.on.borrow().is_some() || self.draft.borrow().is_some();
            if !gone && !apart::asks(app).is_empty() {
                return Vec::new();
            }
            let mut parts = vec![kit.words(if gone { GONE } else { "Nothing waits for you." }, false, false)];
            parts.extend((gone && all.len() + drafts > 0).then(|| does(kit, "Next", NEXT.into())));
            return parts;
        };
        let place = left_of(all.len() + drafts);
        if waits {
            *self.drawn.borrow_mut() = Some((format!("{}{place}", of.name), super::shown(app, of, &those)));
        }
        let drawn = self.drawn.borrow();
        let mut parts = Vec::new();
        if let Some((name, shown)) = &*drawn {
            // The answers given stand here and not beside Yes and No, which have to fit beside each other on a phone.
            let place = Node::weighted(kit.words(name, false, true), 1.0, true);
            let answers = does(kit, "Your answers", ANSWERED.into());
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, vec![place, answers]).with(Modifier::FillMaxWidth));
            parts.extend(those.first().and_then(|q| self.over_it(kit, app, (of, shown), q)));
            if shown.parts.is_empty() {
                parts.extend(question(kit, app.assistant(), shown));
            } else {
                parts.extend(several(kit, shown, &self.opened, OPENS));
                let singly = || Node::row(0, Bias::CENTER, vec![does(kit, "One by one", SINGLY.into())]);
                parts.extend(waits.then(|| singly().outside(vec![kit.flush_start()])));
            }
        }
        if let ([q], true) = (&those[..], waits) {
            parts.extend(left(kit, app, of, q));
        }
        let field = self.reason(kit, waits);
        let why = self.said.as_deref().filter(|_| !waits);
        let last = all.len() + drafts == usize::from(waits);
        let over = match (&those[..], &self.did) {
            ([q], None) => over(kit, app, of, q, (waits, why, last)),
            (_, did) => over_all(kit, app, did.as_ref(), (self.put_off, last), waits),
        };
        parts.push(beneath(waits, field, over));
        parts
    }

    /// The draft on show where no question is: what was, else the first that waits.
    fn draft_on<'a>(&self, app: &'a App) -> Option<&'a HeldDraft> {
        if self.answered || self.on.borrow().is_some() {
            return None;
        }
        let all = drafts::asked(app);
        let mut on = self.draft.borrow_mut();
        let key = on.get_or_insert_with(|| all.first().map(|d| d.key.clone()).unwrap_or_default());
        if key.is_empty() {
            *on = None;
            return None;
        }
        all.into_iter().find(|d| d.key == *key)
    }

    /// A draft as it is asked, with `left` questions in all.
    fn drafted(&self, kit: &Kit, app: &App, draft: &HeldDraft, left: usize) -> Vec<Node> {
        let name = super::name_of(app, &draft.deck).unwrap_or_else(|| "A deck that is not in your library".into());
        let place = Node::weighted(kit.words(&format!("{name}{}", left_of(left)), false, true), 1.0, true);
        let answers = does(kit, "Your answers", ANSWERED.into());
        let mut parts = vec![Node::row(kit.px(8.0), Bias::CENTER, vec![place, answers]).with(Modifier::FillMaxWidth)];
        parts.extend(draft.shown(kit, drafts::failed(app, &draft.key)));
        parts.push(self.reason(kit, true));
        parts
    }

    /// The field of their own words.
    fn reason(&self, kit: &Kit, waits: bool) -> Node {
        let (said, caret) = parts::written(self.writing.as_ref(), WHY, &self.why);
        let field = kit.field_typed(said, Some(REASON), "In your own words", caret, None);
        let field = field.outside(vec![Modifier::FillMaxWidth]);
        if waits { field.outside(vec![Modifier::Press(Press::field(WHY))]).named(WHY) } else { field }
    }

    /// Their answer to the draft `key`.
    fn drafts(&mut self, app: &mut App, did: &str, key: &str) {
        let Some(title) = self.draft_on(app).filter(|d| d.key == key).map(|d| d.called().to_string()) else { return };
        let said = match did {
            YES => "yes. The app checks it once more first.",
            NO => "no.",
            LATER => "later.",
            _ => return,
        };
        if did == LATER {
            self.put_off = true;
        } else if let Err(why) = drafts::answer(app, key, did == YES, &self.why) {
            self.said = Some(why);
            return;
        }
        (self.why, self.said) = (String::new(), None);
        self.gave = Some(Given {
            deck: String::new(),
            ids: vec![key.to_string()],
            line: format!("{title}: {said}"),
            did: None,
            back: false,
            never: None,
            journal: did != LATER,
        });
    }

    fn does(&mut self, app: &mut App, name: &str) -> Option<()> {
        let hand = Hand::here(app);
        let (did, key) = [YES, NO, LATER, BACK, DO].iter().find_map(|did| Some((*did, name.strip_prefix(did)?)))?;
        if key.starts_with(drafts::DRAFT) {
            self.drafts(app, did, key);
            return Some(());
        }
        let (deck, id, print) = named(key)?;
        if id == telling::SEVERAL {
            return self.does_all(app, did, (&deck, &print), &hand);
        }
        // As it was asked: what it is called may be another thing once it is decided.
        let asked = trays(app).iter().find(|of| of.deck == deck).and_then(|of| of.tray.get(&id)).map(|q| asked(app, q));
        let done = match did {
            YES | NO => super::answer(app, (&deck, &id, &print), did == YES, &self.why, &hand),
            LATER => super::later(app, &deck, &id, &hand),
            BACK => super::take_back(app, &deck, &id, &hand),
            _ => super::carry(app, &deck, &id),
        };
        let stands = super::of(app, &deck).ok().and_then(|tray| tray.get(&id).map(|q| tray.state(q)));
        let taken = matches!(did, YES | NO) && matches!(stands, Some(State::Yes | State::No));
        self.put_off = did == LATER && done.is_ok();
        // Its words go with it. A yes that was taken and could not be carried out is an answer all the same: only one that was not keeps them.
        if taken || self.put_off {
            self.why = String::new();
        }
        self.said = done.err();
        if (taken || self.put_off) && self.said.is_none() {
            self.gave = Given::new(app, (&deck, &id), did, &asked.unwrap_or_default());
        } else if taken {
            // What was said to it, what could not be done, the way back and the next stand under it all.
            app.scroll_dialog(true);
        }
        Some(())
    }

    /// After an answer: the next question that they have not put off, with the answer over it; with none left the tray closes, and the answer is said in
    /// a note with its way back.
    fn goes_on(&mut self, app: &mut App) -> After {
        let Some(given) = self.gave.take() else { return After::Stays };
        let mut later = std::mem::take(&mut self.later);
        if self.put_off {
            later.extend(given.ids.iter().cloned());
        }
        let next = waiting(app, self.singly).into_iter().find(|(_, all)| !all.iter().all(|q| later.contains(&q.id)));
        let next = next.map(|(of, all)| (of.deck.clone(), all.iter().map(|q| q.id.clone()).collect()));
        let (singly, alone, out) = (self.singly, self.alone, std::mem::take(&mut self.out));
        if let Some(next) = next.filter(|_| !alone) {
            let (on, rests) = (RefCell::new(Some(next)), Some(app.time));
            *self = Ask { on, given: Some(given), rests, later, singly, out, ..Ask::default() };
            app.scroll_dialog(false);
            return After::Stays;
        }
        // The questions come first, and then what Heavy Swarm wrote.
        let draft = drafts::asked(app).into_iter().map(|d| d.key.clone()).find(|key| !later.contains(key));
        if let Some(draft) = draft.filter(|_| !alone) {
            let (draft, rests) = (RefCell::new(Some(draft)), Some(app.time));
            *self = Ask { draft, given: Some(given), rests, later, singly, out, ..Ask::default() };
            app.scroll_dialog(false);
            return After::Stays;
        }
        if given.never.is_some() || !alone && !apart::asks(app).is_empty() {
            // There is more to be said here: it stands under the question, as it was read.
            (self.out, self.later) = (out, later);
            self.did.clone_from(&given.did);
            app.scroll_dialog(true);
            return After::Stays;
        }
        let note = Note::new(given.line.clone());
        let back = given.back;
        let note = match given.journal {
            true => note.with("Advisor\u{2019}s journal", crate::ai::swarm::journal::open),
            false if back => note.with("Take it back", move |app| given.back(app)),
            false => note,
        };
        notes(app, note);
        After::Closes
    }

    /// A press on several: it is to the list as it was drawn, and to nothing that is another by now.
    fn does_all(&mut self, app: &mut App, did: &str, (deck, print): (&str, &str), hand: &Hand) -> Option<()> {
        let list = self.drawn.borrow().as_ref().map(|(_, shown)| shown.clone())?;
        if telling::print_ask(&list).as_deref() != Some(print) {
            return None;
        }
        let all = telling::listed(&list)?;
        match did {
            YES | NO => match super::answer_all(app, deck, &all, did == YES, &self.why, hand) {
                Ok(came) => {
                    let whole = came.failed.is_empty() && came.others == 0;
                    (self.did, self.why, self.said) = (Some(came.clone()), String::new(), None);
                    self.gave = whole.then(|| Given {
                        deck: deck.to_string(),
                        ids: came.ids.clone(),
                        line: came.words(),
                        back: came.yes && !came.ids.is_empty(),
                        did: Some(came),
                        never: None,
                        journal: false,
                    });
                }
                Err(why) => self.said = Some(why),
            },
            LATER => {
                let put: Vec<_> = all.iter().map(|(id, _)| super::later(app, deck, id, hand)).collect();
                self.put_off = put.iter().any(Result::is_ok);
                self.said = put.into_iter().find_map(Result::err).filter(|_| !self.put_off);
                if self.put_off {
                    let ids: Vec<String> = all.iter().map(|(id, _)| id.clone()).collect();
                    let line = format!("{} questions: later.", ids.len());
                    self.gave = Some(Given {
                        deck: deck.to_string(),
                        ids,
                        line,
                        did: None,
                        back: false,
                        never: None,
                        journal: false,
                    });
                }
            }
            _ => return None,
        }
        if self.gave.is_none() {
            app.scroll_dialog(self.did.is_some());
        }
        Some(())
    }

    /// The answer over the question on show taken back: one question is asked again in its place; of several it is said what came of it.
    fn unsays(&mut self, app: &mut App) {
        let Some(given) = self.given.take() else { return };
        let hand = Hand::here(app);
        if given.did.is_some() {
            let failed = super::take_all_back(app, &given.deck, &given.ids, &hand);
            let did = super::Did { back: true, failed, ..super::Did::default() };
            self.given = Some(Given { line: did.words(), back: false, ..given });
            return;
        }
        let [id] = &given.ids[..] else { return };
        let said = super::take_back(app, &given.deck, id, &hand).err();
        let on = RefCell::new(Some((given.deck.clone(), given.ids.clone())));
        let (singly, later, out) = (self.singly, std::mem::take(&mut self.later), std::mem::take(&mut self.out));
        *self = Ask { on, said, rests: Some(app.time), later, singly, out, ..Ask::default() };
        app.scroll_dialog(false);
    }

    /// The one yes to several taken back.
    fn back_all(&mut self, app: &mut App) {
        let (Some(did), Some((deck, _))) = (self.did.take(), self.on.borrow().clone()) else { return };
        let hand = Hand::here(app);
        let failed = super::take_all_back(app, &deck, &did.ids, &hand);
        // It is no answer any more, and what it let in is out: there is nothing to say yes or no to.
        self.did = Some(super::Did { back: true, failed, ..super::Did::default() });
    }

    fn wrote(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => self.why = writing.field.text().to_string(),
        }
        true
    }
}

/// What `q` asks, in one line.
fn asked(app: &App, q: &Question) -> String {
    super::writes::called(app, q).unwrap_or_else(|| reading::quote(q.claim.trim_end_matches('.'), 160))
}

impl Given {
    /// The answer `did` to the question `id`, for the line over the next one.
    fn new(app: &App, (deck, id): (&str, &str), did: &str, asked: &str) -> Option<Self> {
        let of = trays(app).iter().find(|of| of.deck == deck)?;
        let q = of.tray.get(id)?;
        let said = match did {
            YES if deeds::does_nothing(q) => format!("yes. {} goes by it from now on.", app.assistant()),
            YES => "yes.".to_string(),
            NO if super::writes::waits(app, q) => format!("no. {}", super::writes::WAITS),
            NO => "no.".to_string(),
            _ => "later.".to_string(),
        };
        let sided = did == NO && q.does.as_ref().is_some_and(|d| d.kind == KIND);
        Some(Self {
            deck: deck.to_string(),
            ids: vec![id.to_string()],
            line: format!("{asked}: {said}"),
            did: None,
            back: did != LATER && !deeds::lasts(q),
            never: sided.then(|| at(of, q)),
            journal: false,
        })
    }

    /// Over the next question: the line, and what can be done with it.
    fn draw(&self, kit: &Kit) -> Node {
        let mut row = Vec::new();
        row.extend(self.back.then(|| does(kit, "Take it back", UNSAYS.into())));
        row.extend(self.journal.then(|| does(kit, "Advisor\u{2019}s journal", JOURNAL.into())));
        row.extend(self.never.as_ref().map(|at| does(kit, "Never again", format!("{NEVER}{at}"))));
        let mut parts = vec![kit.words(&self.line, false, true)];
        if !row.is_empty() {
            parts.push(Node::flow(0, Along::Start, 0, row).outside(vec![kit.flush_start()]));
        }
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// Taken back from the note that the tray left as it closed.
    fn back(&self, app: &mut App) {
        let hand = Hand::here(app);
        let why = match (&self.did, &self.ids[..]) {
            (None, [id]) => super::take_back(app, &self.deck, id, &hand).err(),
            _ => Some(super::take_all_back(app, &self.deck, &self.ids, &hand))
                .filter(|f| !f.is_empty())
                .map(|f| f.join("\n")),
        };
        let note = match (why, &self.did) {
            // Where it says what is left and can be tried again.
            (Some(why), _) => {
                let (on, alone) = ((self.deck.clone(), self.ids.clone()), self.did.is_none());
                Note::new(why.clone()).with("Show it", move |app| {
                    let on = RefCell::new(alone.then(|| on.clone()));
                    opens(app, Ask { on, said: Some(why.clone()), alone, answered: !alone, ..Ask::default() });
                })
            }
            (None, Some(did)) => Note::new(super::Did { back: true, ..did.clone() }.words()),
            (None, None) => Note::new("Taken back: it is a question again."),
        };
        notes(app, note);
    }
}

/// The deck and the run that what is asked at once is of; no run for a question by itself.
type Item<'a> = (&'a str, Option<String>);

/// What waits on another device, which alone can carry its answer out: how many, by where.
fn others(kit: &Kit, app: &App) -> Vec<Node> {
    // Counted as they are asked there: what one swarm wrote of one deck is one question.
    let mut all: Vec<(String, Vec<Item<'_>>, usize)> = Vec::new();
    for (of, q) in trays(app).iter().flat_map(|of| of.tray.open().into_iter().map(move |q| (of, q))) {
        let Some(there) = deeds::elsewhere(app, q) else { continue };
        let at = all.iter().position(|(had, ..)| *had == there).unwrap_or_else(|| {
            all.push((there, Vec::new(), 0));
            all.len() - 1
        });
        let (_, asked, things) = &mut all[at];
        *things += 1;
        let as_one = (of.deck.as_str(), super::writes::run(q));
        if as_one.1.is_none() || !asked.contains(&as_one) {
            asked.push(as_one);
        }
    }
    let one = |(there, asked, things): (String, Vec<Item<'_>>, usize)| {
        let more = if asked.len() == 1 { "1 more question".into() } else { format!("{} more questions", asked.len()) };
        let about = if things == asked.len() { String::new() } else { format!(", about {things} things") };
        kit.words(&format!("{more}{about}. {there}"), false, true)
    };
    all.into_iter().map(one).collect()
}

/// What the swarms beside the panel ask, each with the way to where it is answered. It stands beneath the rest: what comes meanwhile moves nothing under
/// the person's hand.
fn in_talks(kit: &Kit, app: &App, opened: &[String]) -> Vec<Node> {
    let one = |asks: apart::Asks| {
        let whole = opened.contains(&asks.id) && !asks.whole.is_empty();
        let mut lines = vec![
            kit.words(&format!("The swarm in {} asks:", asks.name), false, true),
            kit.words(if whole { &asks.whole } else { &asks.what }, true, false),
        ];
        if !asks.whole.is_empty() {
            lines.push(does(kit, if whole { "Show less" } else { "Show all" }, format!("{OPENS}{}", asks.id)));
        }
        lines.push(does(kit, "Answer it there", format!("{TALK}{}", asks.id)));
        Node::column(0, Bias::START, lines).with(Modifier::FillMaxWidth)
    };
    apart::asks(app).into_iter().map(one).collect()
}

/// What a head says of what went in by itself, with its Undo; or what came of that.
fn head(
    kit: &Kit,
    (words, inside): (Option<String>, usize),
    came: Option<&str>,
    (run, deck): (&str, &str),
) -> Option<Node> {
    if let Some(came) = came {
        return Some(kit.words(came, false, false));
    }
    let undo = Node::row(0, Bias::CENTER, vec![does(kit, &telling::undoes(inside), format!("{OUT}{run}/{deck}"))]);
    let lines = vec![kit.words(&words?, false, false), undo.outside(vec![kit.flush_start()])];
    Some(Node::column(0, Bias::START, lines).with(Modifier::FillMaxWidth))
}

/// Said after the last question of the trays.
fn nothing_else(kit: &Kit, app: &App) -> Node {
    let below = !apart::asks(app).is_empty();
    let words = kit.words(
        if below { "What is asked beneath waits still." } else { "Nothing else waits for you." },
        false,
        true,
    );
    // It stands among actions, which have room at their sides.
    words.outside(vec![Modifier::Padding(kit.flush_pad(), 0, 0, 0)])
}

/// Every answer the person gave, the newest first.
fn answers(kit: &Kit, app: &App, older: usize) -> Vec<Node> {
    let mut all: Vec<(&Of, &Question)> =
        trays(app).iter().flat_map(|of| super::answered(&of.tray).into_iter().map(move |q| (of, q))).collect();
    all.sort_by_key(|(_, q)| std::cmp::Reverse(q.answer().map(|a| a.at)));
    if all.is_empty() {
        return vec![kit.words("You have answered none yet.", false, false)];
    }
    let most = MOST * (older + 1);
    let more = all.len().saturating_sub(most);
    let mut items: Vec<Node> = all.iter().take(most).map(|(of, q)| answered(kit, app, of, q)).collect();
    if more > 0 {
        items.push(does(kit, &format!("{} older, of {more}", more.min(MOST)), OLDER.into()));
    }
    items
}

/// An answered one: the claim, the person's word on it, what came of it on whatever device, and the way back.
fn answered(kit: &Kit, app: &App, of: &Of, q: &Question) -> Node {
    let word = if q.state() == State::Yes { "Yes" } else { "No" };
    let why = q.answer().map(|a| a.words.as_str()).filter(|w| !kotlin::is_blank(w));
    let mut lines = vec![
        kit.words(&q.claim, true, false),
        kit.words(&why.map_or_else(|| word.to_string(), |why| format!("{word}: {why}")), false, false),
    ];
    let mut quiet = vec![of.name.clone()];
    if of.tray.state(q) != q.state() {
        lines.push(kit.words("You said no to the same change in other words, and the no stands.", false, false));
    }
    if let Some(e) = q.became() {
        match e.kind.as_str() {
            tray::DONE => quiet.push(format!("Done on {}", e.on)),
            tray::UNDONE => quiet.push(format!("Undone on {}", e.on)),
            _ => lines.push(kit.words(&format!("Not done on {}: {}", e.on, e.words), false, false)),
        }
    }
    if super::writes::waits(app, q) {
        lines.push(kit.words(super::writes::WAITS, false, false));
    }
    lines.push(kit.words(&quiet.join(" \u{b7} "), false, true));
    // Neither where what it did is for good, nor where another device did it.
    let mut row = Vec::new();
    match deeds::elsewhere(app, q) {
        Some(there) => row.push(kit.words(&there, false, true)),
        None if deeds::lasts(q) => {}
        None => row.push(does(kit, "Take it back", format!("{BACK}{}", at(of, q)))),
    }
    row.extend(left(kit, app, of, q));
    lines.push(Node::flow(0, Along::Start, 0, row).outside(vec![kit.flush_start()]));
    Node::column(0, Bias::START, lines).with(Modifier::FillMaxWidth)
}

impl Dialog for Ask {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = app.assistant();
        Some(if self.answered {
            format!("What you have answered. {name} goes by it, and asks none of it again.")
        } else {
            let at_work = app.held::<AiState>().is_some_and(AiState::running) || super::writes::at_work(app);
            let rest = if at_work { " The rest of its work goes on meanwhile." } else { "" };
            format!("What {name} could not settle by itself.{rest}")
        })
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let mut parts = Vec::new();
        // Of one that was answered it is said beneath it.
        let over = self.on.borrow().is_some() && self.on_show(app).is_some_and(|(.., waits)| !waits);
        if let Some(said) = self.said.as_ref().filter(|_| self.answered || !over) {
            parts.push(kit.words(said, false, false));
        }
        let unread = app.held::<Trays>().map_or(0, |trays| trays.unread);
        if unread > 0 {
            let decks = if unread == 1 { "one deck".to_string() } else { format!("{unread} decks") };
            let said = format!("The questions of {decks} cannot be read by this version. The file is left as it is.");
            parts.push(kit.words(&said, false, false));
        }
        if self.answered {
            parts.extend(self.went_in(kit, app));
            parts.extend(answers(kit, app, self.older));
        } else {
            parts.extend(self.given.as_ref().map(|given| given.draw(kit)));
            parts.extend(self.waits(kit, app));
            parts.extend(self.went_in(kit, app));
        }
        if !self.answered {
            parts.extend(in_talks(kit, app, &self.opened));
            parts.extend(others(kit, app));
        }
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    /// Answered, they go on to the next; and there they stand on *Later*, which decides nothing, with No and Yes after it.
    fn leads(&self, app: &App) -> Option<String> {
        if self.answered || self.writing.is_some() {
            return None;
        }
        let Some((of, all, waits)) = self.on_show(app) else {
            return self.draft_on(app).map(|d| format!("{LATER}{}", d.key));
        };
        if !waits {
            let last = waiting(app, self.singly).is_empty() && drafts::asked(app).is_empty();
            return Some(if last { CLOSE } else { NEXT }.to_string());
        }
        let shown = (all.len() > 1).then(|| super::shown(app, of, &all));
        Some(format!("{LATER}{}", at_all(of, &all, shown.as_ref())))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let mut row = vec![does(kit, "Close", CLOSE.into())];
        if self.answered {
            if count(app) > 0 {
                row.push(does(kit, "What waits", WAITING.into()));
            }
            return row;
        }
        if self.on_show(app).is_none() {
            let Some(draft) = self.draft_on(app) else {
                row.push(does(kit, "Your answers", ANSWERED.into()));
                return row;
            };
            let press = |(words, of): (&str, &str)| does(kit, words, format!("{of}{}", draft.key));
            row.extend([("Later", LATER), ("No", NO), ("Yes", YES)].map(press));
            return row;
        }
        // Neither is the one to press: the app leans neither way. They stand where they stood once it is answered, and answer nothing then.
        if let Some((of, all, waits)) = self.on_show(app) {
            let shown = (all.len() > 1).then(|| super::shown(app, of, &all));
            let at = at_all(of, &all, shown.as_ref());
            let why = (!waits).then_some("You have read no other yet.");
            row.extend([("Later", LATER), ("No", NO), ("Yes", YES)].map(|(words, does)| {
                let press = Press::new(format!("{does}{at}")).unless(!waits, why);
                kit.action(words, ActionStyle { disabled: !waits, ..ActionStyle::default() }).pressing(press)
            }));
        }
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name != WHY {
            self.writing = None;
        }
        // All that came with it: the second click may fall on any of it.
        if ![CLOSE, WHY].contains(&name) && self.rests.is_some_and(|at| app.time - at < TWICE) {
            // From this one again, so that a key held down answers nothing however long it is held.
            self.rests = Some(app.time);
            return After::Stays;
        }
        match name {
            CLOSE => return After::Closes,
            UNSAYS => self.unsays(app),
            JOURNAL => crate::ai::swarm::journal::open(app),
            WHY => self.writing = Some(Writing::new(WHY, &self.why, false)),
            ANSWERED | WAITING | NEXT => {
                *self = Ask { answered: name == ANSWERED, singly: self.singly, ..Ask::default() };
                app.scroll_dialog(false);
            }
            _ if name.starts_with(NEVER) => {
                let of = name.strip_prefix(NEVER).and_then(named);
                let dialog = of.and_then(|(deck, id, _)| {
                    let tray = super::of(app, &deck).ok()?;
                    super::siding::again(app, &deck, tray.get(&id)?)
                });
                if let Some(dialog) = dialog {
                    app.open_dialog(dialog);
                }
            }
            SINGLY => {
                *self = Ask { singly: true, ..Ask::default() };
                app.scroll_dialog(false);
            }
            BACK_ALL => self.back_all(app),
            OLDER => self.older += 1,
            _ if name.starts_with(OUT) => {
                if let Some((run, deck)) = name[OUT.len()..].split_once('/') {
                    let came = super::writes::takes_out(app, run, deck);
                    self.out.push(((run.to_string(), deck.to_string()), came));
                }
            }
            _ if name.starts_with(TALK) => match hands::opens_kept(app, &name[TALK.len()..]) {
                Ok(()) => {
                    hands::set_open(app, true);
                    return After::Closes;
                }
                Err(why) => app.note(why),
            },
            _ if name.starts_with(OPENS) => {
                let id = name[OPENS.len()..].to_string();
                match self.opened.iter().position(|had| *had == id) {
                    Some(at) => drop(self.opened.remove(at)),
                    None => self.opened.push(id),
                }
            }
            _ => {
                let _ = self.does(app, name);
                if self.gave.is_some() {
                    return self.goes_on(app);
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.wrote(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
