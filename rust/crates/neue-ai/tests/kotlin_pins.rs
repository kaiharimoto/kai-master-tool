//! The Kotlin lines Ai's connections are ported from, held to the Kotlin source: they are `:neue`'s, which no lane can call.
//! When one of these lines changes, this fails, and the port, its tests and the pin change together.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/PrivateFolders.kt",
        &[
            "PosixFilePermissions.fromString(if (dir) \"rwx------\" else \"rw-------\")",
            "const val FOLDER = \"secrets\"",
            "const val OLD_FOLDER = \"ai\"",
            "const val TEMP = \".credentials.tmp\"",
            "return if (!now.isFile && old.isFile) old else now",
            "if (old.isFile && !now.exists()) {",
            "if (!temp.readBytes().contentEquals(old.readBytes()) || !temp.renameTo(now)) temp.delete()",
            "File(old.parentFile, TEMP).delete()",
            "const val FOLDER = \"cli-run\"",
            "const val OLD_FOLDER = \"ai/run\"",
            "dir.listFiles()?.forEach { it.deleteRecursively() }",
            "val f = File(dir, \"$stem-${UUID.randomUUID()}.$extension\")",
        ],
    ),
    // What `AnthropicBackend.kt` sends and reads is held by the lanes `anthropic-request` and `anthropic-stream`, which
    // compile it; these are how it asks.
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AnthropicBackend.kt",
        &[
            ".timeout(Duration.ofMinutes(15))",
            ".maxRetries(0)",
            "if (!baseUrl.isNullOrBlank()) baseUrl(baseUrl)",
            "client.models().list().autoPager().map { it.id() }.toList()",
        ],
    ),
    ("app/gradle/libs.versions.toml", &["anthropic = \"2.66.0\""]),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/ai/AnthropicAdvisorTest.kt",
        &[
            "fun theRequestOffersTheAdvisorAndReplaysItsBlocksAsTheyCame() {",
            "fun thePlainWireNeverReplaysTheAdvisorsBlocks() {",
            "fun anAdvisorIterationIsPricedAtTheAdvisorsModel() {",
            "fun aPausedAdvisorCallIsCarriedOnTheBetaWireWithTheToolStillOffered() {",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/PrivateFoldersTest.kt",
        &[
            "fun aPre1099KeysFileIsMovedOutOfAisFolderAndRead() {",
            "fun aLeftoverOldFileNeverWinsAndNeverStays() {",
            "fun theClisFolderIsEmptyAndOutsideAisAndTheKeys() {",
        ],
    ),
];

#[test]
fn the_kotlin_lines_ais_connections_are_ported_from_are_still_there() {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut held = 0;
    for (file, lines) in PINS {
        let source = fs::read_to_string(repository.join(file)).unwrap_or_else(|why| {
            panic!("{file} cannot be read ({why}): find where what it says went, and pin it here")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange the port in rust/crates/neue-ai to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 24, "pinned lines were lost: {held}");
}
