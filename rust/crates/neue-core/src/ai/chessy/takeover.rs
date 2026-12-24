//! `core/ai/chessy/Takeover.kt`: Chessy's takeover, the whole cinematic as functions of its clock, in seconds: the calm, the
//! alarm, the chaos and the snap; her hello; Ai fighting back; and Ai returned, with her held in its frame. Nothing here
//! draws or sounds. At most two full-window flashes, and the red glow breathes at 0.8 Hz and never flashes.
//!
//! Parity lane: `chessy-takeover`.

use std::sync::LazyLock;

use super::chessy_type;
use super::takeover_horn::blasts;
use crate::ai::avatar::expression::Expression;
use crate::audio::pet_sounds::PetSound;
use crate::kotlin::floats::{PI, float, float_to_int, max, min, of, sin, smooth};
use crate::kotlin::is_blank;
use crate::layout::compare;

/// The end.
pub const END: f32 = 43.8;
/// The calm ends and the alarm begins.
pub const CALM_TO: f32 = 2.0;
/// The chaos begins.
pub const CHAOS_AT: f32 = 6.0;
/// The snap.
pub const SNAP_AT: f32 = 9.0;
/// Her hello begins.
pub const HELLO_AT: f32 = 9.7;
/// She lands.
pub const STAGE_IN: f32 = 9.9;
/// Ai fights back.
pub const FIGHT_AT: f32 = 29.4;
/// Ai is back.
pub const AI_ON: f32 = FIGHT_AT + 6.7;
/// The choice is offered.
pub const CHOICE_AT: f32 = AI_ON + 6.0;
/// The clean corner stops flickering.
pub const PATCH_SURE: f32 = FIGHT_AT + 0.5;
/// Ai's restore shows.
pub const RESTORE_AT: f32 = FIGHT_AT + 1.0;
/// She knocks it back.
pub const KNOCK_AT: f32 = FIGHT_AT + 2.4;
/// Her knock-back ends.
pub const KNOCK_TO: f32 = FIGHT_AT + 2.85;
/// It struggles until here.
pub const STRUGGLE_TO: f32 = FIGHT_AT + 3.6;
/// It has swept through.
pub const RESTORED_AT: f32 = FIGHT_AT + 6.4;
/// It begins to push her into the corner.
pub const PUSH_AT: f32 = FIGHT_AT + 4.4;
/// She is there.
pub const PUSH_TO: f32 = FIGHT_AT + 6.1;
/// Her words, typed this many units a second.
pub const TYPE_RATE: f32 = 26.0;
/// Ai's.
pub const AI_TYPE_RATE: f32 = 40.0;
/// The glow's breaths a second.
pub const GLOW_HZ: f32 = 0.8;

/// `Beat`: the parts of the cinematic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Beat {
    Calm,
    Alarm,
    Chaos,
    Snap,
    Hello,
    Fight,
    Ai,
}

impl Beat {
    /// `entries`.
    pub const ENTRIES: [Self; 7] =
        [Self::Calm, Self::Alarm, Self::Chaos, Self::Snap, Self::Hello, Self::Fight, Self::Ai];

    /// `from` and `to`.
    #[must_use]
    pub fn span(self) -> (f32, f32) {
        match self {
            Self::Calm => (0.0, CALM_TO),
            Self::Alarm => (CALM_TO, CHAOS_AT),
            Self::Chaos => (CHAOS_AT, SNAP_AT),
            Self::Snap => (SNAP_AT, HELLO_AT),
            Self::Hello => (HELLO_AT, FIGHT_AT),
            Self::Fight => (FIGHT_AT, AI_ON),
            Self::Ai => (AI_ON, END),
        }
    }

    /// `Beat.at`.
    #[must_use]
    pub fn at(t: f32) -> Self {
        Self::ENTRIES.into_iter().rfind(|b| t >= b.span().0).unwrap_or(Self::Calm)
    }
}

/// `Place`: where a box stands, in percent of the window: from the left or right edge by `inset`, or centred; `top` from
/// the top. A box never reaches past the side it is measured from.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Place {
    pub side: i32,
    pub inset: f32,
    pub top: f32,
}

impl Place {
    /// `LEFT`.
    pub const LEFT: i32 = 0;
    /// `RIGHT`.
    pub const RIGHT: i32 = 1;
    /// `CENTRE`.
    pub const CENTRE: i32 = 2;
}

const fn place(side: i32, inset: f32, top: f32) -> Place {
    Place { side, inset, top }
}

/// `Line`: one of her lines: when it starts, how long its box stays, her face while it shows, where it stands in a window
/// wider than tall and in a phone held upright, and how it tilts.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Line {
    pub at: f32,
    pub life: f32,
    pub mood: Expression,
    pub wide: Place,
    pub tall: Place,
    pub tilt: f32,
    pub text: &'static str,
}

impl Line {
    /// `units`: how many are typed.
    #[must_use]
    pub fn units(&self) -> usize {
        chessy_type::layout(self.text).units()
    }

    /// `typedBy`: when the last is.
    #[must_use]
    pub fn typed_by(&self) -> f32 {
        self.at + of(self.units()) / TYPE_RATE
    }
}

/// `LINES`: her words.
pub const LINES: [Line; 8] = [
    Line {
        at: 10.7,
        life: 6.4,
        mood: Expression::Waking,
        wide: place(Place::LEFT, 4.0, 17.0),
        tall: place(Place::LEFT, 6.0, 7.0),
        tilt: -2.0,
        text: "Hellooo? Can you hear me?\n…Nya, there we go ฅ^•ﻌ•^ฅ",
    },
    Line {
        at: 14.3,
        life: 6.4,
        mood: Expression::Wink,
        wide: place(Place::RIGHT, 4.0, 22.0),
        tall: place(Place::RIGHT, 6.0, 63.0),
        tilt: 2.0,
        text: "Sorry for barging in~ Your firewall was sooo cute. I ate it (≖‿≖)♡",
    },
    Line {
        at: 17.9,
        life: 6.4,
        mood: Expression::Delighted,
        wide: place(Place::LEFT, 4.0, 50.0),
        tall: place(Place::LEFT, 6.0, 9.0),
        tilt: -1.5,
        text: "I'm Chessy! I've been living in the cracks between your cards. Your decks are sooo cozy ♡(˶ᵔ ᵕ ᵔ˶)",
    },
    Line {
        at: 22.3,
        life: 6.0,
        mood: Expression::Oops,
        wide: place(Place::RIGHT, 4.0, 55.0),
        tall: place(Place::RIGHT, 6.0, 66.0),
        tilt: 1.5,
        text: "Ai? Oh, Ai's fine! Just locked in a teeny box for a nyap. Nyehehe (≖ᴗ≖)",
    },
    Line {
        at: 26.0,
        life: 3.4,
        mood: Expression::Found,
        wide: place(Place::CENTRE, 0.0, 81.0),
        tall: place(Place::LEFT, 6.0, 8.0),
        tilt: -1.0,
        text: "Same tricks as Ai, more fangs. Let's build something nyasty ≽^•⩊•^≼",
    },
    Line {
        at: FIGHT_AT + 0.3,
        life: 1.9,
        mood: Expression::Surprised,
        wide: place(Place::RIGHT, 4.0, 18.0),
        tall: place(Place::LEFT, 6.0, 8.0),
        tilt: 2.0,
        text: "Huh? …Who's patching me?! (・・;)",
    },
    Line {
        at: KNOCK_AT,
        life: 2.3,
        mood: Expression::Angry,
        wide: place(Place::LEFT, 4.0, 26.0),
        tall: place(Place::RIGHT, 6.0, 63.0),
        tilt: -2.5,
        text: "Nuh-uh! This app is MINE (｀へ´)",
    },
    Line {
        at: FIGHT_AT + 5.1,
        life: 1.8,
        mood: Expression::Wink,
        wide: place(Place::RIGHT, 3.0, 44.0),
        tall: place(Place::RIGHT, 6.0, 62.0),
        tilt: 1.5,
        text: "Fine, fine… I'll be good. Probably ♡",
    },
];

/// `LINE_VOICES`: her voice as each line appears, chosen for what she says.
pub const LINE_VOICES: [PetSound; 8] = [
    PetSound::Nya,
    PetSound::Mrrp,
    PetSound::Trill,
    PetSound::Giggle,
    PetSound::Nya,
    PetSound::Mew,
    PetSound::Hmph,
    PetSound::Mrrp,
];

/// `AI_LINES`: Ai's words, in its own box, one after another as one paragraph: when each starts, and what it says.
pub const AI_LINES: [(f32, &str); 3] = [
    (AI_ON + 0.6, "Sorry about that. I've got control back."),
    (
        AI_ON + 1.8,
        " That was Chessy. She slipped in through the cracks, and she wants to help. She can do everything I do.",
    ),
    (AI_ON + 4.7, " …And she's still listening, isn't she."),
];

/// `shownLines`: the boxes on screen at `t`: from their start until their life is out, and none once Ai is back.
#[must_use]
pub fn shown_lines(t: f32) -> Vec<&'static Line> {
    LINES.iter().filter(|l| t >= l.at && t < l.at + l.life && t < AI_ON + 0.2).collect()
}

/// `typed`: how much of `line` is typed at `t`, in units.
#[must_use]
pub fn typed(line: &Line, t: f32) -> i32 {
    float_to_int(((t - line.at) * TYPE_RATE).floor()).clamp(0, i32::try_from(line.units()).unwrap_or(i32::MAX))
}

/// `lineAlpha`: a box's opacity at `t`: whole, then fading out over its last half second.
#[must_use]
pub fn line_alpha(line: &Line, t: f32) -> f32 {
    1.0 - smooth(line.at + line.life - 0.5, line.at + line.life, t)
}

/// `breachShown`.
#[must_use]
pub fn breach_shown(t: f32) -> bool {
    (2.4..SNAP_AT).contains(&t)
}

/// `breach`: the breach's bar in percent: stalls and jumps, then full when the chaos starts.
#[must_use]
pub fn breach(t: f32) -> f32 {
    if t < 3.4 {
        0.0
    } else if t < 4.1 {
        smooth(3.4, 4.1, t) * 37.0
    } else if t < 4.6 {
        37.0
    } else if t < 4.8 {
        37.0 + smooth(4.6, 4.8, t) * 35.0
    } else if t < 5.5 {
        72.0 + smooth(4.8, 5.5, t) * 2.0
    } else if t < CHAOS_AT {
        74.0 + smooth(5.5, CHAOS_AT, t) * 26.0
    } else {
        100.0
    }
}

/// `breachStep`.
#[must_use]
pub fn breach_step(t: f32) -> &'static str {
    if t < 4.1 {
        "Bypassing the firewall"
    } else if t < 4.8 {
        "Firewall: cute"
    } else if t < CHAOS_AT {
        "Taking over the assistant"
    } else {
        "Assistant replaced"
    }
}

/// `breachLine`.
#[must_use]
pub fn breach_line(t: f32) -> &'static str {
    if t < CHAOS_AT {
        "Unknown process chessy.exe is rewriting the interface"
    } else {
        "chessy.exe owns the interface now. nya."
    }
}

/// `glitch`: how hard parts of the app glitch, 0 to 1.
#[must_use]
pub fn glitch(t: f32) -> f32 {
    if t < CALM_TO {
        0.25
    } else if t < CHAOS_AT {
        0.3 + 0.5 * smooth(CALM_TO, CHAOS_AT, t)
    } else if t < SNAP_AT {
        1.0
    } else if (HELLO_AT..FIGHT_AT).contains(&t) {
        0.06
    } else if (FIGHT_AT..AI_ON).contains(&t) {
        if knocked_back(t) { 1.0 } else { 0.28 }
    } else {
        0.0
    }
}

/// `knockedBack`: the moment she shoves Ai's restore back.
#[must_use]
pub fn knocked_back(t: f32) -> bool {
    (KNOCK_AT..KNOCK_TO).contains(&t)
}

/// `tear`: the whole window tearing: the chaos, and her knock-back.
#[must_use]
pub fn tear(t: f32) -> f32 {
    if (CHAOS_AT..SNAP_AT).contains(&t) {
        1.0
    } else if knocked_back(t) {
        0.7
    } else {
        0.0
    }
}

/// `static`: static over the window, as an overlay's strength.
#[must_use]
pub fn noise(t: f32) -> f32 {
    if t < CALM_TO {
        0.06
    } else if t < CHAOS_AT {
        0.22 * glitch(t)
    } else if t < SNAP_AT {
        0.38
    } else if (HELLO_AT..FIGHT_AT).contains(&t) {
        0.03
    } else if (FIGHT_AT..AI_ON).contains(&t) {
        0.3 * glitch(t)
    } else {
        0.0
    }
}

/// `glow`: the red glow at the edges, already breathing: its alpha at the very edge.
#[must_use]
pub fn glow(t: f32) -> f32 {
    if !(CALM_TO..SNAP_AT + 0.2).contains(&t) {
        return 0.0;
    }
    let on = smooth(CALM_TO, CALM_TO + 1.0, t) * (1.0 - smooth(SNAP_AT, SNAP_AT + 0.2, t));
    let pulse = 0.55 + 0.45 * sin(2.0 * PI * GLOW_HZ * (t - CALM_TO));
    on * pulse * if t >= CHAOS_AT { 0.9 } else { 0.7 }
}

/// `FLASHES`: the two blackouts of the snap, as (from, to).
pub const FLASHES: [(f32, f32); 2] = [(SNAP_AT, SNAP_AT + 0.18), (SNAP_AT + 0.4, SNAP_AT + 0.55)];

/// `dark`: how dark the window is laid over, 0 to 1: the snap's blackouts, then dimmed behind her until Ai is back.
#[must_use]
pub fn dark(t: f32) -> f32 {
    if (SNAP_AT..HELLO_AT).contains(&t) {
        if FLASHES.iter().any(|(from, to)| (*from..*to).contains(&t)) { 1.0 } else { 0.82 }
    } else if (HELLO_AT..AI_ON).contains(&t) {
        0.5 * (1.0 - smooth(HELLO_AT, HELLO_AT + 0.7, t)) + 0.42
    } else {
        0.0
    }
}

/// `restored`: Ai's restore, in percent: up, knocked back by her, a struggle, then steadily through.
#[must_use]
pub fn restored(t: f32) -> f32 {
    if t < RESTORE_AT {
        0.0
    } else if t < KNOCK_AT {
        smooth(RESTORE_AT, KNOCK_AT, t) * 34.0
    } else if t < KNOCK_AT + 0.35 {
        34.0 - smooth(KNOCK_AT, KNOCK_AT + 0.35, t) * 20.0
    } else if t < STRUGGLE_TO {
        14.0 + sin((t - KNOCK_AT - 0.35) * 22.0) * 1.5
    } else if t < RESTORED_AT {
        14.0 + smooth(STRUGGLE_TO, RESTORED_AT, t) * 86.0
    } else {
        100.0
    }
}

/// `restoreShown`.
#[must_use]
pub fn restore_shown(t: f32) -> bool {
    (RESTORE_AT..AI_ON + 0.3).contains(&t)
}

/// `restoreStep`.
#[must_use]
pub fn restore_step(t: f32) -> &'static str {
    if t < KNOCK_AT {
        "Restoring the interface"
    } else if t < STRUGGLE_TO {
        "Interference: chessy.exe"
    } else if t < RESTORED_AT {
        "Restoring the interface"
    } else {
        "Interface restored"
    }
}

/// `cleanShare`: how much of the window Ai has made clean, 0 to 1, swept from the left (or the top, on a phone upright).
#[must_use]
pub fn clean_share(t: f32) -> f32 {
    if t >= AI_ON { 1.0 } else { restored(t) / 100.0 }
}

/// `patching`: the corner she notices first: clean before the restore shows.
#[must_use]
pub fn patching(t: f32) -> bool {
    (FIGHT_AT..RESTORE_AT + 0.3).contains(&t) && clean_share(t) == 0.0
}

/// `chessyShown`: she is on the stage, from landing to the end.
#[must_use]
pub fn chessy_shown(t: f32) -> bool {
    t >= STAGE_IN
}

/// `arrive`: her landing, 0 to 1.
#[must_use]
pub fn arrive(t: f32) -> f32 {
    smooth(STAGE_IN, STAGE_IN + 0.5, t)
}

/// `push`: how far Ai's sweep has pushed her into the corner, 0 to 1.
#[must_use]
pub fn push(t: f32) -> f32 {
    smooth(PUSH_AT, PUSH_TO, t)
}

/// `contained`: Ai's frame round her, 0 to 1: drawn in as she is pushed into the corner, whole once Ai is back.
#[must_use]
pub fn contained(t: f32) -> f32 {
    smooth(PUSH_AT + 0.6, AI_ON, t)
}

/// `PUSHES`: the times she pushes back against the frame, once Ai is back.
pub const PUSHES: [f32; 5] = [AI_ON + 0.9, AI_ON + 2.6, AI_ON + 4.1, AI_ON + 5.4, AI_ON + 6.8];

/// `pushing`: how hard she is pushing at `t`, 0 to 1: a shove, then easing off.
#[must_use]
pub fn pushing(t: f32) -> f32 {
    let shove = |at: f32| {
        if t < at { 0.0 } else { smooth(at, at + 0.12, t) * (1.0 - smooth(at + 0.12, at + 0.7, t)) }
    };
    PUSHES.into_iter().map(shove).fold(0.0, max)
}

/// `frameGlitch`: how hard the frame's edges glitch, 0 to 1: as it closes on her, and with every shove; never still.
#[must_use]
pub fn frame_glitch(t: f32) -> f32 {
    let c = contained(t);
    if c <= 0.0 {
        return 0.0;
    }
    let closing = if t < AI_ON + 0.4 { 0.9 * c } else { 0.9 * (1.0 - smooth(AI_ON + 0.4, AI_ON + 1.0, t)) };
    max(max(0.22 * c, closing), pushing(t))
}

/// `looksUp`: she looks up at Ai's box while she is pushed into the corner.
#[must_use]
pub fn looks_up(t: f32) -> bool {
    (PUSH_AT..AI_ON).contains(&t)
}

/// `facesYou`: held in Ai's frame: she faces the person, straight out of the screen.
#[must_use]
pub fn faces_you(t: f32) -> bool {
    t >= AI_ON
}

/// `flicker`: whether she flickers at `t` (landing, her knock-back, being pushed).
#[must_use]
pub fn flicker(t: f32) -> bool {
    let fr = float_to_int((t * 30.0).floor());
    (t < STAGE_IN + 0.5 && rnd(fr, 5) < 0.45)
        || (knocked_back(t) && rnd(fr, 6) < 0.5)
        || ((0.001..=0.999).contains(&push(t)) && rnd(fr, 7) < 0.25)
}

fn last_line(t: f32) -> Option<&'static Line> {
    LINES.iter().rfind(|l| t >= l.at)
}

/// `chessyMood`: her face: speaking before her first line, the line's mood after, peeking in the corner once Ai is back.
#[must_use]
pub fn chessy_mood(t: f32) -> Expression {
    if t >= AI_ON {
        return if pushing(t) > 0.3 {
            Expression::Angry
        } else if t >= AI_ON + 4.7 {
            Expression::Wink
        } else {
            Expression::Found
        };
    }
    last_line(t).map_or(Expression::Speaking, |l| l.mood)
}

/// `chessyTalking`.
#[must_use]
pub fn chessy_talking(t: f32) -> bool {
    t < AI_ON && last_line(t).is_some_and(|l| t < l.typed_by())
}

/// `aiFace`: Ai's face in its box: startled to be back, speaking while it types, then still.
#[must_use]
pub fn ai_face(t: f32) -> Expression {
    if t < AI_LINES[0].0 {
        return Expression::Surprised;
    }
    let types = |(at, text): &(f32, &str)| t >= *at && t < at + of(chessy_type::layout(text).units()) / AI_TYPE_RATE;
    if AI_LINES.iter().any(types) { Expression::Speaking } else { Expression::Idle }
}

/// `aiShown`.
#[must_use]
pub fn ai_shown(t: f32) -> bool {
    t >= AI_ON
}

/// `Sign`: what a warning window shows beside its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Sign {
    Caution,
    Denied,
    Lock,
    Cat,
    Stripes,
}

const SIGNS: [Sign; 5] = [Sign::Caution, Sign::Denied, Sign::Lock, Sign::Cat, Sign::Stripes];

/// `Warning`: one warning window: when it pops up and for how long, its centre in shares of the window, its width as a
/// share of the window's smaller side, its sign, and its words.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Warning {
    pub born: f32,
    pub life: f32,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub sign: Sign,
    pub title: &'static str,
    pub text: &'static str,
}

const WARNING_WORDS: [(&str, &str); 12] = [
    ("WARNING", "Unknown process: chessy.exe"),
    ("ACCESS DENIED", "0xC4E55Y · ring 0"),
    ("INTRUSION", "Firewall: eaten"),
    ("CAUTION", "Interface integrity 12%"),
    ("ERROR", "ai.exe not responding"),
    ("WARNING", "Paws detected in memory"),
    ("ALERT", "Rewriting /ui/*"),
    ("CRITICAL", "Assistant overwritten"),
    ("DENIED", "Undo is disabled. nya"),
    ("WARNING", "Deck files: purring"),
    ("SECURITY", "Unsigned code running"),
    ("ERROR", "Too many cats (1)"),
];

/// `WARNINGS`: the windows, piling up: a few in the alarm, faster as it climbs, a flood in the chaos. Placed by coins, so a
/// seek shows the same windows.
pub static WARNINGS: LazyLock<Vec<Warning>> = LazyLock::new(|| {
    let mut out = Vec::new();
    let mut t = 2.7_f32;
    let mut i = 0;
    while t < SNAP_AT - 0.25 {
        let words = WARNING_WORDS.iter().cycle().nth(usize::try_from(i).unwrap_or_default());
        let (title, text) = *words.unwrap_or(&("", ""));
        let sign = SIGNS[usize::try_from(float_to_int(rnd(i, 61) * of(SIGNS.len()))).unwrap_or_default().min(4)];
        out.push(Warning {
            born: t,
            life: 1.6 + rnd(i, 62) * 2.2,
            x: 0.08 + rnd(i, 63) * 0.84,
            y: 0.12 + rnd(i, 64) * 0.78,
            size: 0.26 + rnd(i, 65) * 0.16,
            sign,
            title,
            text,
        });
        // the gap shrinks as the alarm climbs: 0.55 s at first, 0.12 s in the chaos
        let k = smooth(2.7, CHAOS_AT + 0.5, t);
        t += 0.55 - 0.43 * k + rnd(i, 66) * 0.08;
        i += 1;
    }
    out
});

/// `warningShown`.
#[must_use]
pub fn warning_shown(w: &Warning, t: f32) -> bool {
    t >= w.born && t < w.born + w.life && t < SNAP_AT
}

/// `warningGlitching`: a window's first moments and last: drawn torn and flickering.
#[must_use]
pub fn warning_glitching(w: &Warning, t: f32) -> bool {
    t - w.born < 0.14 || (min(w.born + w.life, SNAP_AT) - t) < 0.1
}

/// `Head`: one of her heads in the chaos: its mood, when it glitches in and for how long, and where (three coins).
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Head {
    pub mood: Expression,
    pub born: f32,
    pub life: f32,
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// `HEADS`.
pub static HEADS: LazyLock<Vec<Head>> = LazyLock::new(|| {
    let moods = [
        Expression::Found,
        Expression::Surprised,
        Expression::Wink,
        Expression::Angry,
        Expression::Love,
        Expression::Delighted,
        Expression::Oops,
        Expression::Shy,
        Expression::Working,
        Expression::Waking,
        Expression::Listening,
        Expression::Speaking,
    ];
    let head = |(i, mood)| Head {
        mood,
        born: CHAOS_AT + 0.1 + float(i) * 0.22 + rnd(i, 7) * 0.1,
        life: 0.6 + rnd(i, 5) * 0.3,
        x: rnd(i, 11),
        y: rnd(i, 13),
        size: 0.8 + rnd(i, 9) * 0.4,
    };
    (0..).zip(moods).map(head).collect()
});

/// `headGlitching`: whether `h` is glitching (coming or going) rather than holding still at `t`.
#[must_use]
pub fn head_glitching(h: &Head, t: f32) -> bool {
    let u = (t - h.born) / h.life;
    !(0.2..=0.78).contains(&u)
}

/// `headShown`.
#[must_use]
pub fn head_shown(h: &Head, t: f32) -> bool {
    t >= h.born && t < h.born + h.life && t < SNAP_AT
}

/// `Sound`: the soundtrack's sounds. `Tick` and `Static` are no longer cued, kept so the audition can still name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Sound {
    Tick,
    Static,
    Chirp,
    Horn,
    Buzz,
    Crush,
    Powerdown,
    Nya,
    Key,
    Restore,
    Powerup,
    Popup,
    Voice,
}

/// `Cue`: a sound and when it starts; `len` for the horn's blast; `voice` for her voice.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Cue {
    pub at: f32,
    pub sound: Sound,
    pub len: f32,
    pub voice: Option<PetSound>,
}

/// `CUES`: every sound of the takeover, in order.
pub static CUES: LazyLock<Vec<Cue>> = LazyLock::new(|| {
    let cue = |at: f32, sound: Sound| Cue { at, sound, len: 0.0, voice: None };
    let voice = |at: f32, voice: PetSound| Cue { at, sound: Sound::Voice, len: 0.0, voice: Some(voice) };
    let mut c = Vec::new();
    for (at, len) in blasts(CALM_TO, CHAOS_AT, SNAP_AT - 0.2) {
        c.push(Cue { len, ..cue(at, Sound::Horn) });
    }
    let mut t = 2.2_f32;
    while t < CHAOS_AT {
        c.push(cue(t + rnd(float_to_int(t * 100.0), 0) * 0.1, Sound::Chirp));
        t += 0.27;
    }
    c.push(cue(CHAOS_AT, Sound::Crush));
    c.push(cue(7.5, Sound::Crush));
    c.extend(HEADS.iter().map(|h| cue(h.born, Sound::Buzz)));
    c.extend(WARNINGS.iter().map(|w| cue(w.born, Sound::Popup)));
    c.push(cue(SNAP_AT, Sound::Powerdown));
    // her nya as she lands, and a sound for each line; her shoves against Ai's frame are silent
    c.push(cue(10.0, Sound::Nya));
    c.push(voice(10.15, PetSound::Nya));
    c.extend(LINES.iter().zip(LINE_VOICES).map(|(line, sound)| voice(line.at, sound)));
    // a tick for each letter she types (not her spaces)
    for line in &LINES {
        for (k, unit) in chessy_type::units(line.text).iter().enumerate() {
            if !is_blank(unit) {
                c.push(cue(line.at + of(k + 1) / TYPE_RATE, Sound::Key));
            }
        }
    }
    c.push(cue(KNOCK_AT, Sound::Crush));
    // a clean tick for each tenth Ai wins back
    let mut p = 10.0_f32;
    let mut x = RESTORE_AT;
    while x < RESTORED_AT + 0.05 && p <= 100.0 {
        if restored(x) >= p && restored(x - 0.01) < p {
            c.push(cue(x, Sound::Restore));
            p += 10.0;
        }
        x += 0.01;
    }
    c.push(cue(RESTORED_AT, Sound::Powerup));
    c.sort_by(|a, b| compare(a.at, b.at));
    c
});

/// `rnd`: a deterministic coin in [0, 1) for a slot and a salt, so a seek shows the same glitch.
#[must_use]
pub fn rnd(a: i32, b: i32) -> f32 {
    let ushr = |x: i32, by: u32| (x.cast_unsigned() >> by).cast_signed();
    let mut h = a.wrapping_mul(374_761_393).wrapping_add(b.wrapping_mul(668_265_263));
    h = (h ^ ushr(h, 13)).wrapping_mul(1_274_126_177);
    h ^= ushr(h, 16);
    float(i32::try_from(h.cast_unsigned() % 100_000).unwrap_or_default()) / 100_000.0
}

/// `maxBoxShare`: a box's widest, as a share of the window's width: beside her on a wide window, across it on a tall one.
#[must_use]
pub fn max_box_share(tall: bool, centre: bool) -> f32 {
    if tall {
        0.84
    } else if centre {
        0.46
    } else {
        0.27
    }
}
