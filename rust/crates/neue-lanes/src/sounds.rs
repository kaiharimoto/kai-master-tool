//! R7.8a's lanes for the takeover and the sounds made in code, in the shapes `ParitySounds.kt` wrote Kotlin's answers:
//! `chessy-takeover`, `sounds` and `soundtrack`.

use neue_core::ai::chessy::takeover::{self, Beat, Line, Place, Sound};
use neue_core::ai::chessy::takeover_horn;
use neue_core::audio::pet_sounds::{self, Nya, PetMix, PetSound, PetSounds};
use neue_core::audio::synth::{self, Biquad, Osc, Synth, Wave};
use neue_core::audio::takeover_sound;
use neue_core::kotlin::{double_to_string as dec, float_to_string as flo};
use serde_json::{Value, json};

use crate::chessy::held;
use crate::face::{decimals, float, float_constants, floats, now_and_then, with};
use crate::input::text;
use crate::petting::near;
use crate::world_desk::{int, many, name, of, opt, or_null, real, steps, words};

fn place(p: &Place) -> String {
    format!("{} {}", p.side, floats(&[p.inset, p.top]))
}

/// Those of `all` that show, each its place and what is said of it.
fn shown<'a, T: 'a>(
    all: impl IntoIterator<Item = &'a T>,
    shows: impl Fn(&T) -> bool,
    say: impl Fn(&T) -> String,
) -> String {
    let one = |(i, x): (usize, &'a T)| shows(x).then(|| format!("{i}:{}", say(x)));
    all.into_iter().enumerate().filter_map(one).collect::<Vec<_>>().join(",")
}

fn moment(t: f32) -> String {
    let lines = takeover::shown_lines(t).into_iter().map(|l| {
        let at = takeover::LINES.iter().position(|x| x == l).expect("one of hers");
        format!("{at}:{}:{}", takeover::typed(l, t), flo(takeover::line_alpha(l, t)))
    });
    [
        name(&Beat::at(t)),
        takeover::breach_shown(t).to_string(),
        flo(takeover::breach(t)),
        takeover::breach_step(t).to_string(),
        takeover::breach_line(t).to_string(),
        flo(takeover::glitch(t)),
        takeover::knocked_back(t).to_string(),
        flo(takeover::tear(t)),
        flo(takeover::noise(t)),
        flo(takeover::glow(t)),
        flo(takeover::dark(t)),
        flo(takeover::restored(t)),
        takeover::restore_shown(t).to_string(),
        takeover::restore_step(t).to_string(),
        flo(takeover::clean_share(t)),
        takeover::patching(t).to_string(),
        takeover::chessy_shown(t).to_string(),
        flo(takeover::arrive(t)),
        flo(takeover::push(t)),
        flo(takeover::contained(t)),
        flo(takeover::pushing(t)),
        flo(takeover::frame_glitch(t)),
        takeover::looks_up(t).to_string(),
        takeover::faces_you(t).to_string(),
        takeover::flicker(t).to_string(),
        name(&takeover::chessy_mood(t)),
        takeover::chessy_talking(t).to_string(),
        name(&takeover::ai_face(t)),
        takeover::ai_shown(t).to_string(),
        lines.collect::<Vec<_>>().join(","),
        shown(
            &*takeover::WARNINGS,
            |w| takeover::warning_shown(w, t),
            |w| takeover::warning_glitching(w, t).to_string(),
        ),
        shown(&*takeover::HEADS, |h| takeover::head_shown(h, t), |h| takeover::head_glitching(h, t).to_string()),
    ]
    .join("|")
}

fn numbers_of_the_takeover() -> Value {
    let beat = |b: Beat| {
        let (from, to) = b.span();
        format!("{} {}", name(&b), floats(&[from, to]))
    };
    let horn = float_constants!(
        takeover_horn::VOLUME,
        takeover_horn::PITCH_HZ,
        takeover_horn::SCOOP,
        takeover_horn::SCOOP_S,
        takeover_horn::SAG,
        takeover_horn::BLAST_S,
        takeover_horn::GAP_S,
        takeover_horn::CHAOS,
        takeover_horn::ATTACK_S,
        takeover_horn::RELEASE_S,
        takeover_horn::DRIVE,
        takeover_horn::SPREAD_CENTS,
        takeover_horn::PULSE,
        takeover_horn::SUB,
        takeover_horn::AIR,
        takeover_horn::BRIGHT_HZ,
        takeover_horn::LOW_HZ,
        takeover_horn::LOW_DB,
        takeover_horn::MID_HZ,
        takeover_horn::MID_DB,
        takeover_horn::HIGH_HZ,
        takeover_horn::HIGH_DB,
        takeover_horn::FLUTTER_HZ,
        takeover_horn::FLUTTER_DEPTH,
        takeover_horn::ECHO
    );
    let shares = [(true, true), (true, false), (false, true), (false, false)];
    with(
        float_constants!(
            takeover::END,
            takeover::CALM_TO,
            takeover::CHAOS_AT,
            takeover::SNAP_AT,
            takeover::HELLO_AT,
            takeover::STAGE_IN,
            takeover::FIGHT_AT,
            takeover::AI_ON,
            takeover::CHOICE_AT,
            takeover::PATCH_SURE,
            takeover::RESTORE_AT,
            takeover::KNOCK_AT,
            takeover::KNOCK_TO,
            takeover::STRUGGLE_TO,
            takeover::RESTORED_AT,
            takeover::PUSH_AT,
            takeover::PUSH_TO,
            takeover::TYPE_RATE,
            takeover::AI_TYPE_RATE,
            takeover::GLOW_HZ
        ),
        json!({
            "horn": horn,
            "beats": Beat::ENTRIES.map(beat),
            "FLASHES": takeover::FLASHES.map(|(a, b)| floats(&[a, b])),
            "PUSHES": takeover::PUSHES.map(flo),
            "sides": format!("{} {} {}", Place::LEFT, Place::RIGHT, Place::CENTRE),
            "shares": shares.map(|(tall, centre)| flo(takeover::max_box_share(tall, centre))),
        }),
    )
}

fn lists() -> Value {
    let line = |(l, voice): (&Line, PetSound)| {
        let (wide, tall, words) = (place(&l.wide), place(&l.tall), held(l.text));
        let own = format!("{} {} {wide} {tall} {}", floats(&[l.at, l.life]), name(&l.mood), flo(l.tilt));
        format!("{own} {} {} {} {words}", l.units(), flo(l.typed_by()), name(&voice))
    };
    let warning = |w: &takeover::Warning| {
        let own = floats(&[w.born, w.life, w.x, w.y, w.size]);
        format!("{own} {} {}|{}", name(&w.sign), w.title, w.text)
    };
    let head = |h: &takeover::Head| format!("{} {}", name(&h.mood), floats(&[h.born, h.life, h.x, h.y, h.size]));
    let cue = |c: &takeover::Cue| {
        format!("{} {} {} {}", flo(c.at), name(&c.sound), flo(c.len), or_null(c.voice.map(|v| name(&v))))
    };
    json!({
        "lines": takeover::LINES.iter().zip(takeover::LINE_VOICES).map(line).collect::<Vec<_>>(),
        "ai": takeover::AI_LINES.map(|(at, said)| format!("{} {}", flo(at), held(said))),
        "warnings": takeover::WARNINGS.iter().map(warning).collect::<Vec<_>>(),
        "heads": takeover::HEADS.iter().map(head).collect::<Vec<_>>(),
        "cues": takeover::CUES.iter().map(cue).collect::<Vec<_>>().join(";"),
    })
}

/// `chessy-takeover`.
pub fn chessy_takeover(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => numbers_of_the_takeover(),
        "lists" => lists(),
        "blasts" => {
            let said = |xs: Vec<(f32, f32)>| xs.iter().map(|(a, b)| floats(&[*a, *b])).collect::<Vec<_>>().join(";");
            let one = |w: &Vec<&str>| said(takeover_horn::blasts(float(w[0]), float(w[1]), float(w[2])));
            // Kotlin's own defaults last
            let usual = said(takeover_horn::blasts(2.0, 6.0, 8.8));
            steps(input, "asked").iter().map(one).chain([usual]).collect()
        }
        "coins" => {
            let one = |w: &Vec<&str>| flo(takeover::rnd(int(w[0]), int(w[1])));
            steps(input, "asked").iter().map(one).collect()
        }
        _ => {
            let one = |(k, t): (usize, &&str)| now_and_then(k, 40, 11, moment(float(t)));
            words(input, "at").iter().enumerate().map(one).collect()
        }
    }
}

/// A sound by its length, its loudest, the sum of its squares and samples along it, thicker where it begins.
fn heard(x: &[f64]) -> Value {
    let n = x.len();
    let mut at: Vec<usize> = Vec::new();
    for i in (0..12).map(|i| i * 5).chain((1..=40).map(|i| i * n / 41)) {
        if i < n && !at.contains(&i) {
            at.push(i);
        }
    }
    json!({
        "length": n.to_string(),
        "peak": near(synth::peak(x)),
        "squares": near(x.iter().fold(0.0, |s, y| s + y * y)),
        "rms": near(synth::rms(x)),
        "at": at.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "),
        "samples": at.iter().map(|i| near(x[*i])).collect::<Vec<_>>(),
    })
}

fn made(s: &mut Synth, sound: &str) -> Vec<f64> {
    match sound {
        "tick" => s.tick(),
        "static" => s.hiss(0.25),
        "static .4" => s.hiss(0.4),
        "chirp" => s.chirp(),
        "buzz" => s.buzz(0.26, 0.0, 0.3),
        "buzz .7 42 .45" => s.buzz(0.7, 42.0, 0.45),
        "crush" => s.crush(),
        "powerdown" => s.powerdown(),
        "nya" => s.nya(),
        "popup" => s.popup(),
        "huh" => s.huh(),
        "key" => s.key(),
        "restore" => s.restore(),
        "powerup" => s.powerup(),
        "horn .75" => s.horn(0.75, None),
        "horn .1" => s.horn(0.1, None),
        _ => {
            let mut send = vec![0.0; s.samples(1.615)];
            s.horn(0.615, Some(&mut send));
            s.room(&send)
        }
    }
}

const WAVES: [Wave; 4] = [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Square];

fn numbers_of_the_sounds() -> Value {
    use pet_sounds::RATE;
    let knobs = |n: Nya| {
        decimals(&[
            n.pitch, n.length, n.start, n.peak, n.end, n.peak_at, n.tail, n.open, n.shut, n.mouth, n.jaw_at, n.close,
            n.trill, n.roll, n.hum, n.nasal, n.hump, n.tilt, n.breath, n.rough, n.vib, n.purr, n.attack, n.release,
        ])
    };
    let numbers =
        decimals(&[pet_sounds::CEILING, pet_sounds::SCURRY_FOR, pet_sounds::SNAP_PITCH, pet_sounds::GIGGLE_SPACING]);
    let all = [
        pet_sounds::NYA,
        pet_sounds::MEW,
        pet_sounds::TRILL,
        pet_sounds::MRRP,
        pet_sounds::NYAA,
        pet_sounds::HMPH,
        pet_sounds::GIGGLE,
    ];
    json!({
        "numbers": format!("{RATE} {} {numbers} {}", pet_sounds::VARIANTS, pet_sounds::MAX),
        "knobs": all.map(knobs),
        "steps": pet_sounds::GIGGLE_STEPS.map(dec),
        "sounds": PetSound::ENTRIES.iter().map(name).collect::<Vec<_>>(),
    })
}

fn oscillator(w: &[&str]) -> Value {
    let (freq, phase) = (real(w[1]), real(w[2]));
    let mut o = Osc::new(of(&WAVES, w[0]), 32_000, phase);
    let x: Vec<f64> = (0..220).map(|_| o.next(freq)).collect();
    let sum = x.iter().fold(0.0, |s, y| s + y);
    x.iter().step_by(11).chain([&sum]).map(|y| near(*y)).collect()
}

#[allow(clippy::many_single_char_names)] // a filter is told as f, q and db
fn filter(w: &[&str]) -> Value {
    let (f, q, db) = (real(w[1]), real(w[2]), real(w[3]));
    let mut b = Biquad::new(32_000);
    let first = b.next(0.5);
    let set = |b: &mut Biquad, by: f64| {
        match w[0] {
            "low" => b.lowpass(f * by, q),
            "high" => b.highpass(f * by, q),
            "band" => b.bandpass(f * by, q),
            _ => b.peaking(f * by, q, db),
        };
    };
    set(&mut b, 1.0);
    let mut out = vec![near(first)];
    for i in 0..160 {
        if i == 80 {
            set(&mut b, 1.5);
        }
        let hum = if i % 16 < 8 { 0.3 } else { -0.3 };
        let y = b.next(if i == 0 { 1.0 } else { hum });
        if i % 9 == 0 {
            out.push(near(y));
        }
    }
    json!(out)
}

fn mixed(input: &Value) -> Value {
    let master = opt(text(input, "master")).map_or(pet_sounds::MASTER, float);
    let mut m = PetMix::new(master);
    let mut seen = Vec::new();
    for w in steps(input, "steps") {
        seen.push(match w[0] {
            "play" => {
                let from = int(w[2]);
                let sound = (0..int(w[1])).map(|i| {
                    let n = i16::try_from((from + i * 13) % 1000).expect("a thousandth");
                    f32::from(n) / 1000.0
                });
                let id = m.play(sound.collect(), float(w[3]));
                format!("{id} {}", m.playing())
            }
            "stop" => {
                m.stop(int(w[1]));
                m.playing().to_string()
            }
            "stopAll" => {
                m.stop_all();
                m.playing().to_string()
            }
            _ => {
                let mut out = vec![99; w[1].parse().expect("a count")];
                m.fill(&mut out);
                format!("{} {}", many(&out), m.playing())
            }
        });
    }
    json!(seen)
}

/// `sounds`.
pub fn sounds(input: &Value) -> Value {
    let asked = || steps(input, "asked");
    let sound = |w: &str| of(&PetSound::ENTRIES, w);
    match text(input, "op") {
        "constants" => numbers_of_the_sounds(),
        "osc" => asked().iter().map(|w| oscillator(w)).collect(),
        "filter" => asked().iter().map(|w| filter(w)).collect(),
        "env" => asked().iter().map(|w| near(synth::env(real(w[0]), real(w[1]), real(w[2]), real(w[3])))).collect(),
        "samples" => {
            let one = |t: &&str| [32_000, 44_100, 8_000].map(|rate| Synth::new(rate, 7).samples(real(t)).to_string());
            words(input, "asked").iter().flat_map(one).collect()
        }
        "pcm" => {
            let cut: Vec<f64> = words(input, "asked").into_iter().map(real).collect();
            [1.0, 0.32].iter().map(|gain| many(synth::pcm16(&cut, *gain))).collect()
        }
        "synth" => {
            let mut s = Synth::new(int(text(input, "rate")), int(text(input, "seed")));
            let names = words(input, "names");
            let last = names.iter().fold(Vec::new(), |_, name| made(&mut s, name));
            heard(&last)
        }
        "pet" => {
            let mut pets = PetSounds::new(pet_sounds::RATE, int(text(input, "seed")));
            heard(&pets.make(sound(text(input, "sound")), int(text(input, "take"))))
        }
        "level" => {
            let one = |w: &&str| {
                let x: Vec<f64> = w.split(' ').filter(|x| !x.is_empty()).map(real).collect();
                json!([near(synth::rms(&x)), near(synth::peak(&x))])
            };
            words(input, "asked").iter().map(one).collect()
        }
        "loud" => {
            let one = |w: &Vec<&str>| heard(&PetSounds::new(pet_sounds::RATE, 5).loud(sound(w[0]), int(w[1])));
            asked().iter().map(one).collect()
        }
        "render" => {
            let mut pets = PetSounds::new(int(text(input, "rate")), int(text(input, "seed")));
            let take = |x: &Vec<f32>| {
                let squares = x.iter().fold(0.0, |s, y| s + f64::from(*y) * f64::from(*y));
                json!([x.len().to_string(), near(f64::from(x[x.len() / 3])), near(squares)])
            };
            let one = |(p, takes): &(PetSound, Vec<Vec<f32>>)| {
                [json!(name(p))].into_iter().chain(takes.iter().map(take)).collect::<Value>()
            };
            pets.render().iter().map(one).collect()
        }
        _ => mixed(input),
    }
}

const TRACK: [Sound; 13] = [
    Sound::Tick,
    Sound::Static,
    Sound::Chirp,
    Sound::Horn,
    Sound::Buzz,
    Sound::Crush,
    Sound::Powerdown,
    Sound::Nya,
    Sound::Key,
    Sound::Restore,
    Sound::Powerup,
    Sound::Popup,
    Sound::Voice,
];

/// `soundtrack`.
pub fn soundtrack(input: &Value) -> Value {
    if text(input, "op") == "constants" {
        let at = |t: &&str| {
            [takeover_sound::sample_at(float(t), takeover_sound::RATE), takeover_sound::sample_at(float(t), 8_000)]
                .map(|n| n.to_string())
        };
        let at: Vec<String> = words(input, "at").iter().flat_map(at).collect();
        return json!({ "numbers": format!("{} {} {}", dec(takeover_sound::MASTER), takeover_sound::RATE, dec(takeover_sound::VOICE)), "at": at });
    }
    let mute: Vec<Sound> = words(input, "mute").into_iter().map(|w| of(&TRACK, w)).collect();
    let x = takeover_sound::render(int(text(input, "rate")), int(text(input, "seed")), &mute);
    let at: Vec<usize> = (1..=120).map(|i| i * x.len() / 121).collect();
    let peak = x.iter().map(|y| i32::from(*y).abs()).max().expect("samples");
    let spaced = |xs: Vec<String>| xs.join(" ");
    json!({
        "length": x.len().to_string(),
        "peak": peak.to_string(),
        "squares": near(x.iter().fold(0.0, |s, y| s + f64::from(*y) * f64::from(*y))),
        "at": spaced(at.iter().map(ToString::to_string).collect()),
        "samples": spaced(at.iter().map(|i| x[*i].to_string()).collect()),
    })
}
