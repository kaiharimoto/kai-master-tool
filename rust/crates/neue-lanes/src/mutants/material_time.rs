//! `material-time`'s wrong ports.

use super::Mutant;

const TIME: &str = "crates/neue-core/src/look/material/cadence.rs";
const TILE: &str = "crates/neue-core/src/look/material/tile.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "self.rest_from.unwrap_or(wall) - self.rested",
        to: "wall - self.rested",
        what: "a rest that is time to the ground",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "self.now_ms(wall.max(self.woke))",
        to: "self.now_ms(wall)",
        what: "an input from before the wake put into the rest",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "        self.rest_from.get_or_insert(wall);",
        to: "        self.rest_from = Some(wall);",
        what: "a rest begun again by each word of it",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "        self.last_step = self.awake(wall);\n",
        to: "",
        what: "the first step after a rest spanning what was before it",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: ".min(4 * PERIOD)",
        to: ".min(8 * PERIOD)",
        what: "a late step that jumps",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "        if self.due <= awake {\n            self.due = awake + PERIOD;\n        }\n",
        to: "",
        what: "a late step made up twice",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "settings.speed * rate * steps / STEPS",
        to: "settings.speed * steps / STEPS",
        what: "a ground no slower under a dialog",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "        if self.n < WINDOW || wall - self.changed < self.hold {",
        to: "        if self.n < WINDOW {",
        what: "a rung not held",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "let median = sorted[WINDOW / 2];",
        to: "let median = sorted[WINDOW - 1];",
        what: "one slow step taken for them all",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "rate if rate >= 7.5 => 2,",
        to: "rate if rate >= 7.500_001 => 2,",
        what: "the bound a rung further down",
    },
    Mutant {
        lane: "material-time",
        file: TIME,
        from: "self.rung.min(3)",
        to: "self.rung",
        what: "a fourth step skipped on the last rung",
    },
    Mutant {
        lane: "material-time",
        file: TILE,
        from: "        self.field.clone_from(&other.field);\n",
        to: "",
        what: "another field at the other pixel",
    },
    Mutant {
        lane: "material-time",
        file: TILE,
        from: "        self.pointer.clone_from(&other.pointer);\n",
        to: "",
        what: "the pointer left behind",
    },
    Mutant {
        lane: "material-time",
        file: TILE,
        from: "        self.set_holds(&other.holds);\n",
        to: "",
        what: "a menu held at one pixel alone",
    },
];
