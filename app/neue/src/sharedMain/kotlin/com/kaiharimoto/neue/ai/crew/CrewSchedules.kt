package com.kaiharimoto.neue.ai.crew

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.neue.platform.DiagnosticLog
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.util.UUID

/**
 * Standing schedules on this desk (Phase O, O.2c; `docs/phases/O.md` §8.4): kept in `<data>/ai/schedules.json`, synced so
 * every device lists them, run only by the desk that confirmed them — its own id in `<data>/ai/run/desk-id`, which never
 * syncs — only while the app is open, a run missed while it was closed once at the next open. Each run is a new
 * conversation with its crew; a run is skipped, said in the diagnostics log, while the schedule's last crew still works.
 */
class CrewSchedules(private val ai: AiState, private val crews: Crews) {
    private val scope = Background.scope("Ai's schedules", Dispatchers.Default)
    private val lock = Mutex()

    /** The schedules as last read, for Settings › Ai › Schedules. */
    var list by mutableStateOf<List<Schedule>>(emptyList())
        private set

    /** This desk's own id: made once, never synced — and made anew after Forget everything. */
    val desk: String
        get() = synchronized(this) {
            deskId ?: run {
                val f = ai.files.file(DESK_FILE)
                f.takeIf { it.isFile }?.readText()?.trim()?.takeIf { it.isNotEmpty() } ?: UUID.randomUUID().toString().also { id ->
                    f.parentFile.mkdirs()
                    f.writeText(id)
                }
            }.also { deskId = it }
        }

    private var deskId: String? = null

    /**
     * Forget everything (the review of W.2a): this desk's schedules out of the synced list, every other desk's kept — the
     * list merges a deletion as gone everywhere, so emptying the file would delete them on every device. Read and written
     * now, before the caller empties `ai/run/` and with it the desk's id; the next id is a new one.
     */
    fun forgetHere() {
        val here = desk
        synchronized(this) { deskId = null }
        val all = Schedules.read(ai.files.read(Schedules.PATH))
        val kept = Schedules.forget(all, here)
        if (kept != all) ai.files.write(Schedules.PATH, Schedules.write(kept))
        list = kept
        confirmed = emptyMap()
    }

    private var started = false

    /** Begins the desk's clock: once a minute while the app is open, what is due here runs. Desk only. */
    fun start() {
        if (started || !crews.here) return
        started = true
        scope.launch {
            // Before any new run takes the place of a schedule's last one.
            runCatching { owed() }.onFailure { DiagnosticLog.note("schedules", "a report that is owed could not be looked for: ${DiagnosticLog.fault(it)}") }
            // not ambient: off the frame thread: the schedules' minute tick, writing only when a schedule is due
            while (true) {
                runCatching { tick(System.currentTimeMillis()) }.onFailure { DiagnosticLog.note("schedules", "the minute's look failed: ${DiagnosticLog.fault(it)}") }
                delay(TICK_MS)
            }
        }
    }

    suspend fun read(): List<Schedule> = withContext(Dispatchers.IO) { Schedules.read(ai.files.read(Schedules.PATH)) }.also { got ->
        withContext(Dispatchers.Main) { list = got }
        readConfirmed()
    }

    /** The schedules as they are written back changed: refused when the file is there and cannot be read ([AiFiles.readToChange]). */
    private suspend fun toChange(): List<Schedule> = withContext(Dispatchers.IO) { ai.files.readToChange(Schedules.PATH, Schedules::readOrNull) }

    private suspend fun write(next: List<Schedule>) {
        withContext(Dispatchers.IO) { ai.files.write(Schedules.PATH, Schedules.write(next)) }
        withContext(Dispatchers.Main) { list = next }
    }

    /** What this desk said yes to (the review of 933f74b3): kept here, never synced — the desk's stamp is no proof of it. */
    var confirmed by mutableStateOf<Map<String, String>>(emptyMap())
        private set

    private suspend fun readConfirmed(): Map<String, String> =
        withContext(Dispatchers.IO) { Schedules.readConfirmed(ai.files.read(Schedules.CONFIRMED_PATH)) }.also { got -> withContext(Dispatchers.Main) { confirmed = got } }

    private suspend fun keepYes(s: Schedule) {
        val kept = withContext(Dispatchers.IO) { Schedules.readConfirmed(ai.files.readToChange(Schedules.CONFIRMED_PATH)) }
        val next = kept + (s.id to Schedules.print(s))
        withContext(Dispatchers.IO) { ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(next)) }
        withContext(Dispatchers.Main) { confirmed = next }
    }

    private suspend fun dropYes(id: String) {
        val kept = withContext(Dispatchers.IO) { Schedules.readConfirmed(ai.files.readToChange(Schedules.CONFIRMED_PATH)) }
        if (id !in kept) return
        withContext(Dispatchers.IO) { ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(kept - id)) }
        withContext(Dispatchers.Main) { confirmed = kept - id }
    }

    /** A schedule the person said yes to, on its card: this desk's, and its yes kept here. */
    suspend fun add(s: Schedule) = lock.withLock {
        write(toChange().filter { it.id != s.id } + s)
        keepYes(s)
    }

    /** Whether [s] runs here as it stands: made here, and what it is now is what this desk said yes to. */
    fun runsHere(s: Schedule): Boolean = Schedules.confirmedHere(s, desk, confirmed)

    /**
     * A schedule changed on another device (or one of this desk's never confirmed here): its whole card again, and only on
     * the person's yes does it run here. The card's words are the schedule as it stands now.
     */
    suspend fun confirmAgain(id: String): Boolean {
        val s = read().firstOrNull { it.id == id && it.desk == desk } ?: return false
        val yes = withContext(Dispatchers.Main) { ai.ask(Confirm("Run this on a schedule?", Schedules.card(s), action = "schedule_run")) }
        if (yes) lock.withLock { keepYes(s) }
        return yes
    }

    /**
     * A yes to [id] from a paired phone (O.3e), already checked as its owner's signed approval: kept here like the desk's
     * own, and said in the diagnostics log as the phone's.
     */
    suspend fun confirmFromRemote(id: String, print: String): String? = lock.withLock {
        val s = read().firstOrNull { it.id == id && it.desk == desk } ?: return@withLock "That schedule is not this desk's."
        // The yes is to the schedule the phone was shown (the review of 4759b373): one changed since is not confirmed by it.
        if (Schedules.print(s) != print) return@withLock "That schedule is not as your phone showed it: it changed since, or your phone and desk are on different versions (update both). Look at it again, then confirm."
        keepYes(s)
        DiagnosticLog.event("Schedule ${s.id} confirmed by the person, from a paired phone.")
        null
    }

    suspend fun pause(id: String, paused: Boolean) = lock.withLock { write(toChange().map { if (it.id == id) it.copy(paused = paused) else it }) }

    /**
     * The deck [deckId] was deleted (B1304): this desk's schedules on it alone are paused, or each would go on beginning a paid
     * run on a deck that is not there. Whether any was.
     */
    suspend fun losesDeck(deckId: String): Boolean = lock.withLock {
        fun its(s: Schedule) = !s.paused && s.desk == desk && s.profile.studies(deckId)
        try {
            if (read().none(::its)) return@withLock false
            write(toChange().map { if (its(it)) it.copy(paused = true) else it })
            true
        } catch (e: java.io.IOException) {
            DiagnosticLog.note("schedules", "a schedule of a deck that is gone could not be paused: ${DiagnosticLog.fault(e)}")
            false
        }
    }

    /**
     * Deleting is the person's: Settings' Delete is the only caller. Its yes goes first (B753), so that the same schedule
     * brought back by a sync asks again, and one that could not be deleted runs no more until it is confirmed.
     */
    suspend fun delete(id: String) = lock.withLock {
        val next = toChange().filter { it.id != id }
        dropYes(id)
        write(next)
    }

    /** The schedules that stand ahead of the clock, by how many ticks in a row (B418): counted here alone, never by the clock. */
    private var ahead = emptyMap<String, Int>()

    /** What is due here at [now] runs; what is due while its last crew still works is skipped, and said. */
    internal suspend fun tick(now: Long) = lock.withLock {
        // Ai turned off: nothing of it runs, schedules included (1.0.43's "every trace gone").
        if (!ai.prefs.enabled) return@withLock
        val was = read()
        ahead = Schedules.ahead(was, now, desk, ahead)
        val all = was.map { if (it.desk == desk && (ahead[it.id] ?: 0) >= Schedules.AHEAD_TICKS) Schedules.righted(it, now) else it }
        val due = Schedules.due(all, now, desk, readConfirmed()) { s -> s.lastConversation.isNotBlank() && crews.working(s.lastConversation) }
        due.skipped.forEach { DiagnosticLog.event("Schedule ${it.id} skipped: its last crew (${it.lastConversation}) still works.") }
        if (due.run.isEmpty()) {
            if (all != was) write(all)
            return@withLock
        }
        // Kept as run before any of them begins: one that could not be would begin again every minute, each a paid crew.
        val going = due.run.map { it to "sched-${it.id}-$now" }
        write(going.fold(all) { list, (s, conversation) -> list.map { if (it.id == s.id) Schedules.ran(it, now, conversation) else it } })
        for ((s, conversation) in going) {
            try {
                runOne(s, conversation, now)
            } catch (c: CancellationException) {
                throw c
            } catch (e: Exception) {
                DiagnosticLog.event("Schedule ${s.id} could not start: ${DiagnosticLog.fault(e)}")
            }
        }
    }

    /**
     * One run: a new conversation, its crew under the schedule's profile — clamped at each call by the person's settings as
     * they are now — and one agent with the brief; its report is kept in the conversation when it ends.
     */
    private suspend fun runOne(s: Schedule, conversation: String, now: Long) {
        val title = "Scheduled: " + s.brief.take(60)
        ai.files.saveSession(AiSession(conversation, title = title, createdAt = now, updatedAt = now, turns = listOf(ChatTurn.user(s.brief).copy(by = Schedules.BY))))
        crews.reviews.begunHere(conversation)
        crews.begin(conversation, s.profile)
        val spawned = crews.spawn(null, conversation, Roles.SCOUT, s.brief, null, mode = AiSession.MODE_CHAT, connection = ai.prefs.connection)
        spawned.task ?: run {
            DiagnosticLog.event("Schedule ${s.id} could not start: ${spawned.refused}")
            return
        }
        // No conversation answers above it: its run is over when its agent ends.
        crews.of(conversation).rootDone()
        scope.launch { report(conversation) }
    }

    /** [conversation]'s report, kept in it when its agent ends. One that never came in this run of the app is still owed. */
    private suspend fun report(conversation: String) {
        // One whose run is over, or that has no swarm at all, is not opened again: that would begin another.
        val left = withContext(Dispatchers.IO) { runCatching { crews.left(conversation) } }.getOrElse { why ->
            DiagnosticLog.note("schedules", "$conversation: its swarm's log could not be read, so its report waits: ${DiagnosticLog.fault(why)}")
            return
        }
        val words = (if (left == null || left.over) Schedules.report(left ?: CrewSnapshot()) else crews.of(conversation).until(WAIT_MS, Schedules::report)) ?: return
        withContext(Dispatchers.Main) {
            // The panel's own copy where it is open there: kept beside it, the next save of the panel's would write over it.
            val open = ai.session?.takeIf { it.id == conversation }
            val next = Schedules.reported(open ?: ai.stored(conversation) ?: return@withContext, words, System.currentTimeMillis())
            if (open != null) ai.commit(next) else ai.save(next)
        }
    }

    /**
     * The reports the app closed before (B476): a run whose conversation holds its brief alone is waited for again, once what the
     * app closed under is taken up, or told at once where its swarm's log has the end.
     */
    internal suspend fun owed() {
        val mine = read().filter { it.desk == desk && it.lastConversation.isNotBlank() }.map { it.lastConversation }
        val owed = withContext(Dispatchers.IO) { mine.filter { c -> ai.files.loadSession(c)?.let(Schedules::owed) == true } }
        owed.forEach { c ->
            scope.launch {
                crews.takenUp.await()
                report(c)
            }
        }
    }

    companion object {
        const val DESK_FILE = "run/desk-id"
        const val TICK_MS = 60_000L
        const val WAIT_MS = 24 * 60 * 60_000L
    }
}
