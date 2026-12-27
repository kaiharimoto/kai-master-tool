package com.kaiharimoto.mastertool.core.duel.lounge

import kotlin.test.Test
import kotlin.test.assertEquals

/** B860: a friend back too late for the seat they had is told why it is gone, and nobody else is told anything. */
class SeatAwayTest {
    private val hold = LoungeRules.HOLD_MS
    private val playing = Lounge(
        members = listOf(Member("ash", "Ash", room = "r"), Member("kim", "Kim", room = "r")),
        rooms = listOf(Room("r", "Locals", seats = listOf(Seat("ash"), Seat("mira")), playing = true)),
    )
    private val gone = playing.copy(rooms = playing.rooms.map { it.copy(seats = listOf(Seat(), Seat("mira"))) })

    private fun told(member: String = "ash", before: Lounge = playing, after: Lounge = gone, seat: Int? = null, for_: Long = hold): String? =
        SeatAway(0).run { dropped(before, member, 1_000); back(after, seat, 1_000 + for_) }

    @Test
    fun onlyASeatLostToTimeIsSpokenOf() {
        assertEquals(SeatAway.WORDS, told())
        assertEquals(null, told(for_ = hold - 1), "too soon to have lost it so")
        assertEquals(null, told(seat = 0), "still theirs")
        assertEquals(null, told(member = "kim"), "a watcher had none")
        assertEquals(null, told(after = gone.copy(rooms = emptyList())), "its room went")
        val over = { l: Lounge -> l.copy(rooms = l.rooms.map { it.copy(playing = false) }) }
        assertEquals(null, told(after = over(gone)), "its duel is over")
        assertEquals(null, told(before = over(playing)), "no duel, no seat kept")
        assertEquals(null, SeatAway(0).back(gone, null, hold * 2), "never dropped")
    }

    @Test
    fun aSeatIsSaidToBeKeptOnlyWhileOneIs() {
        val kept = "${SeatAway.RETURNING} your seat is kept for you."
        SeatAway(0).run {
            dropped(playing, "ash", 1_000)
            assertEquals(kept, returning(1_000 + hold - 1))
            assertEquals(SeatAway.RETURNING, returning(1_000 + hold))
        }
        assertEquals(SeatAway.RETURNING, SeatAway(0).run { dropped(playing, "kim", 1_000); returning(2_000) }, "a watcher has none")
        assertEquals(SeatAway.RETURNING, SeatAway(0).run { beats(5_000); dropped(playing, "ash", 5_000 + hold); returning(5_000 + hold) }, "slept for longer")
    }

    @Test
    fun aPageThatSleptCountsFromWhenItFellAsleep() {
        // The close is heard first, or a beat is.
        for (beatFirst in listOf(false, true)) SeatAway(0).run {
            beats(5_000)
            val woke = 5_000 + hold
            if (beatFirst) beats(woke)
            dropped(playing, "ash", woke + 10)
            assertEquals(SeatAway.WORDS, back(gone, null, woke + 500))
        }
    }

    @Test
    fun aSleepLongPastIsNotCounted() {
        SeatAway(0).run {
            beats(hold)
            for (at in 1..40) beats(hold + at * SeatAway.BEAT_MS)
            val now = hold + 40 * SeatAway.BEAT_MS
            dropped(playing, "ash", now)
            assertEquals(null, back(gone, null, now + 2_000))
        }
    }

    @Test
    fun eachDropIsCountedFromItsFirst() {
        SeatAway(0).run {
            dropped(playing, "ash", 1_000)
            dropped(playing, "ash", hold)
            assertEquals(SeatAway.WORDS, back(gone, null, 1_000 + hold))
            assertEquals(null, back(gone, null, hold * 3), "said once")
        }
    }
}
