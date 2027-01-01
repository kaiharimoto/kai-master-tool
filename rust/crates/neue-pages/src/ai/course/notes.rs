//! A course's notes to be read (B1900): what was written down of each chapter as it was studied, which until now Ai alone could
//! open. The chapters stand beside the page, or on a narrow window one in the other's place. Nothing is changed here, and a page of
//! the course itself is not shown: it is its author's, and its address leads there.

use std::cell::Cell;
use std::time::UNIX_EPOCH;

use neue_core::ai::course::course::{self, Chapter, ChapterState, Course};
use neue_core::ai::text::chat_markdown::{self, Block};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::Studies;
use super::studies::read;
use crate::ai::answer::{CARD, Sheet};
use crate::ai::cards::Names;

use crate::ai::hands;
use crate::ai::lazy::Lazy;
use crate::builder::Form;
use crate::menus::Ask;
use crate::parts;
use crate::reader::exports::date;
use crate::shell::choosing;
use crate::shell::{After, App, Dialog};
use crate::work::{Came, Work};

const CLOSE: &str = "ai:notes:close";
const CONTENTS: &str = "ai:notes:contents";
const OPEN: &str = "ai:notes:open";
const BEFORE: &str = "ai:notes:before";
const AFTER: &str = "ai:notes:after";
/// What a chapter begins with, then its place among the rows.
const ROW: &str = "ai:notes:row:";
/// The two boxes.
const LIST: &str = "scroll:dialog:ai:notes-list";
const PAGE: &str = "scroll:dialog:ai:notes-page";

/// The room, in dp, in which the chapters stand beside the page.
const BESIDE: f32 = 720.0;
/// The widest a page's lines are, in dp: a page to read, not a list.
const MEASURE: f32 = 640.0;

const ELSEWHERE: &str = "These notes are on the computer that studied this course.";
const UNREAD: &str = "These notes could not be read just now. Open them again in a moment.";

/// A row of the contents: a course's name, or a chapter of it, by the course's place and the chapter's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Course(usize),
    Chapter(usize, usize),
}

/// A chapter's notes as they were read, and when they were last written.
enum Written {
    Here(Vec<Block>, Option<i64>),
    /// The course says that they were taken, and there is no file of them.
    Elsewhere,
    Unread,
}

/// The notes of every course on this device, over the app.
struct Notes {
    root: Option<DataRoot>,
    courses: Vec<Course>,
    rows: Vec<Row>,
    /// The chapter on show, by its course and its number: a course that is studied meanwhile gets more of them.
    chosen: Option<(String, i32)>,
    /// Whether its page stands in the contents' place, where there is no room for both.
    reading: bool,
    /// Whether there was no such room as it was last drawn.
    narrow: Cell<bool>,
    written: Option<Written>,
    work: Option<Work<Written>>,
    /// The course being studied, and as of when it was last looked at.
    seen: Option<(String, i64)>,
    names: Names,
    list: Lazy,
    page: Lazy,
}

/// Whether notes were taken of `chapter`, all of it or a part.
fn noted(chapter: &Chapter) -> bool {
    chapter.state == ChapterState::Noted || chapter.noted_through > 0
}

/// Whether anything of `course` has notes to read.
pub(super) fn any(course: &Course) -> bool {
    course.chapters.iter().any(noted)
}

/// The notes opened, on `of` where it has any, else on the newest course that has.
pub fn open(app: &mut App, of: Option<&Course>) {
    let mut notes = Notes {
        root: app.folder.clone(),
        courses: Vec::new(),
        rows: Vec::new(),
        chosen: None,
        reading: false,
        narrow: Cell::new(app.builder.form == Form::Phone { tall: true }),
        written: None,
        work: None,
        seen: None,
        names: Names::default(),
        list: Lazy::default(),
        page: Lazy::default(),
    };
    notes.take(app);
    let on = of.and_then(|of| notes.courses.iter().find(|c| c.id == of.id && any(c)));
    let first = on.or_else(|| notes.courses.iter().find(|c| any(c)));
    if let Some(at) = first.and_then(|c| Some((c.id.clone(), c.chapters.iter().find(|ch| noted(ch))?.n))) {
        notes.choose(app, at);
    }
    // Nobody has pressed a chapter yet: a narrow window begins with them all.
    notes.reading = false;
    app.open_dialog(notes);
}

/// The notes at `path`, read away from the window.
fn look(root: &DataRoot, path: &str) -> Written {
    let path = format!("ai/{path}");
    match root.read(&path).map(String::from_utf8) {
        Ok(Ok(text)) if kotlin::is_blank(&text) => Written::Elsewhere,
        Ok(Ok(text)) => {
            let at = root.stamp(&path).ok().and_then(|(_, at)| at.duration_since(UNIX_EPOCH).ok());
            Written::Here(chat_markdown::parse(&text, false), at.and_then(|at| i64::try_from(at.as_millis()).ok()))
        }
        Err(_) if root.is_none(&path) => Written::Elsewhere,
        _ => Written::Unread,
    }
}

impl Notes {
    /// The courses as they stand now, and the rows of them.
    fn take(&mut self, app: &App) {
        let Some(studies) = app.held::<Studies>() else { return };
        self.courses = studies.courses().to_vec();
        // The one being studied is newer than its file was when the courses were read.
        if let Some(now) = &studies.current {
            self.seen = Some((now.id.clone(), now.updated_at));
            match self.courses.iter_mut().find(|c| c.id == now.id) {
                Some(kept) => kept.clone_from(now),
                None => self.courses.insert(0, now.clone()),
            }
        }
        self.courses.retain(|c| !c.chapters.is_empty());
        let rows = self.courses.iter().enumerate().flat_map(|(at, course)| {
            std::iter::once(Row::Course(at)).chain((0..course.chapters.len()).map(move |n| Row::Chapter(at, n)))
        });
        self.rows = rows.collect();
    }

    fn choose(&mut self, app: &App, at: (String, i32)) {
        self.reading = true;
        if self.chosen.as_ref() != Some(&at) {
            self.chosen = Some(at);
            self.written = None;
            self.page.to(0);
        }
        self.look(app);
    }

    /// The chapter on show read from its file, which stays as it is shown until it has been.
    fn look(&mut self, app: &App) {
        let Some((root, (id, n))) = self.root.clone().zip(self.chosen.clone()) else { return };
        let path = course::notes_path(&id, n);
        self.work = Work::begin("ai-notes", app.waker.clone(), move |_, tell| tell.say(self::look(&root, &path))).ok();
    }

    fn on_show(&self) -> Option<(&Course, &Chapter)> {
        let (id, n) = self.chosen.as_ref()?;
        let course = self.courses.iter().find(|c| c.id == *id)?;
        Some((course, course.chapters.iter().find(|ch| ch.n == *n)?))
    }

    /// The chapter with notes `by` places from the one on show, of the same course.
    fn beside(&self, before: bool) -> Option<(String, i32)> {
        let (course, on) = self.on_show()?;
        let noted = || course.chapters.iter().filter(|ch| noted(ch));
        let next = if before { noted().rfind(|ch| ch.n < on.n) } else { noted().find(|ch| ch.n > on.n) };
        Some((course.id.clone(), next?.n))
    }

    fn contents(&self, kit: &Kit, size: (i32, i32)) -> Node {
        let chosen = self.on_show().map(|(course, chapter)| (course.id.as_str(), chapter.n));
        let row = |i: usize| self.row(kit, i, self.rows[i], chosen);
        self.list.fitted((kit, LIST), size, (self.rows.len(), kit.px(10.0)), row)
    }

    fn row(&self, kit: &Kit, i: usize, row: Row, chosen: Option<(&str, i32)>) -> Node {
        let (course, chapter) = match row {
            Row::Course(at) => {
                let over = if i == 0 { 0 } else { kit.px(tokens().grid.unit as f32) };
                let name = kit.label(self.courses[at].label(), false);
                return name.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, over, 0, 0)]);
            }
            Row::Chapter(at, n) => (&self.courses[at], &self.courses[at].chapters[n]),
        };
        let on = chosen == Some((course.id.as_str(), chapter.n));
        let role = if on { Role::TextMedium } else { Role::Text };
        let noted = noted(chapter);
        let ink = if noted { kit.colors.ink } else { kit.colors.quiet };
        let name = format!("{} \u{b7} {}", chapter.n, chapter.title);
        let mut lines = vec![kit.nu_text(&name, role, ink, Some(2), TextAlign::Left)];
        if !noted {
            let why = match chapter.state {
                _ if chapter.gave_up() => "It could not be read",
                ChapterState::Waiting => "Its video has not been listened to yet",
                state if read(state) => "Read, no notes yet",
                _ => "Not read yet",
            };
            lines.push(kit.words(why, false, true));
            return Node::column(0, Bias::START, lines).with(Modifier::FillMaxWidth);
        }
        if chapter.state != ChapterState::Noted {
            lines.push(kit.words("Notes on part of it so far", false, true));
        }
        let press = Press::labelled(format!("{ROW}{i}"), name);
        let press = if on { press } else { press.caption("Read") };
        Node::column(0, Bias::START, lines).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.line(), INFINITY),
            Modifier::Press(press),
        ])
    }

    /// What the page is of, over it: whose course, whose notes, when, and the way to what they are notes on.
    fn head(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let Some((course, chapter)) = self.on_show() else { return Vec::new() };
        let by = if kotlin::is_blank(&course.author) { String::new() } else { format!(" by {}", course.author) };
        let at = match self.written.as_ref() {
            Some(Written::Here(_, Some(at))) => format!(", last written on {}", date(app, *at)),
            _ => String::new(),
        };
        let of = format!(
            "{}'s notes on chapter {} of \u{201c}{}\u{201d}{by}{at}.",
            app.assistant(),
            chapter.n,
            course.label()
        );
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let opens = kit.action("Open the chapter", goes).pressing(Press::new(OPEN)).outside(vec![kit.flush_start()]);
        vec![
            kit.title(&chapter.title, false),
            kit.words(&of, false, false),
            kit.words(&chapter.url, false, true),
            opens,
        ]
    }

    fn read(&self, kit: &Kit, app: &App, (room, height): (i32, i32)) -> Node {
        if self.chosen.is_none() {
            let none = if self.courses.is_empty() {
                "No course has been studied on this device. Notes stay on the computer that studied the course."
            } else {
                "No notes yet. They are written a chapter at a time as the course is studied."
            };
            return kit.words(none, false, true);
        }
        let (words, quiet) = match self.written.as_ref() {
            None => ("Reading\u{2026}", true),
            Some(Written::Elsewhere) => (ELSEWHERE, false),
            Some(Written::Unread) => (UNREAD, false),
            Some(Written::Here(blocks, _)) => return self.page(kit, app, blocks, (room, height)),
        };
        let parts = self.head(kit, app).into_iter().chain([kit.words(words, false, quiet)]);
        Node::column(kit.px(tokens().grid.unit as f32), Bias::START, parts.collect())
    }

    /// The page: what it is of goes with it as it is scrolled, or on a small window there would be no room to read.
    fn page(&self, kit: &Kit, app: &App, blocks: &[Block], (room, height): (i32, i32)) -> Node {
        let width = room.min(kit.px(MEASURE * kit.text_scale));
        let sheet = Sheet {
            kit,
            pool: &app.builder.cards,
            names: &self.names,
            faces: &app.faces,
            corner: &|card| app.builder.listed(card),
            phone: app.builder.form.phone(),
            pictured: false,
        };
        let (id, n) = self.chosen.as_ref().map_or(("", 0), |(id, n)| (id.as_str(), *n));
        let chosen = app.builder.chosen.as_ref();
        let (unit, line) = (kit.px(tokens().grid.unit as f32), kit.px(tokens().grid.line as f32));
        let row = |i: usize| {
            let Some(at) = i.checked_sub(1) else {
                let over = Node::column(unit, Bias::START, self.head(kit, app));
                return over.outside(vec![Modifier::Padding(0, 0, 0, line)]);
            };
            let words = sheet.blocks(&blocks[at..=at], width);
            words.outside(vec![choosing::chooses_of(kit, chosen, format!("{PAGE}:{id}:{n}:{at}"))])
        };
        self.page.fitted((kit, PAGE), (width, height), (blocks.len() + 1, kit.px(10.0)), row)
    }
}

impl Dialog for Notes {
    fn title(&self, _: &App) -> String {
        "Notes".to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "What {} wrote down of each course as it studied it, a chapter at a time. You can read them here, not change them.",
            app.assistant()
        ))
    }

    fn width(&self) -> f32 {
        1080.0
    }

    fn fitted(&self) -> bool {
        true
    }

    fn least(&self, kit: &Kit, _: &App, _: i32) -> f32 {
        200.0 * kit.text_scale
    }

    fn body_in(&self, kit: &Kit, app: &App, (room, height): (i32, i32)) -> Node {
        // On a phone lying down they stand beside it at any size: over it they would leave no page.
        self.narrow.set(parts::under(kit, room, BESIDE) && !parts::lying(app));
        if self.rows.is_empty() {
            return self.read(kit, app, (room, height));
        }
        if !self.narrow.get() {
            let gap = kit.px((tokens().grid.gutter * 2) as f32);
            let wide = (room - gap) * 2 / 3;
            let list = self.contents(kit, (room - gap - wide, height));
            return Node::row(gap, Bias::START, vec![list, self.read(kit, app, (wide, height))]);
        }
        if !self.reading {
            return self.contents(kit, (room, height));
        }
        let back = kit.action("\u{2190} Contents", ActionStyle::default()).pressing(Press::new(CONTENTS));
        let back = back.outside(vec![kit.flush_start()]);
        let taken = measure(&back, Constraints::up_to(room, INFINITY)).bounds.height;
        Node::column(0, Bias::START, vec![back, self.read(kit, app, (room, (height - taken).max(0)))])
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let plain = |words: &str, name: &str| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
        let mut ways = Vec::new();
        if self.chosen.is_some() && (self.reading || !self.narrow.get()) {
            for (words, name, before, none) in [
                ("Previous", BEFORE, true, "These are the first notes"),
                ("Next", AFTER, false, "There are no notes after these"),
            ] {
                let why = self.beside(before).is_none().then_some(none);
                let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
                ways.push(kit.action(words, style).pressing(Press::new(name).unless(why.is_some(), why)));
            }
        }
        ways.push(plain("Close", CLOSE));
        ways
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CLOSE => return After::Closes,
            CONTENTS => self.reading = false,
            BEFORE | AFTER => {
                if let Some(at) = self.beside(name == BEFORE) {
                    self.choose(app, at);
                }
            }
            OPEN => {
                let url = self.on_show().map(|(_, chapter)| chapter.url.clone());
                app.asked.extend(url.map(Ask::Browse));
            }
            _ if name.starts_with(CARD) => {
                if let Some(id) = hands::reads(app, name) {
                    app.desk.viewing = Some(id);
                }
            }
            _ => {
                let row = name.strip_prefix(ROW).and_then(|i| self.rows.get(i.parse::<usize>().ok()?)).copied();
                if let Some(Row::Chapter(at, n)) = row {
                    self.choose(app, (self.courses[at].id.clone(), self.courses[at].chapters[n].n));
                }
            }
        }
        After::Stays
    }

    /// The page goes back to the contents first, where it stands in their place.
    fn back(&mut self, _: &mut App) -> bool {
        self.narrow.get() && !self.rows.is_empty() && std::mem::take(&mut self.reading)
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        match list {
            LIST => Some(self.list.scrolled(pixels)),
            PAGE => Some(self.page.scrolled(pixels)),
            _ => None,
        }
    }

    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let mut heard = false;
        let studied = app.held::<Studies>().map(|studies| {
            let now = studies.current.as_ref().map(|c| (c.id.clone(), c.updated_at));
            now != self.seen || (self.courses.is_empty() && !studies.courses().is_empty())
        });
        if studied == Some(true) {
            self.take(app);
            self.look(app);
            heard = true;
        }
        match self.work.as_ref().and_then(Work::next) {
            Some(Came::Found(written)) => self.written = Some(written),
            Some(Came::Died(_)) => self.written = Some(Written::Unread),
            _ => return heard,
        }
        true
    }
}
