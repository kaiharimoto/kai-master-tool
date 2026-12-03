package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCheckpoints
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.text.DuelWords

/**
 * The Duel page as a seminar hears it (kai, 2026-12: "the duel page where I do test hands and play them out"): each look at the
 * game turned into what is new since the last — a new deal and its replay's id, the opening hand once the person sees it, every
 * move in the duel log's own words through the person's seat (so nothing hidden is named), a note, a takeback. Pure: the desk's
 * holder calls [adopt] as the recording starts and [read] whenever the game changes.
 */
class SeminarDuelWatch(private val viewer: () -> Int) {
    /** One thing to stamp: its kind, its words, what it points at. */
    data class Said(val kind: String, val words: String, val refs: Map<String, String> = emptyMap())

    private var gameId: String? = null
    /** The entries already said, in play order. */
    private var seen: List<DuelEntry> = emptyList()
    private var state: DuelState? = null
    private var handSaid = false

    /** The duel already on the table as the recording starts: said in a line, its past not retold. */
    fun adopt(game: DuelGame?, catalog: DuelCatalog): List<Said> {
        if (game == null) return emptyList()
        gameId = game.header.id
        seen = game.played
        state = game.state
        handSaid = game.cursor > game.floor
        val out = arrayListOf(opened(game, "At the table"))
        replay(game)?.let { out += it }
        if (!handSaid) hand(game.state, viewer(), catalog)?.let { out += it; handSaid = true }
        return out
    }

    /** What is new in [game] since the last read, in order. */
    fun read(game: DuelGame?, catalog: DuelCatalog): List<Said> {
        if (game == null) return emptyList()
        val seat = viewer()
        if (game.header.id != gameId || state == null) {
            // A new deal: its opening shuffles and draws are not moves; the hand is said once it can be seen.
            gameId = game.header.id
            seen = game.played.take(game.floor)
            val dealt = DuelCheckpoints.stateAt(game.header, game.entries, seen.size)
            state = dealt
            handSaid = false
            val out = arrayListOf(opened(game, "A new duel"))
            replay(game)?.let { out += it }
            hand(dealt, seat, catalog)?.let { out += it; handSaid = true }
            return out + moves(game, seat, catalog)
        }
        return moves(game, seat, catalog)
    }

    private fun moves(game: DuelGame, seat: Int, catalog: DuelCatalog): List<Said> {
        val out = ArrayList<Said>()
        val now = game.played
        var same = 0
        val most = minOf(seen.size, now.size)
        while (same < most && (seen[same] === now[same] || seen[same] == now[same])) same++
        var s = state ?: return out
        if (same < seen.size) {
            // A takeback (or an undo and a different move): said, and the table read again from where the two part.
            val n = seen.size - same
            out += Said(SeminarEvent.DUEL_MOVE, if (n == 1) "Took back a move" else "Took back $n moves")
            s = DuelCheckpoints.stateAt(game.header, game.entries, same)
        }
        now.drop(same).forEach { e ->
            val after = (DuelRules.apply(s, e.action, e.seat) as? Outcome.Ok)?.state ?: s
            val a = e.action
            // A note says whose it is, as the duel log does (the review): Ai's, the other seat's or the table's is never the person's.
            out += if (a is DuelAction.Note) Said(SeminarEvent.DUEL_NOTE, if (a.seat == null) "The table's note: ${a.text}" else DuelWords.say(s, after, e, seat, catalog))
            else Said(SeminarEvent.DUEL_MOVE, DuelWords.say(s, after, e, seat, catalog))
            s = after
            if (!handSaid) hand(s, seat, catalog)?.let { out += it; handSaid = true }
        }
        seen = now
        state = s
        return out.filter { it.words.isNotBlank() }
    }

    private fun opened(game: DuelGame, lead: String): Said {
        val decks = game.header.seats.map { it.deckName.ifBlank { it.name.ifBlank { "a deck" } } }
        val words = if (game.header.solo) "$lead: ${decks.first()} alone" else "$lead: ${decks.joinToString(" against ")}"
        // Never the seed: it is the duel's secret (`Seen`), and this file syncs and is read by Ai. The replay's id opens it again.
        return Said(SeminarEvent.DUEL_NEW, words)
    }

    private fun replay(game: DuelGame): Said? =
        game.header.id.takeIf { it.isNotBlank() }?.let { Said(SeminarEvent.REPLAY, "Its replay", mapOf(SeminarEvent.REPLAY_ID to it)) }

    /** The person's opening hand, once they can see every card of it; null before. */
    private fun hand(s: DuelState, seat: Int, catalog: DuelCatalog): Said? {
        val hand = s.seats.getOrNull(seat)?.hand.orEmpty()
        if (hand.isEmpty() || !hand.all { DuelSight.sees(s, it, seat) }) return null
        val names = hand.mapNotNull { s.cards[it]?.let { c -> catalog.nameOf(c) } }
        return Said(SeminarEvent.OPENING_HAND, "Opening hand: " + names.joinToString(", "))
    }
}
