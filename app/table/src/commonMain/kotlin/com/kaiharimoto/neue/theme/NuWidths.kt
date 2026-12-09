package com.kaiharimoto.neue.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * One measurer for the widths a word reserves (NEUE-UI §6.5): an option among options keeps its **Medium** width whether
 * it is chosen or not, so choosing never shifts its neighbours. The width is measured once per word, size, weight and
 * density and read from here on every composition after — never by laying the word out twice in the tree.
 *
 * Plain fields, read in composition: a width once known never changes, so nothing here is state.
 */
class NuWidths(private val measurer: TextMeasurer) {
    private data class Key(val text: String, val size: Float, val weight: Int, val density: Float, val fontScale: Float)

    /** In the order first measured; past [LIMIT] the oldest goes (portable: the browser's map has no eviction hook). */
    private val known = LinkedHashMap<Key, Int>()

    /** The width of [text] in [style], in pixels at [density] and [fontScale]. */
    fun px(text: String, style: TextStyle, density: Float, fontScale: Float): Int {
        val key = Key(text, style.fontSize.value, (style.fontWeight ?: FontWeight.Normal).weight, density, fontScale)
        known[key]?.let { return it }
        val measured = measurer.measure(
            text,
            style,
            softWrap = false,
            maxLines = 1,
            density = androidx.compose.ui.unit.Density(density, fontScale),
        ).size.width
        known[key] = measured
        if (known.size > LIMIT) known.remove(known.keys.first())
        return measured
    }

    companion object {
        /** Words a window reserves at once: every option and toggle of the busiest page, many times over. */
        const val LIMIT = 2048
    }
}

val LocalNuWidths = staticCompositionLocalOf<NuWidths?> { null }

/**
 * The width [text] takes in [style], from the window's one cache ([NuWidths]); zero where there is no theme to measure
 * with, which reserves nothing.
 */
@Composable
fun NuType.widthOf(text: String, style: TextStyle): Dp {
    val widths = LocalNuWidths.current ?: return 0.dp
    val density = LocalDensity.current
    val px = widths.px(text, style, density.density, density.fontScale)
    return (px / density.density).dp
}
