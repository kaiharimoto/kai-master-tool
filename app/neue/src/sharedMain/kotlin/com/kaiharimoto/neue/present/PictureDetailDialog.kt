package com.kaiharimoto.neue.present

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.PictureDetail
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Select in original picture space. No resampling, screenshots or new files. */
@Composable
internal fun PictureDetailDialog(h: NeueHolders, p: Presentation, id: String) {
    val present = h.present
    val slide = present.slide ?: return
    val e = slide.element(id)?.takeIf { it.type == Element.IMAGE && it.media != null } ?: return
    val pair = PictureDetail.pair(slide, e)
    val image = present.bitmap(e.media)
    val canReveal = pair != null || e.animations.isEmpty() && e.group == null
    val full = listOf(0f, 0f, 1f, 1f)
    var crop by remember(e) {
        mutableStateOf((pair?.last ?: e).crop.takeIf(PictureDetail::valid) ?: full)
    }
    var reveal by remember(e) { mutableStateOf(pair != null) }
    val selection = PictureDetail.valid(crop) && crop != full
    fun close() { present.cropping = null }
    fun save() {
        if (present.open !== p || present.slide != slide) return
        val changed = PictureDetail.reframe(slide, id, if (selection) crop else emptyList(), reveal && selection)
        present.commit(PresentEdits.updateSlide(p, slide.id) { changed }, "Frame picture")
        present.seal()
        present.selection = present.groupOf(pair?.first?.id ?: id)
        close()
    }
    NuDialog("Frame picture", ::close, width = 836.dp,
        description = "Drag over the detail to keep. Drag a corner to refine it. The original stays in the presentation.",
        footer = {
            Action("Cancel", ::close)
            Action("Apply", ::save, primary = true, enabled = image != null && PictureDetail.valid(crop) && (!reveal || selection),
                reason = "Select a detail or turn off the close-up.")
        },
    ) {
        if (image == null) {
            Words("Waiting for the picture. If it is missing, check sync or replace it.")
        } else {
            val ratio = image.width.toFloat() / image.height
            BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                val width = minOf(maxWidth, 355.dp * ratio)
                Canvas(Modifier.size(width, width / ratio).pointerInput(image) {
                    var fixed = Offset.Zero
                    fun at(point: Offset) = Offset(
                        (point.x / size.width).coerceIn(0f, 1f), (point.y / size.height).coerceIn(0f, 1f),
                    )
                    val handle = 22.dp.toPx()
                    var initial = full
                    detectDragGestures(onDragStart = { point ->
                        initial = crop
                        val (l, t, r, b) = crop
                        val x = at(point)
                        fun near(a: Float, b: Float, n: Int) = abs(a - b) * n <= handle
                        val ox = when {
                            near(x.x, l, size.width) -> r
                            near(x.x, r, size.width) -> l
                            else -> null
                        }
                        val oy = when {
                            near(x.y, t, size.height) -> b
                            near(x.y, b, size.height) -> t
                            else -> null
                        }
                        fixed = if (ox == null || oy == null) x else Offset(ox, oy)
                    }, onDragCancel = { crop = initial }, onDragEnd = {
                        if (!PictureDetail.valid(crop)) crop = initial
                    }) { change, _ ->
                        change.consume()
                        val moving = at(change.position)
                        crop = listOf(min(fixed.x, moving.x), min(fixed.y, moving.y),
                            max(fixed.x, moving.x), max(fixed.y, moving.y))
                    }
                }) {
                    val w = size.width
                    val h = size.height
                    drawImage(image, dstSize = IntSize(w.roundToInt(), h.roundToInt()))
                    val x = w * crop[0]
                    val y = h * crop[1]
                    val r = w * crop[2]
                    val b = h * crop[3]
                    val dim = Color.Black.copy(alpha = .52f)
                    drawRect(dim, size = Size(w, y))
                    drawRect(dim, Offset(0f, b), Size(w, h - b))
                    drawRect(dim, Offset(0f, y), Size(x, b - y))
                    drawRect(dim, Offset(r, y), Size(w - r, b - y))
                    drawRect(Color.Black, Offset(x, y), Size(r - x, b - y), style = Stroke(2.dp.toPx()))
                    drawRect(Color.White, Offset(x, y), Size(r - x, b - y), style = Stroke(1.dp.toPx()))
                    for (point in listOf(Offset(x, y), Offset(r, y), Offset(r, b), Offset(x, b))) {
                        drawCircle(Color.Black, 5.dp.toPx(), point)
                        drawCircle(Color.White, 3.dp.toPx(), point)
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Action("Full picture", { crop = full; reveal = false }, Modifier.flushStart())
                Words("${((crop[2] - crop[0]) * image.width).roundToInt()} × ${((crop[3] - crop[1]) * image.height).roundToInt()}",
                    Modifier.weight(1f), quiet = true)
            }
            if (canReveal) Row(Modifier.fillMaxWidth().padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Words("Show the full picture first, then the detail on click", Modifier.weight(1f))
                Toggle(reveal, { reveal = it }, name = "Close-up on click")
            }
        }
    }
}
