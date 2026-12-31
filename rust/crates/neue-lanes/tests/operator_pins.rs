//! The Kotlin lines the operator is read from, held to the Kotlin source (R6.8b).
//!
//! Its server, its life, its reading tools, its sight of the window and what the app shows of it are `:neue`'s, which no lane
//! can call: `neue_operator` and `neue_pages::operator` are their ports. What `:core` decides of them is held by the
//! `operator-*` lanes. When one of these lines changes, this fails, and the port, its tests and the pin change together.
//!
//! The Kotlin tests that were transcribed are named here one by one, so a new one there is seen here.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiClaudeTools.kt",
        &[
            r#"if (ctx[CrewRun] != null || ctx[StudyRun] != null) return fail("Only the conversation Claude opened messages Claude: say it in your report.")"#,
            r#"val line = ctx[ClaudeLine] ?: return fail("Only a conversation Claude opened, in its own run, messages Claude.")"#,
            "AiDesk.canRunCli && h.neue.prefs.operator.on && AiModes.tellsClaude(start.mode) && ChannelThread.claudeOpened(start.turns)",
            "val taint = crews.reviews.forClaude(conversation)",
            "val changes = keptWork(session)",
            "val ran = runCatching { traces.readKnown(7).getOrThrow() }",
            "Spend.window(ran.getOrDefault(emptyList()), now, span).usage.let { it.read + it.output }",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiClaudeTurns.kt",
        &[
            "return sendTurn(words, OperatorWords.BY, start = false)",
            "if (running || s.turns.lastOrNull()?.by != OperatorWords.BY) return false",
            "val asked = s.turns.indexOfLast { it.role == Role.USER && !it.isToolResults && it.text.isNotBlank() }",
            r#"answer.isEmpty() && stopped -> "(Stopped before it answered.)""#,
            "private const val REPLY_HEAD = 480",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiTraces.kt",
        &[
            ".flatMap { f -> TraceBook.readStrict(f.readText()) }",
            "ended + live.values.map { it.live() }.filter { it.id !in ids }",
        ],
    ),
    (
        // `door::Bounds`: thirty seconds for a request to come whole, and this computer's own address alone.
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/LocalHttp.kt",
        &[
            r#"private const val ARRIVES = "30""#,
            "HttpServer.create(InetSocketAddress(InetAddress.getLoopbackAddress(), port), 0)",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/OperatorServer.kt",
        &[
            "DoorThrottle(perAddress = 600, total = 600, open = 16, openPerAddress = 16)",
            "DoorThrottle(perAddress = 240, total = 600, open = 16, openPerAddress = 8)",
            "LocalHttp.create(port)",
            "if (DECIDES.any { (ex.requestHeaders[it]?.size ?: 0) > 1 }) return answer(ex, McpReply(400, null))",
            r#"if (ex.requestMethod != "POST" && ex.requestMethod != "DELETE") {"#,
            r#"ex.responseHeaders.add("Allow", "POST, DELETE")"#,
            "if (v.badToken) synchronized(lockout) { lockout.failed(v.address, System.currentTimeMillis()) }",
            r#"if (v.status == 401) ex.responseHeaders.add("WWW-Authenticate", "Bearer")"#,
            r#"methods.filter { it != "tools/call" && !it.startsWith("notifications/") }"#,
            r#"ex.requestHeaders.getFirst("User-Agent").orEmpty().take(80)"#,
            r#"why = if (result.isError) result.content.take(200) else """#,
            "const val MAX_BODY = 1024 * 1024",
            "const val MOST_CALLS = 50",
            r#"return answer(ex, McpReply(413, "At most $MOST_CALLS calls in one message."))"#,
            "const val MAX_SESSION = 128",
            "sessions = true,",
            r#"own == null || !LoungeAddress.loopback(own) || cf.isNullOrBlank() || ex.requestMethod != "GET" -> answerText(ex, 404, "")"#,
            r#"pending == null || n == null || !OperatorDoor.same(n, pending) -> answerText(ex, 404, "")"#,
            "!desk.prefs().door -> answerText(ex, 403, OperatorProbe.CLOSED)",
            "pictures = true,",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/DeskLaunch.jvm.kt",
        &[
            "actual fun keepRunningLeft(): Boolean = keeperFiles().any { it.isFile }",
            r#"listOf(File(Platform.dataDir, "operator/keep-running.vbs"), File(startupFolder(), "${Unattended.TASK}.vbs"))"#,
            r#"run("schtasks", "/Delete", "/TN", Unattended.TASK, "/F", mayFail = true)"#,
            r#"run("schtasks", "/Create", "/TN", Unattended.TASK, "/XML", task.absolutePath, "/F")"#,
            r#"run("launchctl", "bootout", "gui/$uid/${Unattended.AGENT}", mayFail = true)"#,
            r#"run("launchctl", "bootstrap", "gui/$uid", plist.absolutePath)"#,
        ],
    ),
    // Any code of an installer's is a failure here. In this app's own script 3010 is not (`unattended::windows_owing`): meant.
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/operator/Unattended.kt",
        &[r#"appendLine("if errorlevel 1 (")"#],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorUnattended.kt",
        &[
            "const val MAX_WAIT_MINUTES = 30",
            "if (schema.isNotEmpty() && !force) return Operated(",
            "if (!underway.compareAndSet(false, true)) return Operated(",
            "if (!force) busy().takeIf { it.isNotEmpty() }?.let {",
            "val server = Unattended.needsServer(h.neue.prefs.operator.on, runCatching { OperatorAlive.decode(alive.readText()) }.getOrNull())",
            "if (from == null || kept?.isFile != true || !mine.isFile || !DeskLaunch.canInstall) {",
            "if (Unattended.firstStart(text, version)) logFile.appendText(Unattended.startedLine(version, System.currentTimeMillis()) + \"\\n\")",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/KeepAwake.jvm.kt",
        &[
            r#"private const val NAME = "NeueMasterTool""#,
            "|<key>ProgramArguments</key><array><string>${xml(exe)}</string></array>",
            r#"-Name ${quote(name)} -Value ${quote("\"" + exe + "\"")} -ErrorAction Stop"#,
            r#"f.writeText("[Desktop Entry]\nType=Application\nName=Neue Master Tool\nExec=\"$exe\"\nX-GNOME-Autostart-enabled=true\n")"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorKeys.kt",
        &[
            "if (text.length <= BLOCK) return Withheld.keys(text, secrets)",
            "private const val BLOCK = 256 * 1024",
            "val whole = secrets.filter { it.length >= Withheld.SHORTEST }.fold(text) { t, s -> t.replace(s, Withheld.KEY) }",
            "append(Withheld.keys(whole.substring(at, till), secrets))",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/OperatorHost.kt",
        &[
            r#"private fun page(text: String, input: JsonObject): String = OperatorPaging.page(scrub(text), ToolArgs.int(input, "offset") ?: 0)"#,
            "SightTree.lines(clean(root, desk.secrets()), ",
            "CrewLog.read(scrub(it.readText()))",
            "Json.parseToJsonElement(scrub(f.readText())).jsonObject",
            "private const val TAIL_START = 16 * 1024",
            "[refused: keys or logins]",
            "[a link, not followed]",
            "[leads elsewhere, not opened]",
            r#"val depth = (ToolArgs.int(input, "depth") ?: 2).coerceIn(1, 4)"#,
            r#"ToolArgs.int(input, "tail") ?: 200"#,
            "private val SEEN_WRITE_MS = 60_000L",
            r#".take(40).filter { it.isLetterOrDigit() || it in "-_." }"#,
            r#"val limit = (ToolArgs.int(input, "limit") ?: 50).coerceIn(1, 200)"#,
            ".coerceIn(1_000, cap)",
            "if (messages.isNotEmpty()) desk.delivered(messages)\n        keepReader(name, next)",
            "?: last.takeIf { it > 0 && now - it <= 168 * CheckIns.HOUR_MS } ?: (now - 24 * CheckIns.HOUR_MS)",
            r#"(ToolArgs.int(input, "days") ?: 30).coerceIn(1, 365)"#,
            "measuresInput(decks = false, releases = 2)",
            "releases: Int = PairedMeasures.RELEASES + 1",
            "const val SHOTS_KEPT = 6",
            "const val WITHHELD = Withheld.KEY",
            "private const val MAX_TEXT = 32L * 1024 * 1024",
            "private const val TAIL_READ = 4L * 1024 * 1024",
            "private const val MAX_PICTURE = 40L * 1024 * 1024",
            r#"setOf("png", "jpg", "jpeg", "gif", "webp", "bmp")"#,
            r#"id.length in 1..128 && id != "." && id != ".." && id.all { it.isLetterOrDigit() || it == '.' || it == '_' || it == '-' }"#,
            r#"listOf("log.jsonl" to 40, "journal.jsonl" to 40, "gates.jsonl" to 20)"#,
            "val now = dir.name in live && stampOf(f) == newest",
            "groups.size} fingerprints, $crashed crashes kept",
            "alive.json: none this launch",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/OperatorIcons.kt",
        &["val SIZES = listOf(48, 96, 192, 512)"],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/WindowGrab.kt",
        &[
            "private val WAIT_MS = 4_000L",
            "fun fitPart(image: Image, part: ShotBox?, maxWidth: Int, quality: Int = 85): Fitted {",
            "surface.canvas.clear(-1)",
            "That part is outside the window (${image.width}×${image.height})",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/operator/WindowSight.kt",
        &["const val NODES = 6_000", "private const val WAIT_MS = 5_000L"],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorLife.kt",
        &[
            "val BACKOFF = listOf(5_000L, 30_000L, 120_000L, 300_000L)",
            "if (p.on && (handle == null || port != p.port)) {",
            "val wantDoor = p.on && p.door && running",
            "if (mine == bindEra && now != null && now.on && handle == null) apply(now)",
            "if (mine == era && door) {",
            "if (up.isNotEmpty() && TunnelHolder.CONNECTED in line) {",
            "} else if (up.isEmpty() && was) {",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorCenter.kt",
        &[
            "if (prefs.on && launchAt == 0L) {",
            "hasTunnelToken = { SecretStore.get(LoungeCenter.TUNNEL) != null },",
            "if (!p.on || !p.door || !running || checking) continue",
            "if (System.currentTimeMillis() - maxOf(tunnelKnock, bornAt) < QUIET_MS) continue",
            "Type the hostname Cloudflare carries to this desk first, such as desk.labrynth.info.",
            "Turn on Let Claude work in this app first: the check knocks on its door.",
            "if (call.door == OperatorDoor.Way.TUNNEL.word) tunnelKnock = maxOf(tunnelKnock, call.at)",
            "if (given.isEmpty()) return held",
            "because.read(messages.map { it.id })",
            "val line = if (call.tool in OperatorTools.operateNames && call.ok && acts) call.copy(because = synchronized(deliveries) { because.take() }) else call",
            "delay(1_000)",
            "writeWhole(f, ClaudeSettings.write(kept, unkept, System.currentTimeMillis()))",
            "ClaudeSettings::known).orEmpty()",
            "if (prefs.on && loadToken() == null) {",
            "ByteArray(32).also(SecureRandom()::nextBytes)",
            r#"const val TOKEN = "operator:token""#,
            r#"const val ALIVE = "alive.json""#,
            r#"const val REFUSED_FILE = "refused.jsonl""#,
            "const val KEEP = 50",
            "const val MAX_WIDTH = 1280",
            "const val CONNECTED_MS = 2 * 60_000L",
            "if (f.length() > OperatorLog.LIMIT) {",
            "if (f.length() > OperatorLog.LIMIT) f.delete()",
            "withTimeoutOrNull(3_000)",
            "if (key !in marks.dismissed && h.neue.note?.message != words) {",
            r#".filter { it.at > weekAgo && "crash:${it.at}" !in said }.takeLast(5)"#,
            r#"DateTimeFormatter.ofPattern("EEE HH:mm")"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorDesk.kt",
        &["onSuccess = { kept -> kept ?: make().takeIf { keep(it).isSuccess } },", "onFailure = { null },"],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorStatus.kt",
        &[
            r#"val panel = if (c.id == ai.active) " ← the panel's" else """#,
            r#"c.model.ifBlank { "the provider's default" }"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorDecisions.kt",
        &[
            "val first = kept.minOfOrNull { it.at } ?: Long.MAX_VALUE",
            "}.filter { it.at < first }",
            "return Read(logged + kept, unread)",
            "FileToChange.read(File(data, at), at, decode)",
            "asked(ClaudeSettings.FILE, ClaudeSettings::known)",
            "asked(name, OperatorLog::read)",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorBadge.kt",
        &[
            "if (!op.prefs.on || !op.connected(now)) return",
            "op.calls.take(6).forEach",
            "callLine(call).take(72)",
            r#"MenuEntry("Disconnect", hint = "Turns it off", danger = true"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorSettings.kt",
        &[
            r#""Let Claude work in this app","#,
            r#""••••••••" + it.takeLast(4)"#,
            r#"DateTimeFormatter.ofPattern("MM-dd HH:mm:ss")"#,
            r#"(if (call.ok) "ok ${call.ms} ms" else "failed: ${call.why.take(60)}")"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/tunnel/TunnelHolder.kt",
        &[
            "if (mine != generation) return",
            "if (listeners.isEmpty() && running) {",
            r#"replay = links.sorted().map { registered[it] ?: "$CONNECTED connIndex=$it" }"#,
            r#"const val CONNECTED = "Registered tunnel connection""#,
        ],
    ),
    ("app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueApp.kt", &["OperatorBadge(h)"]),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorOperate.kt",
        &[
            "synchronized(requests) { requests.before(rid, name) }?.let { return Operated(it.text, it.error) }",
            "if (lines.size > OperatorRequests.MAX || lines != was) requestsFile.writeText(",
            "(its frame thread is busy or hung): nothing was done. desk_status and desk_log still answer.",
            "private suspend fun once(name: String, input: JsonObject, who: String): Operated = locked(name, input) ?: when (name) {",
            "h.operator.lockHandingOver(reach)?.let { return Operated(it.said, true) }",
            r#"if (name == OperatorTools.CREW && op == "keep") h.operator.keepNeedsRead(targetsOf(op, input))?.let { return Operated(it.said, true) }"#,
            "val ids = listOfNotNull(ai.connection?.id) + ai.routes.roles.values.map { it.connection } + ai.routeConnections.values",
            r#"PhoneViewport(ToolArgs.int(input, "width_dp") ?: 390, ToolArgs.int(input, "height_dp") ?: 780)"#,
            "if (action in DeskAction.AI) OperatorReach.shellRefusal(providersInPlay(), action.name)?.let { return Operated(it, true) }",
            "OperatorDeckLaw.steps(target, action == DeskAction.REDO)?.let { return@onMain Operated(it, true) }",
            r#"if (target.neue.companionOpen && action != DeskAction.DISMISS) return@onMain Operated("Dismiss Duel Companion first.", true)"#,
            "val came = withContext(OperatorRun(who, id) { turns }) { h.ai.host.run(use) }",
            "evidence.kept(scope, use.copy(input = asked), said)",
            "if (r.content.length <= OperatorPaging.SIZE) return Operated(r.content, r.isError)",
            "DecisionLaw.settings(patch, current, mine.all, System.currentTimeMillis())?.let { return@onMain Operated(it.said, true) }",
            r#"OperatorPatch.unkept(patch, back)?.let { return@onMain Operated("Not applied: $it.", true) }"#,
            r#"OperatorReach.widening(h.neue.prefs.ai, decoded.ai)?.let { return@onMain Operated("Not applied: $it", true) }"#,
            "o.copy(on = if (off) false else o.on, keepRunning = keep ?: o.keepRunning)",
            "if (off) h.operator.applySoon() else h.operator.apply()",
            "if (OperatorLock.prefsChange(patch)) mine.unread?.let {",
            "if (write.tainted || unknown.isNotEmpty()) {",
            r#"} ?: return Operated("This crew has no write $n.", true)"#,
            r#"val e = all.firstOrNull { it.n == n } ?: return Operated("No entry $n.", true)"#,
            "val verdict = OperatorKeep.draft(d, printsOf(d.deck))",
            r#"why = listOf(why, verdict.journal).filter { it.isNotBlank() }.joinToString(" — ")"#,
            r#"if (op == "keep" && d == null) return Operated("Not kept: the draft of entry $n is gone, or could not be read just now.", true)"#,
            "val said = h.swarm.reverse(campaign, n, to, DecidedBy.OPERATOR, why, law = {",
            "val waits = d?.decided?.takeIf { it.reverses != null }?.copy(n = e.n)",
            "brief, preset, RunBudget.CLOCK, (minutes ?: RunProfile.preset(preset).budget.minutes).toString(), \"\",",
            r#"if (preset == RunProfile.STUDY) " Open the deck in the builder first." else """#,
            "inTheWay().takeIf { it.isNotEmpty() }?.let { w ->",
            "ai.startCrew(brief, profile, by = ASKER)",
            r#"const val ASKER = "operator:claude""#,
            r#"OperatorKeep.readFirst(setOf("crew:$conversation"), write.at, h.operator.calls())"#,
            r#"if ("read, not verified" in why) ": read, not verified — no check stands behind it." else ".""#,
            "return setOf(Ledger.fingerprint(d, index::byId), Ledger.fingerprintV1(d))",
            r#"h.neue.note = Note("Claude: $text", lastsMs = 15_000)"#,
            "const val NOTE_CAP = 600",
            "const val MAIN_MS = 20_000L",
            "const val PAGES_MAX = 20",
            "const val PAGES_KEPT_MS = 10 * 60_000L",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/OperatorDeckLaw.kt",
        &[
            "if (deck == null || before == after) return null",
            "if (id != null && nextId == id) change(h, id, deck, next)?.let { return it }",
            "DecisionLaw.deleting(deck, decided, System.currentTimeMillis())?.said",
            "h.ai.files.readToChange(ProposalPaths.of(deck))",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/crew/CrewReviews.kt",
        &[
            r#"private val DESK = "@desk""#,
            r#"private val UNKNOWN = "@unknown""#,
            "if (!begun) add(Unwatched.NOT_BEGUN_HERE)",
            r#"/outside.json""#,
        ],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/duel/Provenance.kt",
        &[r#"const val VIA_OPERATOR = "operator""#],
    ),
];

/// Kotlin's tests of what is here, by their names, each transcribed under its own in `neue-operator/tests/`.
const TESTS: &[(&str, &[&str])] = &[
    (
        "OperatorServerTest",
        &[
            "theTokenIsAsked",
            "oneMessageHoldsSoManyCallsAndNoMore",
            "aWebPagesOriginIsRefused",
            "theTunnelIsRefusedWhileTheDoorIsShutAndOutsideClaudesRange",
            "fiveWrongTokensLockAnAddressAndOnlyThatOne",
            "getIs405AndDeleteIs200",
            "initializeListsTheToolsWithTheirHints",
            "theLastEndsAreReadFromTheLogsLastWritten",
            "everyToolAnswers",
            "aLongAnswerPagesAndContinues",
            "theScreenshotIsAnImage",
            "theProbeAnswersItsOwnNonceThroughTheTunnelOnly",
            "aPictureInTheDataFolderComesBackAsASmallerJpeg",
            "theRightTokenIsNeverLockedOutHere",
            "aPagesGetIsAnsweredBeforeAnythingIsCounted",
            "theTunnelNeverStarvesThisComputersDoor",
            "aKeyNeverComesOutAPieceAtATime",
            "aRunIdNeverLeavesItsFolder",
            "aSessionBegunOnAnotherBuildsToolsHearsTheyChanged",
            "connectionsThatSendNoMoreDoNotShutTheDoor",
            "whatDecidesWhoMayComeInIsSaidOnce",
        ],
    ),
    (
        "OperatorLifeTest",
        &[
            "theServerStartsAtLaunchWithTheSwitchOnAndNotWithItOff",
            "theDoorStartsTheTunnelAtLaunchOnlyWithAToken",
            "anEndedTunnelIsStartedAgainWithBackoff",
            "aWaitingRestartIsDroppedWhenTheDoorCloses",
            "theLoungeClosingNeverCutsTheDoorOff",
            "itIsStartedFromTheAppsLifetime",
            "aPortInUseIsTriedAgainWithBackoffUntilItOpens",
            "aTunnelThatLostItsConnectionsNeverShowsConnected",
            "aDoorThatJoinsARunningTunnelKnowsEveryConnection",
            "aServerThatCannotOpenNeverSaysItIsAlive",
        ],
    ),
    (
        "OperatorOperateTest",
        &[
            "settingsArePatchedWholeOrNotAtAll",
            "phoneTargetsShareTheDeckButNeverSilentlyNavigateTheDesktop",
            "aNoteAndAnActionRunAsKaisDo",
            "aisToolsRunAsThePersonAndCodexIsRefused",
            "theOperatorsReachIsTheOneCallNeverALoopInsideIt",
            "whatClaudesHandDidIsSaidSo",
            "turningItselfOffFromACallGetsItsWholeAnswerOut",
        ],
    ),
    (
        "OperatorUnattendedTest",
        &[
            "aFirstStartAfterAnUpdateIsWrittenOnce",
            "threeCrashesWithNothingKeptAreSaidNotRolledBack",
            "desk_updateSaysWhyWhenGitHubCannotBeAsked",
            "oneScriptAtATimeWaitsForThisProcess",
        ],
    ),
    (
        "OperatorDecisionsTest",
        &[
            "theLogReadsEveryStoreAndTheLawRefusesAReversalOfKais",
            "aRecordThatIsThereAndDoesNotReadHoldsWhatItWouldJudge",
            "aCrewsWriteWhoseRecordDidNotReadIsNeverKeptUnjudged",
            "aChangeThatCouldNotBeWrittenDownIsKnownAndGoesWithTheNext",
            "aDecisionOfKaisThatWaitsOrComesMeanwhileIsNotReversed",
        ],
    ),
    ("OperatorLooksTest", &["everyLookChangesNothingStored"]),
    ("OperatorTokenTest", &["anUnreadableKeysFileIsNeverWrittenOver", "aTokenIsMadeOnlyOverAStoreReadWhole"]),
    (
        "OperatorSightTest",
        &["aPartOfTheWindowAndWhatMovedSinceInTheWindowsPixels", "theTreeIsWordsInTheWindowsPixelsAndNoKey"],
    ),
    ("OperatorCrashesTest", &["theListSaysFixedBackAndNew", "anEntryComesBackWholeAndPaged", "noCrashesSaysSo"]),
    ("OperatorDigestHostTest", &["theHelloKeepsACadenceAndTheDigestReadsTheLogs"]),
    ("OperatorIconsTest", &["theIconsAreTheMarksPngsAtTheirSizes"]),
    (
        "OperatorLawTest",
        &[
            "itsToolsAreNotAis",
            "onlyTheOperatorMakesAnOperatorRun",
            "aisCodeNeverReachesTheOperator",
            "itsSwitchesAreThisDevicesAndThePersons",
            "noActionPaletteOrCommandTurnsItOn",
            "refusedPathsAreRefused",
            "noAnswerCarriesAPlantedSecret",
            "aPartOfAKeptValueIsWithheldToo",
            "theMeasuresReadOnlyWhatTheAppsCodeWrote",
        ],
    ),
    ("OperatorUnreadInboxTest", &["whatActsWaitsUntilItReads"]),
    (
        "OperatorChannelLawTest",
        &[
            "aisWordNamesNoActionToolOrArgument",
            "theEnvelopeIsTheCodes",
            "theOperatorNeverSpeaksIntoAisConversationAsThePerson",
            "everyOperateToolHasItsPlaceUnderTheLock",
            "onlyAChatTellsClaudeAndOnlyTheRunsStarterSaysSo",
        ],
    ),
    (
        "OperatorChannelTest",
        &[
            "nobodyListeningMeansItIsNeverOffered",
            "onlyTheRunThatCarriesTheLineSpeaks",
            "aisWordArrivesInAnEnvelopeCodeStamped",
            "theLockHoldsEveryExceptionAndChangeWhateverAMessageIsAbout",
            "claudesTurnIsJudgedOnEveryMessageKeptAsItsAnswerWouldBe",
            "spendThatCannotBeReadPausesAndARunUnderWayCounts",
            "anOperateCallSaysWhatItWasReadAfter",
            "aRefusedCallHandsOverWhatIsUnreadAsClaudesRead",
        ],
    ),
    (
        "OperatorTurnsTest",
        &[
            "claudesTurnIsClaudesAndItsAnswerComesBack",
            "oneSpeakerAtATimeAndThePanelIsNeverSwitched",
            "thePersonSpeakingClosesClaudesThread",
            "aThreadClosesAtItsHops",
        ],
    ),
    (
        "OperatorTurnHoldTest",
        &[
            "aTurnHoldsFromItsAcceptanceUntilItsAnswerIsRead",
            "aRefusedAnswerStillHoldsUntilTheCodesEndIsRead",
            "tellClaudeIsAnsweredOnlyInsideItsOwnLine",
            "realReadsAndWhatIsNotKnownAreTwoValues",
        ],
    ),
    (
        "OperatorKeptTest",
        &[
            "aKeyOverAPagesEdgeIsInNeitherPage",
            "aFirstAnswerIsKeptWithNoKeyInIt",
            "whatProvesANumberHoldsNoKey",
            "whatIsWrittenDownOfACallHoldsNoKey",
            "aWriteThatIsNotThereIsNotSaidToBeKept",
            "aCallTheWindowDidNotTakeUpIsNeverMadeAndOneItBeganIsNotSaidToBeUndone",
        ],
    ),
    (
        "TunnelHolderTest",
        &[
            "oneProcessWhileEitherDoorWantsIt",
            "turningTheOperatorOffLeavesFriendsIn",
            "anEndedProcessStartsAgainForTheNextDoorAndAnOldEndIsNotHeard",
            "startAgainStartsOneNewProcessForBothDoorsWithTheNewToken",
            "noTokenSaysSo",
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_kotlin_lines_the_operator_is_read_from_are_still_there() {
    let mut gone = Vec::new();
    let mut held = 0;
    for (file, lines) in PINS {
        let source = fs::read_to_string(repository().join(file))
            .unwrap_or_else(|why| panic!("{file} cannot be read ({why}). Find where the rule went and pin it here."));
        for line in *lines {
            if source.contains(line) {
                held += 1;
            } else {
                gone.push(format!("{file}\n    {line}"));
            }
        }
    }
    assert!(gone.is_empty(), "change the port to match the new Kotlin, then pin the new line:\n{}", gone.join("\n"));
    assert!(held >= 135, "pinned lines were lost: {held}");
}

/// `theTokenIsAsked` as Rust's test is called.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Tests of Kotlin's that go by another name here, for the rule is another or more is held.
const OTHERWISE: [(&str, &str); 2] = [
    // A thread goes on while more of its work is kept (IMPROVEMENTS 130), and no count of turns closes it.
    ("aThreadClosesAtItsHops", "a_thread_that_moves_nothing_stops_after_three_exchanges"),
    ("noTokenSaysSo", "no_token_says_so_and_neither_does_one_that_will_not_start"),
];

#[test]
fn every_kotlin_test_of_it_is_here_by_its_name() {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let own = fs::read_dir(crates.join("neue-operator/tests")).expect("the operator's tests").flatten();
    // The tunnel is both doors', with its tests; and what the app does at its start is the app's.
    let ours: String = own
        .map(|entry| entry.path())
        .chain(
            ["neue-net/tests/tunnel.rs", "neue-app/src/launch/tests.rs", "neue-runs/src/claude_tests.rs"]
                .map(|f| crates.join(f)),
        )
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect();
    for (file, names) in TESTS {
        let at = repository().join(format!("app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/operator/{file}.kt"));
        let source = fs::read_to_string(&at).unwrap_or_else(|why| panic!("{file} cannot be read ({why})"));
        assert_eq!(
            source.matches("@Test").count(),
            names.len(),
            "{file} has another test: transcribe it, and name it here"
        );
        for name in *names {
            assert!(source.contains(&format!("fun {name}(")), "{file}.{name} is gone");
            let ours_is = OTHERWISE
                .iter()
                .find(|(kotlins, _)| kotlins == name)
                .map_or_else(|| snake(name), |(_, is)| (*is).to_string());
            assert!(ours.contains(&format!("fn {ours_is}(")), "{file}.{name} is not here");
        }
    }
}
