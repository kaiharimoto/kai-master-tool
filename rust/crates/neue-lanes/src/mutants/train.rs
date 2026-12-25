//! The wrong ports of `train-gate`, `train-words`, `train-prior`, `train-loop` and `mapper-files`: each a network put in use
//! that did not earn it, a held-out hand trained on, or a run that does not go on from where it stopped.

use super::Mutant;

const GATE: &str = "crates/neue-core/src/duel/mapper/train/train_gate.rs";
const SET: &str = "crates/neue-core/src/duel/mapper/train/gate_set.rs";
const LADDER: &str = "crates/neue-core/src/duel/mapper/train/train_ladder.rs";
const LOOP: &str = "crates/neue-core/src/duel/mapper/train/train_loop.rs";
const PRIOR: &str = "crates/neue-core/src/duel/mapper/train/net_prior.rs";
const LINK: &str = "crates/neue-core/src/duel/mapper/train/trainer_link.rs";
const WORDS: &str = "crates/neue-core/src/duel/mapper/train/train_words.rs";
const PLAN: &str = "crates/neue-core/src/duel/mapper/train/hardware_plan.rs";
const EXPORT: &str = "crates/neue-core/src/duel/mapper/training_export.rs";
const FILES: &str = "crates/neue-core/src/duel/mapper/mapper_files.rs";
const COMPARE: &str = "crates/neue-core/src/duel/mapper/compare/compare_words.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- train-gate ----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "train-gate",
        file: GATE,
        from: "c > cur * (1.0 + ERROR_SLACK) + 1e-9 && c > ERROR_NEGLIGIBLE",
        to: "c > cur * (1.0 + ERROR_SLACK) + 1e-9",
        what: "a network failed for a fiftieth of a card",
    },
    Mutant {
        lane: "train-gate",
        file: GATE,
        from: "} else if !regressed.is_empty() {",
        to: "} else if regressed.len() > 1 {",
        what: "a network in use that lost a board the person kept",
    },
    Mutant {
        lane: "train-gate",
        file: GATE,
        from: "(why, promote) = if n < MIN_HANDS {",
        to: "(why, promote) = if n + 1 < MIN_HANDS {",
        what: "a verdict on one hand too few",
    },
    Mutant {
        lane: "train-gate",
        file: GATE,
        from: "} else if p < bar {",
        to: "} else if p < ALPHA {",
        what: "every try given the whole of one five percent",
    },
    Mutant {
        lane: "train-gate",
        file: LADDER,
        from: "out.in_use = candidate.version;\n            out.attempts = 0;",
        to: "out.in_use = candidate.version;",
        what: "the tries before a promotion held against the next network",
    },
    Mutant {
        lane: "train-gate",
        file: LADDER,
        from: "self.versions.iter().map(|v| v.version).max().unwrap_or(0)",
        to: "self.versions.last().map_or(0, |v| v.version)",
        what: "a network given another's number",
    },
    // ---- train-words ---------------------------------------------------------------------------------------------------
    Mutant {
        lane: "train-words",
        file: LINK,
        from: "stopped: b(\"stopped\", false),",
        to: "stopped: b(\"stopped\", true),",
        what: "a trainer that finished taken as stopped",
    },
    Mutant {
        lane: "train-words",
        file: LINK,
        from: "TrainEvent::Eval(eval) if eval.held_out => self.evals.push(eval),",
        to: "TrainEvent::Eval(eval) => self.evals.push(eval),",
        what: "a measure on the records trained on taken for a held-out one",
    },
    Mutant {
        lane: "train-words",
        file: LINK,
        from: "least(recent) >= least(before) - 1e-6",
        to: "least(recent) > least(before)",
        what: "a curve that has only just stopped falling said to fall",
    },
    Mutant {
        lane: "train-words",
        file: PLAN,
        from: "let slow = p.steps_per_s > 0.0 && p.steps_per_s <= SLOW_STEPS;",
        to: "let slow = p.steps_per_s <= SLOW_STEPS;",
        what: "a card nobody measured called slow",
    },
    Mutant {
        lane: "train-words",
        file: PLAN,
        from: "if plan.personal { plan.clone() } else",
        to: "if false { plan.clone() } else",
        what: "the person's own plan lost at the next probe",
    },
    Mutant {
        lane: "train-words",
        file: WORDS,
        from: "rfind(|l| !kotlin::is_blank(l))",
        to: "find(|l| !kotlin::is_blank(l))",
        what: "a warning before the answer read as the answer",
    },
    // ---- train-prior ---------------------------------------------------------------------------------------------------
    Mutant {
        lane: "train-prior",
        file: PRIOR,
        from: "out.sort_by(|a, b| jcompare(of(*b), of(*a)));",
        to: "out.sort_by(|a, b| jcompare(of(*a), of(*b)));",
        what: "the move the network likes least tried first",
    },
    Mutant {
        lane: "train-prior",
        file: PRIOR,
        from: "out.extend(scored..count);",
        to: "",
        what: "the moves past the sixty-fourth never tried",
    },
    Mutant {
        lane: "train-prior",
        file: PRIOR,
        from: ".filter(|s| s.key == key && s.moves == moves)",
        to: ".filter(|s| s.key == key)",
        what: "one position's order given to other moves",
    },
    Mutant {
        lane: "train-prior",
        file: PRIOR,
        from: "if net.vocab_hash() != hash {",
        to: "if net.vocab_hash().is_empty() {",
        what: "a network of another deck used",
    },
    Mutant {
        lane: "train-prior",
        file: EXPORT,
        from: "added.sort_unstable();",
        to: "",
        what: "cards numbered in the order the deck lists them",
    },
    Mutant {
        lane: "train-prior",
        file: EXPORT,
        from: "let mut all = ai::distinct(previous.iter().copied());\n",
        to: "let mut all: Vec<i32> = Vec::new();\n",
        what: "a card given another number as the deck changes",
    },
    Mutant {
        lane: "train-prior",
        file: EXPORT,
        from: "if !mapped.reach_exact {\n        return Vec::new();\n    }",
        to: "",
        what: "a map cut short trained on",
    },
    // ---- train-loop ----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "ladder.gates.iter().rfind(|g| g.candidate == made.version)",
        to: "ladder.gates.iter().rfind(|g| g.candidate == -1)",
        what: "a network judged once judged again, against itself",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "deals.retain(|d| !held.holds(d));",
        to: "",
        what: "a held-out hand mapped for training",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "pub const TRAIN_SEED: i64 = 0x7A41_0000;",
        to: "pub const TRAIN_SEED: i64 = 0x6A7E_5EEC;",
        what: "a round dealt from the held-out hands' seed",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "if !resume {\n            self.store.delete(&out);\n        }",
        to: "self.store.delete(&out);",
        what: "the checkpoint thrown away as a round goes on",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "st.trained = true;\n        self.save(st);",
        to: "st.trained = true;",
        what: "a round that was closed while training begun again",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "r <= round.wrapping_sub(self.sizes.window)",
        to: "r < round.wrapping_sub(self.sizes.window)",
        what: "records of a round too long ago kept",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "if !i.is_multiple_of(NO_PRIOR_EVERY) =>",
        to: "if i % NO_PRIOR_EVERY != 1 =>",
        what: "another map in four ordered by hand",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "if made.vocab_hash != run.vocab.hash() || made.heads != run.heads {",
        to: "if made.heads != run.heads {",
        what: "a network judged on a deck it was not trained on",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "if v.gate_set == set.print && same_hands && every_head {",
        to: "if same_hands && every_head {",
        what: "a network measured on another set not measured again",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: "return Some(self.paused(st, \"Paused while training: Resume carries on from the checkpoint.\"));",
        to: "",
        what: "a training that was stopped exported as if done",
    },
    Mutant {
        lane: "train-loop",
        file: SET,
        from: "pub const GATE_SEED: i64 = 0x6A7E_5EED;",
        to: "pub const GATE_SEED: i64 = 0x6A7E_5EEE;",
        what: "other hands held out than Kotlin holds",
    },
    Mutant {
        lane: "train-loop",
        file: SET,
        from: "(m.complete && m.ends.len() >= 2)",
        to: "(m.ends.len() >= 2)",
        what: "a hand whose map was cut short held out",
    },
    Mutant {
        lane: "train-loop",
        file: SET,
        from: "if m.ends.iter().any(|e| e.key == c.key) { String::new() }",
        to: "if m.complete { String::new() }",
        what: "a board the person kept and the network lost not seen",
    },
    // ---- mapper-files --------------------------------------------------------------------------------------------------
    Mutant {
        lane: "mapper-files",
        file: FILES,
        from: "if first { \"\" } else { \"-2nd\" }",
        to: "\"\"",
        what: "the second player's library written over the first's",
    },
    Mutant {
        lane: "mapper-files",
        file: FILES,
        from: "&& !deck.starts_with('.')",
        to: "",
        what: "a hidden folder synced",
    },
    Mutant {
        lane: "mapper-files",
        file: FILES,
        from: "if out.chosen == id {\n            out.chosen.clear();\n        }",
        to: "",
        what: "a preset that is gone still chosen",
    },
    Mutant {
        lane: "mapper-files",
        file: COMPARE,
        from: "} else if p >= 0.995 {",
        to: "} else if p >= 1.0 {",
        what: "a chance of nearly one written as one of three figures",
    },
    Mutant {
        lane: "mapper-files",
        file: COMPARE,
        from: "(p * 1000.0).round_ties_even()",
        to: "(p * 1000.0).round()",
        what: "a chance rounded away from the even",
    },
    Mutant {
        lane: "train-loop",
        file: LOOP,
        from: ".rfind(|g| g.candidate == made.version)",
        to: ".rfind(|_| false)",
        what: "a network judged again that was judged as the app closed",
    },
];
