package com.kaiharimoto.mastertool.core.duel.mapper

import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Wave 1 (2026-11): a board the person picks in the Mapper, taught to Ai as a line carrying the engine's proof. */
class MapperLinesTest {
    private val names = mapOf(1 to "Aluber the Jester of Despia", 2 to "Branded Fusion", 3 to "Mirrorjade the Iceblade Dragon", 4 to "Fallen of Albaz")
    private fun name(id: Int) = names[id] ?: "#$id"

    private val line = MapLine(
        deal = MapDeal(hand = listOf(1), first = true, seed = 7),
        steps = listOf(
            MapStep(0, "n", uid = 10, card = 1),
            MapStep(0, "r"),
            MapStep(0, "a", uid = 11, what = "0", card = 2),
            MapStep(0, "x"),
            MapStep(0, "p", uid = 12, what = "0", card = 3),
        ),
        deck = "deckprint",
    )
    private val entry = BoardEntry("k1", BoardCards(monsters = listOf(3), gy = listOf(4)), BoardTraits(interruptions = 1), lines = listOf(line), run = 3)

    @Test
    fun aMappedBoardIsALineWithItsProof() {
        val d = assertNotNull(MapperLines.draft(entry, line, ::name))
        assertEquals(listOf("Aluber the Jester of Despia"), d.needs)
        assertEquals(listOf("Aluber the Jester of Despia", "Branded Fusion", "Mirrorjade the Iceblade Dragon"), d.steps!!.map { it.card })
        assertEquals(listOf("Normal Summon", "activate its effect", "Summon it by its procedure"), d.steps!!.map { it.action })
        assertTrue(d.endBoard!!.startsWith("Field: Mirrorjade the Iceblade Dragon"), d.endBoard)
        assertEquals(Play.Going.FIRST, d.going)
        assertEquals("mapper:1st:k1", d.sources!!.single().ref)
        // Kept, it reads as verified only with the check the app sets on it.
        val kept = PlaybookEdits.add(Playbook("d"), listOf(d), now = 1)
        val play = kept.book.entry(kept.changed.single())!!
        assertEquals(Play.Confidence.INFERRED, play.trust)
        val proven = play.copy(check = MapperLines.check(play, line, "lib", at = 2))
        assertEquals(Play.Confidence.VERIFIED, proven.trust)
        assertEquals(Check.MAPPER, proven.check!!.tool)
        assertEquals(7L, proven.check!!.seed)
        // A stale board is never taught.
        assertNull(MapperLines.draft(entry.copy(stale = true), line, ::name))
    }
}
