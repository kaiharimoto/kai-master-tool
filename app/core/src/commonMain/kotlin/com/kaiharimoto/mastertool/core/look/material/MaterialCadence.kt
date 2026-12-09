package com.kaiharimoto.mastertool.core.look.material

/**
 * Material's time (MATERIAL.md §4.1, §5): one monotonic clock that does not run while the ground rests, cut into steps.
 *
 * - Awake time is wall time less every rest, so a rest of a minute or a night is no time at all to the ground.
 * - Awake, a step is due every [periodNs] (15 a second). The remainder carries, so the cadence is steady; a late step is never
 *   made up twice (the next is due a whole period after it); a step's span is capped at four steps.
 * - A wake starts the cadence afresh: the first step comes one period later and spans one step.
 *
 * Wall times are any monotonic nanoseconds the caller has (the frame clock, `System.nanoTime`). Not thread-safe.
 */
class MaterialCadence(val periodNs: Long = 1_000_000_000L / MaterialTables.STEPS) {
    private var started = false
    private var restedNs = 0L
    private var restFrom = -1L
    private var lastStep = 0L
    private var due = 0L
    private var wokeWall = 0L

    val resting: Boolean get() = restFrom >= 0

    /** Awake nanoseconds at wall time [wallNs]: everything but the rests (a rest under way counts up to its start). */
    fun awake(wallNs: Long): Long = (if (restFrom >= 0) restFrom else wallNs) - restedNs

    /** Awake milliseconds, the `now` the ground's pointer and ease read. */
    fun nowMs(wallNs: Long): Double = awake(wallNs) / 1e6

    /**
     * Awake milliseconds of an input that came at [wallNs]: an input from before the last wake (the one that woke it) enters
     * at the wake's own awake time (MATERIAL.md §5: "a pointer move enters the pointer's state at the awake time").
     */
    fun nowMsAt(wallNs: Long): Double = awake(maxOf(wallNs, wokeWall)) / 1e6

    /** The first step's moment: the ground takes one step at once, of span 0. */
    fun start(wallNs: Long) {
        started = true
        restedNs = wallNs
        restFrom = -1
        wokeWall = wallNs
        lastStep = 0
        due = periodNs
    }

    fun rest(wallNs: Long) {
        if (restFrom < 0) restFrom = wallNs
    }

    fun wake(wallNs: Long) {
        if (restFrom < 0) return
        restedNs += wallNs - restFrom
        restFrom = -1
        wokeWall = wallNs
        val a = awake(wallNs)
        lastStep = a
        due = a + periodNs
    }

    /** Nanoseconds of wall time until the next step is due: 0 when due now, [Long.MAX_VALUE] while resting or not started. */
    fun dueIn(wallNs: Long): Long = if (!started || restFrom >= 0) Long.MAX_VALUE else maxOf(0L, due - awake(wallNs))

    /**
     * The step due at [wallNs], if one is: how many steps of time it spans (1.0 on cadence, at most 4), the cadence moved on.
     * Null while resting, before [start], or before the step is due.
     */
    fun take(wallNs: Long): Double? {
        if (!started || restFrom >= 0) return null
        val a = awake(wallNs)
        if (a < due) return null
        val span = minOf(a - lastStep, 4 * periodNs)
        lastStep = a
        due += periodNs
        if (due <= a) due = a + periodNs
        return span.toDouble() / periodNs
    }

    companion object {
        /** Seconds of ground time a step of [steps] spans: `material.js`'s `speed × rate / 15` for one step. */
        fun groundDt(settings: MaterialSettings, rate: Double, steps: Double): Double = settings.speed * rate * steps / MaterialTables.STEPS

        /** Seconds of awake time a step of [steps] spans, which the pointer's ease reads (`1 / 15` for one step). */
        fun awakeDt(steps: Double): Double = steps / MaterialTables.STEPS
    }
}
