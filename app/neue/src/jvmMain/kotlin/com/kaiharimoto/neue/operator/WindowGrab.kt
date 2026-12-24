package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.kit.KeysShown
import com.kaiharimoto.neue.kit.LocalKeysShown
import com.kaiharimoto.neue.platform.MinimisedStop
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.EncodedImageFormat
import com.kaiharimoto.mastertool.core.operator.ShotBox
import org.jetbrains.skia.Image
import org.jetbrains.skia.Rect
import org.jetbrains.skia.Surface

/**
 * desk_screenshot's picture (`K.md` §3): the window's own drawing, recorded through a graphics layer for one frame as
 * [com.kaiharimoto.neue.Handover] keeps its last frame — the app's pixels, whatever covers the window on screen, on Windows
 * as on the Mac. A minimised window draws nothing (`MinimisedStop`), so a grab lifts that for its frames.
 */
object WindowGrab : WindowCapture()
internal object PhoneGrab : WindowCapture()

/** Separate request queues keep a phone frame from answering a desktop screenshot. */
open class WindowCapture {
    private val waiting = ArrayList<CompletableDeferred<Image?>>()
    /** Asked for: read in the draw, so a request makes the window draw again through the layer. */
    private var asked by mutableIntStateOf(0)
    @Volatile private var surfaces = 0

    /** What on this window holds a key: covered in every picture of it, and withheld from its tree. */
    internal val keys = KeysShown()
    /** Where they stood in the frame recorded last. */
    private var covered = emptyList<androidx.compose.ui.geometry.Rect>()

    /** The window drawn now, as a JPEG at most [maxWidth] wide. */
    suspend fun grab(maxWidth: Int): Result<ByteArray> = frame().mapCatching { JpegFit.fit(it, maxWidth) }

    /**
     * The window, or its [crop] (in the window's pixels), as a JPEG at most [maxWidth] wide, with the pixels sent (S7): a
     * small part comes back at its own size, sharp, and the pixels let a later picture say what moved.
     */
    suspend fun shot(maxWidth: Int, crop: ShotBox?): Result<Shot> = frame().mapCatching { image ->
        val part = crop?.let { ShotBox.inside(it.x, it.y, it.w, it.h, image.width, image.height) ?: error("That part is outside the window (${image.width}×${image.height})") }
        val fit = JpegFit.fitPart(image, part, maxWidth)
        Shot(fit.jpeg, image.width, image.height, part, fit.pixels, fit.width, fit.height)
    }

    /** One frame of the window, drawn through the layer. */
    private suspend fun frame(): Result<Image> {
        if (surfaces == 0) return Result.failure(IllegalStateException("No window is open"))
        val answer = CompletableDeferred<Image?>()
        synchronized(waiting) { waiting += answer }
        // A minimised window draws nothing (MinimisedStop): the grab lifts that for the frames it waits on.
        val image = withContext(Dispatchers.Main) {
            MinimisedStop.drawing {
                asked++
                withTimeoutOrNull(WAIT_MS) { answer.await() }
            }
        }
        synchronized(waiting) { waiting -= answer }
        image ?: return Result.failure(IllegalStateException("The window drew no frame in ${WAIT_MS / 1000} s"))
        return Result.success(image)
    }

    /** [content], drawn through a layer for the frame a grab asks for. Wraps the window's whole tree. */
    @Composable
    fun Surface(content: @Composable () -> Unit) {
        val layer = rememberGraphicsLayer()
        val density = LocalDensity.current
        LaunchedEffect(Unit) { surfaces++ }
        androidx.compose.runtime.DisposableEffect(Unit) { onDispose { surfaces-- } }
        LaunchedEffect(asked) {
            if (asked == 0) return@LaunchedEffect
            withFrameNanos { }
            withFrameNanos { }
            val picture = runCatching { JpegFit.covered(Image.makeFromBitmap(layer.toImageBitmap().asSkiaBitmap()), covered) }.getOrNull()
            // Let the window's layers go (docs/PERFORMANCE.md §1): recording the whole tree made this layer the parent of
            // every layer in it, and Compose never closes a released layer while a parent still holds it. Recorded empty,
            // it holds none, and a layer released since the grab is closed now instead of never.
            runCatching { layer.record(density, LayoutDirection.Ltr, IntSize(1, 1)) {} }
            val all = synchronized(waiting) { waiting.toList().also { waiting.clear() } }
            all.forEach { it.complete(picture) }
        }
        Box(
            Modifier.fillMaxSize().drawWithContent {
                if (asked > 0 && synchronized(waiting) { waiting.isNotEmpty() }) {
                    layer.record { this@drawWithContent.drawContent() }
                    // Of this very frame, laid out before it was drawn.
                    covered = keys.spots().map { it.at }
                    drawLayer(layer)
                } else {
                    drawContent()
                }
            },
        ) { CompositionLocalProvider(LocalKeysShown provides keys) { content() } }
    }

    private val WAIT_MS = 4_000L
}

/** A picture as a JPEG at most so wide (`K.md` §3: 1280), its shape kept. */
object JpegFit {
    /** How far past its edge a key is covered: what is drawn there is smoothed into its neighbours. */
    private const val EDGE = 4f

    /** [image] with one flat grey box over each of [spots], before anything is cut from it, made smaller or compared. */
    fun covered(image: Image, spots: List<androidx.compose.ui.geometry.Rect>): Image {
        if (spots.isEmpty()) return image
        val surface = Surface.makeRasterN32Premul(image.width, image.height)
        surface.canvas.drawImage(image, 0f, 0f)
        // In the picture handed on alone, never on the screen: cleared there, so that nothing under it is left at all.
        spots.forEach {
            surface.canvas.save()
            surface.canvas.clipRect(Rect.makeLTRB(it.left - EDGE, it.top - EDGE, it.right + EDGE, it.bottom + EDGE))
            surface.canvas.clear(org.jetbrains.skia.Color.makeRGB(128, 128, 128))
            surface.canvas.restore()
        }
        return surface.makeImageSnapshot()
    }

    fun fit(image: Image, maxWidth: Int, quality: Int = 85): ByteArray {
        val scale = if (image.width > maxWidth) maxWidth.toFloat() / image.width else 1f
        val w = (image.width * scale).toInt().coerceAtLeast(1)
        val h = (image.height * scale).toInt().coerceAtLeast(1)
        val surface = Surface.makeRasterN32Premul(w, h)
        // JPEG has no alpha: paper under the picture, not black.
        surface.canvas.clear(-1)
        surface.canvas.drawImageRect(image, Rect.makeWH(w.toFloat(), h.toFloat()))
        return surface.makeImageSnapshot().encodeToData(EncodedImageFormat.JPEG, quality)?.bytes
            ?: error("The picture could not be encoded")
    }

    /**
     * [part] of [image] (all of it when null) as a JPEG at most [maxWidth] wide, and the pixels drawn — ARGB, with their
     * width and height — for a comparison with a later picture.
     */
    fun fitPart(image: Image, part: ShotBox?, maxWidth: Int, quality: Int = 85): Fitted {
        val src = part ?: ShotBox(0, 0, image.width, image.height)
        val scale = if (src.w > maxWidth) maxWidth.toFloat() / src.w else 1f
        val w = (src.w * scale).toInt().coerceAtLeast(1)
        val h = (src.h * scale).toInt().coerceAtLeast(1)
        val surface = Surface.makeRasterN32Premul(w, h)
        surface.canvas.clear(-1)
        surface.canvas.drawImageRect(
            image,
            Rect.makeXYWH(src.x.toFloat(), src.y.toFloat(), src.w.toFloat(), src.h.toFloat()),
            Rect.makeWH(w.toFloat(), h.toFloat()),
        )
        val snap = surface.makeImageSnapshot()
        val jpeg = snap.encodeToData(EncodedImageFormat.JPEG, quality)?.bytes ?: error("The picture could not be encoded")
        val bitmap = Bitmap()
        bitmap.allocN32Pixels(w, h, true)
        snap.readPixels(bitmap, 0, 0)
        val bytes = bitmap.readPixels() ?: ByteArray(w * h * 4)
        // N32 is four bytes a pixel; the channels' order is the same for both pictures compared, which is all a diff needs.
        val pixels = IntArray(w * h) { i ->
            val o = i * 4
            (0xff shl 24) or ((bytes[o + 2].toInt() and 0xff) shl 16) or ((bytes[o + 1].toInt() and 0xff) shl 8) or (bytes[o].toInt() and 0xff)
        }
        return Fitted(jpeg, pixels, w, h)
    }

    /** A JPEG and the ARGB pixels it was encoded from, [width] by [height]. */
    class Fitted(val jpeg: ByteArray, val pixels: IntArray, val width: Int, val height: Int)

    /** An encoded picture ([bytes]: PNG, JPEG, GIF, WebP, BMP) as a JPEG at most [maxWidth] wide. */
    fun fit(bytes: ByteArray, maxWidth: Int): ByteArray = fit(Image.makeFromEncoded(bytes), maxWidth)
}
