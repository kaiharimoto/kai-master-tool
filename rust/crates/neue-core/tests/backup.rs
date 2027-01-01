//! What of a backup's names the lane `backup-paths` does not tell apart: found by planting every small mistake in
//! `backup` (`tools/mistakes`), one row for each that got through.

use neue_core::backup::paths::{OfTable, Route, *};
use neue_core::backup::{file_name, paths};

/// Each of `rows` answered by `says`, or named.
fn holds<'a, T: PartialEq + std::fmt::Debug>(says: impl Fn(&'a str) -> T, rows: &[(&'a str, T)]) {
    for (name, answer) in rows {
        assert_eq!(says(name), *answer, "{name:?}");
    }
}

/// `yes` are taken by `says`, and `no` are not.
fn takes(says: impl Fn(&str) -> bool, yes: &[&str], no: &[&str]) {
    for (names, answer) in [(yes, true), (no, false)] {
        for name in names {
            assert_eq!(says(name), answer, "{name:?}");
        }
    }
}

#[test]
fn a_guide_and_the_files_beside_it_are_its_decks() {
    let deck = Some("My_Deck");
    holds(
        guide_deck,
        &[
            ("ai/guides/My_Deck.book.json", deck),
            ("ai/guides/My_Deck.notes.json", deck),
            ("ai/guides/My_Deck.suggestions.json", deck),
            ("ai/guides/My_Deck.words.json", None),
            ("ai/guides/.book.json", None),
            ("ai/guides/My Deck.book.json", None),
            ("ai/guides/a/My_Deck.book.json", None),
            ("guides/My_Deck.book.json", None),
        ],
    );
}

#[test]
fn what_only_begins_as_a_devices_own_folder_travels() {
    let safe = |name: &str| safe(name).is_some();
    let near = [
        "ai/running/x.json",
        "ai/cached/x.json",
        "ai/traces2/x.json",
        "ai/crewsmen/x.json",
        "ai/brains/x.json",
        "ai/remotes/x.json",
        "ai/swarms/x.json",
        "ai/chapters2/x.json",
        "ai/credentialsx.json",
        "ai/sessions/seats.json",
        "ai/skills/run",
        "ai/skills/chapters/x.md",
        "ai/guide-recovery/1.json",
        "world/show/Takes/x.json",
        "present/show/takes/t.json",
        "present/show/Taken/t.json",
        "a b/c",
    ];
    let own = [
        "",
        "ai/run",
        "ai/run/x.json",
        "ai/chapters/x.json",
        "ai/Skills/x.md",
        "ai/a_b/x.md",
        "ai/better/device.json",
        "ai/better/device.json/x",
        "cra\u{17f}hes/x.txt",
        "secrets /x",
        "AI/skills/x.md",
        "present/show/Takes/t.json",
        "a/\u{1f}",
        "a/../b",
        "a//b",
    ];
    takes(safe, &near, &own);
    let long = |units: usize| "a".repeat(units);
    takes(safe, &[&long(1024)], &[&long(1025)]);
    // A signature of two units counts as two.
    takes(safe, &[&"\u{1f0cf}".repeat(512)], &[&"\u{1f0cf}".repeat(513)]);
}

#[test]
fn of_a_brain_two_files_travel_and_of_a_campaign_its_record() {
    takes(
        brain_synced,
        &["brain/d/items.json", "brain/d/archive.json"],
        &["brain/d/marks.json", "brain//items.json", "notes/d/items.json", "brain/d/items.json/x", "brain/d", "brain"],
    );
    let kept = format!("ai/{}", neue_core::ai::swarm::swarm_paths::campaign("c1"));
    let (hidden, away) = (kept.replace("c1", ".c1"), kept.replace("c1", ".."));
    takes(|name| restorable(name).is_some(), &[&kept, "ai/SOUL.md"], &[&hidden, &away, "ai/run/x.json"]);
}

#[test]
fn a_name_windows_does_not_have_is_no_other_systems_matter() {
    for name in ["con.js", "what?.md", "a."] {
        assert!(named(name, false) && !named(name, true), "{name}");
    }
}

#[test]
fn what_stays_at_home_of_the_duel_of_takes_and_of_the_world() {
    takes(
        duel_syncs,
        &["replays/one.json", "combos/current.txt", "networks/x.json"],
        &["current.json", "logged.txt", "a/logged.txt", "net/seat-1.txt", "net"],
    );
    takes(
        take_syncs,
        &["show/slides.json", "takes/slides.json", "show/taken/t.json", "show"],
        &["show/takes/t.json", "show\\takes\\t.json", "/show/takes/", "show/takes"],
    );
    takes(
        world_syncs,
        &["w/world.json", "w/files/x.tmpl", "w/files/a..b", "w/.pyx/a", "w/x.tm", "w/.tmp/x"],
        &["w/x.tmp", "w/.py/a", ".py/a", "w/../a", ".."],
    );
}

#[test]
fn a_cards_files_are_named_by_a_passcode_and_nothing_else() {
    holds(
        source_of,
        &[
            ("7.js", Some(7)),
            ("1234567890.js", Some(1_234_567_890)),
            ("2147483648.js", None),
            ("0.js", None),
            ("07.js", None),
            ("+7.js", None),
            ("7a.js", None),
            (".js", None),
            ("7.json", None),
        ],
    );
    holds(compiled_of, &[("7.json", Some(7)), ("7.review.json", None)]);
    holds(review_of, &[("7.review.json", Some(7)), ("7.json", None)]);
    let of = |length: usize| format!("_{}.js", "a".repeat(length));
    takes(helper, &["_a.js", "_7.js", "_a_b-c.js", &of(48)], &["_.js", "__a.js", "_-a.js", "_a b.js", "a.js", &of(49)]);
}

#[test]
fn of_the_effects_folder_only_what_the_app_names_travels() {
    let mapped = ["mapper/d/x.json", "mapper/d./x.json"];
    let not = [
        "mapper/d/x.txt",
        "mapper//x.json",
        "mapper/.d/x.json",
        "mapper/d/.x.json",
        "mapper/d/x.json/y",
        "mappers/d/x.json",
        "mapper/d",
        "mapper",
    ];
    takes(mapper_syncs, &mapped, &not);
    takes(fx_syncs, &mapped, &not);
    takes(
        fx_syncs,
        &["7.js", "7.json", "7.review.json", "_a.js", "asked.json", "played.json", "decks/d.json", "goldfish/d.json"],
        &["other.json", "7.js.tmp", "decks/d.txt", "decks/.d.json", "others/d.json", "decks/a/b/d.json"],
    );
}

#[test]
fn a_tables_files_are_known_however_they_are_spelt() {
    let (seats, duel) = (Some(OfTable::Seats), Some(OfTable::Duel));
    holds(
        of_a_table,
        &[
            ("duel/net/seat-1.txt", seats),
            ("duel/net", seats),
            ("DUEL/NET/x", seats),
            ("duel /net./x", seats),
            ("duel./net /x", seats),
            ("duel//net/x", seats),
            ("duel\\net\\x", seats),
            ("duel/nets/x", None),
            ("world/net/x", None),
            ("duel/current.json", duel),
            ("duel/current.j\u{17f}on", duel),
            ("duel/.current.json.tmp", duel),
            ("duel/current.json/x", None),
            ("duel/current.jso", None),
            ("duel/replays/current.json", None),
            ("duel/replays", None),
            ("duel", None),
        ],
    );
}

#[test]
fn an_entry_goes_back_to_its_own_folder_alone() {
    holds(
        route,
        &[
            ("decks/d.json", Route::Deck),
            ("deckversions/d/1.json", Route::File),
            ("ai/SOUL.md", Route::Ai),
            ("custom-art/7.png", Route::File),
            ("present/show/slides.json", Route::File),
            ("duel/replays/one.json", Route::File),
            ("world/w/world.json", Route::File),
            ("shootout/d/log.jsonl", Route::File),
            ("effects/7.js", Route::File),
            // One that only begins so.
            ("decksx/d.json", Route::None),
            ("deckversionsx/d/1.json", Route::None),
            ("aix/SOUL.md", Route::None),
            ("custom-artx/7.png", Route::None),
            ("presentx/show/slides.json", Route::None),
            ("duelx/replays/one.json", Route::None),
            ("worldx/w/world.json", Route::None),
            ("shootoutx/d/log.jsonl", Route::None),
            // One that would leave the folder, or is this device's.
            ("deckversions/../x.json", Route::None),
            ("ai/../x.json", Route::None),
            ("world/../x.json", Route::None),
            ("present/show/takes/t.json", Route::None),
            ("duel/net/seat-1.txt", Route::None),
        ],
    );
    let record = format!("ai/{}", neue_core::ai::swarm::swarm_paths::campaign("c1"));
    assert_eq!(paths::route(&record), Route::AiCampaign);
}

#[test]
fn a_backups_name_keeps_full_stops_and_hyphens() {
    assert_eq!(
        file_name("2026-12-31", "Before 2.0.0-a (from 1.3.9)"),
        "2026-12-31 Before 2.0.0-a from 1.3.9.nmtbackup"
    );
}
