package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.swarm.SwarmCampaigns
import com.kaiharimoto.neue.ai.swarm.SwarmFiles
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import com.sun.net.httpserver.HttpServer
import java.io.File
import java.net.InetSocketAddress
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A campaign waits once too many of its drafts wait for the person, and asks no model until fewer do (kai, 25 December 2026). */
class SwarmReviewTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A campaign with [held] drafts held for the person, one waiting for the advisor and one unit queued, on a model that counts. */
    private inner class Bed(held: Int) : AutoCloseable {
        val asked = AtomicInteger()
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { ex ->
                asked.incrementAndGet()
                ex.requestBody.readBytes()
                ex.sendResponseHeaders(400, -1)
                ex.close()
            }
            start()
        }
        val h = TestHolders.make(scope)
        val deck = "deck-review-" + UUID.randomUUID().toString().take(6)
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Lanterns", deck = deck, made = 1, desk = h.swarm.campaigns.deskId, profile = h.swarm.unitProfile(deck), failover = listOf("worker", "keeper").associateWith { listOf(RouteStep("m")) }).sanitised()

        init {
            runBlocking { h.deps.deckRepository.save(deck, "Lanterns", Deck(emptyList(), emptyList(), emptyList())) }
            val m = AiConnection("m", "custom", model = "scripted", baseUrl = "http://127.0.0.1:${server.address.port}/v1")
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true, connections = listOf(m), active = "m")) }
            h.swarm.campaigns.save(c)
            h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 1, CampaignKinds.MADE) }
            for (i in 1..held) holds(i)
            h.swarm.saveDraft(draft("waits", DraftState.WAITING))
            h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 2, CampaignKinds.UNIT_QUEUED, unit = "u-before", unitKind = SwarmScheduler.STUDY_LINE, part = "lines", draft = "u-before") }
        }

        private fun draft(id: String, state: String) = Draft(
            id, campaign = c.id, unit = id, resource = "playbook:$deck", deck = deck, state = state,
            ops = listOf(DraftCodec.add(Play(id = "principle-$id", kind = Play.Kind.PRINCIPLE, title = "Lamp $id", body = "Hold the lamp for $id.", sources = listOf(Source("the made-up course, ch. 1"))))),
        )

        fun holds(i: Int) {
            h.swarm.saveDraft(draft("d$i", DraftState.HELD))
            val e = JournalEntry(i, 5, c.id, "d$i", deck = deck, outcome = JournalOutcome.HELD, by = DecidedBy())
            SwarmFiles.append(File(h.ai.files.root, SwarmPaths.journal(c.id)), KeepJournal.line(e))
        }

        fun log(kind: String) = h.swarm.campaigns.log(c.id).count { it.kind == kind }

        /** One step of its loop, by [on], and what it began ended. */
        suspend fun step(on: SwarmCampaigns = h.swarm.campaigns) {
            val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            on.tick(work, c, on.view(c.id))
            withTimeout(30_000) { while (work.coroutineContext.job.children.any { it.isActive } && asked.get() == 0) delay(20) }
            work.coroutineContext.job.cancelAndJoin()
        }

        override fun close() = server.stop(0)
    }

    @Test
    fun atTwentyItAsksNoModelAndSaysWhatItWaitsFor() = runBlocking {
        Bed(ForReview.MOST).use { b ->
            b.h.neue.note = null
            b.step()
            assertEquals(0, b.asked.get(), "no planner, advisor or unit")
            assertEquals(listOf("u-before"), b.h.swarm.campaigns.view(b.c.id).queued.filter { it.kind != SwarmScheduler.CHECK }.map { it.unit })
            assertEquals(DraftState.AWAITING_KEEPER, b.h.swarm.draft(b.c.id, "waits")!!.state, b.h.swarm.journal(b.c.id).last().toString())
            assertEquals(Campaign.RUNNING, b.h.swarm.campaigns.view(b.c.id).state, "no pause of the person's")
            assertTrue("Waiting for you: 20 drafts to review" in assertNotNull(b.h.neue.note).message, b.h.neue.note?.message)
            assertEquals("Waiting for you: 20 drafts to review", b.h.swarm.feed().campaigns.single { it.id == b.c.id }.review)
            // Told once, by the next steps and after a restart too.
            b.h.neue.note = null
            b.step()
            b.step(SwarmCampaigns(b.h.swarm, b.h.ai))
            assertNull(b.h.neue.note)
            assertEquals(1, b.log(CampaignKinds.REVIEW_WAITS))
            assertEquals(0, b.asked.get())
            // One undone, and it goes on by itself.
            assertEquals("Undone.", b.h.swarm.reverse(b.c.id, 1, JournalOutcome.UNDONE, DecidedBy.DESK, "not this one"))
            b.step()
            assertTrue(b.asked.get() > 0, "it goes on")
            assertEquals(1, b.log(CampaignKinds.REVIEW_OVER))
            assertEquals("", b.h.swarm.feed().campaigns.single { it.id == b.c.id }.review)
        }
    }

    @Test
    fun atNineteenItWorksOn() = runBlocking {
        Bed(ForReview.MOST - 1).use { b ->
            b.step()
            assertTrue(b.asked.get() > 0)
            assertEquals(0, b.log(CampaignKinds.REVIEW_WAITS))
        }
    }

    /** One held whose deck was deleted meanwhile (B1353): kept, it began that deck's playbook again. */
    @Test
    fun oneOfADeckThatIsGoneIsNotKept() = runBlocking {
        Bed(1).use { b ->
            b.h.deps.deckRepository.delete(b.deck)
            val said = b.h.swarm.reverse(b.c.id, 1, JournalOutcome.KEPT, DecidedBy.DESK, "this one")
            assertEquals("Not kept: its deck is not in the library any more. The draft stays as it is.", said)
            assertEquals(DraftState.HELD, b.h.swarm.draft(b.c.id, "d1")!!.state)
        }
    }

    @Test
    fun oneThePersonKeepsLandsWhileItWaits() = runBlocking {
        Bed(ForReview.MOST).use { b ->
            b.step()
            val said = b.h.swarm.reverse(b.c.id, 2, JournalOutcome.KEPT, DecidedBy.DESK, "this one")
            assertEquals(ForReview.MOST - 1, ForReview.held(b.h.swarm.draftsOf(b.c.id)), said)
            assertEquals(0, b.asked.get(), "a Keep of the person's asks nobody")
        }
    }
}
