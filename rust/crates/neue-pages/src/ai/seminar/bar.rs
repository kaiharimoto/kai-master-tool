//! The bar of the seminar being recorded, or written out (`SeminarBar`), over every page, and what its presses do. The seminars
//! themselves are [`crate::seminars`].

use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::start;
use crate::seminars::{Listening, Seminars, clock};
use crate::shell::{App, keys};

/// What each of its presses begins with.
const BAR: &str = "seminar:";
const PAUSE: &str = "seminar:pause";
const MARK: &str = "seminar:mark";
const STOP: &str = "seminar:stop";
const STOP_WRITING: &str = "seminar:stop-writing";

/// Whether one is being recorded.
pub fn recording(app: &App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.held::<Seminars>().is_some_and(Seminars::recording)
}

/// The action's: the one being recorded stopped and kept, else what a seminar is is told, and it may be begun.
pub fn toggle(app: &mut App) {
    if recording(app) { app.with(|s: &mut Seminars, app| s.stop(app)) } else { start::open(app) }
}

/// When it is next drawn: as its clock's next second comes, while it goes on.
pub fn wakes(app: &App) -> Option<i64> {
    let own = app.held::<Seminars>().filter(|own| own.recording() && !own.paused())?;
    Some(app.time + 1_000 - own.elapsed().rem_euclid(1_000))
}

/// `0:20 of 12:01`.
pub(super) fn so_far(writing: &Listening) -> String {
    format!("{} of {}", clock(writing.done), clock(writing.total))
}

/// `name` pressed, where it is the bar's. Whether it was.
pub(crate) fn chose(app: &mut App, name: &str) -> bool {
    if !name.starts_with(BAR) {
        return false;
    }
    app.with(|own: &mut Seminars, app| match name {
        PAUSE if own.paused() => own.resume(),
        PAUSE => own.pause(app),
        MARK => own.mark(app),
        STOP => own.stop(app),
        STOP_WRITING => own.stop_transcribing(),
        _ => {}
    });
    true
}

/// `SeminarBar`, at the window's foot on every page: whether it records and since when, and the ways to pause it, to mark a
/// moment and to stop; or how far one is written out.
pub(crate) fn draw(kit: &Kit, app: &App) -> Option<Node> {
    let own = app.held::<Seminars>()?;
    let grid = tokens().grid;
    let plain = ActionStyle::default();
    let act = |words: &str, press: Press| kit.action(words, plain).pressing(press);
    let row = if own.recording() {
        let paused = own.paused();
        let voice = if own.trouble.is_some() {
            kit.words("Without your voice", true, false)
        } else if own.hears_nothing() {
            kit.words("The microphone hears nothing", true, false)
        } else {
            kit.label("Seminar", true)
        };
        let (again, tip) = if paused {
            ("Carry on", "Carry on recording")
        } else {
            ("Pause", "Pause: nothing is recorded until you carry on")
        };
        let off = ActionStyle { disabled: paused, ..plain };
        let marks = Press::new(MARK).tip("Mark this moment: it matters", keys(DeskAction::SeminarMark).as_deref());
        let marks = marks.unless(paused, Some("Paused: nothing is recorded until you carry on"));
        let stops = Press::new(STOP).tip("Stop and keep the seminar", keys(DeskAction::SeminarRecord).as_deref());
        vec![
            kit.words(if paused { "Paused" } else { "Recording" }, !paused, paused),
            kit.words(&clock(own.elapsed()), false, false),
            voice,
            act(again, Press::new(PAUSE).tip(tip, None)),
            kit.action("Mark", off).pressing(marks),
            act("Stop", stops),
        ]
    } else {
        let writing = own.listening()?;
        let tip = "Stop: what is written out is kept, and it goes on from there next time";
        vec![
            kit.working("Writing the seminar out", Some(&so_far(writing))),
            act("Stop", Press::new(STOP_WRITING).tip(tip, None)),
        ]
    };
    let (side, above) = (kit.px(grid.gutter as f32), kit.px(grid.unit as f32));
    let bar = Node::row(kit.px(10.0), Bias::CENTER, row).outside(vec![
        app.builder.zen.quiet(),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Over(kit.colors.paper)),
        Modifier::Padding(side, above, side, above),
    ]);
    Some(Node::stack((Bias::CENTER, Bias::END), vec![bar]).with(Modifier::FillMaxSize).with(Modifier::Padding(
        0,
        0,
        0,
        kit.px(24.0),
    )))
}
