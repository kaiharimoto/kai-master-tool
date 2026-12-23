//! Ai's avatar on the World's desktop, R7.6a: `world-avatar`, `world-path`, `world-status` and `world-icons`.

use super::Mutant;

const PILOT: &str = "crates/neue-core/src/world/desk/avatar_pilot.rs";
const TARGET: &str = "crates/neue-core/src/world/desk/avatar_target.rs";
const PATH: &str = "crates/neue-core/src/world/desk/avatar_path.rs";
const EASE: &str = "crates/neue-core/src/motion/family_ease.rs";
const LEAN: &str = "crates/neue-core/src/motion/desk_lean.rs";
const STATUS: &str = "crates/neue-core/src/world/desk/avatar_status.rs";
const ICONS: &str = "crates/neue-core/src/world/desk/world_icons.rs";
const MANIFEST: &str = "crates/neue-core/src/world/apps/app_manifest.rs";

/// The wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "world-avatar",
        file: PILOT,
        from: "self.waiting.len() >= 2",
        to: "self.waiting.len() >= 3",
        what: "the avatar two routes behind",
    },
    Mutant {
        lane: "world-avatar",
        file: PILOT,
        from: "            self.steps.clear();\n        }\n    }",
        to: "        }\n    }",
        what: "the old route walked to its end",
    },
    Mutant {
        lane: "world-avatar",
        file: PILOT,
        from: "if self.steps.is_empty() { DWELL_MS } else { PASS_MS }",
        to: "DWELL_MS",
        what: "as long at a place on the way",
    },
    Mutant { lane: "world-avatar", file: PILOT, from: "&& self.status != WAKING", to: "", what: "asleep as it wakes" },
    Mutant {
        lane: "world-avatar",
        file: PILOT,
        from: "if !desk.is_open(&key) {",
        to: "if desk.is_open(&key) {",
        what: "an open window opened again",
    },
    Mutant {
        lane: "world-avatar",
        file: PILOT,
        from: "if t.anchor == Anchor::Home { t }",
        to: "if false { t }",
        what: "the walk home with something to say",
    },
    Mutant {
        lane: "world-avatar",
        file: PILOT,
        from: ".or_else(|| self.steps.pop_back())",
        to: "",
        what: "skipping ahead to nowhere",
    },
    Mutant {
        lane: "world-avatar",
        file: TARGET,
        from: "matches!(anchor, Anchor::Icon | Anchor::Cell)",
        to: "matches!(anchor, Anchor::Icon)",
        what: "a closed window's cell forgotten",
    },
    Mutant {
        lane: "world-avatar",
        file: TARGET,
        from: "(r.w * 0.3).min(120.0)",
        to: "r.w * 0.3",
        what: "a wide title bar's far side",
    },
    Mutant {
        lane: "world-avatar",
        file: TARGET,
        from: "first_min(there, |p| p.distance_to(from))",
        to: "there.into_iter().next()",
        what: "the icon and not the nearer",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: "here.plus(heading.times(d * 0.5))",
        to: "here.plus(point).times(0.5)",
        what: "a new target with a corner in its way",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: "self.last_step.map_or(now, |last| last.max(now))",
        to: "now",
        what: "a clock that goes back",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: "if next.distance_to(f) < SETTLED { f } else { next }",
        to: "next",
        what: "never there",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: "now.wrapping_add(SKIP_MS) < self.end_ms()",
        to: "true",
        what: "a hop nearly done begun again",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: "self.landed_at = if self.hopping { None } else { Some(now) };",
        to: "self.landed_at = None;",
        what: "a short hop never landed",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: ".wrapping_add(FRAME_SLACK)",
        to: "",
        what: "no frame for the last place",
    },
    Mutant {
        lane: "world-path",
        file: PATH,
        from: "DeskPoint::new(mid.x, mid.y - 2.0 * lift(d))",
        to: "DeskPoint::new(mid.x, mid.y - lift(d))",
        what: "an arc half as high",
    },
    Mutant {
        lane: "world-path",
        file: EASE,
        from: "for _ in 0..8 {",
        to: "for _ in 0..3 {",
        what: "three rounds of eight",
    },
    Mutant {
        lane: "world-path",
        file: LEAN,
        from: "if dt_seconds <= 0.0 {\n        return current;\n    }\n",
        to: "",
        what: "a moment before now",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "if ok {\n        ended(Kind::Succeeded, \"Ran\")",
        to: "if ok && !error.starts_with(PYTHON_OFF) {\n        ended(Kind::Succeeded, \"Ran\")",
        what: "a run that went well blocked",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "since > at && !(d.kind == Kind::Done && ended.kind != Kind::Succeeded)",
        to: "since > at",
        what: "Done over a failure",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: ".filter(|d| d.kind != Kind::Waiting)",
        to: "",
        what: "a question answered still waited on",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "before.iter().rev().skip(1)",
        to: "before.iter().rev().skip(2)",
        what: "a part too many left out",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "!s.speaks_up() && at.recede && at.person_took_over",
        to: "at.recede && at.person_took_over",
        what: "a question said with a sign alone",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: ">= (at.x - half) - b.x",
        to: "< (at.x - half) - b.x",
        what: "the plate on the narrower side",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "(digits.len() - i).is_multiple_of(3)",
        to: "i.is_multiple_of(3)",
        what: "threes from the front",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "(1..=5).contains(&ending.len())",
        to: "(1..=6).contains(&ending.len())",
        what: "an ending of six",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "narrow((1.0 - (2.0",
        to: "narrow((1.0 + (2.0",
        what: "breathed out at the start",
    },
    Mutant {
        lane: "world-status",
        file: STATUS,
        from: "kotlin::length(&self.verb) + 1)",
        to: "kotlin::length(&self.verb))",
        what: "no room for the space after the verb",
    },
    Mutant {
        lane: "world-icons",
        file: ICONS,
        from: "AvatarSign::Show => PAGE_CHART,",
        to: "AvatarSign::Show => PAGE_IMAGE,",
        what: "a page shown as a picture",
    },
    Mutant {
        lane: "world-icons",
        file: ICONS,
        from: "(16, 11), (16, 14)",
        to: "(16, 11), (16, 13)",
        what: "a tick a unit short",
    },
    Mutant {
        lane: "world-icons",
        file: ICONS,
        from: ".take(2).collect();\n    if !clean",
        to: ".take(3).collect();\n    if !clean",
        what: "three letters",
    },
    Mutant {
        lane: "world-icons",
        file: ICONS,
        from: "kotlin::lowercase(kotlin::trim(g))",
        to: "g.to_string()",
        what: "a glyph asked for loudly",
    },
    Mutant {
        lane: "world-icons",
        file: MANIFEST,
        from: "kotlin::lowercase(kotlin::trim(id))",
        to: "id.to_string()",
        what: "a kind asked for loudly",
    },
];
