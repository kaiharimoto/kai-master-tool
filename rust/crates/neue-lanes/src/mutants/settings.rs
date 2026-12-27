//! R7.1b's wrong ports: Settings' index and search, the setup's steps, what is said of the pool and the pictures, the release
//! track, a moment as it is read and the app that closes as it starts.

use super::Mutant;

const CATALOG: &str = "crates/neue-core/src/settings/settings_catalog.rs";
const STEPS: &str = "crates/neue-core/src/start/start_steps.rs";
const OFFLINE: &str = "crates/neue-core/src/offline.rs";
const NOTES: &str = "crates/neue-core/src/update/notes_text.rs";
const TRACK: &str = "crates/neue-core/src/update/release_track.rs";
const DATES: &str = "crates/neue-core/src/prep/dates.rs";
const LOOP: &str = "crates/neue-core/src/operator/unattended.rs";

/// The settings' wrong ports, lane by lane.
pub const MUTANTS: &[Mutant] = &[
    // settings-catalogue.
    Mutant {
        lane: "settings-catalogue",
        file: CATALOG,
        from: "Some(if topic { 3 } else { 1 })",
        to: "Some(1)",
        what: "a topic whose name begins with the words before the rows that do",
    },
    Mutant {
        lane: "settings-catalogue",
        file: CATALOG,
        from: "let own = topic || words",
        to: "let own = true || words",
        what: "a family's name finding every row of it",
    },
    Mutant {
        lane: "settings-catalogue",
        file: CATALOG,
        from: "    found.sort_by_key(|(rank, _)| *rank);\n",
        to: "",
        what: "the settings found in the page's order and not the nearest first",
    },
    Mutant {
        lane: "settings-catalogue",
        file: CATALOG,
        from: "\"nextcloud owncloud pcloud koofr synology server credentials\"",
        to: "\"nextcloud owncloud koofr synology server credentials\"",
        what: "a word a setting answers to left out",
    },
    Mutant {
        lane: "settings-catalogue",
        file: CATALOG,
        from: "(SettingsTopic::Backups, \"Restore\", \"recover rollback import backup from file\", Some(\"Backups\"))",
        to: "(SettingsTopic::Backups, \"Restore\", \"recover rollback import backup from file\", None)",
        what: "an action standing on a row there is not",
    },
    Mutant {
        lane: "settings-catalogue",
        file: CATALOG,
        from: "displayed.starts_with(\"Numbers from \") && displayed.ends_with(\"'s code\")",
        to: "displayed.starts_with(\"Numbers from \")",
        what: "a row read by half its name",
    },
    // start-steps.
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "if newer { kept } else { current }.to_string()",
        to: "if newer { current } else { current }.to_string()",
        what: "an older version opened over newer settings written down as the one last seen",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "compare(&AppVersion::parse(current)) == Ordering::Greater;\n    if newer",
        to: "compare(&AppVersion::parse(current)) != Ordering::Less;\n    if newer",
        what: "a version written another way kept as it was first written",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        // Not the return over it for a version seen already: nothing arrived after it and by now, so without it no answer moves.
        from: "arrived.compare(&seen) == Ordering::Greater;",
        to: "arrived.compare(&seen) != Ordering::Less;",
        what: "the version seen last offering its own steps again",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "arrived.compare(&now) != Ordering::Greater)",
        to: "arrived.compare(&now) == Ordering::Less)",
        what: "a step not offered by the version that brings it",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "new || (!step.new_only() && since",
        to: "new || (since",
        what: "someone updating asked for a look they chose long ago",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "StartStep::World => s.world_ready || !s.ai_enabled,",
        to: "StartStep::World => s.world_ready,",
        what: "Ai's world offered to someone who turned Ai off",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "(\"play\", \"1.1.8\", \"1.3.86\")",
        to: "(\"play\", \"1.1.9\", \"1.3.86\")",
        what: "a step a release late",
    },
    Mutant {
        lane: "start-steps",
        file: STEPS,
        from: "if android { step.apk() } else { step.desk() }",
        to: "step.desk()",
        what: "a phone read by the desktop's numbers",
    },
    // offline-words.
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "    } else if !on {\n",
        to: "    } else if !on && enabled {\n",
        what: "a download turned off said to be paused",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "i32::try_from(whole).unwrap_or(99).min(99)",
        to: "i32::try_from(whole + 1).unwrap_or(99).min(99)",
        what: "a percent rounded up",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "        Some(PoolCheck::Behind { remote, .. }) if cards == 0 => {\n            format!(\"No card pool yet \\u{b7} YGOPRODeck is at {remote}\")\n        }\n",
        to: "",
        what: "a pool that is not here called behind",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "round_ties_even()",
        to: "round()",
        what: "a quarter of an hour rounded away from the even half",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "} else if minutes < 90 {",
        to: "} else if minutes <= 90 {",
        what: "an hour and a half said in minutes",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "    } else if !enabled {\n        \" \\u{b7} paused\".to_string()\n",
        to: "",
        what: "a download turned off said to have a problem",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "if art_enabled && art.remaining() > 0 {",
        to: "if art.remaining() > 0 {",
        what: "a wait for pictures nobody is fetching",
    },
    Mutant {
        lane: "offline-words",
        file: OFFLINE,
        from: "Some(problem) => format!(\". {problem}\"),",
        to: "Some(problem) => format!(\", {problem}\"),",
        what: "a problem run on from the count",
    },
    // release-track.
    Mutant {
        lane: "release-track",
        file: TRACK,
        from: ".compare(&AppVersion::parse(held)) == Ordering::Greater",
        to: ".compare(&AppVersion::parse(held)) != Ordering::Less",
        what: "the last of two releases of one version, not the first",
    },
    Mutant {
        lane: "release-track",
        file: TRACK,
        from: "let version = kotlin::trim(tag).strip_prefix(self.prefix)?;",
        to: "let version = tag.strip_prefix(self.prefix)?;",
        what: "a tag with a space before it read as another track's",
    },
    Mutant {
        lane: "release-track",
        file: TRACK,
        from: "own.or_else(|| all.iter().copied().find(|asset| !CpuArch::ENTRIES.iter().any(|a| built(asset, *a)))).or(first)",
        to: "own.or(first)",
        what: "another processor's installer before one built for none",
    },
    Mutant {
        lane: "release-track",
        file: TRACK,
        from: "latest.filter(|release| !release.pre_release)?",
        to: "latest?",
        what: "a phone offered a pre-release",
    },
    Mutant {
        lane: "release-track",
        file: TRACK,
        from: "|| name.contains(\"darwin\")",
        to: "",
        what: "a Mac by its other name taken for Linux",
    },
    Mutant {
        lane: "release-track",
        file: TRACK,
        from: "kotlin::equals_ignore_case(end, ending)",
        to: "end == ending",
        what: "an installer whose name is in capitals passed over",
    },
    Mutant {
        lane: "release-track",
        file: NOTES,
        from: "heading: matches!(inlines.as_slice(), [Inline::Bold(_)])",
        to: "heading: false",
        what: "a part named in bold set as its words are",
    },
    Mutant {
        lane: "release-track",
        file: NOTES,
        from: "Inline::Bold(text) | Inline::Italic(text) => plain(&chat_markdown::inline(text)),",
        to: "Inline::Bold(text) | Inline::Italic(text) => text.clone(),",
        what: "a mark inside a bold run left as it was written",
    },
    // short-dates.
    Mutant {
        lane: "short-dates",
        file: DATES,
        from: "let minutes = local.rem_euclid(DAY_MS) / 60_000;",
        to: "let minutes = local % DAY_MS / 60_000;",
        what: "a moment before 1970 at a time below nought",
    },
    Mutant {
        lane: "short-dates",
        file: DATES,
        from: "iso(now.wrapping_add(offset).div_euclid(DAY_MS))",
        to: "iso(now.div_euclid(DAY_MS))",
        what: "this year read by another place's clock",
    },
    Mutant {
        lane: "short-dates",
        file: DATES,
        from: "\"Jun\", \"Jul\", \"Aug\"",
        to: "\"June\", \"July\", \"Aug\"",
        what: "a month written out",
    },
    Mutant {
        lane: "short-dates",
        file: DATES,
        from: "let day = d.trim_start_matches('0');",
        to: "let day = d;",
        what: "a day with a nought before it",
    },
    // crash-loop.
    Mutant {
        lane: "crash-loop",
        file: LOOP,
        from: "newest.0 == previous && at_start(newest) && at_start(before)",
        to: "at_start(newest) && at_start(before)",
        what: "a loop long left behind bringing the report back",
    },
    Mutant {
        lane: "crash-loop",
        file: LOOP,
        from: "Some((_, first)) => *first = crashed.min(*first),",
        to: "Some((_, first)) => *first = crashed.max(*first),",
        what: "a run read by its last crash and not its first",
    },
    Mutant {
        lane: "crash-loop",
        file: LOOP,
        from: "crashed.wrapping_sub(start) <= AT_START_MS",
        to: "crashed.wrapping_sub(start) < AT_START_MS",
        what: "a crash at the last moment of the start left out",
    },
    Mutant {
        lane: "crash-loop",
        file: LOOP,
        from: "|(start, _)| std::cmp::Reverse(*start)",
        to: "|(start, _)| *start",
        what: "the two oldest runs read, not the two newest",
    },
];
