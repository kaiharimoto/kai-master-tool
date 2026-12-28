package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.Attack
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelView
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.Wire

/**
 * A guest's table as it is drawn, and the guest's own Deck on it: backs, until it lies open on this screen and the host has told
 * what is in it, by name and never in its order ([Wire.Look]). One for a Lounge room's table and for the local network's.
 */
class OpenDeck(private val header: DuelHeader, private val show: (DuelGame) -> Unit, private val tell: (Boolean) -> Unit) {
    private var view: DuelView? = null
    private var told: List<Int>? = null
    private var open = false
    /** It was asked for where no duel was on: the next table sent is one that is. */
    private var refused = false

    /** What is in it, while it lies open; empty where the host tells nothing now. */
    val names: List<Int>? get() = told?.takeIf { open }

    /** The attack whose arrow stands: a guest has no log to read it from ([DuelBattle.arrow]). */
    var attack: Attack? = null
        private set

    val closed: DuelGame? get() = view?.let { DuelMirror.game(it, header) }

    /** The table as the host sent it. */
    fun hears(w: Wire.Update) {
        // Told no more, though it lies open here: another duel, or a host that has forgotten it.
        val again = open && (told != null || refused) && w.deck == null
        refused = false
        val before = view?.let { DuelMirror.state(it) }
        attack = DuelBattle.arrow(before, DuelMirror.state(w.view), attack)
        view = w.view
        told = w.deck
        draws()
        if (again) tell(true)
    }

    fun looks(now: Boolean) {
        if (now == open) return
        open = now
        refused = false
        told = null
        tell(now)
        draws()
    }

    /** The host refused what was no move: whether it was to tell what is in the Deck, which is asked again of the next duel (B1291). */
    fun notTold(): Boolean = (open && told == null).also { if (it) refused = true }

    /** The table was left. */
    fun forget() {
        view = null
        attack = null
        told = null
        open = false
        refused = false
    }

    /** Another link: the host knows nothing of what lies open here, and is told again. */
    fun again() {
        if (open) tell(true)
    }

    private fun draws() {
        view?.let { show(DuelMirror.game(it, header, names)) }
    }
}
