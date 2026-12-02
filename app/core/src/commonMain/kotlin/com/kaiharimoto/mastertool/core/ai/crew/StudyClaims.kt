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

    /**
     * The profile a study's own crew runs under (h2b, checklist 1): Study's, its scope the study's deck and its one course
     * (`course:<id>`, never every course), with no budget of its own — a study has no spending cap (1.1.46) — and its asks
     * waiting for the person.
     */
    fun profile(deck: String, course: String): RunProfile =
        RunProfile.preset(RunProfile.STUDY, deck = deck).copy(scope = listOf("deck:$deck", ScopeTargets.course(course)), budget = RunBudget())

    /**
     * The profile a Fine Tuning self-study's crew runs under (h2c): Study's, its scope the deck alone, no budget of its own.
     * Its questions come to the person as the panel's do (checklist 6: the person's own Fine Tuning path unchanged).
     */
    fun tuneProfile(deck: String): RunProfile =
        RunProfile.preset(RunProfile.STUDY, deck = deck).copy(scope = listOf("deck:$deck"), budget = RunBudget())

    /** A self-study conversation's holder on the board, each run its own beside it (`#<run>`): one of the app's own jobs. */
    fun tuneHolder(session: String): String = "study/tune-$session"

    fun exam(deck: String): List<Claim> = if (deck.isBlank()) emptyList() else listOf(Claim("brain:$deck", write = true))
}
