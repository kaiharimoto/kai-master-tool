//! The Kotlin lines the harness's port reads from `:neue`, held to the Kotlin source.
//!
//! A conversation is read and written by `AiFiles` in `:neue`, which no lane can call: the `ai-session` lane restates its
//! `Json` configuration in the exporter (`ParityAiSession.sessionJson`) and the port as `chat::SESSION_JSON`. The line is
//! pinned here, so when `AiFiles` changes how a conversation is kept, this fails, and the exporter, the port and the pin
//! change together.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiFiles.kt",
        &[
            "private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }",
            // `whole`: over whatever stands there, unlike Ai's other files (B428), whose Rust half is with R6.7c's builder.
            "write(path, json.encodeToString(AiSession.serializer(), session), whole = true)",
            r#"read("sessions/${AiMemory.safeId(id)}.json")?.let { runCatching { json.decodeFromString(AiSession.serializer(), it) }.getOrNull() }"#,
        ],
    ),
    (
        "app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/parity/ParityAiSession.kt",
        &["val sessionJson = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }"],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_kotlin_lines_a_conversation_is_kept_by_are_still_there() {
    let mut held = 0;
    for (file, lines) in PINS {
        let path = repository().join(file);
        let source = fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("{file} cannot be read ({error}). The conversation's port was read from it: find where the rule went and pin it here.")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange neue-core's chat::SESSION_JSON and ParityAiSession.sessionJson to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 4, "pinned lines were lost: {held}");
}
