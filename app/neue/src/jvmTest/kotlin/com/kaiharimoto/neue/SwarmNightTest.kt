package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import com.sun.net.httpserver.HttpServer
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
import kotlin.test.assertTrue

/** What a campaign's night can meet: an account with nothing left, a Pause while a model is asked, an app cut off (B483, B484, B487). */
class SwarmNightTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A campaign over one made-up provider with no credit left. */
    private inner class Bed(private val asks: (Bed) -> Unit = {}) : AutoCloseable {
        val asked = AtomicInteger()
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { ex ->
                asked.incrementAndGet()
                ex.requestBody.readBytes()
                asks(this@Bed)
                ex.sendResponseHeaders(402, -1)
                ex.close()
            }
            start()
        }
        val h = TestHolders.make(scope)
        val deck = "deck-night-" + UUID.randomUUID().toString().take(6)
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Night", deck = deck, made = 1, desk = h.swarm.campaigns.deskId, profile = h.swarm.unitProfile(deck), failover = listOf("worker", "keeper").associateWith { listOf(RouteStep("m")) }).sanitised()
        val log get() = h.swarm.campaigns.log(c.id)

        init {
            runBlocking { h.deps.deckRepository.save(deck, "Night", Deck(emptyList(), emptyList(), emptyList())) }
            val m = AiConnection("m", "custom", model = "scripted", baseUrl = "http://127.0.0.1:${server.address.port}/v1")
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true, connections = listOf(m), active = "m")) }
            h.swarm.campaigns.save(c)
            line(1, CampaignKinds.MADE)
        }

        fun line(n: Int, kind: String, unit: String = "") =
            h.swarm.campaigns.append(c.id) { CampaignEntry(n, n.toLong(), kind, unit = unit, unitKind = if (unit.isEmpty()) "" else SwarmScheduler.STUDY_LINE, part = "lines", draft = unit) }

        fun count(kind: String) = log.count { it.kind == kind }

        /** One step of its loop, and whatever it began to its end. */
        suspend fun step() {
            val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            h.swarm.campaigns.tick(work, c, h.swarm.campaigns.view(c.id))
            withTimeout(60_000) { while (work.coroutineContext.job.children.any { it.isActive }) delay(20) }
            work.coroutineContext.job.cancelAndJoin()
        }

        override fun close() = server.stop(0)
    }

    @Test
    fun anAccountWithNothingLeftIsOutAtOnce() = runBlocking {
        Bed().use { b ->
            b.step()
            assertTrue(b.count(CampaignKinds.HANDOVER) > 0, b.log.toString())
            assertEquals(0, b.count(CampaignKinds.UNIT_ENDED), b.log.toString())
            assertEquals(0, b.h.swarm.campaigns.view(b.c.id).running.size)
            val asked = b.asked.get()
            b.step()
            assertEquals(asked, b.asked.get(), "it is out, so nobody asks it")
        }
    }

    @Test
    fun pausedWhileThePlannerIsAskedItBeginsNothing() = runBlocking {
        Bed(asks = { it.h.swarm.campaigns.pause(it.c.id) }).use { b ->
            b.step()
            assertTrue(b.asked.get() > 0)
            assertEquals(0, b.count(CampaignKinds.UNIT_QUEUED) + b.count(CampaignKinds.UNIT_BEGAN), b.log.toString())
        }
    }

    @Test
    fun aUnitCutOffInAPausedCampaignIsTakenUpByGoOn() = runBlocking {
        Bed().use { b ->
            b.line(2, CampaignKinds.UNIT_QUEUED, "u-cut")
            b.line(3, CampaignKinds.UNIT_BEGAN, "u-cut")
            b.line(4, CampaignKinds.PAUSED)
            b.h.swarm.campaigns.resume(b.c.id)
            val again = b.log.filter { it.why == "the app restarted" }
            b.h.swarm.campaigns.stop(b.c.id)
            assertEquals(listOf("u-cut"), again.map { it.unit })
        }
    }
}
