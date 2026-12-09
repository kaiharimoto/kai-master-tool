package com.kaiharimoto.neue.ai.avatar

import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.delay

/**
 * Where Ai's face reads the time and sleeps between its steps. In the app it is the system's ([Real]: `System.nanoTime` and
 * `delay`). `FaceCadenceTest` drives the face from a clock of its own, so a loaded machine running the test cannot change
 * what it counts.
 */
interface FaceClock {
    /** Now, in the same nanoseconds as a frame's time. */
    fun now(): Long

    /** Sleeps [ms] milliseconds. */
    suspend fun sleep(ms: Long)

    /** The system's clock: what the face runs on in the app. */
    object Real : FaceClock {
        override fun now(): Long = System.nanoTime()
        override suspend fun sleep(ms: Long) = delay(ms)
    }
}

/** The face's clock: [FaceClock.Real] unless a test provides its own. */
val LocalFaceClock = staticCompositionLocalOf<FaceClock> { FaceClock.Real }
