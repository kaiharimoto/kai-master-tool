package com.kaiharimoto.neue.prep

import com.kaiharimoto.mastertool.core.data.KeepTrying
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.prep.Drill
import com.kaiharimoto.mastertool.core.prep.DrillStat
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.PrepProfile
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.neue.platform.DiagnosticLog
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Tournament prep for the app's lifetime (1.0.50, `NEUE.md` §4l): the one [PrepDoc] —
 * events, the test games log, the drills, the decklist's details — read once and
 * written whole on every change, one write at a time, the last kept. The Prep page and
 * Ai's prep tools read and change it here, so a game Ai logs is on the page at once.
 */
class Prep(private val deps: AppDependencies, private val scope: CoroutineScope) {
    var doc by mutableStateOf(PrepDoc.EMPTY)
        private set

    var loaded by mutableStateOf(false)
        private set

    private val lock = Mutex()

    /** The page's tab, kept for the app's lifetime (and set by the studio's `--prep-tab`). */
    var tab by mutableStateOf(PrepTab.PLAN)

    /** Whether the stored document is being read, and what was changed meanwhile: put with it, never in its place (B502). */
    private var reading = false
    private var early: PrepDoc? = null
    private val first = CompletableDeferred<Unit>()

    /** Whether [early] is a backup's, or was made on one: it stands in the stored document's place, as anywhere else. */
    private var putBack = false

    /** The stored document read, once: what is here from then on is the newer, and may still wait to be written (B1056). */
    fun load() {
        if (loaded || reading) return
        reading = true
        scope.launch {
            val stored = KeepTrying.read("events and games") { deps.preferencesRepository.loadPrep() }
            val (made, whole) = early to putBack
            early = null
            putBack = false
            reading = false
            doc = stored
            loaded = true
            if (made != null) commit(if (whole) made else PrepCodec.over(stored, made))
            first.complete(Unit)
        }
    }

    /** The stored document read, and waited for: for whoever counts what is in it. */
    suspend fun read() {
        load()
        first.await()
    }

    private var saveJob: Job? = null

    /** A change typed but not yet written: the last of a burst of keystrokes. */
    @Volatile private var pending: PrepDoc? = null
    private val flushScope = Background.scope("Prep")

    /**
     * [next] is the document now, written at once — or, while the person is [typing] in one of the
     * page's fields, a moment after the last keystroke (1.0.92): a name typed is one write, not one
     * whole-document encode and upsert a letter. Ai's tools and every click still write at once.
     */
    fun commit(next: PrepDoc, typing: Boolean = false) {
        doc = next
        if (reading) {
            early = next
            return
        }
        pending = next
        saveJob?.cancel()
        saveJob = scope.launch {
            if (typing) delay(TYPING_MS)
            KeepTrying.written("events and games") { if (pending === next) write(next) }
        }
    }

    /** [restored], a backup's, in place of what is here and of what is still being read. */
    fun putBack(restored: PrepDoc) {
        putBack = reading
        commit(restored)
    }

    private suspend fun write(next: PrepDoc) = lock.withLock {
        deps.preferencesRepository.savePrep(next)
        if (pending === next) pending = null
    }

    /** What waits to be written, or was refused by the disk, written now; it throws where it is refused still. */
    suspend fun kept() {
        pending?.let { write(it) }
    }

    /** The last change written now: the window closing. That write, for whoever waits on it. */
    fun flush(): Job? {
        // The job that waits, or tries again, goes on: with this one written it finds nothing left to do.
        val last = pending
        if (last == null) {
            // Never written in place of what was kept and could not be read: the log alone says it was made.
            if (early != null) DiagnosticLog.event("events and games: not read yet as Neue closes or leaves the screen; what was changed meanwhile is kept only once they are")
            return null
        }
        return flushScope.launch { write(last) }
    }

    /** The last change written and waited for, before something reads the stored document (a backup). */
    suspend fun settle() {
        val last = pending ?: return
        write(last)
    }

    val active: PrepEvent? get() = doc.activeEvent ?: doc.events.firstOrNull()

    fun newId(prefix: String): String = "$prefix-${deps.now().toString(36)}-${(0..0xffff).random().toString(36)}"

    fun today(): String = deps.day()

    fun putEvent(event: PrepEvent, activate: Boolean = true, typing: Boolean = false) =
        commit(doc.put(event).let { if (activate) it.copy(active = event.id) else it }, typing)

    fun select(id: String) = commit(doc.copy(active = id))

    fun removeEvent(id: String) = commit(doc.removeEvent(id))

    /**
     * What a game logged is given before it is kept for good (Phase G, G.8: the opponent's list as it is now), set by the
     * holders; a game Undo took away meanwhile stays away.
     */
    var stamp: suspend (TestGame) -> TestGame = { it }

    fun log(game: TestGame) {
        commit(doc.record(game))
        scope.launch {
            val stamped = runCatching { stamp(game) }.getOrDefault(game)
            if (stamped != game && doc.games.any { it.id == game.id }) commit(doc.record(stamped))
        }
    }

    fun removeGame(id: String) = commit(doc.removeGame(id))

    fun profile(p: PrepProfile, typing: Boolean = false) = commit(doc.copy(profile = p), typing)

    fun check(event: PrepEvent, item: String, on: Boolean) =
        putEvent(event.copy(checked = if (on) (event.checked + item).distinct() else event.checked - item), activate = false)

    /** A drill answered: its Leitner box moves ([Drill.update]). */
    fun drilled(key: String, score: Drill.Score) {
        val stat = doc.drills[key] ?: DrillStat()
        commit(doc.copy(drills = doc.drills + (key to Drill.update(stat, score, deps.now()))))
    }

    /** A drill from a mistake answered (F.3): right climbs its box, wrong sends it back to the first. */
    fun answered(key: String, right: Boolean) {
        val stat = doc.drills[key] ?: DrillStat()
        commit(doc.copy(drills = doc.drills + (key to Drill.answered(stat, right, deps.now()))))
    }

    /** The Drills tab shows the drills from your mistakes rather than the siding plans (F.3). */
    var drillMistakes by mutableStateOf(false)

    private companion object {
        /** How long after the last keystroke a typed change is written, as the settings document waits. */
        const val TYPING_MS = 400L
    }
}
