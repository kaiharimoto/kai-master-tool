package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.neue.ai.swarm.Swarms

// Which conversations are read back by themselves once they are over (AiState.reflect).

/** Whether [turn] holds something read from outside the app: by one of its tools, or by the provider on its own side. */
private fun readOutside(turn: ChatTurn): Boolean = turn.parts.any { part ->
    when (part) {
        is Part.ToolUse -> Taint.readsOutside(part.name)
        is Part.Activity -> Taint.providerReads(part.name)
        else -> false
    }
}

/**
 * Whether [finished] is read back by itself. A conversation that read from outside the app is not (B1157): as its record and
 * its own turns say, and those of the one it carries on from. One that cannot be read is taken to have. Reads files.
 */
internal fun AiState.mayReadBack(finished: AiSession): Boolean {
    if (finished.id.startsWith(Swarms.PREFIX)) return false
    if (crews.here && crews.heldToKeep(finished.id)) return false
    val seen = hashSetOf(finished.id)
    var at = finished
    while (true) {
        if (at.turns.any(::readOutside)) return false
        val from = at.carriedFrom?.takeIf(seen::add) ?: return true
        at = stored(from) ?: return false
    }
}
