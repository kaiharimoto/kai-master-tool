package com.kaiharimoto.mastertool.core.ai.crew

/**
 * A crew that keeps going until its work is done, not until its root says so (`docs/operator/REDTEAM.md` G1;
 * IMPROVEMENTS #1, #12, #14). When a profiled crew's root ends an answer with budget left, the supervisor — the app's code —
 * decides whether to cue it again: when it ran out of rounds mid-work (#12), or when its own plan (`todo_write`) or the
 * profile's parts still have something open (#1), when it has no plan, or when a crew that may write marked all of it done with
 * nothing written (B1399). The cue is the app's words, marked as the app's ([BY]), never the person's.
 *
 * Bounded (AUTONOMY A6): never after the person's Stop or an error; never past the budget; a stop after [NO_CHANGE] cues in
 * a row that changed nothing (no write, no agent started or ended); and at most [CUES_MAX] cues a run. A part is done only
 * when the plan marks it [x]: the model saying "done" elsewhere changes nothing, and marking one done can only end a run
 * sooner. Pure.
 */
object CrewCarryOn {
    /** [com.kaiharimoto.mastertool.core.ai.ChatTurn.by] for the supervisor's cue: the app's words, never the person's. */
    const val BY = "app:crew"

    /** At the front of the cue: who speaks, for the model and for an older build that does not know [BY]. */
    const val LEAD = "The app (the crew's supervisor): "

    const val NO_CHANGE = 3
    const val CUES_MAX = 40

    /** How long an unattended run waits for a provider that is busy, limited or out of reach before its root is cued again, as a campaign waits. */
    const val WAIT_MS = 20 * 60_000L

    /** How many such waits in a row, with no answer between them, end the run: a day of them. */
    const val WAITS_MOST = 72

    /** What the root is cued with after such a wait. It is none of the cues that are counted: nothing was asked in vain. */
    val WAITED: String by lazy { lead("The provider was busy or could not be reached, and your swarm waited for it: carry on where you were.") }

    /** What the panel says while it waits; [at] is the time of day it asks again. */
    fun waits(at: String): String = "The provider is busy or could not be reached. It is asked again at $at."

    /**
     * Whether a root's failed answer is waited out: in a run that uses its whole budget unattended, while that lasts, where what went
     * wrong [passes] by itself. A refused key, no credit left or a request the provider calls wrong does not.
     */
    fun waitsOut(profile: RunProfile, passes: Boolean, stopped: Boolean, budgetLeft: Boolean): Boolean =
        passes && !stopped && budgetLeft && !profile.asksNearEnd

    // Why a root's run ended, as its crew's log keeps it (the coordinator, G1): each a sentence, read by kai and by Claude.
    const val DONE = "its work is done: every part and item of its plan is marked done"
    const val STOPPED = "the person stopped it"
    const val FAILED = "its answer ended in an error"
    const val SPENT = "its budget is spent"
    const val SILENT = "its provider did not answer for a day"
    const val UNREACHED = "its connection was removed while it waited for the provider"

    /** What the supervisor remembers of a run's cues: how many, and the work counted at the last one. */
    data class Memo(val cues: Int = 0, val unchanged: Int = 0, val changes: Long = -1)

    sealed interface Next {
        /**
         * Let the run end; [why] says why it ended short when it did (said to Claude as a notice), null when it did not;
         * [reason] is why it ended, always, as the crew's log keeps it ([CrewEntry.why]).
         */
        data class End(val why: String? = null, val reason: String = DONE) : Next

        /** Cue the root again with [words]. */
        data class Cue(val words: String, val memo: Memo) : Next
    }

    /**
     * What follows a root's answer. [plan] is the root's own checklist as it last sent it ("[ ] …", "[>] …", "[x] …");
     * [parts] the profile's; [changes] the work counted now (writes, agents started and ended). [writes]: whether the crew may
     * write at all; one that only looks has done what it marks done. [timed]: whether it is to use its
     * budget: not a lesson's own crew, which has none, nor one started for a question that may only look; those are over with their answer.
     */
    fun next(
        parts: List<String>,
        plan: List<String>,
        outOfSteps: Boolean,
        budgetLeft: Boolean,
        stopped: Boolean,
        failed: Boolean,
        changes: Long,
        memo: Memo,
        writes: Boolean = true,
        timed: Boolean = true,
    ): Next {
        if (stopped) return Next.End(reason = STOPPED)
        if (failed) return Next.End(reason = FAILED)
        if (!budgetLeft) return Next.End(reason = SPENT)
        val open = open(parts, plan)
        val planned = plan.any { body(it).isNotEmpty() }
        if (!outOfSteps && open.isEmpty() && (!timed || planned && (changes > 0 || !writes))) return Next.End()
        // A strict rise over the last cue (the second review, L9): an undo and a write back again are no change.
        val unchanged = if (changes <= memo.changes) memo.unchanged + 1 else 0
        if (unchanged >= NO_CHANGE) {
            val why = "the supervisor stopped cueing: $NO_CHANGE cues in a row changed nothing" + if (outOfSteps) " (out of rounds)" else ""
            return Next.End(why, why)
        }
        if (memo.cues >= CUES_MAX) "the supervisor stopped cueing after $CUES_MAX cues".let { return Next.End(it, it) }
        // The most it has been: an undo and the same write again never count as a rise.
        val next = Memo(memo.cues + 1, unchanged, maxOf(memo.changes, changes))
        val todo = open.take(3).joinToString("; ")
        val words = when {
            outOfSteps -> "You ran out of rounds mid-work and the swarm's budget is not spent: carry on where you were." +
                if (open.isNotEmpty()) " Still open: $todo." else ""
            !planned && open.isEmpty() -> "You have no plan, and the swarm's budget is not spent: set out what there is to do with todo_write, carry on, and mark each item [x] once it is done."
            open.isEmpty() -> "Your plan is marked done, and nothing was written. Write what was found where it belongs, or set out what is still to do with todo_write, and carry on."
            else -> "Not done yet — still open: $todo. Carry on, and mark each part [x] in your plan (todo_write), in its own words, once it is done."
        }
        return Next.Cue(lead(words), next)
    }

    /** The profile's parts not marked done in [plan], then the plan's own open items, each once. */
    fun open(parts: List<String>, plan: List<String>): List<String> {
        val own = parts.map { it.trim() }.filter { it.isNotEmpty() }
        val keys = own.map(::key)
        // An item is one part's: the one it says the most of, so "Siding - going second" is not "Siding" where both are parts.
        val done = plan.filter { done(it) }.mapNotNull { item ->
            key(body(item)).let { d -> keys.filter { k -> d == k || TAILS.any { d.startsWith(k + it) } }.maxByOrNull { it.length } }
        }.toSet()
        val partsOpen = own.filter { key(it) !in done }
        val planOpen = plan.filter { !done(it) }.map { body(it) }.filter { it.isNotEmpty() }
        return (partsOpen + planOpen).distinctBy { it.lowercase() }
    }

    /** The plan a run begins with when its profile has parts: each part to do. */
    fun seed(parts: List<String>): List<String> = parts.map { it.trim() }.filter { it.isNotEmpty() }.map { "[ ] $it" }

    /**
     * What an item or a part says, however it is written: its case, its number ("2. ") and its closing stop aside. An item is
     * a part's own when it says the same, alone or with what came of it after a dash or in brackets ([TAILS]) — never when it
     * only holds the part's words: "[x] Read the siding notes" ended a crew whose part "Siding" was never begun (B417).
     */
    private fun key(words: String): String {
        val said = words.replace("*", "").trim().lowercase()
        val number = said.takeWhile { it in '0'..'9' }
        val rest = said.drop(number.length)
        val bare = if (number.isNotEmpty() && (rest.startsWith(". ") || rest.startsWith(") "))) rest.drop(2).trim() else said
        return bare.trimEnd('.', ':', ';', ',').trim().ifEmpty { said }
    }

    private val TAILS = listOf(" \u2014 ", " \u2013 ", " - ", " (")

    private fun done(item: String): Boolean = item.trimStart().let { it.startsWith("[x]", ignoreCase = true) }

    private fun body(item: String): String = item.trim().removePrefix("[ ]").removePrefix("[>]").removePrefix("[x]").removePrefix("[X]").trim()

    /** [words] as the cue is kept: led by [LEAD], once. */
    fun lead(words: String): String = if (words.startsWith(LEAD)) words else LEAD + words
}
