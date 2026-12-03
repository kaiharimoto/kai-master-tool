package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The X.1–X.3 review's hardening: the book never written over, and the loop's decisions (`CampaignDecisions`). */
class HardeningTest {
    private val chapter = GuideBook.Chapter(ProgressChapter.ID, "Progress", "", listOf(GuideBook.Section("${ProgressChapter.ID}/s", "S", listOf(Block.Text("kept", id = "${ProgressChapter.ID}/s/t")))))
    private fun put(b: GuideBook?) = ProgressChapter.into(b, chapter, "Deck")

    @Test
    fun anUnreadableBookIsLeftByteForByte() {
        // A newer build's book, or one half-written: text this build cannot read as a book.
        val stored = "{\"title\":\"Deck\",\"chapters\":[{\"id\":\"x\",\"sections\":[{\"blocks\":[{\"type\":\"a-kind-from-later\"" + "\u0000\n"
        var file: String? = stored
        val step = SwarmBook.update({ file }, { file = it }, "Deck", ::put)
        assertIs<SwarmBook.Step.Unreadable>(step)
        assertEquals(stored, file)
        assertTrue(stored.encodeToByteArray().contentEquals(file!!.encodeToByteArray()))
    }

    @Test
    fun anUnreadableBookIsLeftByteForByteByTheRegionalViewToo() {
        val stored = "not a book at all {"
        var file: String? = stored
        val regional = GuideBook.Chapter(RegionalView.ID, "Winning", "", emptyList())
        val step = SwarmBook.update({ file }, { file = it }, "Deck") { b -> RegionalView.into(b, regional, "Deck") }
        assertIs<SwarmBook.Step.Unreadable>(step)
        assertTrue(stored.encodeToByteArray().contentEquals(file!!.encodeToByteArray()))
    }

    @Test
    fun bothViewsKeepTheReservedPrefix() {
        assertTrue(RegionalView.ID.startsWith(SwarmBook.VIEW_PREFIX))
        assertTrue(ProgressChapter.ID.startsWith(SwarmBook.VIEW_PREFIX))
    }

    @Test
    fun aChapterThatHasNotChangedIsNotWritten() {
        var writes = 0
        var file: String? = null
        val write = { t: String -> writes++; file = t }
        assertIs<SwarmBook.Step.Write>(SwarmBook.update({ file }, write, "Deck", ::put))
        assertIs<SwarmBook.Step.Same>(SwarmBook.update({ file }, write, "Deck", ::put))
        assertEquals(1, writes)
        // A blank file is no book yet: the chapter starts one.
        assertIs<SwarmBook.Step.Write>(SwarmBook.place("  ", "Deck", ::put))
    }

    @Test
    fun anExportLeavesBothViewsHome() {
        val regional = GuideBook.Chapter(RegionalView.ID, "Winning", "", emptyList())
        val own = GuideBook.Chapter("ch-1", "Opening", "", emptyList())
        val book = GuideBook(title = "Deck", chapters = listOf(regional, own, chapter))
        assertEquals(listOf("ch-1"), SwarmBook.shared(book).chapters.map { it.id })
    }

    @Test
    fun aCampaignFromAnotherDeskIsPausedAndASecondInstanceRunsNone() {
        assertEquals(CampaignDecisions.AtLaunch.RUN, CampaignDecisions.atLaunch(Campaign.RUNNING, "d1", "d1", holdsLock = true))
        assertEquals(CampaignDecisions.AtLaunch.PAUSE, CampaignDecisions.atLaunch(Campaign.RUNNING, "d2", "d1", holdsLock = true))
        assertEquals(CampaignDecisions.AtLaunch.LEAVE, CampaignDecisions.atLaunch(Campaign.RUNNING, "d1", "d1", holdsLock = false))
        assertEquals(CampaignDecisions.AtLaunch.LEAVE, CampaignDecisions.atLaunch(Campaign.PAUSED, "d1", "d1", holdsLock = true))
    }

    @Test
    fun aUnitAtWorkIsNeverQueuedAgain() {
        val running = listOf(UnitView("u1", "study-line", state = UnitView.RUNNING, draft = "u1"), UnitView("u2", "study-line", state = UnitView.RUNNING, draft = "u2"))
        assertEquals(listOf("u2"), CampaignDecisions.requeue(running, setOf("u1")).map { it.unit })
    }

    @Test
    fun anOutageIsReadFromTypedSignalsNeverFromWords() {
        assertEquals(Failover.Out.KEY, CampaignDecisions.outage(CampaignDecisions.Ended(status = 401)))
        assertEquals(Failover.Out.LIMIT, CampaignDecisions.outage(CampaignDecisions.Ended(status = 429)))
        assertEquals(Failover.Out.LIMIT, CampaignDecisions.outage(CampaignDecisions.Ended(waitedMs = Failover.PATIENCE_MS)))
        // The unit's own clock running out is the unit's, never the connection's.
        assertNull(CampaignDecisions.outage(CampaignDecisions.Ended(status = 429, ownBudget = true)))
        // A model writing "rate limit", "budget" or "429" in its words is no outage.
        assertNull(CampaignDecisions.status("I checked 429 lines and the budget was spent; rate limit on summons"))
        assertEquals(429, CampaignDecisions.status("HTTP 429: too many requests"))
        assertEquals(403, CampaignDecisions.status("status: 403"))
        assertEquals(529, CampaignDecisions.status("529 Overloaded"))
    }

    @Test
    fun aFailingLoopBacksOffAndEveryStepReadsTheSwitches() {
        val tick = 30_000L
        assertEquals(tick, CampaignDecisions.backoffMs(0, tick))
        assertEquals(tick, CampaignDecisions.backoffMs(1, tick))
        assertEquals(2 * tick, CampaignDecisions.backoffMs(2, tick))
        assertEquals(CampaignDecisions.MAX_BACKOFF_MS, CampaignDecisions.backoffMs(40, tick))
        assertTrue(CampaignDecisions.mayStep(Campaign.RUNNING, heavySwarm = true, aiEnabled = true))
        assertTrue(!CampaignDecisions.mayStep(Campaign.RUNNING, heavySwarm = true, aiEnabled = false))
        assertTrue(CampaignDecisions.ends(Campaign.RUNNING, heavySwarm = false, aiEnabled = true))
        assertTrue(!CampaignDecisions.ends(Campaign.PAUSED, heavySwarm = true, aiEnabled = true))
        assertEquals(300, CampaignDecisions.why("x".repeat(1000) + "\n").length)
    }
}
