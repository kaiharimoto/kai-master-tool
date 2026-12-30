package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.Failover
import com.kaiharimoto.mastertool.core.ai.swarm.PlanAdmit
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.shutDown
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What a campaign's night can meet: an account with nothing left, a Pause while a model is asked, an app cut off (B483 to B487). */
class SwarmNightTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A campaign over one made-up provider with no credit left, or none once it was [planned]; [second], one after it that answers. */
    private inner class Bed(second: Boolean = false, private val planned: Boolean = false, private val status: Int = 402, private val units: (Bed) -> Unit = {}, private val asks: (Bed) -> Unit = {}) : AutoCloseable {
        val asked = AtomicInteger()

        /** "Nothing more.", after a moment. */
        private fun nothing(ex: HttpExchange) {
            Thread.sleep(300)
            ex.responseHeaders.add("Content-Type", "text/event-stream")
            ex.sendResponseHeaders(200, 0)
            ex.responseBody.bufferedWriter().use {
                it.write("data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Nothing more.\"},\"finish_reason\":null}]}\n\n")
                it.write("data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2}}\n\ndata: [DONE]\n\n")
            }
        }

        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { ex ->
                asked.incrementAndGet()
                val body = ex.requestBody.readBytes().decodeToString()
                asks(this@Bed)
                if (planned && PlanAdmit.TOOL in body) return@createContext nothing(ex)
                ex.sendResponseHeaders(status, -1)
                ex.close()
            }
            createContext("/second/") { ex ->
                val body = ex.requestBody.readBytes().decodeToString()
                if (PlanAdmit.TOOL !in body) units(this@Bed)
                nothing(ex)
            }
            start()
        }
        val h = TestHolders.make(scope)
        val deck = "deck-night-" + UUID.randomUUID().toString().take(6)
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Night", deck = deck, made = 1, desk = h.swarm.campaigns.deskId, profile = h.swarm.unitProfile(deck), failover = listOf("worker", "keeper").associateWith { listOfNotNull(RouteStep("m"), RouteStep("n").takeIf { second }) }).sanitised()
        val log get() = h.swarm.campaigns.log(c.id)

        init {
            runBlocking { h.deps.deckRepository.save(deck, "Night", Deck(emptyList(), emptyList(), emptyList())) }
            val m = AiConnection("m", "custom", model = "scripted", baseUrl = "http://127.0.0.1:${server.address.port}/v1")
            val n = m.copy(id = "n", baseUrl = "http://127.0.0.1:${server.address.port}/second/v1")
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true, connections = listOfNotNull(m, n.takeIf { second }), active = "m")) }
            h.swarm.campaigns.save(c)
            line(1, CampaignKinds.MADE)
        }

        fun line(n: Int, kind: String, unit: String = "") =
            h.swarm.campaigns.append(c.id) { CampaignEntry(n, n.toLong(), kind, unit = unit, unitKind = if (unit.isEmpty()) "" else SwarmScheduler.STUDY_LINE, part = "lines", draft = unit) }

        /** [connection] out for an hour, as after an answer of its own that says [why]. */
        fun outFor(connection: String, why: Failover.Out) {
            val all = h.swarm.campaigns
            val of = Class.forName(all.javaClass.name + "\$OutFor").declaredConstructors.first { it.parameterCount == 2 }.apply { isAccessible = true }
            @Suppress("UNCHECKED_CAST")
            (all.javaClass.getDeclaredField("outUntil").apply { isAccessible = true }.get(all) as MutableMap<String, Any>)[connection] = of.newInstance(System.currentTimeMillis() + 3_600_000, why)
        }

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
        Bed(planned = true).use { b ->
            b.step()
            assertTrue(b.count(CampaignKinds.HANDOVER) > 0, b.log.toString())
            assertEquals(0, b.count(CampaignKinds.UNIT_ENDED), b.log.toString())
            assertEquals(0, b.h.swarm.campaigns.view(b.c.id).running.size)
            val asked = b.asked.get()
            b.step()
            assertEquals(asked, b.asked.get(), "it is out, so nobody asks it")
        }
    }

    /** One connection has not the model a unit asks for: another does the work, and nothing is paused (B1378); with none left it is. */
    @Test
    fun aMissingModelPausesNothingWhileAnotherConnectionStands() = runBlocking {
        Bed(second = true, planned = true, status = 404).use { b ->
            b.step()
            b.step()
            val over = b.log.filter { it.kind == CampaignKinds.HANDOVER }
            assertTrue(over.isNotEmpty() && over.all { it.connection == "m" && it.why.startsWith("it refused what a unit asks of it: ") }, b.log.toString())
            assertTrue(b.log.any { it.kind == CampaignKinds.UNIT_BEGAN && it.connection == "n" }, b.log.toString())
            assertEquals(Campaign.RUNNING, b.h.swarm.campaigns.view(b.c.id).state)
        }
        Bed(planned = true, status = 404).use { b ->
            b.step()
            assertEquals(Campaign.PAUSED, b.h.swarm.campaigns.view(b.c.id).state, b.log.toString())
            val told = b.h.neue.note?.message.orEmpty()
            assertTrue(told.startsWith("Night is paused, since no connection is left for its work: scripted refused it (") && "404" in told, told)
        }
    }

    /** A unit every connection has refused pauses its campaign, however long ago the first of them did. */
    @Test
    fun aUnitEveryConnectionRefusedIsNotTriedRoundAndRound() = runBlocking {
        for (goneOn in listOf(false, true)) Bed(second = true, planned = true, status = 404).use { b ->
            b.line(2, CampaignKinds.UNIT_QUEUED, "u1")
            b.line(3, CampaignKinds.UNIT_BEGAN, "u1")
            b.h.swarm.campaigns.append(b.c.id) { CampaignEntry(4, 4, CampaignKinds.HANDOVER, unit = "u1", connection = "n", why = Failover.Out.REFUSED.words + ": HTTP 404") }
            b.line(5, CampaignKinds.REQUEUED, "u1")
            if (goneOn) b.line(6, CampaignKinds.RESUMED)
            b.step()
            assertTrue(b.log.any { it.kind == CampaignKinds.UNIT_BEGAN && it.unit == "u1" && it.connection == "m" }, b.log.toString())
            assertEquals(if (goneOn) Campaign.RUNNING else Campaign.PAUSED, b.h.swarm.campaigns.view(b.c.id).state, b.log.toString())
        }
    }

    /**
     * A unit goes on where it was not refused yet, though the one that refused it answers for others again (B1404). With no other left,
     * its connection removed meanwhile, it is offered again and the campaign paused: it never waits for one that will not come.
     */
    @Test
    fun aUnitIsNotOfferedAgainToTheOneThatRefusedIt() = runBlocking {
        for (left in listOf(true, false)) Bed(second = true, planned = true, status = 404).use { b ->
            b.line(2, CampaignKinds.UNIT_QUEUED, "u1")
            b.line(3, CampaignKinds.UNIT_BEGAN, "u1")
            b.h.swarm.campaigns.append(b.c.id) { CampaignEntry(4, 4, CampaignKinds.HANDOVER, unit = "u1", connection = "m", why = Failover.Out.REFUSED.words + ": HTTP 404") }
            b.line(5, CampaignKinds.REQUEUED, "u1")
            if (!left) b.h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections.filter { it.id != "n" })) }
            b.step()
            val began = b.log.filter { it.n > 5 && it.kind == CampaignKinds.UNIT_BEGAN && it.unit == "u1" }.map { it.connection }.toSet()
            assertEquals(setOf(if (left) "n" else "m"), began, b.log.toString())
            assertEquals(if (left) Campaign.RUNNING else Campaign.PAUSED, b.h.swarm.campaigns.view(b.c.id).state, b.log.toString())
        }
    }

    /**
     * Units that "m" refused and that wait for "n", which is out, hold no lane of what "m" can do, and none is queued beside them step
     * after step. That they wait, and why, is in the log once. Where only the person can bring "n" back they are given up, in words.
     */
    @Test
    fun whatWaitsForOneThatIsOutLeavesRoomForTheRest() = runBlocking {
        for (why in listOf(Failover.Out.LIMIT, Failover.Out.KEY)) for (stuck in listOf(0, 3, 4)) Bed(second = true, planned = true, status = 404).use { b ->
            var n = 2
            for (i in 1..stuck) {
                val u = "stuck$i"
                b.line(n++, CampaignKinds.UNIT_QUEUED, u)
                b.line(n++, CampaignKinds.UNIT_BEGAN, u)
                val at = n++
                b.h.swarm.campaigns.append(b.c.id) { CampaignEntry(at, at.toLong(), CampaignKinds.HANDOVER, unit = u, connection = "m", why = Failover.Out.REFUSED.words + ": HTTP 404") }
                b.line(n++, CampaignKinds.REQUEUED, u)
            }
            b.line(n++, CampaignKinds.UNIT_QUEUED, "fresh")
            b.outFor("n", why)
            val from = n
            b.step()
            val about = "$why, $stuck: ${b.log.filter { it.n >= from }.map { "${it.kind} ${it.unit} ${it.why.take(80)}" }}"
            assertTrue(b.log.any { it.n >= from && it.kind == CampaignKinds.UNIT_BEGAN && it.unit == "fresh" }, about)
            val view = b.h.swarm.campaigns.view(b.c.id)
            val left = view.queued.filter { it.unit.startsWith("stuck") }
            assertEquals(if (why == Failover.Out.KEY) 0 else stuck, left.size, about)
            val gaveUp = b.log.filter { it.kind == CampaignKinds.UNIT_ENDED && it.unit.startsWith("stuck") }
            assertEquals(stuck - left.size, gaveUp.size, about)
            assertTrue(gaveUp.all { it.why == Failover.nobody(listOf("scripted"), listOf("scripted" to why)) }, about)
            // Both are out now: nothing more is queued, and what is waited for is said once.
            val queued = b.count(CampaignKinds.UNIT_QUEUED)
            repeat(3) { b.step() }
            assertEquals(queued, b.count(CampaignKinds.UNIT_QUEUED), b.log.takeLast(12).toString())
            val said = b.log.filter { it.kind == CampaignKinds.BOARD && it.why.startsWith("units wait for a connection that is out: ") }.map { it.why }
            assertTrue(said.isNotEmpty() && said == said.distinct() && said.all { why.words in it }, said.toString())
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

    /** The planner's account has nothing left: the next is asked in the same cycle, and the log says why; a unit's hours are its work's. */
    @Test
    fun aPlannerWithNothingLeftIsPassedOverForTheNext() = runBlocking {
        Bed(second = true).use { b ->
            val began = System.nanoTime()
            b.step()
            val most = (System.nanoTime() - began) / 3.6e12
            val said = b.log.filter { it.why.startsWith("the planner could not be asked: ") }
            assertEquals(listOf("m"), said.map { it.connection }, b.log.toString())
            assertTrue("402" in said.single().why, said.toString())
            assertEquals(1, b.count(CampaignKinds.PLANNED), b.log.toString())
            assertEquals(setOf("n"), b.log.filter { it.kind == CampaignKinds.UNIT_BEGAN }.map { it.connection }.toSet(), "out for the units too")
            val hours = b.log.filter { it.kind == CampaignKinds.UNIT_ENDED }.mapNotNull { it.hours }
            assertTrue(hours.isNotEmpty() && hours.all { it > 0.0 && it <= most }, "$hours of $most")
        }
        Bed().use { b ->
            b.step()
            assertTrue(b.log.any { it.why.startsWith("no plan this cycle") }, b.log.toString())
            assertEquals(0, b.count(CampaignKinds.PLANNED))
        }
    }

    /** Ai turned off under a unit, or its connection removed: its work is not done, and it goes on from its draft (B1335). */
    @Test
    fun aUnitCutOffAsAiGoesOffIsQueuedAgain() = runBlocking {
        val ways = listOf<Pair<String, (Bed) -> Unit>>(
            "off" to { b -> b.h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) } },
            "removed" to { b -> b.h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections.filter { it.id != "n" })) } },
            "all stopped" to { b ->
                runBlocking(Dispatchers.Main) {
                    b.h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
                    b.h.ai.shutDown()
                    // On again before the campaign looks.
                    b.h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
                }
            },
        )
        for ((way, does) in ways) {
            val once = AtomicInteger()
            Bed(second = true, units = { if (once.getAndIncrement() == 0) does(it) else Thread.sleep(1_000) }).use { b ->
                b.step()
                val left = b.h.swarm.campaigns.view(b.c.id)
                assertEquals(0, b.count(CampaignKinds.UNIT_ENDED), "$way: ${b.log}")
                assertTrue(b.log.any { it.kind == CampaignKinds.UNIT_BEGAN } && left.running.isEmpty() && left.queued.isNotEmpty(), way)
            }
        }
    }

    /** Ai turned off and on again while a unit is begun and has no crew yet: nobody found one to stop, and it does not go on either (B1407). */
    @Test
    fun aUnitThatOnlyStartsAsAiGoesOffIsQueuedAgain() = runBlocking {
        val once = AtomicInteger()
        Bed(second = true).use { b ->
            b.h.swarm.moment = { at ->
                if (at == Swarms.Moment.UNIT_STARTS && once.getAndIncrement() == 0) runBlocking(Dispatchers.Main) {
                    b.h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
                    b.h.ai.shutDown()
                    b.h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
                }
            }
            b.step()
            assertTrue(b.log.any { it.kind == CampaignKinds.REQUEUED && it.why == "cut off: it goes on from its draft" && it.drafts.size == 1 }, b.log.toString())
        }
    }

    /** Two Go ons at once, a phone's and the desk's: what was cut off is queued again by whoever begins the loop, and by nobody else. */
    @Test
    fun manyGoOnsAtOnceTakeACutUnitUpOnce() = runBlocking {
        Bed().use { b ->
            repeat(12) { i ->
                val c = b.c.copy(id = "${b.c.id}-$i")
                val all = b.h.swarm.campaigns
                all.save(c)
                fun line(n: Int, kind: String, unit: String = "") = all.append(c.id) { CampaignEntry(n, n.toLong(), kind, unit = unit, unitKind = if (unit.isEmpty()) "" else SwarmScheduler.STUDY_LINE, part = "lines", draft = unit) }
                line(1, CampaignKinds.MADE); line(2, CampaignKinds.UNIT_QUEUED, "u-cut"); line(3, CampaignKinds.UNIT_BEGAN, "u-cut"); line(4, CampaignKinds.PAUSED)
                val ready = CountDownLatch(1)
                List(6) { thread { ready.await(); all.resume(c.id) } }.also { ready.countDown() }.forEach { it.join() }
                val again = all.log(c.id).count { it.why == "the app restarted" }
                all.stop(c.id)
                assertEquals(1, again, "campaign $i")
            }
        }
    }
}
