package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.Pen
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.platform.decodePicture
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal class HomeCover(val drawing: Drawing, val artX: Float, val artWidth: Float, val artHeight: Float)

/** The same grid as the live cover. The full list of chapters and its hit targets grow with the actual titles. */
internal fun homeCover(
    flow: BookFlow, hasPoster: Boolean = flow.book.home.assetId.isNotBlank(), grid: BookGrid = flow.scroll?.wide ?: flow.grid,
): HomeCover {
    val phone = grid == BookGrid.PHONE
    val book = flow.book
    val home = book.home
    val size = if (phone) home.mobileSize else home.desktopSize
    val picture = if (home.artwork == "cover") BookPdf.hero(book) else null
    val artColumns = when {
        picture == null && (home.artwork != "custom" || !hasPoster) -> 0
        size == "small" -> 2
        size == "medium" -> if (grid == BookGrid.WIDE) 4 else 3
        phone -> 6
        else -> grid.columns / 2
    }
    val artWidth = if (artColumns == 0) 0f else grid.span(artColumns)
    val artHeight = if (home.artwork == "custom") minOf(624f, artWidth * 6f / 5f) else artWidth
    val artX = if (size == "medium" && artColumns > 0) grid.content - artWidth else 0f
    val stacked = artColumns == grid.columns
    val beside = !phone && size == "large" && artColumns > 0
    val line = BookGrid.LINE
    val copyX = if (artX == 0f && !stacked) grid.col(artColumns + 1) else 0f
    val copyWidth = (if (artX > 0f) artX - grid.gutter else grid.content) - copyX
    val drawing = flow.pen.record(grid.content) {
        if (picture != null) square(picture, artX, 0f, artWidth)
        var y = if (stacked) artHeight + line else 0f
        y += set(book.title, copyX, y, copyWidth, grid.type.big)
        if (book.bigIdea.isNotBlank()) {
            y += line
            y += set(book.bigIdea, copyX, y, copyWidth, grid.type.body)
        }
        if (flow.facts.deckSize > 0 && book.keyTagline.template != KeyTagline.DECK_SIZE) {
            y += line
            y += label("${flow.facts.deckSize} cards in the Main Deck", copyX, y, copyWidth)
        }
        if (!beside) y = maxOf(y, artHeight)
        val x = if (beside) copyX else 0f
        val width = grid.content - x
        val indent = if (width < 400f) 48f else grid.col(2)
        book.keyTagline.resolve(flow.facts)?.let { tag ->
            y += line
            val separate = tag.value.isNotEmpty() && faces.regular.width(tag.value, grid.type.big.size) <= indent - grid.gutter
            val valueH = set(tag.value, x, y, if (separate) indent - grid.gutter else width, grid.type.big)
            val captionX = if (separate) x + indent else x
            if (!separate) y += valueH
            y += maxOf(if (separate) valueH else 0f, set(tag.text, captionX, y, grid.content - captionX, grid.type.body))
        }
        y += line
        book.chapters.forEachIndexed { i, ch ->
            set(Pen.two(i + 1), x, y, indent - grid.gutter, grid.type.body, faces.medium)
            val height = maxOf(line, set(ch.title, x + indent, y, width - indent, grid.type.body))
            ink.tag("chapter:" + ch.id, x, y, width, height)
            y += height
        }
        flow.back { "" }.forEach { back ->
            val height = set(back.title, x + indent, y, width - indent, grid.type.body)
            ink.tag("chapter:" + back.id, x, y, width, height)
            y += height
        }
        maxOf(y, artHeight)
    }
    return HomeCover(drawing, artX, artWidth, artHeight)
}

@Composable
internal fun GuideHomeCover(
    flow: BookFlow, revision: Int, z: Float, cards: (String) -> Card?, openGuide: () -> Unit, grid: BookGrid, onTag: (String) -> Unit,
) {
    val home = flow.book.home
    // HTML-only components have no native image. Keep the full text and chapter links, with Open guide above them.
    val custom = home.artwork == "custom" && home.assetId.isNotBlank()
    val poster = if (custom) key(home.assetId) {
        val result by produceState<Result<ImageBitmap?>?>(null, revision) {
            // A sync may deliver missing art later. Keep an already decoded immutable poster across text and note saves.
            if (value?.getOrNull() == null) value = withContext(Dispatchers.IO) { runCatching { decodePicture(AiDocs.guidePoster(home)) } }
        }
        result
    } else null
    val image = poster?.getOrNull()
    val reserve = custom && (poster == null || image != null)
    val cover = remember(flow, reserve, grid) { homeCover(flow, reserve, grid) }
    Box {
        DrawingView(cover.drawing, z, cards, onTag = onTag)
        if (image != null) {
            GuideArt(
                image, home,
                Modifier.offset(x = (cover.artX * z).dp).size((cover.artWidth * z).dp, (cover.artHeight * z).dp)
                    .cursorPointer(caption = "Open guide").muClickable(onClick = openGuide),
            )
        }
    }
}
