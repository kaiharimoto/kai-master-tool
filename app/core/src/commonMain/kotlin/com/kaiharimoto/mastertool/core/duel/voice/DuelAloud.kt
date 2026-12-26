package com.kaiharimoto.mastertool.core.duel.voice

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelFolds
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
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

    /** How many entries before the first that is read are known for old: taken back and made again, they are not new. */
    const val BACK = 20

    /**
     * What somebody else at the table did from entry [from] on, as [seat] saw it: Ai's moves, or another player's. With
     * [heard], another player may hear it: what only one of the two saw is said as anybody could see it.
     */
    fun moves(game: DuelGame, from: Int, seat: Int, catalog: DuelCatalog, folds: DuelFolds<*>? = null, heard: Boolean = false): List<Line> {
        val at = from.coerceIn(minOf(game.floor, game.cursor), game.cursor)
        fun of(sight: Int) = DuelHost.lines(game, at, sight, catalog, folds)
        val mine = of(seat)
        val lines = if (!heard) mine else {
            val open = of(Viewer.PUBLIC)
            mine.zip(of(1 - seat)).mapIndexed { i, (m, t) -> if (m.text == t.text) m else open[i] }
        }
        return lines.zip(game.entries.subList(at, game.cursor)).filter { (_, e) -> theirs(e) }.map { it.first }
    }

    /**
     * The same from the [lines] a host sent a guest at [seat], from entry [from] on. They are that seat's to see already; the
     * host may hear them, so a card of the guest's that lies [hidden] is not named.
     */
    fun sent(lines: List<Line>, from: Int, seat: Int, hidden: List<String> = emptyList()): List<Line> =
        lines.filter { it.i >= from && it.seat == 1 - seat && !it.chat }
            .map { l -> l.copy(text = hidden.fold(l.text) { text, name -> text.replace(name, "a card") }) }

    /** The names of [seat]'s cards in its hand and on its field that the other seat does not see, the longest first. */
    fun hidden(s: DuelState, seat: Int, catalog: DuelCatalog): List<String> {
        val of = s.seats[seat]
        return (of.hand + of.monsters + of.spells + of.field + s.emz).filterNotNull().filter { uid ->
            !DuelSight.sees(s, uid, 1 - seat) && s.cards[uid]?.controller == seat
        }.mapNotNull { uid -> s.cards[uid]?.let { catalog.info(it.code)?.name } }.filter { it.isNotEmpty() }.distinct().sortedByDescending { it.length }
    }

    /** Those of [moves] not in [said] yet, by entry, and put there: a move taken back and made again is not news. */
    fun fresh(moves: List<Line>, said: MutableMap<Int, Line>): List<Line> = moves.filter { said.put(it.i, it) != it }

    /** Never the person's own, whichever seat's cards they moved; nor the table's draw for a turn, nor talk. */
    private fun theirs(e: DuelEntry): Boolean {
        val by = e.by ?: return false
        return e.action !is DuelAction.Chat && !by.peek && (by.byAi || by.by == Provenance.GUEST)
    }

    /** [moves] as they are said: the last [LAST], and how many went before them. Empty for none. */
    fun words(moves: List<String>): String {
        val before = moves.size - LAST
        val last = moves.takeLast(LAST).map { it.trimEnd('.') }
        return (if (before > 0) listOf(if (before == 1) "One move before" else "$before moves before") else emptyList<String>()).plus(last)
            .joinToString("") { "$it. " }.trimEnd()
    }
}
