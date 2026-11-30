package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.coach.AiBesideYou
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.world.WorldStats
import kotlinx.serialization.Serializable
import kotlin.math.roundToInt

/**
 * What has measured how well Ai plays a deck, beside the scores it gives itself (wave 1, 2026-11, the red team: the session
 * report's scores were Ai's own and nothing set them against anything). Each is counted by the app from what happened —
 * the exam on a course's held-out replays, Ai's duels with the deck against the person (only those where each side played
 * its own seat), and those in the run's matchup — never from Ai's words.
 */
object ReportMeasures {
    /** One measure: what it is, its number in words, and what it rests on. */
    @Serializable
    data class Measured(val what: String, val value: String, val detail: String = "")

    /**
     * The measures for [deckId]: its newest exam sitting ([exams]), and Ai's duels with it against a person ([results]) —
     * all of them, and those against [againstId] ([againstName]) when the session studied a matchup.
     */
    fun of(
        deckId: String,
        exams: List<ExamRun>,
        results: List<DuelResult>,
        againstId: String? = null,
        againstName: String? = null,
        reviews: List<ReviewBook> = emptyList(),
    ): List<Measured> = buildList {
        exams.filter { it.deckId == deckId && it.asked > 0 }.maxByOrNull { it.at }?.let { run ->
            val (lo, hi) = run.range()
            add(
                Measured(
                    "The exam",
                    "${run.firsts} of ${run.asked} first plays as the author's",
                    "${pct(run.firsts.toDouble() / run.asked)} (80 % range ${pct(lo)}–${pct(hi)}), on replays it never studied" +
                        (run.model.takeIf { it.isNotBlank() }?.let { ", $it" } ?: ""),
                ),
            )
        }
        // The language model's own games: the app's search playing Ai's seat is another player (wave 1, AiPlay.engine).
        val mine = results.filter { r -> r.kind == null && !r.whatIf && aiSeatDeck(r) == deckId && againstPerson(r) && r.ai?.clean == true && r.ai.engine == null }
        if (mine.isNotEmpty()) add(duels("Its duels against you", mine))
        if (againstId != null) {
            val vs = mine.filter { r -> r.seats.getOrNull(1 - r.ai!!.seat)?.deckId == againstId }
            if (vs.isNotEmpty()) add(duels("Against ${againstName?.ifBlank { null } ?: "that deck"}", vs))
        }
        // Its decisions beside the person's, by the same judge, in every duel of theirs reviewed (AiBesideYou).
        AiBesideYou.read(reviews)?.let { r ->
            add(
                Measured(
                    "Its misplays beside yours",
                    "${per(r.ai.rate)} against your ${per(r.you.rate)} per 100 decisions",
                    AiBesideYou.words(r).substringBefore(", over") + ", over ${r.replays} reviewed duel${if (r.replays == 1) "" else "s"} of any deck",
                ),
            )
        }
    }

    /** What the report says when nothing has measured it: the ways that would. */
    const val NONE = "Nothing has measured how well it plays this deck yet. Its duels with the deck against you on the Duel page " +
        "count here (each side playing only its own seat), and so does its exam when the deck is studied from a course with replays."

    private fun duels(what: String, rs: List<DuelResult>): Measured {
        val won = rs.count { it.winner == it.ai!!.seat }
        val decided = rs.count { it.winner != null }
        val (lo, hi) = WorldStats.wilson(won, decided.coerceAtLeast(1), 1.2816)
        val knows = rs.map { it.ai!!.knows }.distinct().joinToString(" / ")
        return Measured(
            what,
            "won $won of ${rs.size}",
            (if (decided > 0) "${pct(won.toDouble() / decided)} of those decided (80 % range ${pct(lo)}–${pct(hi)})" else "none decided yet") +
                ", knowing $knows",
        )
    }

    private fun aiSeatDeck(r: DuelResult): String? = r.ai?.let { r.seats.getOrNull(it.seat)?.deckId }

    private fun againstPerson(r: DuelResult): Boolean {
        val ai = r.ai ?: return false
        val p = r.player(1 - ai.seat)
        return p == Provenance.PERSON || p == Provenance.GUEST
    }

    private fun pct(x: Double): String = "${(x * 100).roundToInt()} %"

    private fun per(x: Double): String = ((x * 10).roundToInt() / 10.0).toString()
}
