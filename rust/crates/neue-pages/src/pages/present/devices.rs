//! Camera and microphone (`RecordSetupDialog`, `RecordDevices`): which of each, the camera's picture live and how loud the
//! microphone is, the count-in, the frame rate, and the camera shown while presenting. This device's own.

use std::rc::Rc;

use neue_core::present::record::{encoder_pick, take_paths};
use neue_core::present::themes;
use neue_core::stored::generated::RecordPrefs;
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};

use super::asked::{self, Asked, Asks, Foot, Kept};
use super::form::{ASKED, Choice, Form, Hold, Sheet, Voice};
use crate::present::holder::Presentations;
use crate::present::paint::looks;
use crate::present::takes::{self, Devices, Takes};
use crate::shell::{After, App, Drawn};

const CANNOT: &str = "Recording is not on this device";
const STILL: &str = "A take still records the slides and your voice.";
const MAC: &str = "The first time, macOS asks whether Neue Master Tool may use the camera and the microphone. Said no? System \
                   Settings \u{203a} Privacy & Security \u{203a} Camera, and Microphone.";
const ANDROID: &str = "The first time, Android asks whether Neue Master Tool may use the camera, and the microphone as a take \
                       begins. Said no? Settings \u{203a} Apps \u{203a} Neue Master Tool \u{203a} Permissions.";
const FRAMES: &str = "Of the video. 30 is what most deck profiles need and renders twice as fast; 60 makes the cards glide \
                      smoother.";

/// The dialog. The devices are open for as long as it stands, however it is closed.
pub(super) struct Setup {
    _devices: Rc<()>,
}

/// Opens it, once.
pub(super) fn open(app: &mut App) {
    if !app.dialog_is::<Asked<Setup>>() {
        let devices = takes::choose_devices(app);
        asked::open(app, Setup { _devices: devices });
    }
}

fn put(app: &mut App, change: impl FnOnce(&mut RecordPrefs)) {
    app.update_settings(|settings| change(&mut settings.record));
}

fn quiet(words: impl Into<String>) -> Hold {
    Hold::Say(words.into(), Voice::Quiet)
}

/// The names there are, the one that is used chosen: the one of the settings while it is there, else the first.
fn named(names: &[String], own: Option<&String>, put: fn(&mut RecordPrefs, String)) -> Vec<Choice> {
    let chosen = own.filter(|own| names.contains(own)).or(names.first());
    let each = names.iter().map(|name| {
        let of = name.clone();
        let deed = Rc::new(move |app: &mut App| self::put(app, |record| put(record, of.clone())));
        Choice { label: name.clone(), chosen: Some(name) == chosen, deed }
    });
    each.collect()
}

fn numbers(options: &[i32], own: i32, say: fn(i32) -> String, put: fn(&mut RecordPrefs, i32)) -> Vec<Choice> {
    let each = options.iter().map(|n| {
        let n = *n;
        let deed = Rc::new(move |app: &mut App| self::put(app, |record| put(record, n)));
        Choice { label: say(n), chosen: n == own, deed }
    });
    each.collect()
}

/// The camera as it sees now, sixteen by nine; while it opens, or does not, its room says so.
fn seen(kit: &Kit, app: &App, width: i32) -> Node {
    let high = neue_kit::layout::kotlin_round(width as f32 * 9.0 / 16.0);
    let size = [Modifier::Width(width), Modifier::Height(high)];
    let Some(takes) = app.held::<Takes>() else { return Node::space() };
    let mirror = app.held::<Presentations>().and_then(|p| p.open()).is_none_or(|p| p.webcam.mirror);
    let stopped = takes.camera.as_ref().and_then(|camera| camera.error());
    let (words, over) = match (&takes.camera, stopped) {
        (Some(_), Some(why)) => (Some(kit.words(&why, false, false)), true),
        (Some(_), None) => (None, false),
        (None, _) => {
            let why = takes.camera_problem.as_deref().unwrap_or("Opening the camera\u{2026}");
            (Some(kit.words(why, false, true)), false)
        }
    };
    let round = kit.px(if over { 8.0 } else { 16.0 });
    let words = words.map(|words| {
        let ground = over.then(|| Modifier::Ground(Ground::Over(kit.colors.paper)));
        words.outside(ground.into_iter().chain([Modifier::Padding(round, round, round, round)]).collect())
    });
    let film = takes.newest().map(|picture| Modifier::Draw(looks::film(picture, mirror)));
    Node::stack((Bias::CENTER, Bias::CENTER), words.into_iter().collect())
        .outside(size.into_iter().chain(film).collect())
}

/// How loud the microphone is, a figure that follows the voice.
fn heard(kit: &Kit, app: &App, _: i32) -> Node {
    let own = app.held::<Takes>().and_then(|takes| takes.devices.as_ref());
    if let Some(why) = own.and_then(|own| own.ear_problem.as_deref()) {
        return kit.words(why, false, true);
    }
    let (figure, words) = match own.and_then(Devices::level) {
        None => ("Opening".to_string(), "Opening the microphone"),
        Some(level) => (format!("{level} %"), "Speak: the figure follows your voice"),
    };
    let figure = kit.label(&figure, false).outside(vec![Modifier::WidthIn(kit.px(48.0), INFINITY)]);
    Node::row(kit.px(8.0), Bias::CENTER, vec![figure, kit.words(words, false, true)])
}

fn cameras(form: &mut Form, own: &Devices, (app, preview): (&App, bool)) -> Vec<Hold> {
    let names = match &own.cameras {
        None => return vec![quiet("Looking for cameras\u{2026}")],
        Some(Err(why)) => return vec![quiet(format!("{why}. {STILL}"))],
        Some(Ok(names)) if names.is_empty() => return vec![quiet(format!("No camera was found. {STILL}"))],
        Some(Ok(names)) => names,
    };
    let record = &app.settings().record;
    let options = named(names, record.camera.as_ref(), |record, name| record.camera = Some(name));
    let mut holds = vec![form.menu("Camera", options)];
    if !preview {
        return holds;
    }
    holds.push(Hold::Drawn(Rc::new(seen)));
    if app.android {
        holds.push(quiet(ANDROID));
    } else if encoder_pick::os_of(std::env::consts::OS) == encoder_pick::MAC {
        holds.push(quiet(MAC));
    }
    holds
}

fn microphones(form: &mut Form, own: &Devices, (app, preview): (&App, bool)) -> Vec<Hold> {
    let record = &app.settings().record;
    let mut holds = vec![form.toggle("Microphone", !record.muted, |app, on| put(app, |record| record.muted = !on))];
    if record.muted {
        holds.push(quiet("No sound: a take records the slides and your camera."));
        return holds;
    }
    match own.microphones.as_deref() {
        None => holds.push(quiet("Looking for microphones\u{2026}")),
        Some([]) => holds.push(quiet("No microphone was found: takes record without sound.")),
        Some(names) => {
            let options = named(names, record.microphone.as_ref(), |record, name| record.microphone = Some(name));
            holds.push(form.menu("Microphone", options));
            if preview {
                holds.push(Hold::Drawn(Rc::new(heard)));
            }
        }
    }
    holds
}

/// `RecordDevices`: every choice there is; `preview` opens the camera and the microphone to be seen and heard.
fn devices(app: &App, preview: bool) -> Form {
    let mut form = Form::default();
    let takes = app.held::<Takes>().filter(|takes| takes.can());
    let Some(own) = takes.and_then(|takes| takes.devices.as_ref()) else {
        form.alone(vec![quiet(CANNOT)]);
        return form;
    };
    let holds = cameras(&mut form, own, (app, preview));
    form.part("Camera", None, holds);
    let holds = microphones(&mut form, own, (app, preview));
    form.part("Microphone", None, holds);
    let record = &app.settings().record;
    let say = |n: i32| if n == 0 { "None".to_string() } else { format!("{n} seconds") };
    let options = numbers(&[0, 3, 5], take_paths::count_in(record), say, |record, n| record.countdown = n);
    let holds = vec![form.one(options), quiet("Before a take begins.")];
    form.part("Count-in", None, holds);
    let options = numbers(&[30, 60], take_paths::render_fps(record), |n| n.to_string(), |record, n| record.fps = n);
    let holds = vec![form.one(options), quiet(FRAMES)];
    form.part("Frames a second", None, holds);
    let name = "Your camera while presenting";
    let live = form.toggle(name, record.live_camera, |app, on| put(app, |record| record.live_camera = on));
    form.part(name, None, vec![live, quiet("Shown in its zone, recording or not.")]);
    form
}

/// The first setup's camera step: the same choices with nothing opened, and what was chosen kept as the person's.
pub struct Step {
    _devices: Rc<()>,
}

impl Step {
    /// The devices looked for, for as long as the step stands.
    pub fn new(app: &mut App) -> Self {
        Step { _devices: takes::name_devices(app) }
    }

    /// Its choices, `width` pixels wide.
    pub fn draw(kit: &Kit, app: &App, width: i32) -> Node {
        let theme = themes::of(themes::NEUE);
        Sheet { kit, app, theme: &theme, writing: None, width, asked: Some(0) }.draw(&devices(app, false))
    }

    /// One of them pressed. Whether it was.
    pub fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
        name.starts_with(ASKED) && devices(app, false).chose(app, drawn, (name, &themes::of(themes::NEUE)))
    }

    /// `These are the ones`.
    pub fn keeps(app: &mut App) {
        put(app, |record| record.chosen = true);
    }
}

/// Whether a take can be recorded on this device (`Capture.canRecord`).
pub fn can(app: &App) -> bool {
    app.held::<Takes>().is_some_and(Takes::can)
}

impl Asks for Setup {
    /// It stands over the takes.
    const LAYER: usize = 1;

    fn title(&self) -> String {
        "Camera and microphone".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "For recording takes of a presentation. Your camera stands in each slide's camera zone, cropped to its \
                     shape.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn form(&self, _: &Kept<Self>, app: &App) -> Form {
        devices(app, true)
    }

    fn foot(&self, _: &App) -> Vec<Foot<Self>> {
        let done = |_: &Kept<Self>, app: &mut App| {
            put(app, |record| record.chosen = true);
            After::Closes
        };
        vec![Foot::new("Done", Some(done)).first(None)]
    }
}
