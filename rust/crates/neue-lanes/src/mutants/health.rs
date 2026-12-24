//! R7.14's wrong ports, the app's own health: `frame-stats`.

use super::Mutant;

const STATS: &str = "crates/neue-core/src/motion/frame_stats.rs";

/// The wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "if previous == 0 || interval <= 0 {",
        to: "if interval <= 0 {",
        what: "the first frame timed from the clock's own beginning",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "interval <= 0 {",
        to: "interval < 0 {",
        what: "two frames of one moment an interval of nothing",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "interval > GAP_NS",
        to: "interval >= GAP_NS",
        what: "a frame of exactly a second taken for a gap",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "            self.intervals.clear();\n            self.next = 0;\n            return;",
        to: "            return;",
        what: "the frames before a gap kept beside those after it",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "            self.next = 0;\n            return;",
        to: "            return;",
        what: "a new count begun in the middle of the ring",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "std::mem::replace(&mut self.last, frame)",
        to: "if self.last == 0 { std::mem::replace(&mut self.last, frame) } else { self.last }",
        what: "every frame timed from the first",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "self.next = (self.next + 1) % self.size;",
        to: "self.next = 0;",
        what: "the newest interval always written over the same one",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: "sorted[(count - 1) / 2]",
        to: "sorted[count / 2]",
        what: "the upper of two middle frames",
    },
    Mutant {
        lane: "frame-stats",
        file: STATS,
        from: ".ceil()) - 1;",
        to: ".floor()) - 1;",
        what: "one frame in twenty rounded down",
    },
    Mutant { lane: "frame-stats", file: STATS, from: "* 1e9 /", to: "* 1e6 /", what: "frames a millisecond" },
];
