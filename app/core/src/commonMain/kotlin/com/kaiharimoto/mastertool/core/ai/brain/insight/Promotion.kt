package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Source

/**
 * W.5a's promotion path (slice i, behind `AiPrefs.brainInsights`, off): a hypothesis the person's own later games supported
 * becomes a principle in the deck's playbook — only by the person's click, never Ai's, and never one not supported or already
 * made. Its state is MEASURED by a record of the experiment's own counts, the games logged after it was registered; nothing
 * in it is Ai's word about the numbers. The exam, held-out replays and the gate set are never read here (`InsightLawTest`).
 */
object Promotion {
    /** The record's kind: a ledger-rate experiment on the person's own games. */
    const val KIND = "insight"

    /** Why [h] cannot be made an entry, or null. */
    fun refusal(h: Hypothesis): String? = when {
        h.promoted.isNotBlank() -> "already in the playbook as ${h.promoted}"
        h.status != Hypotheses.SUPPORTED -> "only a hypothesis your later games supported becomes an entry; ${h.id} is ${h.status}"
        h.withGames < h.need || h.withoutGames < h.need -> "its games are short of the ${h.need} a side it fixed"
        else -> null
    }

    /** The source an entry made of [h] carries: what a twin is known by. */
    fun ref(h: Hypothesis): String = "hypothesis ${h.id}"

    /** The principle [h] says, about [card] (its name as the deck prints it). */
    fun draft(h: Hypothesis, card: String): PlaybookEdits.Draft = PlaybookEdits.Draft(
        kind = Play.Kind.PRINCIPLE,
        title = "Games with $card in the opening hand went worse",
        body = h.statement.trim() + "\n" + counts(h, card) + ".",
        cards = listOf(card),
        sources = listOf(Source(ref(h), note = "${h.withGames + h.withoutGames} of your games logged after it was registered")),
    )

    /** The record that makes [play] MEASURED: [h]'s counts, on the entry as written. */
    fun record(play: Play, h: Hypothesis, now: Long): BrainCheck = BrainCheck(
        item = "p:${play.id}",
        kind = KIND,
        print = LinePrint.of(play),
        state = BrainState.MEASURED.word,
        why = counts(h, play.cards.firstOrNull().orEmpty()) + " (p ${fmt(h.p ?: 1.0)} under its ${fmt(h.alpha)})",
        at = now,
    )

    private fun counts(h: Hypothesis, card: String) =
        "With $card: lost ${h.withLost} of ${h.withGames}; without: ${h.withoutLost} of ${h.withoutGames}, on your games logged after the hypothesis was registered"

    private fun fmt(x: Double): String {
        val r = kotlin.math.round(x * 10_000) / 10_000
        return r.toString()
    }
}
