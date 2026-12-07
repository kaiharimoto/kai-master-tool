package com.kaiharimoto.mastertool.core.perf

/**
 * The memory guard's decisions (`docs/PERFORMANCE.md` §1): what the app does when its own memory (Windows' private
 * bytes, resident memory elsewhere) has grown past what it ever needs. Neue 1.2.18 grew a native leak to 52 GB and took
 * kai's PC down with it. The guard is for the day something leaks again: it says so, and restarts the app cleanly when
 * nobody is using it, before the computer suffers. Pure, so every threshold and every refusal is tested.
 */
object MemoryGuard {
    /** The thresholds, in MB, for a computer with [physicalMb] of memory and a commit limit of [commitLimitMb] (null: unknown). */
    data class Limits(val warnMb: Long, val restartMb: Long, val ceilingMb: Long)

    fun limits(physicalMb: Long, commitLimitMb: Long?): Limits {
        val warn = maxOf(WARN_FLOOR_MB, physicalMb / 4)
        val restart = maxOf(RESTART_FLOOR_MB, physicalMb / 2)
        // The last stop before the computer itself suffers: three quarters of what it can commit (RAM and pagefile).
        val ceiling = maxOf(restart * 2, ((commitLimitMb ?: (physicalMb * 2)) * 3) / 4)
        return Limits(warn, restart, ceiling)
    }

    /** What is going on in the app now, as far as the guard cares. */
    data class Scene(
        /** No input for [IDLE_MS] or more. */
        val idle: Boolean,
        /** Something must not be cut short: Ai running, a crew, campaign or study, a recording, a networked table. */
        val busy: Boolean,
    )

    enum class Act {
        /** Nothing to do. */
        NONE,

        /** Write it down once: over the warning. */
        WARN,

        /** Tell the person, with a Restart button: over the restart threshold while they are using it. */
        NOTE,

        /** Flush everything and start again: over the restart threshold with nobody there, or past the ceiling. */
        RESTART,
    }

    /** What the guard remembers between minutes. */
    data class Memory(
        val warned: Boolean = false,
        val notedAt: Long? = null,
        /** When the guard restarted the app before, newest last (read from the crash journal). */
        val restarts: List<Long> = emptyList(),
    )

    /**
     * The act for [privateMb] now, at [now] ms. [commitFreeMb] is what the computer can still commit, where known: over
     * the restart line with less than [COMMIT_FLOOR_MB] of it left is as good as the ceiling, since other programs hold
     * the rest of the limit.
     */
    fun decide(privateMb: Long, limits: Limits, scene: Scene, memory: Memory, now: Long, commitFreeMb: Long? = null): Act {
        val looping = memory.restarts.count { now - it < LOOP_WINDOW_MS } >= LOOP_MAX
        val pastCeiling = privateMb >= limits.ceilingMb ||
            (privateMb >= limits.restartMb && commitFreeMb != null && commitFreeMb < COMMIT_FLOOR_MB)
        return when {
            pastCeiling && !looping -> Act.RESTART
            privateMb >= limits.restartMb && scene.idle && !scene.busy && !looping -> Act.RESTART
            privateMb >= limits.restartMb && (memory.notedAt == null || now - memory.notedAt >= NOTE_EVERY_MS) -> Act.NOTE
            privateMb >= limits.warnMb && !memory.warned -> Act.WARN
            else -> Act.NONE
        }
    }

    /** The memory after [act] at [now]. */
    fun after(memory: Memory, act: Act, now: Long): Memory = when (act) {
        Act.NONE -> memory
        Act.WARN -> memory.copy(warned = true)
        Act.NOTE -> memory.copy(warned = true, notedAt = now)
        Act.RESTART -> memory.copy(warned = true, restarts = memory.restarts + now)
    }

    /** Whether this reading is past the ceiling (a restart even in use, after a recovery copy of unsaved work). */
    fun pastCeiling(privateMb: Long, limits: Limits, commitFreeMb: Long?): Boolean =
        privateMb >= limits.ceilingMb || (privateMb >= limits.restartMb && commitFreeMb != null && commitFreeMb < COMMIT_FLOOR_MB)

    /** Less than this the computer can still commit, over the restart line: the ceiling. */
    const val COMMIT_FLOOR_MB = 3_072L

    const val WARN_FLOOR_MB = 4_096L
    const val RESTART_FLOOR_MB = 8_192L

    /** No input for this long is "nobody using it". */
    const val IDLE_MS = 10 * 60_000L

    /** The note while someone uses it, at most this often. */
    const val NOTE_EVERY_MS = 60 * 60_000L

    /** At most [LOOP_MAX] restarts in [LOOP_WINDOW_MS]: past that it only notes, so a fast leak cannot make a restart loop. */
    const val LOOP_MAX = 2
    const val LOOP_WINDOW_MS = 6 * 60 * 60_000L
}

/**
 * Memory that keeps rising (`docs/PERFORMANCE.md` §1): the fingerprint of a leak on a big machine that never reaches a
 * threshold. A minute's reading is added each minute. It is rising when the process grew at least [RISE_MB_PER_MIN] a
 * minute, every minute, for [MINUTES] minutes in a row, while the heap stayed within [HEAP_FLAT_MB]: memory outside the
 * heap, growing steadily. Pure.
 */
class MemoryRise {
    private val process = ArrayDeque<Long>()
    private val heap = ArrayDeque<Long>()

    /** Adds a minute's reading; true when the last [MINUTES] minutes rose as a leak does. */
    fun add(processMb: Long, heapMb: Long): Boolean {
        process.addLast(processMb)
        heap.addLast(heapMb)
        while (process.size > MINUTES + 1) {
            process.removeFirst()
            heap.removeFirst()
        }
        if (process.size < MINUTES + 1) return false
        val p = process.toList()
        val steady = (1 until p.size).all { p[it] - p[it - 1] >= RISE_MB_PER_MIN }
        val flat = heap.max() - heap.min() <= HEAP_FLAT_MB
        return steady && flat
    }

    /** MB a minute over the readings held. */
    fun perMinute(): Long = if (process.size < 2) 0 else (process.last() - process.first()) / (process.size - 1)

    companion object {
        const val MINUTES = 10
        const val RISE_MB_PER_MIN = 30L
        const val HEAP_FLAT_MB = 256L
    }
}

