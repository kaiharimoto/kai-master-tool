//! The assistant's face beside the app: which it wears, as what Ai is doing says (`AiState.face`, `AiFaceClock`); how it
//! answers a hand (`avatarHand`); and each place it stands alive, the bar, the duel's log, the box and an empty
//! conversation (`AiBadge`, `FaceStrip`, `Greeting`). One mood for them all, so they always wear the same face.
//!
//! Kotlin reads the mood eight times a second. Here it is read as anything comes in, and a tick is asked for when it is to
//! change by itself, when a face's own next step is due, and once as the app comes to rest, to fall asleep. A face that is not
//! laid out asks for nothing.

use std::cell::RefCell;

use neue_core::ai::avatar::ai_mood::{self, AiSignals, MoodTracker};
use neue_core::ai::avatar::avatar_play::{AvatarPlay, DWELL, HOLD, HOLD_LONGER, Reaction};
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy::{CHESSY_NAME, SlashCommand};
use neue_core::kotlin;
use neue_kit::kit::Kit;
use neue_kit::layout::{Node, Rect};
use neue_kit::press::Press;

use super::hearing::Hearing;
use super::panel;
use super::state::{AiState, Passed};
use crate::ai_face;
use crate::assistant::{self, Assistant};
use crate::chessy::crew::Crew;
use crate::chessy::glitch::Name;
use crate::chessy::pictures::Pictures;
use crate::chessy::stage::{self, Waves};
use crate::desk::{Button, Input, Outcome};
use crate::fingers::{FingerPhase, LONG_PRESS_MS};
use crate::pages::world;
use crate::shell::{App, Drawn, Held, IDLE_AFTER_MS};
use crate::tools::{Host, Talk, Worked};

/// The face at the box, pressed: a hand on it.
pub(super) const FACE: &str = "ai:face";
/// The face on the World's desktop, pressed.
pub(crate) const IN_THE_WORLD: &str = "world:avatar";
/// What the places of all of them are found by.
const SPOTS: &str = "spot:face.";
/// How long after one tap another makes two of them (Compose's `doubleTapTimeoutMillis`).
const TWICE_MS: i64 = 300;
/// How long a mouse is held for a long press (a desktop's `longPressTimeoutMillis`).
const LONG_MS: i64 = 500;

/// The least time between two of the faces' steps: each paints the whole window, however fast its screen is.
const BEAT_MS: i64 = 16;

/// Where a face stands alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum At {
    /// The window's bar.
    Bar,
    /// The head of the duel's log, whose bar has no room for it.
    Log,
    /// The edge of the message box.
    Strip,
    /// A conversation with nothing in it.
    Greeting,
    /// The World's desktop, where Ai is at work, or its cell on the taskbar while it is kept at home.
    World,
}

impl At {
    const ALL: [At; 5] = [At::Bar, At::Log, At::Strip, At::Greeting, At::World];

    /// What it is found by once it is laid out.
    fn name(self) -> &'static str {
        match self {
            At::Bar => "spot:face.bar",
            At::Log => "spot:face.log",
            At::Strip => "spot:face.strip",
            At::Greeting => "spot:face.greeting",
            At::World => "spot:face.world",
        }
    }
}

/// A hand on the face at the box.
#[derive(Default)]
struct Hand {
    /// When the pointer came over it, until it has rested there as long as it says so.
    over: Option<i64>,
    /// Whether the pointer is on it now.
    there: bool,
    /// Where the hand was last, for how far it strokes.
    last: Option<f32>,
    /// The finger that is on it, none for the mouse, and since when.
    down: Option<(Option<i32>, i64)>,
    /// How many of the two holds were answered.
    held: u8,
    /// A tap that may yet be the first of two, until then.
    tapped: Option<i64>,
}

/// Every face of the assistant's, and what they all wear.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // What was said, rested, held and greeted, each read alone.
pub struct Faces {
    mood: MoodTracker,
    play: AvatarPlay,
    worn: Option<Expression>,
    /// What it said to a hand, until then in seconds.
    line: Option<(String, f64)>,
    /// Whether that is said since the window was last drawn.
    spoke: bool,
    /// Whether the app came to rest and the face with it.
    rested: bool,
    /// When each face it wears for a moment is over, in seconds: what it wears may change by itself then.
    ends: Vec<f64>,
    /// The next of those and of its line, on the window's clock.
    next: Option<i64>,
    /// What went wrong, as it was last seen.
    wrong: Option<String>,
    /// Held as they stand, for a picture and for a test of what else moves ([`hold_still`]).
    held: bool,
    /// Whether an empty conversation has had its wink (`greeted`).
    greeted: bool,
    hand: Hand,
    /// Where the mouse was last over the face on the World's desktop, and whether a button of it is down.
    passes: (Option<f32>, bool),
    /// Each made as it is first drawn, in the order of [`At::ALL`].
    at: [RefCell<Option<Assistant>>; 5],
    /// Which of them are laid out.
    shown: [bool; 5],
    name: Name,
    /// When one of them was last stepped: none is woken for again within a frame of it, so that they step together.
    beat: i64,
}

impl Held for Faces {
    fn make(_: &App) -> Self {
        Faces::default()
    }
}

/// Whether Chessy is the assistant (`LocalChessy`).
pub(crate) fn chessy(app: &App) -> bool {
    app.settings().ai.persona == "chessy"
}

impl App {
    /// `ai.name`: what the assistant is called now. Ai's own name, which renaming edits, is the settings' `ai.name` (`ownName`).
    pub fn assistant(&self) -> &str {
        if chessy(self) { CHESSY_NAME } else { &self.settings().ai.name }
    }
}

/// The faces held as they stand, or let go: held they still wear what Ai is doing, and nothing of them moves by itself or
/// asks for a tick. For a picture of the window, and for a test of what else in it moves.
pub fn hold_still(app: &mut App, held: bool) {
    app.with(|faces: &mut Faces, _| faces.held = held);
}

/// The face it wears now.
pub fn worn(app: &App) -> Expression {
    app.held::<Faces>().and_then(|faces| faces.worn).unwrap_or(Expression::Idle)
}

/// What it said to a hand, while it still stands (`handLine`).
pub(super) fn line(app: &App) -> Option<&str> {
    app.held::<Faces>()?.line.as_ref().map(|(line, _)| line.as_str())
}

/// The face at `at`, `size` dp wide.
fn live(app: &App, at: At, size: f32, is: impl FnOnce(&Assistant) -> Node) -> Node {
    match app.held::<Faces>() {
        Some(faces) => {
            let mut face = faces.at[at as usize].borrow_mut();
            let face = face.get_or_insert_with(|| Assistant::new(size, seed(app, at), chessy(app)).called(at.name()));
            face.become_as(size, chessy(app));
            is(face)
        }
        // Until the window has been settled once.
        None => is(&Assistant::new(size, 0, chessy(app)).called(at.name())),
    }
}

/// No two faces blink together.
fn seed(app: &App, at: At) -> i32 {
    (app.time % 100_000) as i32 + at as i32 * 977
}

/// `AiBadge`, `height` dp high at `at`, answering `press`.
pub(crate) fn badge(kit: &Kit, app: &App, at: At, height: f32, press: &str) -> Node {
    if crate::GUESTS_ALONE {
        return Node::space();
    }
    let ways = (super::hands::open(app), app.settings().ai.connection().is_some(), app.builder.form.phone());
    let press = Press::new(press);
    live(app, at, assistant::in_badge(height), |face| assistant::badge(kit, face, app.assistant(), height, ways, press))
}

/// The face at the box, which a hand may pet, `size` dp wide.
pub(super) fn at_the_box(kit: &Kit, app: &App, size: f32) -> Node {
    let face = live(app, At::Strip, size, |face| face.node(kit, app.assistant()));
    face.pressing(Press::new(FACE).caption("Pet"))
}

/// The face of an empty conversation, `size` dp wide.
pub(super) fn greets(kit: &Kit, app: &App, size: f32) -> Node {
    live(app, At::Greeting, size, |face| face.node(kit, app.assistant()))
}

/// The face on the World's desktop, `size` dp wide.
pub(crate) fn in_the_world(kit: &Kit, app: &App, size: f32) -> Node {
    live(app, At::World, size, |face| face.node(kit, app.assistant()))
}

/// Chessy's name as an empty conversation meets her, `most` pixels wide at the most (`ChessyGlitchName`).
pub(super) fn her_name(kit: &Kit, app: &App, most: i32) -> Node {
    match app.held::<Faces>() {
        Some(faces) => faces.name.node(kit, most),
        None => Name::default().node(kit, most),
    }
}

/// A command typed in the box (`command`): `/chessy` makes her the assistant at once, with no cinematic, and counts it seen;
/// `/takeover` plays it; `/ai` brings Ai back; `/catmode` turns her whole cat voice on or off.
pub(super) fn command(app: &mut App, command: SlashCommand) {
    let own = app.settings().ai.name.clone();
    let her = chessy(app);
    let said = match command {
        SlashCommand::Takeover => {
            let time = app.time;
            stage::take_over(app, time);
            return;
        }
        SlashCommand::Chessy if her => {
            format!("{CHESSY_NAME} is already here. Type /takeover to watch her break in")
        }
        SlashCommand::Chessy => {
            app.update_settings(|s| (s.ai.persona, s.ai.takeover) = ("chessy".into(), "seen".into()));
            format!("{CHESSY_NAME} is your assistant now. Type /ai for {own}, /takeover for her break-in")
        }
        SlashCommand::Ai => {
            app.update_settings(|s| s.ai.persona = "ai".into());
            format!("{own} is back. Type /chessy for {CHESSY_NAME}")
        }
        SlashCommand::CatMode => {
            let on = !app.settings().ai.cat_mode;
            app.update_settings(|s| s.ai.cat_mode = on);
            match (her, on) {
                (false, true) => {
                    format!("Cat mode on: it is {CHESSY_NAME}'s voice, for when she is your assistant (/chessy)")
                }
                (false, false) => "Cat mode off".into(),
                (true, true) => "Cat mode on: nya~ from her next answer".into(),
                (true, false) => "Cat mode off: her next answer is plain again".into(),
            }
        }
    };
    app.note(said);
}

/// `AiMark`: the face still, `size` dp wide, said as `name`; while Chessy is the assistant, her emoticon.
pub fn mark(kit: &Kit, app: &App, size: f32, name: &str) -> Node {
    if chessy(app) { assistant::emoticon(kit, worn(app)) } else { ai_face::mark(kit, size, Expression::Idle, name) }
}

/// Before the window's own hands answer `input`: what a hand does to the face at the box, which it answers whatever else the
/// same hand does (`avatarHand`, which only looks on). Held on Chessy, she comes out to play.
pub(crate) fn hand(app: &mut App, drawn: &Drawn<'_>, input: &Input<'_>, time: i64) {
    if crate::GUESTS_ALONE {
        return;
    }
    let shown = |at: At| app.held::<Faces>().is_some_and(|faces| faces.shown[at as usize]);
    let (strip, world) = (shown(At::Strip), shown(At::World));
    if world {
        // What stands over the window is what is pressed there, and not this.
        let over = |x, y| drawn.placed.pressed(x, y).is_some_and(|(press, _)| press.name == IN_THE_WORLD);
        app.with(|faces: &mut Faces, _| faces.passed(input, over, drawn.density, time));
    }
    if !strip {
        return;
    }
    let covered = stage::covers(app);
    let on = |x: f32, y: f32| !covered && drawn.placed.pressed(x, y).is_some_and(|(press, _)| press.name == FACE);
    let (density, touch) = (drawn.density, app.builder.form.touch());
    let opens = app.with(|faces: &mut Faces, app| {
        let asleep = faces.mood.sleeping();
        match *input {
            Input::Moved(x, y) => faces.strokes(on(x, y), x / density, (time, asleep)),
            Input::Left => faces.strokes(false, 0.0, (time, asleep)),
            Input::Pressed(x, y, Button::Primary, _) if on(x, y) => faces.down(None, time),
            Input::Released(x, y, Button::Primary) => faces.up(None, on(x, y), (time, asleep)),
            Input::Finger(finger) => {
                let here = on(finger.x, finger.y);
                match finger.phase {
                    FingerPhase::Down if here => {
                        faces.hand.last = Some(finger.x / density);
                        faces.down(Some(finger.id), time);
                    }
                    FingerPhase::Down => {}
                    FingerPhase::Moved => faces.strokes(here, finger.x / density, (time, asleep)),
                    FingerPhase::Up | FingerPhase::Cancelled => {
                        faces.hand.there = false;
                        faces.hand.over = None;
                        let here = here && finger.phase == FingerPhase::Up;
                        faces.up(Some(finger.id), here, (time, asleep));
                    }
                }
            }
            Input::Tick => return faces.waited(time, if touch { LONG_PRESS_MS } else { LONG_MS }, chessy(app)),
            _ => {}
        }
        false
    });
    if opens {
        // What the hand was doing is over.
        app.with(|faces: &mut Faces, _| faces.hand = Hand::default());
        stage::open_petting(app, drawn, time);
    }
}

fn seconds(time: i64) -> f64 {
    time as f64 / 1_000.0
}

impl Faces {
    /// `touched`: the face answered a hand, worn for its moment with its line beside it.
    fn touched(&mut self, face: Expression, seconds: f64, line: String, now: f64) {
        self.mood.moment(face, seconds, now);
        self.ends.push(now + seconds);
        self.line = Some((line, now + seconds));
        self.spoke = true;
    }

    /// `express`: a face Ai chose for itself.
    fn chooses(&mut self, face: Expression, seconds: f64, now: f64) {
        self.mood.express(face, seconds, now);
        self.ends.push(now + seconds.clamp(1.0, ai_mood::MAX_EXPRESS));
    }

    fn answers(&mut self, said: Reaction, now: f64) {
        self.touched(said.face, said.seconds, said.line.to_string(), now);
    }

    /// What the mouse does to the face on the World's desktop: with no button down, back and forth over it is petting.
    fn passed(&mut self, input: &Input<'_>, over: impl Fn(f32, f32) -> bool, density: f32, time: i64) {
        let (was, down) = &mut self.passes;
        match *input {
            Input::Pressed(..) => *down = true,
            Input::Released(..) | Input::Lost => *down = false,
            Input::Left => *was = None,
            Input::Moved(x, y) => {
                let now = over(x, y).then_some(x / density);
                let by = std::mem::replace(was, now).zip(now).map_or(0.0, |(was, now)| now - was);
                if by == 0.0 || *down {
                    return;
                }
                if let Some(said) = self.play.stroke(by, seconds(time), self.mood.sleeping()) {
                    self.answers(said, seconds(time));
                }
            }
            _ => {}
        }
    }

    /// The hand moved, to `x` dp across, `here` on the face or off it: back and forth is petting.
    fn strokes(&mut self, here: bool, x: f32, (time, asleep): (i64, bool)) {
        let hand = &mut self.hand;
        if here && !hand.there {
            hand.over = Some(time);
        } else if !here {
            // A press that leaves it is no tap and no hold.
            (hand.over, hand.down) = (None, None);
        }
        hand.there = here;
        let was = if here { hand.last.replace(x) } else { hand.last.take() };
        let by = was.filter(|_| here).map_or(0.0, |was| x - was);
        if by != 0.0
            && let Some(said) = self.play.stroke(by, seconds(time), asleep)
        {
            self.answers(said, seconds(time));
        }
    }

    fn down(&mut self, by: Option<i32>, time: i64) {
        if self.hand.down.is_none() {
            (self.hand.down, self.hand.held) = (Some((by, time)), 0);
        }
    }

    /// Let go of: a tap where it came down, unless it was held.
    fn up(&mut self, by: Option<i32>, here: bool, (time, asleep): (i64, bool)) {
        let now = seconds(time);
        if self.hand.down.take_if(|(of, _)| *of == by).is_none() || !here || self.hand.held > 0 {
            return;
        }
        match self.hand.tapped.take() {
            Some(until) if time < until => {
                let said = self.play.double_tap();
                self.answers(said, now);
            }
            earlier => {
                if earlier.is_some() {
                    let said = self.play.tap(now, asleep);
                    self.answers(said, now);
                }
                self.hand.tapped = Some(time + TWICE_MS);
            }
        }
    }

    /// What a hand that did nothing since comes to: a tap that stayed one, a press that became a hold and then a long one, and
    /// a pointer that rested on it. Whether Chessy was held.
    fn waited(&mut self, time: i64, long: i64, chessy: bool) -> bool {
        let now = seconds(time);
        // The second of two is answered as it comes up, however long it is down.
        if self.hand.down.is_none() && self.hand.tapped.take_if(|until| time >= *until).is_some() {
            let said = self.play.tap(now, self.mood.sleeping());
            self.answers(said, now);
        }
        if let Some((_, since)) = self.hand.down {
            let first = since + long;
            if self.hand.held == 0 && time >= first {
                if chessy {
                    return true;
                }
                (self.hand.held, self.hand.tapped) = (1, None);
                self.answers(self.play.hold(false), now);
            }
            if self.hand.held == 1 && time >= first + LONGER_MS {
                self.hand.held = 2;
                self.answers(self.play.hold(true), now);
            }
        }
        if self.hand.over.take_if(|since| time - *since >= DWELL_MS).is_some()
            && self.hand.down.is_none()
            && let Some(said) = self.play.dwell(DWELL)
        {
            self.answers(said, now);
        }
        false
    }

    /// When a hand on it is next to be answered though it does nothing.
    fn waits(&self, long: i64) -> Option<i64> {
        let hand = &self.hand;
        let held = hand.down.and_then(|(_, since)| match hand.held {
            0 => Some(since + long),
            1 => Some(since + long + LONGER_MS),
            _ => None,
        });
        let tapped = hand.tapped.filter(|_| hand.down.is_none());
        [held, tapped, hand.over.map(|since| since + DWELL_MS)].into_iter().flatten().min()
    }
}

const LONGER_MS: i64 = ((HOLD_LONGER - HOLD) * 1_000.0) as i64;
const DWELL_MS: i64 = (DWELL * 1_000.0) as i64;

/// `AiSignals`, read off the conversation.
fn signals(app: &App) -> AiSignals {
    let Some(ai) = app.held::<AiState>() else { return AiSignals::default() };
    let (running, heard) = (ai.running(), app.held::<Hearing>());
    let tool = app.held::<Host>().and_then(|host| host.talk.tool.clone());
    AiSignals {
        running,
        streaming: !ai.live.written.is_empty(),
        tool: ai.live.tool.clone().or(tool).filter(|_| running),
        waiting: ai.asks.is_some(),
        problem: ai.problem.as_ref().map(|problem| problem.message.clone()),
        drafting: !kotlin::is_blank(ai.draft.text()),
        tuning: ai.tuning(),
        studying: panel::studying(ai),
        hearing: heard.is_some_and(Hearing::hears),
        aloud: heard.is_some_and(Hearing::aloud),
    }
}

/// While Chessy is the assistant, a copy of her beside what each tool works on, saying what it does and what came of it
/// (`AiHost.run`). Whether one came or was told.
fn beside(app: &mut App, drawn: &Drawn<'_>, worked: Vec<Worked>, time: i64) -> bool {
    if worked.is_empty() || !chessy(app) {
        return false;
    }
    app.with(|_: &mut Pictures, _| ());
    app.with(|crew: &mut Crew, _| {
        for worked in worked {
            match worked {
                Worked::Began { tool, input, line } => {
                    crew.at_work = crew.act(drawn, (&tool, Some(&input)), &line, time);
                }
                Worked::Ended { summary, failed } => {
                    if let Some(copy) = crew.at_work.take() {
                        crew.done(copy, &summary, failed, time);
                    }
                }
            }
        }
    });
    true
}

/// After an input at `time` is answered: what happened since is taken in, the mood read, and the faces on show stepped, their
/// eyes on the pointer at `pointer`.
pub(crate) fn follow(app: &mut App, drawn: &Drawn<'_>, pointer: Option<(f32, f32)>, time: i64) -> Outcome {
    if crate::GUESTS_ALONE {
        return Outcome::default();
    }
    let now = seconds(time);
    let passed = app.held::<AiState>().is_some_and(|ai| !ai.passed.is_empty());
    let passed = if passed { app.with(|ai: &mut AiState, _| std::mem::take(&mut ai.passed)) } else { Vec::new() };
    let told = |talk: &Talk| talk.found || talk.face.is_some() || !talk.worked.is_empty();
    let (found, chosen, worked) = if app.held::<Host>().is_some_and(|host| told(&host.talk)) {
        app.with(|host: &mut Host, _| {
            let talk = &mut host.talk;
            (std::mem::take(&mut talk.found), talk.face.take(), std::mem::take(&mut talk.worked))
        })
    } else {
        (false, None, Vec::new())
    };
    let sent = beside(app, drawn, worked, time);
    let waves = app.held::<Waves>().is_some_and(|waves| waves.0.is_some());
    let waves = if waves { app.with(|waves: &mut Waves, _| waves.0.take()) } else { None };
    for passed in &passed {
        match passed {
            Passed::Asked { .. } => stage::asked(app),
            Passed::Answered { chat: true } => stage::answered(app, time),
            Passed::Answered { .. } | Passed::Stopped => {}
        }
    }
    if app.held::<Faces>().is_none() || !super::hands::enabled(app) {
        return Outcome { redraw: sent, ..Outcome::default() };
    }
    let (signals, awake) = (signals(app), app.ambient.awake(time));
    let since = seconds(app.ambient.since(time));
    app.with(|faces: &mut Faces, app| {
        for passed in passed {
            let lasts = match passed {
                Passed::Asked { thanks: false } => continue,
                Passed::Asked { .. } => {
                    faces.mood.thanked(now);
                    ai_mood::SHY
                }
                Passed::Answered { .. } => {
                    faces.mood.done(now);
                    ai_mood::DONE
                }
                Passed::Stopped => {
                    faces.mood.stopped(now);
                    ai_mood::SAD
                }
            };
            faces.ends.push(now + lasts);
        }
        if found {
            faces.mood.found(now);
            faces.ends.push(now + ai_mood::FOUND);
        }
        if let Some((face, seconds)) = chosen
            && let Some(face) = Expression::ENTRIES.into_iter().find(|e| e.title().to_lowercase() == face)
        {
            faces.chooses(face, f64::from(seconds), now);
        }
        if let Some(bye) = waves {
            faces.touched(bye.mood, bye.seconds, bye.line, now);
        }
        if faces.shown[At::Greeting as usize] && !std::mem::replace(&mut faces.greeted, true) {
            faces.chooses(Expression::Wink, 3.0, now);
        }
        let mut outcome = faces.steps(app, (&signals, since, awake), pointer, time);
        outcome.redraw |= sent;
        outcome
    })
}

impl Faces {
    fn steps(
        &mut self,
        app: &mut App,
        (signals, since, awake): (&AiSignals, f64, bool),
        pointer: Option<(f32, f32)>,
        time: i64,
    ) -> Outcome {
        let now = seconds(time);
        let mut outcome = Outcome::default();
        // At rest it is asleep at once, or as busy as it was, and nothing is read again until somebody is there.
        let was = self.worn;
        let before = was.unwrap_or(Expression::Idle);
        if awake || !self.rested {
            let last = if awake { now - since } else { now - ai_mood::SLEEP_AFTER - 1.0 };
            self.worn = Some(self.mood.at(signals, now, last));
            self.rested = !awake;
            if self.wrong != signals.problem {
                self.wrong.clone_from(&signals.problem);
                self.ends.push(now + ai_mood::PROBLEM);
            }
            if self.worn == Some(Expression::Waking) && was != self.worn {
                self.ends.push(now + ai_mood::WAKING);
            }
        }
        outcome.redraw |= self.worn.is_some_and(|worn| worn != before) || std::mem::take(&mut self.spoke);
        outcome.redraw |= self.line.take_if(|(_, until)| now >= *until).is_some();
        let line = self.line.as_ref().map(|(_, until)| *until);
        self.ends.retain(|end| *end > now);
        // At rest it goes on as it is until somebody is there, and only what it says comes to an end.
        let ends = self.ends.iter().copied().filter(|_| !self.rested).chain(line);
        self.next = ends.map(|at| (at * 1_000.0).ceil() as i64).min();
        let worn = self.worn.unwrap_or(Expression::Idle);
        // On the World's desktop it wears its work's, unless it answers a hand.
        let working = if self.line.is_some() || chessy(app) { None } else { world::wears(app) };
        for (at, face) in At::ALL.into_iter().zip(&mut self.at) {
            let Some(face) = face.get_mut().as_mut().filter(|_| self.shown[at as usize]) else { continue };
            let worn = working.filter(|_| at == At::World).unwrap_or(worn);
            outcome.redraw |= face.follow(app);
            if let Some(ai) = app.held::<AiState>() {
                let words = Some(ai.live.written.as_str()).filter(|words| !words.is_empty());
                face.says(words);
            }
            let settles = face.settles(&app.ambient).is_some_and(|due| time >= due);
            // Another look is said to a screen reader, and written where it is a line.
            let another = !face.wears(worn);
            outcome.redraw |= another;
            let steps = another || !self.held && (awake || settles);
            if steps && face.tick(time, &app.ambient, worn, pointer) {
                outcome.repaint = true;
                self.beat = time;
            }
        }
        if chessy(app) && self.shown[At::Greeting as usize] && !self.held {
            outcome.repaint |= self.name.tick(time, awake);
        }
        outcome
    }
}

/// When the next of the faces' ticks is due: none while none of them is laid out, or at rest once each has settled.
pub(crate) fn wakes(app: &App, time: i64) -> Option<i64> {
    if crate::GUESTS_ALONE {
        return None;
    }
    let faces = app.held::<Faces>().filter(|faces| !faces.held && faces.shown.contains(&true))?;
    if !super::hands::enabled(app) {
        return None;
    }
    let alive = At::ALL.into_iter().filter(|at| faces.shown[*at as usize]);
    let alive = alive.filter_map(|at| {
        let face = faces.at[at as usize].borrow();
        let face = face.as_ref()?;
        let due = if faces.rested { face.settles(&app.ambient) } else { face.due() };
        due.map(|at| at.max(faces.beat + BEAT_MS))
    });
    let long = if app.builder.form.touch() { LONG_PRESS_MS } else { LONG_MS };
    let hand = faces.waits(long).filter(|_| faces.shown[At::Strip as usize]);
    let name = (chessy(app) && faces.shown[At::Greeting as usize]).then(|| faces.name.due(!faces.rested)).flatten();
    // The moment nobody has been there for a minute is a tick of its own, at which it falls asleep.
    let rests = (!faces.rested)
        .then(|| if app.ambient.awake(time) { time + (IDLE_AFTER_MS - app.ambient.since(time)).max(0) } else { time });
    alive.chain(faces.next).chain(hand).chain(name).chain(rests).min()
}

/// After the window is laid out: which of the faces are there, and where. Whether it is to be laid out again.
pub(crate) fn settle(app: &mut App, drawn: &Drawn<'_>) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if !super::hands::enabled(app) {
        return false;
    }
    let first = app.held::<Faces>().is_none();
    // Under what covers the whole window none of them is seen, so none of them moves.
    let covered = super::hands::setting_up(app) || app.wholly_covered();
    app.with(|faces: &mut Faces, _| {
        let spots = drawn.placed.wholes(SPOTS);
        for (at, face) in At::ALL.into_iter().zip(&mut faces.at) {
            let stands = spots.iter().find(|(name, _)| name == at.name()).map(|(_, r)| *r).filter(|_| !covered);
            faces.shown[at as usize] = stands.is_some();
            if let (Some(face), Some([x, y, right, foot])) = (face.get_mut(), stands) {
                let (width, height) = ((right - x) as i32, (foot - y) as i32);
                face.stands(Rect { x: x as i32, y: y as i32, width, height });
            }
        }
        if !faces.shown[At::Strip as usize] {
            faces.hand = Hand::default();
        }
        first && faces.shown.contains(&true)
    })
}
