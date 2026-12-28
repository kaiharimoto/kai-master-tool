package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.memory.MemoryScope
import com.kaiharimoto.neue.ai.swarm.Swarms
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext

// Which conversations are read back by themselves once they are over (AiState.reflect), and whose notes that writes in.

/** What a conversation was about at its last message, as that message told Ai: whose notes, and the deck whose guide it is. */
internal class Stood(val scope: MemoryScope?, val deckId: String?, val deckName: String)

/**
 * A conversation being read back, in the coroutine as a [com.kaiharimoto.neue.ai.course.StudyRun] is: its notes go to the deck and
 * web it was about ([stood]), whatever is open by then (B1156). None known: the person's notes and Ai's own alone.
 */
internal class ReadBack(val stood: Stood?) : AbstractCoroutineContextElement(ReadBack) {
    companion object Key : CoroutineContext.Key<ReadBack>
}

/**
 * Whether [turn] holds something read from outside the app: by one of its tools, or by the provider on its own side; and, where no
 * record of this device's says what its helpers read ([recorded] false), by any of them.
 */
private fun readOutside(turn: ChatTurn, recorded: Boolean): Boolean = turn.parts.any { part ->
    when (part) {
        is Part.ToolUse -> Taint.readsOutside(part.name) || !recorded && part.name in AiHost.REPORTS
        is Part.Context -> !recorded && part.text.startsWith(FactCheck.CORRECTS)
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
        val recorded = crews.here && crews.reviews.unknownOf(at.id).isEmpty()
        if (at.turns.any { readOutside(it, recorded) }) return false
        val from = at.carriedFrom?.takeIf(seen::add) ?: return true
        at = stored(from) ?: return false
    }
}
