package com.kaiharimoto.mastertool.core.ai.usage

/**
 * A plan's limits as the plan itself says them (Phase O, O.2; `docs/phases/O.md` §7.5): the share of a window used and
 * when it resets. The readers are a seam: each source reads what a real capture of it showed, and nothing else.
 *
 * **No reader is written yet** (the review of O.2's plan, 2026-12-01): a reader lands with a real capture from kai's own
 * plan as its test resource, every id scrubbed — never from documentation alone, and never from a sign-in that is not
 * the person's. Until then [read] answers [none], and every place that shows a plan's use says so and shows the app's own
 * tally ([Spend.plan]) as the estimate it is.
 */
object PlanUsage {
    /** One window of a plan's limit: "five_hour", "seven_day" …, its share used in percent and when it resets (ms). */
    data class Window(val kind: String, val usedPercent: Double, val resetsAt: Long? = null)

    /** A reading, with where it came from — said beside its numbers. Empty [windows] is no reading. */
    data class Reading(val source: String, val windows: List<Window> = emptyList(), val at: Long = 0L) {
        val week: Window? get() = windows.firstOrNull { it.kind == SEVEN_DAY }
    }

    /** A source that can read a plan's limits from something the plan's app wrote; null when it cannot read it. */
    fun interface Reader {
        fun read(text: String, at: Long): Reading?
    }

    const val FIVE_HOUR = "five_hour"
    const val SEVEN_DAY = "seven_day"

    /** The readers, best first. Empty until a capture lands (see the class's words). */
    val readers: List<Pair<String, Reader>> = emptyList()

    /** What is said where a plan's own reading would stand. */
    const val NONE_WORDS = "No reading from the plan yet: the app's own tally, an estimate."

    fun none(at: Long): Reading = Reading(source = "none", at = at)

    /** The first reader that reads [text], else [none]. */
    fun read(text: String?, at: Long): Reading =
        text?.let { t -> readers.firstNotNullOfOrNull { (_, r) -> r.read(t, at)?.takeIf { it.windows.isNotEmpty() } } } ?: none(at)
}
