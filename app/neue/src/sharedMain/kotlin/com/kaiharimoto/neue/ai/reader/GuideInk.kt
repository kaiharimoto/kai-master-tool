package com.kaiharimoto.neue.ai.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import com.kaiharimoto.table.res.Res
import com.kaiharimoto.table.res.guide_instrumentsans_medium
import com.kaiharimoto.table.res.guide_instrumentsans_regular
import org.jetbrains.compose.resources.Font

/**
 * The reader's guide's own ink (frame A, `docs/guide/FORMAT.md` §6a, §10): a card thumbnail's bands are the card's frame
 * colours — content, as card art is, and the guide's one colour outside the art — and the guide is set in Instrument Sans,
 * the family its pages were measured in. Words stay paper and ink.
 */
internal object GuideInk {
    /** A thumbnail band's colour, 0xRRGGBB. */
    fun band(rgb: Int): Color = Color(red = (rgb shr 16) and 0xFF, green = (rgb shr 8) and 0xFF, blue = rgb and 0xFF)
}

/** Instrument Sans, Regular 400 and Medium 500: the guide's one family (§10). */
@Composable
internal fun rememberGuideFamily(): FontFamily {
    val regular = Font(Res.font.guide_instrumentsans_regular, FontWeight.Normal)
    val medium = Font(Res.font.guide_instrumentsans_medium, FontWeight.Medium)
    return remember(regular, medium) { FontFamily(regular, medium) }
}
