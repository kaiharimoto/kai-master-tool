package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.BoardCards
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary

/**
 * A playbook line seen in the Mapper's board library (Phase W, W.2a; `W.md` §4.2): a board the Mapper reached that holds
 * everything the line's end board names, from a starting hand made only of cards the line needs. It **corroborates** — a
 * second engine run, by another search — and never contradicts: the Mapper not finding a board says nothing of a line.
 *
 * Only a library made on the deck as it stands, with the scripts as they are, is read, and only its boards no change has
 * made stale (the review of W.2a: the same deck print); the caller passes both prints.
 */
object MapperCorroboration {
    /** What the library holds for a line: the board and the starting hand the Mapper reached it from. */
    data class Found(val board: String, val starter: List<Int>)

    /**
     * [play]'s end board in [library], read through [kit] and [byName] as the line checks read it; null when the library is
     * of another deck print or other scripts ([deckPrint], [scripts]), the line cannot be read, or no board matches.
     */
    fun find(
        play: Play,
        deck: List<Int>,
        extra: List<Int>,
        kit: GoldfishKit,
        byName: (String) -> Int?,
        library: BoardLibrary,
        deckPrint: String,
        scripts: String,
    ): Found? {
        if (play.kind != Play.Kind.LINE) return null
        if (library.deck != deckPrint || library.library != scripts || deckPrint.isEmpty()) return null
        val names = (deck + extra).map(kit::canonical).distinct().associateWith { kit.name(it) }
        val read = LineRead.read(play, names, { n -> byName(n)?.let(kit::canonical) }, { kit.facts[it]?.monster == true })
        if (read.outside.isNotEmpty() || read.unread.isNotEmpty() || read.board.isEmpty()) return null
        val needs = read.needs.groupingBy { it }.eachCount()
        // Cheapest first: the board with the fewest-card starter inside the needs.
        return library.boards.asSequence()
            .filter { !it.stale && meets(it.cards, read.board) }
            .mapNotNull { e -> starterWithin(e, needs)?.let { Found(e.key, it) } }
            .minByOrNull { it.starter.size }
    }

    /** Whether [cards] holds every card of [board] where it says, as many as it says. */
    fun meets(cards: BoardCards, board: List<LineRead.BoardCard>): Boolean = board.all { b ->
        val pile = when (b.where) {
            LineRead.Where.FIELD -> cards.monsters + cards.setMonsters + cards.spells + cards.set
            LineRead.Where.SET -> cards.set + cards.setMonsters
            LineRead.Where.GY -> cards.gy
            LineRead.Where.HAND -> cards.hand
            LineRead.Where.BANISHED -> cards.banished
        }
        pile.count { it == b.card } >= b.n
    }

    /** A starting hand of [e] made only of cards [needs] holds, as many as it holds. */
    private fun starterWithin(e: BoardEntry, needs: Map<Int, Int>): List<Int>? = e.starters.firstOrNull { s ->
        s.isNotEmpty() && s.groupingBy { it }.eachCount().all { (c, n) -> (needs[c] ?: 0) >= n }
    }
}
