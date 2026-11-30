package com.kaiharimoto.mastertool.core.ai.exam

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.replay.DbConvert

/**
 * The table an exam position stands on, as its author saw it (wave 1, 2026-11, the red team on the exam: "the position never
 * shows Ai its hand", so the exam measured guessing the deck's usual openers). A DuelingBook record never names the opening
 * hand, and the app does not build it twice: [DbConvert] already deals each hand from what the record shows played from it
 * before it was drawn, so the replay is converted once and its log folded to the moment of the turn's first play, and the
 * author's hand read off our own table.
 *
 * What is named is only what the record is sure of: a card dealt because the record shows it played from the hand
 * ([DbConvert.Game.fromHand]), or one that came into the hand by a move the record shows (a draw, a search), with a face the
 * record showed. A card dealt only to fill the hand out is counted, never named — even when the record names it later, it
 * never says it was held. So the named cards of a dealt hand are exactly those the author went on to play from it.
 *
 * The other player's hidden cards are never shown: their hand is a count, their Set cards "a set card", whatever the record
 * names with hindsight ([DbConvert.Game.names] is the whole game's).
 */
class ExamTable private constructor(private val games: List<DbConvert.Game>, private val author: String) {
    /** The author's hand at a moment: the cards the record is sure of, by name, and how many more it never shows. */
    data class Hand(val named: List<String>, val unshown: Int) {
        val size: Int get() = named.size + unshown

        /** "Aluber the Jester of Despia, Branded Fusion and 3 cards the record never shows". */
        fun words(): String {
            if (size == 0) return "no cards"
            val names = named.groupingBy { it }.eachCount().entries.map { (n, k) -> if (k > 1) "$n ×$k" else n }
            val rest = if (unshown == 0) null else "$unshown card${if (unshown == 1) "" else "s"} the record never shows"
            val all = names + listOfNotNull(rest)
            return if (all.size == 1) all.single() else all.dropLast(1).joinToString(", ") + " and " + all.last()
        }
    }

    /** What a position shows of the table: the author's [hand] and the rest of what they saw, in lines. */
    data class Seen(val hand: Hand, val lines: List<String>)

    /** The last fold of each game, so a run of moments in order folds the log once. */
    private val folded = HashMap<Int, Pair<Int, DuelState>>()

    /**
     * The table just before the document's play [at] (its place in `plays`), from the author's seat; null when the record
     * cannot say: a play read from the duel's logs (-1), a game the converter could not draw, an author it has no seat for,
     * or a document without DuelingBook's card numbers (nothing was dealt).
     */
    fun at(at: Int): Seen? {
        if (at < 0) return null
        val k = games.indexOfFirst { at in it.before }.takeIf { it >= 0 } ?: return null
        val g = games[k]
        val header = g.record.header
        val seat = header.seats.indexOfFirst { it.name == author }.takeIf { it >= 0 } ?: return null
        // Without DuelingBook's card numbers only the cards seen were dealt: a hand's size would be a guess.
        if (!g.numbered || header.seats[seat].main.isEmpty()) return null
        val moment = g.before.getValue(at)
        val entries = g.record.entries
        val (from, start) = folded[k]?.takeIf { it.first <= moment } ?: (0 to DuelSetup.initial(header))
        val state = DuelSetup.fold(header, entries.subList(from, moment), start).first
        folded[k] = moment to state
        // Cards that came into a hand by a move the record shows, after the deal: a draw, a search, a card returned.
        val moved = entries.subList(0, moment).mapNotNullTo(HashSet()) { e -> (e.action as? DuelAction.Move)?.takeIf { it.how != "deal" }?.uid }
        fun sure(u: Int): String? = g.names[u]?.takeIf { u in g.fromHand || u in moved }
        val held = state.seats[seat].hand
        val named = held.mapNotNull(::sure)
        val hand = Hand(named, held.size - named.size)
        return Seen(hand, lines(state, seat, g))
    }

    /** Both fields, the graveyards, the life points and the other hand's size, as the author saw them. */
    private fun lines(s: DuelState, seat: Int, g: DbConvert.Game): List<String> {
        val other = 1 - seat
        val them = s.seats.getOrNull(other)?.name?.ifBlank { null } ?: "They"
        fun label(u: Int): String {
            val c = s.cards[u] ?: return "a card"
            val mine = c.owner == seat && c.controller == seat
            val name = if (c.token) (c.name ?: g.names[u] ?: "a token") else g.names[u]
            return when {
                c.faceUp -> (name ?: "a card the record never names") + if (c.pos == CardPosition.FACE_UP_DEF) " (defense)" else ""
                mine -> (name ?: "a card the record never names") + " (set)"
                else -> "a set card"
            } + if (c.under.isNotEmpty()) " with ${c.under.size} material${if (c.under.size == 1) "" else "s"}" else ""
        }
        fun field(who: Int): String {
            val seatState = s.seats.getOrNull(who) ?: return "nothing"
            val monsters = seatState.monsters.withIndex().mapNotNull { (i, u) -> u?.let { "${label(it)} in M${i + 1}" } }
            val emz = s.emz.withIndex().mapNotNull { (i, u) -> u?.takeIf { s.cards[it]?.controller == who }?.let { "${label(it)} in the ${if (i == 0) "left" else "right"} Extra Monster Zone" } }
            val spells = seatState.spells.withIndex().mapNotNull { (i, u) -> u?.let { "${label(it)} in S${i + 1}" } }
            val zone = seatState.field?.let { listOf("${label(it)} in the Field Zone") }.orEmpty()
            return (emz + monsters + spells + zone).joinToString("; ").ifBlank { "nothing" }
        }
        // A graveyard is public; a card banished face-down is its owner's alone.
        fun pile(cards: List<Int>): String {
            if (cards.isEmpty()) return "nothing"
            return cards.joinToString(", ") { u ->
                val c: CardInst? = s.cards[u]
                when {
                    c == null -> "a card"
                    !c.faceUp && c.owner != seat -> "a face-down card"
                    else -> g.names[u] ?: c.name ?: "a card the record never names"
                }
            }
        }
        val mine = s.seats[seat]
        val theirs = s.seats.getOrNull(other)
        return buildList {
            add("Your field: ${field(seat)}.")
            add("$them's field: ${field(other)}.")
            add("Your GY: ${pile(mine.gy)}." + if (mine.banished.isNotEmpty()) " Your banished: ${pile(mine.banished)}." else "")
            if (theirs != null) {
                add("$them's GY: ${pile(theirs.gy)}." + if (theirs.banished.isNotEmpty()) " $them's banished: ${pile(theirs.banished)}." else "")
                add("Life points: you ${mine.lp}, $them ${theirs.lp}. $them hold${if (them == "They") "" else "s"} ${theirs.hand.size} card${if (theirs.hand.size == 1) "" else "s"}.")
            }
        }
    }

    companion object {
        /**
         * [raw], the replay document as kept, read for [author]; null when it is not one the converter reads. Card names only:
         * the passcodes are not the exam's business, so none are looked up.
         */
        fun of(raw: String?, author: String): ExamTable? {
            if (raw.isNullOrBlank()) return null
            val r = DbConvert.convert(raw) { null } ?: return null
            if (author !in r.players) return null
            return ExamTable(r.games, author)
        }
    }
}
