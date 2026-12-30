package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** How sure an entry is, and whose word it is, as far as code can tell (B1398): Ai's own inference was kept as stated, or as the person's. */
class SaidByThePersonTest {
    private val said = listOf("I never go first with it. Keep one Paper Lantern back, whatever they show!", "yes")
    private fun draft(note: String = "", body: String = "Ai's own words about how this deck is played.", more: List<Source> = emptyList()) =
        PlaybookEdits.Draft(Play.Kind.PRINCIPLE, "Hold one", body, sources = listOf(Source("the person, 2026-12-28", note)) + more, confidence = Play.Confidence.STATED)

    private fun whose(d: PlaybookEdits.Draft) = BrainItems.sourceOf(PlaybookEdits.add(Playbook("d"), listOf(d), 1).book.entries.single())

    @Test
    fun anEntryWithNoWordOnHowSureItIsIsInferred() {
        val d = draft().copy(sources = listOf(Source("first principles")), confidence = null)
        assertEquals(Play.Confidence.INFERRED, PlaybookEdits.add(Playbook("d"), listOf(d), 1).book.entries.single().confidence)
        assertEquals(Play.Confidence.INFERRED, Play.Confidence.of("quite sure"))
        assertEquals(Play.Confidence.STATED, Play.Confidence.of(" Stated "))
        // One an older version wrote with none is read as it was.
        assertEquals(Play.Confidence.STATED, PlaybookCodec.read("""{"deckId":"d","entries":[{"id":"principle-1","kind":"PRINCIPLE","title":"Hold one"}]}""", "d")!!.entries.single().confidence)
    }

    @Test
    fun theirWordsAreTheirsWhereTheyAreFound() {
        for (d in listOf(draft(note = "keep one paper lantern back"), draft(body = "It is a patient deck. I never go first with it."))) {
            assertEquals(d to null, PlaybookEdits.fromPerson(d, said))
            assertEquals(BrainItems.PERSON, whose(d))
        }
    }

    @Test
    fun anyOtherIsAisAccountOfThem() {
        for (d in listOf(draft(), draft(note = "they said to hold one back"), draft(note = "yes"), draft(note = "one paper lantern backwards"))) {
            val (kept, words) = PlaybookEdits.fromPerson(d, said)
            assertEquals("Ai's account of the person, 2026-12-28", kept.sources!!.single().ref)
            assertEquals(Play.Confidence.INFERRED, kept.confidence)
            assertTrue("word for word" in words!!, words)
            assertEquals(BrainItems.AI, whose(kept))
        }
        // Resting on an author's word as well, it is as sure as that says, and still not the person's.
        val both = PlaybookEdits.fromPerson(draft(more = listOf(Source("ch. 4 \u00a73"))), said).first
        assertEquals(Play.Confidence.STATED, both.confidence)
        assertEquals(BrainItems.AUTHOR, whose(both))
        // A source the entry had before is not asked for again.
        val was = listOf(Source("The person, 2026-12-28"))
        assertNull(PlaybookEdits.fromPerson(draft(), emptyList(), kept = was).second)
    }
}
