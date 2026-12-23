//! R7.8a's lanes for Ai's face, in the shapes `ParityFace.kt` wrote Kotlin's answers: `traced-art`, `avatar-faces`,
//! `avatar-rig` and `avatar-mood`.

use neue_core::ai::avatar::ai_mood::{self, AiSignals, MoodTracker};
use neue_core::ai::avatar::avatar_geometry::{self as geometry, EYE_L, EYE_R};
use neue_core::ai::avatar::avatar_marks::{self as marks, MarkShape, View};
use neue_core::ai::avatar::avatar_play::{self, AvatarPlay, Reaction};
use neue_core::ai::avatar::avatar_rig::{self, AvatarFrame, AvatarRig, MarkList};
use neue_core::ai::avatar::expression::{BodyPose, Expression, Pose};
use neue_core::ai::avatar::eye_shape::{self, EyeGlyph, EyePose, Oval};
use neue_core::ai::chessy::chessy_ears;
use neue_core::kotlin::{double_to_string as dec, float_to_string as flo};
use serde_json::{Value, json};

use crate::input::text;
use crate::world_desk::{int, name, of, opt, or_null, real, sha, steps, words};

/// Floats as Kotlin writes them, a space between.
pub(crate) fn floats(xs: &[f32]) -> String {
    xs.iter().map(|x| flo(*x)).collect::<Vec<_>>().join(" ")
}

/// Decimals as Kotlin writes them, a space between.
pub(crate) fn decimals(xs: &[f64]) -> String {
    xs.iter().map(|x| dec(*x)).collect::<Vec<_>>().join(" ")
}

pub(crate) fn float(w: &str) -> f32 {
    w.parse().expect("a float")
}

pub(crate) fn face(w: &str) -> Expression {
    of(&Expression::ENTRIES, w)
}

/// Named constants of a module, each as Kotlin writes a float.
macro_rules! float_constants {
    ($module:ident: $($name:ident),+ $(,)?) => {
        serde_json::Value::Object(
            [$((stringify!($name), neue_core::kotlin::float_to_string($module::$name))),+]
                .into_iter()
                .map(|(name, value)| (name.to_string(), serde_json::Value::String(value)))
                .collect(),
        )
    };
}
pub(crate) use float_constants;

/// Two answers' keys in one.
pub(crate) fn with(mut a: Value, b: Value) -> Value {
    let (Some(all), Value::Object(more)) = (a.as_object_mut(), b) else { panic!("two objects") };
    all.extend(more);
    a
}

/// `traced-art`.
pub fn traced_art(input: &Value) -> Value {
    if text(input, "op") == "ears" {
        let height = flo(chessy_ears::HEIGHT);
        return json!({ "HEIGHT": height, "LEFT": floats(chessy_ears::LEFT), "RIGHT": floats(chessy_ears::RIGHT) });
    }
    let oval = |o: &Oval| floats(&[o.cx, o.cy, o.rx, o.ry, o.tilt]);
    let eye = |e: &eye_shape::EyeBase| floats(&[e.cx, e.cy, e.rx, e.ry, e.tilt, e.n]);
    let veins = geometry::VEINS
        .iter()
        .map(|v| json!({ "name": v.name, "path": floats(v.path), "width": flo(v.width), "closed": v.closed }));
    with(
        float_constants!(geometry: WIDTH, HEIGHT, PIVOT_X, PIVOT_Y, RING_X, RING_Y, RING_TILT, RING_DEPTH),
        json!({
            "body": floats(geometry::BODY),
            "veins": veins.collect::<Vec<_>>(),
            "cheeks": geometry::CHEEKS.iter().map(oval).collect::<Vec<_>>(),
            "eyeL": eye(&geometry::EYE_L),
            "eyeR": eye(&geometry::EYE_R),
        }),
    )
}

const GLYPHS: [EyeGlyph; 4] = [EyeGlyph::ChevronRight, EyeGlyph::ChevronLeft, EyeGlyph::T, EyeGlyph::Heart];

fn eye(e: &EyePose) -> String {
    let own = [e.rx, e.ry, e.n, e.tilt, e.lid_top, e.slant, e.tcurve, e.lid_bot, e.curve, e.dx, e.dy];
    format!("{} {}", floats(&own), or_null(e.glyph.map(|g| name(&g))))
}

fn body(b: &BodyPose) -> String {
    floats(&[
        b.bx, b.by, b.rot, b.sx, b.sy, b.vein, b.comet, b.zzz, b.spark, b.dots, b.excl, b.quest, b.note, b.sweat,
        b.anger, b.blush, b.tears, b.bubble, b.starpop, b.hearts,
    ])
}

fn pose(p: &Pose) -> String {
    format!("{}|{}|{}|{}", eye(&p.l), eye(&p.r), body(&p.b), p.no_gaze)
}

fn eye_of(w: &[&str]) -> EyePose {
    let f = |i: usize| float(w[i]);
    EyePose {
        rx: f(0),
        ry: f(1),
        n: f(2),
        tilt: f(3),
        lid_top: f(4),
        slant: f(5),
        tcurve: f(6),
        lid_bot: f(7),
        curve: f(8),
        dx: f(9),
        dy: f(10),
        glyph: opt(w[11]).map(|g| of(&GLYPHS, g)),
    }
}

/// A digest of an answer, but for one in `every`, the `at`th, which is whole.
pub(crate) fn now_and_then(i: usize, every: usize, at: usize, said: String) -> String {
    if i % every == at { said } else { sha(&said) }
}

/// `avatar-faces`.
pub fn avatar_faces(input: &Value) -> Value {
    match text(input, "op") {
        "faces" => {
            let of = |e: &Expression| {
                let (blinks, gazes) = (e.blinks(), e.gazes());
                format!("{}|{}|{}|{}|{blinks}|{gazes}|{}", name(e), e.id(), e.title(), e.kaomoji(), flo(e.lean()))
            };
            let by_id = |id: &&str| or_null(Expression::by_id(id).map(|e| name(&e)));
            json!({
                "faces": Expression::ENTRIES.iter().map(of).collect::<Vec<_>>(),
                "byId": words(input, "ids").iter().map(by_id).collect::<Vec<_>>(),
            })
        }
        "poses" => {
            let e = face(text(input, "face"));
            let at = words(input, "at");
            let one = |(i, t): (usize, &&str)| now_and_then(i, 25, 7, pose(&e.pose(Some(float(t)))));
            json!({ "still": pose(&e.pose(None)), "poses": at.iter().enumerate().map(one).collect::<Vec<_>>() })
        }
        "target" => {
            let one = |(i, w): (usize, &Vec<&str>)| {
                let base = if w[12] == "L" { &EYE_L } else { &EYE_R };
                let (out, at) = eye_shape::target(&eye_of(w), base, float(w[13]));
                format!("{} {}", floats(&[at.cx, at.cy, at.tilt, at.open]), now_and_then(i, 40, 3, floats(&out)))
            };
            steps(input, "eyes").iter().enumerate().map(one).collect()
        }
        "ease" => {
            let one = |w: &Vec<&str>| {
                let mut e = eye_of(w);
                e.ease(&eye_of(&w[12..]), float(w[24]));
                eye(&e)
            };
            steps(input, "eyes").iter().map(one).collect()
        }
        "glyphs" => GLYPHS.iter().map(|g| floats(eye_shape::glyph(*g))).collect(),
        "resample" => {
            let one = |w: &Vec<&str>| {
                let points: Vec<(f64, f64)> = w.chunks(2).map(|p| (real(p[0]), real(p[1]))).collect();
                floats(&eye_shape::resample(&points))
            };
            steps(input, "shapes").iter().map(one).collect()
        }
        "marks" => {
            let one = |m: &MarkShape| {
                let parts: Vec<String> = m.parts().iter().map(|p| format!("{}~{}", p.d, flo(p.stroke))).collect();
                format!("{} {} {}", name(m), name(&m.ink()), parts.join(";"))
            };
            MarkShape::ENTRIES.iter().map(one).collect()
        }
        _ => {
            let view = |v: View| floats(&[v.x, v.y, v.size]);
            let at = |(x, y): (f32, f32)| floats(&[x, y]);
            let numbers = float_constants!(
                marks: COMET_X, COMET_Y, COMET_RX, COMET_RY, COMET_ROT, COMET_PERIOD, MARK_X, MARK_Y, NOTE_X, NOTE_Y,
                SWEAT_X, SWEAT_Y, STAR_FROM_X, STAR_FROM_Y, STAR_TO_X, STAR_TO_Y,
            );
            with(
                numbers,
                json!({
                    "full": view(marks::FULL),
                    "glyph": view(marks::GLYPH),
                    "sparks": marks::sparks().iter().map(|s| floats(s)).collect::<Vec<_>>(),
                    "dots": marks::DOTS.map(at),
                    "blushL": at(marks::BLUSH_L),
                    "blushR": at(marks::BLUSH_R),
                    "hearts": marks::HEARTS.map(at),
                    "mouth": at(marks::mouth()),
                }),
            )
        }
    }
}

/// A run of marks.
pub(crate) fn marked(m: &MarkList) -> String {
    let one = |m: &avatar_rig::Mark| format!("{} {}", name(&m.shape), floats(&[m.x, m.y, m.rot, m.scale, m.alpha]));
    m.marks().iter().map(one).collect::<Vec<_>>().join(";")
}

fn framed(f: &AvatarFrame) -> String {
    let own = floats(&[f.bx, f.by, f.rot, f.sx, f.sy, f.stroke_l, f.stroke_r, f.veins]);
    format!("{own}|{}|{}|{}|{}", marked(&f.behind), marked(&f.fx), marked(&f.front), marked(&f.top))
}

/// `avatar-rig`.
pub fn avatar_rig(input: &Value) -> Value {
    if text(input, "op") == "constants" {
        let borders = |u: &&str| {
            let (a, b, c) = avatar_rig::borders(float(u));
            floats(&[a, b, c])
        };
        return with(
            float_constants!(
                avatar_rig: K, TAU_EYE, TAU_MOVE, TAU_FADE, BLINK_DURATION, BLINK_MIN, BLINK_MAX, BLINK_DOUBLE,
                BLINK_SQUASH, GAZE_X, GAZE_Y, GAZE_LEAN, GAZE_SHIFT, GAZE_STALE, GAZE_DRIFT_MIN, GAZE_DRIFT_MAX,
                GLYPH_EYES, FACE_SETTLE, TURN_SETTLE, BLINK_LEAD, GLYPH_BELOW_DP,
            ),
            json!({
                "CALM": avatar_rig::CALM.iter().map(name).collect::<Vec<_>>(),
                "borders": words(input, "u").iter().map(borders).collect::<Vec<_>>(),
            }),
        );
    }
    let own = words(input, "rig");
    let mut rig = AvatarRig::new(own[0] == "true", int(own[1]), own[2] == "true");
    let mut seen = Vec::new();
    for (i, w) in steps(input, "steps").iter().enumerate() {
        seen.push(match w[0] {
            "show" => {
                rig.show(face(w[1]));
                format!("{} {}", name(&rig.expression()), flo(rig.worn()))
            }
            "still" => {
                rig.still = w[1] == "true";
                rig.still.to_string()
            }
            _ => {
                let f = rig.step(float(w[1]), float(w[2]), float(w[3]), float(w[4]));
                let whole = framed(f);
                let said =
                    if i % 45 == 20 { whole } else { sha(&format!("{whole}{}{}", floats(&f.eye_l), floats(&f.eye_r))) };
                let at = floats(&[rig.blink_shut(), rig.worn(), rig.clock()]);
                format!("{} {} {at} {said}", rig.lively(), rig.blink_near())
            }
        });
    }
    let f = rig.frame();
    json!({ "seen": seen, "eyes": format!("{} {}", floats(&f.eye_l), floats(&f.eye_r)) })
}

fn answer(r: Option<Reaction>) -> String {
    or_null(r.map(|r| format!("{}|{}|{}", name(&r.face), dec(r.seconds), r.line)))
}

fn signals(w: &[&str]) -> AiSignals {
    let on: Vec<bool> = w[1].chars().map(|c| c == 'x').collect();
    AiSignals {
        running: on[0],
        streaming: on[1],
        tool: opt(w[2]).map(str::to_string),
        waiting: on[2],
        problem: opt(w[3]).map(str::to_string),
        drafting: on[3],
        tuning: on[4],
        studying: on[5],
        hearing: on[6],
        aloud: on[7],
    }
}

/// `avatar-mood`.
pub fn avatar_mood(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => {
            let mood = [
                ai_mood::FOUND,
                ai_mood::DONE,
                ai_mood::SAD,
                ai_mood::SHY,
                ai_mood::PROBLEM,
                ai_mood::WAKING,
                ai_mood::SLEEP_AFTER,
                ai_mood::MAX_EXPRESS,
            ];
            let play = format!(
                "{} {} {} {} {} {} {} {} {}",
                avatar_play::POKES,
                dec(avatar_play::POKE_WINDOW),
                dec(avatar_play::HOLD),
                dec(avatar_play::HOLD_LONGER),
                dec(avatar_play::STROKE_GAP),
                avatar_play::PET_TURNS,
                flo(avatar_play::PET_TRAVEL),
                dec(avatar_play::PET_EVERY),
                dec(avatar_play::DWELL)
            );
            json!({
                "mood": decimals(&mood),
                "reading": ai_mood::READING,
                "finding": ai_mood::FINDING,
                "expressible": ai_mood::EXPRESSIBLE.iter().map(name).collect::<Vec<_>>(),
                "play": play,
                "taps": avatar_play::TAPS.map(|r| answer(Some(r))),
            })
        }
        "words" => {
            let one = |w: &&str| format!("{} {}", ai_mood::is_thanks(w), ai_mood::is_limit(w));
            words(input, "said").iter().map(one).collect()
        }
        "moods" => {
            let mut t = MoodTracker::default();
            let mut one = |w: &Vec<&str>| {
                let mut seen = "-".to_string();
                match w[0] {
                    "moment" => t.moment(face(w[1]), real(w[2]), real(w[3])),
                    "express" => t.express(face(w[1]), real(w[2]), real(w[3])),
                    "found" => t.found(real(w[1])),
                    "done" => t.done(real(w[1])),
                    "stopped" => t.stopped(real(w[1])),
                    "thanked" => t.thanked(real(w[1])),
                    _ => seen = name(&t.at(&signals(w), real(w[4]), real(w[5]))),
                }
                format!("{seen} {}", t.sleeping())
            };
            steps(input, "steps").iter().map(&mut one).collect()
        }
        _ => {
            let mut p = AvatarPlay::default();
            let mut one = |w: &Vec<&str>| {
                answer(match w[0] {
                    "tap" => Some(p.tap(real(w[1]), w[2] == "true")),
                    "double" => Some(p.double_tap()),
                    "hold" => Some(p.hold(w[1] == "true")),
                    "dwell" => p.dwell(real(w[1])),
                    _ => p.stroke(float(w[1]), real(w[2]), w[3] == "true"),
                })
            };
            steps(input, "steps").iter().map(&mut one).collect()
        }
    }
}
