package com.kaiharimoto.neue.perf

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.mutableStateMapOf

/**
 * The live faces on screen now, by kind and size (`docs/PERFORMANCE.md` §1): the minute line names them, so frames and
 * bytes on kai's PC can be read against what was drawing. Chessy's mesh is the one native call per frame the app makes.
 */
object LiveFaces {
    private val shown = mutableStateMapOf<Any, String>()

    /** Registers a live face of [kind] at [sizeDp] while it is composed. */
    @Composable
    fun Showing(kind: String, sizeDp: Int) {
        DisposableEffect(kind, sizeDp) {
            val key = Any()
            shown[key] = "$kind $sizeDp dp"
            onDispose { shown.remove(key) }
        }
    }

    /** "chessy 132 dp, ai 36 dp", or null when none is on screen. Snapshot state. */
    fun words(): String? = shown.values.sorted().takeIf { it.isNotEmpty() }?.joinToString(", ")
}
