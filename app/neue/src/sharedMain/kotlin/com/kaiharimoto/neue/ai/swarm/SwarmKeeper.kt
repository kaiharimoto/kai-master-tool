package com.kaiharimoto.neue.ai.swarm

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperBrief
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Outcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Verdict
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.budgetFor
import com.kaiharimoto.neue.ai.closeBackend
import com.kaiharimoto.neue.ai.newBackend
import com.kaiharimoto.neue.ai.ownMcp
import com.kaiharimoto.neue.ai.runsAsCli
import com.kaiharimoto.neue.ai.tracedFor
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.json.JsonObject

/**
 * What one advisor's run came to: its verdict, whether the advisor itself failed (a provider's error, not a Hold it chose — the
 * draft then waits for the next keeper of the order), and what its rounds used, for the campaign's spend.
 */
internal class KeeperRun(val verdict: Verdict, val failed: Boolean, val usage: Usage, val priced: Boolean)

/**
 * The advisor's reading of one draft (Phase X, `X.md` §5.4–5.5): on [connection], with one tool — `swarm_verdict` — served by
 * a tool server of its own on a plan's app, as the code critic's is. It reaches nothing else. Every call of the tool is kept
 * and read by code ([KeeperVerdict.read]); anything but one well-formed call is a Hold. Traced like every run of Ai.
 */
internal suspend fun AiState.keepVerdict(d: Draft, brief: KeeperBrief.Brief, connection: AiConnection): KeeperRun {
    val who = Who(connection.id, connection.provider, connection.model)
    val calls = ArrayList<JsonObject>()
    var used = Usage()
    var measured = true
    fun failed(why: String) = KeeperRun(Verdict(Outcome.HOLD, void = why, keeper = who), failed = true, used, measured)
    val take: suspend (Part.ToolUse) -> Part.ToolResult = { call ->
        if (call.name.removePrefix("mcp__neue__") == KeeperVerdict.TOOL) {
            synchronized(calls) { calls += call.input }
            Part.ToolResult(call.id, call.name, "Noted.")
        } else {
            Part.ToolResult(call.id, call.name, "One verdict, with ${KeeperVerdict.TOOL} alone.", isError = true)
        }
    }
    val served = if (runsAsCli(connection)) ownMcp(listOf(KeeperVerdict.SPEC), take) ?: return failed("the advisor's tool could not be opened") else null
    val model = try {
        if (served != null) newBackend(connection, served) else newBackend(connection)
    } catch (c: CancellationException) {
        served?.stop()
        throw c
    } catch (t: Throwable) {
        served?.stop()
        return failed("the advisor could not start: ${t.message ?: "no reason given"}")
    }
    return try {
        var done: Usage? = null
        AgentLoop(model, ToolRunner { call -> take(call) }, maxSteps = Roles.KEEPER.steps, now = System::currentTimeMillis, budget = budgetFor(connection))
            .run(TurnRequest(KeeperBrief.SYSTEM, listOf(ChatTurn.user(brief.text)), listOf(KeeperVerdict.SPEC), connection.model, Roles.KEEPER.effort))
            .tracedFor(this, AiSession.MODE_KEEPER, "keeper-${d.campaign}-${d.id}", connection).collect { e ->
                when (e) {
                    is AgentEvent.Round -> { used = used.plus(e.usage); if (!e.measured) measured = false }
                    is AgentEvent.Done -> done = e.usage
                    is AgentEvent.Failed -> error(e.message)
                    else -> {}
                }
            }
        done?.takeIf { it.input + it.output > used.input + used.output }?.let { used = it }
        KeeperRun(KeeperVerdict.read(synchronized(calls) { calls.toList() }, brief.facts, who), failed = false, used, measured)
    } catch (c: CancellationException) {
        throw c
    } catch (t: Throwable) {
        failed("the advisor failed: ${t.message ?: "no reason given"}")
    } finally {
        closeBackend(model)
        served?.stop()
    }
}

/** Two runs' use together. */
internal fun Usage.plus(u: Usage) = Usage(
    input + u.input, output + u.output, cacheRead + u.cacheRead, cacheWrite + u.cacheWrite,
    if (costUsd == null && u.costUsd == null) null else (costUsd ?: 0.0) + (u.costUsd ?: 0.0), advisorRead + u.advisorRead,
)
