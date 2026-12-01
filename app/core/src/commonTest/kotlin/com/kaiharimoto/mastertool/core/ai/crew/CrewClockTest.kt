package com.kaiharimoto.mastertool.core.ai.crew

import kotlin.test.Test
import kotlin.test.assertEquals

/** Phase O, O.2b: the minutes budget counts working time, folded from the log — never the night the app was closed. */
class CrewClockTest {
    private val min = 60_000L
    private var seq = 0
    private fun e(at: Long, from: String, kind: String, to: String = "", state: String? = null) = CrewEntry(++seq, at, from, to, kind, state = state)

    @Test
    fun aCrewStoppedAtTenOfThirtyAndResumedAfterTheNightHasTwentyLeft() {
        val night = 8 * 60 * min
        val log = listOf(
            e(0, "t1", CrewEntry.STARTED),
            e(10 * min, "t1", CrewEntry.PROGRESS),
            // The app closed here; the morning:
            e(10 * min + night, "t1", CrewEntry.RESUMED),
        )
        assertEquals(10 * min, CrewClock.worked(log, now = 10 * min + night, live = true))
        val used = CrewBudget(RunBudget(RunBudget.CLOCK, minutes = 30), started = 0).measure(0.0, false, CrewClock.worked(log, 10 * min + night, true)).used!!
        assertEquals(20.0, (1 - used) * 30, 0.001, "twenty minutes left")
        // Read back before the resume (not live), the open span ends at the task's last word.
        assertEquals(10 * min, CrewClock.worked(log.take(2), now = night, live = false))
    }

    @Test
    fun overlappingWorkCountsOnceAndTheRootCountsToo() {
        val log = listOf(
            e(0, CrewEntry.ROOT, CrewEntry.ROOT_BUSY),
            e(1 * min, "t1", CrewEntry.STARTED),
            e(2 * min, "t2", CrewEntry.STARTED),
            e(3 * min, CrewEntry.ROOT, CrewEntry.ROOT_IDLE),
            e(5 * min, "t1", CrewEntry.ENDED, state = CrewEntry.DONE),
            e(6 * min, "t2", CrewEntry.ENDED, state = CrewEntry.DONE),
            // Nothing works from 6 to 20: not counted.
            e(20 * min, CrewEntry.ROOT, CrewEntry.ROOT_BUSY),
            e(21 * min, CrewEntry.ROOT, CrewEntry.ROOT_IDLE),
        )
        assertEquals(7 * min, CrewClock.worked(log, now = 30 * min, live = true))
    }

    @Test
    fun timeParkedOnTheQuestionOrWaitingInTheTrayIsNotWork() {
        val log = listOf(
            e(0, "t1", CrewEntry.STARTED),
            e(4 * min, CrewEntry.SUPERVISOR, CrewEntry.BUDGET, to = CrewEntry.PERSON, state = CrewEntry.ASKED),
            e(64 * min, CrewEntry.PERSON, CrewEntry.BUDGET, state = CrewEntry.GOING_ON),
            e(70 * min, "t1", CrewEntry.WAITING),
            e(100 * min, CrewEntry.PERSON, CrewEntry.ANSWERED, to = "t1"),
            e(102 * min, "t1", CrewEntry.ENDED, state = CrewEntry.DONE),
        )
        // 4 before the question, 6 after it, 2 after the tray's answer.
        assertEquals(12 * min, CrewClock.worked(log, now = 200 * min, live = true))
    }

    /** The review of 81dc8074, 2: the root waiting on an agent that waits on the person for an hour counts none of it. */
    @Test
    fun theRootWaitingOnAnAgentInTheTrayCountsNothing() {
        val log = listOf(
            e(0, CrewEntry.ROOT, CrewEntry.ROOT_BUSY),
            e(1 * min, "t1", CrewEntry.STARTED),
            e(1 * min, CrewEntry.ROOT, CrewEntry.ROOT_WAITING),
            e(2 * min, "t1", CrewEntry.WAITING),
            e(62 * min, CrewEntry.PERSON, CrewEntry.ANSWERED, to = "t1"),
            e(63 * min, "t1", CrewEntry.ENDED, state = CrewEntry.DONE),
            e(63 * min, CrewEntry.ROOT, CrewEntry.ROOT_WOKE),
            e(64 * min, CrewEntry.ROOT, CrewEntry.ROOT_IDLE),
        )
        assertEquals(4 * min, CrewClock.worked(log, now = 100 * min, live = true))
    }

    /** The review of 81dc8074, 1: the root busy when the app closed — its span ends where the app was last alive. */
    @Test
    fun aRootBusyAtTheCloseEndsWhereTheAppWasLastAlive() {
        val night = 8 * 60 * min
        val log = listOf(
            e(0, CrewEntry.ROOT, CrewEntry.ROOT_BUSY),
            e(0, "t1", CrewEntry.STARTED),
            e(10 * min, CrewEntry.SUPERVISOR, CrewEntry.ALIVE),
            // Opened again: the marks.
            e(10 * min + night, "t1", CrewEntry.ENDED, state = CrewEntry.STOPPED),
            CrewEntry(++seq, 10 * min + night, CrewEntry.ROOT, kind = CrewEntry.ROOT_IDLE, text = CrewClock.CLOSED),
        )
        assertEquals(10 * min, CrewClock.worked(log, now = 10 * min + night + 1, live = true))
    }

    @Test
    fun anOpenSpanRunsToNowOnlyWhileLive() {
        val log = listOf(e(0, "t1", CrewEntry.STARTED), e(3 * min, "t1", CrewEntry.PROGRESS))
        assertEquals(9 * min, CrewClock.worked(log, now = 9 * min, live = true))
        assertEquals(3 * min, CrewClock.worked(log, now = 9 * min, live = false))
    }
}
