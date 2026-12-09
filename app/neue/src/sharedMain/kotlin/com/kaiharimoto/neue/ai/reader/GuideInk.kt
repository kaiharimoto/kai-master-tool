package com.kaiharimoto.neue.ai.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import com.kaiharimoto.mastertool.core.ai.report.book.BookVisuals
import com.kaiharimoto.table.res.Res
import com.kaiharimoto.table.res.guide_instrumentsans_medium
import com.kaiharimoto.table.res.guide_instrumentsans_regular
import org.jetbrains.compose.resources.Font

/**
 * The reader's guide's own ink (frame A, `docs/guide/FORMAT.md` §6a, §10): a card thumbnail's bands are the card's frame
 * colours — content, as card art is, and the guide's one colour outside the art — and the guide is set in Instrument Sans,
 * the family its pages were measured in. Words stay paper and ink. A designer's visual paints its roles here too (§2).
 */
internal object GuideInk {
    /** A thumbnail band's colour, 0xRRGGBB. */
    fun band(rgb: Int): Color = Color(red = (rgb shr 16) and 0xFF, green = (rgb shr 8) and 0xFF, blue = rgb and 0xFF)

    /**
     * A designer's visual's role (docs/guide/DESIGNER.md §5) in the reader's theme: the light step on paper, and on the ink
     * paper the dark one — where a black Xyz would be nothing, the same smoked glass lit from behind. The colours are core's,
     * by card type; this is where the reader turns a role into one.
     */
    fun paint(role: String, dark: Boolean): Color = band(if (dark) BookVisuals.Palette.dark(role) else BookVisuals.Palette.light(role))
}

/** Instrument Sans, Regular 400 and Medium 500: the guide's one family (§10). */
@Composable
internal fun rememberGuideFamily(): FontFamily {
    val regular = Font(Res.font.guide_instrumentsans_regular, FontWeight.Normal)
    val medium = Font(Res.font.guide_instrumentsans_medium, FontWeight.Medium)
    return remember(regular, medium) { FontFamily(regular, medium) }
}
