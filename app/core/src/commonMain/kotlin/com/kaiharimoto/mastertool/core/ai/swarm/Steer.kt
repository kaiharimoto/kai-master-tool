package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source

/**
 * The person's steer marks (Phase X, `X.md` §10.3): signed messages from the phone, applied by the desk — a `Steer` entry in
 * the campaign's log, and a gain on where work goes (§7.5). **A mark moves work, never a rating.** A mark decays by half each
 * cycle unless renewed; ENOUGH holds its target at nothing until lifted. A WRONG with words is the person's correction: kept
 * as their own item (source "the person", `steer:<n>`), so G6 and H1 protect it.
 */
object Steer {
    const val PRIORITY = "PRIORITY"
    const val DEEPER = "DEEPER"
    const val QUESTION = "QUESTION"
    const val WRONG = "WRONG"
    const val ENOUGH = "ENOUGH"
    const val LIFT = "LIFT"

    /** One mark as the log keeps it. */
    data class Mark(val n: Int, val target: String, val mark: String, val words: String, val cycle: Int, val at: Long = 0)

    /** The multiplier a fresh mark gives its target's gain. */
    fun gain(mark: String): Double = when (mark) {
        PRIORITY -> 4.0
        DEEPER -> 3.0
        QUESTION -> 2.0
        ENOUGH -> 0.0
        else -> 1.0
    }

    /** The marks in [log], each target's latest only. */
    fun marks(log: List<CampaignEntry>): List<Mark> =
        log.filter { it.kind == CampaignKinds.STEER }.sortedBy { it.n }.associateBy { it.target }.values
            .map { Mark(it.n, it.target, it.part, it.why, it.cycle, it.at) }.filter { it.mark != LIFT }

    /** [target]'s multiplier at [cycle]: a mark's pull halves each cycle since it was made; ENOUGH stays at nothing. */
    fun multiplier(marks: List<Mark>, target: String, cycle: Int): Double {
        val m = marks.lastOrNull { it.target == target } ?: return 1.0
        if (m.mark == ENOUGH) return 0.0
        val g = gain(m.mark)
        val age = (cycle - m.cycle).coerceAtLeast(0)
        var pull = g - 1.0
        repeat(age) { pull /= 2 }
        return 1.0 + pull
    }

    /** The targets whose re-check goes first: each WRONG's. */
    fun recheckFirst(marks: List<Mark>): List<String> = marks.filter { it.mark == WRONG }.map { it.target }

    /**
     * Each WRONG mark's lines to re-check first (the X.4 review), stale or not: [linesOf] names a target's lines with when each
     * was last checked. A mark is retired once every one of its lines has been checked since the mark was made.
     */
    fun wrongLines(marks: List<Mark>, linesOf: (String) -> List<Pair<String, Long>>): List<String> =
        marks.filter { it.mark == WRONG }.flatMap { m -> linesOf(m.target).filter { (_, checkedAt) -> checkedAt < m.at }.map { it.first } }.distinct()

    /**
     * A WRONG's words as the person's own playbook entry, never reworded: a principle about [target]. Its title names the day
     * and the mark (the on-path review): a second correction on the same part is its own entry, never a twin the playbook
     * drops.
     */
    fun correction(words: String, target: String, steer: Int, day: String): PlaybookEdits.Draft = PlaybookEdits.Draft(
        kind = Play.Kind.PRINCIPLE,
        title = "Your correction on ${target.take(80)}, $day (mark $steer)",
        body = words.trim(),
        sources = listOf(Source("the person, $day", "steer:$steer")),
        confidence = Play.Confidence.STATED,
    )
}
