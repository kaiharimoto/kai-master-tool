package com.kaiharimoto.neue

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Whether anything is worked out off the frame thread. Asked first is one job of our own behind all that waits to begin: a worker that
 * is only waking is not yet seen at work, and on a busy computer it may wake for longer than anybody looks.
 */
internal suspend fun atWork(): Boolean {
    withContext(Dispatchers.Default) {}
    withContext(Dispatchers.IO) {}
    return Thread.getAllStackTraces().keys.any {
        it.name.startsWith("DefaultDispatcher-worker") && it.state == Thread.State.RUNNABLE && it.stackTrace.firstOrNull()?.methodName != "park"
    }
}
