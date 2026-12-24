package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.HouseRuling
import com.kaiharimoto.mastertool.core.duel.HouseRulingBook
import com.kaiharimoto.mastertool.core.duel.HouseRulingCodec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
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
            val text = d.store.read(HouseRulingCodec.PATH)
            if (text != null) rulings = HouseRulingCodec.decode(text)
        }
    }

    /** Reads the rulings again: a sync or a restore brought new ones. */
    fun reloadRulings() {
        rulingsRead = false
        loadRulings()
    }

    fun keepRuling(code: Int?, card: String?, text: String): HouseRuling {
        val r = HouseRuling("r${Duels.now()}", text, code, card, Duels.now())
        change { it.add(r) }
        return r
    }

    fun forgetRuling(id: String): Boolean {
        if (rulings.rulings.none { it.id == id }) return false
        change { it.remove(id) }
        return true
    }

    /** Changes on their way to the file: what is on screen is ahead of it while there are any. */
    private var pending = 0

    /** Made on screen at once, and to what the file holds now: rulings that could not be read are never written over (B430). */
    private fun change(to: (HouseRulingBook) -> HouseRulingBook) {
        val before = rulings
        rulings = to(before)
        pending++
        d.scope.launch {
            val kept = try {
                d.io.withLock { d.store.change(HouseRulingCodec.PATH, HouseRulingCodec::read, HouseRulingBook(), HouseRulingCodec::encode, to) }
            } finally {
                pending--
            }
            if (kept == null) {
                rulings = before
                d.problem = HELD
            } else if (pending == 0) {
                rulings = kept
            }
        }
    }

    private companion object {
        const val HELD = "The house rulings are there but could not be read just now, so nothing was written and they are as they were. Try again in a moment."
    }
}
