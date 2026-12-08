package com.kaiharimoto.mastertool.core.ai.providers

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeCli
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeStream
import com.kaiharimoto.mastertool.core.ai.crew.CrewEnds
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import com.kaiharimoto.mastertool.core.ai.trace.RunTracer
import com.kaiharimoto.mastertool.core.ai.trace.feed
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Which model answered and why a run ended (kai, 2026-12: "It's not clear which models I'm using"; a crew that failed overnight). */
class ServedModelTest {

    @Test
    fun claudeCodeOffersItsAliasesAndFullIdsEachByName() {
        val offered = Providers.claudeCode.presetModels
        listOf("", "default", "best", "fable", "sonnet", "opus", "haiku", "sonnet[1m]", "opus[1m]", "opusplan").forEach { assertTrue(it in offered, it) }
        listOf("claude-fable-5-2", "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5").forEach { assertTrue(it in offered, it) }
        assertEquals("Fable 5.2", ModelNames.label("claude-fable-5-2", "claude-code"))
        assertEquals("Opus 5.5", ModelNames.label("claude-opus-5-5", "anthropic"))
        assertEquals("fable: the newest Fable (5.2 on Claude Code 2.1.321+)", ModelNames.label("fable", "claude-code"))
        assertEquals("Default", ModelNames.label("", "claude-code"))
        assertEquals("gpt-5", ModelNames.label("gpt-5", "openai"), "another maker's ids stay as they are typed")
        assertTrue("usage credits" in ModelNames.note("claude-code")!!)
        assertNull(ModelNames.note("anthropic"))
        assertTrue("claude-opus-5-5" in ModelNames.defaultMeans("anthropic"))
        assertTrue("claude-fable-5-2" in Providers.anthropic.prefer)
    }

    @Test
    fun claudeCodeSaysTheModelItRunsAndASecondTurnAddsUp() {
        val s = ClaudeStream()
        // Captured from Claude Code 2.1.336 (`--model haiku`), trimmed: init's `model`, each message's `message.model`.
        s.line("""{"type":"system","subtype":"init","session_id":"abc","model":"claude-haiku-5-5","mcp_servers":[]}""")
        assertEquals("claude-haiku-5-5", s.served)
        s.line("""{"type":"assistant","message":{"model":"claude-haiku-5-5","content":[{"type":"text","text":"Hi"}]}}""")
        s.line("""{"type":"result","subtype":"success","result":"Hi","total_cost_usd":0.0002,"usage":{"input_tokens":2,"output_tokens":5}}""")
        val first = assertIs<BackendEvent.Finished>(s.finished)
        assertEquals("claude-haiku-5-5", first.served)
        // A message written as the first turn ended is a turn of its own: its tokens add, the cost is the process's so far.
        s.line("""{"type":"assistant","message":{"model":"claude-haiku-5-5","content":[{"type":"text","text":"Bye"}]}}""")
        s.line("""{"type":"result","subtype":"success","result":"Bye","total_cost_usd":0.0004,"usage":{"input_tokens":2,"output_tokens":5}}""")
        val second = assertIs<BackendEvent.Finished>(s.finished)
        assertEquals(10L, second.usage!!.output)
        assertEquals(0.0004, second.usage!!.costUsd)
        assertTrue("Hi" in second.text && "Bye" in second.text, "both answers kept")
    }

    @Test
    fun streamInputIsStreamJsonEvenWithoutAPicture() {
        val l = ClaudeCli.launch("claude", "hello", "s.md", "m.json", "fable", "", null, streamInput = true)
        assertTrue(l.args.windowed(2).any { it == listOf("--input-format", "stream-json") })
        assertTrue(l.stdin!!.startsWith("{\"type\":\"user\""))
        // With no inbox (every loop but the panel's own run) the launch is byte for byte what it was before the queue.
        val plain = ClaudeCli.launch("claude", "hello", "s.md", "m.json", "fable", "", null)
        assertEquals("hello", plain.stdin)
        assertEquals(
            listOf(
                "claude", "-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages",
                "--system-prompt-file", "s.md", "--mcp-config", "m.json", "--strict-mcp-config", "--tools=",
                "--allowedTools", "mcp__neue", "--disallowedTools", "WebSearch,WebFetch", "--permission-prompts", "none",
                "--model", "fable",
            ),
            plain.args,
        )
    }

    @Test
    fun anOpenAiCompatibleServerSaysItsModel() {
        val s = OpenAiStream()
        s.line("""data: {"model":"deepseek-chat","choices":[{"delta":{"content":"Hi"}}]}""")
        s.line("")
        s.line("""data: {"model":"deepseek-chat","choices":[{"delta":{},"finish_reason":"stop"}]}""")
        s.line("")
        assertEquals("deepseek-chat", assertIs<BackendEvent.Finished>(s.finish()).served)
    }

    @Test
    fun aTraceKeepsTheModelThatAnswered() {
        val t = RunTracer("r", "s", "chat", "claude-code", "fable", 0)
        t.feed(AgentEvent.Round(Usage(10, 2), measured = false, served = "claude-fable-5-2"), 1)
        t.feed(AgentEvent.Done(com.kaiharimoto.mastertool.core.ai.StopReason.END, Usage(10, 2)), 2)
        val trace = t.finish(3, stopped = false)
        assertEquals("fable", trace.model)
        assertEquals("claude-fable-5-2", trace.served)
    }

    @Test
    fun aCrewsEndsAreSaidWithReasonsAndNamesOnly() {
        val stalled = TaskView("t2", "root", "worker", "secret brief", 12, TaskState.FAILED, why = "Stalled: nothing for 10 minutes.", lane = "cli:c1", served = "claude-opus-5-5", report = "secret report")
        val line = CrewEnds.taskLine("crew1", stalled, "claude-code", "opus")
        assertEquals("crew crew1 · task t2 (worker) on claude-code · claude-opus-5-5 · failed: “Stalled: nothing for 10 minutes.”", line)
        assertTrue("secret" !in line, "never the brief or the report")
        val done = TaskView("t1", "root", "scout", "b", 12, TaskState.DONE)
        assertNull(CrewEnds.stopped(CrewSnapshot(tasks = listOf(done), over = true)), "finished: no note")
        assertEquals("worker t2 failed: “Stalled: nothing for 10 minutes.”", CrewEnds.stopped(CrewSnapshot(tasks = listOf(done, stalled), over = true)))
        assertEquals("Its budget of 30 minutes is spent.", CrewEnds.stopped(CrewSnapshot(tasks = listOf(done), limit = "Its budget of 30 minutes is spent.")))
        assertTrue(CrewEnds.crewLine("crew1", CrewSnapshot(tasks = listOf(done, stalled), over = true)).startsWith("crew crew1 stopped: worker t2 failed"))
    }
}
