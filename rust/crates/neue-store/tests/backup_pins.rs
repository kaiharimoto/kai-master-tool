//! The Kotlin lines `backup.rs` and `neue_core::backup::paths::route` were read from, held to the Kotlin source.
//!
//! A restore's routes, the settings it keeps on this device and what a backup carries are written in `:neue`
//! (`BackupCenter`, `NeueSyncLocal`), which no lane can call, so the lines are pinned as text: when one of them changes,
//! this fails, and the change is made on both sides or not at all. The `backup-paths` lane holds the rules they call.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/backup/BackupCenter.kt",
        &[
            r#"name.startsWith("${DeckVersions.FOLDER}/") && safe(name) -> put(File(Platform.dataDir, name), data)"#,
            r#"val file = '/' in name && !name.startsWith("decks/") && InboundPath.restorable(name) != null"#,
            r"file && !InboundPath.named(name, windows) -> unnamed += name",
            r"file && names.other(root, rel, clear = true) -> folded += name",
            r#"name.startsWith("decks/") ->"#,
            r#"name.startsWith("ai/") && safe(name) -> put(File(h.ai.files.root, name.removePrefix("ai/")), Restores.file(name, data))"#,
            r#"name.startsWith("ai/") && InboundPath.restorable(name) != null -> {"#,
            r#"name.startsWith("custom-art/") && safe(name) -> put(File(Platform.dataDir, name), data)"#,
            r#"name.startsWith("present/") && safe(name) && TakePaths.syncs(name.removePrefix("present/")) -> put(File(Platform.dataDir, name), data)"#,
            r#"name.startsWith("duel/") && safe(name) -> put(File(Platform.dataDir, name), data)"#,
            r#"name.startsWith("world/") && safe(name) -> put(File(Platform.dataDir, name), data)"#,
            r#"name.startsWith("${ShootoutPaths.FOLDER}/") && safe(name) -> put(File(Platform.dataDir, name), data)"#,
            r#"name.startsWith("${FxPaths.FOLDER}/") && safe(name) && FxPaths.syncs(name.removePrefix("${FxPaths.FOLDER}/")) -> put(File(Platform.dataDir, name), data)"#,
            r"neue?.let { restored -> h.neue.update { Restores.settings(restored, it) } }",
            r#"tree(h.ai.files.root).filter { !NeueSyncLocal.privateToDevice(it.first) || SwarmPaths.backedUp(it.first) }.forEach { (rel, f) -> add("ai/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, "custom-art")).forEach { (rel, f) -> add("custom-art/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, "present")).filter { !it.first.endsWith(".tmp") && TakePaths.syncs(it.first) }.forEach { (rel, f) -> add("present/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, "duel")).filter { !it.first.endsWith(".tmp") }.forEach { (rel, f) -> add("duel/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, "world")).filter { NeueSyncLocal.worldSyncs(it.first) }.forEach { (rel, f) -> add("world/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, ShootoutPaths.FOLDER)).filter { !it.first.endsWith(".tmp") }.forEach { (rel, f) -> add("${ShootoutPaths.FOLDER}/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, DeckVersions.FOLDER)).filter { it.first.endsWith(".json") }.forEach { (rel, f) -> add("${DeckVersions.FOLDER}/$rel", f.readBytes()); files++ }"#,
            r#"tree(File(Platform.dataDir, FxPaths.FOLDER)).filter { FxPaths.syncs(it.first) }.forEach { (rel, f) -> add("${FxPaths.FOLDER}/$rel", f.readBytes()); files++ }"#,
            r#"if (!root.isDirectory) emptyList() else root.walkTopDown().onEnter { it == root || !it.name.startsWith(".") }"#,
            r#".filter { it.isFile && !it.name.startsWith(".") && !it.name.endsWith(".tmp") }"#,
        ],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/backup/Restores.kt",
        &[
            r"sync = here.sync, start = here.start, window = here.window, operator = here.operator,",
            r"world = here.world, lounge = here.lounge, mapperTrain = here.mapperTrain, record = here.record, lab = here.lab,",
            r"renderer = here.renderer, restGiveBack = here.restGiveBack,",
            r"hdArt = here.hdArt,",
            r#"val GUARDS = setOf("alwaysAllow", "tiers")"#,
            r"val AI_KEPT: Set<String> = SyncedPrefs.AI_DEVICE + GUARDS",
            r"alwaysAllow = here.alwaysAllow && restored.alwaysAllow,",
            r"tiers = TierPrefs(TierCeiling.stricter(a.write, b.write), TierCeiling.stricter(a.outward, b.outward), TierCeiling.stricter(a.destructive, b.destructive)),",
            r#"if (!name.startsWith("ai/courses/") || !name.endsWith("/course.json")) return data"#,
            r#"1 -> ". One file was left out: Windows has no files of its name (${names(unnamed)})""#,
            r#"else -> ". ${unnamed.size} files were left out: Windows has no files of their names (${names(unnamed)})""#,
            r#"1 -> ". One file could not be written, and was left out (${names(unwritten)})""#,
            r#"else -> ". ${unwritten.size} files could not be written, and were left out (${names(unwritten)})""#,
            r#"return "The disk is full, so the restore stopped before its end: $back back, and your settings stay as they were. Make room and restore it again""#,
            r#"const val DAMAGED = "the file is damaged""#,
            r#"const val NO_ROOM = "the disk is full""#,
            r#"const val NOT_KEPT = "a backup of how things are now could not be made first""#,
            r#"const val WENT_WRONG = "something in it could not be put in place""#,
            r"const val GROWS = 60L",
            r"const val SPARE = 256L * 1024 * 1024",
            r"const val ENTRY = 1024L * 1024 * 1024",
            r"const val WHOLE = 8L * 1024 * 1024 * 1024",
            r"const val ENTRIES = 500_000",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/sync/NeueSyncLocal.kt",
        &[
            r"fun privateToDevice(rel: String): Boolean = InboundPath.aiPrivate(rel)",
            r"if (isFile(path) && !InboundPath.named(path, windows)) return false",
            r"if (isFile(path) && !seen.knows(path) && other(path)) return false",
            r"if (isFile(path) && other(path, clear = bytes != null)) {",
            r"fun worldSyncs(rel: String): Boolean =",
            r#"!rel.endsWith(".tmp") && "/.py/" !in "/$rel" && rel.split('/').none { it == ".." }"#,
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_kotlin_lines_a_restore_was_read_from_are_still_there() {
    let mut held = 0;
    for (file, lines) in PINS {
        let path = repository().join(file);
        let source = fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("{file} cannot be read ({error}). The backup's port was read from it: find where the rule went and pin it here.")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange neue-store's backup.rs (and paths::route, and the backup-paths lane) to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 26, "pinned lines were lost: {held}");
}
