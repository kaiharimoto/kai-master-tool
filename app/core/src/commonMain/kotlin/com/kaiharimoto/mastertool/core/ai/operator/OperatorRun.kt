package com.kaiharimoto.mastertool.core.ai.operator

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext

/**
 * One of Ai's tools run for the operator (Phase K, K.2, `docs/phases/K.md` §2 law 2, §3 `desk_ai_tool`): Claude working for
 * kai from outside the app, answered by `AiHost` as the person — no ask-first card, the person's tiers read as Allow for that
 * call — and never on a connection whose app has its own shell (law 5).
 *
 * **Only `neue/operator/` constructs one** (`OperatorLawTest` fails on the constructor anywhere else), so the in-app Ai — a
 * panel, a crew, a study, a swarm — can never inherit the operator's reach.
 */
class OperatorRun(
    /** Who asked: the client as the operator's door saw it ("here 127.0.0.1", "tunnel 160.79.104.9"). */
    val who: String,
    /**
     * The one tool call it is for (the review): `AiHost` answers as the person only the call whose id this is. Coroutine
     * context is inherited, so a handler that runs a loop of its own inside that call would otherwise carry the operator's
     * reach into every call of it; with the id bound, those calls take the tiers and ask-first as any of Ai's do.
     */
    val callId: String,
    /**
     * What proves a number in a write this call makes (`docs/operator/REDTEAM.md` S1, IMPROVEMENTS #20, #23): the operator's
     * own evidence scope — Ai's tools Claude ran under the same scope, their calls and results ([OperatorEvidence]) — and
     * never the panel's conversation, whichever crew ran last. Claude's own words are never in it.
     */
    val evidence: () -> List<ChatTurn> = { emptyList() },
) : AbstractCoroutineContextElement(Key) {
    companion object Key : CoroutineContext.Key<OperatorRun>
}
