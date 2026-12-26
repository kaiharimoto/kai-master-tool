package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.crew.CrewFailure
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertFalse
import com.kaiharimoto.mastertool.core.ai.swarm.keep.WaitFor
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
        val step = SwarmBook.update({ file }, { file = it }, "Deck", put = ::put)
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
        assertIs<SwarmBook.Step.Write>(SwarmBook.update({ file }, write, "Deck", put = ::put))
        assertIs<SwarmBook.Step.Same>(SwarmBook.update({ file }, write, "Deck", put = ::put))
        assertEquals(1, writes)
        // A blank file is no book yet: the chapter starts one.
        assertIs<SwarmBook.Step.Write>(SwarmBook.place("  ", "Deck", put = ::put))
    }

    @Test
    fun aPersonsChapterWhoseIdStartsLikeTheSwarmsIsExported() {
        // A chapter titled "Swarm of Scarabs loops" has the id swarm-of-scarabs-loops: the person's, and exported.
        val theirs = GuideBook.Chapter(GuideBook.slug("Swarm of Scarabs loops"), "Swarm of Scarabs loops", "", emptyList())
        assertTrue(theirs.id.startsWith(SwarmBook.VIEW_PREFIX))
        val book = GuideBook(title = "Deck", chapters = listOf(GuideBook.Chapter("opening", "Opening", "", emptyList()), theirs, chapter))
        assertEquals(listOf("opening", theirs.id), SwarmBook.shared(book).chapters.map { it.id })
    }

    @Test
    fun aPersonsChapterThatBeginsWithSwarmIsTheirsEverywhere() {
        // B419: by the prefix alone it was left out of the PDF, the slides and the pages, and could not be edited.
        assertEquals(setOf(RegionalView.ID, ProgressChapter.ID), GuideBook.VIEWS)
        val section = GuideBook.Section("s", "S", listOf(Block.Text("Words.")))
        val titles = listOf("Swarm of Herons", "Swarm progress", "Swarm regional", "Swarm")
        val book = GuideBook(title = "Deck", chapters = titles.map { GuideBook.Chapter("", it, "", listOf(section)) }).withIds()
        assertTrue(book.chapters.none { GuideBook.isView(it) }, book.chapters.toString())
        assertEquals(titles, GuideBook.forExport(book).chapters.map { it.title })
        for (id in SwarmBook.VIEWS) assertTrue(GuideBook.isView(GuideBook.Chapter(id, "Theirs", "", listOf(section))))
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
        val now = 10_000_000L
        fun ended(why: String, busySince: Long? = null, own: Boolean = false) = CampaignDecisions.ended(why, own, busySince, now)
        // Each backend's own words, as the crew keeps them with the backend's typed flags (CrewFailure).
        val anthropicKey = CrewFailure.word("Anthropic did not accept the key: invalid x-api-key", auth = true, retryable = false)
        val anthropicBusy = CrewFailure.word("Anthropic is rate-limiting this key; try again in a moment.", auth = false, retryable = true)
        val anthropic429 = "Anthropic answered 429: rate_limit_error"
        val openAi = CrewFailure.word("HTTP 429: Rate limit reached for requests", auth = false, retryable = true)
        val openAiKey = CrewFailure.word("HTTP 401: Incorrect API key provided", auth = true, retryable = false)
        val claudeCode = CrewFailure.word("Invalid API key · Please run /login", auth = true, retryable = false)
        val codex = CrewFailure.word("stream error: 401 Unauthorized", auth = true, retryable = false)
        listOf(anthropicKey, openAiKey, claudeCode, codex).forEach { assertEquals(Failover.Out.KEY, CampaignDecisions.outage(ended(it)), it) }
        assertEquals(429, CampaignDecisions.status(anthropic429))
        assertEquals(429, CampaignDecisions.status("HTTP 429: too many requests"))
        assertEquals(403, CampaignDecisions.status("status: 403"))
        assertEquals(529, CampaignDecisions.status("529 Overloaded"))
        // Busy is waited out first: the unit goes back in the queue on the same connection until the patience is spent.
        listOf(anthropicBusy, anthropic429, openAi).forEach { why ->
            assertNull(CampaignDecisions.outage(ended(why, busySince = now)), why)
            assertTrue(CampaignDecisions.retryLater(ended(why, busySince = now)), why)
            assertEquals(Failover.Out.LIMIT, CampaignDecisions.outage(ended(why, busySince = now - Failover.PATIENCE_MS)), why)
        }
        // Nothing left to pay with is waited out by nobody: the unit moves at once (B483).
        val empty = "The provider answered 402: There is no credit left."
        assertEquals(Failover.Out.SPENT, CampaignDecisions.outage(ended(empty)))
        assertFalse(CampaignDecisions.retryLater(ended(empty)) || CampaignDecisions.pauses(empty))
        assertNull(CampaignDecisions.outage(ended(empty, own = true)))
        // The unit's own clock running out is the unit's, never the connection's.
        assertNull(CampaignDecisions.outage(ended(anthropic429, busySince = 0, own = true)))
        // A model writing "rate limit", "budget" or "429" in its words is no outage.
        assertNull(CampaignDecisions.status("I checked 429 lines and the budget was spent; rate limit on summons"))
        assertNull(CampaignDecisions.outage(ended("I checked 429 lines; my rate limit of summons is spent")))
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

    @Test
    fun aBookTheStoreCouldNotReadIsNeverWrittenOver() {
        // The file is there but gave no text (an IO error): unreadable, never a fresh book over it.
        assertIs<SwarmBook.Step.Unreadable>(SwarmBook.place(null, "Deck", exists = true, put = ::put))
        // A book with a field this build does not know (a newer build's): left as it is, its fields never dropped.
        val newer = GuideBook.write(GuideBook(title = "Deck")).replaceFirst("{", "{\"fromLater\":1,")
        assertIs<SwarmBook.Step.Unreadable>(SwarmBook.place(newer, "Deck", put = ::put))
        // The same inside a block: a word, a list's item or a table's cell a newer build added (B99).
        val within = """{"title":"Deck","chapters":[{"id":"one","title":"One","sections":[{"id":"s","title":"S","blocks":[<>]}]}]}"""
        val inside = within.replace("<>", """{"type":"text","text":"Words","fromLater":true}""")
        assertIs<SwarmBook.Step.Unreadable>(SwarmBook.place(inside, "Deck", put = ::put))
        // A whole block of a kind this build does not know is kept as it came, so the chapter is written beside it.
        val kind = within.replace("<>", """{"type":"later-kind","fromLater":true}""")
        assertContains(assertIs<SwarmBook.Step.Write>(SwarmBook.place(kind, "Deck", put = ::put)).text, "fromLater")
        // Missing is no book yet: the chapter starts one.
        assertIs<SwarmBook.Step.Write>(SwarmBook.place(null, "Deck", exists = false, put = ::put))
    }

    @Test
    fun aWaitingDraftIsJudgedAgainOnlyOnceWhatItWaitedOnChanged() {
        val now = 1_000_000L
        assertFalse(WaitFor.ready(WaitFor.ENGINE, now, now, engineBusy = true, claimBusy = false, sitting = false))
        assertTrue(WaitFor.ready(WaitFor.ENGINE, now, now, engineBusy = false, claimBusy = false, sitting = false))
        assertFalse(WaitFor.ready(WaitFor.CLAIM, now, now, engineBusy = false, claimBusy = true, sitting = false))
        assertFalse(WaitFor.ready(WaitFor.SITTING, now, now, engineBusy = false, claimBusy = false, sitting = true))
        assertFalse(WaitFor.ready(WaitFor.READ, now, now + 60_000, engineBusy = false, claimBusy = false, sitting = false))
        assertTrue(WaitFor.ready(WaitFor.READ, now, now + WaitFor.RETRY_MS, engineBusy = false, claimBusy = false, sitting = false))
    }

    @Test
    fun aUnitThatCouldNeverRunPausesItsCampaign() {
        assertTrue(CampaignDecisions.pauses(CampaignDecisions.COULD_NOT_START + ": the profile refused it."))
        assertTrue(CampaignDecisions.pauses("HTTP 404: model not found"))
        assertTrue(CampaignDecisions.pauses("Anthropic answered 400: invalid_request_error"))
        assertFalse(CampaignDecisions.pauses("HTTP 429: too many requests"))
        assertFalse(CampaignDecisions.pauses("I found 404 lines that could not start the combo"))
    }
}
