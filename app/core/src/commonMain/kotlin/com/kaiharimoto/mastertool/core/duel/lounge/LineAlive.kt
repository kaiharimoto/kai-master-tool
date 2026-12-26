package com.kaiharimoto.mastertool.core.duel.lounge

/**
 * Whether a friend's line still carries anything. One whose phone goes from the Wi-Fi to its own line, or whose router is started
 * again, may be left with a line that is dead and not known to be: the browser tells its page nothing for minutes, the page reads
 * *Online*, and the host, which lets go of the line after 40 seconds, frees the seat three minutes later. So a page that has heard
 * nothing for a while asks, and one that is not answered opens another line. A browser never tells a page of the door's own pings.
 */
class LineAlive {
    private var heard = 0L
    private var looked = 0L
    /** Asked since, and nothing heard after it. */
    private var asked: Long? = null
    /** The host has answered one: only then does silence say anything. */
    private var answers = false
    private var first = true

    /** What a look at it comes to. */
    enum class Does { NOTHING, ASK, LET_GO }

    /** Another line, let in at [now]. */
    fun opened(now: Long) {
        heard = now
        looked = now
        asked = null
        answers = false
        first = true
    }

    /** Something came over it at [now]: the answer to an asking ([beat]), or anything else. */
    fun hears(now: Long, beat: Boolean) {
        heard = now
        asked = null
        if (beat) answers = true
    }

    /** Looked at every [LOOK_MS]: what to do at [now]. A page that slept, or whose timers hardly run, asks again before it says that nobody answers. */
    fun looks(now: Long): Does {
        val late = now - looked >= LATE_MS
        looked = now
        val at = asked
        if (at != null && !late) return if (answers && now - at >= SILENT_MS) Does.LET_GO else Does.NOTHING
        if (at == null && !first && now - heard < QUIET_MS) return Does.NOTHING
        first = false
        asked = now
        return Does.ASK
    }

    companion object {
        const val LOOK_MS = 5_000L
        /** How long nothing is heard before the page asks. */
        const val QUIET_MS = 10_000L
        /** How long an asking may go unanswered: a bad line's worst waits are shorter. */
        const val SILENT_MS = 15_000L
        private const val LATE_MS = 3 * LOOK_MS
    }
}
