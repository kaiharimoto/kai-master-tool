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
            "fun theMcpServerRefusesAPageWhoseOriginOnlyContainsLoopback() {",
            "fun claudeCodeRunsInTheEmptyFolderAndItsTokenFileLastsTheTurnOnly() = runBlocking {",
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
            "ByteArray(24).also { SecureRandom().nextBytes(it) }.joinToString(\"\") { \"%02x\".format(it) }",
            "HttpServer.create(InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0)",
            "!McpServerCore.originAllowed(exchange.requestHeaders.getFirst(\"Origin\")) -> McpReply(403, null)",
            "exchange.requestMethod == \"DELETE\" -> McpReply(200, null)",
            "exchange.requestMethod != \"POST\" -> McpReply(405, null)",
            "runCatching { exchange.sendResponseHeaders(500, -1) }",
            "override val url = \"http://127.0.0.1:$port/mcp\"",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/CliBackend.kt",
        &[
            "override val takesQueueMidRun: Boolean get() = wire == Wire.CLAUDE_CLI",
            "val last = request.history.lastOrNull { it.role == Role.USER && !it.isToolResults }",
            "val web = CliWeb.forTurn(request)",
            "CliRun.turnFile(workDir, \"system\", \"md\", request.system)",
            "CliRun.turnFile(workDir, \"mcp\", \"json\", ClaudeCli.mcpConfig(mcp.url, mcp.token))",
            "request.maxTurns, streamInput = request.inbox != null)",
            "\"<instructions>\\n${request.system}\\n</instructions>\\n\\n$words\" else words",
            "last?.images.orEmpty().map { File(aiRoot, it.file) }.filter { it.isFile }.map { it.absolutePath }",
            "if (wire == Wire.CLAUDE_CLI && !request.resume.isNullOrBlank() && !run.spoke && run.lostSession) {",
            "run = run(launch(CliCarry.message(request.history, message), null), request.inbox)",
            "\"${File(program).name} stopped (exit ${exit?.code ?: \"?\"}).\"",
            "auth = exit?.errTail?.let { ClaudeStream.looksLikeAuth(it) } == true,",
            "if (it is BackendEvent.TextDelta || it is BackendEvent.ToolSeen || it is BackendEvent.ReasoningDelta) spoke = true",
            "val feed = if (inbox != null && wire == Wire.CLAUDE_CLI) Channel<String>(Channel.UNLIMITED) else null",
            "if (feed != null && claude.finished != null && !feed.isClosedForSend) {",
            "send(BackendEvent.Delivered(QueuedWords.turn(taken, System.currentTimeMillis())))",
            "const val QUEUE_LOOK_MS = 300L",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/CliQueueTest.kt",
        &[
            "fun aQueuedMessageIsThePersonsAsSoonAsItIsWrittenWhileTheAppIsSilent() = runBlocking {",
            "fun aProgramThatEndsWithNoResultEndsTheRunThoughStdinWasOpen() = runBlocking {",
            "fun withNoInboxTheProgramGetsPlainWordsOnAClosedStdinAsBefore() = runBlocking {",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiConnections.kt",
        &[
            "internal fun AiState.ownMcp(tools: List<ToolSpec>, call: suspend (Part.ToolUse) -> Part.ToolResult): McpHandle? {",
            "instructions = \"The tools of Neue Master Tool for this piece of work only.\",",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/AiEndToEndTest.kt",
        &["fun theMcpServerAnswersOverHttpAndOnlyWithTheToken() {"],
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
    assert!(held >= 60, "pinned lines were lost: {held}");
}
