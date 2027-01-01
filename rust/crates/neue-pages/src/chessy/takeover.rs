//! Chessy's takeover playing (`Takeovers.kt`, `TakeoverLayer.kt`; kai, 2026-10): its clock, the skip to Ai's question, the
//! choice that ends it, and its layers over the live app. The cinematic is `neue_core::ai::chessy::takeover`'s functions of
//! the clock; the app itself, recorded as it is drawn, is what glitches. Nothing beneath hears a hand or a key while it
//! plays. At its end the clock stops, and the question waits with nothing asked for but what the two faces want.
//!
//! What a person was typing is theirs: a desk's field keeps its words, its caret and the keys for afterwards, and a finger's
//! keeps its words and lets the keyboard go down for good. On a phone the chat is put away while she breaks in, and is back
//! with Ai; closed in the middle, the app opens without it, as Kotlin's does.

use std::cell::OnceCell;
use std::rc::Rc;

use neue_core::ai::chessy::chessy::{CHESSY_NAME, takeover_due};
use neue_core::ai::chessy::chessy_amie::HEAD_BELOW_DP;
use neue_core::ai::chessy::takeover::{self as film, Head, Place, rnd};
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{
    Along, Bias, Constraints, INFINITY, Modifier, Node, Painter, Rect, Through, kotlin_round, measure,
};
use neue_kit::press::Press;
use neue_kit::text::{self, Words};
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, Image, Picture, PictureRecorder, Rect as Area};

use super::pen::{Pen, sized};
use super::pictures::{Assets, Pictures};
use super::say::{Said, say};
use super::sounds::{Speakers, Track};
use super::takeover_ink::{self as ink, Glitch, Mono, Tone};
use super::{LiveChessy, MIN, figure};
use crate::ai_face::LiveFace;
use crate::places;
use crate::shell::{App, Held, PageId};

/// What its own words are called.
pub(super) const WORDS: &str = "chessy:takeover:";
const SKIP: &str = "chessy:takeover:skip";
const SOUND: &str = "chessy:takeover:sound";
const KEEP: &str = "chessy:takeover:keep";
const BACK: &str = "chessy:takeover:back";

/// How long an answer stands to be read before she breaks in, and how long whoever comes back to one has, in milliseconds.
const AFTER_AN_ANSWER: i64 = 1_500;

/// A run of it: its clock begun at `start` from `from` seconds, or held still.
#[derive(Clone, Copy)]
struct Run {
    start: i64,
    from: f32,
    frozen: Option<f32>,
}

/// The takeover, playing or not.
#[derive(Default)]
pub struct Takeovers {
    run: Option<Run>,
    /// The clock as it was last read, in seconds.
    t: f32,
    /// When it was, on the inputs' clock.
    last: i64,
    /// She breaks in at this moment, if nothing is asked before it and somebody is there.
    due: Option<i64>,
    /// On a phone, the chat put away for it, to come back when Ai does.
    chat_back: bool,
    /// The keyboard is to go down, a finger's.
    lets_go: bool,
    her: Option<LiveChessy>,
    face: Option<LiveFace>,
    track: Track,
    noise: OnceCell<Option<Image>>,
}

impl Held for Takeovers {
    fn make(_app: &App) -> Self {
        Takeovers::default()
    }
}

/// Where it all stands in a window, in pixels.
#[derive(Clone, Copy)]
struct Stage {
    w: f32,
    h: f32,
    tall: bool,
    px: f32,
}

impl Stage {
    fn of((width, height): (i32, i32), px: f32) -> Self {
        Stage { w: width as f32, h: height as f32, tall: height > width, px }
    }

    fn pick(&self, tall: f32, wide: f32) -> f32 {
        if self.tall { tall } else { wide }
    }

    /// Her square's side.
    fn side(&self) -> f32 {
        if self.tall { (self.w * 0.58).min(self.h * 0.42) } else { (self.w * 0.34).min(self.h * 0.6) }
    }

    /// Her at `t`: the corner of her square, and how many times its size she is about its middle.
    fn her(&self, t: f32) -> (f32, f32, f32) {
        let side = self.side();
        let (left, top) = ((self.w - side) / 2.0, self.h * self.pick(0.31, 0.17));
        let (kx, ky) = self.corner();
        let small = self.pick(0.45, 0.42);
        let (pushed, shoves) = (film::push(t), film::pushing(t));
        let x = left + (kx - (left + side / 2.0)) * pushed - shoves * side * small * 0.05;
        let y = top + (ky - (top + side / 2.0)) * pushed - shoves * side * small * 0.08;
        let scale = (1.0 + (small - 1.0) * pushed) * (0.92 + 0.08 * film::arrive(t)) * (1.0 + 0.04 * shoves);
        (x, y, scale)
    }

    /// The middle of the corner Ai holds her in.
    fn corner(&self) -> (f32, f32) {
        (self.pick(0.79, 0.87) * self.w, self.pick(0.87, 0.74) * self.h)
    }

    /// What she looks at: up at Ai's box, or the person once she is held.
    fn looks(&self, t: f32) -> Option<(f32, f32)> {
        if film::looks_up(t) {
            Some((self.w * self.pick(0.5, 0.42), self.h * 0.04))
        } else {
            film::faces_you(t).then(|| self.corner())
        }
    }
}

impl Takeovers {
    /// Whether it plays, or its question waits.
    pub fn is_on(&self) -> bool {
        self.run.is_some()
    }

    /// Whether it wants ticks: it plays, or is about to.
    pub(super) fn is_wanted(&self) -> bool {
        self.is_on() || self.due.is_some()
    }

    /// Its clock, in seconds, as it was last read.
    pub fn at(&self) -> f32 {
        self.t
    }

    /// The chat, back as Ai is, where it was put away.
    fn chat_returns(&mut self, app: &mut App) {
        if std::mem::take(&mut self.chat_back) {
            app.update_settings(|s| s.ai.panel_open = true);
        }
    }

    fn now(&self, time: i64) -> f32 {
        let Some(run) = self.run else { return 0.0 };
        run.frozen.unwrap_or_else(|| (run.from + (time - run.start) as f32 / 1000.0).min(film::END))
    }

    /// Plays it from `at` seconds.
    pub(super) fn start(&mut self, app: &mut App, at: f32, time: i64) {
        app.with(|_: &mut Pictures, _| ());
        (app.menu, app.desk.caption, app.hers) = (None, None, None);
        let form = app.builder.form;
        self.stops();
        self.run = Some(Run { start: time, from: at, frozen: None });
        (self.t, self.last, self.due, self.lets_go) = (at, time, None, form.touch());
        // On a phone the chat covers the app: it is put away and the builder shown for her to break into.
        if form.phone() && app.settings().ai.panel_open {
            self.chat_back = true;
            app.update_settings(|s| s.ai.panel_open = false);
            app.go(PageId::Builder, None);
        }
    }

    /// Held still at `at` seconds, for a picture.
    pub(super) fn freeze(&mut self, app: &mut App, at: f32) {
        app.with(|_: &mut Pictures, _| ());
        self.stops();
        self.run = Some(Run { start: 0, from: at, frozen: Some(at) });
        self.t = at;
    }

    /// Straight to Ai's question.
    fn skip(&mut self, time: i64) {
        if self.is_on() && self.now(time) < film::AI_ON {
            self.track.stop();
            self.run = Some(Run { start: time, from: film::AI_ON, frozen: None });
            self.t = film::AI_ON;
        }
    }

    /// Everything of it let go.
    fn stops(&mut self) {
        self.track.stop();
        self.track = Track::default();
        (self.run, self.her, self.face) = (None, None, None);
        self.noise = OnceCell::new();
    }

    /// The question answered: Chessy stays as the assistant, or Ai comes back. Either way it has been seen.
    fn choose(&mut self, app: &mut App, keep: bool) {
        self.stops();
        self.chat_returns(app);
        app.update_settings(|s| {
            s.ai.persona = if keep { "chessy" } else { "ai" }.to_string();
            s.ai.takeover = "seen".to_string();
        });
        let own = &app.settings().ai.name;
        let words = if keep {
            format!("{CHESSY_NAME} is your assistant now. {} changes it back", place())
        } else {
            format!("{own} is back. {} brings {CHESSY_NAME} in, or type /chessy", place())
        };
        app.note(words);
    }

    /// Esc or Back: to the question, and at it whoever the assistant was before stays.
    pub(super) fn back(&mut self, app: &mut App) {
        if self.t < film::AI_ON {
            // From the moment it was last drawn, which is as near as whoever pressed it saw.
            let time = self.last;
            self.skip(time);
        } else {
            let keep = app.settings().ai.persona == "chessy";
            self.choose(app, keep);
        }
    }

    /// One of its own words was pressed.
    pub(super) fn chose(&mut self, app: &mut App, name: &str, time: i64) {
        match name {
            SKIP => self.skip(time),
            SOUND => app.update_settings(|s| s.ai.takeover_sound = !s.ai.takeover_sound),
            KEEP | BACK if self.now(time) >= film::CHOICE_AT => self.choose(app, name == KEEP),
            _ => {}
        }
    }

    /// Ai answered at `time`: one more reply, and after enough of them she breaks in a moment later.
    pub(super) fn answered(&mut self, app: &mut App, time: i64) {
        app.update_settings(|s| s.ai.uses += 1);
        if takeover_due(&app.settings().ai, self.is_on()) {
            self.due = Some(time + AFTER_AN_ANSWER);
        }
    }

    /// Something is asked of Ai: she does not break in on it, and the next answer is counted again.
    pub(super) fn asked(&mut self) {
        self.due = None;
    }

    /// Whether the keyboard is to go down now; asked once.
    pub(super) fn takes_the_keyboard(&mut self) -> bool {
        self.is_on() && std::mem::take(&mut self.lets_go)
    }

    /// When she breaks in, if somebody is there to see it: it happens once, so nobody is to come back to her question alone. Who asked and
    /// went away is not there, however lately, so it is the minute her face moves for; who sat and read sees her after their next touch.
    /// Whoever comes back is given a moment first, and their first press is their own.
    fn comes(&self, app: &App) -> Option<i64> {
        self.due.map(|due| due.max(app.ambient.back().saturating_add(AFTER_AN_ANSWER)))
    }

    /// A tick at `time` of a `window` so many pixels at `px` pixels a dp. Whether it is to be drawn again.
    pub(super) fn tick(&mut self, app: &mut App, (window, px): ((i32, i32), f32), time: i64) -> bool {
        if self.comes(app).is_some_and(|comes| time >= comes) && app.ambient.awake(time) {
            self.due = None;
            if !self.is_on() && app.settings().ai.enabled {
                self.start(app, 0.0, time);
            }
        }
        if !self.is_on() {
            return false;
        }
        let now = self.now(time);
        let before = std::mem::replace(&mut self.t, now);
        self.last = time;
        let t = self.t;
        if t >= film::AI_ON {
            self.chat_returns(app);
        }
        let stage = Stage::of(window, px);
        let mut again = before.to_bits() != t.to_bits();
        if film::chessy_shown(t) {
            let side = stage.side();
            let her = self.her.get_or_insert_with(|| LiveChessy::new(side / px, seed(time), true));
            her.resize(side / px);
            her.talks(film::chessy_talking(t));
            let (x, y, scale) = stage.her(t);
            let wide = kotlin_round(side) as f32;
            // Her corner is where her layer puts it and her size what it was laid out at, as Compose tells her of them.
            let corner = |at: f32| at + wide / 2.0 - scale * wide / 2.0;
            her.stands_at([corner(x) + wide / 2.0, corner(y) + wide * 0.45, wide]);
            again |= her.tick(time, &app.ambient, film::chessy_mood(t), stage.looks(t));
        } else {
            self.her = None;
        }
        if film::ai_shown(t) {
            let face = self.face.get_or_insert_with(|| LiveFace::new(stage.pick(64.0, 104.0), seed(time)));
            again |= face.tick(time, &app.ambient, film::ai_face(t), None);
        } else {
            self.face = None;
        }
        self.sounds(app);
        again
    }

    /// Whether it is heard now: never with the sound off, held still, over, or in a window nobody looks at.
    fn heard(&self, app: &App) -> bool {
        let plays = self.run.is_some_and(|run| run.frozen.is_none()) && self.t < film::END;
        plays && app.settings().ai.takeover_sound && app.ambient.looked_at()
    }

    fn sounds(&mut self, app: &App) {
        let speaker = app.held::<Speakers>().and_then(|speakers| speakers.0.clone());
        match speaker.filter(|_| self.heard(app)) {
            Some(speaker) => self.track.plays(&speaker, self.t, &app.waker),
            None => self.track.stop(),
        }
    }

    /// When it next wants a tick.
    pub(super) fn wakes(&self, app: &App, time: i64) -> Option<i64> {
        let Some(run) = self.run else {
            // With nobody there she waits, and it is their first input that the window hears next.
            return self.comes(app).filter(|comes| app.ambient.awake(time.max(*comes)));
        };
        if run.frozen.is_none() && self.t < film::END {
            // Not ambient: somebody set it going, and it is watched through to its end.
            return Some(time);
        }
        let awake = |due: i64| Some(due).filter(|due| app.ambient.awake(time.max(*due)));
        let her = self.her.as_ref().and_then(|her| awake(her.due()).or_else(|| her.settles(&app.ambient)));
        let face = self.face.as_ref().and_then(|face| awake(face.due()).or_else(|| face.settles(&app.ambient)));
        [her, face].into_iter().flatten().min()
    }

    /// The window with it over: `under` is the whole app as it stands, `size` pixels.
    pub(super) fn draw(&self, kit: &Kit, app: &App, under: Node, size: (i32, i32), all: Option<&Rc<Assets>>) -> Node {
        let t = self.t;
        let stage = Stage::of(size, kit.density);
        let mut layers = vec![self.app(kit, under, stage)];
        // Nothing beneath hears a press while it plays.
        layers.push(Node::space().outside(vec![Modifier::Press(Press::hold()), Modifier::FillMaxSize]));
        let own = kit.clone();
        layers.push(over(move |canvas| ink::warnings(canvas, (stage.w, stage.h), t, &own)));
        if let Some(all) = all {
            layers.push(heads(all, stage, t));
        }
        if film::breach_shown(t) {
            layers.push(breach(kit, stage, t));
        }
        if let (Some(her), Some(all)) = (&self.her, all) {
            layers.push(her_own(kit, her, all, stage, t));
        }
        layers.extend(film::shown_lines(t).into_iter().map(|line| line_of_hers(kit, line, stage, t)));
        let name = &app.settings().ai.name;
        if film::restore_shown(t) {
            layers.push(restore(kit, name, stage, t));
        }
        if film::ai_shown(t) {
            layers.push(self.question(kit, name, stage));
        }
        layers.push(corner(kit, t < film::AI_ON, app.settings().ai.takeover_sound));
        Node::stack((Bias::START, Bias::START), layers).with(Modifier::FillMaxSize)
    }

    /// The live app, glitched where Ai has not won it back, on the window's paper: bare paper glitches as paper.
    fn app(&self, kit: &Kit, under: Node, stage: Stage) -> Node {
        let (t, Stage { w, h, tall, px }) = (self.t, stage);
        let noise = self.noise.get_or_init(ink::noise).clone();
        let colours = kit.colors;
        let glitches = move |canvas: &Canvas, _: Rect, app: &Picture| {
            canvas.draw_picture(app, None, None);
            let share = film::clean_share(t);
            let dirty = if tall { Area::new(0.0, share * h, w, h) } else { Area::new(share * w, 0.0, w, h) };
            let corner = if tall { Area::new(0.0, h * 0.9, w * 0.34, h) } else { Area::new(0.0, h * 0.8, w * 0.16, h) };
            let patch = film::patching(t).then_some(corner);
            if share < 1.0 {
                let of = Glitch { app, t, noise: noise.as_ref(), thrown: w / 1920.0 * if tall { 1.7 } else { 1.0 } };
                ink::glitch(canvas, (w, h), &of, dirty, patch);
            }
            let framed = patch.filter(|_| t > film::PATCH_SURE || rnd((t * 20.0).floor() as i32, 31) < 0.6);
            ink::sweep(&Pen { canvas, colours, px }, (w, h), tall, share, framed);
        };
        under.outside(vec![
            Modifier::Through(Through::unknown(Rc::new(glitches))),
            Modifier::Ground(Ground::Paper(kit.colors.paper)),
            Modifier::FillMaxSize,
        ])
    }

    /// Ai's question at the end: its face back, its words typed, and the two answers, neither of them final.
    fn question(&self, kit: &Kit, name: &str, stage: Stage) -> Node {
        let t = self.t;
        let choosing = t >= film::CHOICE_AT;
        let answer = |words: String, name: &str, primary: bool| {
            let style = ActionStyle { primary, disabled: !choosing, ..ActionStyle::default() };
            kit.action(&words, style).pressing(Press::new(name).unless(!choosing, None))
        };
        // The one to press last: keeping her is the takeover's own ending.
        let answers = vec![
            answer(format!("Switch back to {name}"), BACK, false),
            answer(format!("Keep {CHESSY_NAME}"), KEEP, true),
        ];
        // They stand from the start, unseen, so nothing moves when they come: side by side, or one over the other where the
        // box is narrow, so neither is cut.
        let shown = Modifier::Alpha(if choosing { 1.0 } else { 0.0 });
        let gap = kit.px(8.0);
        let answers =
            if stage.tall { Node::column(gap, Bias::START, answers) } else { Node::row(gap, Bias::START, answers) };
        let settings = format!("You can change this any time in {}.", place());
        let words = vec![
            kit.nu_text(name, Role::Label, kit.colors.ink, Some(1), TextAlign::Left),
            typed(kit, t),
            answers.outside(vec![shown.clone()]),
            kit.words(&settings, false, false).outside(vec![shown]),
        ];
        let mut inside: Vec<Node> = self.face.iter().map(|face| face.node(kit, name)).collect();
        inside.push(Node::column(gap, Bias::START, words).weighted(1.0, true));
        let row = Node::row(kit.px(stage.pick(12.0, 18.0)), Bias::START, inside);
        let round = kit.px(stage.pick(16.0, 22.0));
        let wide = stage.wide(kit, 0.9, 0.62, 640.0);
        let own = row.outside(vec![
            Modifier::Width(wide),
            Modifier::Alpha(smooth(film::AI_ON, film::AI_ON + 0.3, t)),
            Modifier::Ground(Ground::Paper(kit.colors.paper)),
            edge(kit, 2.0),
            Modifier::Padding(round, round, round, round),
        ]);
        Node::stack((Bias::CENTER, Bias::CENTER), vec![own]).with(Modifier::FillMaxSize)
    }
}

impl Stage {
    /// How wide a box is: a share of a tall window, or of a wide one and never over `most` dp.
    fn wide(&self, kit: &Kit, tall: f32, wide: f32, most: f32) -> i32 {
        if self.tall { kotlin_round(self.w * tall) } else { kit.px((self.w / self.px * wide).min(most)) }
    }
}

/// Where Settings chooses who the assistant is, as it draws it (B950).
fn place() -> String {
    places::to(SettingsTopic::Teaching, None, "Assistant")
}

/// 0 at `from`, 1 at `to`, level at both.
fn smooth(from: f32, to: f32, t: f32) -> f32 {
    let u = ((t - from) / (to - from)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn seed(time: i64) -> i32 {
    (time % 100_000) as i32
}

/// Something drawn over the whole window.
fn over(draws: impl Fn(&Canvas) + 'static) -> Node {
    let draws = move |canvas: &Canvas, _: Rect| draws(canvas);
    Node::space().outside(vec![Modifier::Draw(Painter::unknown(Rc::new(draws))), Modifier::FillMaxSize])
}

/// A line of ink just inside a box.
fn edge(kit: &Kit, dp: f32) -> Modifier {
    let (ink, wide) = (kit.colors.ink, dp * kit.density);
    Modifier::Draw(Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| ink::bordered(canvas, area(r), ink, wide))))
}

fn area(r: Rect) -> Area {
    sized(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
}

/// A box moved sideways by `by` pixels, a fraction of one too.
fn thrown(by: f32) -> Modifier {
    Modifier::Through(Through::unknown(Rc::new(move |canvas: &Canvas, _: Rect, own: &Picture| {
        let saved = canvas.save();
        canvas.translate((by, 0.0));
        canvas.draw_picture(own, None, None);
        canvas.restore_to_count(saved);
    })))
}

fn recorded(side: f32, draws: impl FnOnce(&Canvas)) -> Option<Picture> {
    let mut recorder = PictureRecorder::new();
    draws(recorder.begin_recording(sized(0.0, 0.0, side, side), false));
    recorder.finish_recording_as_picture(None)
}

/// Her heads, popping in all over the interface in the chaos.
fn heads(all: &Rc<Assets>, stage: Stage, t: f32) -> Node {
    let all = all.clone();
    over(move |canvas| {
        let fr = (t * 30.0).floor() as i32;
        for (i, head) in (0..).zip(film::HEADS.iter()).filter(|(_, head)| film::head_shown(head, t)) {
            let (x, y, side) = stands(head, stage);
            let (glitching, salt) = (film::head_glitching(head, t), i * 7);
            let wide = kotlin_round(side) as f32;
            let slips = if glitching { (rnd(fr, salt) - 0.5) * 0.14 * side } else { 0.0 };
            let saved = canvas.save();
            canvas.translate((x + slips, y));
            if glitching && rnd(fr, salt + 1) >= 0.7 {
                canvas.save_layer_alpha_f(sized(0.0, 0.0, wide, wide), 0.15);
            }
            let small = side / stage.px < HEAD_BELOW_DP;
            let her = recorded(wide, |canvas| figure::still(canvas, wide, &all, head.mood, small));
            if let Some(her) = her {
                ink::head_split(canvas, wide, &her, glitching, (fr, salt), stage.px);
            }
            canvas.restore_to_count(saved);
        }
    })
}

/// Where one of her heads stands and how large, never smaller than she may be drawn.
fn stands(head: &Head, stage: Stage) -> (f32, f32, f32) {
    let side = (stage.w * stage.pick(0.32, 0.15) * head.size).max(MIN * stage.px);
    let x = (head.x * stage.w - side / 2.0).clamp(0.0, (stage.w - side).max(0.0));
    let y = (head.y * stage.h - side / 2.0).clamp(0.0, (stage.h - side).max(0.0));
    (x, y, side)
}

/// Words of the alarm, wrapping where they must.
fn mono(kit: &Kit, words: &str, of: Mono) -> Node {
    let (own, said) = (kit.clone(), words.to_string());
    let built = move |room: Constraints| {
        let most = if room.max_width == INFINITY { f32::INFINITY } else { room.max_width as f32 };
        let mut laid = of.set(&own, &said, most, None);
        let wide = text::asked(&laid).min(most);
        laid.layout(wide);
        let high = laid.height().ceil() as i32;
        let draws = move |canvas: &Canvas, r: Rect| laid.paint(canvas, (r.x as f32 + of.nudge(), r.y as f32));
        Node::space().outside(vec![
            Modifier::Width(wide as i32),
            Modifier::Height(high),
            Modifier::Draw(Painter::unknown(Rc::new(draws))),
        ])
    };
    Node::build((Bias::START, Bias::START), built).outside(vec![Modifier::Says(words.to_string())])
}

/// The breach alert (`BreachAlert`): the one official-looking thing on the window, its bar climbing with stalls and jumps.
fn breach(kit: &Kit, stage: Stage, t: f32) -> Node {
    let px = kit.density;
    let of =
        |tone| Mono { size: kit.density * kit.letters(12.0), high: Some(16.0 / 12.0), bold: false, tracked: 0.0, tone };
    let share = film::breach(t) / 100.0;
    let bar = move |canvas: &Canvas, r: Rect| ink::breach_bar(canvas, area(r), px, share);
    let bar = Node::space().outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(10.0)),
        Modifier::Draw(Painter::unknown(Rc::new(bar))),
    ]);
    let done = if t >= film::CHAOS_AT { 100 } else { film::breach(t) as i32 };
    let said = vec![mono(kit, film::breach_step(t), of(Tone::Soft)), mono(kit, &format!("{done}%"), of(Tone::Soft))];
    let column = Node::column(
        kit.px(6.0),
        Bias::START,
        vec![
            mono(kit, "\u{26a0} SECURITY BREACH", Mono { bold: true, tracked: 140.0, ..of(Tone::Loud) }),
            mono(kit, film::breach_line(t), of(Tone::Words)),
            bar,
            Node::row_along(0, Along::Between, Bias::START, said).outside(vec![Modifier::FillMaxWidth]),
        ],
    );
    let shakes = if t >= film::CHAOS_AT { rnd((t * 20.0).floor() as i32, 77) - 0.5 } else { 0.0 };
    let boxed = move |canvas: &Canvas, r: Rect| ink::breach_box(canvas, area(r), px);
    let (across, down) = (kit.px(14.0), kit.px(10.0));
    let own = column.outside(vec![
        Modifier::Padding(0, kotlin_round(stage.h * stage.pick(0.07, 0.09)), 0, 0),
        Modifier::Width(stage.wide(kit, 0.88, 0.46, 520.0)),
        thrown(shakes * stage.pick(14.0, 30.0) * px),
        Modifier::Draw(Painter::unknown(Rc::new(boxed))),
        Modifier::Padding(across, down, across, down),
    ]);
    Node::stack((Bias::CENTER, Bias::START), vec![own]).with(Modifier::FillMaxSize)
}

/// Chessy: centre stage with her aura, then pushed into the corner by Ai's sweep and held there in its frame.
fn her_own(kit: &Kit, her: &LiveChessy, all: &Rc<Assets>, stage: Stage, t: f32) -> Node {
    let draws = her.paints(all);
    let all = all.clone();
    let (colours, px) = (kit.colors, kit.density);
    let (x, y, scale) = stage.her(t);
    let side = kotlin_round(stage.side());
    let wide = side as f32;
    let alpha = if film::flicker(t) { 0.2 } else { film::arrive(t) };
    let own = Rect { x: 0, y: 0, width: side, height: side };
    let paint = move |canvas: &Canvas, _: Rect| {
        let saved = canvas.save();
        let middle = wide / 2.0;
        canvas.translate((x + middle, y + middle)).scale((scale, scale)).translate((-middle, -middle));
        if alpha < 1.0 {
            canvas.save_layer_alpha_f(sized(0.0, 0.0, wide, wide), alpha);
        }
        let picture = all.put_down_at(scale, || {
            recorded(wide, |canvas| super::ink::aura(canvas, (wide, wide), t, &|canvas: &Canvas| draws(canvas, own)))
        });
        if let Some(picture) = picture {
            ink::contained(&Pen { canvas, colours, px }, wide, t, &picture);
        }
        canvas.restore_to_count(saved);
    };
    // Read where she stands.
    let small = kotlin_round(wide * scale);
    let at = |v: f32| kotlin_round(v + (wide - wide * scale) / 2.0);
    let read = Node::space().outside(vec![
        Modifier::Width(small),
        Modifier::Height(small),
        Modifier::Describes(CHESSY_NAME.to_string()),
    ]);
    Node::place(vec![(at(x), at(y))], vec![read])
        .outside(vec![Modifier::Draw(Painter::unknown(Rc::new(paint))), Modifier::FillMaxSize])
}

/// A line of hers in her own box, beside her, or above and under her on a tall window.
fn line_of_hers(kit: &Kit, line: &film::Line, stage: Stage, t: f32) -> Node {
    let place = if stage.tall { line.tall } else { line.wide };
    let most = film::max_box_share(stage.tall, place.side == Place::CENTRE) * stage.w;
    let slot = (t * 12.0).floor() as i32;
    let shakes = if rnd(slot, line.at as i32) < 0.1 { (rnd(slot, 3) - 0.5) * 8.0 } else { 0.0 };
    let said = Said {
        line: line.text.to_string(),
        typed: film::typed(line, t),
        name: CHESSY_NAME.to_string(),
        leans: (line.tilt, shakes),
        caret: (t * 2.0) as i32 % 2 == 0,
        size: 17.0,
    };
    let node = say(kit, said).outside(vec![Modifier::WidthIn(0, most as i32)]);
    let wide = measure(&node, Constraints::up_to(stage.w as i32, INFINITY)).bounds.width as f32;
    let x = match place.side {
        Place::LEFT => place.inset / 100.0 * stage.w,
        Place::RIGHT => stage.w - place.inset / 100.0 * stage.w - wide,
        _ => ((stage.w - wide) / 2.0).trunc(),
    };
    let corner = (x as i32, (place.top / 100.0 * stage.h) as i32);
    Node::place(vec![corner], vec![node])
        .outside(vec![Modifier::Alpha(film::line_alpha(line, t)), Modifier::FillMaxSize])
}

/// Ai's restore: paper and ink, the one calm thing on the window.
fn restore(kit: &Kit, name: &str, stage: Stage, t: f32) -> Node {
    let (ink_of, px) = (kit.colors.ink, kit.density);
    let share = film::restored(t) / 100.0;
    let bar = move |canvas: &Canvas, r: Rect| ink::restore_bar(canvas, area(r), ink_of, (px, share));
    let bar = Node::space().outside(vec![
        Modifier::FillMaxWidth,
        Modifier::Height(kit.px(10.0)),
        Modifier::Draw(Painter::unknown(Rc::new(bar))),
    ]);
    let done = format!("{}%", film::restored(t) as i32);
    let label = |words: &str, lines| kit.nu_text(words, Role::Label, ink_of, lines, TextAlign::Left);
    let said = vec![label(film::restore_step(t), None), label(&done, None)];
    let column = Node::column(
        kit.px(6.0),
        Bias::START,
        vec![
            label(&format!("{name} \u{b7} System restore"), Some(1)),
            bar,
            Node::row_along(0, Along::Between, Bias::START, said).outside(vec![Modifier::FillMaxWidth]),
        ],
    );
    let alpha = if t > film::AI_ON {
        1.0 - smooth(film::AI_ON, film::AI_ON + 0.3, t)
    } else {
        smooth(film::RESTORE_AT, film::RESTORE_AT + 0.3, t)
    };
    let shakes = if film::knocked_back(t) { rnd((t * 20.0).floor() as i32, 78) - 0.5 } else { 0.0 };
    let (across, down) = (kit.px(14.0), kit.px(10.0));
    let own = column.outside(vec![
        Modifier::Padding(0, 0, 0, kotlin_round(stage.h * stage.pick(0.04, 0.05))),
        Modifier::Width(stage.wide(kit, 0.84, 0.44, 500.0)),
        thrown(shakes * 24.0 * px),
        Modifier::Alpha(alpha),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        edge(kit, 2.0),
        Modifier::Padding(across, down, across, down),
    ]);
    Node::stack((Bias::CENTER, Bias::END), vec![own]).with(Modifier::FillMaxSize)
}

/// Ai's words, all of them laid out from the first and only what is typed seen, so the box never grows.
fn typed(kit: &Kit, t: f32) -> Node {
    let whole: String = film::AI_LINES.iter().map(|(_, words)| *words).collect();
    let mut runs = Vec::new();
    let mut at = 0;
    for (start, words) in film::AI_LINES {
        let seen = ((t - start) * film::AI_TYPE_RATE).floor().max(0.0) as usize;
        let to = words.char_indices().nth(seen).map_or(words.len(), |(byte, _)| byte);
        runs.push(at + to);
        at += words.len();
    }
    // One after another: nothing of a line is typed before the last of the one before it.
    let to = runs.into_iter().zip(starts()).rev().find(|(to, start)| to > start).map_or(0, |(to, _)| to);
    let of = Words {
        fonts: kit.fonts.clone(),
        role: neue_kit::tokens::tokens().types.text.clone(),
        colour: kit.colors.ink,
        density: kit.sp(Role::Text),
        raster: kit.raster,
        text: whole.clone(),
        align: TextAlign::Left,
        max_lines: None,
        composing: None,
        caret: None,
        field: false,
        least: None,
        chosen: None,
        struck: false,
        spans: Vec::new(),
        first: 0,
    };
    let built = move |room: Constraints| {
        let mut laid = of.typed_to(to);
        laid.layout(room.max_width as f32);
        let wide = text::asked(&laid).min(room.max_width as f32);
        laid.layout(wide);
        let high = laid.height().ceil() as i32;
        let nudge = of.nudge();
        let draws = move |canvas: &Canvas, r: Rect| laid.paint(canvas, (r.x as f32 + nudge, r.y as f32));
        Node::space().outside(vec![
            Modifier::Width(wide as i32),
            Modifier::Height(high),
            Modifier::Draw(Painter::unknown(Rc::new(draws))),
        ])
    };
    Node::build((Bias::START, Bias::START), built).outside(vec![Modifier::Says(whole)])
}

/// Where each of Ai's lines starts in the whole of them, in bytes.
fn starts() -> Vec<usize> {
    let long = film::AI_LINES.iter().scan(0, |at, (_, words)| Some(std::mem::replace(at, *at + words.len())));
    long.collect()
}

/// Always there: Skip, until Ai is back, and the sound, in the window's corner.
fn corner(kit: &Kit, skips: bool, sound: bool) -> Node {
    let style = ActionStyle { toggled: Some(sound), ..ActionStyle::default() };
    let heard = kit.action(if sound { "Sound on" } else { "Sound off" }, style).pressing(Press::new(SOUND));
    let skip = skips.then(|| kit.action("Skip", ActionStyle::default()).pressing(Press::new(SKIP)));
    let row = Node::row(kit.px(6.0), Bias::START, skip.into_iter().chain([heard]).collect());
    let round = kit.px(12.0);
    let own = row.outside(vec![Modifier::Padding(round, round, round, round)]);
    Node::stack((Bias::END, Bias::START), vec![own]).with(Modifier::FillMaxSize)
}
