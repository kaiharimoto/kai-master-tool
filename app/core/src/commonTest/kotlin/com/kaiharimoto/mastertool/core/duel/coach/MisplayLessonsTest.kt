package com.kaiharimoto.mastertool.core.duel.coach

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Wave 1 (2026-11): Ai's own misplays, after a review, offered as decisions for its playbook — kept only by the person. */
class MisplayLessonsTest {
    private fun j(at: Int, mark: Mark?, by: String = Provenance.AI, engine: String? = null, worlds: Int = 8, complete: Boolean = true) = Judged(
        at = at, seat = 1, by = by, played = "Normal Summon Aluber the Jester of Despia", best = "Activate Branded Fusion first",
        line = listOf("Fuse Albaz with Aluber"), drop = 23.4, mark = mark?.name, worlds = worlds, complete = complete, turn = 3,
        phase = "Main Phase 1", ways = listOf(Way("Activate Branded Fusion first", 0.0), Way("Normal Summon Aluber the Jester of Despia", 23.4)),
        engine = engine, knows = if (by == Provenance.AI) DuelBrief.SELF else null,
    )

    @Test
    fun aisOwnMistakesBecomeDecisionsItsSearchesAndThePersonsDoNot() {
        val book = ReviewBook(
            replay = "r9", version = "v1", strength = "fast",
            decisions = listOf(
                j(4, Mark.MISTAKE),
                j(7, Mark.INACCURACY),
                j(9, Mark.BLUNDER, by = Provenance.PERSON),
                j(11, Mark.BLUNDER, engine = "search v1"),
                j(13, Mark.MISTAKE, worlds = 1),
                j(15, Mark.MISTAKE, complete = false),
            ),
        )
        val names = listOf("Aluber the Jester of Despia", "Branded Fusion", "Fallen of Albaz")
        val lessons = MisplayLessons.of(book, names, against = "Snake-Eye", againstId = "se")
        assertEquals(listOf(4), lessons.map { it.judged.at })
        val d = lessons.single().draft
        assertEquals(Play.Kind.DECISION, d.kind)
        assertEquals(Play.Confidence.SHOWN, d.confidence)
        assertEquals("se", d.againstId)
        assertEquals(listOf("Aluber the Jester of Despia", "Branded Fusion"), d.cards)
        assertTrue(d.choice!!.startsWith("Activate Branded Fusion first"), d.choice)
        assertTrue("23.4 points" in d.why!!, d.why)
        assertEquals("replay:r9:4", d.sources!!.single().ref)
        // A decision the playbook keeps whole, and one kept is never offered again.
        val kept = PlaybookEdits.add(Playbook("d"), listOf(d), now = 1)
        assertEquals(listOf(kept.book.nth(1)), kept.changed)
        assertEquals(emptyList(), MisplayLessons.of(book, names, known = setOf(MisplayLessons.ref("r9", 4))))
    }

    /** The id of the entry numbered [n]: a print of its words stands before the number. */
    private fun Playbook.nth(n: Int) = entries.single { it.id.endsWith("-$n") }.id
}
