package com.kaiharimoto.neue.world.type

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.MuFonts
import com.kaiharimoto.neue.theme.MuType
import com.kaiharimoto.neue.theme.NuType

/**
 * Ai World's type scale (`docs/world/READABILITY.md` §1; kai: "set visual guidelines and rules on text sizes and layouts to
 * ensure that items are easy to read at a glance"). The World's chrome sets its words in Neue UI's three sizes through the
 * kit — Words 14, Label 12, Title 20 — which keep the floors below. These six tiers are the World's paint's (NEUE-UI §11:
 * the boards and the avatar's plate are content, `WorldPaintWords.kt`), each a size, a weight and a line height, a step
 * larger on a phone. The law test `WorldReadabilityTest` refuses a raw `.sp` in `neue/world/` outside this file.
 *
 * | Tier | Desk | Phone | For |
 * |---|---|---|---|
 * | title | 20 / 500 / 1.15 | 20 | a page's or a plate's title |
 * | heading | 15 / 500 / 1.3 | 16 | a section of an app, a group of rows |
 * | body | 13 / 400 / 1.45 | 14 | prose, rows, a tab's title, a table's cells, a field's value |
 * | label | 12 / 400 / 1.35 | 13 | the line under a row: where it came from, a hint, a count |
 * | micro | 11 / 500 | 11 | a kind, a column's head, a section's name — never a sentence |
 * | mono | 12 / 400 / 1.35 | 13 | numbers in data |
 * | data | 11 | 11 | a chart's ticks and value labels, beside the marks they name |
 */
object WorldType {
    const val TITLE = 20
    const val HEADING_DESK = 15
    const val HEADING_PHONE = 16
    const val BODY_DESK = 13
    const val BODY_PHONE = 14
    const val LABEL_DESK = 12
    const val LABEL_PHONE = 13
    const val MICRO = 11
    const val MONO_DESK = 12
    const val MONO_PHONE = 13
    const val DATA = 11

    /** The floors (READABILITY.md §1): body text a person reads, by form, and anything at all. */
    const val BODY_FLOOR_DESK = 13
    const val BODY_FLOOR_PHONE = 14
    const val FLOOR = 11

    /** Every tier's size on the desk and on a phone, for the floors' test. */
    val tiers: Map<String, Pair<Int, Int>> = mapOf(
        "title" to (TITLE to TITLE),
        "heading" to (HEADING_DESK to HEADING_PHONE),
        "body" to (BODY_DESK to BODY_PHONE),
        "label" to (LABEL_DESK to LABEL_PHONE),
        "micro" to (MICRO to MICRO),
        "mono" to (MONO_DESK to MONO_PHONE),
        "data" to (DATA to DATA),
    )

    fun title(f: MuFonts): TextStyle = NuType.title(f)

    fun heading(f: MuFonts, phone: Boolean): TextStyle = sized(MuType.body(f).copy(fontWeight = FontWeight.Medium), if (phone) HEADING_PHONE else HEADING_DESK, 1.3f)

    fun body(f: MuFonts, phone: Boolean): TextStyle = sized(MuType.row(f), if (phone) BODY_PHONE else BODY_DESK, 1.45f)

    fun label(f: MuFonts, phone: Boolean): TextStyle = sized(MuType.small(f), if (phone) LABEL_PHONE else LABEL_DESK, 1.35f)

    /** The label voice (12 Medium): Master UI's micro and mono both settled on it in slice 1, and the paint drew them so. */
    fun micro(f: MuFonts): TextStyle = NuType.label(f)

    fun mono(f: MuFonts, phone: Boolean): TextStyle = sized(NuType.label(f), if (phone) MONO_PHONE else MONO_DESK, 1.35f)

    fun data(f: MuFonts): TextStyle = NuType.label(f)

    private fun sized(s: TextStyle, size: Int, leading: Float) = s.copy(fontSize = size.sp, lineHeight = (size * leading).sp)
}

/** A line of ordinary prose, as long as the measure's characters: what [readingMeasure] measures. */
private const val SAMPLE = "The deck opens a starter in most hands, but only a few of those survive one hand trap and go on to an end board."

/** The longest line prose is set in (READABILITY.md §2): 72 characters, the middle of 45–75. */
const val MEASURE_CHARS = 72

/**
 * How wide [MEASURE_CHARS] characters of ordinary prose are in [style] (the kit's Words by default), measured — so the
 * measure follows the face, the size and the phone rather than a guess at a character's width.
 */
@Composable
fun readingMeasure(style: TextStyle = NuType.text(LocalMuFonts.current)): androidx.compose.ui.unit.Dp {
    val measurer = androidx.compose.ui.text.rememberTextMeasurer()
    val density = androidx.compose.ui.platform.LocalDensity.current
    return remember(style, density) {
        with(density) { measurer.measure(SAMPLE.take(MEASURE_CHARS), style, maxLines = 1, softWrap = false).size.width.toDp() }
    }
}
