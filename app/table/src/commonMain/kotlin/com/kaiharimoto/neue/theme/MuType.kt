package com.kaiharimoto.neue.theme

import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import com.kaiharimoto.table.res.Res
import com.kaiharimoto.table.res.guide_instrumentsans_medium
import com.kaiharimoto.table.res.guide_instrumentsans_regular
import com.kaiharimoto.table.res.jetbrainsmono_medium
import com.kaiharimoto.table.res.jetbrainsmono_regular
import org.jetbrains.compose.resources.Font
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

@Immutable
data class MuFonts(val sans: FontFamily, val mono: FontFamily, val sansName: String)

val LocalMuFonts = staticCompositionLocalOf { MuFonts(FontFamily.SansSerif, FontFamily.Monospace, "sans-serif") }

/**
 * Neue UI's type (`docs/neue-ui/NEUE-UI.md` §3): Instrument Sans, Regular 400 and Medium 500, in three sizes —
 * **label** 12/16 Medium, **text** 14/20 (Medium for "this one"), **title** 20/28 at −0.01 em. Figures are tabular by
 * default in the shipped cuts, so there is no monospace face and no font feature to ask for.
 */
object NuType {
    const val LABEL = 12
    const val TEXT = 14
    const val TITLE = 20

    private fun style(fonts: MuFonts, size: Int, weight: FontWeight, leading: Int, tracking: TextUnit = 0.sp) = TextStyle(
        fontFamily = fonts.sans,
        fontSize = size.sp,
        fontWeight = weight,
        letterSpacing = tracking,
        lineHeight = leading.sp,
        lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    )

    /** What names: a field, a column's head, a section, a key, a count over a list. Always Medium. */
    fun label(f: MuFonts) = style(f, LABEL, FontWeight.Medium, 16)

    /** Everything read, every action, every option. */
    fun text(f: MuFonts) = style(f, TEXT, FontWeight.Normal, 20)

    /** Code, which is content: JetBrains Mono at [size] (Ai's code blocks, the World's editor and terminal). */
    fun code(f: MuFonts, size: TextUnit = TEXT.sp, leading: Float = 1.43f) = TextStyle(
        fontFamily = f.mono,
        fontSize = size,
        fontWeight = FontWeight.Normal,
        lineHeight = (size.value * leading).sp,
        fontFeatureSettings = "tnum",
        lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    )

    /** "This one": the action to press, the option chosen, the switch that is on. */
    fun textMedium(f: MuFonts) = style(f, TEXT, FontWeight.Medium, 20)

    /** A page's subject, a dialog's title, one figure. */
    fun title(f: MuFonts) = style(f, TITLE, FontWeight.Normal, 28, (-0.01).em)

    /** The nearest of the three sizes for a size asked for in Master UI's scale (11 to 96). */
    fun nearest(f: MuFonts, size: TextUnit, medium: Boolean): TextStyle = when {
        size.value < 13.5f -> label(f)
        size.value < 17f -> if (medium) textMedium(f) else text(f)
        else -> title(f)
    }
}

/**
 * Master UI's type scale, now Neue UI's three sizes under its old names until every caller moves (PLAN slice 8): the
 * displays and headings are the title; body, row, small and help are text; micro is the label (its callers still set it
 * in capitals until the kit moves, slice 2); mono is the label or text by the size asked, in Instrument Sans's tabular
 * figures; the wordmark is text in Medium.
 */
object MuType {
    /**
     * Instrument Sans, Regular and Medium (`tools/fonts/instrument_sans.py`, the reader's guide's cuts), for words and
     * numbers alike; JetBrains Mono for code alone. Inter stays in the resources for the documents the app writes (the PDFs), which are content.
     */
    @Composable
    fun rememberFamilies(): MuFonts {
        val sans = FontFamily(
            Font(Res.font.guide_instrumentsans_regular, FontWeight.Normal),
            Font(Res.font.guide_instrumentsans_medium, FontWeight.Medium),
        )
        // Code is content (NEUE-UI §3.2): Ai's code blocks, the World's editor and terminal keep a monospace face.
        val code = FontFamily(
            Font(Res.font.jetbrainsmono_regular, FontWeight.Normal),
            Font(Res.font.jetbrainsmono_medium, FontWeight.Medium),
        )
        return remember(sans, code) { MuFonts(sans = sans, mono = code, sansName = "Instrument Sans") }
    }

    fun displayXl(f: MuFonts) = NuType.title(f)
    fun display(f: MuFonts) = NuType.title(f)
    fun h1(f: MuFonts) = NuType.title(f)
    fun h2(f: MuFonts) = NuType.title(f)
    fun body(f: MuFonts) = NuType.text(f)
    fun row(f: MuFonts) = NuType.text(f)
    fun small(f: MuFonts) = NuType.text(f)
    fun help(f: MuFonts) = NuType.text(f)

    /** The label voice: 12 Medium. */
    fun micro(f: MuFonts, size: TextUnit = 11.sp) = NuType.nearest(f, size, medium = true)

    /** Numbers: the label at 12 and under, text or title above, in tabular figures. */
    fun mono(f: MuFonts, size: TextUnit = 11.sp) = NuType.nearest(f, size, medium = true)

    fun wordmark(f: MuFonts) = NuType.textMedium(f)
}

/** No ripple and no press overlay: state changes are colour changes (§7). */
object NoIndication : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = object : Modifier.Node() {}
    override fun equals(other: Any?): Boolean = other === this
    override fun hashCode(): Int = 0
}
