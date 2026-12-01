package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.predict.Prediction
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.round

/**
 * Does the brain make Ai play better? (Phase W, W.6a; `W.md` §12.10): the measures that exist, side by side, each with what
 * it rests on — the exam against its control (the same positions sat with nothing learned), Ai's predictions split by how
 * much of the deck's brain stood checked when it spoke, and the session report's scores beside them **as Ai's own
 * estimate**. A measure with too little behind it says "not measured", never a number; Ai vs Ai with and without the brain
 * (W.6b) joins once it is run.
 */
object BrainMeasure {
    data class Reading(val exam: String, val predictions: List<String>, val report: String?, val series: String = "") {
        fun lines(): List<String> = listOf("The exam: $exam") + predictions.map { "Predictions: $it" } +
            listOfNotNull(series.takeIf { it.isNotBlank() }?.let { "Ai vs Ai: $it" }, report?.let { "Its own report: $it" })
    }

    fun read(runs: List<ExamRun>, predictions: List<Prediction>, report: SessionReport?, series: BrainSeries.Reading? = null): Reading =
        Reading(exam(runs), predictions(predictions), report?.let(::report), series?.words().orEmpty())

    /** The newest learned sitting against the newest control of the same version, on the positions both asked. */
    fun exam(runs: List<ExamRun>): String {
        val learned = runs.filter { !it.control && it.asked > 0 }.maxByOrNull { it.at }
            ?: return "not measured — no exam has been sat on this deck."
        val control = runs.filter { it.control && it.asked > 0 && it.version == learned.version }.maxByOrNull { it.at }
            ?: return "not measured against nothing learned — no control has been sat (the baseline)."
        return ExamLog.compare(learned, null, control)
    }

    /**
     * The settled predictions split by the brain behind them — some of the deck's entries checked, or none — each scored by
     * Brier against a coin, with how many; fewer than [Predictions.ENOUGH] in a group and that group is not measured.
     */
    fun predictions(all: List<Prediction>): List<String> {
        val recorded = all.filter { it.brainChecked != null }
        if (recorded.none { it.happened != null }) return listOf("not measured — no prediction said with the brain recorded has been settled yet.")
        val groups = listOf(
            "with checked entries in the brain" to recorded.filter { (it.brainChecked ?: 0) > 0 },
            "with none checked" to recorded.filter { it.brainChecked == 0 },
        )
        return groups.map { (what, ps) ->
            val settled = ps.filter { it.happened != null }
            if (settled.size < Predictions.ENOUGH) {
                "$what: ${settled.size} settled, not measured (${Predictions.ENOUGH} needed)."
            } else {
                val s = Predictions.score(settled)
                "$what: Brier ${dec(s.brier, 3)} on ${settled.size} (a coin's 0.25; skill ${(if (s.skill >= 0) "+" else "") + dec(s.skill, 2)})."
            }
        }
    }

    /** The newest report's scores, said as Ai's own estimate — never a measure. */
    fun report(r: SessionReport): String =
        "understanding ${r.understanding}, playing ${r.playing}, mirror ${r.mirror} out of 100 — Ai's own estimate, not a measure."

    /** [x] to [places] decimals, the same on every platform (no `String.format` in common code). */
    private fun dec(x: Double, places: Int): String {
        val f = 10.0.pow(places)
        val r = round(abs(x) * f).toLong()
        val whole = r / f.toLong()
        val part = (r % f.toLong()).toString().padStart(places, '0')
        return (if (x < 0 && r != 0L) "-" else "") + "$whole.$part"
    }
}
