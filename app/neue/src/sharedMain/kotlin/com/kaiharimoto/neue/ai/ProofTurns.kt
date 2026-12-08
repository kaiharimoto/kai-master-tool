package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.neue.ai.crew.CrewRun
import kotlinx.coroutines.currentCoroutineContext

/**
 * The turns that prove a number in a write made in a context of its own, or null for the panel's conversation: an agent's
 * own transcript (the review of 7e31419e), else the operator's evidence scope (`docs/operator/REDTEAM.md` S1: what Claude
 * computed through Ai's tools under that scope, and nothing else). Never the panel's conversation for either — a write by
 * Claude at the desk was judged against whichever crew ran last (IMPROVEMENTS #20, #23). A course study's own, where one
 * runs, is read before this by each caller.
 */
internal suspend fun ownProofTurns(): List<ChatTurn>? {
    val ctx = currentCoroutineContext()
    ctx[CrewRun]?.let { return it.evidence() }
    ctx[OperatorRun]?.let { return it.evidence() }
    return null
}
