//! A take recorded over a show (`RecordViews.kt`): the bar and the count-in, the presenter's alone, which the slides' own window
//! never draws and the video never holds.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::present_input::{self, PresentAction, PresentPress, PresentTarget};
use neue_core::present::record::take_paths;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::{Start, show};
use crate::present::holder::Presentations;
use crate::present::takes::{self, Phase, Recording, Takes};
use crate::shell::App;

const BAR: &str = "present:take:";
const LIGHT: &str = "present:take:light";
const NOT_NOW: &str = "present:take:off";
const RECORD: &str = "present:take:record";
const MARK: &str = "present:take:mark";
const STOP: &str = "present:take:stop";
const MUTE: &str = "present:take:mute";

/// Who wants the camera while a show stands (`TakesHost`).
const SHOW: &str = "show";

/// What the light says of a take that records.
fn light(own: &Recording, camera_stopped: Option<String>) -> String {
    let sound_stopped = own.sound_stopped();
    match (own.phase, sound_stopped, camera_stopped) {
        (Phase::Paused, ..) => "Paused".into(),
        (_, Some(_), Some(_)) => "Recording the slides: the camera and the sound stopped".into(),
        (_, Some(why), None) => format!("Recording without sound \u{b7} {why}"),
        _ if own.silenced() => "Recording without sound \u{b7} the microphone is off or taken".into(),
        (_, None, Some(why)) => format!("Recording without the camera \u{b7} {why}"),
        _ if own.muted() == Some(true) => "Recording, muted".into(),
        _ if !own.pictures && !own.sound => "Recording the slides".into(),
        _ if !own.sound => "Recording, no sound".into(),
        _ => "Recording".into(),
    }
}

/// `RecordBar`: Record while nothing records, the count-in, and then the light, the take's time, Pause or Carry on, Mark and Stop.
/// Away while the pointer rests (`idle`), unless a take is under way.
pub(super) fn bar(kit: &Kit, app: &App, idle: bool) -> Option<Node> {
    let takes = app.held::<Takes>().filter(|takes| takes.can())?;
    let word = |name: &str, words: &str, tip: Option<&str>| {
        let press = Press::new(name);
        let press = tip.map_or(press.clone(), |tip| press.caption(tip));
        kit.action(words, ActionStyle::default()).pressing(press)
    };
    let parts = match &takes.recording {
        None if idle => return None,
        None => {
            let does = app.builder.form.press();
            let tip = format!("Record a take from here: your camera, your voice and every {does}");
            let press = Press::new(RECORD).caption(&tip);
            vec![kit.action("Record", ActionStyle { primary: true, ..ActionStyle::default() }).pressing(press)]
        }
        Some(own) => {
            if let Some(left) = own.count(app.time) {
                let round = Modifier::Padding(kit.px(8.0), 0, kit.px(8.0), 0);
                let says = kit.label(&format!("Recording in {left}"), false).outside(vec![round]);
                vec![says, word(NOT_NOW, "Not now", None)]
            } else {
                let paused = own.phase == Phase::Paused;
                let camera = takes.camera.as_ref().filter(|_| own.pictures).and_then(|camera| camera.error());
                let says = kit.words(&light(own, camera), !paused, paused);
                let says = Node::stack((Bias::START, Bias::CENTER), vec![says]).outside(vec![
                    Modifier::HeightIn(kit.line(), neue_kit::layout::INFINITY),
                    Modifier::Press(Press::new(LIGHT).caption(if paused { "Carry on" } else { "Pause" }).with_menu()),
                    Modifier::Padding(kit.px(8.0), 0, kit.px(8.0), 0),
                ]);
                let (words, tip) = if paused {
                    ("Carry on", "Carry on recording")
                } else {
                    ("Pause", "Pause: the take stops until you carry on")
                };
                let mute = own.muted().map(|muted| {
                    let (words, tip) = if muted {
                        ("Unmute", "Your voice is recorded again")
                    } else {
                        ("Mute", "The take goes on without your voice")
                    };
                    word(MUTE, words, Some(tip))
                });
                let mut parts = vec![
                    says,
                    kit.words(&take_paths::length(takes::length(app)), false, false),
                    word(RECORD, words, Some(tip)),
                ];
                parts.extend(mute);
                parts.push(word(MARK, "Mark", Some("A chapter here, for the video's description")));
                parts.push(word(STOP, "Stop", Some("Stop and keep the take; the show goes on")));
                parts
            }
        }
    };
    let (wide, high) = (kit.px(8.0), kit.px(4.0));
    // More than an upright phone is wide: what does not fit stands on a line below.
    Some(Node::flow(kit.px(4.0), Along::Start, 0, parts).outside(vec![
        // A press beside its words is not a click on the slide under it.
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Over(kit.colors.paper)),
        Modifier::Padding(wide, high, wide, high),
    ]))
}

/// `CountIn`: 3, 2, 1, over the slide.
pub(super) fn count_in(kit: &Kit, app: &App) -> Option<Node> {
    let own = app.held::<Takes>()?.recording.as_ref()?;
    let left = own.count(app.time).filter(|left| *left > 0)?;
    let name = if own.name == "Take" { String::new() } else { format!("{} ", own.name) };
    let lines = vec![kit.title(&left.to_string(), false), kit.words(&format!("Recording {name}begins"), false, false)];
    let (wide, high) = (kit.px(40.0), kit.px(24.0));
    Some(
        Node::column(kit.px(6.0), Bias::CENTER, lines)
            .outside(vec![Modifier::Ground(Ground::Over(kit.colors.paper)), Modifier::Padding(wide, high, wide, high)]),
    )
}

/// Both over the slides of a window `size` pixels large: the bar in its corner and the count in its middle.
pub(super) fn over(kit: &Kit, app: &App, idle: bool, (width, height): (i32, i32)) -> Vec<Node> {
    let whole = || vec![Modifier::Width(width), Modifier::Height(height)];
    let corner = kit.px(16.0);
    let bar = bar(kit, app, idle).map(|bar| {
        let bar = bar.outside(vec![Modifier::Padding(corner, corner, corner, 0)]);
        Node::stack((Bias::START, Bias::START), vec![bar]).outside(whole())
    });
    let count = count_in(kit, app).map(|count| Node::stack((Bias::CENTER, Bias::CENTER), vec![count]).outside(whole()));
    bar.into_iter().chain(count).collect()
}

/// Record, from anywhere in Present: presenting from this slide first when nothing plays.
pub(super) fn record(app: &mut App) {
    if show::playing(app).is_none() {
        if !app.with(|takes: &mut Takes, _| takes.can()) {
            app.note("Recording is not on this device");
            return;
        }
        let at = app.held::<Presentations>().map_or(0, Presentations::slide_index);
        super::present(app, Start { at, ..Start::default() });
    }
    takes::record(app);
}

/// One of the bar's presses. Whether it was.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        LIGHT | RECORD => record(app),
        MARK => takes::mark(app),
        MUTE => takes::mute(app),
        NOT_NOW | STOP => takes::stop(app, false),
        _ => return name.starts_with(BAR),
    }
    true
}

/// A right-click, or a held finger, on the light: a chapter (`PresentMouse`, `PresentTouch`). Whether it was the light.
pub(super) fn menu(app: &mut App, name: &str) -> bool {
    if name != LIGHT {
        return false;
    }
    let finger = app.builder.form.touch();
    let press =
        PresentPress { finger, held: finger, secondary: !finger, ..PresentPress::new(PresentTarget::RecordLight) };
    if present_input::classify(press) == Some(PresentAction::Mark) {
        takes::mark(app);
    }
    true
}

/// One of a take's keys. Whether it was.
pub(super) fn run(app: &mut App, action: DeskAction) -> bool {
    match action {
        DeskAction::PresentRecord => record(app),
        DeskAction::PresentRecordStop => takes::stop(app, false),
        DeskAction::PresentMark => takes::mark(app),
        DeskAction::PresentMute => takes::mute(app),
        _ => return false,
    }
    true
}

/// A show begins: the person's camera stands in its zone, recording or not, when they want it to.
pub(super) fn begins(app: &mut App) {
    let on = show::playing(app).is_some_and(|playing| playing.of.webcam.enabled);
    let prefs = app.settings().record.clone();
    if on && prefs.live_camera {
        app.with(|takes: &mut Takes, app| takes.want_camera(app, SHOW, prefs.camera.as_deref()));
    }
}

/// And is over: a take is kept, and the camera let go of.
pub(super) fn ends(app: &mut App, presentation: &str) {
    takes::show_ended(app, presentation);
    if app.held::<Takes>().is_some() {
        app.with(|takes: &mut Takes, app| takes.release_camera(app, SHOW));
    }
}
