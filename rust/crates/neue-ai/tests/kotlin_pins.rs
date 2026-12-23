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
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/PrivateFoldersTest.kt",
        &[
            "fun aPre1099KeysFileIsMovedOutOfAisFolderAndRead() {",
            "fun aLeftoverOldFileNeverWinsAndNeverStays() {",
            "fun theClisFolderIsEmptyAndOutsideAisAndTheKeys() {",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/ai/AiPlatform.jvm.kt",
        &[
            "actual fun env(name: String): String? = System.getenv(name)?.takeIf { it.isNotBlank() }",
            "val shell = System.getenv(\"SHELL\")?.takeIf { File(it).canExecute() } ?: \"/bin/bash\"",
            "ProcessBuilder(shell, \"-ilc\", \"echo __PATH__\\$PATH\").redirectErrorStream(true).start()",
            "return@lazy own",
            "add(\"$home/.claude/local\")",
            "add(\"$home/.volta/bin\")",
            "add(\"/opt/homebrew/bin\")",
            "System.getenv(\"APPDATA\")?.let { add(\"$it\\\\npm\") }",
            "add(\"$it\\\\Programs\\\\claude\"); add(\"$it\\\\Microsoft\\\\WinGet\\\\Links\")",
            "listFiles()?.sortedDescending()?.forEach { add(\"${it.path}/bin\") }",
            "if (windows) listOf(\"$program.exe\", \"$program.cmd\", \"$program.bat\", program) else listOf(program)",
            "hint?.takeIf { File(it).canExecute() }?.let { return@withContext it }",
            "e[\"PATH\"] = listOfNotNull(programDir, loginPath).joinToString(File.pathSeparator)",
            "return@runCatching ProcessResult(-1, out.toString(), \"Timed out after ${timeoutMs / 1000} s\")",
            "while (errTail.size > 20) errTail.removeFirst()",
            "for (line in feed) { out.write(line.toByteArray()); out.flush() }",
            "p.descendants().forEach { it.destroy() }",
            "ProcessBuilder(\"cmd\", \"/c\", \"start\", \"\\\"Neue Master Tool\\\"\", \"cmd\", \"/k\", command).start()",
            "val script = \"$command; exec \\\"\\${SHELL:-bash}\\\"\"",
            "listOf(\"xfce4-terminal\", \"-x\", \"bash\", \"-lc\", script)",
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
    assert!(held >= 15, "pinned lines were lost: {held}");
}
