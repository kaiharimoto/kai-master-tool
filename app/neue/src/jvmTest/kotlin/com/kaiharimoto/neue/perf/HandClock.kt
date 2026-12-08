package com.kaiharimoto.neue.perf

import androidx.compose.runtime.MonotonicFrameClock
import androidx.compose.runtime.snapshots.Snapshot
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.yield
import kotlin.coroutines.resume

/**
 * A frame clock driven by hand, for the loops that ask for frames (docs/PERFORMANCE.md §2.2): frames come only when the test
 * draws one, and the test sees whether anything waits for one. A frame time is never 0, a clock's "no frame yet".
 */
internal class HandClock : MonotonicFrameClock {
    private val waiting = ArrayList<(Long) -> Unit>()
    val asked: Boolean get() = synchronized(waiting) { waiting.isNotEmpty() }

    override suspend fun <R> withFrameNanos(onFrame: (frameTimeNanos: Long) -> R): R =
        suspendCancellableCoroutine { c -> synchronized(waiting) { waiting += { t -> c.resume(onFrame(t)) } } }

    /** Draws a frame at [atMs] (plus a second, so never 0) for everything waiting. */
    fun draw(atMs: Long) {
        val now = synchronized(waiting) { waiting.toList().also { waiting.clear() } }
        now.forEach { it((atMs + 1_000L) * 1_000_000L) }
    }
}

/** Lets snapshot writes reach their `snapshotFlow`s, and the coroutines they wake run. */
internal suspend fun settle() {
    Snapshot.sendApplyNotifications()
    repeat(20) { yield() }
}
