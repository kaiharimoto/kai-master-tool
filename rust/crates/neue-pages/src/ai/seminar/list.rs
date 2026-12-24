//! The seminars kept (`SeminarsDialog`), each with its length, where it stands and what can be done with it, and one read as
//! Ai reads it (`SeminarReader`): what was said and done in the order of its clock, its duels a press away. Deleting one asks
//! again first.

use std::rc::Rc;

use neue_core::ai::seminar::seminar::{DONE, PARTIAL, Seminar};
use neue_core::ai::seminar::seminar_timeline;
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::bar::so_far;
use super::{called, learn, start};
use crate::ai::lazy::Lazy;
use crate::seminars::files::Entry;
use crate::seminars::ways::Ear;
use crate::seminars::{Seminars as Kept, clock, day, state};
use crate::shell::{After, App, Dialog};
use crate::work::{Came, Tell, Work};

const CLOSE: &str = "ai:seminars:close";
const RECORD: &str = "ai:seminars:record";
const BACK: &str = "ai:seminars:back";
const TEACH: &str = "ai:seminars:teach";
/// What each action of a seminar begins with, then its deck and its id; and a duel's of the one read, then the duel's id.
const READ: &str = "ai:seminars:read:";
const WRITE: &str = "ai:seminars:write:";
const STOP: &str = "ai:seminars:stop:";
const SOUND: &str = "ai:seminars:sound:";
const DELETE: &str = "ai:seminars:delete:";
const REALLY: &str = "ai:seminars:really:";
const KEEP: &str = "ai:seminars:keep:";
const DUEL: &str = "ai:seminars:duel:";
/// The lines of the one read.
const LINES: &str = "scroll:dialog:ai:seminar";

struct Seminars {
    entries: Vec<Entry>,
    reading: Option<Work<Vec<Entry>>>,
    /// Whether they have been read, and whether that ended before its end.
    read: bool,
    died: bool,
    /// The one it was opened on, until it is read.
    asked: Option<String>,
    /// The one that is asked about once more before it goes, by its deck and its id.
    confirming: Option<(String, String)>,
    /// The one being read, and its lines.
    open: Option<(Seminar, Rc<Vec<String>>)>,
    place: Rc<Lazy>,
    /// What the recorder had counted to as they were read.
    changed: u64,
}

/// The list opened.
pub fn open(app: &mut App) {
    show(app, None);
}

/// The same on the seminar called `id`, once it is read.
pub fn read(app: &mut App, id: &str) {
    show(app, Some(id.to_string()));
}

fn show(app: &mut App, asked: Option<String>) {
    let mut seminars = Seminars {
        entries: Vec::new(),
        reading: None,
        read: false,
        died: false,
        asked,
        confirming: None,
        open: None,
        place: Rc::default(),
        changed: 0,
    };
    seminars.changed = app.held::<Kept>().map_or(0, |own| own.changed);
    seminars.reread(app);
    app.open_dialog(seminars);
}

fn key(s: &Seminar) -> (String, String) {
    (s.deck.clone(), s.id.clone())
}

impl Seminars {
    fn reread(&mut self, app: &App) {
        let Some(files) = app.held::<Kept>().and_then(Kept::files).cloned() else { return };
        let does = move |_: &_, tell: &Tell<Vec<Entry>>| {
            files.sweep();
            tell.say(files.all());
        };
        self.reading = Work::begin("ai-seminars", app.waker.clone(), does).ok();
    }

    /// `s` read from its beginning.
    fn opens(&mut self, s: Seminar) {
        let lines = seminar_timeline::lines(&s, 0, i64::MAX).into_iter().map(|line| line.text).collect();
        self.place.to(0);
        self.open = Some((s, Rc::new(lines)));
    }

    fn at(&self, name: &str, lead: &str) -> Option<&Entry> {
        let (deck, id) = name.strip_prefix(lead)?.rsplit_once('/')?;
        self.entries.iter().find(|e| e.seminar.deck == deck && e.seminar.id == id)
    }

    fn row(&self, kit: &Kit, app: &App, e: &Entry) -> Node {
        let (s, plain) = (&e.seminar, ActionStyle::default());
        let name = |of: &str| format!("{of}{}/{}", s.deck, s.id);
        let head = vec![
            kit.words(called(s), true, false),
            kit.label(&clock(s.duration_ms), true),
            kit.label(&day(s.started_at, app.zone), true),
        ];
        let act = |says: &str, of: &str| kit.action(says, plain).pressing(Press::new(name(of)));
        let mut ways = vec![act("Read", READ)];
        let own = app.held::<Kept>();
        let writing = own.and_then(Kept::listening);
        let mine = writing.filter(|writing| writing.id == s.id);
        // Nothing of it goes while something is still being written for it.
        let bound = own.is_some_and(|own| own.works_on(&s.deck, &s.id));
        if mine.is_some() {
            ways.push(act("Stop", STOP));
        } else if e.sound > 0 && own.is_some_and(|own| own.ear(app) != Ear::None) {
            let (says, tip) = match s.transcription.state.as_str() {
                DONE => ("Write out again", "Write it out again from the start, with the model and language set now"),
                PARTIAL => ("Go on writing out", "Write out what you said, on this computer"),
                _ => ("Write out", "Write out what you said, on this computer"),
            };
            let busy = writing.is_some() || bound;
            let why =
                "Its sound is being prepared, another seminar is being written out, or this one is still recording";
            let press = Press::new(name(WRITE)).tip(tip, None).unless(busy, Some(why));
            ways.push(kit.action(says, ActionStyle { disabled: busy, ..plain }).pressing(press));
        }
        if e.sound > 0 {
            let tip = "Delete the sound from this computer; the text is kept";
            let press = Press::new(name(SOUND)).tip(tip, None).unless(bound, None);
            let style = ActionStyle { disabled: bound, ..plain };
            ways.push(kit.action("Delete sound", style).pressing(press));
        }
        if self.confirming.as_ref() == Some(&key(s)) {
            let primary = ActionStyle { primary: true, ..plain };
            ways.push(kit.action("Delete it for good", primary).pressing(Press::new(name(REALLY))));
            ways.push(act("Keep it", KEEP));
        } else {
            let style = ActionStyle { disabled: bound, ..plain };
            ways.push(kit.action("Delete", style).pressing(Press::new(name(DELETE)).unless(bound, None)));
        }
        let stands =
            mine.map_or_else(|| state(s, e.sound > 0), |writing| format!("Writing out \u{b7} {}", so_far(writing)));
        let parts = vec![
            Node::row(kit.px(10.0), Bias::CENTER, head),
            kit.words(&stands, false, true),
            Node::flow(0, Along::Start, 0, ways).outside(vec![kit.flush_start()]),
        ];
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// The one read: its duels, then every line of it.
    fn reader(&self, kit: &Kit, s: &Seminar, lines: &Rc<Vec<String>>) -> Node {
        let grid = tokens().grid;
        let mut parts = Vec::new();
        let duels = self.entries.iter().find(|e| key(&e.seminar) == key(s)).map_or(&[][..], |e| &e.duels);
        if !duels.is_empty() {
            let label = kit.label("Its duels", false);
            let mut row = vec![label.outside(vec![Modifier::Padding(0, 0, kit.px((grid.unit * 2) as f32), 0)])];
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            row.extend(duels.iter().enumerate().map(|(i, id)| {
                let tip = "Open it on the Duel page as a replay; Keep puts it in the library";
                let press = Press::new(format!("{DUEL}{id}")).tip(tip, None);
                kit.action(&format!("Duel {}", i + 1), goes).pressing(press)
            }));
            let below = Modifier::Padding(0, 0, 0, kit.px(grid.line as f32));
            parts.push(Node::row(0, Bias::CENTER, row).outside(vec![below]));
        }
        let (kit_of, lines, place) = (kit.clone(), Rc::clone(lines), Rc::clone(&self.place));
        let (most, between) = (kit.px(520.0), kit.px(4.0));
        let list = Node::build((Bias::START, Bias::START), move |within| {
            let size = (within.max_width, within.max_height.min(most));
            place.fitted((&kit_of, LINES), size, (lines.len(), between), |i| kit_of.words(&lines[i], false, false))
        });
        parts.push(list.weighted(1.0, false));
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }

    /// Why Ai cannot be taught from `s`.
    fn why(app: &App, s: &Seminar) -> Option<String> {
        if app.builder.deck_id.as_ref() != Some(&s.deck) {
            let name = if kotlin::is_blank(&s.deck_name) { "its deck" } else { &s.deck_name };
            Some(format!("Open \u{201c}{name}\u{201d} in the builder first"))
        } else if app.settings().ai.connection().is_none() {
            Some(format!("Set up {} first", app.settings().ai.name))
        } else {
            s.speech.is_empty().then(|| "Write it out first: there is nothing said in it yet".to_string())
        }
    }

    /// A duel of the one read put on the Duel page, as a replay that is not kept (`openDuel`). Whether it was.
    fn plays(&self, app: &mut App, name: &str) -> bool {
        let Some((s, _)) = &self.open else { return false };
        let duels = self.entries.iter().find(|e| key(&e.seminar) == key(s)).map(|e| &e.duels);
        let id = name.strip_prefix(DUEL).and_then(|id| duels?.iter().find(|duel| *duel == id));
        let Some(id) = id else { return false };
        if !app.with(|own: &mut Kept, app| own.open_duel(app, s, id)) {
            return false;
        }
        // The page is turned on the next input, and this one is under way.
        app.waker.wake();
        true
    }

    fn deletes(&mut self, app: &mut App, s: &Seminar, sound_only: bool) {
        self.confirming = None;
        // The list is read again as it hears that something changed.
        app.with(|own: &mut Kept, app| {
            if !own.works_on(&s.deck, &s.id) {
                own.delete(app, &s.deck, &s.id, sound_only);
            }
        });
    }
}

impl Dialog for Seminars {
    fn title(&self, _: &App) -> String {
        self.open.as_ref().map_or("Seminars", |(s, _)| called(s)).to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(match &self.open {
            Some((s, _)) => {
                format!("{} \u{b7} {} \u{b7} {}", clock(s.duration_ms), day(s.started_at, app.zone), state(s, true))
            }
            None => format!(
                "What you did and said, recorded for {} to learn from. The text travels with your decks; the sound stays on \
                 this computer.",
                app.settings().ai.name
            ),
        })
    }

    fn width(&self) -> f32 {
        if self.open.is_some() { 760.0 } else { 720.0 }
    }

    fn scrolls(&self) -> bool {
        self.open.is_none()
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        if let Some((s, lines)) = &self.open {
            return Some(self.reader(kit, s, lines));
        }
        let mut parts = Vec::new();
        if self.died {
            parts.push(kit.words("The seminars could not be read.", false, false));
        } else if !self.read && self.reading.is_some() {
            parts.push(kit.words("Reading them\u{2026}", false, true));
        } else if self.entries.is_empty() {
            let name = &app.settings().ai.name;
            let none = format!("None yet. Record one from here, the palette, or {name}'s panel.");
            parts.push(kit.words(&none, false, false));
        }
        parts.extend(self.entries.iter().map(|e| self.row(kit, app, e)));
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let plain = ActionStyle::default();
        let primary = ActionStyle { primary: true, ..plain };
        let Some((s, _)) = &self.open else {
            let mut out = vec![kit.action("Close", plain).pressing(Press::new(CLOSE))];
            if !app.android && !super::bar::recording(app) {
                let opens = ActionStyle { opens: true, ..primary };
                out.push(kit.action("Record a seminar", opens).pressing(Press::new(RECORD)));
            }
            return out;
        };
        let mut out = vec![kit.action("Back", plain).pressing(Press::new(BACK))];
        let ai = &app.settings().ai;
        if ai.enabled {
            let why = Self::why(app, s);
            let style = ActionStyle { disabled: why.is_some(), ..primary };
            let press = Press::new(TEACH).unless(why.is_some(), why.as_deref());
            out.push(kit.action(&format!("Teach {} from it", ai.name), style).pressing(press));
        }
        out
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CLOSE => return After::Closes,
            RECORD => {
                start::open(app);
                return After::Closes;
            }
            BACK => self.open = None,
            TEACH => {
                if let Some((s, _)) = self.open.as_ref().filter(|(s, _)| Self::why(app, s).is_none()) {
                    let intensity = TuneIntensity::of(Some(&app.settings().ai.tune_intensity));
                    learn::start(app, Some(s), intensity);
                    return After::Closes;
                }
            }
            _ if name.starts_with(DUEL) => {
                if self.plays(app, name) {
                    return After::Closes;
                }
            }
            _ if name.starts_with(STOP) => app.with(|own: &mut Kept, _| own.stop_transcribing()),
            _ => {
                if let Some(s) = self.at(name, READ).map(|e| e.seminar.clone()) {
                    self.opens(s);
                } else if let Some(s) = self.at(name, WRITE).map(|e| e.seminar.clone()) {
                    let again = s.transcription.state == DONE;
                    app.with(|own: &mut Kept, app| own.transcribe(app, &s.deck, &s.id, again));
                } else if let Some(s) = self.at(name, SOUND).map(|e| e.seminar.clone()) {
                    self.deletes(app, &s, true);
                } else if let Some(s) = self.at(name, REALLY).map(|e| e.seminar.clone()) {
                    if self.confirming.as_ref() == Some(&key(&s)) {
                        self.deletes(app, &s, false);
                    }
                } else if let Some(s) = self.at(name, DELETE).map(|e| key(&e.seminar)) {
                    self.confirming = Some(s);
                } else if name.starts_with(KEEP) {
                    self.confirming = None;
                }
            }
        }
        After::Stays
    }

    fn back(&mut self, _: &mut App) -> bool {
        self.open.take().is_some()
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        (list == LINES).then(|| self.place.scrolled(pixels))
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let changed = app.held::<Kept>().map_or(self.changed, |own| own.changed);
        if changed != self.changed && self.reading.is_none() {
            self.changed = changed;
            self.reread(app);
        }
        match self.reading.as_ref().and_then(Work::next) {
            Some(Came::Found(entries)) => (self.entries, self.died) = (entries, false),
            Some(Came::Died(_)) => self.died = true,
            Some(Came::Over) => {
                self.reading = None;
                return false;
            }
            None => return false,
        }
        self.read = true;
        let asked = self.asked.take();
        if let Some(s) = self.entries.iter().map(|e| &e.seminar).find(|s| asked.as_ref() == Some(&s.id)).cloned() {
            self.opens(s);
        }
        true
    }
}
