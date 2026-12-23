//! R7.12's wrong ports: the arithmetic of a voice.

use super::Mutant;

const CLIP: &str = "crates/neue-core/src/ai/voice/command_clip.rs";
const GATE: &str = "crates/neue-core/src/ai/voice/speech_gate.rs";
const MODEL: &str = "crates/neue-core/src/ai/voice/voice_model.rs";
const PCM: &str = "crates/neue-core/src/ai/voice/pcm.rs";
const SPOKEN: &str = "crates/neue-core/src/ai/voice/spoken.rs";
const TUNING: &str = "crates/neue-core/src/ai/voice/command_tuning.rs";

const fn wrong(file: &'static str, from: &'static str, to: &'static str, what: &'static str) -> Mutant {
    Mutant { lane: "voice", file, from, to, what }
}

/// This lane's wrong ports.
pub const MUTANTS: &[Mutant] = &[
    wrong(PCM, "from_le_bytes", "from_be_bytes", "the high byte first"),
    wrong(PCM, "/ 32_768.0", "/ 32_767.0", "the loudest sample a whole one"),
    wrong(PCM, "f64::from(v * v)", "f64::from(*v) * f64::from(*v)", "a sample squared as a double"),
    wrong(GATE, "self.room_slices < ROOM", "self.room_slices <= ROOM", "the room learnt from a sixth slice"),
    wrong(GATE, "if self.learns_room && !self.heard &&", "if self.learns_room &&", "the voice taken for the room"),
    wrong(GATE, "if level > FLOOR.max", "if level >= FLOOR.max", "a sound at the floor speech"),
    wrong(
        GATE,
        "seconds - self.last_loud >= self.tail",
        "seconds - self.last_loud > self.tail",
        "a slice more of quiet",
    ),
    wrong(GATE, "if seconds >= self.most {", "if seconds > self.most {", "a turn a slice longer than it may run"),
    wrong(
        GATE,
        "        if self.is_done() {\n            return self.state;\n        }\n",
        "",
        "a turn that begins again",
    ),
    wrong(
        GATE,
        "f64::INFINITY, NOTHING, COMMAND_MOST, false",
        "f64::INFINITY, NOTHING, COMMAND_MOST, true",
        "a key's first words taken for the room",
    ),
    wrong(
        GATE,
        "f64::INFINITY, NOTHING, COMMAND_MOST, false",
        "TAIL, NOTHING, COMMAND_MOST, false",
        "a pause that ends a command",
    ),
    wrong(
        CLIP,
        "samples.len() <= HEAD + TAIL + FRAME",
        "samples.len() < HEAD + TAIL + FRAME",
        "a clip cut to a single frame",
    ),
    wrong(
        CLIP,
        "pcm::rms(frame) > speech_gate::FLOOR",
        "pcm::rms(frame) >= speech_gate::FLOOR",
        "a hum at the floor voiced",
    ),
    wrong(CLIP, "samples.chunks_exact(FRAME)", "samples.chunks(FRAME)", "the end of a frame voiced as one"),
    wrong(CLIP, "if voiced >= ECHO_UNDER {", "if voiced > ECHO_UNDER {", "a name said in half a second an echo"),
    wrong(CLIP, "        && !words.iter().any(|w| norm(w) == t)\n", "", "the line's own words taken for an echo"),
    wrong(CLIP, "kotlin::trim(h).contains(' ')", "h.contains(' ')", "a word with a space before it a name of two"),
    wrong(CLIP, "(i == n - 1 && !key.is_empty()", "(!key.is_empty()", "any word cut short a repeat"),
    wrong(
        CLIP,
        "if keys[..p].iter().all(String::is_empty)",
        "if keys[..p].iter().any(String::is_empty)",
        "a dash among the words no repeat",
    ),
    wrong(CLIP, "for p in 1..=n / 2 {", "for p in (1..=n / 2).rev() {", "the longest repeat folded, not the shortest"),
    wrong(CLIP, "[',', '.', ';', ' ', '\\u{2026}']", "[',', '.', ' ', '\\u{2026}']", "a semicolon left at the end"),
    wrong(CLIP, "any(|s| t.starts_with(s))", "any(|s| t.contains(s))", "a sentence that names captions refused"),
    wrong(TUNING, ".ceil()", ".floor()", "the last of the clip cut"),
    wrong(TUNING, "frames.wrapping_add(MARGIN)", "frames.saturating_add(MARGIN)", "a clip of years read whole"),
    wrong(SPOKEN, "if held >= most {", "if held > most {", "a paragraph more once there is enough"),
    wrong(SPOKEN, ".take(n)", ".take(n + 1)", "a long reply cut a character late"),
    wrong(SPOKEN, "kept.rfind(\". \")", "kept.find(\". \")", "only the first sentence of a long reply said"),
    wrong(
        SPOKEN,
        "if !line.ends_with(['.', '!', '?', ':'])",
        "if !line.ends_with(['.', '!', '?'])",
        "a full stop after a colon",
    ),
    wrong(
        SPOKEN,
        "Block::Heading(..) | Block::Pending(_) | Block::Rule => continue,\n            Block::Paragraph(inlines)",
        "Block::Pending(_) | Block::Rule => continue,\n            Block::Heading(_, inlines) | Block::Paragraph(inlines)",
        "a heading said aloud",
    ),
    wrong(
        MODEL,
        "unwrap_or(VoiceModel::DEFAULT)",
        "unwrap_or(VoiceModel::Base)",
        "a model nobody knows read as every language's",
    ),
];
