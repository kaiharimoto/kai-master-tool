package com.kaiharimoto.neue.kit

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf

/**
 * How large letters may be for [words], each in Label, to stand side by side in [room]: as large as asked where they fit, else
 * smaller, since a place that cannot grow is better read small than cut (B530, B533); never under [least] of the kit's own size.
 */
@Composable
fun fittedLetters(words: List<String>, room: Dp, least: Float = 1f): Float {
    val label = NuType.label(LocalNuFonts.current)
    val asked = LocalDensity.current.fontScale
    var wide = 0f
    words.forEach { wide += NuType.widthOf(it, label).value }
    return if (wide <= room.value) asked else (asked * room.value / wide).coerceIn(minOf(least, asked), asked)
}

/** [content] with its letters [scale] times the kit's own, whatever they are round it. */
@Composable
fun WithLetters(scale: Float, content: @Composable () -> Unit) {
    val d = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(d.density, scale), content = content)
}
