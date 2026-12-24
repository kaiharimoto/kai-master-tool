package com.kaiharimoto.neue.kit

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned

/**
 * What on a window's screen holds a key, a password or a pairing code, and where: whoever hands on a picture or the words of
 * the window covers it there, whether the person has it shown or as dots. The person sees no difference. Told and asked on
 * the window's own thread.
 */
class KeysShown {
    /** One of them: where it stands in the window, in its pixels, and what it holds now. */
    class Spot(val at: Rect, val words: String)

    private class Held(var at: Rect, val words: () -> String)

    private val held = HashMap<Any, Held>()

    /** Those that hold anything now. */
    fun spots(): List<Spot> = held.values.map { Spot(it.at, it.words()) }.filter { it.words.isNotEmpty() }

    internal fun put(own: Any, at: Rect, words: () -> String) {
        held[own] = Held(at, words)
    }

    internal fun gone(own: Any) {
        held.remove(own)
    }
}

/** The window's, where one is ever pictured (a desk's); null elsewhere. */
val LocalKeysShown = staticCompositionLocalOf<KeysShown?> { null }

/** What holds a key: [words] as they stand now. */
@Composable
fun Modifier.holdsKey(words: String): Modifier {
    val shown = LocalKeysShown.current ?: return this
    val own = remember { Any() }
    val now by rememberUpdatedState(words)
    DisposableEffect(shown) { onDispose { shown.gone(own) } }
    return onGloballyPositioned { at -> shown.put(own, at.findRootCoordinates().localBoundingBoxOf(at, clipBounds = false)) { now } }
}
