package com.kaiharimoto.mastertool.core.duel.coach

import com.kaiharimoto.mastertool.core.ai.course.CardMentions
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Source

/**
 * What a duel teaches Ai, written back (wave 1, 2026-11; the red team: "what duels teach written back" — the playbook grew
 * from sources only, never from what happened). After a review, each of Ai's own mistakes and blunders — the language model's
 * decisions on its seat's view ([AiBesideYou.aisOwn]), judged whole over at least two worlds — is offered as a decision for
 * its deck's playbook: the situation, the search's better way, and why in its numbers. Nothing is written until the person
 * keeps it; confidence is "shown" (a duel showed it), never "verified": the search's value is an estimate, not a proof.
 */
object MisplayLessons {
    /** One lesson: the decision judged, the entry it would write, and the source that names it (never written twice). */
    data class Lesson(val judged: Judged, val draft: PlaybookEdits.Draft, val ref: String)

    /** The marks worth a lesson. */
    private val MARKS = setOf(Mark.MISTAKE.name, Mark.BLUNDER.name)

    /** A source ref for [replay]'s decision at [at]: what a lesson is known by. */
    fun ref(replay: String, at: Int): String = "replay:$replay:$at"

    /**
     * The lessons in [book] for Ai's deck: [names] are the card names to find in the search's words (both decks'), [against]
     * and [againstId] the other seat's deck, [known] the source refs the playbook already holds (a lesson kept is never
     * offered again).
     */
    fun of(book: ReviewBook, names: Collection<String>, against: String = "", againstId: String = "", known: Set<String> = emptySet()): List<Lesson> =
        book.decisions
            .filter { j -> AiBesideYou.aisOwn(j) && j.judged && j.mark in MARKS && j.complete && j.worlds >= 2 && j.best.isNotBlank() }
            .mapNotNull { j ->
                val ref = ref(book.replay, j.at)
                if (ref in known) return@mapNotNull null
                val where = buildString {
                    append(if (j.turn > 0) "Turn ${j.turn}" else "A turn")
                    if (j.phase.isNotBlank()) append(", ").append(j.phase)
                }
                val then = if (j.line.isEmpty()) "" else " Then: " + j.line.joinToString("; ") + "."
                val ways = j.ways.drop(1).filter { it.words != j.played }.take(2)
                    .joinToString("; ") { "${it.words} gives up ${pts(it.drop)}" }.ifBlank { null }
                val cards = CardMentions.find(listOf(j.played, j.best, j.line.joinToString(" ")).joinToString(" "), names)
                Lesson(
                    j,
                    PlaybookEdits.Draft(
                        kind = Play.Kind.DECISION,
                        title = "$where: ${j.best.take(120)}",
                        situation = "$where${if (against.isNotBlank()) " against $against" else ""}, where Ai played: ${j.played}",
                        choice = j.best + then,
                        why = "The app's own search, weighing every way over ${j.worlds} worlds from this seat's view, found it ${pts(j.drop)} of win " +
                            "chance better than what was played (${j.mark!!.lowercase()})" + (ways?.let { "; the other ways: $it" } ?: "") + ". " +
                            "Its numbers are its value of the turn, not a proof.",
                        cards = cards,
                        against = against.ifBlank { null },
                        againstId = againstId.ifBlank { null },
                        sources = listOf(Source(ref, "review ${book.version} at ${book.strength}")),
                        confidence = Play.Confidence.SHOWN,
                    ),
                    ref,
                )
            }

    private fun pts(x: Double): String = "${(x * 10).toInt() / 10.0} points"
}
