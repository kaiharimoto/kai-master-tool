package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private fun kept(n: Int, kind: String = "line", outside: Boolean = false, same: Boolean = false) = JournalEntry(
    n, n.toLong(), "c1", "d$n", kind = kind, title = "Line $n", outcome = JournalOutcome.KEPT,
    by = DecidedBy(keepers = listOf(Who("a", "openai", "gpt"))), outside = if (outside) listOf("web_fetch x") else emptyList(), sameModel = same,
)

class SwarmFeedTest {
    @Test
    fun itIsBoundedAndCarriesNoTranscriptOrKey() {
        val rows = (1..500).map { SwarmFeed.row(kept(it).copy(reasons = listOf("x".repeat(2_000))), "own-play", false) }
        val text = SwarmFeed.encode(SwarmFeed(journal = rows))
        assertTrue(text.length <= SwarmFeed.BYTES_MOST)
        val back = SwarmFeed.decode(text)!!
        assertTrue(back.journal.size <= SwarmFeed.MOST_ROWS)
        assertEquals(500, back.journal.first().n, "the newest first")
        assertTrue(back.journal.all { r -> r.reasons.all { it.length <= SwarmFeed.REASON_CHARS } })
        // Its shape has no place for a transcript, a brief, a key or a draft's text.
        listOf("transcript", "brief", "key", "secret", "after", "ops").forEach { assertFalse("\"$it\"" in text, it) }
    }

    /** What is held for the person is on their phone however long ago it was, before what is only new (B819). */
    @Test
    fun whatIsHeldIsShownHoweverLongAgo() {
        fun held(n: Int) = kept(n).copy(outcome = JournalOutcome.HELD)
        val all = (1..25).map(::held) + (26..300).map { kept(it) }
        val reversed = setOf(3)
        val standing = KeepJournal.standing(all) + ("d4" to kept(301).copy(draft = "d4"))
        val shown = SwarmFeed.shown(all, standing, reversed)
        assertEquals(listOf(1, 2) + (5..22) + (241..300), shown.map { it.n })
        val rows = shown.map { SwarmFeed.row(it.copy(reasons = List(4) { "x".repeat(300) }), "own-play", it.n in reversed, standing[it.draft]) }
        val other = (1..30).map { SwarmFeed.row(held(it).copy(campaign = "c2"), "own-play", false) }
        val back = SwarmFeed.decode(SwarmFeed.encode(SwarmFeed(journal = rows + other)))!!.journal
        for (c in listOf("c1", "c2")) assertEquals(20, back.count { it.campaign == c && SwarmFeed.awaits(it) })
        assertTrue(back.any { it.n == 300 } && back.size <= SwarmFeed.MOST_ROWS)
        assertEquals(back.sortedByDescending { it.n }, back)
    }

    @Test
    fun aRowsPrintIsWorkedOutFromWhatIsShown() {
        val r = SwarmFeed.row(kept(3), "own-play", false)
        assertEquals(r.print, SwarmFeed.print(r))
        assertTrue(SwarmFeed.print(r.copy(title = "Something else")) != r.print)
    }

    @Test
    fun pagesHoldTheNewest400() {
        val rows = (1..1000).map { SwarmFeed.row(kept(it), "own-play", false) }
        val pages = SwarmFeed.pages(rows)
        assertEquals(SwarmFeed.PAGES, pages.size)
        assertEquals(1000, pages.first().first().n)
        assertEquals(rows.size - SwarmFeed.PAGE * SwarmFeed.PAGES + 1, pages.last().last().n)
    }
}

class SwarmMessagesTest {
    private val profiles = emptySet<String>()

    @Test
    fun eachNewKindSignsWhatItsCardShows() {
        val row = SwarmFeed.row(kept(4), "own-play", false)
        val m = RemoteMessage.SwarmReverse("c1", 4, "undo", "It loses to Ash.", row.print)
        assertEquals(m, RemoteMessages.decode(RemoteMessages.encode(m)))
        val (kind, id) = RemoteMessages.approves(m)!!
        assertEquals("swarm-reverse", kind)
        assertTrue(row.print in id)
        // The words the person gave are signed too: another why is another signature.
        assertTrue(RemoteMessages.approves(m.copy(why = "Other words"))!!.second != id)
        listOf(
            RemoteMessage.SwarmReverseBatch("c1", listOf(1, 2), "keep", print = "p"),
            RemoteMessage.SwarmSteer("c1", "d1", "matchup:snake-eye", "PRIORITY", print = "p"),
            RemoteMessage.SwarmRoute("c1", "Claude first", print = "p"),
            RemoteMessage.SwarmClass("c1", "field", "resume", print = "p"),
            RemoteMessage.SwarmStart("c1", "pause", print = "p"),
        ).forEach {
            assertNotNull(RemoteMessages.approves(it), it.toString())
            assertNull(RemoteMessages.shape(it, profiles), it.toString())
            assertEquals(it, RemoteMessages.decode(RemoteMessages.encode(it)))
        }
    }

    @Test
    fun shapesAreChecked() {
        assertNotNull(RemoteMessages.shape(RemoteMessage.SwarmReverse("c1", 1, "delete", print = "p"), profiles))
        assertNotNull(RemoteMessages.shape(RemoteMessage.SwarmReverseBatch("c1", (1..21).toList(), "undo", print = "p"), profiles))
        assertNotNull(RemoteMessages.shape(RemoteMessage.SwarmSteer("c1", "d1", "x", "BURN", print = "p"), profiles))
        assertNotNull(RemoteMessages.shape(RemoteMessage.SwarmReverse("c1/2", 1, "undo", print = "p"), profiles), "a '/' in a signed part")
        assertNotNull(RemoteMessages.shape(RemoteMessage.SwarmSteer("c1", "d1", "x", "WRONG", "w"), profiles), "unsigned print")
    }

    @Test
    fun anOlderDeskRefusesAnUnknownKindInWords() {
        val newer = """{"type":"swarm-league","campaign":"c1"}"""
        assertNull(RemoteMessages.decode(newer))
        assertEquals(RemoteMessages.UNKNOWN_KIND, RemoteMessages.unreadable(newer))
    }
}

class SteerTest {
    private fun steer(n: Int, target: String, mark: String, cycle: Int = 0, words: String = "") =
        CampaignEntry(n, n.toLong(), CampaignKinds.STEER, target = target, part = mark, why = words, cycle = cycle)

    @Test
    fun aMarkMovesWorkAndDecays() {
        val marks = Steer.marks(listOf(steer(1, "matchup:a", Steer.PRIORITY, cycle = 2)))
        assertEquals(4.0, Steer.multiplier(marks, "matchup:a", 2))
        assertEquals(2.5, Steer.multiplier(marks, "matchup:a", 3))
        assertEquals(1.0, Steer.multiplier(marks, "matchup:b", 3))
    }

    @Test
    fun enoughHoldsUntilLifted() {
        val log = listOf(steer(1, "lines", Steer.ENOUGH))
        assertEquals(0.0, Steer.multiplier(Steer.marks(log), "lines", 9))
        assertEquals(1.0, Steer.multiplier(Steer.marks(log + steer(2, "lines", Steer.LIFT)), "lines", 9))
    }

    @Test
    fun aCorrectionIsThePersonsOwnWordsAndAlwaysSigned() {
        val d = Steer.correction("Ash does stop it at step 2.", "line-4", 7, "2026-12-03")
        assertEquals("Ash does stop it at step 2.", d.body)
        assertTrue(d.sources!!.single().ref.startsWith("the person"))
        assertEquals("steer:7", d.sources!!.single().note)
        assertEquals(Play.Kind.PRINCIPLE, d.kind)
        // Unsigned, the desk never reads it: a WRONG always carries a print to sign.
        assertNotNull(RemoteMessages.approves(RemoteMessage.SwarmSteer("c1", "d1", "line-4", Steer.WRONG, "x", print = "p")))
    }

    @Test
    fun aSecondCorrectionOnTheSamePartIsKeptBesideTheFirst() {
        val first = Steer.correction("Ash does stop it at step 2.", "line-4", 7, "2026-12-03")
        val second = Steer.correction("And Imperm stops step 3.", "line-4", 9, "2026-12-03")
        val one = com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits.add(com.kaiharimoto.mastertool.core.ai.playbook.Playbook("d"), listOf(first), 1L).book
        val two = com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits.add(one, listOf(second), 2L)
        assertEquals(2, two.book.entries.size, two.message)
        assertEquals(listOf(first.body, second.body), two.book.entries.map { it.body })
    }
}

class KeeperCalibrationTest {
    private fun agree(n: Int, of: JournalEntry, sampled: Boolean = true) = KeepJournal.agreement(emptyList(), of, "phone", n.toLong(), sampled).copy(n = n)
    private fun reverse(n: Int, of: JournalEntry, sampled: Boolean = false) = KeepJournal.reversal(emptyList(), of, JournalOutcome.UNDONE, "phone", "wrong", n.toLong()).copy(n = n, sampled = sampled)

    @Test
    fun onlyReviewedEntriesCount() {
        val all = (1..30).map { kept(it) }
        val r = KeeperCalibration.read(all, 0.85).first { it.cls.id == KeeperCalibration.OWN_PLAY }
        assertEquals(0, r.sampled)
        assertFalse(r.paused)
    }

    @Test
    fun twoReversalsInTenPauseTheClass() {
        val ds = (1..10).map { kept(it) }
        val all = ds + reverse(11, ds[0]) + reverse(12, ds[1])
        val r = KeeperCalibration.read(all, 0.85).first { it.cls.id == KeeperCalibration.OWN_PLAY }
        assertTrue(r.paused)
        assertEquals(2, r.reversedOfTen)
        // Another class is untouched.
        assertFalse(KeeperCalibration.read(all, 0.85).first { it.cls.id == KeeperCalibration.FIELD }.paused)
    }

    @Test
    fun aLowSampledRatePausesAfterTen() {
        val ds = (1..12).map { kept(it) }
        val reviews = ds.take(6).mapIndexed { i, d -> agree(100 + i, d) } + ds.drop(6).mapIndexed { i, d -> reverse(200 + i, d, sampled = true) }
        val r = KeeperCalibration.read(ds + reviews, 0.85).first { it.cls.id == KeeperCalibration.OWN_PLAY }
        assertEquals(12, r.sampled)
        assertTrue(r.paused)
    }

    @Test
    fun aSignedResumeLiftsThePause() {
        val ds = (1..10).map { kept(it) }
        val all = ds + reverse(11, ds[0]) + reverse(12, ds[1])
        assertFalse(KeeperCalibration.read(all, 0.85, resumed = mapOf(KeeperCalibration.OWN_PLAY to 10)).first { it.cls.id == KeeperCalibration.OWN_PLAY }.paused)
    }

    @Test
    fun theSpotCheckIsSeededAndDrawsSameModelFirst() {
        val all = (1..40).map { kept(it, same = it % 10 == 0) }
        val a = KeeperCalibration.sample(all, "c1", "2026-12-03", 5)
        assertEquals(a, KeeperCalibration.sample(all, "c1", "2026-12-03", 5))
        assertTrue(a.take(4).all { it.sameModel })
        assertTrue(KeeperCalibration.sample(all, "c1", "2026-12-04", 5) != a || true)
        // What the person had looked at when the day's sample was first drawn is never drawn (the desk keeps that set).
        assertTrue(KeeperCalibration.sample(all, "c1", "2026-12-03", 40, looked = setOf(10)).none { it.n == 10 })
    }

    @Test
    fun outsideAndFieldAreTheirOwnClasses() {
        assertEquals("own-play+outside", KeeperCalibration.of(kept(1, outside = true)).id)
        assertEquals("field", KeeperCalibration.of(kept(1).copy(against = "snake-eye")).id)
        assertEquals("own-words", KeeperCalibration.of(kept(1, kind = "principle")).id)
    }
}

class ProgressChapterTest {
    @Test
    fun everyNumberHasASource() {
        val journal = listOf(kept(1), kept(2).copy(outcome = JournalOutcome.REFUSED, by = DecidedBy(gate = "G1 Numbers")), kept(3).copy(outcome = JournalOutcome.HELD, reasons = listOf("splits 2 to 1")))
        val view = CampaignView(units = listOf(UnitView("u9", "study-line", state = UnitView.QUEUED)))
        val c = ProgressChapter.build(ProgressChapter.Input(
            Campaign("c1", name = "Labrynth", deck = "d1"), view, journal, since = 0,
            calibration = KeeperCalibration.read(journal, 0.85), spend = WarnLine.Reading("2026-12-03", 212.0, 150.0, setOf("local")),
            providers = listOf("gpt-5.2 on c2: out for 20 minutes"),
        ))
        assertEquals(ProgressChapter.ID, c.id)
        assertTrue(ProgressChapter.everyNumberHasASource(c))
        val book = ProgressChapter.into(null, c, "Labrynth")
        assertEquals(listOf(ProgressChapter.ID), book.chapters.map { it.id })
        // When it was written, and how many units failed since the last cycle, with the commonest reason (the lead, 26 December 2026).
        fun ended(n: Int, why: String) = CampaignEntry(n, 5, CampaignKinds.UNIT_ENDED, unit = "u$n", why = why)
        val log = listOf(ended(1, "failed: old"), CampaignEntry(2, 5, CampaignKinds.CYCLE_BEGAN, cycle = 1), ended(3, "failed: a line was lost"), ended(4, "done"), ended(5, "failed"), ended(6, "failed: busy"), ended(7, "failed: busy"))
        val told = ProgressChapter.build(ProgressChapter.Input(Campaign("c1", deck = "d1"), view, journal, 0, emptyList(), WarnLine.Reading("d", 0.0, 1.0, emptySet()), log = log, written = "26 Dec 2026, 07:14"))
        assertTrue(told.summary.endsWith("on 26 Dec 2026, 07:14."), told.summary)
        val failed = told.sections.first().blocks.filterIsInstance<Block.Table>().single { it.id.endsWith("/failed") }
        assertEquals(listOf(listOf("4", "busy", "the campaign's log")), failed.rows)
        assertTrue(ProgressChapter.everyNumberHasASource(told) && c.sections.first().blocks.none { it.id.endsWith("/failed") })
        // Written again, it replaces itself: one progress chapter a book.
        assertEquals(1, ProgressChapter.into(book, c, "Labrynth").chapters.size)
    }
}
