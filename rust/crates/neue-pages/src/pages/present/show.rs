//! A presentation shown (`PresentStage.kt`, `PresentOutput.kt`, `PresentOverlay`): the slides over the whole window, or in one of
//! their own with the presenter's view here ([`console`]); its hands and its keys. What it is at is
//! [`Playing`]'s.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::present_input::{self, PresentAction, PresentPress, PresentTarget};
use neue_core::kotlin;
use neue_core::present::edit::transform;
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::Slide;
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;

use super::{Start, console, recording};
use crate::desk::{Button, Input};
use crate::fingers::FingerPhase;
use crate::present::holder::Presentations;
use crate::present::paint;
use crate::present::service;
use crate::present::show::{Blank, IDLE_MS, Playing};
use crate::present::stand::{self, Cards, Place};
use crate::present::takes;
use crate::shell::{App, Beside, Pointer, Row};

/// The notes over the slide, which scroll.
const NOTES: &str = "scroll:present:show:notes";
/// A press this long is a hold, and one that went this far is a drag, in pixels (`PresentStage.kt`'s own).
const HELD_MS: i64 = 450;
const STRAYS: f32 = 24.0;
/// Between two frames of what moves, at the soonest.
const FRAME_MS: i64 = 8;

/// The show, while there is one.
pub(super) fn playing(app: &App) -> Option<&Playing> {
    app.held::<Presentations>()?.playing.as_ref()
}

/// Shows the presentation open, over the whole screen unless its slides have a window of their own.
pub(super) fn start(app: &mut App, start: Start) {
    let (time, full) = (app.time, app.immersive());
    let elsewhere = app.with(|present: &mut Presentations, _| {
        present.writing = None;
        if !present.play(start.at, time) {
            return true;
        }
        if let Some(playing) = &mut present.playing {
            (playing.rehearse, playing.recorder, playing.was_full) = (start.rehearse, start.recorder, full);
        }
        present.in_slides_window()
    });
    if let Some(playing) = playing(app) {
        service::wants_art(app, &playing.of);
    }
    if !elsewhere {
        app.builder.immersive = true;
    }
    recording::begins(app);
}

/// The show over, and the window as it was.
pub(super) fn stop(app: &mut App) {
    let time = app.time;
    let was = playing(app).map(|playing| playing.was_full);
    // A take is kept while what it shows still stands.
    if let Some(of) = playing(app).map(|playing| playing.of.id.clone()) {
        recording::ends(app, &of);
    }
    app.with(|present: &mut Presentations, _| present.stop(time));
    if was == Some(false) {
        app.builder.immersive = false;
    }
}

/// Something done to the show.
pub(super) fn on(app: &mut App, change: impl FnOnce(&mut Playing, i64)) {
    let time = app.time;
    app.with(|present: &mut Presentations, _| {
        if let Some(playing) = &mut present.playing {
            change(playing, time);
        }
    });
}

/// One of the show's keys (`runPresent`). Whether it was.
pub(super) fn run(app: &mut App, action: DeskAction) -> bool {
    match action {
        DeskAction::PresentNext => on(app, Playing::next),
        DeskAction::PresentPrevious => on(app, Playing::previous),
        DeskAction::PresentFirst => on(app, |playing, time| playing.to_end(false, time)),
        DeskAction::PresentLast => on(app, |playing, time| playing.to_end(true, time)),
        DeskAction::PresentDeck => on(app, Playing::toggle_overview),
        DeskAction::PresentBlack => on(app, |playing, _| playing.blank(Blank::Black)),
        DeskAction::PresentWhite => on(app, |playing, _| playing.blank(Blank::White)),
        DeskAction::PresentLaser => on(app, |playing, _| playing.toggle_laser()),
        DeskAction::PresentPen => on(app, |playing, _| playing.toggle_pen()),
        DeskAction::PresentClearInk => on(app, |playing, _| playing.ink.clear()),
        DeskAction::PresentNotes => on(app, |playing, _| playing.notes = !playing.notes),
        _ => return recording::run(app, action),
    }
    true
}

/// Ways to present that go to another screen or to a window of their own; a device with no windows has none.
pub(super) fn ways(app: &App, present: &Presentations) -> Vec<Row> {
    let on = |on: bool| if on { "on" } else { "off" };
    let at = present.slide_index();
    let alone = app.screens < 2;
    let hint = if alone { "Needs a second screen" } else { "Slides on the other screen, notes on this one" };
    let mut rows = vec![
        Row::new("presenter", format!("Presenter view: {}", on(present.audience)), |app: &mut App| {
            app.with(|present: &mut Presentations, _| present.audience = !present.audience);
        })
        .hint(hint)
        .unless(alone, "Connect a second screen"),
    ];
    if app.android {
        return rows;
    }
    let recorder = Row::new("recorder", "Present for OBS", move |app: &mut App| {
        start(app, Start { at, recorder: true, ..Start::default() });
    });
    rows.push(recorder.hint("From here in a separate slides window").apart(true));
    let window = format!("Slides in a window: {}", on(present.slides_window));
    let window = Row::new("window", window, |app: &mut App| {
        app.with(|present: &mut Presentations, _| present.slides_window = !present.slides_window);
    });
    rows.push(window.hint("Use a separate slides window for every show"));
    rows
}

/// The slides' own window, while a show has one; this one is the presenter's then (`consoleShown`).
pub(super) fn beside(app: &App) -> Option<Beside> {
    let present = app.held::<Presentations>()?;
    let playing = present.playing.as_ref()?;
    // The triangle is this window's own; over the other the system's arrow, until it has rested.
    let pointer = if playing.idle { Pointer::Hidden } else { Pointer::System };
    if present.in_slides_window() {
        return Some(Beside { title: "Slides", covers: false, pointer });
    }
    (present.audience && app.screens > 1).then_some(Beside { title: "Presentation", covers: true, pointer })
}

/// The slides' window closed by the person: an ordinary one ends the show, and the other screen given up brings the slides back
/// here.
pub(super) fn closed(app: &mut App) {
    match beside(app) {
        Some(beside) if beside.covers => app.with(|present: &mut Presentations, _| present.audience = false),
        Some(_) => stop(app),
        None => {}
    }
}

/// The pointer over the slides.
pub(super) fn pointer(app: &App) -> Pointer {
    match playing(app).filter(|_| beside(app).is_none()) {
        Some(playing) if playing.idle => Pointer::Hidden,
        Some(playing) if playing.laser || playing.pen => Pointer::System,
        _ => Pointer::Triangle,
    }
}

/// The slides alone, as an audience has them.
pub(super) fn stage(kit: &Kit, app: &App, size: (i32, i32)) -> Node {
    let Some(present) = app.held::<Presentations>() else { return Node::space() };
    let Some(playing) = &present.playing else { return Node::space() };
    let mut cards = Cards::new(kit, app, present, Place::Stage, &playing.of);
    cards.live = takes::live(app, &playing.of);
    stand::stage(&cards, playing, app.time, size)
}

/// What stands over the window: the presenter's view, or the slides, with the notes over them when they are asked for.
pub(super) fn over(kit: &Kit, app: &App, size: (i32, i32)) -> Vec<Node> {
    let Some(present) = app.held::<Presentations>() else { return Vec::new() };
    let Some(playing) = &present.playing else { return Vec::new() };
    if beside(app).is_some() {
        return vec![console::draw(kit, app, (present, playing), size)];
    }
    let mut over = vec![stage(kit, app, size)];
    if playing.notes {
        over.extend(notes(kit, app, playing, size));
    }
    over.extend(recording::over(kit, app, playing.idle, size));
    over
}

/// A time gone by, in minutes and seconds.
pub(super) fn clock(ms: i64) -> String {
    let seconds = ms.max(0) / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A slide's title, or what stands in for one.
pub(super) fn titled(slide: &Slide) -> &str {
    if kotlin::is_blank(&slide.title) { "Untitled" } else { &slide.title }
}

/// What is said of the slide it is on: this cue's words, and whether it is cut into cues.
pub(super) fn cue(playing: &Playing) -> (String, bool) {
    let cues = playing.show.cues(playing.cursor.slide);
    let said = cues.at(playing.cursor.step);
    if kotlin::is_blank(said) {
        ("No notes on this slide.".into(), cues.split())
    } else {
        (said.to_string(), cues.split())
    }
}

/// Whether nothing is said of it.
pub(super) fn unsaid(playing: &Playing) -> bool {
    kotlin::is_blank(playing.show.cues(playing.cursor.slide).at(playing.cursor.step))
}

/// What the notes of this slide, or of this cue, are scrolled by: each begins at its top.
pub(super) fn scroll(list: &str, playing: &Playing, split: bool) -> String {
    format!("{list}:{}:{}", playing.cursor.slide, if split { playing.cursor.step } else { 0 })
}

/// `NotesPanel`: the notes over the foot of the slide, what comes next and the time. A recording of the screen would carry them,
/// and they say so.
fn notes(kit: &Kit, app: &App, playing: &Playing, (width, height): (i32, i32)) -> Option<Node> {
    let slide = playing.slide()?;
    let px = |dp: f32| kit.px(dp);
    let wide = neue_kit::layout::kotlin_round(width as f32 * 0.9);
    let head = vec![
        kit.label(&format!("Slide {} of {}", playing.cursor.slide + 1, playing.of.slides.len()), true),
        kit.label(titled(slide), false).weighted(1.0, true),
        kit.words(&clock(app.time - playing.started), true, false),
    ];
    let (said, split) = cue(playing);
    let list = scroll(NOTES, playing, split);
    let said = kit
        .words(&said, false, unsaid(playing))
        .outside(vec![Modifier::HeightIn(0, px(220.0)), Modifier::VerticalScrolled(0, app.scrolled(&list))])
        .named(&list);
    let mut lines = vec![Node::row(px(16.0), Bias::CENTER, head).with(Modifier::FillMaxWidth), said];
    let next = playing.show.next(playing.cursor).filter(|next| next.slide != playing.cursor.slide);
    if let Some((at, next)) = next.and_then(|next| Some((next.slide, playing.slide_at(next.slide)?))) {
        let name = if kotlin::is_blank(&next.title) { format!("slide {}", at + 1) } else { next.title.clone() };
        lines.push(kit.words(&format!("Next: {name}"), false, true));
    }
    let warns = if app.android {
        "On the slide, so a screen recording shows these."
    } else {
        "On the slide, so a screen recording shows these. Recording with OBS? Ways to present\u{2026} \u{203a} Slides in a window keeps \
         notes out of it."
    };
    lines.push(kit.words(warns, false, true));
    let round = px(20.0);
    // A press on the notes is not a click on the slide under them, as a scroll of them is not.
    let panel = Node::column(px(8.0), Bias::START, lines).outside(vec![
        Modifier::Width(wide),
        Modifier::HeightIn(0, INFINITY),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Over(kit.colors.paper)),
        Modifier::Padding(round, round, round, round),
    ]);
    let foot = Modifier::Padding(0, 0, 0, px(24.0));
    let size = vec![Modifier::Width(width), Modifier::Height(height)];
    Some(Node::stack((Bias::CENTER, Bias::END), vec![panel.outside(vec![foot])]).outside(size))
}

/// The slide a link at `at` of the slide goes to.
fn linked(playing: &Playing, at: (f32, f32)) -> Option<i32> {
    let slide = playing.slide()?;
    let stage = playing.show.stage(playing.cursor.slide);
    let under = |e: &&neue_core::present::present_model::Element| {
        e.link.is_some() && transform::hit(&geometry::of(e, &stage), e.rotation, at.0, at.1, 0.0)
    };
    let to = slide.elements.iter().rev().find(under)?.link.as_deref()?;
    playing.of.slides.iter().position(|slide| slide.id == to).and_then(|at| i32::try_from(at).ok())
}

/// The hands on the slides.
#[derive(Default)]
pub(super) struct Hands {
    /// Where a press came down, in pixels, and when; none once it has turned into something else.
    down: Option<((f32, f32), i64)>,
    secondary: bool,
    drawing: bool,
    /// The finger that is heard, while one is down.
    finger: Option<i32>,
}

/// What a hand did.
enum Did {
    Moved,
    Down(bool),
    Up,
}

impl Hands {
    /// A pointer or a finger on slides `size` pixels large. Whether anything drawn changed.
    pub(super) fn input(&mut self, app: &mut App, input: Input<'_>, size: (i32, i32)) -> bool {
        let (did, at, touch) = match input {
            Input::Moved(x, y) => (Did::Moved, (x, y), false),
            Input::Pressed(x, y, button, _) => (Did::Down(button == Button::Secondary), (x, y), false),
            Input::Released(x, y, _) => (Did::Up, (x, y), false),
            Input::Left => {
                let was = playing(app).is_some_and(|playing| playing.laser && playing.laser_at.is_some());
                on(app, |playing, _| playing.laser_at = None);
                return was;
            }
            Input::Finger(finger) => {
                if *self.finger.get_or_insert(finger.id) != finger.id {
                    return false;
                }
                let did = match finger.phase {
                    FingerPhase::Down => Did::Down(false),
                    FingerPhase::Moved => Did::Moved,
                    FingerPhase::Up => Did::Up,
                    FingerPhase::Cancelled => {
                        *self = Hands::default();
                        on(app, |playing, _| playing.laser = false);
                        return true;
                    }
                };
                if matches!(did, Did::Up) {
                    self.finger = None;
                }
                (did, (finger.x, finger.y), true)
            }
            _ => return false,
        };
        let (w, h) = (size.0 as f32, size.1 as f32);
        let (s, corner) = paint::show::scale(w, h);
        let place = ((at.0 - corner.0) / s, (at.1 - corner.1) / s);
        match did {
            Did::Moved => self.moved(app, at, place),
            Did::Down(secondary) => {
                let time = app.time;
                (self.down, self.secondary) = (Some((at, time)), secondary);
                self.drawing = playing(app).is_some_and(|playing| playing.pen);
                let drawing = self.drawing;
                on(app, |playing, time| {
                    (playing.pointed, playing.idle) = (time, false);
                    if drawing {
                        playing.draw(place, true);
                    }
                });
                drawing
            }
            Did::Up => self.up(app, (at, place), (touch, at.0 < w / 2.0)),
        }
    }

    fn moved(&mut self, app: &mut App, at: (f32, f32), place: (f32, f32)) -> bool {
        let (drawing, down) = (self.drawing, self.down);
        let mut changed = false;
        on(app, |playing, time| {
            (playing.pointed, playing.idle) = (time, false);
            if drawing {
                playing.draw(place, false);
            }
            // Held, and still where it came down: it points.
            let points = |(from, since): ((f32, f32), i64)| time - since > HELD_MS && near(at, from);
            playing.laser |= !playing.pen && down.is_some_and(points);
            if playing.laser {
                playing.laser_at = Some(place);
            }
            changed = drawing || playing.laser;
        });
        changed
    }

    /// The press comes up `at` a place of the window and `place` of the slide.
    fn up(&mut self, app: &mut App, (at, place): ((f32, f32), (f32, f32)), (touch, left_half): (bool, bool)) -> bool {
        let Some((from, since)) = self.down.take() else { return false };
        if std::mem::take(&mut self.drawing) {
            return true;
        }
        let secondary = self.secondary;
        on(app, |playing, time| {
            if !near(at, from) || time - since >= HELD_MS {
                playing.laser &= !touch;
                return;
            }
            if playing.overview {
                let to = playing.talks_of(place);
                playing.toggle_overview(time);
                if let Some(to) = to {
                    playing.go_to(to, time);
                }
                return;
            }
            if let Some(to) = linked(playing, place).filter(|_| !secondary) {
                playing.go_to(to, time);
                return;
            }
            let press =
                PresentPress { secondary, finger: touch, left_half, ..PresentPress::new(PresentTarget::Presenting) };
            if present_input::classify(press) == Some(PresentAction::Previous) {
                playing.previous(time);
            } else {
                playing.next(time);
            }
        });
        true
    }
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) < STRAYS
}

/// The show's own time.
#[derive(Default)]
pub(super) struct Ticks {
    last: i64,
    /// The camera's picture as it was last drawn.
    picture: u64,
}

impl Ticks {
    /// When it is next looked at: the next frame while something moves, a second of the clocks that stand somewhere, and the pointer
    /// that is to hide. None at rest.
    pub(super) fn wakes(&self, app: &App) -> Option<i64> {
        let playing = playing(app)?;
        let now = app.time.max(self.last);
        let frame = playing.moving(self.last).then_some(self.last + FRAME_MS);
        let second = |from: i64| from + ((now - from) / 1_000 + 1) * 1_000;
        let console = beside(app).is_some();
        let clock = (console || playing.notes).then(|| second(playing.started));
        let slide = console.then(|| second(playing.slide_started));
        let points = playing.idle || playing.laser || playing.pen;
        let hides = (!points).then_some(playing.pointed + IDLE_MS + 1);
        [frame, clock, slide, hides, takes::wakes(app)].into_iter().flatten().min()
    }

    /// Time went by. Whether this window is to be drawn again; the slides' own is told by itself.
    pub(super) fn tick(&mut self, app: &mut App) -> bool {
        let (last, now) = (self.last, app.time);
        self.last = now;
        // The camera's next picture, in its zone.
        let picture = std::mem::replace(&mut self.picture, takes::picture(app));
        let filmed = picture != self.picture;
        let Some(playing) = playing(app) else { return false };
        // What moved at the last look is drawn once more, as it came to rest.
        let moves = playing.moving(last) || playing.moving(now);
        let passed = |from: i64| (last - from).max(0) / 1_000 != (now - from) / 1_000;
        let clocks = (passed(playing.started), passed(playing.slide_started));
        let notes = playing.notes;
        let hides = !playing.idle && !playing.laser && !playing.pen && now - playing.pointed > IDLE_MS;
        if hides {
            on(app, |playing, _| playing.idle = true);
        }
        if beside(app).is_some() {
            app.beside_changed |= moves || filmed;
            return clocks.0 || clocks.1 || filmed;
        }
        moves || filmed || notes && clocks.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_with_no_title_is_untitled() {
        let slide = |title: &str| Slide { title: title.into(), ..Slide::new("s") };
        assert_eq!(
            (titled(&slide("Openers")), titled(&slide("")), titled(&slide("  "))),
            ("Openers", "Untitled", "Untitled")
        );
    }
}
