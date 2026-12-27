//! The wrong ports of a sum of money as a person types it (`core/ai/usage/Dollars.kt`): `typed-dollars`.

use super::Mutant;

const FILE: &str = "crates/neue-core/src/ai/usage/dollars.rs";

/// The wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "        '.' | ',' => Some(c),",
        to: "        '.' => Some(c),
        ',' => None,",
        what: "a comma that is no mark",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "last.len() <= 2 &&",
        to: "last.len() <= 3 &&",
        what: "three figures after a comma taken for cents",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: " && !marks[..marks.len() - 1].contains(&mark));",
        to: ");",
        what: "a mark that parts thousands and cents both",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "    if end == Some('.') && !decimal && marks.len() == 1 {",
        to: "    if false {",
        what: "one point and three figures guessed at",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "    if marks.windows(2).any(|two| two[0] != two[1]) {",
        to: "    if false {",
        what: "thousands parted two ways in one sum",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "(1..=3).contains(&first.len()) && ",
        to: "",
        what: "more than three figures before the first thousands",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "!first.starts_with('0') && ",
        to: "",
        what: "0,500 taken for five hundred",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: " && runs[1..].iter().all(|r| r.len() == 3);",
        to: ";",
        what: "thousands of any length",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: " || runs.len() == 1 && first.is_empty() && last.is_empty() {",
        to: " {",
        what: "a point alone taken for nothing at all",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "format!(\"{last:0<2}\")",
        to: "format!(\"{last:0>2}\")",
        what: "2.5 read as two dollars and five cents",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "        ' ' | '\\u{a0}' | '\\u{2009}' | '\\u{202f}' => Some(' '),",
        to: "        ' ' => Some(' '),",
        what: "a space that holds a number together not known",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "text.strip_prefix('$').unwrap_or(text)",
        to: "text.trim_start_matches('$')",
        what: "two dollar signs let by",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "whole.len() > 12",
        to: "whole.len() > 15",
        what: "a sum past every limit worked out",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "(dollars * 100.0).round_ties_even()",
        to: "(dollars * 100.0).round()",
        what: "half a cent rounded another way",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "    if cents > MOST {",
        to: "    if cents >= MOST {",
        what: "the most a sum may be not said",
    },
    Mutant {
        lane: "typed-dollars",
        file: FILE,
        from: "pub const ROOM: usize = 16;",
        to: "pub const ROOM: usize = 7;",
        what: "a field that lets go of what does not fit seven characters",
    },
];
