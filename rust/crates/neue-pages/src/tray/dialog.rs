//! *Your yes or no*: what Ai is unsure of, one question at a time, and what the person answered, each of which they can take back.
//!
//! What is answered is what is drawn: a press carries the print of the question as it was laid out, and one that has more to it by now is
//! shown again.

use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{self, Point, Question, State, Tray};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{Hand, Left, Of, Trays};
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};

/// What opens it.
pub(crate) const OPEN: &str = "ai:tray";
/// Its title, and what the palette and a phone's More call it.
pub(crate) const TITLE: &str = "Your yes or no";
/// What the palette finds it by too.
pub(crate) const WORDS: &[&str] = &["questions", "answer", "unsure", "tray", "waiting for me"];
const CLOSE: &str = "tray:close";
const WHY: &str = "tray:why";
const YES: &str = "tray:yes:";
const NO: &str = "tray:no:";
const LATER: &str = "tray:later:";
const BACK: &str = "tray:back:";
const DO: &str = "tray:do:";
const ANSWERED: &str = "tray:answered";
const WAITING: &str = "tray:waiting";

/// The most answers listed.
const MOST: usize = 60;

/// The dialog.
#[derive(Default)]
struct Ask {
    /// The person's words with the answer, while they are written.
    why: String,
    writing: Option<Writing>,
    /// What came of the last press.
    said: Option<String>,
    /// The last one answered, by its deck and id, to take back.
    last: Option<(String, String)>,
    /// Whether the answers are on show and not the question.
    answered: bool,
}

/// Opened: on what waits, or on what was answered where nothing does.
pub(crate) fn open(app: &mut App) {
    super::ready(app);
    super::read_again(app);
    let answered = super::waiting(app) == 0;
    app.open_dialog(Ask { answered, ..Ask::default() });
}

/// The words of the line that opens it; none where nothing waits.
pub(crate) fn line(app: &App) -> Option<String> {
    let waits = super::waiting(app);
    (waits > 0).then(|| format!("{} for you", telling::count(waits)))
}

fn trays(app: &App) -> &[Of] {
    app.held::<Trays>().map_or(&[], |trays| &trays.all)
}

/// What waits, in turn: the open deck's first, then the others', each deck's own in its order.
fn waiting(app: &App) -> Vec<(&Of, &Question)> {
    let open = app.builder.deck_id.as_deref();
    let (here, others): (Vec<&Of>, Vec<&Of>) = trays(app).iter().partition(|of| Some(of.deck.as_str()) == open);
    let all = here.into_iter().chain(others);
    let (mut put_off, mut waits): (Vec<_>, Vec<_>) =
        all.flat_map(|of| of.tray.open().into_iter().map(move |q| (of, q))).partition(|(_, q)| q.put_off().is_some());
    put_off.sort_by_key(|(_, q)| q.put_off());
    waits.append(&mut put_off);
    waits
}

/// A question, as a press names it.
fn at(of: &Of, q: &Question) -> String {
    format!("{}/{}/{}", q.id, q.print(), of.deck)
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
fn part(kit: &Kit, label: &str, inside: Vec<Node>) -> Node {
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

/// Everything the person decides by.
fn question(kit: &Kit, app: &App, of: &Of, q: &Question) -> Vec<Node> {
    let (name, tray) = (app.assistant(), &of.tray);
    let mut parts = vec![kit.words(&q.claim, true, false)];
    if let Some(yes) = q.lapsed() {
        let new: Vec<Node> = q.since(yes).iter().map(|p| kit.words(&p.text, false, false)).collect();
        let said = "You said yes to it before it stood like this, so it is asked once more.";
        let said = kit.words(said, false, false);
        parts.push(said);
        if new.is_empty() {
            let said = "What is new came from another device, and was there before your yes was heard of.";
            parts.push(kit.words(said, false, true));
        } else {
            parts.push(part(kit, "New since then", new));
        }
    }
    // It waits, and what an earlier yes did stands somewhere all the same.
    if let Some(e) = q.became().filter(|e| e.kind != tray::UNDONE) {
        let said = if e.kind == tray::DONE {
            format!("It was done on {} for an earlier yes, and stands there.", e.on)
        } else {
            format!("On {} it could not be done or undone: {}", e.on, e.words)
        };
        parts.push(kit.words(&said, false, false));
        parts.extend(left(kit, app, of, q));
    }
    parts.push(part(kit, &format!("Why {name} thinks so"), vec![kit.words(&q.why, false, false)]));
    parts.push(part(kit, "For", points(kit, &q.pro, "Nothing was given for it.")));
    parts.push(part(kit, "Against", points(kit, &q.con, "Nothing was given against it.")));
    parts.push(part(kit, "A yes changes", vec![kit.words(&q.changes, false, false)]));
    if let Some(change) = super::deeds::says(app, q) {
        parts.push(part(kit, "The change itself", vec![kit.words(&change, false, false)]));
    }
    // What the person said to the like of it, before Ai's word on how this is another.
    let earlier: Vec<Node> =
        q.like.iter().filter_map(|id| tray.get(id)).map(|o| kit.words(&earlier(tray, o), false, false)).collect();
    if !earlier.is_empty() {
        parts.push(part(kit, "Like it, asked before", earlier));
    }
    if !kotlin::is_blank(&q.unlike) {
        parts.push(part(kit, &format!("How this is another, says {name}"), vec![kit.words(&q.unlike, false, false)]));
    }
    if !q.outside.is_empty() {
        let from = format!("Asked after reading outside the app: {}.", q.outside.join("; "));
        parts.push(kit.words(&from, false, true));
    }
    parts
}

/// What this device still has to do or undo about `q`, to press.
fn left(kit: &Kit, app: &App, of: &Of, q: &Question) -> Option<Node> {
    let left = super::left(&app.held::<Trays>()?.doing, &of.tray, &of.deck, q)?;
    let words = if left == Left::ToDo { "Do it now" } else { "Undo it now" };
    Some(does(kit, words, format!("{DO}{}", at(of, q))))
}

/// An earlier question with what the person said to it.
fn earlier(tray: &Tray, q: &Question) -> String {
    let word = match tray.state(q) {
        State::Yes => "you said yes",
        State::No => "you said no",
        State::Open => "it waits too",
        State::Dropped => "it needed no answer",
    };
    let why = tray.answer(q).map(|a| a.words.as_str()).filter(|w| !kotlin::is_blank(w));
    let why = why.map(|why| format!(": \u{201c}{why}\u{201d}")).unwrap_or_default();
    format!("{} \u{2014} {word}{why}", q.claim)
}

impl Ask {
    fn waits(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let all = waiting(app);
        let Some((of, q)) = all.first() else {
            return vec![kit.words("Nothing waits for you.", false, false)];
        };
        let place = if all.len() == 1 { String::new() } else { format!(" \u{b7} 1 of {}", all.len()) };
        let mut parts = vec![kit.words(&format!("{}{place}", of.name), false, true)];
        parts.extend(question(kit, app, of, q));
        let (said, caret) = parts::written(self.writing.as_ref(), WHY, &self.why);
        let field =
            kit.field_typed(said, Some("Your reason, if you want to give one"), "In your own words", caret, None);
        parts.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(WHY))]).named(WHY));
        parts
    }

    fn does(&mut self, app: &mut App, name: &str) -> Option<()> {
        let hand = Hand::here(app);
        let (did, key) = [YES, NO, LATER, BACK, DO].iter().find_map(|did| Some((*did, name.strip_prefix(did)?)))?;
        let (deck, id, print) = named(key)?;
        let done = match did {
            YES | NO => super::answer(app, (&deck, &id, &print), did == YES, &self.why, &hand),
            LATER => super::later(app, &deck, &id, &hand),
            BACK => super::take_back(app, &deck, &id, &hand),
            _ => super::carry(app, &deck, &id),
        };
        // A yes that was taken and could not be carried out is an answer all the same: only one that was not keeps its words.
        let stands = || super::of(app, &deck).ok().and_then(|tray| tray.get(&id).map(|q| tray.state(q)));
        let taken = matches!(did, YES | NO) && matches!(stands(), Some(State::Yes | State::No));
        self.said = match (&done, taken) {
            (Err(why), _) => Some(why.clone()),
            (Ok(()), true) => {
                Some(if did == YES { "You said yes." } else { "You said no. It is not asked again." }.into())
            }
            _ => None,
        };
        self.last = taken.then_some((deck, id));
        if taken || did == LATER {
            self.why = String::new();
        }
        Some(())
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

/// Every answer the person gave, the newest first.
fn answers(kit: &Kit, app: &App) -> Vec<Node> {
    let mut all: Vec<(&Of, &Question)> =
        trays(app).iter().flat_map(|of| super::answered(&of.tray).into_iter().map(move |q| (of, q))).collect();
    all.sort_by_key(|(_, q)| std::cmp::Reverse(q.answer().map(|a| a.at)));
    if all.is_empty() {
        return vec![kit.words("You have answered none yet.", false, false)];
    }
    let more = all.len().saturating_sub(MOST);
    let mut items: Vec<Node> = all.iter().take(MOST).map(|(of, q)| answered(kit, app, of, q)).collect();
    if more > 0 {
        items.push(kit.words(&format!("{more} older."), false, true));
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
    lines.push(kit.words(&quiet.join(" \u{b7} "), false, true));
    let mut row = vec![does(kit, "Take it back", format!("{BACK}{}", at(of, q)))];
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
            format!("What {name} could not settle by itself. The rest of its work goes on meanwhile.")
        })
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let mut parts = Vec::new();
        if let Some(said) = &self.said {
            let mut row = vec![kit.words(said, false, false)];
            // The way back stands where the answer was given, for the slip of a finger.
            if let Some((deck, id)) = self.last.as_ref().filter(|_| !self.answered) {
                row.push(does(kit, "Take it back", format!("{BACK}{id}//{deck}")));
            }
            parts.push(Node::flow(0, Along::Start, 0, row));
        }
        let unread = app.held::<Trays>().map_or(0, |trays| trays.unread);
        if unread > 0 {
            let decks = if unread == 1 { "one deck".to_string() } else { format!("{unread} decks") };
            let said = format!("The questions of {decks} cannot be read by this version. The file is left as it is.");
            parts.push(kit.words(&said, false, false));
        }
        parts.extend(if self.answered { answers(kit, app) } else { self.waits(kit, app) });
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let mut row = vec![does(kit, "Close", CLOSE.into())];
        if self.answered {
            if super::waiting(app) > 0 {
                row.push(does(kit, "What waits", WAITING.into()));
            }
            return row;
        }
        if trays(app).iter().any(|of| !super::answered(&of.tray).is_empty()) {
            row.push(does(kit, "Your answers", ANSWERED.into()));
        }
        // Neither is the one to press: the app leans neither way.
        if let Some((of, q)) = waiting(app).first() {
            let at = at(of, q);
            row.push(does(kit, "Later", format!("{LATER}{at}")));
            row.push(does(kit, "No", format!("{NO}{at}")));
            row.push(does(kit, "Yes", format!("{YES}{at}")));
        }
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name != WHY {
            self.writing = None;
        }
        match name {
            CLOSE => return After::Closes,
            WHY => self.writing = Some(Writing::new(WHY, &self.why, false)),
            ANSWERED | WAITING => (self.answered, self.said, self.last) = (name == ANSWERED, None, None),
            _ => {
                let _ = self.does(app, name);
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
