//! The Kotlin lines `neue_store::pool` and `neue_store::set_aside` were read from, held to the Kotlin source.
//!
//! `CardRepository.sync` and `check` ask the network, so no lane can call them; `neue-store`'s tests run each step
//! against a made-up source, but those tests were written from a reading of these lines. So the lines are pinned as
//! text: when one changes, this fails, and the change is made on both sides or not at all. What the steps decide by
//! (`PoolFreshness`, `PoolProgress`, `Sizes`) is the `pool-sync` lane's.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/data/CardRepository.kt",
        &[
            // check
            "val remote = api.checkVersion().getOrElse { return PoolCheck.Unreachable(current.cardCount, clock()) }",
            "return if (!current.isEmpty && record?.misc == true && PoolFreshness.isCurrent(local, current.lastSyncEpochMs, remote)) {",
            "if (local == null) keep((record ?: PoolRecord()).copy(version = remote.database))",
            "PoolCheck.Current(local ?: remote.database, current.cardCount, clock())",
            "PoolCheck.Behind(local?.takeIf { record?.misc == true }, remote.database, current.cardCount, clock())",
            // sync
            "if (!force && !current.isEmpty && record()?.misc == true) {",
            "val age = current.lastSyncEpochMs?.let { clock() - it }",
            "if (age != null && age in -AN_HOUR_MS until maxAgeMs) {",
            "return SyncResult.UpToDate(current.cardCount)",
            "onProgress(PoolProgress.Asking)",
            "val version = api.checkVersion().getOrNull()?.database",
            "val expected = PoolProgress.expected(record, current.cardCount)",
            "onProgress(PoolProgress.Downloading(bytes, expected))",
            "onRead = { onProgress(PoolProgress.Reading) },",
            "return SyncResult.Failed(\"The card database returned no cards.\", current.cardCount)",
            "withContext(ioDispatcher) { patience.write { replaceAll(cards) { done -> onProgress(PoolProgress.Saving(done, cards.size)) } } }",
            "keep(PoolRecord(version = version, bytes = if (received > 0) received else record?.bytes ?: 0, misc = true))",
            "return SyncResult.Updated(cards.size, version)",
            // replaceAll's reports
            "if (i % SAVE_STEP == 0) onSaved(i)",
            "database.cardQueries.upsertSyncState(clock(), cards.size.toLong())",
            "onSaved(cards.size)",
            "private const val SAVE_STEP = 500",
            "const val DEFAULT_MAX_AGE_MS: Long = 7L * 24 * 60 * 60 * 1000",
        ],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/remote/YgoProDeckApi.kt",
        &[
            "val response: HttpResponse = client.get(\"$baseUrl/checkDBVer.php\")",
            "val row = response.body<List<DbVersionDto>>().firstOrNull() ?: error(\"The version request came back empty\")",
            "PoolVersion(row.databaseVersion.ifBlank { error(\"The version request named no version\") }, row.lastUpdate)",
            "const val DEFAULT_BASE_URL = \"https://db.ygoprodeck.com/api/v7\"",
            "const val POOL_QUERY = \"misc=yes&format=genesys\"",
            "private const val CHUNK = 64 * 1024",
        ],
    ),
    // set_aside: the journals first, the name one nothing has, all put back where one will not go.
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/DamagedDatabase.kt",
        &[
            "private const val MARK = \".damaged-\"",
            "private val JOURNALS = listOf(\"-journal\", \"-wal\", \"-shm\")",
            ".first { f -> !f.exists() && JOURNALS.none { File(f.path + it).exists() } }",
            "val all = (JOURNALS + \"\").map { File(database.path + it) to File(to.path + it) }.filter { (from, _) -> from.exists() }",
            "moved.asReversed().forEach { (was, now) -> now.renameTo(was) }",
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_kotlin_lines_the_pool_was_read_from_are_still_there() {
    let mut held = 0;
    for (file, lines) in PINS {
        let path = repository().join(file);
        let source = fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("{file} cannot be read ({error}). The pool's port was read from it: find where the rule went and pin it here.")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange neue-store's pool.rs (or neue-net) to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 34, "pinned lines were lost: {held}");
}
