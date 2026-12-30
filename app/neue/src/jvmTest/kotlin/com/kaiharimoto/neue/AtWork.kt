package com.kaiharimoto.neue

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * Whether anything is worked out off the frame thread. Asked first is one job of our own behind all that waits to begin: a worker that
 * is only waking is not yet seen at work, and on a busy computer it may wake for longer than anybody looks. One that ended a job and
 * looks for the next is not at work, though it runs (`CoroutineScheduler.runSafely` stands on the stack of one that is).
 */
internal suspend fun atWork(): Boolean {
    withContext(Dispatchers.Default) {}
    withContext(Dispatchers.IO) {}
    // Twice, for the worker that ran the job above may not have put it away.
    return working() && run { delay(1); working() }
}

private fun working() = Thread.getAllStackTraces().any { (thread, stack) ->
    thread.name.startsWith("DefaultDispatcher-worker") && thread.state != Thread.State.WAITING && thread.state != Thread.State.TIMED_WAITING &&
        stack.any { it.methodName == "runSafely" }
}
