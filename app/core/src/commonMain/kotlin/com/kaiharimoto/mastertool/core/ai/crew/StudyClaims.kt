package com.kaiharimoto.mastertool.core.ai.crew

/**
 * The study side of claims (O.4, slice h): what a course study and an exam hold on the crews' board for [deck]. The board
 * stands between writers only, so each holds the deck's brain as a writer — the hold Sleep takes (`oneJob`) — and a study,
 * an exam and a sleep of one deck are never together: the exam asks one state of knowledge. A study also holds the
 * playbook and guide it writes, so a crew's worker writing either waits for it, as it waits for the worker.
 */
object StudyClaims {
    fun study(deck: String): List<Claim> =
        if (deck.isBlank()) emptyList() else listOf(Claim("brain:$deck", write = true), Claim("playbook:$deck", write = true), Claim("guide:$deck", write = true))

    fun exam(deck: String): List<Claim> = if (deck.isBlank()) emptyList() else listOf(Claim("brain:$deck", write = true))
}
