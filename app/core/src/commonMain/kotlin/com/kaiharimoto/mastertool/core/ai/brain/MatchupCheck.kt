package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlin.math.roundToInt

/**
 * A matchup entry measured by the games played (Phase W, W.2a; `W.md` §4.2): the person's own games — people's, never Ai's
 * or simulated — against the deck the entry is about, by its id or its name. The rate is said with its 95 % range; a rate the
 * entry claims is MEASURED when the range holds it and CONTRADICTED when it does not; under [FEWEST] games it is said, never
 * raised ("4 games").
 */
object MatchupCheck {
    const val FEWEST = 8

    data class Reading(val state: BrainState, val why: String, val wins: Int, val games: Int)

    /** [p]'s games among [games] (this deck's), or null when [p] is not a matchup. */
    fun read(p: Play, games: List<TestGame>): Reading? {
        if (p.kind != Play.Kind.MATCHUP) return null
        val them = norm(p.against)
        val mine = games.filter(MatchupLedger::people).filter { g ->
            g.result != TestGame.DRAW && ((p.againstId.isNotBlank() && g.opponent == p.againstId) || (them.isNotEmpty() && (norm(g.opponentName) == them || norm(g.opponent) == them)))
        }
        val wins = mine.count { it.result == TestGame.WIN }
        val n = mine.size
        if (n < FEWEST) return Reading(BrainState.SAID, "$n game${if (n == 1) "" else "s"} played: too few to measure", wins, n)
        val (lo, hi) = LineReach.wilson(wins, n)
        val range = "won $wins of $n (${pct(lo)}–${pct(hi)})"
        val claimed = claim(p)
        return when {
            claimed == null -> Reading(BrainState.MEASURED, range, wins, n)
            claimed in lo..hi -> Reading(BrainState.MEASURED, "claims ${pct(claimed)}; $range", wins, n)
            else -> Reading(BrainState.CONTRADICTED, "claims ${pct(claimed)}, but $range", wins, n)
        }
    }

    /** The win rate the entry claims, as a share: the first percentage in its words ("about 60 %"), or null. */
    fun claim(p: Play): Double? =
        Regex("""(\d{1,3})\s?%""").find(p.title + " " + p.body + " " + p.why)?.groupValues?.get(1)?.toIntOrNull()?.takeIf { it in 0..100 }?.div(100.0)

    private fun norm(s: String) = s.lowercase().filter { it.isLetterOrDigit() }

    private fun pct(x: Double) = "${(x * 100).roundToInt()} %"
}
