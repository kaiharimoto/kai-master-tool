//! The wrong ports of `sync-engine`: each a change that would lose what a person wrote on one device, or leave two devices
//! never agreeing.

use super::Mutant;

const JSON: &str = "crates/neue-core/src/sync/json_merge.rs";
const MERGES: &str = "crates/neue-core/src/sync/sync_merges.rs";
const ENGINE: &str = "crates/neue-core/src/sync/sync_engine.rs";
const HASHED: &str = "crates/neue-core/src/sync/hash_order.rs";
const HISTORY: &str = "crates/neue-core/src/sync/guide_history.rs";
const KOTLIN: &str = "crates/neue-core/src/kotlin.rs";

/// Its wrong ports.
pub const MUTANTS: &[Mutant] = &[
    // ---- sync-engine ---------------------------------------------------------------------------------------------------
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: " || self.lengths.get(hash).is_some_and(|l| *l != length)",
        to: "",
        what: "a file cut off as it was sent taken for sent",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "at: at.max(parent + 1),",
        to: "at,",
        what: "a clock behind undoes an edit",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if parent >= i64::MAX - 1 || at == i64::MAX {",
        to: "if at == i64::MAX {",
        what: "a time past the last one counted on from",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "self.recover(path, &mine)?;\n                    self.recover(path, &theirs)?;",
        to: "self.recover(path, &theirs)?;",
        what: "this device's original of a guide not kept",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "self.keep(path, &mine, self.engine.device_name)?;\n                    self.take(path, remote, false)",
        to: "self.take(path, remote, false)",
        what: "a deck edited here replaced with no copy",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if sha256::hex(&bytes) != v.hash {",
        to: "if bytes.is_empty() {",
        what: "a content that came short written over a whole one",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "guide_deck(path).is_some() && sha256::hex(&bytes) != here.hash",
        to: "sha256::hex(&bytes) != here.hash && guide_deck(path).is_none()",
        what: "an edit made during the sync sent under the content before it",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "self.engine.local.apply_guide(path, bytes, self.snapshot.get(path).map(|i| i.hash.as_str()))",
        to: "self.engine.local.apply(path, bytes)",
        what: "a guide edited during the sync written over",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "self.listed.get_or_insert_default().insert(hash.to_string());",
        to: "",
        what: "a content sent twice in one sync",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if mine.is_none_or(|m| !said(m) || !same(&m.items, &pass.agreed)) {",
        to: "if mine.is_none_or(|m| said(m) && false || !same(&m.items, &pass.agreed)) {",
        what: "a device's new name never told",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "self.known.get(name).filter(|(s, _)| s == stamp).map(|(_, m)| m)",
        to: "self.known.get(name).map(|(_, m)| m)",
        what: "another device's manifest never read again",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "let Some(keep) = keep.filter(|k| guide_merge::read(rule, k).is_some()) else {",
        to: "let Some(keep) = keep else {",
        what: "a guide that does not read sent in place of another",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if m.format != FORMAT || kotlin::is_blank(&m.device)",
        to: "if kotlin::is_blank(&m.device)",
        what: "a manifest of a later format read as this one",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if self.agreed.get(&copy).and_then(Version::content) != Some(&hash) || !self.holds(&hash)? {",
        to: "if self.agreed.get(&copy).and_then(Version::content) != Some(&hash) {",
        what: "an original kept whose content is gone from the store",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if !self.holds(&hash)? {\n                let bytes = self.current(&path)?;",
        to: "if false {\n                let bytes = self.current(&path)?;",
        what: "a guide's content missing from the store never put back",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "return Ok(self.fetch(&Version { hash: hash.to_string(), ..Version::default() }).ok());",
        to: "return self.fetch(&Version { hash: hash.to_string(), ..Version::default() }).map(Some);",
        what: "a spoilt content of long ago stops the merge of today",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "let republish = base != self.base.get(path);\n                        self.take(path, remote, republish)",
        to: "self.take(path, remote, false)",
        what: "what two devices agreed on not published as the one after both",
    },
    Mutant {
        lane: "sync-engine",
        file: JSON,
        from: "pub const DEPTH: i32 = 2;",
        to: "pub const DEPTH: i32 = 3;",
        what: "settings merged a level deeper than Kotlin does",
    },
    Mutant {
        lane: "sync-engine",
        file: HASHED,
        from: "if !entries.is_empty() {\n            out.capacity = 2;\n        }",
        to: "",
        what: "a table made from another begins at sixteen places",
    },
    Mutant {
        lane: "sync-engine",
        file: HISTORY,
        from: "let own = versions.iter().filter_map(Version::content).map(str::to_string);",
        to: "let own = std::iter::empty::<String>();",
        what: "the content a guide began from not named",
    },
    Mutant {
        lane: "sync-engine",
        file: KOTLIN,
        from: "[0xED, 0xA0..=0xBF, 0x80..=0xBF, ..] => 3,\n                    [0xED, 0xA0..=0xBF, ..] => 2,",
        to: "",
        what: "half a surrogate read as Rust reads it",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "let turned = apart && !local_wins;",
        to: "let turned = false;",
        what: "two devices that settle the same two make something else of them each",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if apart { self.beginning(path, rule, remote)? } else { self.began(base)? }",
        to: "self.began(base)?",
        what: "only one of the versions two edits came from is asked what was taken out",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if made && self.engine.local.keep_aside",
        to: "if self.engine.local.keep_aside",
        what: "a device that meets the store for the first time puts its own beginnings aside",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "guide_history::of(path, &[previous, peer])",
        to: "guide_history::of(path, &[previous])",
        what: "an edit forgets the other's it was made over",
    },
    Mutant {
        lane: "sync-engine",
        file: MERGES,
        from: "ConflictRule::Reports => session_report::read_or_none(Some(text)).is_some(),",
        to: "ConflictRule::Reports => true,",
        what: "a file of reports that does not read is merged as an empty one",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if rule != ConflictRule::Merge && bytes.as_deref().is_some_and(|b| !sync_merges::reads(path, rule, b)) {",
        to: "if false {",
        what: "what does not read is written over what does",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "if !self.snapshot.contains_key(path) {\n            self.agreed.remove(path);\n        }",
        to: "",
        what: "what waits in the store goes out as deleted",
    },
    Mutant {
        lane: "sync-engine",
        file: MERGES,
        from: "ConflictRule::Shootout => shootout_log::decode(Some(text)).is_some(),",
        to: "ConflictRule::Shootout => true,",
        what: "judged hands cut off in the middle go out over whole ones",
    },
    Mutant {
        lane: "sync-engine",
        file: MERGES,
        from: "ConflictRule::Newer => json::parse_strict(text).is_ok(),",
        to: "ConflictRule::Newer => true,",
        what: "a presentation cut off in the middle goes out over a whole one",
    },
    Mutant {
        lane: "sync-engine",
        file: MERGES,
        from: "[&str; 3] = [\"world/\", \"ai/skills/\", \"ai/guide-recovery/\"]",
        to: "[&str; 1] = [\"ai/guide-recovery/\"]",
        what: "what a script wrote in a world is held to the app's own form",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "mine.filter(|m| self.local.published(m.at))",
        to: "mine",
        what: "a device put back to an older copy takes out what its newer list holds",
    },
    Mutant {
        lane: "sync-engine",
        file: ENGINE,
        from: "            self.local.publishes(manifest.at)?;\n",
        to: "",
        what: "an edit whose list went up as the sync ended is taken for another device's",
    },
    Mutant {
        lane: "sync-engine",
        file: MERGES,
        from: "[&str; 3] = [\"world/\", \"ai/skills/\", \"ai/guide-recovery/\"]",
        to: "[&str; 2] = [\"world/\", \"ai/skills/\"]",
        what: "a guide's damaged original waits for ever on the other devices",
    },
];
