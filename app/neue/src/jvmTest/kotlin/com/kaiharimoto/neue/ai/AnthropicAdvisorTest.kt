package com.kaiharimoto.neue.ai

import com.anthropic.models.beta.messages.BetaUsage
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.advisor.Advisor
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import kotlin.math.abs
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** O.3b: the advisor's wire — the tool offered, its blocks replayed exactly, its tokens counted at its own price. */
class AnthropicAdvisorTest {
    private val backend = AnthropicBackend("sk-ant-test")

    @AfterTest
    fun close() {
        backend.close()
    }

    // An earlier turn of this wire: a consultation whose advice came back encrypted, then words.
    private val consulted = """[{"type":"server_tool_use","id":"srvtoolu_1","name":"advisor","input":{}},""" +
        """{"type":"advisor_tool_result","tool_use_id":"srvtoolu_1","content":{"type":"advisor_redacted_result","encrypted_content":"ENC-abc"}},""" +
        """{"type":"text","text":"Planned."}]"""

    private fun request() = TurnRequest(
        "system",
        listOf(
            ChatTurn.user("Plan my side deck"),
            ChatTurn(Role.ASSISTANT, listOf(Part.Text("Planned."), Part.Opaque(Advisor.PROVIDER, consulted))),
            ChatTurn.user("Go on"),
        ),
        AiTools.all.take(3),
        model = "claude-sonnet-5-5",
        advisor = "claude-opus-5-5",
    )

    @Test
    fun theRequestOffersTheAdvisorAndReplaysItsBlocksAsTheyCame() {
        val p = backend.advisorParams(request(), "claude-sonnet-5-5", "claude-opus-5-5")
        val body = backend.reader.readTree(backend.text(p._body()))
        val tools = body.get("tools").toList()
        assertEquals(4, tools.size, "the request's own tools, then the advisor")
        val advisor = tools.last()
        assertEquals(Advisor.TYPE, advisor.get("type").asText())
        assertEquals("claude-opus-5-5", advisor.get("model").asText())
        assertTrue(Advisor.BETA in p.betas().orElse(emptyList()).map { it.asString() }, "${p.betas()}")
        val messages = body.get("messages").toList()
        assertEquals(listOf("user", "assistant", "user"), messages.map { it.get("role").asText() })
        val replayed = messages[1].get("content").toList()
        assertEquals(listOf("server_tool_use", "advisor_tool_result", "text"), replayed.map { it.get("type").asText() })
        assertEquals("ENC-abc", replayed[1].get("content").get("encrypted_content").asText(), "encrypted advice goes back untouched")
    }

    /** A plain request never sends this wire's blocks: it reads the turn's own parts instead. */
    @Test
    fun thePlainWireNeverReplaysTheAdvisorsBlocks() {
        val blocks = backend.blocks(ChatTurn(Role.ASSISTANT, listOf(Part.Text("Planned."), Part.Opaque(Advisor.PROVIDER, consulted))))
        assertEquals(1, blocks.size)
        assertEquals("Planned.", blocks.single().asText().text())
    }

    /** The review of the plan, 1: a scripted response with an advisor iteration costs both models' parts. */
    @Test
    fun anAdvisorIterationIsPricedAtTheAdvisorsModel() {
        val u = backend.sdk(
            """{"input_tokens":10000,"output_tokens":2000,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,""" +
                """"iterations":[{"type":"message","input_tokens":10000,"output_tokens":2000,"cache_read_input_tokens":0,"cache_creation_input_tokens":0},""" +
                """{"type":"advisor_message","model":"claude-opus-5-5","input_tokens":20000,"output_tokens":1000,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}]}""",
            BetaUsage::class.java,
        )
        val used = usageOf("claude-sonnet-5-5", u)
        assertEquals(30_000, used.input)
        val expected = Prices.cost(Prices.of("anthropic", "claude-sonnet-5-5")!!, Usage(10_000, 2_000)) +
            Prices.cost(Prices.of("anthropic", "claude-opus-5-5")!!, Usage(20_000, 1_000))
        assertTrue(abs(used.costUsd!! - expected) < 1e-9, "${used.costUsd} vs $expected")
    }

    /**
     * The review of slice b: a round that stopped on `pause_turn` with an advisor call pending is carried on by the loop
     * (`AgentLoopTest.aPausedTurnCarriesOnWithTheSameAdvisor`) on the beta wire — the tool still offered, the pending call
     * sent back as it came. A request without the tool would be a 400.
     */
    @Test
    fun aPausedAdvisorCallIsCarriedOnTheBetaWireWithTheToolStillOffered() {
        val pending = """[{"type":"server_tool_use","id":"srvtoolu_9","name":"advisor","input":{}}]"""
        val paused = request().copy(
            history = listOf(ChatTurn.user("Plan my side deck"), ChatTurn(Role.ASSISTANT, listOf(Part.Opaque(Advisor.PROVIDER, pending)))),
        )
        // The loop sends the same request again with the paused turn last: the backend takes the beta way for it.
        assertEquals("claude-opus-5-5", paused.advisor)
        val body = backend.reader.readTree(backend.text(backend.advisorParams(paused, "claude-sonnet-5-5", paused.advisor!!)._body()))
        assertEquals(Advisor.TYPE, body.get("tools").toList().last().get("type").asText(), "the tool is still offered")
        val last = body.get("messages").toList().last()
        assertEquals("assistant", last.get("role").asText())
        assertEquals("srvtoolu_9", last.get("content").toList().single().get("id").asText(), "the pending call goes back as it came")
    }

    /** B630: what another model may take over is asked for once, in the text as it is sent, which a tree read from it would hide. */
    @Test
    fun whatToFallBackOnIsNamedOnce() {
        val model = "claude-fable-5-1"
        assertTrue(AnthropicModels.fallbacks(model))
        val sent = com.anthropic.core.jsonMapper().writeValueAsString(backend.advisorParams(request().copy(model = model), model, "claude-opus-5-5")._body())
        assertEquals(1, Regex("\"fallbacks\"").findAll(sent).count(), sent)
        assertEquals("default", backend.reader.readTree(sent).get("fallbacks").asText())
    }

    /** B633: when the network fails it is the connection's own address that did not answer. */
    @Test
    fun aNetworkThatFailsIsSaidOfTheAddressAsked() {
        val away = java.net.ConnectException("Connection refused")
        val own = AnthropicBackend("sk-ant-test", "https://claude.example/v1")
        val said = own.failed(away, "m").message
        assertTrue("claude.example" in said && "anthropic.com" !in said, said)
        own.close()
        assertTrue("api.anthropic.com" in backend.failed(away, "m").message)
    }
}
