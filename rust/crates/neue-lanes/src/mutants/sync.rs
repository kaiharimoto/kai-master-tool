//! The wrong ports of `sync-plan`, `sync-json-merge`, `sync-guide-merge`, `sync-files` and `sync-items`: each a change that
//! would lose an edit, bring a deletion back, or send what is one device's alone.

use super::Mutant;

const MERGES: &str = "crates/neue-core/src/sync/sync_merges.rs";
const ENGINE: &str = "crates/neue-core/src/sync/sync_engine.rs";
const PLAN: &str = "crates/neue-core/src/sync/sync_plan.rs";
const HISTORY: &str = "crates/neue-core/src/sync/guide_history.rs";
const JSON: &str = "crates/neue-core/src/sync/json_merge.rs";
const GUIDE: &str = "crates/neue-core/src/sync/guide_merge.rs";
const FILES: &str = "crates/neue-core/src/sync/sync.rs";
const DECK: &str = "crates/neue-core/src/sync/synced_deck.rs";
const PREFS: &str = "crates/neue-core/src/sync/synced_prefs.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- sync-plan -----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "whole.then_some(if empty { Hollow::Here } else { Hollow::There })",
        to: "whole.then_some(Hollow::There)",
        what: "a file a power cut left empty takes every entry of it away elsewhere (B1265)",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "Some(Hollow::There) => drop(others.remove(path)),",
        to: "Some(Hollow::There) => {}",
        what: "an empty file another device sent is taken over the good one here (B1265)",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "let empty = mine.iter().all(|byte| *byte == 0);",
        to: "let empty = mine.is_empty();",
        what: "a file a power cut left as noughts reads as one with every entry taken out (B1265)",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "|| self.local.rule(path) != ConflictRule::Entries",
        to: "|| true",
        what: "the last line taken out of notes with no heading is back at every sync (B1265)",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "guide_deck(path).is_some() || b.device == me;",
        to: "true;",
        what: "a device answers for what it only took, and keeps a copy of another's version",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "guide_deck(path).is_some() || b.device == me;",
        to: "guide_deck(path).is_some();",
        what: "what was made here and sent unseen is written over (B900)",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "return take(answers) };",
        to: "return take(true) };",
        what: "a deletion of what was taken says that it held the version it never did",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "if common == guide_history::name(path, r) && !guide_history::gone_back(path, r, b) {",
        to: "if common.is_none() {",
        what: "what the other's was made of comes back",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "if !local_changed && common == guide_history::name(path, b) && ",
        to: "if false && ",
        what: "one made of the very same content is taken for a conflict",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "is_some_and(|g| b.at > g.untold())",
        to: "is_some()",
        what: "a version that an older app may have built on is taken for one it did not know",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "out.record(UNTOLD, v.at);",
        to: "out.record(&v.device, v.at);",
        what: "what was made over a version with no history claims to know all that came before",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "if guide_deck(path).is_none() && ours.device != me {",
        to: "if false {",
        what: "another's version is held up against this device's as its own",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "conflict(l, b.cloned(), b.is_some() && l.at > r.at, false)",
        to: "conflict(l, b.cloned(), l.at > r.at, false)",
        what: "a device meeting the store for the first time wins over it",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "conflict(l, b.cloned(), b.is_some() && l.at > r.at, false)",
        to: "conflict(l, b.cloned(), b.is_some() && l.at >= r.at, false)",
        what: "two edits of one time each taken for the newer",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "Some(l) if remote_hash.is_none() => Some(send(l)),",
        to: "Some(_) if remote_hash.is_none() => take(false),",
        what: "an edit here deleted for a deletion there",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "let Some(r) = r else { return l.map(send) };",
        to: "let Some(r) = r else { return l.filter(|_| local_changed).map(send) };",
        what: "a store emptied is not filled again",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "Some(r) if b == Some(r) => None,",
        to: "Some(r) if b.map(|b| &b.hash) == Some(&r.hash) => None,",
        what: "an agreement on a newer version of the same content not remembered",
    },
    Mutant {
        lane: "sync-plan",
        file: PLAN,
        from: "if local_changed { l.at > r.at } else { b.newer_than(r) }",
        to: "l.at > r.at",
        what: "a guide untouched here judged by its file's time",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "const BASES: usize = 16;",
        to: "const BASES: usize = 15;",
        what: "one content a guide began from forgotten early",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "if history.includes(winner) {",
        to: "if winner.at <= ours.at {",
        what: "a stale listing told by the clock alone",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "a.content() != b.content() && !ga.includes(b) && !gb.includes(a)",
        to: "a.content() != b.content() && !ga.includes(b)",
        what: "a successor taken for a second edit",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: "if version.newer_than(before) && guide.includes(before) &&",
        to: "if version.newer_than(before) &&",
        what: "a publication resumed that does not hold what was agreed",
    },
    // ---- sync-json-merge -----------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-json-merge",
        file: JSON,
        from: "let value = if l == r || r == b {",
        to: "let value = if l == r || (r == b && l.is_some()) {",
        what: "a setting taken away here brought back by a device that did not touch it",
    },
    Mutant {
        lane: "sync-json-merge",
        file: JSON,
        from: "(depth > 1, l, r)",
        to: "(depth > 1 && b.is_some(), l, r)",
        what: "a group of settings new on both sides taken whole from one",
    },
    // ---- sync-guide-merge ----------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "all.retain(|x| !before.contains(x) || (left.contains(x) && right.contains(x)));",
        to: "",
        what: "a tick taken away on one device brought back",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "mine.or(theirs).cloned()",
        to: "mine.cloned()",
        what: "a passage deleted on the newer side lost though the other edited it",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "if out == left {\n        mine.to_vec()\n    } else if out == right {\n        theirs.to_vec()",
        to: "if out == right {\n        theirs.to_vec()\n    } else if out == left {\n        mine.to_vec()",
        what: "one guide in two orders kept as the older has it",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "recover: merge.conflict || (base.is_some() && original.is_none())",
        to: "recover: merge.conflict",
        what: "no originals kept where what both began from does not read",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "&& (kind != Kind::Block || mo.get(\"type\") == to.get(\"type\"))",
        to: "",
        what: "a passage made of two passages of different kinds",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "if at(&out, &id).is_some() {\n            return None;\n        }",
        to: "if at(&out, &id).is_some() {\n            continue;\n        }",
        what: "the second of two passages with one id dropped",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "let mut out: Vec<Element> = behind(None);",
        to: "let mut out: Vec<Element> = Vec::new();",
        what: "a chapter written before every other lost",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "out.put(\"reviewScope\", blank);\n            out.put(\"reviews\", none);",
        to: "out.put(\"reviewScope\", blank);",
        what: "grades kept that were given under another scope",
    },
    Mutant {
        lane: "sync-guide-merge",
        file: GUIDE,
        from: "array(root.get(\"marks\"))?;",
        to: "",
        what: "notes with no list of marks taken as notes",
    },
    // ---- sync-plan -----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-plan",
        file: FILES,
        from: "&& !path.starts_with(\"ai/skills/\") && path != \"ai/SOUL.md\"",
        to: "&& !path.starts_with(\"ai/skills/\")",
        what: "Ai's voice merged a line at a time",
    },
    Mutant {
        lane: "sync-plan",
        file: FILES,
        from: "} else if path.ends_with(\".notes.json\") && guide_deck(path).is_some() {",
        to: "} else if path.ends_with(\".notes.json\") {",
        what: "notes outside the guides merged as a guide's",
    },
    // ---- sync-merges ---------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-merges",
        file: FILES,
        from: "} else if within(\"ai/evidence/\", \".json\") {",
        to: "} else if path.ends_with(\".json\") && path.contains(\"evidence/\") {",
        what: "a ledger outside its folder merged as one",
    },
    Mutant {
        lane: "sync-merges",
        file: FILES,
        from: "} else if within(\"ai/brain/\", \"/items.json\") {",
        to: "} else if within(\"ai/brain/\", \"items.json\") {",
        what: "a file that only ends like the marks merged as marks",
    },
    Mutant {
        lane: "sync-merges",
        file: FILES,
        from: "} else if within(\"ai/playbooks/\", \".json\") {",
        to: "} else if path.ends_with(\".json\") && path.contains(\"playbooks/\") {",
        what: "a playbook outside its folder merged as one",
    },
    // ---- sync-files ----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-files",
        file: MERGES,
        from: ".unwrap_or(larger) { b }",
        to: ".map_or(larger, |_| larger) { b }",
        what: "a brief one device alone changed given to the longer writing",
    },
    Mutant {
        lane: "sync-files",
        file: MERGES,
        from: "(of(&m, id).is_none() || of(&t, id).is_none())",
        to: "of(&m, id).is_none()",
        what: "a schedule taken out on the other device brought back",
    },
    Mutant {
        lane: "sync-files",
        file: MERGES,
        from: "|r| (r.at, r.started_at)",
        to: "|r| r.at",
        what: "two reports filed at one moment taken for one",
    },
    Mutant {
        lane: "sync-files",
        file: MERGES,
        from: "preamble: if mine_newer { m.preamble } else { t.preamble }",
        to: "preamble: if mine_newer { t.preamble } else { m.preamble }",
        what: "the older device's words over the memory kept",
    },
    // ---- sync-items ----------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-items",
        file: PREFS,
        from: "if let Some(Element::Object(ai)) = out.get(\"ai\") {\n        let ai = kept(ai, AI_SYNCED);",
        to: "if let Some(Element::Object(ai)) = out.get(\"ai\") {\n        let ai = ai.clone();",
        what: "Ai's connections sent to every device",
    },
    Mutant {
        lane: "sync-items",
        file: PREFS,
        from: "ai.entries()).filter(|(k, _)| AI_SYNCED.contains(k)) {",
        to: "ai.entries()) {",
        what: "another device's connections taken over this one's",
    },
    Mutant {
        lane: "sync-items",
        file: PREFS,
        from: "} else if SYNCED.contains(&k) {",
        to: "} else {",
        what: "another device's window and scale taken",
    },
    Mutant {
        lane: "sync-items",
        file: PREFS,
        from: "entries.sort_by(|a, b| kotlin::compare(a.0, b.0));",
        to: "",
        what: "settings written in another order, so that every device sees an edit",
    },
    Mutant {
        lane: "sync-items",
        file: DECK,
        from: "(!kotlin::is_blank(id) && !id.contains('/')).then_some(id)",
        to: "(!kotlin::is_blank(id)).then_some(id)",
        what: "a file in a folder of its own taken for a deck",
    },
    Mutant {
        lane: "sync-json-merge",
        file: JSON,
        from: "Some(only) != b => only.clone()",
        to: "true => only.clone()",
        what: "what one side took out of a list comes back",
    },
    Mutant {
        lane: "sync-json-merge",
        file: JSON,
        from: "after = at + 1;",
        to: "after = at;",
        what: "what the other side added stands before what it followed",
    },
    Mutant {
        lane: "sync-json-merge",
        file: JSON,
        from: "if out.insert(id_of(one)?, one).is_some() {",
        to: "if out.insert(id_of(one)?, one).is_some() && false {",
        what: "two things under one id are made one",
    },
    Mutant {
        lane: "sync-plan",
        file: HISTORY,
        from: ".any(|hash| ones.bases.contains(hash))",
        to: ".any(|_| false)",
        what: "a device that went back to what stood before is not heard",
    },
    Mutant {
        lane: "sync-merges",
        file: MERGES,
        from: "let passed = feedback::passed_by(Some(mine)).into_iter().chain(",
        to: "let passed = Vec::<String>::new().into_iter().chain(",
        what: "a tap of a kind this app does not know is lost in a merge",
    },
];
