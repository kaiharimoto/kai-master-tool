package com.kaiharimoto.mastertool.core.duel.coach

import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Wave 1 (2026-11): Ai's misplays beside the person's, by the same judge — the model's own decisions only. */
class AiBesideYouTest {
    private fun j(by: String, mark: Mark?, engine: String? = null, knows: String? = if (by == Provenance.AI) DuelBrief.SELF else null, judged: Boolean = true) =
        Judged(at = 0, seat = if (by == Provenance.AI) 1 else 0, by = by, mark = mark?.name, drop = if (mark == null) 0.0 else 20.0,
            why = if (judged) null else "not judged", engine = engine, knows = knows)

    private fun book(id: String, vararg ds: Judged) = ReviewBook(replay = id, decisions = ds.toList())

    @Test
    fun onlyTheModelsOwnDecisionsAreAisAndTheVerdictWaitsForTheTest() {
        val p = Provenance.PERSON
        val a = Provenance.AI
        // Ten duels: in each, the person makes one mistake in four decisions and Ai none in four.
        val books = (1..10).map { n ->
            book("r$n", j(p, Mark.MISTAKE), j(p, null), j(p, null), j(p, null), j(a, null), j(a, null), j(a, null), j(a, null),
                // Never Ai's: the app's search at its seat, a peek's full knowledge, and a review from before (no knowledge said).
                j(a, Mark.BLUNDER, engine = "search v1"), j(a, Mark.BLUNDER, knows = DuelBrief.FULL), j(a, Mark.BLUNDER, knows = null),
                j(a, null, judged = false))
        }
        val r = AiBesideYou.read(books)!!
        assertEquals(10, r.replays)
        assertEquals(40, r.ai.judged)
        assertEquals(50, r.ai.total) // four judged and one not judged a duel
        assertEquals(0, r.ai.misplays)
        assertEquals(25.0, r.you.rate)
        assertEquals(10, r.aiLower)
        assertTrue(r.p < 0.05)
        assertTrue(r.aiFewer)
        assertTrue(AiBesideYou.words(r).startsWith("Ai misplays less than you"), AiBesideYou.words(r))
        // Two duels are not enough to say so.
        val few = AiBesideYou.read(books.take(2))!!
        assertFalse(few.aiFewer)
        assertTrue(AiBesideYou.words(few).startsWith("No difference the reviews can see yet"), AiBesideYou.words(few))
        // A duel where they did not both play is not a pairing.
        assertNull(AiBesideYou.read(listOf(book("x", j(p, Mark.MISTAKE)))))
    }
}
