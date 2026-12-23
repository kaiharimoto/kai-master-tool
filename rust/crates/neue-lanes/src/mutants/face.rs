//! Wrong ports of Ai's face: `traced-art`, `avatar-faces`, `avatar-rig` and `avatar-mood` (R7.8a).

use super::Mutant;

const AVATAR_GEOMETRY: &str = "crates/neue-core/src/ai/avatar/avatar_geometry.rs";
const CHESSY_EARS: &str = "crates/neue-core/src/ai/chessy/chessy_ears.rs";
const EYE_SHAPE: &str = "crates/neue-core/src/ai/avatar/eye_shape.rs";
const EXPRESSION: &str = "crates/neue-core/src/ai/avatar/expression.rs";
const AVATAR_MARKS: &str = "crates/neue-core/src/ai/avatar/avatar_marks.rs";
const AVATAR_RIG: &str = "crates/neue-core/src/ai/avatar/avatar_rig.rs";
const AI_MOOD: &str = "crates/neue-core/src/ai/avatar/ai_mood.rs";
const AVATAR_PLAY: &str = "crates/neue-core/src/ai/avatar/avatar_play.rs";

/// The wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "traced-art",
        file: AVATAR_GEOMETRY,
        from: "pub const WIDTH: f32 = 465.0;",
        to: "pub const WIDTH: f32 = 465.5;",
        what: "the reference a pixel wider",
    },
    Mutant {
        lane: "traced-art",
        file: CHESSY_EARS,
        from: "pub const HEIGHT: f32 = 0.5314;",
        to: "pub const HEIGHT: f32 = 0.5317;",
        what: "her ears drawn taller",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "if area < 0.0 {",
        to: "if area > 0.0 {",
        what: "a glyph run the other way round",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "q.0 > best.0 + 1e-9",
        to: "q.0 < best.0 - 1e-9",
        what: "a glyph begun from its leftmost point",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "let y = if a > b { (a + b) / 2.0 } else { coerce(y, a, b) };",
        to: "let y = coerce(y, a, b.max(a));",
        what: "lids that cross, not met half way",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "base.n + (e.n - 2.0)",
        to: "base.n + e.n",
        what: "the squareness counted from nothing",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "e.slant * (x / rx) * ry * 0.6",
        to: "e.slant * (x / rx) * ry",
        what: "a slant at its full height",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "self.glyph = o.glyph;",
        to: "",
        what: "the glyph left behind",
    },
    Mutant {
        lane: "avatar-faces",
        file: EYE_SHAPE,
        from: "(&mut self.tcurve, o.tcurve),",
        to: "",
        what: "a brow curve that never eases",
    },
    Mutant {
        lane: "avatar-faces",
        file: EXPRESSION,
        from: "(&mut self.sy, o.sy),",
        to: "",
        what: "a head that never squashes",
    },
    Mutant {
        lane: "avatar-faces",
        file: EXPRESSION,
        from: "(&mut self.starpop, o.starpop),",
        to: "",
        what: "the star never fading",
    },
    Mutant {
        lane: "avatar-faces",
        file: AVATAR_MARKS,
        from: "Self::Dot | Self::Star | Self::Exclaim",
        to: "Self::Dot | Self::ThinkDot | Self::Star | Self::Exclaim",
        what: "a thought's dot in the eye's ink",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "let d = coerce(dt, 0.0, 0.05);",
        to: "let d = coerce(dt, 0.0, 0.5);",
        what: "a long frame taken whole",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "if !self.still && e.gazes() && !self.goal.no_gaze {",
        to: "if !self.still && e.gazes() {",
        what: "a face that looks away following the pointer",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "self.clock - self.pointer_at < GAZE_STALE",
        to: "self.clock >= self.pointer_at",
        what: "a pointer left alone watched for ever",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "(px != self.pointer_x || py != self.pointer_y)",
        to: "(px != self.pointer_x && py != self.pointer_y)",
        what: "a pointer moved straight across not seen",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "if self.random.next_float() < BLINK_DOUBLE {",
        to: "if self.random.next_float() > BLINK_DOUBLE {",
        what: "most blinks double",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "            self.blinks = [-99.0; 4];\n            0.0",
        to: "            0.0",
        what: "a blink kept through a face with no blink",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "if self.blinks[i] < self.blinks[slot]",
        to: "if self.blinks[i] > self.blinks[slot]",
        what: "the newest blink written over",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "if blink > 0.5 { K * 2.0 * blink }",
        to: "if blink > 0.0 { K * 2.0 * blink }",
        what: "a line thickened from the start of a blink",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "let list = if sin(a) < 0.0",
        to: "let list = if sin(a) > 0.0",
        what: "the comet in front at the top",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "self.goal.b.rot += gx * GAZE_LEAN * self.expression.lean();",
        to: "self.goal.b.rot += gx * GAZE_LEAN;",
        what: "every face leaning as far",
    },
    Mutant {
        lane: "avatar-rig",
        file: AVATAR_RIG,
        from: "self.marks.len() == self.capacity",
        to: "self.marks.len() > self.capacity",
        what: "a mark past the most kept",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: "&& s.problem != self.last_problem",
        to: "",
        what: "the same problem said at every look",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: "now + coerce64(seconds, 1.0, MAX_EXPRESS)",
        to: "now + seconds",
        what: "a chosen face worn as long as asked",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: "if last_input > self.asleep_at {",
        to: "if last_input >= self.asleep_at {",
        what: "woken by the touch it fell asleep at",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: "now - last_input >= SLEEP_AFTER",
        to: "now - last_input > SLEEP_AFTER",
        what: "asleep a moment late",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: r#"tool.strip_prefix("mcp__neue__").unwrap_or(tool)"#,
        to: "tool.as_str()",
        what: "a tool of the app's own server not known",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: "(s.drafting || (s.tuning && !s.studying))",
        to: "(s.drafting || s.tuning)",
        what: "listening while it studies",
    },
    Mutant {
        lane: "avatar-mood",
        file: AI_MOOD,
        from: r#"\b(thanks|"#,
        to: "(thanks|",
        what: "a word that only ends in one taken as thanks",
    },
    Mutant {
        lane: "avatar-mood",
        file: AVATAR_PLAY,
        from: "self.taps.retain(|t| now - t <= POKE_WINDOW);",
        to: "self.taps.retain(|t| now - t < POKE_WINDOW);",
        what: "a tap at the window's edge forgotten",
    },
    Mutant {
        lane: "avatar-mood",
        file: AVATAR_PLAY,
        from: "if now - self.annoyed_at < 6.0 {",
        to: "if now - self.annoyed_at <= 6.0 {",
        what: "annoyed a moment longer",
    },
    Mutant {
        lane: "avatar-mood",
        file: AVATAR_PLAY,
        from: "if s != 0.0 {\n            self.last_sign = s;\n        }",
        to: "self.last_sign = s;",
        what: "a hand that stops forgetting which way it went",
    },
    Mutant {
        lane: "avatar-mood",
        file: AVATAR_PLAY,
        from: "self.petted >= 3",
        to: "self.petted > 3",
        what: "fond a stroke late",
    },
];
