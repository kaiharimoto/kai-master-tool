package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.PlanAdmit
import com.kaiharimoto.mastertool.core.ai.swarm.Rests
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Nights go on by themselves (kai, 28 December 2026), and what keeps one from going round in circles is counted by code: a whole
 * campaign on a scripted model, whose units write [title] of each and whose advisor holds everything.
 */
class SwarmRestTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private inner class Bed(title: (n: Int, field: Boolean) -> String) : AutoCloseable {
        private val written = AtomicInteger()
        val briefs = CopyOnWriteArrayList<String>()

        private fun chunk(delta: String, finish: String) = "data: {\"choices\":[{\"index\":0,\"delta\":$delta,\"finish_reason\":null}]}\n\n" +
            "data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"$finish\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2}}\n\ndata: [DONE]\n\n"

        private fun call(tool: String, input: String) = chunk("{\"tool_calls\":[{\"index\":0,\"id\":\"k1\",\"type\":\"function\",\"function\":{\"name\":\"$tool\",\"arguments\":${JsonPrimitive(input)}}}]}", "tool_calls")

        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            executor = Executors.newCachedThreadPool()
            createContext("/") { ex ->
                val body = ex.requestBody.readBytes().decodeToString()
                val said = when {
                    PlanAdmit.TOOL in body || "\"tool_call_id\"" in body -> chunk("{\"content\":\"Nothing more.\"}", "stop")
                    KeeperVerdict.TOOL in body -> call(KeeperVerdict.TOOL, """{"draft":"${Regex("# Draft ([^\\\\ ]+)").find(body)!!.groupValues[1]}","verdict":"hold","sure":4,"reasons":["Made-up words."]}""")
                    else -> {
                        briefs += body
                        val field = "for this deck's playbook" in body
                        call("playbook_write", """{"op":"add","entry":{"kind":"principle","title":"${title(written.incrementAndGet(), field)}","body":"Keep the made-up lantern for their starter, and never for their second monster.","sources":[{"ref":"Ai's own study"}]}}""")
                    }
                }
                ex.responseHeaders.add("Content-Type", "text/event-stream")
                ex.sendResponseHeaders(200, 0)
                ex.responseBody.bufferedWriter().use { it.write(said) }
            }
            start()
        }
        val h = TestHolders.make(scope)
        private val tag = UUID.randomUUID().toString().take(6)
        val deck = "deck-rest-$tag"
        val c = Campaign(id = "c-$tag", name = "Lanterns", deck = deck, made = 1, desk = h.swarm.campaigns.deskId, profile = h.swarm.unitProfile(deck), failover = listOf("worker", "keeper").associateWith { listOf(RouteStep("m")) }).sanitised()
        val log get() = h.swarm.campaigns.log(c.id)
        val told = ArrayList<String>()

        init {
            runBlocking {
                h.deps.deckRepository.save(deck, "Lanterns", Deck(emptyList(), emptyList(), emptyList()))
                h.deps.deckRepository.save("field-$tag", "Made Field", Deck(emptyList(), emptyList(), emptyList()))
            }
            h.webs.adopt(DeckWeb("web-$tag", "Made web", entries = listOf(WebEntry(deck, mine = true), WebEntry("field-$tag", share = 40))))
            val m = AiConnection("m", "custom", model = "scripted", baseUrl = "http://127.0.0.1:${server.address.port}/v1")
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true, connections = listOf(m), active = "m")) }
            h.swarm.campaigns.save(c)
            h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 1, CampaignKinds.MADE) }
        }

        fun line(kind: String) = log.firstOrNull { it.kind == kind && it.part == "lines" }

        fun queued(after: Int, lines: Boolean) = log.count { it.kind == CampaignKinds.UNIT_QUEUED && it.n > after && (it.part == "lines") == lines }

        /** One step of its loop, and whatever it began to its end; what the person was told is kept. */
        suspend fun step() {
            h.neue.note = null
            val work = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            h.swarm.campaigns.tick(work, c, h.swarm.campaigns.view(c.id))
            withTimeout(60_000) { while (work.coroutineContext.job.children.any { it.isActive }) delay(20) }
            work.coroutineContext.job.cancelAndJoin()
            h.neue.note?.let { told += it.message }
        }

        override fun close() = server.stop(0)
    }

    @Test
    fun aPartThatGoesRoundInCirclesRestsAndIsTakenUpByAKeep() = runBlocking {
        Bed { n, field -> if (field) "Lantern$n before bell$n" else "Hold the lantern" }.use { b ->
            for (n in 1..12) if (b.line(CampaignKinds.RESTS) == null) b.step()
            val rests = b.line(CampaignKinds.RESTS) ?: error(b.log.toString())
            val ended = b.log.count { it.kind == CampaignKinds.UNIT_ENDED && it.part == "lines" && it.n < rests.n }
            assertTrue(ended in 3..4, "$ended ${b.log}")
            repeat(3) { b.step() }
            assertEquals(0, b.queued(rests.n, lines = true), "it rests")
            assertTrue(b.queued(rests.n, lines = false) >= 3, "the others go on: ${b.log}")
            assertEquals(1, b.log.count { it.kind == CampaignKinds.RESTS }, "and rest for nothing they write")
            assertEquals(Campaign.RUNNING, b.h.swarm.campaigns.view(b.c.id).state)
            assertEquals(listOf("Lanterns. The study of the deck's lines rests: its last units brought nothing new. The rest of the campaign goes on. ${Rests.WAKE}."), b.told)
            assertEquals("At rest: the deck's lines. ${Rests.WAKE}", b.h.swarm.feed().campaigns.single { it.id == b.c.id }.review.substringAfter("to review. "))
            assertTrue(b.briefs.any { "- held: principle, Hold the lantern" in it }, "a unit is shown what waits")

            val part = b.log.filter { it.kind == CampaignKinds.UNIT_QUEUED && it.part == "lines" }.map { it.unit }
            val held = b.h.swarm.journal(b.c.id).first { it.outcome == JournalOutcome.HELD && it.unit in part }
            assertEquals("Kept.", b.h.swarm.reverse(b.c.id, held.n, JournalOutcome.KEPT, DecidedBy.DESK, "this one"))
            repeat(3) { b.step() }
            assertEquals(Rests.TOUCHED, b.line(CampaignKinds.WAKES)?.why, b.log.toString())
            assertTrue(b.queued(rests.n, lines = true) > 0, "it is taken up again")
        }
    }

    /** What the person marked Enough is written for by nobody, so it does not stand for work that goes on. */
    @Test
    fun partsMarkedEnoughAreNotTheRestOfTheCampaign() = runBlocking {
        Bed { _, _ -> "Hold the lantern" }.use { b ->
            for (p in SwarmScheduler(b.h.swarm, b.h.ai).parts(b.c)) if (p.id != "lines") {
                b.h.swarm.campaigns.append(b.c.id) { n -> CampaignEntry(n, 1, CampaignKinds.STEER, target = p.id, part = Steer.ENOUGH) }
            }
            for (n in 1..12) if (b.line(CampaignKinds.RESTS) == null) b.step()
            assertEquals(listOf("Lanterns. The study of the deck's lines rests: its last units brought nothing new. Every part rests now, and is looked at once a day. ${Rests.WAKE}."), b.told, b.log.toString())
        }
    }

    @Test
    fun aNightOfNewWorkNobodyKeepsNeverRests() = runBlocking {
        Bed { n, _ -> "Lantern$n before bell$n" }.use { b ->
            fun held() = b.h.swarm.draftsOf(b.c.id).count { it.state == DraftState.HELD }
            for (n in 1..30) if (held() < ForReview.MOST + 6) b.step()
            assertTrue(held() >= ForReview.MOST + 6, "${held()} ${b.log.takeLast(8)}")
            assertEquals(0, b.log.count { it.kind == CampaignKinds.RESTS })
            assertTrue(Regex("Lanterns\\. Waiting for you: 2[01] drafts to review\\. It goes on meanwhile\\.").matches(b.told.single()), b.told.toString())
        }
    }
}
