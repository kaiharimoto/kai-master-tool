package com.kaiharimoto.mastertool.core.async

import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Delay
import kotlinx.coroutines.InternalCoroutinesApi
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlin.coroutines.CoroutineContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** B1224: a limit in time is one of the time this computer is awake. */
class AwakeTest {
    /** A computer whose clock runs on while its lid is shut: what waited for a time that went by meanwhile is due as it opens, once. */
    @OptIn(InternalCoroutinesApi::class)
    private class Laptop : CoroutineDispatcher(), Delay {
        private var time = 0L
        private val ready = ArrayDeque<Runnable>()
        private val waits = mutableListOf<Pair<Long, CancellableContinuation<Unit>>>()

        override fun dispatch(context: CoroutineContext, block: Runnable) { ready += block }

        override fun scheduleResumeAfterDelay(timeMillis: Long, continuation: CancellableContinuation<Unit>) { waits += time + timeMillis to continuation }

        fun passes(ms: Long) {
            settle()
            time += ms
            waits.filter { it.first <= time }.also(waits::removeAll).forEach { (_, c) -> if (c.isActive) with(c) { resumeUndispatched(Unit) } }
            settle()
        }

        fun settle() { while (true) (ready.removeFirstOrNull() ?: return).run() }
    }

    private val minute = 60_000L
    private val night = 8 * 60 * minute

    @Test
    fun aNightIsOneBeatOfALimit() {
        val laptop = Laptop()
        val scope = CoroutineScope(laptop)
        val plain = scope.async { Awake.delay(minute); "over" }
        val worked = scope.async { Awake.within(minute) { awaitCancellation() } }
        laptop.passes(night)
        repeat(2) { laptop.passes(15_000) }
        assertFalse(plain.isCompleted || worked.isCompleted, "three of its four beats, however long the first")
        laptop.passes(15_000)
        assertTrue(plain.isCompleted && worked.isCompleted)
        assertNull(worked.getCompleted())
    }

    @Test
    fun whatIsDoneInTimeIsHadAsItIsDone() {
        val laptop = Laptop()
        val answer = CompletableDeferred<String>()
        val scope = CoroutineScope(laptop)
        val within = scope.async { Awake.within(minute) { answer.await() } }
        laptop.passes(night)
        answer.complete("Three.")
        laptop.settle()
        assertEquals("Three.", within.getCompleted())
    }
}
