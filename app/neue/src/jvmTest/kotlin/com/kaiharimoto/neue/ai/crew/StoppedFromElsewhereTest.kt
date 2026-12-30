package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.checksShown
import com.kaiharimoto.neue.operator.OperatorHost
import com.kaiharimoto.neue.operator.OperatorOperate
import com.kaiharimoto.neue.remote.RemoteDesk
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** What is done and said of a run from elsewhere than its own page (B1397, B1399): Stop from the phone and by Claude, and what desk_runs says. */
class StoppedFromElsewhereTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private class Thinks : ModelBackend {
        val asked = AtomicInteger()
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            asked.incrementAndGet()
            awaitCancellation()
        }
    }

    private val conn = AiConnection("c", "anthropic", model = "scripted")

    private suspend fun swarm(model: Thinks): Pair<NeueHolders, String> {
        val h = TestHolders.make(scope)
        val id = withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id)) }
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            assertNotNull(h.ai.startCrew("Count the lanterns", RunProfile.preset(RunProfile.OVERNIGHT)))
        }
        withTimeout(20_000) { while (model.asked.get() == 0) delay(5) }
        return h to id
    }

    /** An orchestrator that was answering went on, and could start others, after the person had stopped it from the phone. */
    @Test
    fun aStopFromThePhoneOrByClaudeStopsTheOrchestratorToo() = runBlocking {
        val phone = RemoteDevice("The phone", "fp", "key", 0)
        val ways = mapOf<String, suspend (NeueHolders, String) -> Unit>(
            "phone" to { h, id -> assertEquals("Stopping.", RemoteDesk(h.ai).apply(phone, RemoteMessage.Stop(id))) },
            "Claude" to { h, id ->
                val said = OperatorOperate(h).run(OperatorTools.CREW, buildJsonObject { put("op", "stop"); put("conversation", id) }, "here 127.0.0.1")
                assertFalse(said.error, said.text)
            },
        )
        for ((who, stops) in ways) {
            val model = Thinks()
            val (h, id) = swarm(model)
            withContext(Dispatchers.Main) {
                assertTrue(h.ai.running)
                if (who == "phone") stops(h, "s-another")
                assertTrue(h.ai.running, "another swarm's Stop is nothing to it")
                stops(h, id)
                assertFalse(h.ai.running, who)
            }
            delay(2_000)
            assertEquals(1, model.asked.get(), "$who: and it is not cued again")
            assertEquals(CrewCarryOn.STOPPED, h.ai.crews.of(id)!!.snapshot().overWhy, who)
        }
    }

    /** The file says how a campaign was made; that it was paused is in its log, and Claude was told that it runs. */
    @Test
    fun aPausedCampaignIsToldAsPaused() = runBlocking {
        val h = TestHolders.make(scope)
        val host = OperatorHost(h.operator)
        val (paused, runs) = List(2) { "camp-" + UUID.randomUUID().toString().take(8) }
        for (id in listOf(paused, runs)) {
            h.ai.files.write("swarm/$id/campaign.json", CampaignCodec.write(Campaign(id, name = "Lanterns $id", deck = "d")))
            h.ai.files.write("swarm/$id/log.jsonl", listOfNotNull(CampaignEntry(1, 1, CampaignKinds.CYCLE_BEGAN, cycle = 1), CampaignEntry(2, 2, CampaignKinds.PAUSED).takeIf { id == paused }).joinToString("", transform = CampaignLog::line))
        }
        suspend fun told(tool: String, input: JsonObject = JsonObject(emptyMap())) = host.call(Part.ToolUse("t", tool, input)).also { assertFalse(it.isError, it.content) }.content.lines()
        val all = told(OperatorTools.RUNS)
        assertTrue(" · paused · " in all.single { it.startsWith("- $paused") }, "$all")
        assertTrue(" · running · " in all.single { it.startsWith("- $runs") }, "$all")
        assertTrue(" · paused · " in told(OperatorTools.RUNS, buildJsonObject { put("id", paused) }).single { it.startsWith("Campaign $paused") })
        val marked = told(OperatorTools.STATUS).single { it.startsWith("Campaigns marked running:") }
        assertTrue(runs in marked && paused !in marked, marked)
    }

    /** Under a plan's command-line app no check is made, and its answers looked like those one had passed. */
    @Test
    fun anAnswerThroughAPlansAppSaysThatItIsNotChecked() = runBlocking {
        val h = TestHolders.make(scope)
        val plan = AiConnection("p", "claude-code", model = "scripted")
        val words = "Side in [[Paper Lantern]] going second: it answers their first monster, and it can be used from the hand if you control no cards of your own."
        val s = AiSession("s", "Talk", 1, 1, plan.id, turns = listOf(ChatTurn.user("What do I side?"), ChatTurn.assistant(words)))
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = true, connections = listOf(plan, conn), active = plan.id)) }
            assertEquals(listOf(1), h.ai.checksShown(s).filter { it.notRun }.map { it.turn })
            assertEquals(emptyList(), h.ai.checksShown(s.copy(connection = conn.id)), "an API connection's is checked")
            assertEquals(emptyList(), h.ai.checksShown(s.copy(mode = AiSession.MODE_TUNE)))
            h.neue.update { it.copy(ai = it.ai.copy(factCheck = false)) }
            assertEquals(emptyList(), h.ai.checksShown(s), "with the switch off nothing is owed")
        }
    }
}
