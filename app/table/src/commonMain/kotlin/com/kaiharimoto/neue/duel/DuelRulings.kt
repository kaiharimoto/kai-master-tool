package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.data.Changes
import com.kaiharimoto.mastertool.core.duel.HouseRuling
import com.kaiharimoto.mastertool.core.duel.HouseRulingBook
import com.kaiharimoto.mastertool.core.duel.HouseRulingCodec
import com.kaiharimoto.mastertool.core.files.FreeId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The house rulings agreed at the table (1.0.79), a part of [Duels], which forwards every member under its own name. */
class DuelRulings(private val d: Duels) {
    /** The rulings agreed at this table, kept in `<data>/duel/rulings.json` (synced, backed up). */
    var rulings by mutableStateOf(HouseRulingBook())
        private set
    private var rulingsRead = false

    fun loadRulings() {
        if (rulingsRead) return
        rulingsRead = true
        d.scope.launch {
            // Under the files' own lock, or a ruling just kept would be counted twice.
            val book = d.io.withLock { d.store.read(HouseRulingCodec.PATH) }?.let(HouseRulingCodec::read) ?: return@launch
            rulings = changes.known(book)
        }
    }

    /** Reads the rulings again: a sync or a restore brought new ones. */
    fun reloadRulings() {
        rulingsRead = false
        loadRulings()
    }

    fun keepRuling(code: Int?, card: String?, text: String): HouseRuling {
        val now = Duels.now()
        val r = HouseRuling(FreeId.at(now, { id -> rulings.rulings.any { it.id == id } }) { "r$it" }, text, code, card, now)
        change { it.add(r) }
        return r
    }

    fun forgetRuling(id: String): Boolean {
        if (rulings.rulings.none { it.id == id }) return false
        change { it.remove(id) }
        return true
    }

    /** The rulings as they were last known kept, with what was agreed since. */
    private val changes = Changes(HouseRulingBook())
    private var writing: Job? = null

    /** Once the last change is kept, or was not and is off the screen again with [Duels.problem] saying why. */
    suspend fun settled() {
        writing?.join()
    }

    /** Made on screen at once, and to what the file holds now: rulings that could not be read are never written over (B430). */
    private fun change(to: (HouseRulingBook) -> HouseRulingBook) {
        rulings = changes.make(to)
        writing = d.scope.launch {
            var why = HELD
            val kept = try {
                d.io.withLock { d.store.change(HouseRulingCodec.PATH, HouseRulingCodec::read, HouseRulingBook(), HouseRulingCodec::encode, to) }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                why = REFUSED
                null
            }
            rulings = if (kept == null) changes.dropped(listOf(to)) else changes.known(kept, listOf(to))
            if (kept == null) d.problem = why
        }
    }

    private companion object {
        const val HELD = "The house rulings are there but could not be read just now, so nothing was written and they are as they were. Try again in a moment."
        const val REFUSED = "The house rulings could not be written just now, so they are as they were. Try again in a moment."
    }
}
