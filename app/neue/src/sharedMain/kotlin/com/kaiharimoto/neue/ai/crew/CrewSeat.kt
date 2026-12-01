package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer

/**
 * O.5c: an Ai vs Ai seat whose every cue runs as a `match-seat` task of its match's crew — seen in the crew's block, stopped
 * by its Stop, on its clock. Only the running is the crew's: [inner] is the seat as it was, handed exactly its own cue's
 * words and its own seat's tools by `MatchReferee`, and nothing else. The task claims nothing, runs under no profile, and
 * a match's crew is never kept as history ([Roles.MATCH_CREW]), so a seat's reasoning reaches neither the other seat nor another
 * device. Off the desk (no crews) the seat plays as it always did.
 */
class CrewSeat(
    private val inner: MatchPlayer,
    private val crews: Crews,
    /** The match's crew: [Roles.MATCH_CREW] and the match's own id. */
    val crew: String,
    private val seat: Int,
) : MatchPlayer {
    init {
        require(crew.startsWith(Roles.MATCH_CREW)) { "a seat's crew is a match's" }
    }

    override val spentInCue: Usage get() = inner.spentInCue

    override suspend fun cue(text: String, tools: ToolRunner): CueResult {
        if (!crews.here) return inner.cue(text, tools)
        var result: CueResult? = null
        val ran = crews.codeTask(crew, null, "Seat ${seat + 1}: its move", Roles.SEAT) {
            val r = inner.cue(text, tools)
            result = r
            r.failed ?: "played"
        }
        return result ?: CueResult(failed = ran.exceptionOrNull()?.message ?: "the seat's task did not run")
    }

    companion object {
        /** A match's crew id. */
        fun crewOf(match: String): String = Roles.MATCH_CREW + match
    }
}
