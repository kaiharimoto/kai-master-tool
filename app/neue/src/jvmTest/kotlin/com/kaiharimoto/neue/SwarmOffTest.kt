package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.ai.swarm.measure.SealedExam
import com.kaiharimoto.mastertool.core.ai.swarm.measure.ThreeWay
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.neue.ai.swarm.SwarmFiles
import com.kaiharimoto.neue.ai.swarm.supervisedChild
import java.io.File
import java.nio.file.Files
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.delay
import kotlinx.coroutines.supervisorScope
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Heavy Swarm on the real app (the X.5 review): three-way drafting and the weekly exam are switched off this release and leave
 * no trace; a sitting of the deck's exam holds the swarm's writes; a torn journal line never swallows the next.
 */
class SwarmOffTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun on(h: NeueHolders) = h.neue.update { it.copy(ai = it.ai.copy(heavySwarm = true)) }

    private fun campaign(h: NeueHolders, deck: String): Campaign {
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Test", deck = deck, made = 1, desk = h.swarm.campaigns.deskId).sanitised()
        h.swarm.campaigns.save(c)
        h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 1, CampaignKinds.MADE) }
        return c
    }

    @Test
    fun threeWayAndTheExamAreOffAndLeaveNoTrace() = runBlocking {
        assertFalse(ThreeWay.ENABLED)
        assertFalse(SealedExam.ENABLED)
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-off")
        // The exam: never due, never holding writers, nothing logged.
        assertFalse(h.swarm.campaigns.measures.exam(c))
        assertTrue(h.swarm.campaigns.log(c.id).none { it.kind == CampaignKinds.EXAM_SAT || it.kind == "exam-hold" })
        // Three ways: drafts handed to it are judged one at a time by the ordinary path, and no merge is asked for.
        val ids = (1..3).map { k -> Draft("u1-$k", campaign = c.id, unit = "u1", resource = "playbook:deck-off", deck = "deck-off", state = DraftState.WAITING).also(h.swarm::saveDraft).id }
        assertFalse(h.swarm.judgeThree(c.id, ids, "brief"))
        // A matchup that matters goes through the ordinary single unit.
        assertFalse(ThreeWay.wanted("PRIORITY", 0.5, heldBySingle = true))
        // No feed row or card speaks of either.
        val feed = h.swarm.feed()
        val words = (feed.campaigns.map { it.toString() } + feed.journal.map { it.toString() }).joinToString(" ").lowercase()
        assertFalse("exam" in words || "three ways" in words || "three drafts" in words, words)
    }

    @Test
    fun aSittingOfTheDecksExamHoldsTheSwarmsWrites() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-sit")
        val d = Draft("d1", campaign = c.id, unit = "u1", resource = "playbook:deck-sit", deck = "deck-sit", state = DraftState.HELD)
        assertTrue(h.swarm.journal(c.id).isEmpty())
        h.swarm.saveDraft(d)
        val held = JournalEntry(1, 5, c.id, "d1", deck = "deck-sit", outcome = JournalOutcome.HELD, by = DecidedBy(keepers = listOf(Who("a", "openai", "g"))))
        SwarmFiles.append(File(h.ai.files.root, SwarmPaths.journal(c.id)), KeepJournal.line(held))
        h.ai.exams.sittingDeck = "deck-sit"
        try {
            assertTrue(h.ai.exams.sitsOn("deck-sit"))
            assertTrue(h.swarm.sitting("deck-sit"))
            val said = h.swarm.reverse(c.id, 1, JournalOutcome.KEPT, DecidedBy.DESK, "keep it")
            assertTrue("exam is sitting" in said, said)
            assertEquals(1, h.swarm.journal(c.id).size, "nothing written while it sits")
            assertTrue("exam is sitting" in h.swarm.runStudyLine("deck-sit", ""))
        } finally {
            h.ai.exams.sittingDeck = null
        }
    }

    @Test
    fun aTornLineNeverSwallowsTheNextAppend() {
        val f = File(Files.createTempDirectory("swarm").toFile(), "log.jsonl")
        f.writeText(CampaignLog.line(CampaignEntry(1, 1, CampaignKinds.MADE)) + "{\"n\":2,\"at\":2,\"ki")
        SwarmFiles.append(f, CampaignLog.line(CampaignEntry(3, 3, CampaignKinds.PAUSED)))
        assertEquals(listOf(1, 3), CampaignLog.read(f.readText()).map { it.n })
    }
}

/** The X.1–X.3 review's probes on the desk, each turned to assert the right behaviour. */
class SwarmDeskProbeTest {
    @Test
    fun theDeskLockIsTakenAgainInTheSameProcessWithoutThrowing() {
        val f = File(Files.createTempDirectory("desk").toFile(), "desk.lock")
        assertTrue(SwarmFiles.lockDesk(f))
        assertTrue(SwarmFiles.lockDesk(f), "the same hold, not a second tryLock")
    }

    @Test
    fun aFailingChildNeverEndsTheLoopOrItsSiblings() = runBlocking {
        var sibling = "running"
        var failed: String? = null
        var ticks = 0
        withTimeout(5_000) {
            supervisorScope {
                val scope = this
                val s = scope.supervisedChild({ failed = it.message }) { delay(300); sibling = "finished" }
                scope.supervisedChild({ failed = it.message }) { delay(10); error("judge threw after the unit") }
                while (ticks < 5) {
                    ticks++
                    delay(100)
                }
                s.join()
            }
        }
        assertEquals("judge threw after the unit", failed)
        assertEquals("finished", sibling)
        assertEquals(5, ticks, "the loop went on")
    }
}
