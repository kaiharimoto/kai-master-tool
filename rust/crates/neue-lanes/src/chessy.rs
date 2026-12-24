//! R7.8a's lanes for Chessy, in the shapes `ParityChessy.kt` wrote Kotlin's answers: `chessy-rig`, `chessy-speech`,
//! `chessy-pack`, `chessy-warp`, `chessy-moods`, `chessy-words` and `chessy-crew`.

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy::{self, SlashCommand};
use neue_core::ai::chessy::chessy_crew::{self, Rect};
use neue_core::ai::chessy::chessy_lids;
use neue_core::ai::chessy::chessy_line;
use neue_core::ai::chessy::chessy_mood::{self, ChessyMarks, ChessyMood};
use neue_core::ai::chessy::chessy_mood_blend::{self, ChessyMoodBlend};
use neue_core::ai::chessy::chessy_pack::{self, ChessyPack, ChessyParts, HalfLid};
use neue_core::ai::chessy::chessy_rig::{self, ChessyFrame, ChessyRig, Moment, SpeechAt, SwingGroup};
use neue_core::ai::chessy::chessy_type;
use neue_core::ai::chessy::chessy_voice;
use neue_core::ai::chessy::chessy_warp;
use neue_core::ai::chessy::speech_text::{self, SpeechText};
use neue_core::json::{self, Element};
use neue_core::kotlin::{float_to_string as flo, length};
use neue_core::kotlinx::{self, Config, Failure, Typed};
use neue_core::stored::generated::AiPrefs;
use neue_parity::sha256_hex;
use serde_json::{Value, json};

use crate::face::{by_tens, face, float, float_constants, floats, marked, now_and_then, script, with};
use crate::input::{flag, text};
use crate::world_desk::{int, long, many, name, opt, or_null, sha, steps, words};

/// A long text by its SHA-256 and its length.
pub(crate) fn held(t: &str) -> String {
    format!("{} {}", sha256_hex(t.as_bytes()), length(t))
}

fn at(s: SpeechAt) -> String {
    format!("{} {} {}", flo(s.open), s.stress, flo(s.u))
}

fn framed(f: &ChessyFrame) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {} {} {}",
        floats(&[f.yaw(), f.pitch()]),
        floats(&f.turns()),
        floats(&[f.roll, f.bob]),
        floats(&f.swing_x),
        floats(&f.swing_y),
        floats(&[f.ear_l, f.ear_r]),
        f.blink,
        flo(f.blink_open),
        name(&f.mouth),
        flo(f.rim_mix),
        f.lively
    )
}

/// `chessy-rig`.
pub fn chessy_rig(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => {
            let swing = |g: &SwingGroup| {
                let s = g.swing();
                format!("{} {} {} {}", name(g), g.ordinal(), floats(&[s.k, s.c, s.g, s.max_x, s.max_y]), s.angle)
            };
            with(
                float_constants!(
                    chessy_rig::LIVELY_TURN,
                    chessy_rig::MAX_STEP,
                    chessy_rig::PIECE,
                    chessy_rig::LIVELY_SWAY,
                    chessy_rig::YAW,
                    chessy_rig::PITCH,
                    chessy_rig::ROLL,
                    chessy_rig::HEAD_W,
                    chessy_rig::HEAD_Z,
                    chessy_rig::ROLL_DRIFT,
                    chessy_rig::ROLL_NOD,
                    chessy_rig::GLANCE_X,
                    chessy_rig::GLANCE_Y,
                    chessy_rig::GLANCE_MIN,
                    chessy_rig::GLANCE_SPAN,
                    chessy_rig::GLANCE_GLIDE,
                    chessy_rig::BREATH,
                    chessy_rig::BLINK_CLOSE,
                    chessy_rig::BLINK_HOLD_MIN,
                    chessy_rig::BLINK_HOLD_MAX,
                    chessy_rig::BLINK_OPEN,
                    chessy_rig::BLINK_MEDIAN,
                    chessy_rig::BLINK_SPREAD,
                    chessy_rig::GAP_MIN,
                    chessy_rig::GAP_MAX,
                    chessy_rig::TALK_BLINKS,
                    chessy_rig::GLANCE_BLINK,
                    chessy_rig::P_GLANCE_BLINK,
                    chessy_rig::BLINK_REST,
                    chessy_rig::DOUBLE,
                    chessy_rig::DOUBLE_MIN,
                    chessy_rig::DOUBLE_SPAN,
                    chessy_rig::EAR_FLICK,
                    chessy_rig::EAR_LAG,
                    chessy_rig::EAR_HOP,
                    chessy_rig::BODY_LAG,
                    chessy_rig::BODY_ANGLE,
                    chessy_rig::CARRY_SHARE,
                    chessy_rig::BOW_THROW
                ),
                json!({
                    "swings": SwingGroup::ENTRIES.iter().map(swing).collect::<Vec<_>>(),
                    "speech": flo(chessy_rig::speech_length()),
                }),
            )
        }
        "curves" => {
            let blink = |w: &Vec<&str>| flo(chessy_rig::blink_curve(float(w[0]), float(w[1])));
            let breath = |u: &&str| flo(chessy_rig::breath_curve(float(u)));
            let speech = |ms: &&str| at(chessy_rig::speech_at(float(ms)));
            json!({
                "blink": steps(input, "blink").iter().map(blink).collect::<Vec<_>>(),
                "breath": words(input, "breath").iter().map(breath).collect::<Vec<_>>(),
                "speech": words(input, "speech").iter().map(speech).collect::<Vec<_>>(),
            })
        }
        _ => rig_run(input),
    }
}

fn rig_run(input: &Value) -> Value {
    let own = words(input, "rig");
    let mut rig = ChessyRig::new(int(own[0]), own[1] == "true", float(own[2]));
    let mut said = (own[3] == "true").then(SpeechText::default);
    let mut fed = String::new();
    let (mut seen, mut whole) = (Vec::new(), Vec::new());
    // What is asked of her, from the last `now` that changed it.
    let mut now = ["-"; 12];
    for w in script(input, "steps") {
        if w[0] == "now" {
            for (at, said) in w[1..].iter().map(|c| c.split_once('=').expect("a place and what is there")) {
                now[at.parse::<usize>().expect("a place")] = said;
            }
            continue;
        }
        let i = seen.len();
        let f = |k: usize| float(w[k]);
        let n = |k: usize| float(now[k]);
        match w[0] {
            "twitch" => rig.twitch(int(w[1])),
            "blink" => rig.blink_now(),
            "ring" => rig.ring(f(1)),
            "carry" => rig.carry(f(1), f(2)),
            "feed" => {
                fed += &"Seven cards, and then another. ".repeat(w[1].parse().expect("a count"));
                said.as_mut().expect("words").feed(&fed);
            }
            _ => {
                let m = Moment {
                    aim: opt(now[0]).map(|x| (float(x), n(1))),
                    talking: now[2] == "true",
                    blinks: now[3] == "true",
                    blink_rate: n(4),
                    rest_x: n(5),
                    rest_y: n(6),
                    breath_period: n(7),
                    breath_depth: n(8),
                    body_x: n(9),
                    body_y: n(10),
                    aim_lively: now[11] == "true",
                };
                let f = rig.step(f(1), &m, said.as_mut());
                let all = framed(f);
                seen.push(format!("{} {} {} {all}", f.lively, f.blink, name(&f.mouth)));
                if i % 60 == 30 {
                    whole.push(all);
                }
                continue;
            }
        }
        seen.push(String::new());
    }
    json!({ "seen": by_tens(&seen), "whole": whole, "end": framed(rig.frame()) })
}

/// `chessy-speech`.
pub fn chessy_speech(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => with(
            float_constants!(
                speech_text::SYLLABLE,
                speech_text::WORD_GAP,
                speech_text::PAUSE_COMMA,
                speech_text::PAUSE_STOP,
                speech_text::PAUSE_LINE,
                speech_text::LAG,
                speech_text::HURRY
            ),
            json!({ "SILENT": at(speech_text::SILENT) }),
        ),
        "syllables" => words(input, "said").iter().map(|w| speech_text::syllables_of(w).to_string()).collect(),
        _ => {
            let mut s = SpeechText::default();
            let mut one = |w: &Vec<&str>| {
                if w[0] == "feed" {
                    s.feed(w[1]);
                    return flo(s.behind());
                }
                for _ in 0..int(w[2]) {
                    s.advance(float(w[1]));
                }
                format!("{} {}", at(s.now()), flo(s.behind()))
            };
            steps(input, "steps").iter().map(&mut one).collect()
        }
    }
}

const LENIENT: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// A document as read, written whole and as a plain `Json` writes it, with the files it names.
fn read<T: Typed>(read: Result<T, Failure>, files: impl Fn(&T) -> Vec<&str>) -> Value {
    let Ok(v) = read else { return json!("threw") };
    let every = Config { encode_defaults: true, ..LENIENT };
    let written = |config: &Config| kotlinx::encode(&v, config).expect("it writes");
    json!({ "written": written(&every), "sparse": written(&Config::DEFAULT), "files": files(&v) })
}

/// `chessy-pack`.
pub fn chessy_pack(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => with(
            float_constants!(chessy_lids::FADE_BELOW, chessy_lids::OPEN_FROM, chessy_lids::PUPIL_GAP),
            json!({ "DIR": chessy_pack::DIR }),
        ),
        "pack" => read(ChessyPack::read(text(input, "text")), ChessyPack::files),
        "parts" => read(ChessyParts::read(text(input, "text")), ChessyParts::files),
        "asked" => {
            let pack = ChessyPack::read(text(input, "pack")).expect("a pack");
            let parts = ChessyParts::read(text(input, "parts")).expect("her parts");
            let layer = |id: &&str| or_null(pack.layer(id).map(|l| flo(l.z)));
            let lid = |w: &Vec<&str>| or_null(parts.half_lid(w[0], w[1]).map(|h| h.x0));
            json!({
                "layers": words(input, "layers").iter().map(layer).collect::<Vec<_>>(),
                "lids": steps(input, "lids").iter().map(lid).collect::<Vec<_>>(),
            })
        }
        _ => {
            let h: HalfLid = kotlinx::decode(text(input, "lid"), &LENIENT).expect("a lid");
            let one = |w: &Vec<&str>| {
                let (x, o) = (float(w[0]), float(w[1]));
                let of = [
                    chessy_lids::drop(&h, x, o),
                    chessy_lids::cut(&h, x, o),
                    chessy_lids::push(&h, o),
                    chessy_lids::lid_fade(o),
                ];
                format!("{} {}", floats(&of), chessy_lids::drawn(o))
            };
            steps(input, "at").iter().map(one).collect()
        }
    }
}

/// `chessy-warp`.
pub fn chessy_warp(input: &Value) -> Value {
    if text(input, "op") == "tables" {
        let one = |id: &&str| {
            let bob = or_null(chessy_warp::bob_of(id).map(flo));
            let group = or_null(chessy_warp::group_of(id).map(|g| name(&g)));
            format!("{bob} {group} {}", or_null(chessy_warp::clipped_to(id)))
        };
        let tables: Vec<String> = words(input, "ids").iter().map(one).collect();
        return json!({ "GROW": flo(chessy_warp::GROW), "tables": tables });
    }
    let pack = ChessyPack::read(text(input, "pack")).expect("a pack");
    let v: Vec<f32> = words(input, "frame").into_iter().map(float).collect();
    let mut f = ChessyFrame::default();
    f.set_yaw(v[0]);
    f.set_pitch(v[1]);
    f.roll = v[2];
    f.bob = v[3];
    f.swing_x.copy_from_slice(&v[4..12]);
    f.swing_y.copy_from_slice(&v[12..20]);
    f.ear_l = v[20];
    f.ear_r = v[21];
    let points: Vec<(f32, f32)> = steps(input, "points").iter().map(|w| (float(w[0]), float(w[1]))).collect();
    let neck = words(input, "neck");
    let neck = (float(neck[0]), float(neck[1]));
    let one = |w: &Vec<&str>| {
        let (id, face) = (w[0], w[1]);
        let pic = pack.layer(id).and_then(|l| l.pic.as_ref()).filter(|_| w[2] == "true");
        let Ok(mut p) = chessy_warp::pose(&pack, id, pic, &f, face) else { return "threw".to_string() };
        if id == "face" {
            (p.size_x, p.size_k, p.size_dy) = (633.5, 0.89, -5.0);
        }
        let landed: Vec<f32> = points
            .iter()
            .flat_map(|at| <[f32; 2]>::from(chessy_warp::place(*at, &p, &f, &pack.sphere, neck)))
            .collect();
        let landed = floats(&landed);
        let landed = if id == "bow-lo" || id == "bell" { landed } else { sha(&landed) };
        let own = [p.ax, p.ay, p.swing_x, p.swing_y, p.root_start, p.root_len, p.rot, p.rcx, p.rcy, p.bob_share];
        format!("{} {} {}|{landed}", flo(p.off), p.rigid, floats(&own))
    };
    let shade = |(x, y): &(f32, f32)| flo(chessy_warp::shade(*x, *y, &f, &pack.sphere));
    json!({
        "layers": steps(input, "layers").iter().map(one).collect::<Vec<_>>(),
        "shade": points.iter().map(shade).collect::<Vec<_>>(),
    })
}

fn mood(m: &ChessyMood) -> String {
    [
        name(&m.eye_l),
        name(&m.eye_r),
        name(&m.lips),
        m.brows.to_string(),
        floats(&[m.brow_tilt, m.brow_lift_l, m.brow_lift_r, m.ears]),
        m.follows.to_string(),
        floats(&[m.rest_x, m.rest_y, m.blink_rate, m.breath_period, m.breath_depth, m.open_l, m.open_r]),
        m.blinks().to_string(),
        m.lid_of(m.eye_l).to_string(),
        m.lid_of(m.eye_r).to_string(),
        chessy::face_of_mood(m).to_string(),
    ]
    .join(" ")
}

/// `chessy-moods`.
pub fn chessy_moods(input: &Value) -> Value {
    match text(input, "op") {
        "eyes" => {
            use chessy_mood::{ChessyEye, ChessyLips};
            const EYES: [ChessyEye; 4] = [ChessyEye::Sly, ChessyEye::Wide, ChessyEye::Shut, ChessyEye::Closed];
            const LIPS: [ChessyLips; 5] =
                [ChessyLips::Grin, ChessyLips::Fangs, ChessyLips::Tongue, ChessyLips::Smile, ChessyLips::Frown];
            let all = EYES.iter().flat_map(|l| EYES.iter().flat_map(move |r| LIPS.iter().map(move |m| (*l, *r, *m))));
            let one = |(eye_l, eye_r, lips): (ChessyEye, ChessyEye, ChessyLips)| {
                let m = ChessyMood { eye_l, eye_r, lips, ..ChessyMood::of(Expression::Idle) };
                let own = format!("{} {} {}", name(&eye_l), name(&eye_r), name(&lips));
                format!("{own} {} {}", chessy::face_of_mood(&m), m.blinks())
            };
            all.map(one).collect()
        }
        "moods" => Expression::ENTRIES.iter().map(|e| mood(&ChessyMood::of(*e))).collect(),
        "constants" => {
            let points = [
                chessy_mood::EYE_L,
                chessy_mood::EYE_R,
                chessy_mood::BLUSH_L,
                chessy_mood::BLUSH_R,
                chessy_mood::STAR_FROM,
                chessy_mood::STAR_TO,
            ]
            .into_iter()
            .chain(chessy_mood::DOTS)
            .chain(chessy_mood::HEARTS);
            let own = float_constants!(
                chessy_mood::UNIT,
                chessy_mood::MOUTH_X,
                chessy_mood::MOUTH_Y,
                chessy_mood::MARK_X,
                chessy_mood::MARK_Y,
                chessy_mood::NOTE_X,
                chessy_mood::NOTE_Y,
                chessy_mood::SWEAT_X,
                chessy_mood::SWEAT_Y,
                chessy_mood::ZZZ_X,
                chessy_mood::ZZZ_Y
            );
            with(
                with(own, float_constants!(chessy_mood_blend::FADE, chessy_mood_blend::W, chessy_mood_blend::Z)),
                json!({
                    "points": points.map(|(x, y)| floats(&[x, y])).collect::<Vec<_>>(),
                    "SPARKS": chessy_mood::sparks().iter().map(|s| floats(s)).collect::<Vec<_>>(),
                }),
            )
        }
        "marks" => {
            let mut m = ChessyMarks::new(flag(input, "still"));
            let mut one = |(i, w): (usize, &Vec<&str>)| {
                match w[0] {
                    "show" => m.show(face(w[1])),
                    "still" => m.still = w[1] == "true",
                    _ => m.step(float(w[1])),
                }
                let whole = format!("{}|{}|{}", floats(&m.body()), marked(m.fx()), marked(m.top()));
                format!("{} {}", m.busy(), now_and_then(i, 40, 25, whole))
            };
            steps(input, "steps").iter().enumerate().map(&mut one).collect()
        }
        _ => {
            let mut b = ChessyMoodBlend::new(flag(input, "still"));
            let mut one = |(i, w): (usize, &Vec<&str>)| {
                if w[0] == "show" {
                    b.show(face(w[1]));
                } else {
                    b.step(float(w[1]));
                }
                let showing = or_null(b.showing().map(|e| name(&e)));
                let own = floats(&[b.mix(), b.from_alpha(), b.to_alpha()]);
                let whole = format!("{showing} {own} {}|{}|{}", floats(&b.stands()), mood(b.from()), mood(b.to()));
                format!("{} {}", b.busy(), now_and_then(i, 30, 12, whole))
            };
            steps(input, "steps").iter().enumerate().map(&mut one).collect()
        }
    }
}

/// `chessy-words`.
pub fn chessy_words(input: &Value) -> Value {
    match text(input, "op") {
        "commands" => {
            let own = SlashCommand::ENTRIES.map(|c| format!("{} {}", name(&c), c.word()));
            let parsed = |t: &&str| or_null(SlashCommand::parse(t).map(|c| name(&c)));
            json!({
                "name": chessy::CHESSY_NAME,
                "words": own,
                "parsed": words(input, "said").iter().map(parsed).collect::<Vec<_>>(),
            })
        }
        "gate" => {
            let due = |w: &Vec<&str>| {
                let none: AiPrefs = kotlinx::constant("{}");
                let prefs = AiPrefs { enabled: w[0] == "true", takeover: w[2].to_string(), uses: int(w[3]), ..none };
                chessy::takeover_due(&prefs, w[1] == "true").to_string()
            };
            let asked = steps(input, "asked");
            json!({ "USES": chessy::USES.to_string(), "due": asked.iter().map(due).collect::<Vec<_>>() })
        }
        "typed" => {
            let one = |t: &&str| {
                let l = chessy_type::layout(t);
                let to = [-1, 0, 1, 3, 500].map(|n| l.typed_to(n));
                let (ends, units) = (many(&l.ends), many(chessy_type::units(t)));
                format!("{}|{ends}|{}|{}|{units}|{}", l.text, l.units(), many(to), chessy_type::is_kaomoji(t))
            };
            words(input, "said").iter().map(one).collect()
        }
        "line" => {
            let one = |e: Expression| {
                [chessy_line::of(e).to_string(), chessy_line::line(e, false), chessy_line::line(e, true)]
            };
            json!({
                "numbers": [chessy_line::NAME, chessy_line::PROMPT, chessy_line::SHORT_PROMPT, chessy_line::CARET, chessy_line::SPOKEN],
                "lines": Expression::ENTRIES.into_iter().flat_map(one).collect::<Vec<_>>(),
            })
        }
        _ => {
            let keys = [chessy_voice::AI, chessy_voice::CHESSY, chessy_voice::CHESSY_CAT, "later"];
            let personas = ["ai", "chessy", "", "Chessy"];
            json!({
                "keys": personas.into_iter().flat_map(|p| [chessy_voice::key(p, true), chessy_voice::key(p, false)]).collect::<Vec<_>>(),
                "sections": keys.map(|k| held(&chessy_voice::section(k))),
                "switched": keys
                    .into_iter()
                    .flat_map(|k| ["Ai", "Mochi"].map(|n| held(&chessy_voice::switched(k, n))))
                    .collect::<Vec<_>>(),
                "WHO": held(chessy_voice::WHO),
                "CAT": held(chessy_voice::CAT),
            })
        }
    }
}

fn rect(w: &[f32]) -> Rect {
    Rect { l: w[0], t: w[1], r: w[2], b: w[3] }
}

fn boxed(b: &Rect) -> String {
    floats(&[b.l, b.t, b.r, b.b])
}

/// `chessy-crew`.
pub fn chessy_crew(input: &Value) -> Value {
    let asked = || steps(input, "asked");
    let numbers = |w: &Vec<&str>| w.iter().map(|x| float(x)).collect::<Vec<f32>>();
    match text(input, "op") {
        "constants" => {
            json!({
                "spots": [chessy_crew::DECK, chessy_crew::POOL, chessy_crew::INSPECTOR, chessy_crew::GROUPS, chessy_crew::UNDO, chessy_crew::IMPORT, chessy_crew::EXPORT, chessy_crew::BAR],
                "plan": format!("{} {} {}", chessy_crew::MAX, chessy_crew::LINGER_MS, chessy_crew::BLINK_MS),
            })
        }
        "spots" => {
            let one = |w: &Vec<&str>| {
                let input = opt(w[1]).map(|t| json::parse(t).expect("JSON"));
                many(chessy_crew::spots_for(w[0], input.as_ref().and_then(Element::as_object)))
            };
            asked().iter().map(one).collect()
        }
        "place" => {
            let one = |w: &Vec<&str>| {
                let w = numbers(w);
                let taken: Vec<Rect> = w[10..].chunks(4).map(rect).collect();
                let p = chessy_crew::place(&rect(&w), &rect(&w[4..]), w[8], w[9], &taken);
                format!("{} {}", boxed(&p.at), name(&p.side))
            };
            asked().iter().map(one).collect()
        }
        "boxes" => {
            let one = |w: &Vec<&str>| {
                let w = numbers(w);
                let (a, b) = (rect(&w), rect(&w[4..]));
                let own = floats(&[a.w(), a.h(), a.cx(), a.cy()]);
                format!("{own} {} {} {}", a.overlaps(&b), b.overlaps(&a), boxed(&a.grown(w[2] + 1.0)))
            };
            asked().iter().map(one).collect()
        }
        _ => {
            let one = |w: &Vec<&str>| {
                let (now, came, goes) = (long(w[0]), long(w[1]), opt(w[2]).map(long));
                let next = |leaving: bool| or_null(chessy_crew::next_blink(now, came, goes, leaving));
                format!(
                    "{} {} {} {} {}",
                    flo(chessy_crew::shown(now, came, goes)),
                    chessy_crew::blinking(now, came, goes),
                    next(false),
                    next(true),
                    chessy_crew::leaves(now)
                )
            };
            asked().iter().map(one).collect()
        }
    }
}
