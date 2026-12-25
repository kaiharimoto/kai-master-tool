package com.kaiharimoto.mastertool.core.duel.voice

import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelFolds
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.Line

/**
 * The other player's moves said aloud (*Say the moves aloud*, B617): the log's own lines as the person's seat may see them, so
 * no hidden card is ever named; each once; a run of quick ones shortened to its last few.
 */
object DuelAloud {
    /** The most moves of one run that are said. */
    const val LAST = 3

    /** How long the table is still before a run of moves is taken for whole, in milliseconds. */
    const val SETTLE_MS = 700L

    /** What somebody else at the table did from entry [from] on, as [seat] saw it: Ai's moves, or another player's. */
    fun moves(game: DuelGame, from: Int, seat: Int, catalog: DuelCatalog, folds: DuelFolds<*>? = null): List<String> {
        val at = from.coerceIn(minOf(game.floor, game.cursor), game.cursor)
        return DuelHost.lines(game, at, seat, catalog, folds).zip(game.entries.subList(at, game.cursor))
            .filter { (_, e) -> theirs(e) }.map { it.first.text }
    }

    /** The same from the [lines] a host sent a guest at [seat], from entry [from] on: they are that seat's to see already. */
    fun sent(lines: List<Line>, from: Int, seat: Int): List<String> =
        lines.filter { it.i >= from && it.seat == 1 - seat && !it.chat }.map { it.text }

    /** Never the person's own, whichever seat's cards they moved; nor the table's draw for a turn, nor talk. */
    private fun theirs(e: DuelEntry): Boolean {
        val by = e.by ?: return false
        return !e.action.social && !by.peek && (by.byAi || by.by == Provenance.GUEST)
    }

    /** [moves] as they are said: the last [LAST], and how many went before them. Empty for none. */
    fun words(moves: List<String>): String {
        val before = moves.size - LAST
        val last = moves.takeLast(LAST).map { it.trimEnd('.') }
        return (if (before > 0) listOf(if (before == 1) "One move before" else "$before moves before") else emptyList<String>()).plus(last)
            .joinToString("") { "$it. " }.trimEnd()
    }
}
