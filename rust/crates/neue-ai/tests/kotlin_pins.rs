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
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/CliBackend.kt",
        &[
            "val last = request.history.lastOrNull { it.role == Role.USER && !it.isToolResults }",
            "val web = CliWeb.forTurn(request)",
            "request.maxTurns, streamInput = request.inbox != null)",
            "\"<instructions>\\n${request.system}\\n</instructions>\\n\\n$words\" else words",
            "if (wire == Wire.CLAUDE_CLI && !request.resume.isNullOrBlank() && !run.spoke && run.lostSession) {",
            "\"${File(program).name} stopped (exit ${exit?.code ?: \"?\"}).\"",
            "val feed = if (inbox != null && wire == Wire.CLAUDE_CLI) Channel<String>(Channel.UNLIMITED) else null",
            "send(BackendEvent.Delivered(QueuedWords.turn(taken, System.currentTimeMillis())))",
            "if (feed != null && claude.finished != null && !feed.isClosedForSend) {",
            "const val QUEUE_LOOK_MS = 300L",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/ai/AiPlatform.jvm.kt",
        &[
            "val p = ProcessBuilder(shell, \"-ilc\", \"echo __PATH__\\$PATH\").redirectErrorStream(true).start()",
            "add(\"$home/.volta/bin\")",
            "System.getenv(\"LOCALAPPDATA\")?.let { add(\"$it\\\\Programs\\\\claude\"); add(\"$it\\\\Microsoft\\\\WinGet\\\\Links\") }",
            "File(\"$home/.nvm/versions/node\").listFiles()?.sortedDescending()?.forEach { add(\"${it.path}/bin\") }",
            "if (windows) listOf(\"$program.exe\", \"$program.cmd\", \"$program.bat\", program) else listOf(program)",
            "e[\"PATH\"] = listOfNotNull(programDir, loginPath).joinToString(File.pathSeparator)",
            "return@runCatching ProcessResult(-1, out.toString(), \"Timed out after ${timeoutMs / 1000} s\")",
            "while (errTail.size > 20) errTail.removeFirst()",
            "p.descendants().forEach { it.destroy() }",
            "DesktopOs.WINDOWS -> ProcessBuilder(\"cmd\", \"/c\", \"start\", \"\\\"Neue Master Tool\\\"\", \"cmd\", \"/k\", command).start()",
            "listOf(\"xfce4-terminal\", \"-x\", \"bash\", \"-lc\", script),",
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
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/PrivateFoldersTest.kt",
        &[
            "fun aPre1099KeysFileIsMovedOutOfAisFolderAndRead() {",
            "fun aLeftoverOldFileNeverWinsAndNeverStays() {",
            "fun theClisFolderIsEmptyAndOutsideAisAndTheKeys() {",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiRun.kt",
        &[
            "studies -> intensity.effort",
            "AiSession.MODE_WRITE -> intensity.steps * 2",
            "AiSession.MODE_SEMINAR -> intensity.steps * 2",
            "intensity.questions * 3 + 8",
            "AiSession.MODE_WORLD -> AgentLoop.MAX_STEPS * 2",
            "AiSession.MODE_EFFECTS -> AgentLoop.MAX_STEPS * 3",
            "if (start.mode == AiSession.MODE_TUNE) intensity.questions * 2 else intensity.steps / 2",
            "val budget = if (model.runsOwnLoop) 0 else budgetFor(connection)",
            "val wordsOnly = correction && start.mode == AiSession.MODE_DUEL",
            "\"A correction is a word to the player: it moves, peeks and watches nothing on the table.\"",
            "val ready = if (budget > 0) summarizedIfLong(start, model, connection, budget) else start",
            "ready.system, files.hydrate(ready.sent), offered, connection.model, effort, ready.resume,",
            "}.filter { line || it.name !in ClaudeTools.names },",
            "val turn = if (activity.isNotEmpty() && event.turn.role == Role.ASSISTANT) {",
            "if (turn.role == Role.ASSISTANT || turn.isToolResults) activity = emptyList()",
            "if (event.measured) session?.let { commit(it.copy(context = event.usage.window)) }",
            "is AgentEvent.Retrying -> reasoning = \"\"",
            "if (start.turns.any { t -> t.images.isNotEmpty() } && Vision.refused(event.message)) {",
            "Part.Text(\"$partial \u{2026}\")",
            "AgentLoop.unanswered(it, ranResults[it.id], it.id == runningCall, stopping)",
            "serverWeb = profile?.serverWeb(prefs, connection) ?: ToolTiers.serverWeb(prefs, connection),",
            "crews.reviews.taint(start.id, CrewEntry.ROOT, listOf(source))",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiContext.kt",
        &[
            "internal fun AiState.budgetFor(connection: AiConnection): Int = windowOf(connection)",
            "val next = s.copy(summary = summary + standingContext(s), summarized = cut, context = 0)",
            "\"\\n\\nThe person asked that the summary keep: $it\"",
            "val pieces = Compaction.chunks(s.turns.subList(s.summarized.coerceAtMost(cut), cut))",
            "model.turn(TurnRequest(s.system, listOf(ask), emptyList(), connection.model, \"low\")).turnTracedFor(this, \"compact\", s.id, connection)",
            "if (u.costUsd == null && s.usage.costUsd != null)",
            "val summary = summarise(s, model, connection, s.turns.size, null)",
            "commit(it.copy(summary = summary, carriedFrom = s.id))",
            "crews.reviews.carry(s.id, it.id)",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiHelpers.kt",
        &[
            "if (!prefs.factCheck || AiState.PHASE < 3) return",
            "val table = s.mode == AiSession.MODE_DUEL && duelAsked",
            "internal const val CHECKER_STEPS = 8",
            "tools.filter { it.name in look },",
            "(if (name in Numbers.BARE_TOOLS) calculated else looked) += it.content",
            "return CheckerResult(grounded.ifEmpty { FactCheck.unreadable(said) }, spent, complete = true)",
            "if (crews.here) return crews.delegate(session?.id ?: \"delegate\", task, steps)",
            "val look = ToolTiers.offered(tools.filter { it.name in AiTools.readOnly }, prefs, on)",
            "ChatTurn.user(\"The job: \" + task.trim())",
            "report.ifBlank { \"(Nothing written yet.)\" }",
            "tools.filter { it.name in Roles.ADVISOR.tools }",
            "if (consultsInRun >= ConsultBrief.DEFAULT_CAP)",
            "\"no such entry in the open deck's brain\"",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiFiles.kt",
        &[
            "val path = \"images/${AiMemory.safeId(sessionId)}/$sha.$ext\"",
            "MessageDigest.getInstance(\"SHA-1\")",
            "size > 24",
            "if (known != null && known.modified == modified && known.length == length) return known.summary",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiHarness.kt",
        &[
            "header(\"Accept\", \"text/html,application/json;q=0.9,*/*;q=0.5\")",
            "if (body.length > MAX_BODY) body.take(MAX_BODY) else body",
            "const val MAX_BODY = 2_000_000",
            "for (n in words.size downTo maxOf(1, words.size - 3)) {",
            "answered ${r.status.value} ${r.status.description}",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/AiQueueTest.kt",
        &[
            "fun aMessageSentWhileItWorksIsQueuedAndReadWithTheNextResults()",
            "fun aMessageQueuedDuringTheLastRoundIsTheNextMessage()",
            "fun stopGivesTheQueueBackToTheBox()",
            "fun stopDuringASummaryGivesTheQueueBackAndStartsNothing()",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/AiEndToEndTest.kt",
        &["fun everyToolBecomesAnAnthropicToolAndAReplyIsReplayedExactly()"],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/AiWebClientTest.kt",
        &[
            "fun aPageThatRedirectsOntoThisComputerIsRefusedAndNeverAskedFor()",
            "fun aRedirectToAnotherPublicPageIsFollowedByHandChecked()",
            "fun anAddressOnThisComputerIsNeverAskedFor()",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiTraces.kt",
        &[
            "synchronized(this) { recent = (recent + t).takeLast(MAX) }",
            "TraceBook.stale(d.list().orEmpty().toList(), day).forEach { File(d, it).delete() }",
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
    assert!(held >= 111, "pinned lines were lost: {held}");
}
