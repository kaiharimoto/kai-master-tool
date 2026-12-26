//! A study watched (`CourseMonitor.kt`): what it is reading beside what it is writing, and its thinking under them, as the study
//! keeps them ([`crate::study::monitor`]). Nothing here asks for a frame: what arrives is told on a tick, as an answer's words are.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::Image;
use skia_safe::textlayout::TextAlign;

use super::Studies;
use crate::ai::context::labelled;
use crate::ai::lazy::Lazy;
use crate::parts;
use crate::shell::choosing::{self, Choice};
use crate::shell::{After, App, Dialog};
use crate::study::monitor::{Monitor, Seen, Written};

const CLOSE: &str = "ai:monitor:close";
/// The two panes' boxes.
const READING: &str = "scroll:dialog:ai:reading";
const WRITING: &str = "scroll:dialog:ai:writing";

/// How much of its thinking the dialog shows.
const THOUGHT: usize = 420;

/// The room, in dp, in which the two panes stand side by side.
const BESIDE: f32 = 720.0;

fn last(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(n)..])
}

/// The picture beside what is read, as it came and as it is drawn: made once.
type Decoded = RefCell<Option<(Arc<Seen>, Image)>>;

/// A study watched, over the app.
#[derive(Default)]
struct Watched {
    /// Where what is written is scrolled to.
    list: Rc<Lazy>,
    /// What it last followed: how many things had been read, and written.
    followed: Cell<(u64, u64)>,
    picture: Decoded,
}

/// The study watched.
pub fn open(app: &mut App) {
    app.open_dialog(Watched::default());
}

/// A box with what it is over it, as tall as its words or as tall as it may be.
pub(super) fn pane(over: Vec<Node>, under: Node) -> Node {
    let parts = over.into_iter().chain([under.weighted(1.0, false)]).collect();
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

/// The picture to draw: one that is no picture leaves the one before it (`picture(jpeg, caption)`).
fn drawn(m: &Monitor, decoded: &Decoded) -> Option<(Image, String)> {
    let Some(seen) = &m.picture else {
        decoded.replace(None);
        return None;
    };
    let mut had = decoded.borrow_mut();
    if had.as_ref().is_none_or(|(of, _)| !Arc::ptr_eq(of, seen))
        && let Ok(image) = crate::faces::decode(0, &seen.bytes)
    {
        *had = Some((Arc::clone(seen), image));
    }
    had.as_ref().map(|(of, image)| (image.clone(), of.caption.clone()))
}

fn reading(kit: &Kit, app: &App, m: &Monitor, beside: Option<&(Image, String)>) -> Node {
    let Some(r) = &m.reading else {
        let none = "Nothing read yet. What the study opens appears here as it reads it.";
        return pane(vec![kit.label("Reading", false)], kit.words(none, false, true));
    };
    let mut over = vec![kit.label(&format!("Reading \u{b7} {}", r.place), false), title(kit, &r.title)];
    if let Some((image, caption)) = beside {
        over.push(picture(kit, image, caption));
        if !kotlin::is_blank(caption) {
            over.push(kit.words(caption, false, true));
        }
    }
    let text = kit.words(&r.text, false, false).outside(vec![
        Modifier::Named(READING.into()),
        Modifier::VerticalScrolled(kit.px(crate::builder::SCROLL_REACH), app.scrolled(READING)),
        Modifier::Padding(0, kit.px(6.0), 0, 0),
        choosing::chooses(kit, app, format!("{READING}:words:{}", r.at)),
    ]);
    pane(over, text)
}

fn title(kit: &Kit, words: &str) -> Node {
    kit.nu_text(words, Role::TextMedium, kit.colors.ink, Some(2), TextAlign::Left)
}

/// A page's or a video's picture, whole, as wide as the pane and no taller than it may be.
fn picture(kit: &Kit, image: &Image, caption: &str) -> Node {
    let (around, most) = (kit.px(6.0), kit.px(220.0));
    let (image, says) = (image.clone(), caption.to_string());
    Node::build((Bias::START, Bias::START), move |within| {
        let (wide, tall) = (image.width().max(1) as f32, image.height().max(1) as f32);
        // Never past its own size.
        let height = most.min(image.height()).min((within.max_width as f32 * tall / wide).round() as i32);
        Node::space().outside(vec![
            Modifier::Padding(0, around, 0, around),
            Modifier::FillMaxWidth,
            Modifier::Height(height),
            Modifier::Describes(says.clone()),
            crate::faces::whole_in(&image),
        ])
    })
}

fn writing(kit: &Kit, app: &App, m: &Monitor, list: &Rc<Lazy>) -> Node {
    let over = vec![kit.label("Writing", false)];
    if m.written.is_empty() {
        let none = "Nothing written yet. Notes, playbook entries and the guide appear here as they are written.";
        return pane(over, kit.words(none, false, true));
    }
    let (kit, list, all, chosen) = (kit.clone(), Rc::clone(list), m.written.clone(), app.builder.chosen.clone());
    let under = Node::build((Bias::START, Bias::START), move |within| {
        let between = kit.px(tokens().grid.line as f32);
        let size = (within.max_width, within.max_height);
        list.fitted((&kit, WRITING), size, (all.len(), between), |i| one(&kit, chosen.as_ref(), &all[i]))
    });
    pane(over, under)
}

/// Something written: what it is over its words.
fn one(kit: &Kit, chosen: Option<&Choice>, w: &Written) -> Node {
    let from = &w.place;
    let label = match w.kind.as_str() {
        "notes" => format!("Notes \u{b7} {from}"),
        "guide" => "Guide".to_string(),
        "refused" => format!("Not kept \u{b7} {from}"),
        "exam" => format!("Exam \u{b7} {from}"),
        _ => format!("Playbook \u{b7} {from}"),
    };
    let mut parts = vec![kit.label(&label, w.kind != "refused")];
    if !kotlin::is_blank(&w.title) {
        parts.push(title(kit, &w.title));
    }
    let name = format!("{WRITING}:words:{}:{}:{}", w.at, w.place, w.title);
    parts.push(kit.words(&w.text, false, false).outside(vec![choosing::chooses_of(kit, chosen, name)]));
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

impl Dialog for Watched {
    fn title(&self, app: &App) -> String {
        let studies = app.held::<Studies>();
        let what = if studies.is_some_and(|s| s.exam.running) { "Exam" } else { "Studying" };
        let course = studies.and_then(|s| s.current.as_ref()).map_or("a course", |course| course.label());
        format!("{what} \u{b7} {course}")
    }

    fn describes(&self, app: &App) -> Option<String> {
        let studies = app.held::<Studies>();
        let line = studies.map_or("", |s| if s.exam.running { &s.exam.line } else { &s.line });
        Some(if kotlin::is_blank(line) { "Ready".to_string() } else { line.to_string() })
    }

    fn width(&self) -> f32 {
        1180.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    /// Most of both panes where they stand one over the other.
    fn least(&self, kit: &Kit, app: &App, room: i32) -> f32 {
        if room < kit.px(BESIDE) && !parts::lying(app) { 500.0 } else { 180.0 * kit.text_scale }
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let m = &app.held::<Studies>()?.monitor;
        if self.followed.get().1 != m.turned.1 {
            self.list.to(m.written.len().saturating_sub(1));
        }
        self.followed.set((self.followed.get().0, m.turned.1));
        let (left, right) = (reading(kit, app, m, drawn(m, &self.picture).as_ref()), writing(kit, app, m, &self.list));
        let most = |pane: Node, dp| pane.outside(vec![Modifier::HeightIn(0, kit.px(dp))]);
        // A phone lying down has the width for two and the height for one: under what is read, what is written had none (B1262).
        let panes = if room >= kit.px(BESIDE) || parts::lying(app) {
            let sides = vec![left.weighted(1.0, true), right.weighted(1.0, true)];
            most(Node::row(kit.px(20.0), Bias::START, sides).with(Modifier::FillMaxWidth), 620.0)
        } else {
            Node::column(kit.px(16.0), Bias::START, vec![most(left, 300.0), most(right, 340.0)])
                .with(Modifier::FillMaxWidth)
        };
        let mut parts = vec![panes];
        if !kotlin::is_blank(&m.thinking) {
            let latest = last(&m.thinking, THOUGHT);
            let latest = kotlin::trim(&latest);
            let words = kit.nu_text(latest, Role::Text, kit.colors.quiet, Some(4), TextAlign::Left);
            let above = kit.px(tokens().grid.line as f32);
            let held = labelled(kit, "Thinking", vec![words]);
            parts.push(held.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, above, 0, 0)]));
        }
        Some(Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, _: &mut App, name: &str) -> After {
        if name == CLOSE { After::Closes } else { After::Stays }
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        (list == WRITING).then(|| self.list.scrolled(pixels))
    }

    /// A new page is read from its top.
    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let reads = app.held::<Studies>().map_or(0, |s| s.monitor.turned.0);
        let (was, writes) = self.followed.get();
        self.followed.set((reads, writes));
        was != reads && app.scrolls.remove(READING).is_some_and(|by| by > 0.0)
    }
}
