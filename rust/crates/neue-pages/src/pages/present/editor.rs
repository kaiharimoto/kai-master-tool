//! The editor (`PresentEditor.kt`): the bar, the slides down the left, the slide being made with its notes under it, and what is
//! selected on the right. No line stands between them: each keeps its own room.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::present::edit::present_edits;
use neue_core::present::play::builds;
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::present::{slide_layouts, themes};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::text::{Caret, Raster};
use std::sync::Arc;

use super::canvas::{self, Canvas};
use super::scrub::{self, Scrub, Scrubbed};
use super::sorter::{self, Carry};
use super::words::Words;
use super::{Start, bar, form, menus, props, recording, taken};
use crate::desk::{Button, Input};
use crate::fingers::FingerPhase;
use crate::menus::Ask;
use crate::parts::{self, Writing};
use crate::present::actions::{self, Mark};
use crate::present::holder::Presentations;
use crate::shell::{App, Drawn, Room};

/// The notes' field, and what stands over it.
pub(super) const NOTES: &str = "present:notes";
/// The box they and the line over them scroll in.
const NOTED_IN: &str = "scroll:present:notes";
const NOTED: &str = "present:notes:next";
const REHEARSED: &str = "present:notes:rehearse";
const FIRST: &str = "present:first";

/// The page's width, in dp, under which its panes are a phone's: beside the desk's an upright tablet's slide is a stamp.
const PANES: f32 = 900.0;
/// The panes' widths and the notes' height, in dp: a desk's and a phone's.
const SORTER: (f32, f32) = (196.0, 132.0);
const PROPS: (f32, f32) = (336.0, 260.0);
const NOTES_HIGH: (f32, f32) = (112.0, 120.0);

/// The editor's hands.
#[derive(Default)]
pub(super) struct Editor {
    canvas: Canvas,
    carry: Option<Carry>,
    /// The words written on the slide.
    words: Option<Words>,
    /// The slide the list last followed.
    followed: Option<(String, String)>,
    /// Where the pointer is, for the wheel.
    pointer: Option<(f32, f32)>,
    /// An amount of the panel, dragged.
    scrub: Option<Scrub>,
}

/// What the editor draws from.
pub(super) struct Seen<'a> {
    pub app: &'a App,
    pub present: &'a Presentations,
    pub p: &'a Arc<Presentation>,
    pub slide: &'a Slide,
    pub writing: Option<&'a Writing>,
}

/// The page, `room` pixels.
pub(super) fn body(
    kit: &Kit,
    (app, present, p): (&App, &Presentations, &Arc<Presentation>),
    (editor, writing): (&Editor, Option<&Writing>),
    room: Room,
) -> Node {
    let bar = bar::draw(kit, (app, present, p), room.width, writing);
    let Some(slide) = present.slide() else {
        let style = ActionStyle { primary: true, ..ActionStyle::default() };
        let add = kit.action("Add a slide", style).pressing(Press::new(FIRST)).outside(vec![kit.flush_start()]);
        let round = kit.px(24.0);
        let add = add.outside(vec![Modifier::Padding(round, kit.px(12.0), round, round)]);
        return Node::column(0, Bias::START, vec![bar, add]).with(Modifier::FillMaxSize);
    };
    let seen = Seen { app, present, p, slide, writing };
    let high = (room.height - kit.px(bar::HIGH)).max(1);
    let small = parts::headed_under(kit, app, room, PANES);
    let of = |(desk, phone): (f32, f32)| kit.px(if small { phone } else { desk });
    let foot = kit.px(if app.builder.form.phone() { NOTES_HIGH.1 } else { NOTES_HIGH.0 }
        * if kit.large() { kit.text_scale } else { 1.0 });
    // Never the most of the height, which is the slide's.
    let foot = if kit.large() { foot.min(high * 2 / 5) } else { foot };
    let (left, right) = (of(SORTER), of(PROPS));
    let middle = (room.width - left - right).max(1);
    let sheet = canvas::Sheet { kit, app, present, writing: editor.words.as_ref() };
    let made = Node::column(
        0,
        Bias::START,
        vec![
            sheet.draw((middle, (high - foot).max(1))),
            notes(kit, &seen).outside(vec![Modifier::Width(middle), Modifier::Height(foot), Modifier::Clip]),
        ],
    );
    let list = sorter::draw(kit, app, present, (p, editor.carry.as_ref()), (left, high), writing);
    let row = Node::row(0, Bias::START, vec![list, made, props::draw(kit, &seen, (right, high))]);
    Node::column(0, Bias::START, vec![bar, row]).with(Modifier::FillMaxSize)
}

/// The notes (`NotesPane`), and what comes next in a line over them (`ReadyLine`).
fn notes(kit: &Kit, seen: &Seen<'_>) -> Node {
    let cues = builds::compile(seen.slide).count();
    let label = if seen.app.builder.form.phone() {
        "Speaker notes".to_string()
    } else if cues > 1 {
        format!("Notes \u{b7} {cues} cues")
    } else {
        "Speaker notes \u{b7} private".to_string()
    };
    let tip = "Use --- on its own line between cues. Include one for arrival and one per click.";
    let label = kit.label(&label, true).pressing(Press::new("present:notes:tip").tip(tip, None));
    let mut row = Vec::new();
    let shown: Vec<&Slide> = seen.p.slides.iter().filter(|slide| !slide.hidden).collect();
    if !shown.is_empty() {
        let noted = shown.iter().filter(|slide| !kotlin::is_blank(&slide.notes)).count();
        let rehearsed = shown.iter().any(|slide| slide.duration_ms.is_some());
        let does = |words: &str, name: &str| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
        row.push(does(&format!("Notes on {noted} of {}", shown.len()), NOTED));
        row.push(does(if rehearsed { "Rehearsed" } else { "Not rehearsed" }, REHEARSED));
    }
    let (across, down) = (kit.px(16.0), kit.px(8.0));
    let row = if kit.large() {
        kit.across(0, std::iter::once(label).chain(row).collect()).with(Modifier::FillMaxWidth)
    } else {
        let row = [label, Node::space().weighted(1.0, true)].into_iter().chain(row).collect();
        Node::row(0, Bias::CENTER, row).with(Modifier::FillMaxWidth)
    };
    let said = parts::written(seen.writing, NOTES, &seen.slide.notes);
    let none = "One note for the slide, or a cue for arrival and each click. Separate cues with --- on its own line.";
    let field = parts::notes(kit, seen.app, NOTES, said, none);
    let held = Node::column(0, Bias::START, vec![row, field]).with(Modifier::Padding(across, down, across, down));
    if !kit.large() {
        return held;
    }
    let scrolled = Modifier::VerticalScrolled(kit.px(30.0), seen.app.scrolled(NOTED_IN));
    held.outside(vec![Modifier::FillMaxWidth, scrolled]).named(NOTED_IN)
}

/// What the field called `name` says now, and whether it may be several lines; none for one that is not the editor's.
pub(super) fn field(app: &App, present: &Presentations, name: &str) -> Option<(String, bool)> {
    if name.starts_with(form::PROP) {
        return props::now(app, present).written(name);
    }
    let slide = present.slide();
    match name {
        bar::NAME => Some((present.open()?.name.clone(), false)),
        NOTES => Some((slide?.notes.clone(), true)),
        sorter::NAMING => {
            let id = present.naming_section.as_ref()?;
            Some((present.open()?.slide(id)?.section.clone().unwrap_or_default(), false))
        }
        _ => None,
    }
}

/// What was written in a field of the panel, as it is typed or once it is let go of (`over`).
pub(super) fn put(app: &mut App, name: &str, text: &str, over: bool) {
    let put = app.held::<Presentations>().and_then(|present| props::now(app, present).wrote(name, over));
    if let Some(put) = put {
        put(app, text);
    }
}

/// What was written in one of the editor's own fields, kept as it is typed.
pub(super) fn wrote(present: &mut Presentations, name: &str, text: &str) {
    match name {
        bar::NAME => present.rename(text),
        NOTES => {
            let key = format!("notes-{}", present.slide().map(|slide| slide.id.clone()).unwrap_or_default());
            let notes = |slide: Slide| Slide { notes: text.to_string(), ..slide };
            actions::on_slide(present, "Notes", Some(&key), notes);
        }
        sorter::NAMING => {
            let Some(id) = present.naming_section.clone() else { return };
            present.edit("Name the section", Some(&format!("section-{id}")), |p, _| {
                present_edits::update_slide(p, &id, |s| Slide { section: Some(text.to_string()), ..s })
            });
        }
        _ => {}
    }
}

/// A press on nothing beside the slide or over it, whose box begins at `corner`, ends the words being written there, as one on the slide
/// does. To its right, and under it on a phone, is what is done to those words. Whether there were any.
fn ends_words(present: &mut Presentations, at: (f32, f32), corner: (f32, f32)) -> bool {
    (at.0 < corner.0 || at.1 < corner.1) && present.writing.take().is_some()
}

impl Editor {
    /// What the words on the slide say, while they have the keys.
    pub(super) fn writes(&self) -> Option<&str> {
        self.words.as_ref().map(Words::said)
    }

    /// The words being written on the slide, for whoever hears the page: what they are known by, what they say and where the caret is.
    pub(super) fn written(&self) -> Option<(String, String, Caret)> {
        self.words.as_ref().map(Words::told)
    }

    /// The words on the slide followed: begun when an element is to be written, and let go of when it no longer is.
    /// Nothing is written on a slide that was left, nor in what is no more.
    pub(super) fn follow(&mut self, present: &mut Presentations) {
        let here = |id: &String| present.slide().is_some_and(|slide| slide.element(id).is_some());
        if present.writing.as_ref().is_some_and(|id| !here(id)) {
            present.writing = None;
        }
        if self.words.as_ref().is_none_or(|words| !words.is(present)) {
            self.words = Words::begin(present);
        } else if let Some(words) = &mut self.words {
            words.read(present);
        }
    }

    /// The page laid out: the canvas knows its size, and the list shows the slide turned to.
    pub(super) fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let Some(r) = drawn.placed.whole(canvas::CANVAS) else { return false };
        let turned = app.with(|present: &mut Presentations, _| {
            present.view = (r[2] - r[0], r[3] - r[1]);
            self.follow(present);
            Some((present.open()?.id.clone(), present.slide()?.id.clone()))
        });
        if self.carry.is_some() || self.followed == turned {
            return false;
        }
        let was = std::mem::replace(&mut self.followed, turned.clone());
        let Some((p, id)) = turned else { return false };
        // A list just opened begins at the slide before the one in view, whether or not it would show both.
        let begins = was.is_none_or(|(of, _)| of != p);
        sorter::follow(app, drawn, &id, begins)
    }

    pub(super) fn wakes(&self) -> Option<i64> {
        self.canvas.wakes()
    }

    pub(super) fn over(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let present = app.held::<Presentations>();
        self.carry
            .as_ref()
            .zip(present)
            .map(|(carry, present)| sorter::over(kit, app, present, carry))
            .unwrap_or_default()
    }

    /// Everything the editor was at is put down.
    pub(super) fn put_down(&mut self, app: &mut App) {
        self.carry = None;
        app.with(|present: &mut Presentations, _| self.canvas.let_go(present));
    }

    /// An input nothing with a press of its own took. Whether anything changed.
    pub(super) fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> bool {
        let slid = |name: &str| props::now(app, app.held::<Presentations>()?).slid(name);
        let is = |name: &str| name.starts_with(form::PROP);
        match scrub::follow(&mut self.scrub, drawn, input, is, |name| slid(name).map(|(now, span, _)| (now, span))) {
            Scrubbed::Nothing => {}
            Scrubbed::Held => return true,
            Scrubbed::To(to) => {
                let put = self.scrub.as_ref().and_then(|scrub| slid(&scrub.name));
                if let Some((.., put)) = put {
                    put(app, to);
                }
                return true;
            }
        }
        app.with(|present: &mut Presentations, app| {
            let done = self.hands(app, present, drawn, input, time);
            self.follow(present);
            done
        })
    }

    /// The keys for what stands on the slide ([`desk_shortcuts::OURS`]), while nothing is written.
    pub(super) fn steps(app: &App, present: &mut Presentations, input: &Input<'_>) -> bool {
        let (Input::Key(key, false, false, false) | Input::Again(key, false, false, false)) = input else {
            return false;
        };
        if present.writing.is_some() || app.covered() {
            return false;
        }
        match *key {
            "bracketright" => actions::step(present, true),
            "bracketleft" => actions::step(present, false),
            "enter" if matches!(input, Input::Key(..)) => actions::write(present),
            _ => false,
        }
    }

    fn hands(
        &mut self,
        app: &mut App,
        present: &mut Presentations,
        drawn: &Drawn<'_>,
        input: Input<'_>,
        time: i64,
    ) -> bool {
        let corner = |at: (f32, f32)| canvas::corner(drawn, at);
        let own = |at: (f32, f32), corner: (f32, f32)| (at.0 - corner.0, at.1 - corner.1);
        let raster = Raster::compose();
        let on_slide = |present: &Presentations, at: (f32, f32)| {
            let (w, h) = present.view;
            (present.zoom.to_canvas_x(at.0, w, h), present.zoom.to_canvas_y(at.1, w, h))
        };
        match input {
            Input::Pressed(x, y, button, _) => {
                let Some((corner, on)) = corner((x, y)) else { return false };
                if !on {
                    self.carry = Carry::begin(present, drawn, (x, y));
                    return ends_words(present, (x, y), corner) || self.carry.is_some();
                }
                let at = own((x, y), corner);
                let place = on_slide(present, at);
                if button == Button::Primary
                    && let Some(words) = &mut self.words
                    && words.pointed(present, place, true, raster)
                {
                    return true;
                }
                self.canvas.pressed(app, present, (at, corner), (None, button), time);
                true
            }
            Input::Moved(x, y) => {
                self.pointer = Some((x, y));
                if let Some(carry) = &mut self.carry {
                    carry.moved(app, drawn, y);
                    return true;
                }
                let Some((corner, _)) = corner((x, y)) else { return false };
                let at = own((x, y), corner);
                if let Some(words) = self.words.as_mut().filter(|words| words.picking) {
                    return words.pointed(present, on_slide(present, at), false, raster);
                }
                self.canvas.moved(app, present, at, drawn.density)
            }
            Input::Released(..) => {
                if let Some(carry) = self.carry.take() {
                    carry.drop(present);
                } else if let Some(words) = self.words.as_mut().filter(|words| words.picking) {
                    words.picking = false;
                } else {
                    self.canvas.lifted(present, time);
                }
                true
            }
            Input::Finger(finger) => {
                let at = (finger.x, finger.y);
                if finger.phase == FingerPhase::Down && !self.canvas.held() && !corner(at).is_some_and(|(_, on)| on) {
                    self.carry = Carry::begin(present, drawn, at);
                    if corner(at).is_some_and(|(corner, _)| ends_words(present, at, corner)) {
                        return true;
                    }
                }
                if let Some(carry) = &mut self.carry {
                    match finger.phase {
                        FingerPhase::Down => {}
                        FingerPhase::Moved => carry.moved(app, drawn, finger.y),
                        FingerPhase::Up => {
                            if let Some(carry) = self.carry.take() {
                                carry.drop(present);
                            }
                        }
                        FingerPhase::Cancelled => self.carry = None,
                    }
                    return true;
                }
                let Some((corner, _)) = corner(at) else { return false };
                self.canvas.finger(app, present, (finger, corner, drawn.density), time)
            }
            Input::Wheel(wheel) => {
                let Some(at) = self.pointer else { return false };
                let Some((corner, true)) = corner(at) else { return false };
                Canvas::wheel(present, wheel, own(at, corner), app.holding.ctrl)
            }
            Input::Tick => {
                let Some((corner, _)) = corner((0.0, 0.0)) else { return false };
                self.canvas.tick(app, present, corner, time)
            }
            _ => self.writing(app, present, &input, raster),
        }
    }

    /// Keys and words, for the words written on the slide.
    fn writing(&mut self, app: &mut App, present: &mut Presentations, input: &Input<'_>, raster: Raster) -> bool {
        let Some(words) = &mut self.words else { return false };
        match *input {
            Input::Key(key, ctrl, shift, false) | Input::Again(key, ctrl, shift, false) => {
                if ctrl && ["c", "x"].contains(&key) {
                    if let Some(text) = words.picked(present) {
                        app.asked.push(Ask::Copy { text, said: "Copied".into() });
                        if key == "x" {
                            words.put(present, "");
                        }
                    }
                    return true;
                }
                if ctrl && ["y", "z"].contains(&key) {
                    // The words' own Undo, as any field's: what was typed, and nothing done before it.
                    let on = key == "y" || shift;
                    if words.typed(present, on) {
                        _ = if on { present.redo() } else { present.undo() };
                    }
                    return true;
                }
                words.key(present, key, (ctrl, shift), raster)
            }
            Input::Typed(said) => {
                words.put(present, said);
                true
            }
            Input::Query(said) => {
                words.made(present, said);
                true
            }
            _ => false,
        }
    }

    /// The span of the words picked, for a mark that is put on them.
    fn span(&self) -> (i32, i32) {
        let of = |unit: usize| i32::try_from(unit).unwrap_or(i32::MAX);
        self.words.as_ref().map(Words::span).map_or((0, 0), |(from, to)| (of(from), of(to)))
    }

    /// One of the editor's keys (`runPresent`). Whether it was.
    pub(super) fn run(&mut self, app: &mut App, action: DeskAction) -> bool {
        let at = app.held::<Presentations>().map_or(0, Presentations::slide_index);
        let start = Start::default();
        let span = self.span();
        let edit = |app: &mut App, change: &dyn Fn(&mut Presentations)| {
            menus::with(app, |present| {
                change(present);
                None
            });
        };
        let nudge = |app: &mut App, dx: f32, dy: f32| edit(app, &|present| actions::nudge(present, dx, dy));
        match action {
            DeskAction::PresentStart => super::present(app, start),
            DeskAction::PresentFromHere => super::present(app, Start { at, ..start }),
            DeskAction::SlideNew => menus::with(app, |p| actions::add_slide(p, slide_layouts::TITLE_BODY)),
            DeskAction::PresentDuplicate => edit(app, &actions::duplicate),
            DeskAction::PresentCopy => _ = menus::copy(app),
            DeskAction::PresentCut => menus::cut(app),
            DeskAction::PresentPaste => menus::paste(app),
            DeskAction::PresentSelectAll => edit(app, &actions::select_all),
            DeskAction::PresentGroup => edit(app, &|p| actions::group(p, true)),
            DeskAction::PresentUngroup => edit(app, &|p| actions::group(p, false)),
            DeskAction::BringForward => edit(app, &|p| actions::reorder(p, present_edits::FORWARD)),
            DeskAction::SendBackward => edit(app, &|p| actions::reorder(p, present_edits::BACKWARD)),
            DeskAction::BringToFront => edit(app, &|p| actions::reorder(p, present_edits::FRONT)),
            DeskAction::SendToBack => edit(app, &|p| actions::reorder(p, present_edits::BACK)),
            DeskAction::Undo => edit(app, &|p| _ = p.undo()),
            DeskAction::Redo => edit(app, &|p| _ = p.redo()),
            DeskAction::RemoveSelected => menus::with(app, actions::delete),
            DeskAction::NudgeLeft => nudge(app, -2.0, 0.0),
            DeskAction::NudgeRight => nudge(app, 2.0, 0.0),
            DeskAction::NudgeUp => nudge(app, 0.0, -2.0),
            DeskAction::NudgeDown => nudge(app, 0.0, 2.0),
            DeskAction::NudgeLeftFar => nudge(app, -20.0, 0.0),
            DeskAction::NudgeRightFar => nudge(app, 20.0, 0.0),
            DeskAction::NudgeUpFar => nudge(app, 0.0, -20.0),
            DeskAction::NudgeDownFar => nudge(app, 0.0, 20.0),
            DeskAction::TextBold => edit(app, &|p| actions::mark(p, Mark::Bold, span)),
            DeskAction::TextItalic => edit(app, &|p| actions::mark(p, Mark::Italic, span)),
            DeskAction::TextUnderline => edit(app, &|p| actions::mark(p, Mark::Underline, span)),
            DeskAction::PresentZoomIn => edit(app, &|p| p.zoom_step(true)),
            DeskAction::PresentZoomOut => edit(app, &|p| p.zoom_step(false)),
            DeskAction::PresentZoomFit => edit(app, &|p| p.zoom_by(None)),
            DeskAction::PresentRecord => recording::record(app),
            DeskAction::PresentTakes => taken::open(app),
            _ => return false,
        }
        true
    }

    /// The menu of a slide in the list.
    pub(super) fn menu(app: &mut App, name: &str, at: (f32, f32)) -> bool {
        let Some(id) = name.strip_prefix(sorter::ROW) else { return false };
        let menu = app.with(|present: &mut Presentations, _| {
            present.sorter_focused = true;
            menus::slide(present, id, at)
        });
        app.menu = menu;
        app.menu.is_some()
    }
}

/// Something of the panel's pressed.
fn prop(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    if !name.starts_with(form::PROP) {
        return false;
    }
    let of = |present: &Presentations| Some((props::now(app, present), themes::of_presentation(present.open()?)));
    let Some((form, theme)) = app.held::<Presentations>().and_then(of) else { return false };
    form.chose(app, drawn, (name, &theme))
}

/// Something pressed that shows its own name. Whether it was the editor's.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    match name {
        FIRST => menus::with(app, |p| actions::add_slide(p, slide_layouts::TITLE_BODY)),
        NOTED => menus::with(app, |present| {
            let bare = present.open()?.slides.iter().find(|s| !s.hidden && kotlin::is_blank(&s.notes));
            if let Some(id) = bare.map(|slide| slide.id.clone()) {
                present.turn_to(Some(&id));
                present.selection.clear();
            }
            None
        }),
        REHEARSED => super::present(app, Start { rehearse: true, ..Start::default() }),
        _ => {
            return prop(app, drawn, name)
                || props::chose(app, name)
                || bar::chose(app, drawn, name)
                || sorter::chose(app, name)
                || app.with(|present: &mut Presentations, _| canvas::chose(present, name));
        }
    }
    true
}

/// What Esc and Back put away here, the newest first: something selected, the camera, or slides picked. Whether there is any.
pub(super) fn selected(present: &Presentations) -> bool {
    !present.selection.is_empty() || present.camera_picked || !present.picked.is_empty()
}

/// Puts the newest of them away.
pub(super) fn unselect(present: &mut Presentations) {
    if !present.selection.is_empty() {
        present.selection.clear();
    } else if present.camera_picked {
        present.camera_picked = false;
    } else {
        present.picked.clear();
    }
}
