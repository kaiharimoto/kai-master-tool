package com.kaiharimoto.mastertool.core.duel.net

import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.record.DuelResults

/**
 * A networked duel kept or reviewed while it goes on (the red team's R8): the host's log is the whole duel, the guest's hidden
 * cards and choices in it, while the table shows each player only their own seat. A replay of it, or a review naming the
 * guest's decisions, would hand the host what the table keeps from them — so neither is allowed until the duel has ended.
 */
object NetReplay {
    const val REFUSED = "A networked duel is two people's while it goes on: keep it as a replay, or review it, once it has ended."

    /** What a table that was left says to a move. */
    const val LEFT = "This table was left: it stays as you saw it. New duel starts another."

    /** How a duel dealt over the network is named: [networked] reads it, so its shape stays. */
    fun id(now: Long): String = "n$now"

    /**
     * Whether [game] was played by two people over a network, as its own record says: by its name, or by who made its moves. It
     * is so for good, whether the table is open, was left, or is read back from its file.
     */
    fun networked(game: DuelGame): Boolean =
        (game.header.id.length > 10 && game.header.id[0] == 'n' && game.header.id.drop(1).all { it in '0'..'9' }) ||
            game.entries.any { it.by?.net == true }

    /** Why the duel in play ([live]) may not be kept as a replay now, or null when it may. */
    fun keepRefusal(networked: Boolean, live: DuelState?): String? =
        if (networked && live != null && DuelResults.ending(live) == null) REFUSED else null

    /**
     * Whether [game], left as another duel takes the table, is kept as a replay (B172): it was played, from entry [from] on, and
     * it is not two people's still going, whose hidden cards the host's record holds.
     */
    fun keepsLeft(game: DuelGame, from: Int = 0): Boolean = game.begun(from) && keepRefusal(networked(game), game.state) == null

    /** Why a replay of [record] may not be reviewed now: it is the networked duel still in play ([live]); else null. */
    fun reviewRefusal(networked: Boolean, live: DuelGame?, record: DuelHeader): String? =
        if (live != null && live.header.id == record.id) keepRefusal(networked, live.state) else null
}
