package com.kaiharimoto.neue.ai.reader

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.Weight

/** How many times their size the words are set, by *Text size* and the device together. */
@Composable
internal fun wordScale(): Float = with(LocalDensity.current) { 14.sp.toDp().value } / 14f

/** What the reader's bar has room for: the words it can do without go first, and what goes is in Guide tools. */
internal data class GuideBar(
    /** No title, and neither Suggest nor Publish. */
    val compact: Boolean,
    /** No Edit either. */
    val short: Boolean,
    /** Which chapter of how many. */
    val count: Boolean,
    val back: Boolean,
    val update: Boolean,
    val contents: Boolean,
)

/**
 * The bar of a window [width] dp wide, whose words are set [letters] times their size. Each sum is the paper round the words,
 * which stays as it is, and the words' own width, which grows. [stale] is Update's mark, [followed] the way back.
 */
internal fun guideBar(width: Float, letters: Float, stale: Boolean, followed: Boolean, authoring: Boolean): GuideBar {
    fun holds(paper: Float, words: Float) = width >= paper + words * letters.coerceAtLeast(1f)
    val mark = if (stale) 16f else 0f
    val round = if (followed) 17f else 0f
    val back = if (followed) 35f else 0f
    val short = !(width >= 410f && holds(125f, 245f))
    return GuideBar(
        compact = !(width >= 620f && holds(292f, 312f + mark)),
        short = short,
        count = !followed && width >= 350f && holds(106f, 194f + mark),
        back = !short || holds(110f, (if (authoring) 108f else 135f) + mark),
        update = !short || !authoring && holds(106f + round, 150f + mark + back),
        contents = !short || !authoring || holds(110f + round, 133f + mark + back),
    )
}

/** The chosen reading layout. All sizes are dp, independent of the cover and printed page. */
internal class ReaderLayout(viewport: Float) {
    val desktop = viewport > 840f
    val edge = viewport * if (desktop) 0.03f else 0.05f
    val rail = if (desktop) viewport * 0.20f else 0f
    val gutter = if (desktop) viewport * 0.02f else 0f
    val side = when {
        !desktop -> 0f
        viewport <= 1050f -> viewport * 0.19f
        else -> (viewport * 0.18f).coerceIn(155f, 350f)
    }
    // Centre the complete article in the space remaining after Contents. The rail always
    // starts at the edge, including on a screen wider than the maximum reading measure.
    val shift = (rail + gutter) / 2f
    val words = (viewport - 2 * edge - rail - 2 * gutter - side).coerceIn(280f, 36f * TYPE)
    val column = words + gutter + side
    // Keep the original paragraph at its full measure. The preview borrows the rail and
    // margin's space, never their height, so opening or closing it cannot reflow the page.
    val previewWidth = if (desktop) minOf(680f, viewport * 0.46f, viewport - words - 2f * edge) else viewport
    val previewShift = (viewport - previewWidth - minOf(column, viewport - previewWidth - 2f * edge)) / 2f -
        (viewport - column) / 2f
    val scale = ((viewport - 2 * edge) / column).coerceIn(0.5f, 1f)

    private fun grid(width: Float, columns: Int, note: Boolean = false): BookGrid {
        val base = if (desktop) BookGrid.DESK else BookGrid.PHONE
        val gap = if (width >= 560f) 16f else 8f
        val size = if (note) TYPE * 0.85f else TYPE
        val lead = size * if (note) 1.45f else 1.55f
        return base.copy(
            width = width, margin = 0f, columns = columns,
            column = (width - (columns - 1) * gap) / columns, gutter = gap,
            type = base.type.copy(
                body = BookGrid.Type(size, lead, Weight.REGULAR),
                label = BookGrid.Type(14f, lead, Weight.MEDIUM, wrapLead = 19f),
            ),
        )
    }

    val grid = grid(words, 6)
    val scroll = BookFlow.Scroll(
        body = 1, hang = false, wide = if (desktop) grid(column, 10) else null,
        reading = BookFlow.Scroll.Reading(
            spacing = SPACE, heading = TYPE * if (desktop) 2.4f else 1.9f,
            annotation = if (desktop) grid(side, 4, note = true) else null,
            cardWidth = (viewport * 0.12f).coerceIn(130f, 220f),
        ),
    )

    /** The flow describes gaps by role. A new section gets more air than paragraphs within it. */
    fun gap(lines: Int): Float = when (lines) {
        0 -> 0f
        1 -> SPACE * 0.64f
        2 -> SPACE
        3 -> SPACE * 1.58f
        else -> SPACE * 2.3f
    }

    companion object {
        private const val TYPE = 17f
        private const val SPACE = 54f
    }
}
