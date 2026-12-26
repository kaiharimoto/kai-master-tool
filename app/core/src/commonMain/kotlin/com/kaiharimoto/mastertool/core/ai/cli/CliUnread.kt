package com.kaiharimoto.mastertool.core.ai.cli

/**
 * What a command-line app was sent and has not begun on yet, the oldest first (B470, B480). Its first message is read by whatever
 * begins first. Words written to it while it works are read by the first message that begins after a tool's answer or an answer's
 * end ([ClaudeStream.turnings]), and never by the message under way.
 *
 * Its lines come to us a moment after they are written: one that says such a turning, right after we wrote, may have been on its way
 * before, and the message after it begun without our words. Then they count as read once that message calls a tool, which may be
 * what they asked for, or comes to its own turning. Stopped before that, they are told again: rather twice, with nothing done
 * about them, than never.
 */
class CliUnread {
    /** Words written: read by a message begun after the turning [after]; written at [at]. */
    private class Written(val after: Int, val at: Long) {
        /** A line may have crossed them. */
        var doubted = false

        /** A message has begun since that may have read them. */
        var begun = false
    }

    private val unread = arrayListOf(Written(0, 0))
    private var steps = 0
    private var turnings = 0

    /** Words written at [now], in ms by a clock that only goes on. */
    fun written(now: Long) {
        unread += Written(turnings + 1, now)
    }

    /**
     * A line read at [now], what has been begun and settled by then, and whether it [calls] a tool. How many are still unread,
     * where some were taken.
     */
    fun line(steps: Int, turnings: Int, calls: Boolean, now: Long): Int? {
        val stepped = steps > this.steps
        val turned = turnings > this.turnings
        unread.forEach { if (it.after in this.turnings + 1..turnings && now - it.at < CROSSING_MS) it.doubted = true }
        this.steps = steps
        this.turnings = turnings
        val had = unread.size
        unread.removeAll { words ->
            when {
                words.after > turnings -> false
                !words.doubted -> stepped
                turned && words.begun -> true
                else -> {
                    words.begun = words.begun || stepped
                    calls && words.begun
                }
            }
        }
        return unread.size.takeIf { it < had }
    }

    companion object {
        /** How long a line may have been on its way to us, on a busy computer. */
        const val CROSSING_MS = 100L
    }
}
