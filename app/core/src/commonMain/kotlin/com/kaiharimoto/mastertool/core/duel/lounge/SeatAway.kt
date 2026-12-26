package com.kaiharimoto.mastertool.core.duel.lounge

/**
 * Whether a friend's page comes back to a duel too late for its seat, for the page to say so (B860): a seat is kept for
 * [LoungeRules.HOLD_MS], and a phone that puts the tab away for longer comes back to find it free. The page beats while it
 * runs, since one that slept hears that its connection closed only as it wakes.
 */
class SeatAway(now: Long) {
    private var beat = now
    private var slept: LongRange? = null
    private var room: String? = null
    private var at = 0L

    /** The page is awake at [now]. */
    fun beats(now: Long) {
        if (now - beat >= ASLEEP_MS) slept = beat..now
        beat = maxOf(beat, now)
    }

    /** The connection of [member] went, as it is known at [now]: the seat they had in a duel is remembered, the first time. */
    fun dropped(lounge: Lounge, member: String?, now: Long) {
        beats(now)
        if (room != null || member == null) return
        val r = lounge.room(lounge.member(member)?.room)?.takeIf { it.on && it.seated(member) != null } ?: return
        room = r.id
        at = slept?.takeIf { now - it.last < ASLEEP_MS }?.first ?: now
    }

    /** What the page says while it tries to come back, as it stands at [now]: of a seat only while one of theirs is kept. */
    fun returning(now: Long): String =
        if (room != null && now - at < LoungeRules.HOLD_MS) "$RETURNING your seat is kept for you." else RETURNING

    /** Told at [now] where they are: [WORDS] when they came back without the seat they had and its duel goes on, else null. */
    fun back(lounge: Lounge, seat: Int?, now: Long): String? {
        val left = lounge.room(room)
        val had = room != null
        room = null
        return WORDS.takeIf { had && seat == null && now - at >= LoungeRules.HOLD_MS && left?.on == true }
    }

    private val Room.on: Boolean get() = playing || siding

    companion object {
        const val RETURNING = "Reconnecting to kai's computer…"
        const val WORDS = "You were away longer than a seat is kept, which is three minutes. If it is still free, sit down again in the Lobby."
        /** The pause between beats, and how long without one is a page asleep: a page in the background beats once a minute. */
        const val BEAT_MS = 5_000L
        const val ASLEEP_MS = 90_000L
    }
}
