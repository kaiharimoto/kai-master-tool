//! `core/sync/InboundPath.kt` and the folders' own filters: what a path from outside this device may be, and which of
//! a backup's files go back. Strings in, strings out: nothing here touches a file.
//!
//! Names are compared case for case, as Kotlin compares them: `x.JSON` is not `x.json` to the app.
#![allow(clippy::case_sensitive_file_extension_comparisons)]

use crate::ai::memory::ai_memory;
use crate::ai::swarm::swarm_paths;
use crate::kotlin;

/// `InboundPath.DEVICE_FOLDERS`: the data folder's folders that are a device's own, never taken from outside.
pub const DEVICE_FOLDERS: &[&str] = &[
    "secrets",
    "cli-run",
    "banlists",
    "fxcache",
    "field",
    "seminar-audio",
    "site",
    "operator",
    "crashes",
    "updates",
    "lab",
    "guide-art",
    // Rust alone: what is chosen at this device's table (`pages/duel/cover.rs`).
    "duel-here",
];

/// The longest path taken, in UTF-16 units.
const LONGEST: usize = 1024;

/// `InboundPath.guideDeck`: the deck whose guide `path` is, or one of the two files beside it; none for a nested or a
/// temporary one.
#[must_use]
pub fn guide_deck(path: &str) -> Option<&str> {
    let (id, rest) = path.strip_prefix("ai/guides/")?.split_once('.')?;
    let held = matches!(rest, "book.json" | "notes.json" | "suggestions.json");
    (held && !id.is_empty() && id == ai_memory::safe_id(id)).then_some(id)
}

/// A name as it reads to every disk the app is on. Windows' and a Mac's have one file for several spellings: in capitals or not, with
/// the long s for an s, on an older Mac with signs that are not shown, and on Windows with spaces after it.
fn told(name: &str) -> String {
    let name: String = kotlin::lowercase(&kotlin::uppercase(name)).chars().filter(char::is_ascii).collect();
    name.trim_end_matches(' ').to_string()
}

/// Whether a folder of Ai's is spelt as the app spells its own, in plain small letters: no other is one of Ai's.
fn plain(folder: &str) -> bool {
    folder.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b' ')
}

/// Ai's folders that are a device's own, or in part: a file by the name of one would stand in its place, and the app could write nothing
/// there.
const AI_FOLDERS: [&str; 9] = ["run", "cache", "traces", "crews", "brain", "remote", "swarm", "courses", "better"];

/// `InboundPath.aiPrivate`: what in Ai's folder (`rel` below it) is this device's alone, however it is spelt.
#[must_use]
pub fn ai_private(rel: &str) -> bool {
    let (folder, file) = rel.split_once('/').map_or((None, rel), |(folder, file)| (Some(folder), file));
    if folder.is_some_and(|folder| !plain(folder)) || (folder.is_none() && AI_FOLDERS.contains(&&*told(file))) {
        return true;
    }
    let (given, rel) = (rel, folder.map_or_else(|| told(file), |folder| format!("{}/{}", told(folder), told(file))));
    rel.starts_with("credentials.")
        || rel.starts_with("run/")
        || rel.starts_with("cache/")
        || rel.starts_with("traces/")
        || rel.starts_with("crews/")
        || (rel.starts_with("brain/") && !brain_synced(given))
        || rel.starts_with("remote/")
        || rel.starts_with("swarm/")
        || rel.starts_with("sessions/seat-")
}

/// `InboundPath.brainSynced`: a deck brain's items and archive, which travel.
#[must_use]
pub fn brain_synced(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    parts.len() == 3
        && parts[0] == "brain"
        && !parts[1].is_empty()
        && (parts[2] == "items.json" || parts[2] == "archive.json")
}

/// A path's own shape, before any folder's rule: not empty, at most [`LONGEST`] units, no backslash, colon or control
/// character, and no empty, `.`, `..` or hidden segment.
fn shaped(path: &str) -> bool {
    if path.is_empty() || path.encode_utf16().count() > LONGEST {
        return false;
    }
    if path.encode_utf16().any(|u| u == u16::from(b'\\') || u == u16::from(b':') || u < 0x20) {
        return false;
    }
    !path.split('/').any(|s| s.is_empty() || s == "." || s == ".." || s.starts_with('.'))
}

/// Names Windows gives to its devices in every folder, with or without an ending.
const DEVICES: [&str; 30] = [
    "con",
    "prn",
    "aux",
    "nul",
    "conin$",
    "conout$",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "com\u{b9}",
    "com\u{b2}",
    "com\u{b3}",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
    "lpt\u{b9}",
    "lpt\u{b2}",
    "lpt\u{b3}",
];

/// `InboundPath.named`: whether a system has files of the name `path`. Windows has none called `con.js`, `what?.md` or `a.`, which a
/// Mac, Linux and Android have: such a file is left where it is, and neither stops a sync or a restore nor is taken for deleted.
#[must_use]
pub fn named(path: &str, windows: bool) -> bool {
    let odd = |part: &str| {
        part.chars().any(|c| "<>:\"|?*".contains(c) || c < ' ')
            || part.ends_with(['.', ' '])
            || DEVICES
                .contains(&kotlin::lowercase(part.split('.').next().unwrap_or(part).trim_end_matches(' ')).as_str())
    };
    !windows || !path.split('/').any(odd)
}

/// `InboundPath.safe`: the one test for a path from outside this device. The path, when it may be written below the
/// data folder.
#[must_use]
pub fn safe(path: &str) -> Option<&str> {
    if !shaped(path) {
        return None;
    }
    let (first, rest) = path.split_once('/').map_or((path, None), |(first, rest)| (first, Some(rest)));
    let own = &*told(first);
    if DEVICE_FOLDERS.contains(&own) {
        return None;
    }
    if own == "ai" && (first != "ai" || ai_private(rest.unwrap_or(""))) {
        return None;
    }
    // A show's takes have one spelling, which [`take_syncs`] knows.
    let inside = rest.filter(|_| own == "present").and_then(|rest| rest.split('/').nth(1));
    if inside.is_some_and(|folder| folder != "takes" && told(folder) == "takes") {
        return None;
    }
    Some(path)
}

/// `SwarmPaths.backedUp`: whether `rel`, below Ai's folder, is a campaign's record.
#[must_use]
pub fn swarm_backed_up(rel: &str) -> bool {
    swarm_paths::backed_up(rel)
}

/// `InboundPath.restorable`: [`safe`], or a Heavy Swarm campaign's record, which a backup alone carries.
#[must_use]
pub fn restorable(path: &str) -> Option<&str> {
    if let Some(path) = safe(path) {
        return Some(path);
    }
    let rel = path.strip_prefix("ai/")?;
    (shaped(path) && swarm_backed_up(rel)).then_some(path)
}

/// Whether the file `rel`, below the duel's folder, travels: not what this device has on its table and has written down of it, nor
/// anything in a folder by the name of one, which would stand in its place; nor what a table between two devices keeps.
#[must_use]
pub fn duel_syncs(rel: &str) -> bool {
    !rel.split('/').any(|name| matches!(&*told(name), "current.json" | "logged.txt"))
        && of_a_table(&format!("duel/{rel}")) != Some(OfTable::Seats)
}

/// `TakePaths.syncs`: whether `rel`, below Present's folder, is anything but a take.
#[must_use]
pub fn take_syncs(rel: &str) -> bool {
    let turned = rel.replace('\\', "/");
    let parts: Vec<&str> = turned.trim_matches('/').split('/').collect();
    !(parts.len() >= 2 && parts[1] == "takes")
}

/// `NeueSyncLocal.worldSyncs`: whether `rel`, below Ai World's folder, travels: never a half-written file, the Python
/// helper's folder or a step up.
#[must_use]
pub fn world_syncs(rel: &str) -> bool {
    !rel.ends_with(".tmp") && !format!("/{rel}").contains("/.py/") && !rel.split('/').any(|s| s == "..")
}

/// Digits of a card's passcode as `[1-9][0-9]{0,9}` reads them, and the card when it is an `Int`.
fn card_of(digits: &str) -> Option<i32> {
    let bytes = digits.as_bytes();
    let well_formed = (1..=10).contains(&bytes.len())
        && bytes[0].is_ascii_digit()
        && bytes[0] != b'0'
        && bytes.iter().all(u8::is_ascii_digit);
    if well_formed { digits.parse().ok() } else { None }
}

/// `FxPaths.sourceOf`: the card a script's source is for (`900000001.js`).
#[must_use]
pub fn source_of(name: &str) -> Option<i32> {
    card_of(name.strip_suffix(".js")?)
}

/// `FxPaths.compiledOf`: the card a compiled script is for (`900000001.json`).
#[must_use]
pub fn compiled_of(name: &str) -> Option<i32> {
    card_of(name.strip_suffix(".json")?)
}

/// `FxPaths.reviewOf`: the card a review is for (`900000001.review.json`).
#[must_use]
pub fn review_of(name: &str) -> Option<i32> {
    card_of(name.strip_suffix(".review.json")?)
}

/// `FxPaths.helper`: a shared helper's source (`_branded.js`), `_` then a letter or digit and up to 47 more of those,
/// `_` or `-`.
#[must_use]
pub fn helper(name: &str) -> bool {
    let Some(body) = name.strip_prefix('_').and_then(|rest| rest.strip_suffix(".js")) else {
        return false;
    };
    let bytes = body.as_bytes();
    (1..=48).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
}

/// `MapperPaths.syncs`: a deck's mapper file (`mapper/<deck>/<name>.json`), never its training.
#[must_use]
pub fn mapper_syncs(rel: &str) -> bool {
    let p: Vec<&str> = rel.split('/').collect();
    p.len() == 3
        && p[0] == "mapper"
        && !p[1].is_empty()
        && !p[1].starts_with('.')
        && p[2].ends_with(".json")
        && !p[2].starts_with('.')
}

/// `FxPaths.syncs`: whether `rel`, below the effects library's folder, travels.
#[must_use]
pub fn fx_syncs(rel: &str) -> bool {
    if rel.ends_with(".tmp") {
        return false;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    match parts.len() {
        1 => {
            source_of(rel).is_some()
                || compiled_of(rel).is_some()
                || review_of(rel).is_some()
                || helper(rel)
                || rel == "asked.json"
                || rel == "played.json"
        }
        2 => ["decks", "goldfish"].contains(&parts[0]) && parts[1].ends_with(".json") && !parts[1].starts_with('.'),
        3 => mapper_syncs(rel),
        _ => false,
    }
}

/// Which branch of `BackupCenter.restore` takes an entry of a backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// A deck, put back through the library.
    Deck,
    /// A file of Ai's folder, put back at its place.
    Ai,
    /// A Heavy Swarm campaign's record, put back and its campaign paused.
    AiCampaign,
    /// A file of another folder, put back at its place in the data folder.
    File,
    /// None: the entry is skipped (the manifest and the settings documents are read by name, apart).
    None,
}

impl Route {
    /// The route's word, as the lane writes it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Deck => "deck",
            Self::Ai => "ai",
            Self::AiCampaign => "ai-campaign",
            Self::File => "file",
            Self::None => "none",
        }
    }
}

/// What of a duel between two devices a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfTable {
    /// In the folder of tables and the seats at them, which is this device's alone.
    Seats,
    /// The duel in play, one half written or a copy beside it.
    Duel,
}

/// What of a table the file `name` of the data folder is, however a disk of any kind lets it be spelt: in capitals or not, with signs that
/// are not shown, with spaces or full stops after it.
#[must_use]
pub fn of_a_table(name: &str) -> Option<OfTable> {
    let plain = |part: &str| {
        let part: String = kotlin::lowercase(&kotlin::uppercase(part)).chars().filter(char::is_ascii).collect();
        part.trim_end_matches([' ', '.']).to_string()
    };
    let mut parts = name.split(['/', '\\']).map(plain).filter(|part| !part.is_empty());
    let (folder, inside) = (parts.next()?, parts.next()?);
    if folder != "duel" {
        None
    } else if inside == "net" {
        Some(OfTable::Seats)
    } else {
        (inside.contains("current.json") && parts.next().is_none()).then_some(OfTable::Duel)
    }
}

/// `BackupCenter.restore`'s branches, in their order (`rust/crates/neue-store/tests/backup_pins.rs` pins the Kotlin).
#[must_use]
pub fn route(name: &str) -> Route {
    let is_safe = safe(name).is_some();
    if of_a_table(name) == Some(OfTable::Seats) {
        Route::None
    } else if name.starts_with("deckversions/") && is_safe {
        Route::File
    } else if name.starts_with("decks/") {
        Route::Deck
    } else if name.starts_with("ai/") && is_safe {
        Route::Ai
    } else if name.starts_with("ai/") && restorable(name).is_some() {
        Route::AiCampaign
    } else if (name.starts_with("custom-art/")
        || name.strip_prefix("present/").is_some_and(take_syncs)
        || name.starts_with("duel/")
        || name.starts_with("world/")
        || name.starts_with("shootout/")
        || name.strip_prefix("effects/").is_some_and(fx_syncs))
        && is_safe
    {
        Route::File
    } else {
        Route::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `name` as a disk that has one file for several spellings could be asked for it: each letter in capitals, all of them, an s that is
    /// long, a sign that is not shown anywhere in it, and a space after it.
    fn spellings(name: &str) -> Vec<String> {
        let mut out = vec![name.to_uppercase(), format!("{name} "), format!("{name}\u{200c}")];
        for (at, letter) in name.char_indices() {
            let (before, after) = (&name[..at], &name[at + letter.len_utf8()..]);
            out.push(format!("{before}\u{200c}{letter}{after}"));
            if letter.is_ascii_lowercase() {
                out.push(format!("{before}{}{after}", letter.to_ascii_uppercase()));
            }
            if letter == 's' {
                out.push(format!("{before}\u{17f}{after}"));
            }
        }
        out
    }

    fn refused(path: &str) {
        assert_eq!((safe(path), route(path)), (None, Route::None), "{path}");
    }

    #[test]
    fn what_is_this_devices_own_is_so_however_it_is_spelt() {
        for own in ["run", "remote", "crews", "swarm", "cache", "traces"] {
            refused(&format!("ai/{own}/x.json"));
            for folder in spellings(own) {
                refused(&format!("ai/{folder}/x.json"));
            }
        }
        for folder in spellings("brain") {
            refused(&format!("ai/{folder}/deck/admitted.json"));
        }
        for own in super::AI_FOLDERS {
            refused(&format!("ai/{own}"));
            for name in spellings(own).into_iter().filter(|name| !name.ends_with(' ')) {
                refused(&format!("ai/{name}"));
            }
        }
        for name in spellings("credentials.").into_iter().filter(|name| !name.ends_with(' ')) {
            refused(&format!("ai/{name}json"));
        }
        for name in spellings("seat-").into_iter().filter(|name| !name.ends_with(' ')) {
            refused(&format!("ai/sessions/{name}1.json"));
        }
        for folder in spellings("ai") {
            refused(&format!("{folder}/run/x.json"));
        }
        for folder in spellings("secrets") {
            refused(&format!("{folder}/x.json"));
        }
        for name in spellings("current.json") {
            assert!(!duel_syncs(&name) && !duel_syncs(&format!("{name}/x")), "{name}");
        }
        for name in spellings("net") {
            assert!(!duel_syncs(&format!("{name}/seat-7.txt")), "{name}");
        }
        for folder in spellings("takes") {
            refused(&format!("present/show/{folder}/t.json"));
        }
        assert_eq!(route("present/show/takes/t.json"), Route::None);
    }

    #[test]
    fn what_the_app_names_itself_is_taken() {
        for path in [
            "ai/SOUL.md",
            "ai/guides/My_Deck-2.book.json",
            "ai/guide-recovery/My_Deck/1.json",
            "ai/brain/My_Deck/items.json",
            "ai/sessions/Seats.json",
            "ai/skills/Opening Hands/SKILL.md",
            "ai/better/skills/opening-hands/5-a1b2c3d4e5f6.json",
            "ai/questions/My_Deck.json",
            "ai/rules/My_Deck.json",
            "ai/goals/My_Deck.json",
            "ai/remembered/decks/My_Deck.json",
            "ai/read/decks/My_Deck.json",
            "duel/replays/Current one.json",
            "present/Takes/slides.json",
        ] {
            assert_eq!(safe(path), Some(path));
        }
        assert!(duel_syncs("replays/Current one.json") && take_syncs("Takes/slides.json"));
    }

    /// Every file the app writes in Ai's folder, by the function that names it: the source it is in, the name, and whether it travels. **A new one has a
    /// row here**, or the test after this falls.
    fn ais_own() -> Vec<(&'static str, String, bool)> {
        use crate::ai::brain::{brain_checks, insight::hypotheses, sleep::sleep};
        use crate::ai::code::{code_package, code_reading, code_tools};
        use crate::ai::course::{course, replay_library};
        use crate::ai::crew::{crew_clearing, crew_history, crew_log, crew_review, routes, schedules};
        use crate::ai::evidence::ledger;
        use crate::ai::exam::author_exam;
        use crate::ai::memory::ai_memory::{self, MemoryKind};
        use crate::ai::memory::persona;
        use crate::ai::playbook::playbook;
        use crate::ai::predict::predictions;
        use crate::ai::proposals::proposals;
        use crate::ai::remote::remote_devices;
        use crate::ai::report::{book, session_report};
        use crate::ai::seminar::seminar;
        use crate::ai::trace::run_trace;
        use crate::ai::{deck_learning, drafts, eval, feedback, skills::skills, swarm::swarm_paths, unsent};

        const DECK: &str = "My_Deck-2";
        let deck = Some(DECK);
        let two = |folder: &str, name: &str| format!("{folder}/{name}");
        let mut all = vec![
            ("memory/ai_memory.rs", ai_memory::path(MemoryKind::User, None), true),
            ("memory/ai_memory.rs", ai_memory::path(MemoryKind::Agent, None), true),
            ("memory/ai_memory.rs", ai_memory::path(MemoryKind::Deck, deck), true),
            ("memory/ai_memory.rs", ai_memory::path(MemoryKind::Web, deck), true),
            ("memory/ai_memory.rs", ai_memory::path(MemoryKind::Guide, deck), true),
            ("memory/persona.rs", persona::FILE.into(), true),
            ("report/book/guide_book.rs", book::guide_book::path(DECK), true),
            ("report/book/book_notes.rs", book::book_notes::path(DECK), true),
            ("report/book/book_suggestions.rs", book::book_suggestions::path(DECK), true),
            ("report/session_report.rs", session_report::path(DECK), true),
            ("playbook/playbook.rs", playbook::path(DECK), true),
            ("playbook/playbook.rs", deck_learning::playbook_words(DECK), true),
            ("proposals/proposals.rs", proposals::path(DECK), true),
            ("evidence/ledger.rs", ledger::path(DECK), true),
            ("exam/author_exam.rs", author_exam::path(DECK), true),
            ("exam/author_exam.rs", author_exam::sitting_path(DECK, "marsh", false), true),
            ("eval/mod.rs", eval::path("c1"), true),
            ("predict/predictions.rs", predictions::PATH.into(), true),
            ("feedback/mod.rs", feedback::FILE.into(), true),
            ("skills/skills.rs", skills::path("Opening Hands"), true),
            ("seminar/seminar.rs", seminar::path(DECK, "s1"), true),
            ("course/course.rs", course::course_path("marsh"), true),
            ("course/course.rs", course::page_path("marsh", 1), true),
            ("course/course.rs", course::notes_path("marsh", 1), true),
            ("course/course.rs", course::snapshot_path("marsh", 1), true),
            ("course/course.rs", course::pictures_path("marsh", 1), true),
            ("course/course.rs", course::frames_path("marsh", 1), true),
            ("course/course.rs", course::replay_raw_path("marsh", 1), true),
            ("course/course.rs", course::replay_text_path("marsh", 1), true),
            ("course/course.rs", course::replay_notes_path("marsh", 1), true),
            ("course/replay_library.rs", replay_library::index(), true),
            ("crew/crew_history.rs", crew_history::path("conv-1", "run-1"), true),
            ("crew/crew_clearing.rs", two(crew_clearing::FOLDER, "conv-1/run-1.json"), true),
            ("crew/schedules.rs", schedules::PATH.into(), true),
            ("brain/brain_checks.rs", brain_checks::path(DECK), false),
            ("brain/sleep/sleep.rs", sleep::archive_path(DECK), true),
            ("brain/sleep/sleep.rs", sleep::marks_path(DECK), true),
            ("code/code_package.rs", two(&code_package::dir(DECK), "odds.js"), true),
            ("code/code_reading.rs", code_reading::path(DECK, "odds"), true),
            // What is this device's alone.
            ("brain/sleep/sleep.rs", sleep::sleeps_path(DECK), false),
            ("brain/sleep/sleep.rs", sleep::record_path(DECK, 1), false),
            ("brain/insight/hypotheses.rs", hypotheses::path(DECK), false),
            ("code/code_tools.rs", code_tools::admitted_path(DECK), false),
            ("crew/crew_log.rs", two(crew_log::FOLDER, "conv-1/log-1.jsonl"), false),
            ("crew/crew_review.rs", crew_review::path("conv-1"), false),
            ("crew/schedules.rs", schedules::CONFIRMED_PATH.into(), false),
            ("crew/routes.rs", routes::SEEN_PATH.into(), false),
            ("unsent.rs", unsent::UNSENT_PATH.into(), false),
            ("drafts.rs", drafts::DRAFTS_PATH.into(), false),
            ("swarm/swarm_paths.rs", swarm_paths::campaign("c1"), false),
            ("swarm/swarm_paths.rs", swarm_paths::deck_gates(DECK), false),
            ("swarm/swarm_paths.rs", swarm_paths::draft("c1", "d1"), false),
            ("remote/remote_devices.rs", remote_devices::PATH.into(), false),
            ("trace/run_trace.rs", two(run_trace::FOLDER, &run_trace::file("2026-12-31")), false),
        ];
        all.extend(this_apps_alone(DECK));
        // What the page and the runs name themselves.
        for (name, travels) in [
            ("sessions/conv-1.json", true),
            ("sessions/Seats.json", true),
            ("sessions/seat-1.json", false),
            ("images/conv-1/one.png", true),
            ("guide-recovery/My_Deck/1.json", true),
            ("credentials.json", false),
            ("cache/page.txt", false),
            ("remote/started.json", false),
        ] {
            all.push(("", name.to_string(), travels));
        }
        all
    }

    /// Of those, what the Rust app alone writes: an older app passes it by.
    fn this_apps_alone(deck: &str) -> Vec<(&'static str, String, bool)> {
        use crate::ai::better::{skill_versions, weak};
        use crate::ai::brain::sleep::sleep_half;
        use crate::ai::crew::crew_awake;
        use crate::ai::goal::{asked, manager, record};
        use crate::ai::lint::rule;
        use crate::ai::memory::ai_memory::{self, MemoryKind};
        use crate::ai::memory::{read_from, remembered};
        use crate::ai::questions::{doing, tray};
        use crate::ai::report::{book, night};
        use crate::ai::swarm::day_stop;

        vec![
            ("memory/remembered.rs", remembered::path(&ai_memory::path(MemoryKind::Deck, Some(deck))), true),
            ("memory/read_from.rs", read_from::path(&ai_memory::path(MemoryKind::Guide, Some(deck))), true),
            ("questions/tray.rs", tray::path(deck), true),
            ("lint/rule.rs", rule::path(deck), true),
            ("goal/record.rs", record::path(deck), true),
            ("report/night/report.rs", format!("{}/1-abc.json", night::report::dir(deck)), true),
            ("better/skill_versions.rs", skill_versions::path("Opening Hands", "1-abc"), true),
            // What is this device's alone.
            ("questions/doing.rs", doing::PATH.into(), false),
            ("goal/asked.rs", asked::PATH.into(), false),
            ("goal/manager.rs", manager::path("conv-1"), false),
            ("crew/crew_awake.rs", crew_awake::PATH.into(), false),
            ("report/night/own.rs", night::own::PATH.into(), false),
            ("report/night/own.rs", night::own::SEEN.into(), false),
            ("report/book/chapter_past.rs", book::chapter_past::path(deck), false),
            ("better/weak.rs", weak::PATH.into(), false),
            ("better/skill_versions.rs", skill_versions::HERE.into(), false),
            ("better/skill_versions.rs", skill_versions::UNREAD.into(), false),
            ("brain/sleep/sleep_half.rs", sleep_half::path(deck), false),
            ("swarm/day_stop.rs", day_stop::path("c1"), false),
        ]
    }

    /// None of what the app itself writes there is kept at home by mistake, nor sent by one.
    #[test]
    fn all_of_ais_folder_travels_but_what_is_this_devices_own() {
        let wrong: Vec<String> = ais_own()
            .into_iter()
            .map(|(from, name, travels)| (from, format!("ai/{name}"), travels))
            .filter(|(_, name, travels)| safe(name).is_some() != *travels || ai_private(&name[3..]) == *travels)
            .map(|(from, name, travels)| format!("{name}, of {from}: travels {travels}"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// What Ai's folder holds is on the list of every store, by which each is backed up, moved and put back in a trial
    /// (`neue-store/tests/stores.txt`).
    #[test]
    fn all_of_ais_folder_is_on_the_list_of_stores() {
        let list = include_str!("../../../neue-store/tests/stores.txt");
        let mut on: Vec<String> = Vec::new();
        for row in list.lines().filter(|line| line.starts_with("ai/")) {
            let places = row.split(" | ").next().unwrap_or_default();
            // A name with no folder of its own lies beside the first.
            let first = places.split(", ").next().unwrap_or_default();
            let beside = first.rsplit_once('/').map_or_else(String::new, |(folder, _)| format!("{folder}/"));
            for place in places.split(", ").map(|place| place.split(" (").next().unwrap_or_default().trim_ascii()) {
                on.push(if place.contains('/') { place.to_string() } else { format!("{beside}{place}") });
            }
        }
        let named = |pattern: &str, name: &str| match pattern.split_once('*') {
            None => pattern == name,
            Some((before, after)) => name.starts_with(before) && name.ends_with(after),
        };
        let holds = |place: &String, file: &str| {
            let whole = place.strip_suffix('/').unwrap_or(place);
            let (whole, file): (Vec<&str>, Vec<&str>) = (whole.split('/').collect(), file.split('/').collect());
            let deep = if place.ends_with('/') { file.len() > whole.len() } else { file.len() == whole.len() };
            deep && whole.iter().zip(&file).all(|(pattern, name)| named(pattern, name))
        };
        let missed: Vec<String> = ais_own()
            .into_iter()
            .map(|(_, name, _)| format!("ai/{name}"))
            .filter(|file| !on.iter().any(|place| holds(place, file)))
            .collect();
        assert!(missed.is_empty(), "no row of the list for {missed:#?}");
    }

    /// What an older app keeps at home, by `InboundPath.aiPrivate` as it is from 1.3.9 to 2.0.0: it knows none of the files that came
    /// since, and takes every other to the person's cloud and to their other devices.
    fn an_older_app_keeps(rel: &str) -> bool {
        ["credentials.", "run/", "cache/", "traces/", "crews/", "remote/", "swarm/", "sessions/seat-"]
            .iter()
            .any(|own| rel.starts_with(own))
            || rel.starts_with("brain/") && !brain_synced(rel)
    }

    /// An older app put back on this computer sends nothing of it that this one keeps at home: a new file of a device's own stands where
    /// that app already looks for one.
    #[test]
    fn an_older_app_put_back_here_sends_nothing_that_is_this_devices_own() {
        let own: Vec<String> = ais_own().into_iter().filter(|(_, _, travels)| !travels).map(|row| row.1).collect();
        assert!(own.len() > 20, "{own:?}");
        let sent: Vec<&String> = own.iter().filter(|name| !an_older_app_keeps(name)).collect();
        assert!(sent.is_empty(), "{sent:?}");
    }

    /// A source of Ai's that names a file, and has no row above, is one of these: what it names is no file of Ai's folder, and why.
    const ELSEWHERE: [(&str, &str); 5] = [
        ("chessy/chessy_pack.rs", "pictures that come with the app"),
        ("meta/field_store.rs", "the field's own folder"),
        ("remote/door_throttle.rs", "an address of the desk's"),
        ("remote/remote_mail.rs", "the letters' folder in the person's cloud"),
        ("swarm/swarm_feed.rs", "the letters' folder too"),
    ];

    /// Whether `line` names a file or a folder to others: `pub fn path(…) -> String` and its like, or a constant of one.
    fn names_one(line: &str) -> bool {
        let ends = |name: &str, all: &[&str]| all.iter().any(|end| name == *end || name.ends_with(&format!("_{end}")));
        if let Some(name) = line.strip_prefix("pub fn ").and_then(|rest| rest.split('(').next()) {
            return ends(name, &["path", "dir", "folder"]) && line.contains("-> String");
        }
        let name = line.strip_prefix("pub const ").and_then(|rest| rest.split(':').next());
        name.is_some_and(|name| ends(name, &["PATH", "DIR", "FOLDER", "FILE"])) && line.contains(": &str =")
    }

    #[test]
    fn whatever_names_a_file_of_ais_is_held_above() {
        let ai = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ai");
        let (mut folders, mut found) = (vec![ai.clone()], Vec::new());
        while let Some(folder) = folders.pop() {
            for at in std::fs::read_dir(folder).expect("read").map(|at| at.expect("read").path()) {
                if at.is_dir() {
                    folders.push(at);
                } else if std::fs::read_to_string(&at).expect("read").lines().any(names_one) {
                    found.push(at.strip_prefix(&ai).expect("beneath").to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let own = ais_own();
        let held =
            |name: &String| own.iter().any(|(from, ..)| from == name) || ELSEWHERE.iter().any(|(from, _)| from == name);
        let missed: Vec<&String> = found.iter().filter(|name| !held(name)).collect();
        assert!(found.len() > 30 && missed.is_empty(), "{}: {missed:#?}", found.len());
    }
}
