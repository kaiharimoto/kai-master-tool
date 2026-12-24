//! The wrong ports of `duel-stores`: each a file a page would then lose, misread or write over.

use super::Mutant;

const LADDER: &str = "crates/neue-core/src/duel/search/ladder/ladder.rs";
const PUZZLE: &str = "crates/neue-core/src/duel/mapper/puzzle/map_puzzle.rs";
const GOAL: &str = "crates/neue-core/src/duel/mapper/puzzle/board_goal.rs";
const LIBRARY: &str = "crates/neue-core/src/duel/mapper/board_library.rs";
const RUN: &str = "crates/neue-core/src/duel/mapper/mapper.rs";
const SUITE: &str = "crates/neue-core/src/duel/mapper/stress/stress_suite.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "duel-stores",
        file: LADDER,
        from: "\"pairing\" => pub pairing: i32 = 1,",
        to: "\"pairing\" => pub pairing: i32 = 2,",
        what: "a game kept before seats were named by place pooled with the rest",
    },
    Mutant {
        lane: "duel-stores",
        file: LADDER,
        from: "ignore_unknown_keys: true, encode_defaults: true,",
        to: "ignore_unknown_keys: true,",
        what: "a book written without what is at its default",
    },
    Mutant {
        lane: "duel-stores",
        file: PUZZLE,
        from: ".ok().filter(|p| SEATS.contains(&p.seat))",
        to: ".ok()",
        what: "a puzzle for a seat the table does not have",
    },
    Mutant {
        lane: "duel-stores",
        file: PUZZLE,
        from: "\"goal\" always => pub goal",
        to: "\"goal\" => pub goal",
        what: "a puzzle written without its goal",
    },
    Mutant {
        lane: "duel-stores",
        file: GOAL,
        from: "TheirAnswers(Left) = \"their-answers\",",
        to: "TheirAnswers(Left) = \"their-hand\",",
        what: "a goal under a name Kotlin does not know",
    },
    Mutant {
        lane: "duel-stores",
        file: LIBRARY,
        from: ".ok().map(|l| l.rekeyed())",
        to: ".ok()",
        what: "a library keyed by an older version read by its old keys",
    },
    Mutant {
        lane: "duel-stores",
        file: LIBRARY,
        from: "\"keys\" always => pub keys: i32",
        to: "\"keys\" => pub keys: i32",
        what: "a library that does not say what its boards are keyed by",
    },
    Mutant {
        lane: "duel-stores",
        file: RUN,
        from: "\"deal\" => pub deal: i32 = 1,",
        to: "\"deal\" => pub deal: i32 = 2,",
        what: "a run kept before hands were dealt by key read as dealt by it",
    },
    Mutant {
        lane: "duel-stores",
        file: SUITE,
        from: "ignore_unknown_keys: true, pretty_print: true,",
        to: "ignore_unknown_keys: true,",
        what: "a suite written on one line",
    },
];
