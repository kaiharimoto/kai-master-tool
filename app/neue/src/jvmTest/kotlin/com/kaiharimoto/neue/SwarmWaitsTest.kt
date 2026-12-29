package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.Failover
import com.kaiharimoto.mastertool.core.ai.swarm.PlanAdmit
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.UUID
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

/** A night on two connections, one out: what may go on does, what cannot ends once, and nothing is said or judged twice (B1404). */
class SwarmWaitsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** "m" and "n" answer a unit with [m] and [n]: 200 is an answer, any other a refusal. */
    private inner class Bed(@Volatile var m: Int, @Volatile var n: Int, order: List<String> = listOf("m", "n"), here: List<String> = listOf("m", "n")) : AutoCloseable {
        private fun HttpExchange.calls() {
            responseHeaders.add("Content-Type", "text/event-stream")
            sendResponseHeaders(200, 0)
            responseBody.bufferedWriter().use {
                it.write("data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"type\":\"function\",\"function\":{\"name\":\"playbook_search\",\"arguments\":\"{}\"}}]},\"finish_reason\":null}]}\n\n")
                it.write("data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"tool_calls\"}],\"usage\":{\"prompt_tokens\":1000,\"completion_tokens\":20}}\n\ndata: [DONE]\n\n")
            }
        }

        private fun HttpExchange.answers() {
            responseHeaders.add("Content-Type", "text/event-stream")
            sendResponseHeaders(200, 0)
            responseBody.bufferedWriter().use {
                it.write("data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Nothing more.\"},\"finish_reason\":null}]}\n\n")
                it.write("data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2}}\n\ndata: [DONE]\n\n")
            }
        }

        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            for ((path, says) in listOf<Pair<String, () -> Int>>("/m/" to { m }, "/n/" to { n })) createContext(path) { ex ->
                val body = ex.requestBody.readBytes().decodeToString()
                val planner = PlanAdmit.TOOL in body
                val status = if (planner) 200 else says()
                if (status == GROWN && "tool_call_id" !in body) ex.calls() else if (status == GROWN) ex.sendResponseHeaders(400, -1).also { ex.close() } else if (status == 200) ex.answers() else ex.sendResponseHeaders(status, -1).also { ex.close() }
            }
            start()
        }
        val h = TestHolders.make(scope)
        val deck = "deck-waits-" + UUID.randomUUID().toString().take(6)
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Night", deck = deck, made = 1, desk = h.swarm.campaigns.deskId, profile = h.swarm.unitProfile(deck), failover = listOf("worker", "keeper").associateWith { order.map { RouteStep(it) } }).sanitised()
        val log get() = h.swarm.campaigns.log(c.id)

        fun conn(id: String) = AiConnection(id, "custom", label = "The $id one", model = "scripted", baseUrl = "http://127.0.0.1:${server.address.port}/$id/v1")

        init {
            runBlocking { h.deps.deckRepository.save(deck, "Night", Deck(emptyList(), emptyList(), emptyList())) }
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true, connections = here.map(::conn), active = here.first())) }
            h.swarm.campaigns.save(c)
            add(CampaignKinds.MADE)
        }

        fun add(kind: String, unit: String = "", connection: String = "", why: String = "", of: String = SwarmScheduler.STUDY_LINE, target: String = "", on: Long? = null) = h.swarm.campaigns.append(c.id) { at ->
            CampaignEntry(at, on ?: at.toLong(), kind, unit = unit, unitKind = if (unit.isEmpty()) "" else of, part = if (unit.isEmpty()) "" else "lines", draft = unit, connection = connection, why = why, target = target)
        }

        /** [unit] begun, refused by [by] and queued again. */
        fun refused(unit: String, by: String = "m") {
            add(CampaignKinds.UNIT_QUEUED, unit)
            add(CampaignKinds.UNIT_BEGAN, unit)
            add(CampaignKinds.HANDOVER, unit, by, Failover.Out.REFUSED.words + ": HTTP 404")
            add(CampaignKinds.REQUEUED, unit)
        }

        @Suppress("UNCHECKED_CAST")
        private val outs = h.swarm.campaigns.let { it.javaClass.getDeclaredField("outUntil").apply { isAccessible = true }.get(it) as MutableMap<String, Any> }

        fun outFor(connection: String, why: Failover.Out) {
            val of = Class.forName(h.swarm.campaigns.javaClass.name + "\$OutFor").declaredConstructors.first { it.parameterCount == 2 }.apply { isAccessible = true }
            outs[connection] = of.newInstance(System.currentTimeMillis() + 3_600_000, why)
        }

        /** Twenty minutes gone by. */
        fun later() = outs.clear()

        fun said() = log.filter { it.kind == CampaignKinds.BOARD && it.why.startsWith("units wait for a connection that is out: ") }.map { it.why }

        fun lines(from: Int = 0) = log.filter { it.n > from }.joinToString("\n", "\n") { "${it.n} ${it.kind} ${it.unit} ${it.connection} ${it.why.take(150)}" }

        suspend fun step() {
            val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            h.swarm.campaigns.tick(work, c, h.swarm.campaigns.view(c.id))
            withTimeout(60_000) { while (work.coroutineContext.job.children.any { it.isActive }) delay(20) }
            work.coroutineContext.job.cancelAndJoin()
        }

        override fun close() = server.stop(0)
    }

    /** One unit "m" would not do waits for "n": "m" does the next one, though both are lines, the only part a deck with no field has. */
    @Test
    fun oneThatWaitsDoesNotStandTheNightStill() = runBlocking {
        for (why in listOf(Failover.Out.LIMIT, Failover.Out.PERSON)) Bed(m = 200, n = 429).use { b ->
            b.refused("u1")
            b.outFor("n", why)
            repeat(3) { b.step() }
            assertTrue(b.log.any { it.kind == CampaignKinds.UNIT_ENDED && it.unit != "u1" }, b.lines())
        }
    }

    /** What a unit wrote before it was given up is judged once, whatever comes after; and only where waiting mends nothing is it given up. */
    @Test
    fun eachMixEndsAsItShould() = runBlocking {
        for (why in Failover.Out.entries) for (wrote in listOf(false, true)) Bed(m = 200, n = 200).use { b ->
            b.refused("u1")
            val play = Play(id = "principle-1", kind = Play.Kind.PRINCIPLE, title = "Hold one", body = "Keep the lamp for their starter, whatever they open on.", sources = listOf(Source("course 1")))
            b.h.swarm.saveDraft(Draft("u1", campaign = b.c.id, unit = "u1", resource = "playbook:${b.deck}", deck = b.deck, state = DraftState.OPEN, ops = if (wrote) listOf(DraftCodec.add(play)) else emptyList()))
            b.outFor("n", why)
            repeat(4) { b.step() }
            val about = "$why, wrote $wrote: ${b.lines()}\n${b.h.swarm.draft(b.c.id, "u1")}"
            val gone = b.log.filter { it.kind == CampaignKinds.UNIT_ENDED && it.unit == "u1" }
            assertEquals(if (why.lasts) 1 else 0, gone.size, about)
            assertTrue(gone.all { it.why == "failed: no connection can do it now. The m one refused it; The n one, ${why.words}" }, about)
            val draft = b.h.swarm.draft(b.c.id, "u1")!!
            assertEquals(if (!why.lasts) DraftState.OPEN else if (wrote) draft.state else DraftState.UNDONE, draft.state, about)
            assertTrue(!why.lasts || !wrote || draft.state != DraftState.OPEN, about)
            assertTrue(b.h.swarm.journal(b.c.id).count { it.draft == "u1" } <= 1, about)
            assertEquals(b.said().distinct(), b.said(), about)
            // The other answers again: what waits goes on there, and what ended does not.
            b.later()
            b.step()
            assertEquals(!why.lasts, b.log.any { it.kind == CampaignKinds.UNIT_ENDED && it.unit == "u1" && it.why != gone.firstOrNull()?.why }, b.lines())
        }
    }

    /** A connection taken away or set up while a unit waits: it goes on, or its campaign is paused, and never stands. */
    @Test
    fun connectionsComeAndGoMeanwhile() = runBlocking {
        Bed(m = 404, n = 429).use { b ->
            b.refused("u1")
            b.outFor("n", Failover.Out.LIMIT)
            b.step()
            b.h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections.filter { it.id != "n" })) }
            b.later()
            b.step()
            assertEquals(Campaign.PAUSED, b.h.swarm.campaigns.view(b.c.id).state, b.lines())
        }
        Bed(m = 404, n = 200, here = listOf("m")).use { b ->
            b.refused("u1")
            b.outFor("m", Failover.Out.REFUSED)
            b.step()
            b.h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections + b.conn("n"))) }
            b.step()
            assertTrue(b.log.any { it.kind == CampaignKinds.UNIT_BEGAN && it.unit == "u1" && it.connection == "n" }, b.lines())
        }
    }

    /** A seminar's part given up for want of a connection was not read, however often: it fails for the connections' sake, not its own. */
    @Test
    fun aSeminarsPartIsReadOnceAConnectionIsThere() = runBlocking {
        Bed(m = 200, n = 200).use { b ->
            val s = Seminar(id = "s-${b.deck}", deck = b.deck, startedAt = 1, durationMs = 60_000L, speech = listOf(SpeechSegment(0, 50_000L, "I lead with this hand.")), transcription = Transcription(Transcription.DONE, 60_000L))
            b.h.ai.files.write(SeminarPaths.path(b.deck, s.id), SeminarCodec.write(s))
            val scheduler = SwarmScheduler(b.h.swarm, b.h.ai)
            for (i in 1..4) {
                assertEquals("${s.id}#0", scheduler.nextSeminarPart(b.c)?.first, "after ${i - 1} given up: ${b.lines()}")
                b.add(CampaignKinds.UNIT_QUEUED, "s$i", of = SwarmScheduler.SEMINAR_READ, target = "${s.id}#0")
                b.add(CampaignKinds.UNIT_ENDED, "s$i", of = SwarmScheduler.SEMINAR_READ, why = Failover.nobody(listOf("The m one"), listOf("The n one" to Failover.Out.KEY)))
            }
            // Lately given up it rests an hour, or it would hold what answers from the rest of the night.
            for ((minutes, again) in listOf(61 to true, 59 to false)) {
                b.add(CampaignKinds.UNIT_QUEUED, "t$minutes", of = SwarmScheduler.SEMINAR_READ, target = "${s.id}#0")
                b.add(CampaignKinds.UNIT_ENDED, "t$minutes", of = SwarmScheduler.SEMINAR_READ, why = Failover.nobody(listOf("The m one"), listOf("The n one" to Failover.Out.KEY)), on = System.currentTimeMillis() - minutes * 60_000L)
                assertEquals(again, scheduler.nextSeminarPart(b.c) != null, b.lines())
            }
            assertEquals(emptyList(), scheduler.results(b.c), "nothing was done to a part")
        }
    }

    /** "m" refuses what every unit asks and only the person brings "n" back: they are told, once, and the campaign goes on. A limit lifts by itself. */
    @Test
    fun aNightThatStandsStillTellsThePersonOnce() = runBlocking {
        for (why in Failover.Out.entries) Bed(m = 404, n = 200).use { b ->
            b.outFor("n", why)
            b.step()
            b.step()
            val told = b.h.neue.note?.message
            assertEquals(if (why.lasts) "Night stands still, since no connection can do its work now: The m one, ${Failover.Out.REFUSED.words}; The n one, ${why.words}. It goes on by itself once one can." else null, told?.takeIf { "stands still" in it }, b.lines())
            b.h.neue.note = null
            repeat(3) { b.step() }
            assertEquals(null, b.h.neue.note, b.lines())
            assertEquals(Campaign.RUNNING, b.h.swarm.campaigns.view(b.c.id).state)
        }
    }

    /**
     * "m" works a while and then refuses what each unit has grown to, and "n" waits for the person: every unit is paid for and none is
     * done. Its part rests an hour after a few, as after any that failed, and is not paid for every twenty minutes all night.
     */
    @Test
    fun aNightNobodyCanFinishIsNotPaidForOverAndOver() = runBlocking {
        Bed(m = GROWN, n = 401).use { b ->
            // Eight times twenty minutes, all within the hour by the clock.
            repeat(8) { b.step(); b.step(); b.step(); b.later() }
            val paid = b.log.count { it.kind == CampaignKinds.SPENT && it.why == "a unit" }
            assertTrue(paid in 1..8, "paid for $paid: ${b.lines()}")
        }
    }

    private companion object {
        /** A status of our own: a first round is answered, by a call, and the next refused. */
        const val GROWN = 1
    }
}
