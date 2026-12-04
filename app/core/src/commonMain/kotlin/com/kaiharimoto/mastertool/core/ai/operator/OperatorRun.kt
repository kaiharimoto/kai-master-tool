package com.kaiharimoto.mastertool.core.ai.operator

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
) : AbstractCoroutineContextElement(Key) {
    companion object Key : CoroutineContext.Key<OperatorRun>
}
