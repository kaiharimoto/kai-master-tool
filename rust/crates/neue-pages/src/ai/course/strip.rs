//! A course in the panel, under its head while there is one (`CourseStrip.kt`): what it studies and what it is doing, how its
//! exam went, and the person's few controls. The one to press stands last on its line, in medium.

use neue_core::ai::course::course::Course;
use neue_core::kotlin;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::studies::{Studies, held, read};
use super::{monitor, notes, replays};
use crate::shell::App;
use crate::study;

const BEGIN: &str = "ai:course:begin";
const DEEPER: &str = "ai:course:deeper";
const RESUME: &str = "ai:course:resume";
const NOW: &str = "ai:course:now";
const PAUSE: &str = "ai:course:pause";
const STOP: &str = "ai:course:stop";
const NOT_NOW: &str = "ai:course:notnow";
const EXAM: &str = "ai:course:exam";
const CONTROL: &str = "ai:course:control";
const END_EXAM: &str = "ai:course:endexam";
const REPLAYS: &str = "ai:course:replays";
const NOTES: &str = "ai:course:notes";
const COPY: &str = "ai:course:copy";
const WATCH: &str = "ai:course:watch";

/// Why nothing else of a course begins while its exam is sat.
const SITTING: &str = "The exam is being sat: stop it first, or let it finish.";

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// The strip; none while there is no course to say anything of.
pub(in crate::ai) fn draw(kit: &Kit, app: &App) -> Option<Node> {
    let studies = app.held::<Studies>()?;
    let now = studies.studying();
    let course = now.or_else(|| studies.examined(app.builder.deck_id.as_deref()))?;
    let studying = now.is_some();
    let mut parts =
        vec![kit.label(
            &format!("{}{}", if studying { "Studying \u{b7} " } else { "Exam \u{b7} " }, course.label()),
            false,
        )];
    let words = |said: &str| kit.words(said, false, false);
    if studying {
        let line = if kotlin::is_blank(&studies.line) { "Ready" } else { &studies.line };
        parts.push(words(&format!("{line}{}", progress(course))));
        // What a stop says is said once.
        let problem = studies.problem.as_ref().filter(|problem| **problem != studies.line);
        parts.extend(problem.map(|problem| kit.words(problem, true, false)));
    }
    let exam = &studies.exam;
    if exam.course == course.id && (exam.running || !kotlin::is_blank(&exam.line)) {
        parts.push(words(&exam.line));
    } else {
        parts.extend(studies.last(course, false).map(|run| words(&format!("Last exam: {}", run.words()))));
        parts.extend(studies.last(course, true).map(|run| words(&run.words())));
    }
    parts.extend(studies.copy_said.as_deref().map(words));
    if studying {
        parts.extend(kept(course).map(|said| kit.words(&said, false, true)));
        let waiting = course.chapters.iter().filter(|c| c.has_video && !c.watched).count();
        if waiting > 0 && !studies.can_watch {
            let said = format!(
                "{waiting} chapter video{} without captions {} to be heard. Download the speech model in {}, and {} next.",
                s(waiting),
                if waiting == 1 { "waits" } else { "wait" },
                crate::places::to(SettingsTopic::Teaching, Some("Seminar speech model"), "Voice"),
                if waiting == 1 { "it is" } else { "they are" }
            );
            parts.push(kit.words(&said, true, false));
        }
        parts.extend(study::unheard(course).iter().map(|said| kit.words(said, true, false)));
    }
    parts.push(Node::flow(kit.px(8.0), Along::Start, kit.px(6.0), controls(kit, app, studies, course, studying)));
    let (across, down) = (kit.px(16.0), kit.px(10.0));
    let strip = Node::column(kit.px(6.0), Bias::START, parts);
    Some(strip.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)]))
}

/// How far it is: its chapters, and its replays.
fn progress(course: &Course) -> String {
    let mut out = String::new();
    if !course.chapters.is_empty() {
        out.push_str(&format!(" \u{b7} {} of {} chapters", course.done(), course.chapters.len()));
    }
    if !course.replays.is_empty() {
        out.push_str(&format!(" \u{b7} {} of {} replays", course.replays_done(), course.replays.len()));
    }
    out
}

/// What of it is kept here.
fn kept(course: &Course) -> Option<String> {
    let pages = course.chapters.iter().filter(|c| c.saved).count();
    let pictures: i32 = course.chapters.iter().map(|c| c.pictures).sum();
    let replays = course.replays.iter().filter(|r| read(r.state)).count();
    let pictures = if pictures > 0 { format!(", {pictures} pictures") } else { String::new() };
    let replays = if replays > 0 { format!(", {replays} replays") } else { String::new() };
    let of = course.chapters.len();
    (pages > 0).then(|| format!("Kept on this device: {pages} of {of} pages{pictures}{replays}."))
}

fn controls(kit: &Kit, app: &App, studies: &Studies, course: &Course, studying: bool) -> Vec<Node> {
    use neue_core::ai::course::course::CourseState::{Blocked, Paused, Studying};
    let sitting = studies.exam.running;
    let more = studies.more(course);
    let ai = &app.settings().ai;
    let set_up = ai.connection().is_none().then(|| format!("Set up {} first", app.assistant()));
    let sat = sitting.then(|| SITTING.to_string());
    let plain = ActionStyle::default();
    let mut out = Vec::new();
    let mut action = |words: &str, name: &str, style: ActionStyle, why: Option<String>| {
        let press = Press::new(name).unless(why.is_some(), why.as_deref());
        out.push(kit.action(words, ActionStyle { disabled: why.is_some(), ..style }).pressing(press));
    };
    if studying && !studies.awaiting_login {
        if studies.running {
            // Waiting out the model's limit or the network, the person may try at once.
            if course.retry_at > 0 {
                action("Try now", NOW, plain, None);
            }
            action("Pause", PAUSE, plain, None);
        } else if !more && matches!(course.state, Paused | Blocked | Studying) {
            action("Go on", RESUME, plain, sat.clone().or_else(|| set_up.clone()));
        }
    }
    if sitting {
        action("Stop the exam", END_EXAM, plain, None);
    } else if held(course) > 0 {
        let why = studies.exam_refusal(app).or_else(|| set_up.clone());
        action("Take the exam", EXAM, plain, why.clone());
        action("Take it untaught", CONTROL, plain, why);
    }
    let opens = ActionStyle { opens: true, ..plain };
    if course.replays.iter().any(|r| read(r.state)) {
        action("Replays", REPLAYS, opens, None);
    }
    if notes::any(course) {
        action("Notes", NOTES, opens, None);
    }
    if course.chapters.iter().any(|c| read(c.state)) {
        action("Save a copy", COPY, plain, None);
    }
    if studies.running || sitting || !studies.monitor.written.is_empty() {
        action("Watch", WATCH, opens, None);
    }
    if !studying {
        return out;
    }
    if more {
        action("Not now", NOT_NOW, plain, None);
    } else {
        action("Stop", STOP, plain, None);
    }
    if studies.awaiting_login {
        action("Begin", BEGIN, ActionStyle { primary: true, goes: true, ..plain }, sat);
    } else if !studies.running && more {
        action("Study it in depth", DEEPER, ActionStyle { primary: true, ..plain }, sat.or(set_up));
    }
    out
}

/// A press on something of the strip's. Whether it was. Only the person's hand is ever here.
pub(in crate::ai) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        NOT_NOW => asks(app, |study, _| study.dismiss()),
        WATCH => monitor::open(app),
        REPLAYS => replays::open(app),
        NOTES => notes::open(app, on_show(app).as_ref()),
        BEGIN => asks(app, study::Studies::begin),
        DEEPER | RESUME => asks(app, study::Studies::resume),
        NOW => asks(app, study::Studies::try_now),
        PAUSE => asks(app, study::Studies::pause),
        STOP => asks(app, study::Studies::stop),
        EXAM | CONTROL => {
            if let Some(course) = on_show(app) {
                asks(app, |study, app| study.sit(app, &course, name == CONTROL));
                monitor::open(app);
            }
        }
        END_EXAM => asks(app, |study, _| study.stop_exam()),
        COPY => {
            if let Some(course) = on_show(app) {
                asks(app, |study, app| study.save_copy(app, &course));
            }
        }
        _ => return false,
    }
    true
}

/// The course the strip is of.
fn on_show(app: &App) -> Option<Course> {
    let studies = app.held::<Studies>()?;
    studies.studying().or_else(|| studies.examined(app.builder.deck_id.as_deref())).cloned()
}

/// What was pressed asked of the study, and what it says of it at once.
fn asks(app: &mut App, what: impl FnOnce(&mut study::Studies, &mut App)) {
    app.with(what);
    Studies::hear(app);
}
