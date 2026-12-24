//! R7.12's `voice`, in the shapes `ParityVoice.kt` wrote Kotlin's answers.

use neue_core::ai::voice::speech_gate::{self, SpeechGate, State};
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::ai::voice::{command_clip, command_tuning, pcm, spoken};
use neue_core::kotlin;
use neue_core::sync::sha256::hex_text;
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::learn::{asked, field, flag, int, int_of, items, list, long_of, text, texts};

fn float(x: f32) -> Value {
    double_bits(f64::from(x))
}

fn floats(xs: &[f32]) -> Value {
    xs.iter().map(|x| float(*x)).collect()
}

fn runs(input: &Value) -> Vec<(f32, usize)> {
    let run = |r: &Value| {
        let level = f32::from(i16::try_from(long_of(&r[0])).expect("a loudness"));
        (level / 10_000.0, usize::try_from(long_of(&r[1])).expect("a count"))
    };
    list(input, "runs").iter().map(run).collect()
}

fn state(s: State) -> &'static str {
    match s {
        State::Waiting => "WAITING",
        State::Speaking => "SPEAKING",
        State::DoneSpoken => "DONE_SPOKEN",
        State::DoneNothing => "DONE_NOTHING",
        State::DoneTooLong => "DONE_TOO_LONG",
    }
}

fn fed(mut gate: SpeechGate, runs: &[(f32, usize)], step: f64) -> Value {
    let mut out: Vec<(State, usize)> = Vec::new();
    let mut n = 0;
    for level in runs.iter().flat_map(|(level, slices)| std::iter::repeat_n(*level, *slices)) {
        n += 1;
        let now = gate.feed(level, f64::from(n) * step);
        match out.last_mut() {
            Some((last, times)) if *last == now => *times += 1,
            _ => out.push((now, 1)),
        }
    }
    let rested: Vec<Value> = out.iter().map(|(s, n)| json!([state(*s), n])).collect();
    json!([rested, state(gate.state()), gate.is_done()])
}

/// The seconds a whole number of milliseconds is.
fn seconds(input: &Value, key: &str) -> f64 {
    f64::from(int(input, key)) / 1000.0
}

fn clip(input: &Value) -> Value {
    let whole: Vec<f32> = runs(input)
        .iter()
        .flat_map(|(level, n)| (0..*n).map(move |i| if i % 2 == 0 { *level } else { 0.0 - level }))
        .collect();
    let cut = command_clip::trim(&whole);
    json!([
        cut.len(),
        floats(&cut[..cut.len().min(2)]),
        floats(&cut[cut.len().saturating_sub(2)..]),
        double_bits(command_clip::voiced(&whole)),
        double_bits(command_clip::voiced(cut)),
    ])
}

fn echoes(input: &Value) -> Value {
    let words = texts(input, "words");
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let hints = text(input, "hints");
    texts(input, "texts")
        .iter()
        .map(|t| {
            let at = |s: f64| command_clip::echoes(t, hints, s, &words);
            let shown = [at(0.0), at(0.2), at(0.499), at(0.5), at(0.501), at(1.1)];
            // The last with no words of the line's own.
            shown.into_iter().chain([command_clip::echoes(t, hints, 0.1, &[])]).collect::<Value>()
        })
        .collect()
}

fn constants() -> Value {
    json!({
        "rate": pcm::RATE,
        "gate": [
            double_bits(speech_gate::TAIL),
            double_bits(speech_gate::NOTHING),
            double_bits(speech_gate::MOST),
            float(speech_gate::RATIO),
            float(speech_gate::FLOOR),
            double_bits(speech_gate::COMMAND_MOST),
        ],
        "clip": [
            command_clip::HEAD,
            command_clip::TAIL,
            double_bits(command_clip::VOICED_LEAST),
            double_bits(command_clip::ECHO_UNDER),
        ],
        "tuning": [command_tuning::FULL, command_tuning::MARGIN, command_tuning::FLOOR],
    })
}

fn models() -> Value {
    VoiceModel::ALL
        .iter()
        .map(|m| {
            let url = m.url();
            json!([
                m.id(),
                m.label(),
                m.bytes(),
                m.sha256(),
                m.about(),
                m.file(),
                { "sha256": hex_text(&url), "units": kotlin::length(&url) },
                m.megabytes(),
            ])
        })
        .collect()
}

/// `voice`: sound as numbers, when speech ends, a command's clip, what is said aloud and the speech models.
pub fn voice(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "constants" => constants(),
        "samples" => {
            let bytes: Vec<u8> =
                list(input, "bytes").iter().map(|b| u8::try_from(long_of(b)).expect("a byte")).collect();
            floats(&pcm::samples(&bytes, usize::try_from(int(input, "count")).expect("a count")))
        }
        "rms" => {
            let sound: Vec<f32> = list(input, "sound")
                .iter()
                .map(|s| f32::from(i16::try_from(int_of(s)).expect("a sample")) / 32_768.0)
                .collect();
            float(pcm::rms(&sound))
        }
        "gate" => fed(SpeechGate::default(), &runs(input), 0.1),
        "held" => fed(SpeechGate::push_to_talk(), &runs(input), 0.1),
        "own" => {
            let gate = SpeechGate::new(
                seconds(input, "tail"),
                seconds(input, "nothing"),
                seconds(input, "most"),
                flag(input, "learns"),
            );
            fed(gate, &runs(input), 0.25)
        }
        "clip" => clip(input),
        "tuned" => {
            list(input, "lengths").iter().map(|ms| json!(command_tuning::audio_ctx(field_seconds(ms)))).collect()
        }
        "endless" => [f64::NAN, f64::INFINITY, f64::NEG_INFINITY]
            .into_iter()
            .map(|s| json!(command_tuning::audio_ctx(s)))
            .collect(),
        "written" => texts(input, "texts")
            .iter()
            .map(|t| json!([command_clip::is_nothing(t), command_clip::unrepeat(t)]))
            .collect(),
        "echoes" => echoes(input),
        "spoken" => {
            let reply = text(input, "reply");
            [900, 0, 1, 5, 12, 13, 28, 60].into_iter().map(|most| json!(spoken::of(reply, most))).collect()
        }
        "models" => models(),
        "model" => items(field(input, "ids")).iter().map(|id| json!(VoiceModel::of(id.as_str()).id())).collect(),
        op => panic!("no such question: {op}"),
    })
}

/// Milliseconds past an `Int`'s reach, as seconds.
fn field_seconds(ms: &Value) -> f64 {
    ms.as_f64().expect("a length") / 1000.0
}
