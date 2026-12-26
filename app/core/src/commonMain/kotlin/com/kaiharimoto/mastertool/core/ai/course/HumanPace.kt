package com.kaiharimoto.mastertool.core.ai.course

/**
 * How fast the study may load pages: as a person reads, never faster (Metafy's Code of Conduct forbids automated access
 * that "sends more request messages … than a human can produce in the same period of time"). A page at most every
 * [MIN_GAP_MS] plus a jitter, and [DAILY] pages a day.
 */
object HumanPace {
    const val MIN_GAP_MS = 12_000L
    const val JITTER_MS = 18_000L
    const val DAILY = 150
    private const val DAY_MS = 86_400_000L

    /** How long to wait before the next page, given the last load at [last] (0: none yet) and [roll] in 0..1. */
    fun wait(last: Long, now: Long, roll: Double): Long {
        if (last <= 0) return 0
        val gap = MIN_GAP_MS + (JITTER_MS * roll.coerceIn(0.0, 1.0)).toLong()
        // No longer than the gap: with the clock set back it would be as long as it was set back (B1329).
        return (last + gap - now).coerceIn(0, gap)
    }

    /** [course] with one more page loaded at [now], the count starting again on a new day. */
    fun loaded(course: Course, now: Long): Course {
        val day = now / DAY_MS
        return if (counts(course.loadsDay, day)) course.copy(loads = course.loads + 1) else course.copy(loadsDay = day, loads = 1)
    }

    /** Whether today's pages are spent: the study rests until tomorrow. */
    fun spent(course: Course, now: Long): Boolean = spent(course.loadsDay, course.loads, now)

    /** The same of [loads] pages counted on the day [kept]. */
    fun spent(kept: Long, loads: Int, now: Long): Boolean = counts(kept, now / DAY_MS) && loads >= DAILY

    /** Whether pages counted on the day [kept] still count on [day]: where the clock is set back over midnight too (B1306). */
    fun counts(kept: Long, day: Long): Boolean = kept - day in 0L..1L

    /** How long until the next day begins, when [spent]. */
    fun untilTomorrow(now: Long): Long = DAY_MS - now % DAY_MS
}
