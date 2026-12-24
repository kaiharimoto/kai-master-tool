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
            "last?.images.orEmpty().mapNotNull { PictureFiles.ofConversation(aiRoot, it.file) }.map { it.absolutePath }",
            "if (wire == Wire.CLAUDE_CLI && !request.resume.isNullOrBlank() && !run.spoke && run.lostSession) {",
            "val words = (listOf(CliCarry.message(request.history, message)) + told.map { QueuedWords.line(it) }).joinToString(\"\\n\\n\")",
            "run = run(launch(words, null), request.inbox, told)",
            "if (claude.begun && claude.finished == null) began.complete(Unit)",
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
            "fun whatIsQueuedStaysQueuedWhenTheAppNeverBegins() = runBlocking {",
            "fun aQueuedMessageGoesWithAConversationBegunAgain() = runBlocking {",
            "fun aPictureIsNamedToCodexOnlyWhereAiKeepsThem() = runBlocking {",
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
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/remote/PhoneRemote.kt",
        &[
            "desk?.takeIf { it.door != f.door }?.let",
            "if (following) RemoteNotices.between(before, f).forEach(notify)",
            "val going = connected && RemoteNotices.going(feed)",
            "val code = RemotePairing.read(text) ?: return@withContext \"That is not a code from Neue's Remote on a computer.\"",
            "val got = if (home.isSuccess || d.door.isBlank()) home else",
            "val words = RemoteMessages.words(m, name(), asked)",
            "note = reply.refused?.let { \"The desk refused: $it\" } ?: reply.ok",
            "if ((size(RemoteMail.FEED) ?: 0L) > SYNCED_MOST) return Synced(null, NOT_SEALED)",
            "val payload = MailSeal.open(text, RemoteMail.FEED, d.fingerprint) ?: return Synced(null, NOT_SEALED)",
            "val seq = (read(RemoteMail.SEQ)?.trim()?.toLongOrNull() ?: 0L) + 1",
            "?: \"Send this to your desk through sync?\"",
            "keys.sign(words, RemoteMail.signed(fp, seq, now, text)).getOrElse { note = it.message ?: \"Not approved.\"; return false }",
            "syncedReplies().forEach { r -> if (r.seq < seq) write(RemoteMail.path(fp, r.seq), null) }",
            "const val SYNCED_MOST = 4L * RemoteFeed.BYTES_MOST",
            "const val PATH = \"remote/desk.json\"",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/remote/RemoteMailDesk.kt",
        &[
            "if (!f.isFile || f.length() > RemoteMail.LETTER_BYTES) null",
            "?.takeIf { it.phone == d.fingerprint }",
            "files.write(RemoteMail.SEEN, RemoteMail.writeSeen(next))",
            "val replies = if (big) emptyList() else RemoteMail.readReplies(MailSeal.open(files.read(path), path, identity.fingerprint))",
            "val fresh = mine.filter { it.letter.seq !in answered }.map { j ->",
            "if (m == null) \"Refused: ${j.refusal}\" else",
            "if (!h.neue.prefs.ai.enabled) return",
            "f.copy(swarm = SwarmFeed.decode(SwarmFeed.encode(h.swarm.feed()))) else f",
            "val reversed = all.mapNotNull { it.reverses }.toSet()",
            "SwarmFeed.row(e, KeeperCalibration.of(e).id, e.n in reversed, standing[e.draft])",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/remote/RemoteDesk.kt",
        &[
            "ai.stored(conversation)?.title.orEmpty().ifBlank { conversation },",
            "profiles = profiles.map { RemoteFeed.Profile(it, lastMinutes(ai)[it] ?: START_MINUTES) },",
            "crews.reviews.of(conversation).filter { it.pending }.map { w -> change(conversation, w) }",
            "w.entries.isNotEmpty() -> \"${w.entries.size} playbook entries\"",
            "\"+${w.added.size} −${w.removed.size} entries\"",
            "if (!ai.h.neue.prefs.ai.enabled) error(AI_OFF)",
            "ai.crews.tray.firstOrNull { it.id == m.question && it.conversation == m.conversation }",
            "RemoteMessages.notAsShown(m, question(row.conversation, row.id, row.who, row.title, row.detail))?.let { error(it) }",
            "row.reply(m.reply == RemoteMessages.YES)",
            "if (m.task.isBlank()) ai.crews.stop(m.conversation) else ai.crews.cancel(m.conversation, m.task)",
            "RemoteMessages.deckRefusal(m, deck.orEmpty())?.let { error(it) }",
            "CrewForm.Fields(m.brief, m.profile, RunBudget.CLOCK, m.minutes.toString(), \"\", deck,",
            "if (ai.running) error(\"The desk is answering something now; try again when it is done.\")",
            "if (!w.pending) error(\"That change is decided already.\")",
            "if (change(m.conversation, w).print != m.print) error(\"That change is not the one your phone showed: open the review again.\")",
            "via = \"phone:\" + device.name.take(60)",
            "s.confirmFromRemote(m.id, m.print, device.name)?.let { error(it) } ?: \"Confirmed to run on this desk.\"",
            "if (!ai.prefs.heavySwarm || !ai.h.swarmStarted) error(\"Heavy Swarm is off on the desk: turn it on there.\")",
            "s.agreeSigned(m.campaign, m.n, device.fingerprint.take(16), m.sampled, m.print)",
            "if (card.print != m.print) error(\"That campaign is not as your phone showed it: open it again.\")",
            "if (card.print != m.print) error(\"That class is not as your phone showed it: open it again. If this keeps happening, update Neue on your phone.\")",
            "const val AI_OFF = \"Ai is off on the desk: turn it on there, then try again.\"",
            "const val START_MINUTES = 30",
            "const val LAST_MINUTES = \"run/start-minutes.json\"",
            "if (profile.budget.kind != RunBudget.CLOCK) return",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/remote/RemoteDoor.jvm.kt",
        &[
            "filter { it.isUp && !it.isLoopback && !it.isVirtual }",
            "filter { it is Inet4Address && RemoteServer.lan(it) }",
            "if (!ai.h.neue.prefs.ai.enabled) return RemoteDesk.AI_OFF",
            "val pick = if (all.size == 1) all.single().second else chosen(ai)?.takeIf { c -> all.any { it.second == c } }",
            "\"The door could not open: ${it.message}\"",
            "if (throughDoor(ai)) s.startDoorEnd()",
            "val s = server ?: error(\"Open the door first.\")",
            "private const val CHOSEN = \"remote/interface\"",
            "private const val THROUGH_DOOR = \"remote/through-door\"",
        ],
    ),
    (
        "app/neue/src/androidMain/kotlin/com/kaiharimoto/neue/remote/PhoneKeys.kt",
        &[
            ".setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_NONE)",
            ".setCertificateSubject(X500Principal(\"CN=Neue phone\"))",
            ".setUserAuthenticationRequired(true)",
            ".setInvalidatedByBiometricEnrollment(true)",
            "b.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL)",
            "b.setUserAuthenticationValidityDurationSeconds(-1)",
            "b.setUserAuthenticationValidityDurationSeconds(ApprovalKeyPlan.VALIDITY_SECONDS)",
            "const val TLS = \"neue.remote.tls\"",
            "const val APPROVAL = \"neue.remote.approval\"",
        ],
    ),
    (
        "app/neue/src/androidMain/kotlin/com/kaiharimoto/neue/remote/ApprovalPrompt.kt",
        &[
            "ApprovalKeyPlan.CREDENTIAL_WINDOW -> confirmThenSign(words, data)",
            "BiometricPrompt.Builder(activity).setTitle(TITLE).setDescription(words)",
            "BiometricPrompt.CryptoObject(signature),",
            "IllegalStateException(\"The phone could not sign: try again.\")",
            "IllegalStateException(\"Not approved: $errString\")",
            "if (cont.isActive) cont.resume(r.resultCode == Activity.RESULT_OK)",
            "const val TITLE = \"Approve on the desk\"",
        ],
    ),
    (
        "app/neue/src/androidMain/kotlin/com/kaiharimoto/neue/remote/RemoteKeys.android.kt",
        &["IllegalStateException(\"Open Neue to approve.\")"],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/remote/PhoneRemoteTest.kt",
        &[
            "fun stop()",
            "fun plan()",
            "fun make()",
            "fun approvalPublic()",
            "fun certFingerprint()",
            "fun forget()",
            "fun code()",
            "fun aPhonePairsKeepsTheDeskAndApprovesWhatItWasShown()",
            "fun aNoAtThePromptSendsNothing()",
            "fun aWrongCodeOrAnUnpairedPhoneKeepsNothing()",
            "fun aClosedRemoteFollowsARunAndSaysItsQuestionAndItsEnd()",
            "fun aDeskPairedBeforeTheDoorReads()",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/remote/RemoteAiOffTest.kt",
        &["fun aiOffRefusesEveryMessage() = runBlocking"],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/remote/RemoteInsideOnlyTest.kt",
        &[
            "fun thePhonesSwitchStartsACrewThatReadsNothingFromOutside() = runBlocking",
            "fun withoutItThePhonesStartIsAsItWas() = runBlocking",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/crew/CrewSchedules.kt",
        &[
            "const val DESK_FILE = \"run/desk-id\"",
            "fun runsHere(s: Schedule): Boolean = Schedules.confirmedHere(s, desk, confirmed)",
            "val s = read().firstOrNull { it.id == id && it.desk == desk } ?: return@withLock \"That schedule is not this desk's.\"",
            "if (Schedules.print(s) != print) return@withLock",
            "DiagnosticLog.event(\"Schedule ${s.id} confirmed by the person, via remote: $device.\")",
            "if (it.id == id) it.copy(paused = paused) else it",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/crew/CrewReviews.kt",
        &[
            "return@synchronized \"That write is decided already.\"",
            "if (all.any { CrewReview.after(w, it) }) return@synchronized \"A later write to the same place waits: decide it first.\"",
            "return@synchronized \"The playbook could not be read; nothing was undone.\"",
            "CrewReview.write(CrewReview.decide(all, n, CrewWrite.UNDONE))",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/feedback/FeedbackStore.kt",
        &[
            "if (kind !in Feedback.KINDS || !Feedback.known(target)) return null",
            "val t = Tap(UUID.randomUUID().toString(), System.currentTimeMillis(), target, kind, via.take(80))",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/pages/SettingsPage.kt",
        &[
            "addresses.size == 1 -> Words(\"On ${addresses.single().first}\")",
            "{ it?.first ?: \"Choose the network your phone is on\" }",
            "if (aiOn) Action(\"Open the door\", { problem = RemoteDoor.open(ai); open = RemoteDoor.open })",
            "if (aiOn) Action(\"Pair a phone\", { RemoteDoor.pairingCode().onSuccess { code = it }.onFailure { problem = it.message } })",
            "Action(\"Close the door\", { RemoteDoor.close(); open = false; code = null })",
            "name = \"Also through your door\")",
            "QrPicture(it, Modifier.size(180.dp))",
            "Words(\"Scan it with Neue on your phone: good for ${left / 60}:${(left % 60).toString().padStart(2, '0')}, for one phone.\")",
            "if (devices.isEmpty()) Words(\"No phone is paired.\")",
            "else \"The assistant is off: the door is closed and nothing a phone sends is acted on",
            "!aiOn -> Words(\"Turn the assistant on to pair this phone.\")",
            "r.texts.firstOrNull { it.startsWith(\"NMTR1:\") }",
            "if (!on) RemoteDoor.close()",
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
    assert!(held >= 255, "pinned lines were lost: {held}");
}
