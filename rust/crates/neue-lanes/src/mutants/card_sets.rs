//! `card-sets`'s and `file-names`'s wrong ports.

use super::Mutant;

const NAMES: &str = "crates/neue-core/src/ydk/file_names.rs";
const SETS: &str = "crates/neue-core/src/remote/card_set_release.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    Mutant {
        lane: "card-sets",
        file: SETS,
        from: "(date, set.cards) > (day, held.cards)",
        to: "(date, set.cards) >= (day, held.cards)",
        what: "the last of two sets as large on one day",
    },
    Mutant {
        lane: "card-sets",
        file: SETS,
        from: "is_day(date) && *date <= today",
        to: "is_day(date)",
        what: "a set that is not out yet",
    },
    Mutant {
        lane: "card-sets",
        file: SETS,
        from: "is_day(date) && *date <= today",
        to: "*date <= today",
        what: "a set out on a day that is none",
    },
    Mutant {
        lane: "card-sets",
        file: SETS,
        from: "\"set_code\" if !null =>",
        to: "\"set_code\" =>",
        what: "a code of null that is an error",
    },
    Mutant {
        lane: "file-names",
        file: NAMES,
        from: "encode_utf16().count() <= ENDING",
        to: "encode_utf16().count() < ENDING",
        what: "an ending of twelve taken for the name's own words",
    },
    Mutant {
        lane: "file-names",
        file: NAMES,
        from: "MOST_BYTES - ending.len()",
        to: "MOST_BYTES",
        what: "the ending put past the most a name may hold",
    },
    Mutant { lane: "file-names", file: NAMES, from: "|| c.is_control()", to: "", what: "a line end in a file's name" },
    Mutant {
        lane: "file-names",
        file: NAMES,
        from: "    let ending = ending.trim_end_matches(ENDS);\n",
        to: "    let ending = ending.as_str();\n",
        what: "a dot left at the end of all",
    },
];
