package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.CardId
import kotlin.test.*

class GuideReviewTest {
    private fun book(first: String = "I usually hold the Trap.") = GuideBook(
        title = "My deck", deckPrint = "deck",
        chapters = listOf(GuideBook.Chapter("intro", "Start", deckPrint = "deck", sections = listOf(
            GuideBook.Section("when", "Timing", listOf(
                Block.Text(first, id = "a"), Block.Text("It resolves 50% of the time.", id = "b"),
            )),
        ))),
    )
    private val notes = BookNotes(reviewScope = "Region · format · list date")
    private fun item(id: String, n: BookNotes = notes) = GuideReview.scan(book(), n).single { it.key == id }
    private fun signed(u: ReviewItem) = ReviewRecord(u.revision, ReviewStatus.VERIFIED, "test log", "position 1", "A", "B", "miss", 1)

    @Test fun flagsAreQuestionsNotApprovals() {
        val rows = GuideReview.scan(book(), notes)
        assertEquals(8, rows.count { it.release })
        assertTrue(rows.none { it.complete })
        assertEquals(ReviewStatus.AUTHOR, item("a").status)
        val u = item("b")
        assertEquals(ReviewStatus.EXTERNAL, u.status)
        assertTrue(u.signals.containsAll(listOf("Number", "Ruling")))
        val r = signed(u)
        assertNull(GuideReview.problem(u, r))
        listOf(r.copy(evidence = " "), r.copy(independent = " a "), r.copy(reviewer = "?"),
            r.copy(counterexample = "pending"), r.copy(at = 0), r.copy(reason = ""), r.copy(revision = "yesterday")
        ).forEach { assertNotNull(GuideReview.problem(u, it)) }
        val weak = notes.copy(reviews = mapOf("b" to r.copy(independent = "")))
        assertFalse(item("b", weak).complete)
        for (state in ReviewStatus.entries) {
            val n = notes.copy(reviews = mapOf("b" to r.copy(status = state)))
            assertEquals(state == ReviewStatus.CORRECTED || state == ReviewStatus.VERIFIED, item("b", n).complete)
        }
    }

    @Test fun ordinaryFirstPersonStaysOpenUnlessThereIsAQuestion() {
        val example = book("I hold the Trap.")
        val raw = GuideBook.write(example)
        val rows = GuideReview.scan(example, notes)
        assertEquals(ReviewStatus.OPEN, rows.single { it.key == "a" }.status)
        assertEquals(ReviewStatus.AUTHOR, GuideReview.scan(book("Top 8 at regionals."), notes).single { it.key == "a" }.status)
        val data = """{"book_sha256":"${Sha256.hex(raw)}","notes":{"a":["Review","Was this an actual hand?"]}}"""
        val questions = GuideReview.triage(data, raw, rows, notes, 8)
        assertEquals(ReviewStatus.AUTHOR, questions.getValue("a").status)
        assertTrue(GuideReview.scan(example, notes.copy(reviews = questions)).none { it.complete })
    }

    @Test fun wordingReopensThatPassageAndReleaseWhileScopeAndDeckChangesReopenEverything() {
        val n = notes.copy(reviews = GuideReview.scan(book(), notes).associate { it.key to signed(it) })
        assertTrue(GuideReview.scan(book(), n).all { it.complete })
        val changed = GuideReview.scan(book("New thought."), n)
        assertTrue(changed.single { it.key == "a" }.stale)
        assertTrue(changed.single { it.key == "b" }.complete)
        assertTrue(changed.filter { it.release }.all { it.stale && !it.complete })
        assertTrue(GuideReview.scan(book(), n.copy(reviewScope = "new")).all { it.stale })
        assertTrue(GuideReview.scan(book(), n, "updated").all { it.stale })
        assertTrue(GuideReview.scan(book().copy(writingStyle = "private", updatedAt = 9), n).all { it.complete })
        val public = GuideReview.scan(book().copy(methodology = "Public"), n)
        assertTrue(public.filter { it.release }.all { it.stale })
        assertFalse(public.single { it.key == "methodology" }.complete)
        assertTrue(item("release:rules", BookNotes()).blocker.isNotBlank())
        assertTrue(GuideReview.scan(book(), notes, "updated").single { it.key == "intro" }.blocker.isNotBlank())
    }

    @Test fun orderSideAndLiveNotesAreTrackedEvenWhenOddsDoNotMove() {
        val deck = Deck(main = listOf(CardId(1), CardId(2)), side = listOf(CardId(3)))
        val n = notes.copy(reviews = GuideReview.scan(book(), notes, deck = deck).associate { it.key to signed(it) })
        assertTrue(GuideReview.scan(book(), n, deck = deck).all { it.complete })
        assertTrue(GuideReview.scan(book(), n, deck = deck.copy(side = emptyList())).all { it.stale })
        assertTrue(GuideReview.scan(book(), n, deck = deck.copy(main = deck.main.reversed())).all { it.stale })
        assertTrue(GuideReview.scan(book(), n, deck = deck, teachingHash = "other").all { it.stale })
        assertNotNull(GuideReview.problem(item("a"), signed(item("a")).copy(at = Long.MAX_VALUE)))
    }

    @Test fun importRequiresExactSnapshotAndCannotApproveOrOverride() {
        val raw = GuideBook.write(book())
        val digest = Sha256.hex(raw)
        val data = """{"book_sha256":"$digest","notes":{"a":["Review","One"],"b":["Check","Two"]}}"""
        val items = GuideReview.scan(book(), notes)
        val n = notes.copy(reviews = mapOf("a" to signed(item("a"))))
        val out = GuideReview.triage(data, raw, items, n, 8)
        assertEquals(setOf("b"), out.keys)
        assertEquals("Check\nTwo", out.getValue("b").reason)
        assertEquals(ReviewStatus.EXTERNAL, out.getValue("b").status)
        assertFails { GuideReview.triage(data, raw + " ", items, n, 8) }
        assertFails { GuideReview.triage(data.replace("\"a\":", "\"release:rules\":"), raw, items, n, 8) }
        assertFails { GuideReview.triage(data.replace("\"b\":", "\"missing\":"), raw, items, n, 8) }
    }

    @Test fun csvStaysPrivateAndDoesNotTurnReviewerNotesIntoFormulas() {
        val n = notes.copy(reviews = mapOf("a" to signed(item("a")).copy(reason = "=1+1", evidence = "A,\"B\"")))
        val text = GuideReview.csv(GuideReview.scan(book(), n), n)
        assertTrue("\"'=1+1\"" in text)
        assertTrue("\"A,\"\"B\"\"\"" in text)
        assertFalse("=1+1" in GuideBook.write(GuideBook.forExport(book())))
    }
}
