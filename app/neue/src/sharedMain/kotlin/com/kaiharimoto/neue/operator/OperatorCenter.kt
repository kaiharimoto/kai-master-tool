package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.operator.PairedMeasures
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import kotlinx.coroutines.runBlocking
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.ChannelAsk
import com.kaiharimoto.mastertool.core.operator.ChannelGovernor
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.OperatorBecause
import com.kaiharimoto.mastertool.core.operator.OperatorDeliveries
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.SightNode
import com.kaiharimoto.neue.Note
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorDoor
import java.time.Instant
import com.kaiharimoto.mastertool.core.operator.OperatorReader
import com.kaiharimoto.mastertool.core.operator.CheckIns
import com.kaiharimoto.mastertool.core.operator.OperatorAlive
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.DecisionLaw
import com.kaiharimoto.mastertool.core.operator.DecisionLog
import com.kaiharimoto.mastertool.core.operator.SettingChange
import com.kaiharimoto.mastertool.core.operator.ClaudeSettings
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorPrefsView
import com.kaiharimoto.mastertool.core.operator.OperatorProbe
import com.kaiharimoto.mastertool.core.operator.OperatorRefusal
import com.kaiharimoto.mastertool.core.operator.RefusalTally
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.lounge.LoungeCenter
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.FileToChange
import com.kaiharimoto.neue.platform.UnreadableFile
import com.kaiharimoto.neue.platform.Platform
import io.ktor.client.plugins.timeout
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import java.io.File
import java.security.SecureRandom

/**
 * Claude at your desk (Phase K, `docs/phases/K.md`): the operator as the app holds it — its switches (only Settings'
 * controls set them), its token (kept with the app's secrets, `operator:token`), its server, its share of the tunnel, and
 * what it was asked, written down for kai.
 */
class OperatorCenter(private val h: NeueHolders) : OperatorDesk {
    private val scope = Background.scope("Claude at your desk", Dispatchers.Main)
    private val writeLock = Any()

    val prefs: OperatorPrefs get() = h.neue.prefs.operator
    val available: Boolean get() = OperatorPlatform.available

    var running by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    /** What the shared tunnel said last, while the door wants it. */
    var tunnel by mutableStateOf<String?>(null)
        private set
    /** The token as read once and kept in memory (Phase K's review): never read again on a knock. */
    var token by mutableStateOf<String?>(null)
        private set
    val hasToken: Boolean get() = token != null
    /** The newest calls, newest first: Settings' What Claude did and the bar's menu. */
    val calls = mutableStateListOf<OperatorCall>()
    /** When a call last came in: the bar shows Claude for two minutes after. */
    var lastAt by mutableLongStateOf(0L)
        private set
    /** Knocks refused since the app opened: Settings says how many, never each. */
    var refusedCount by mutableStateOf(0)
        private set
    var checking by mutableStateOf(false)
        private set
    var check by mutableStateOf<LoungeProbe.Probe?>(null)
        private set
    /** Keep Neue running can be registered here: an installed build on Windows or a Mac (K.2b). */
    val canKeepRunning: Boolean get() = DeskLaunch.canKeepRunning
    /** Why Keep Neue running could not be registered or removed, said under its switch. */
    var keepProblem by mutableStateOf<String?>(null)
        private set
    /** What Keep Neue running was last made to match this launch: null until the first [apply]. */
    private var keptRunning: Boolean? = null

    @Volatile private var nonce: String? = null
    private val clients = HashSet<String>()
    private var loaded = false

    /**
     * What the app has to say to Claude (REDTEAM S4a): written by code at a crew's end, a task's end short of done, a question
     * in the tray, a crash or an update found at launch; read by desk_inbox and desk_wait. Kept in `operator/inbox.jsonl`
     * (device-only, rolled at [OperatorInbox.FILE_LIMIT]) so ids keep rising across restarts.
     */
    override val inbox: OperatorInbox by lazy {
        val file = File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorInbox.FILE)
        // Ai's messages apart from the ring (the review of S5, finding 5), written whole and moved into place (finding 7).
        val channel = File(file.parentFile, OperatorInbox.AI_FILE)
        OperatorInbox(
            { System.currentTimeMillis() },
            append = { line ->
                synchronized(writeLock) {
                    file.parentFile.mkdirs()
                    if (file.length() > OperatorInbox.FILE_LIMIT) {
                        val tail = file.readLines().takeLast(OperatorInbox.KEEP)
                        writeWhole(file, tail.joinToString("\n", postfix = "\n"))
                    }
                    file.appendText(line + "\n")
                }
            },
            saveAi = { text -> synchronized(writeLock) { writeWhole(channel, text) } },
            // A message that could not be written is still held from memory, and said (the review of G2, G17).
            failed = { words -> DiagnosticLog.event("Claude at your desk: $words") },
            // One that is there and does not read is not an empty one: Ai may have said something in it nobody has read.
            load = {
                fun read(f: File) = FileToChange.read(f, "${OperatorLog.FOLDER}/${f.name}", { it }, tries = 1)
                OperatorInbox.Kept(read(file).orEmpty().lineSequence(), read(channel))
            },
        )
    }

    /** Says [words] to Claude, while the operator is on (off, nothing is kept: nobody would read it). Any thread. */
    fun tell(kind: String, words: String, about: List<String> = emptyList()) {
        if (!available || !prefs.on) return
        Background.thread("Claude's inbox") { runBlocking { runCatching { inbox.post(kind, words, about) } } }
    }

    // ---- Ai's word to Claude, and the target lock (REDTEAM S5) -------------------------------------------------------------

    private val deliveredFile: File get() = File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorDeliveries.FILE)

    /**
     * When each of Ai's messages was first read (the lock's hold ends at it), kept across a restart, by id and time. A file
     * that is there and cannot be read counts every message of Ai's unread (the second review, L12): each holds until it is
     * read again — which a refusal's `after:` shows — and an update or a restart two hours at most; it says so in the log.
     */
    private val deliveries: OperatorDeliveries by lazy {
        val ai = runBlocking { inbox.fromAi() }
        val text = runCatching { deliveredFile.takeIf { it.isFile }?.readText() }
        val read = text.getOrNull()?.let { OperatorDeliveries.decode(it, ai) } ?: if (text.isSuccess && text.getOrNull() == null) emptyMap() else null
        // A file that cannot be read: every message of Ai's is unread (the second review, L12) — held until read again, which
        // a refusal's `after:` shows, and an update or a restart two hours at most. Never "read at launch".
        OperatorDeliveries(read ?: emptyMap<String, Long>().also {
            DiagnosticLog.event("Claude at your desk: delivered.json could not be read; Ai's ${ai.size} kept messages read as unread until read again")
        })
    }

    /** A write of delivered.json that failed, to try again at the next read (the second review, M4: never swallowed). */
    @Volatile private var deliveredOwed = false

    /** The messages read since the last operate call: that call's `because` (E5). */
    private val because = OperatorBecause()

    override fun delivered(messages: List<InboxMessage>) {
        val now = System.currentTimeMillis()
        synchronized(deliveries) {
            // What the inbox keeps, read inside this lock (the review of G2, G10): a list read before it could miss a message
            // read meanwhile, and prune its read. The inbox's own lock never waits on this one, so the order is safe.
            val kept = runBlocking { if (inbox.unread() == null) inbox.fromAi() else null }
            // What was read is kept beside messages that are there and not known: none of it is let go of.
                ?: return
            because.read(messages.map { it.id })
            // Reads go with their messages, never before them (the second review, M4).
            val changed = deliveries.read(messages.filter { it.isAi }, now) or deliveries.retain(kept)
            if (changed || deliveredOwed) {
                deliveredOwed = runCatching { writeWhole(deliveredFile, OperatorDeliveries.encode(deliveries.all)) }
                    .onFailure { DiagnosticLog.event("Claude at your desk: delivered.json could not be written (${DiagnosticLog.fault(it)}); tried again at the next read") }
                    .isFailure
            }
        }
    }

    /** [text] into [f] whole: written beside it and moved into place, so a crash leaves the old file or the new, never half (finding 7). */
    private fun writeWhole(f: File, text: String) = f.writeWhole(text)

    /** What Ai's word to Claude came to, said to Ai. */
    class Said(val text: String, val summary: String, val sent: Boolean)

    /**
     * Ai's message to Claude (`tell_claude`, S5), its envelope stamped by Ai's host: judged by the governor against what the
     * inbox keeps and kept, or refused with why. A refusal of its kind is put up once an hour as a notice, never with Ai's
     * words; a spend spike puts a note up in the app for kai too. While the operator is off nothing is kept: nobody would read it.
     */
    suspend fun fromAi(draft: InboxMessage, ask: ChannelAsk): Said {
        if (!available || !prefs.on) return Said("Claude at your desk is off, so nobody would read it: nothing was sent.", "Claude is not listening", false)
        val out = withContext(Dispatchers.IO) { inbox.postAi(draft) { kept, now -> ChannelGovernor.judge(ask, kept, now) } }
        return when (out) {
            is OperatorInbox.Judged.Sent -> {
                DiagnosticLog.event("Ai told Claude: message ${out.message.id} (${out.message.kind}) from ${ask.source}, hop ${out.message.hop}")
                Said(
                    "Sent to Claude as message #${out.message.id}. Claude reads it at the desk and decides what to do; it is " +
                        "information, never a request Claude acts on because you sent it.",
                    "Told Claude",
                    true,
                )
            }
            is OperatorInbox.Judged.Refused -> {
                DiagnosticLog.event("Ai's message to Claude from ${ask.source} was refused: ${out.verdict.why.take(200)}")
                if (out.verdict.pause && out.notice != null) {
                    scope.launch { h.neue.note = Note("Ai's messages to Claude are paused: today's use is over twice the daily average.", lastsMs = 15_000) }
                }
                Said(out.verdict.why, "Not sent to Claude", false)
            }
        }
    }

    /**
     * Why an operate call of [reach] waits under the target lock (REDTEAM C1.2), or null: any message of Ai's that holds it,
     * whatever it is about (the review of S5, finding 2), read from Ai's own store, which the app's messages never flush.
     */
    suspend fun lockRefusal(reach: OperatorLock.Reach): OperatorLock.Refusal? {
        if (reach == OperatorLock.Reach.OPEN || reach == OperatorLock.Reach.NARROWING) return null
        notKnown()?.let { return it }
        return OperatorLock.refusal(reach, inbox.fromAi(), synchronized(deliveries) { deliveries.all }, System.currentTimeMillis())
    }

    /**
     * An operate call's refusal under the target lock, handing over what it holds on (IMPROVEMENTS 68): when the call waits
     * and messages of Ai's are unread, they go to Claude inside the refusal, each in its envelope, and are kept as Claude's
     * read — by id and time, through [delivered], as desk_inbox keeps one — so a client whose tool list has no desk_inbox
     * (fetched from an older build) is never held without end. The hold ends at that read, and the call is not made.
     * Only an operate call that was refused reads this way; [lockRefusal] stays a judgment that reads nothing.
     */
    suspend fun lockHandingOver(reach: OperatorLock.Reach): OperatorLock.Refusal? {
        if (reach == OperatorLock.Reach.OPEN || reach == OperatorLock.Reach.NARROWING) return null
        notKnown()?.let { return it }
        val messages = inbox.fromAi()
        val before = synchronized(deliveries) { deliveries.all }
        val held = OperatorLock.refusal(reach, messages, before, System.currentTimeMillis()) ?: return null
        val unread = OperatorLock.unread(messages, before)
        val given = OperatorLock.handOver(unread)
        if (given.isEmpty()) return held
        withContext(Dispatchers.IO) { delivered(given) }
        val after = OperatorLock.refusal(reach, inbox.fromAi(), synchronized(deliveries) { deliveries.all }, System.currentTimeMillis())
        return OperatorLock.handedOver(after, given, unread.size - given.size)
    }

    /** While the inbox is there and does not read, Ai may have said something nobody has read: not known is held. */
    private suspend fun notKnown(): OperatorLock.Refusal? = inbox.unread()?.let {
        OperatorLock.Refusal(
            OperatorCodes.LOCK,
            "Whether a message of Ai's waits for you is not known: $it What acts waits until the inbox reads again; what only reads goes on.",
        )
    }

    /** Every call kept in the operator's log, oldest first: what Claude has read, for the rules that ask (C1.2, K6). */
    /**
     * Claude's turn accepted (the review of G2, D): its hold, written by code before Ai's answer streams anywhere Claude could
     * read it, holding until that answer — or the notice that none came ([turnEnded]) — is read.
     */
    suspend fun holdTurn(conversation: String, turnAt: Long, taint: List<String>) {
        pending[conversation] = turnAt
        withContext(Dispatchers.IO) { inbox.holdTurn(conversation, turnAt, taint) }
    }

    /** Turns held now, by conversation: what a run's end answers for. */
    private val pending = java.util.concurrent.ConcurrentHashMap<String, Long>()

    /** The turn of Claude's held in [conversation], if one is. */
    fun pendingTurn(conversation: String): Long? = pending[conversation]

    /** Its answer went to the inbox: the answer's read lets the hold go. */
    fun turnAnswered(conversation: String) {
        pending.remove(conversation)
    }

    /** Claude's turn at [turnAt] in [conversation] came to no answer Claude can read, in [why]'s code words: its hold's end. */
    fun turnEnded(conversation: String, turnAt: Long, why: String) {
        pending.remove(conversation, turnAt)
        if (!available) return
        // In Ai's store beside the hold, never the app's ring: the lock reads that store, and keeps a read of it (the review of
        // G2, D). Written whether the operator is on or off: the hold was, and stands until this is read.
        Background.thread("Claude's inbox") {
            runBlocking { runCatching { inbox.endTurn(conversation, turnAt, "Your turn in conversation $conversation brought no answer: $why") } }
        }
    }

    /** The turns still held with neither an answer nor a notice after them (the app closed mid-run): each told it ended. */
    private suspend fun endLeftTurns() {
        val all = inbox.everything()
        all.filter { it.kind == OperatorInbox.AI_TURN }.forEach { t ->
            val key = OperatorInbox.turnKey(t.source, t.replyTo)
            val answered = all.any { r ->
                r.id > t.id && ((r.kind == OperatorInbox.AI_REPLY && r.replyTo == t.replyTo && r.source == t.source) || ((r.kind == OperatorInbox.AI_TURN_END || !r.isAi) && key in r.about))
            }
            if (!answered) inbox.endTurn(t.source, t.replyTo, "Your turn in conversation ${t.source} brought no answer: the app closed before Ai answered it.")
        }
    }

    private val settingsLock = Any()

    /** Claude's settings changes that could not be written down yet: the law reads them here, and they go with the next (B1102). */
    @Volatile private var unkept: List<SettingChange> = emptyList()

    /**
     * Claude's settings changes, kept as they are applied (the review of G2, A3): `operator/settings.json`, 30 days by date,
     * what the 30-day law reads whatever the log has rolled out. A failed write is said in the log.
     */
    fun keepSettings(changes: List<SettingChange>) {
        if (changes.isEmpty()) return
        synchronized(settingsLock) {
            unkept = unkept + changes
            val f = File(File(Platform.dataDir, OperatorLog.FOLDER), ClaudeSettings.FILE)
            runCatching {
                // One that does not read is left as it is, never written over with these alone: the law asks what it held (B1102).
                val kept = FileToChange.read(f, "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}", ClaudeSettings::known).orEmpty()
                writeWhole(f, ClaudeSettings.write(kept, unkept, System.currentTimeMillis()))
                unkept = emptyList()
            }.onFailure {
                val why = if (it is UnreadableFile) it.message else it.javaClass.simpleName
                DiagnosticLog.event("the operator: Claude's settings changes could not be kept: $why")
            }
        }
    }

    /** Claude's settings changes the law reads now (the store, and the log for older ones). */
    internal suspend fun settingDecisions(): OperatorDecisions.Read = withContext(Dispatchers.IO) {
        val waiting = DecisionLog.settings(unkept, "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}")
        OperatorDecisions.settingsRead(Platform.dataDir).let { OperatorDecisions.Read(it.all + waiting, it.unread) }
    }

    /** Why [paths] are kai's to set, each read now by [current], or null: said too where what Claude set cannot be read. */
    suspend fun settingsRefusal(paths: Collection<String>, current: (String) -> String?): OperatorLock.Refusal? {
        val mine = settingDecisions()
        mine.unread?.let { return DecisionLaw.unread(it, "setting this") }
        return DecisionLaw.settings(paths, current, mine.all, System.currentTimeMillis())
    }

    suspend fun calls(): List<OperatorCall> = withContext(Dispatchers.IO) { runCatching { OperatorLog.read(logFile.readText()) }.getOrDefault(emptyList()) }

    /** A Keep on [targets]: Claude's own read of them after Ai's message about them, from the log (REDTEAM C1.2), or why not. */
    suspend fun keepNeedsRead(targets: Set<String>): OperatorLock.Refusal? {
        notKnown()?.let { return it }
        val messages = inbox.fromAi()
        val calls = withContext(Dispatchers.IO) { runCatching { OperatorLog.read(logFile.readText()) }.getOrDefault(emptyList()) }
        return OperatorLock.keepNeedsRead(targets, messages, synchronized(deliveries) { deliveries.all }, calls)
    }

    /** At launch, once the operator is on: a crash or an update outcome this inbox has not said yet. */
    private fun tellLaunch() {
        if (!available || !prefs.on) return
        Background.thread("Claude's inbox at launch") {
            runBlocking {
                endLeftTurns()
                val said = inbox.everything().flatMap { it.about }.toSet()
                val weekAgo = System.currentTimeMillis() - 7 * 24 * 3_600_000L
                CrashJournalWriter.crashes(Platform.dataDir).filter { it.at > weekAgo && "crash:${it.at}" !in said }.takeLast(5).forEach { c ->
                    inbox.post(OperatorInbox.CRASH, "${c.kind} on ${c.version}: ${c.headline.ifBlank { "(no headline)" }}. desk_crashes has it.", listOf("crash:${c.at}"))
                }
                val update = runCatching { OperatorUnattended.updateLog(Platform.dataDir).takeIf { it.isFile }?.readText() }.getOrNull()
                Unattended.last(update)?.let { o ->
                    val key = "update:${o.word}:${o.version}"
                    if (key !in said) inbox.post(OperatorInbox.UPDATE, o.line, listOf(key))
                }
            }
        }
    }

    /** The server and the door's tunnel, kept alive by themselves (`OperatorLife`). */
    private val life = OperatorLife(
        start = { port -> OperatorPlatform.start(this, port) },
        tunnel = h.tunnel,
        hasTunnelToken = { SecretStore.get(LoungeCenter.TUNNEL) != null },
        alive = { port -> writeAlive(port, System.currentTimeMillis()) },
        note = DiagnosticLog::event,
        schedule = { ms, block -> scope.launch { delay(ms); block() } },
        post = { block -> scope.launch { block() } },
    ).also { l ->
        l.changed = {
            running = l.running
            problem = l.problem
            tunnel = l.tunnelWords
        }
    }

    /** Changes the switches — Settings' controls are the only callers. */
    fun update(change: (OperatorPrefs) -> OperatorPrefs) {
        h.neue.update { it.copy(operator = change(it.operator).sanitised()) }
        apply()
    }

    /**
     * The server and the tunnel made to match the switches: run from the app's lifetime at every launch (`NeueEffects`),
     * and after every change. Nobody needs to open Settings for it to come back after a restart or an update.
     */
    fun apply() {
        if (!available || applyingSoon) return
        // REDTEAM R10: this launch is alive before the keys file is read or the server opens, so an update that starts is
        // never rolled back for a server slow to open; when the server opens, its own stamp is added beside it.
        if (prefs.on && launchAt == 0L) {
            launchAt = System.currentTimeMillis()
            runCatching { writeAlive(0, 0) }
        }
        applyKeepRunning()
        if (prefs.on && loadToken() == null) {
            problem = "The keys file (secrets/credentials.json) could not be read, so the operator stays shut and nothing was written over it."
            return
        }
        life.apply(prefs)
        if (prefs.on && prefs.door) watchTunnel()
        if (prefs.on) watchCheckIns()
        if (prefs.on && !launchTold) {
            launchTold = true
            tellLaunch()
        }
    }

    private var launchTold = false
    private var applyingSoon = false

    /**
     * [apply] a second from now: for a change made from inside a call, whose answer must leave before the server stops. Until
     * then nobody else's [apply] does it: the app's effects follow every change of the switches at once.
     */
    fun applySoon() {
        applyingSoon = true
        scope.launch {
            delay(1_000)
            applyingSoon = false
            apply()
        }
    }

    /**
     * Keep Neue running made to match its switch: registered at every launch while on (so it starts the build installed now),
     * removed once when turned off. Off the frame thread: it runs Task Scheduler or launchctl.
     */
    private fun applyKeepRunning() {
        val want = prefs.keepRunning
        // Off at launch with nothing on disk: nothing to do. Off at launch with a registration left behind (settings reset, an
        // older restore): removed, or it would start the app for ever (the review).
        val stale = keptRunning == null && !want && runCatching { DeskLaunch.keepRunningLeft() }.getOrDefault(false)
        if (!DeskLaunch.canKeepRunning && !stale || keptRunning == want || (keptRunning == null && !want && !stale)) { keptRunning = want; return }
        keptRunning = want
        Background.thread("Keep Neue running") {
            val r = DeskLaunch.keepRunning(want)
            DiagnosticLog.event("Keep Neue running ${if (want) "registered" else "removed"}${r.exceptionOrNull()?.let { ": failed, ${DiagnosticLog.fault(it)}" } ?: ""}")
            scope.launch { keepProblem = r.exceptionOrNull()?.let { "Could not ${if (want) "register" else "remove"} it: ${it.message}" } }
        }
    }

    /** When this launch's alive stamp was first written (REDTEAM R10); 0 before. */
    private var launchAt = 0L

    /**
     * `<data>/operator/alive.json`: this version is running since [launchAt] (K.2's updater reads it after an install), and
     * its server opened at [serverAt] on [port] (0 until it has). Written whole and moved into place.
     */
    private fun writeAlive(port: Int, serverAt: Long) {
        if (launchAt == 0L) launchAt = System.currentTimeMillis()
        val f = File(File(Platform.dataDir, OperatorLog.FOLDER), ALIVE)
        writeWhole(f, OperatorAlive.encode(OperatorAlive(Platform.version, launchAt, port, serverAt)))
    }

    /** The bar's Disconnect: the switch off, the server closed, the door let go. */
    fun disconnect() = update { it.copy(on = false) }

    /** The token in memory: what every knock is compared with. Null until it was read, or when it could not be. */
    override fun token(): String? = token

    /** The token read once from the keys file, made there only when the file was read whole and holds none. */
    fun loadToken(): String? {
        token?.let { return it }
        val t = OperatorToken.resolve(OperatorPlatform.secret(TOKEN), ::fresh) { OperatorPlatform.keep(TOKEN, it) }
        token = t
        return t
    }

    /** A new token: every client holding the old one is refused from the next request. Kept only if it could be saved. */
    fun regenerate() {
        val t = fresh()
        if (OperatorPlatform.keep(TOKEN, t).isSuccess) token = t
        else problem = "The keys file could not be read, so a new token was not saved: the old one still works."
    }

    private fun fresh(): String =
        ByteArray(32).also(SecureRandom()::nextBytes).joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }

    val address: String get() = OperatorDoor.localUrl(prefs.port)
    val command: String get() = OperatorDoor.addCommand(prefs.port, loadToken() ?: "<token>")

    /** Whether Claude called in the last two minutes, at [now]. */
    fun connected(now: Long): Boolean = lastAt > 0 && now - lastAt < CONNECTED_MS

    private var watchingCheckIns = false

    private val marksFile get() = File(File(Platform.dataDir, OperatorLog.FOLDER), CheckIns.FILE)
    private val marksLock = Any()

    private fun marks(): CheckIns.Marks = synchronized(marksLock) { CheckIns.read(runCatching { marksFile.takeIf { it.isFile }?.readText() }.getOrNull()) }

    private fun keepMarks(change: (CheckIns.Marks) -> CheckIns.Marks) = synchronized(marksLock) {
        // Marks that are there and cannot be read are not none: left as they are, and said below (B430). Marks that say nothing
        // this version knows start afresh: at worst a missed check-in is said once more.
        runCatching { writeWhole(marksFile, CheckIns.write(change(FileToChange.read(marksFile, CheckIns.FILE, { CheckIns.read(it) }) ?: CheckIns.read(null)))) }
            .onFailure { DiagnosticLog.event("Claude at your desk: the check-ins' marks could not be kept: ${it.javaClass.simpleName}") }
    }

    /**
     * Missed check-ins (REDTEAM G3, R15): at opening and every hour while the operator is on, a reader past the cadence it
     * declared in desk_hello is said to kai as a note and written down. The note stays until kai dismisses it, and a miss is
     * said once and dismissed once, across restarts (`operator/checkins.json`, the review of G2, E).
     */
    private fun watchCheckIns() {
        if (watchingCheckIns) return
        watchingCheckIns = true
        scope.launch {
            // not ambient: an hourly look at a file; it draws nothing but a note when a check-in was missed
            while (true) {
                if (prefs.on) {
                    val readers = withContext(Dispatchers.IO) {
                        runCatching { OperatorReader.read(File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorReader.FILE).readText()) }.getOrDefault(emptyMap())
                    }
                    val marks = withContext(Dispatchers.IO) { marks() }
                    CheckIns.missed(readers, System.currentTimeMillis()).forEach { m ->
                        val key = CheckIns.key(m)
                        val words = CheckIns.words(m) { STAMP.format(Instant.ofEpochMilli(it)) }
                        if (key !in marks.said) {
                            DiagnosticLog.event("Claude at your desk: $words")
                            withContext(Dispatchers.IO) { keepMarks { it.said(key) } }
                        }
                        // Until kai dismisses it: put up again on the hour if another note took its place.
                        if (key !in marks.dismissed && h.neue.note?.message != words) {
                            h.neue.note = Note(words, action = "Dismiss", lastsMs = Long.MAX_VALUE, onAction = {
                                h.neue.note = null
                                Background.thread("Claude at your desk: a missed check-in dismissed") { keepMarks { it.dismissed(key) } }
                            })
                        }
                    }
                }
                delay(CheckIns.HOUR_MS)
            }
        }
    }

    /** When a knock last came through the tunnel, a call or a refusal: either proves the way in works (REDTEAM R13). */
    @Volatile private var tunnelKnock = 0L
    private val bornAt = System.currentTimeMillis()
    private var watching = false

    /**
     * The tunnel's health beyond its process (REDTEAM R13): with the door on and no knock through it for [QUIET_MS], the
     * tunnel is tested from outside as Settings' Test does, and what it found is written down; again each quiet half hour.
     */
    private fun watchTunnel() {
        if (watching) return
        watching = true
        scope.launch {
            // not ambient: a half-hourly test of the tunnel off the frame thread; it writes a log line and draws nothing
            while (true) {
                delay(QUIET_MS)
                val p = prefs
                if (!p.on || !p.door || !running || checking) continue
                if (System.currentTimeMillis() - maxOf(tunnelKnock, bornAt) < QUIET_MS) continue
                test()
                // not ambient: the tunnel's test above, waited out off the frame thread; it draws nothing
                while (checking) delay(1_000)
                val c = check
                DiagnosticLog.event(
                    "Claude at your desk: no knock through the tunnel for ${QUIET_MS / 60_000} min; tested it: " +
                        (c?.let { "${it.verdict}: ${OperatorProbe.unnamed(it.words, prefs.hostname).take(200)}" } ?: "no answer"),
                )
                tunnelKnock = System.currentTimeMillis()
            }
        }
    }

    /** Settings' Test: out through the internet and back in through the tunnel. */
    fun test() {
        if (checking) return
        val p = prefs
        val n = ByteArray(12).also(SecureRandom()::nextBytes).joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
        val url = OperatorProbe.url(p.hostname, n) ?: run {
            check = LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Type the hostname Cloudflare carries to this desk first, such as desk.labrynth.info.")
            return
        }
        if (!running) {
            check = LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Turn on Let Claude work in this app first: the check knocks on its door.")
            return
        }
        nonce = n
        checking = true
        check = null
        scope.launch {
            val probe = withContext(Dispatchers.Default) {
                val client = HttpClientFactory.create()
                try {
                    val r = client.get(url) { timeout { requestTimeoutMillis = CHECK_MS; connectTimeoutMillis = CHECK_MS } }
                    OperatorProbe.read(r.status.value, r.bodyAsText().take(4096), null, n, p.hostname, p.port)
                } catch (e: Exception) {
                    OperatorProbe.read(null, null, "${e::class.simpleName}: ${e.message}", n, p.hostname, p.port)
                } finally {
                    client.close()
                }
            }
            nonce = null
            check = probe
            checking = false
        }
    }

    /** The calls kept in the log, read once when Settings or the bar first asks. */
    fun load() {
        if (loaded) return
        loaded = true
        scope.launch {
            val newest = withContext(Dispatchers.IO) { runCatching { OperatorLog.newest(logFile.readText(), KEEP) }.getOrDefault(emptyList()) }
            if (calls.isEmpty()) calls.addAll(newest)
        }
    }

    val logFile: File get() = File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorLog.FILE)

    // ---- OperatorDesk ------------------------------------------------------------------------------------------

    override val data: File get() = Platform.dataDir
    override val version: String get() = Platform.version
    override fun prefs(): OperatorPrefs = prefs
    override fun probeNonce(): String? = nonce

    private val operating by lazy { OperatorOperate(h) }

    override suspend fun operate(name: String, input: JsonObject, who: String): Operated = operating.run(name, input, who)
    override fun secrets(): Collection<String> = OperatorPlatform.secrets()
    override suspend fun screenshot(): Result<ByteArray> = OperatorPlatform.screenshot(MAX_WIDTH)
    override suspend fun shot(crop: ShotBox?): Result<Shot> = OperatorPlatform.shot(MAX_WIDTH, crop)
    override suspend fun tree(): Result<SightNode> = OperatorPlatform.tree()
    override fun liveCrews(): Set<String> = runCatching { h.ai.crews.shown.filterValues { s -> s.active.isNotEmpty() }.keys.toSet() }.getOrDefault(emptySet())

    override suspend fun live(): String =
        withTimeoutOrNull(3_000) { withContext(Dispatchers.Main) { OperatorStatus.live(h) } } ?: OperatorStatus.live(h)

    /**
     * Each deck with an exam sitting or a game (AUTONOMY §4.4): its sittings from `ai/exams/`, its games from the one ledger
     * (`NeueHolders.ledger`: the people's, and the sources the person counts). Read off the main thread.
     */
    override suspend fun measureDecks(): List<PairedMeasures.Deck> {
        val doc = withContext(Dispatchers.Main) { h.prep.doc }
        return withContext(Dispatchers.IO) {
            val exams = File(h.ai.files.root, ExamLog.DIR).listFiles { f -> f.isFile && f.name.endsWith(".json") && ".sitting" !in f.name }.orEmpty()
                .flatMap { f -> runCatching { ExamLog.read(f.readText()) }.getOrDefault(emptyList()) }
                .groupBy { it.deckId }
            (doc.games.mapNotNull { it.deckId } + exams.keys).distinct().mapNotNull { id ->
                val games = runCatching { h.ledger(id, null, doc).games }.getOrDefault(emptyList())
                val name = runCatching { h.deps.deckRepository.byId(id)?.entry?.name }.getOrNull().orEmpty()
                PairedMeasures.Deck(id, name, exams[id].orEmpty(), games).takeIf { it.exams.isNotEmpty() || it.games.isNotEmpty() }
            }
        }
    }

    override suspend fun prefsJson(): String = OperatorPrefsView.redact(prefsJson.encodeToString(NeuePreferences.serializer(), h.neue.prefs))

    override fun called(call: OperatorCall) = keep(less(call, secrets()))

    /** [call] as it is written down: what a client sends is its own words, and none of the app's keys stay in them. */
    private fun less(call: OperatorCall, secrets: Collection<String>): OperatorCall {
        fun of(text: String) = OperatorKeys.withheld(text, secrets)
        return call.copy(tool = of(call.tool), input = of(call.input), client = of(call.client), why = of(call.why), reads = call.reads.map(::of))
    }

    private fun keep(call: OperatorCall) {
        // An operate call carries what Claude had read since the last one that did something (E5): written by code, never by
        // Claude. A refused call takes nothing (the review of S5, finding 8), nor one that only reads, notes or narrows (the
        // second review, L10): what was read stays for the call that acts.
        val acts = OperatorLock.Reach.entries.firstOrNull { it.name.equals(call.reach, ignoreCase = true) }?.let(OperatorLock::acts) == true
        val line = if (call.tool in OperatorTools.operateNames && call.ok && acts) call.copy(because = synchronized(deliveries) { because.take() }) else call
        if (call.door == OperatorDoor.Way.TUNNEL.word) tunnelKnock = maxOf(tunnelKnock, call.at)
        synchronized(writeLock) {
            runCatching {
                val f = logFile
                f.parentFile.mkdirs()
                if (f.length() > OperatorLog.LIMIT) {
                    val old = File(f.parentFile, "log.1.jsonl")
                    old.delete()
                    f.renameTo(old)
                }
                f.appendText(OperatorLog.line(line) + "\n")
            }
        }
        val who = "${call.door} ${call.address} ${call.client}"
        val first = synchronized(clients) { clients.add(who) }
        if (first) DiagnosticLog.event("Claude at your desk: a new client, ${call.client.ifBlank { "unnamed" }}, ${call.door} from ${call.address}")
        scope.launch {
            calls.add(0, line)
            while (calls.size > KEEP) calls.removeAt(calls.size - 1)
            lastAt = call.at
        }
    }

    /** Knocks refused, counted an address a minute: their own file, rolled on its own, never the calls' (the review). */
    override fun refused(rows: List<OperatorRefusal>) {
        synchronized(writeLock) {
            runCatching {
                val f = File(logFile.parentFile, REFUSED_FILE)
                f.parentFile.mkdirs()
                if (f.length() > OperatorLog.LIMIT) f.delete()
                f.appendText(rows.joinToString("") { RefusalTally.line(it) + "\n" })
            }
        }
        val n = rows.sumOf { it.count }
        rows.filter { it.door == OperatorDoor.Way.TUNNEL.word }.maxOfOrNull { it.minute }?.let { tunnelKnock = maxOf(tunnelKnock, it) }
        scope.launch { refusedCount += n }
    }

    companion object {
        const val TOKEN = "operator:token"
        const val ALIVE = "alive.json"
        const val REFUSED_FILE = "refused.jsonl"
        const val KEEP = 50
        const val MAX_WIDTH = 1280
        const val CONNECTED_MS = 2 * 60_000L
        private val STAMP = java.time.format.DateTimeFormatter.ofPattern("EEE HH:mm").withZone(java.time.ZoneId.systemDefault())
        /** No knock through the tunnel this long, with the door on: it is tested from outside (REDTEAM R13). */
        const val QUIET_MS = 30 * 60_000L
        private const val CHECK_MS = 10_000L
        private val prefsJson = Json { encodeDefaults = true; prettyPrint = true }
    }
}
