package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.CALLER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.FROG
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.NET
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.SAGE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.STONE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.WALL
import com.kaiharimoto.mastertool.core.duel.mapper.BoardCards
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** W.2a: a line corroborated by the Mapper's library of the same deck print — found from its own needs, never contradicted. */
class MapperCorroborationTest {
    private val kit = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts))
    private val pool = GoldfishFixtures.cards + FxRef.cards
    private val byName: (String) -> Int? = { n -> pool.firstOrNull { it.name.equals(n.trim(), ignoreCase = true) }?.id?.value }
    private val main = GoldfishFixtures.deck(CALLER to 3, NET to 3, SAGE to 3, FROG to 3, WALL to 3, STONE to 25)

    private val line = Play(
        "line-1", Play.Kind.LINE, "Net into Sage", needs = listOf("Pond Net"),
        steps = listOf(Step("Pond Net", "activate: add Pond Caller"), Step("Pond Caller", "activate: Special Summon Pond Sage")),
        endBoard = "Pond Sage on the field", sources = listOf(Source("test")),
    )

    private fun entry(key: String, starters: List<List<Int>>, stale: Boolean = false, monsters: List<Int> = listOf(SAGE)) =
        BoardEntry(key, BoardCards(monsters = monsters), BoardTraits(), starters = starters, stale = stale)

    private fun lib(vararg e: BoardEntry, deck: String = "print-1", scripts: String = "s-1") = BoardLibrary(deck = deck, library = scripts, boards = e.toList())

    private fun find(l: BoardLibrary, p: Play = line) = MapperCorroboration.find(p, main, emptyList(), kit, byName, l, "print-1", "s-1")

    @Test
    fun aBoardReachedFromTheLinesOwnNeedsCorroboratesIt() {
        assertEquals(MapperCorroboration.Found("sage", listOf(NET)), find(lib(entry("sage", listOf(listOf(CALLER, FROG), listOf(NET))))))
    }

    @Test
    fun onlyTheSameDeckPrintAndScriptsAndOnlyLiveBoards() {
        val sage = entry("sage", listOf(listOf(NET)))
        assertNull(find(lib(sage, deck = "print-0")), "another version of the deck")
        assertNull(find(lib(sage, scripts = "s-0")), "other scripts")
        assertNull(find(lib(sage.copy(stale = true))), "a board no run has reached since a change")
    }

    @Test
    fun aBoardFromOtherCardsOrMissingWhatTheLineNamesIsNone() {
        assertNull(find(lib(entry("sage", listOf(listOf(CALLER, FROG))))), "reached, but not from its needs")
        assertNull(find(lib(entry("frog", listOf(listOf(NET)), monsters = listOf(FROG)))), "its board is not there")
        assertNull(find(lib(), line.copy(endBoard = "")), "no end board, nothing to find")
    }
}
