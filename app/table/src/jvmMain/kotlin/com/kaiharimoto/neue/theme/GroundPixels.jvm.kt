package com.kaiharimoto.neue.theme

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeImageBitmap
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.ImageInfo
import org.jetbrains.skia.impl.BufferUtil
import java.nio.ByteOrder
import java.nio.IntBuffer

/**
 * The desk: a Skia bitmap allocated once, its own pixel memory written through a direct buffer over it.
 *
 * In Skia's **native order** ([ColorType.N32]: BGRA on every desk the app ships to), so drawing it is a copy: an RGBA bitmap
 * was converted pixel by pixel on every window frame, 2.2 ms of the frame thread's at 1920 × 1080 in software Skia, against
 * 0.02 ms in the native order (`--material-cost=true`, 2026-12-08). The worker swaps red and blue once a step instead, as it
 * writes; the pixels shown are the same.
 */
actual class GroundPixels actual constructor(cols: Int, rows: Int) {
    private val bitmap = Bitmap().apply { allocPixels(ImageInfo(cols, rows, NATIVE, ColorAlphaType.OPAQUE)) }
    private val pixels: IntBuffer = bitmap.peekPixels()!!.let { pm ->
        BufferUtil.getByteBufferFromPointer(pm.addr, pm.computeByteSize()).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer()
    }

    actual val image: ImageBitmap = bitmap.asComposeImageBitmap()

    actual fun write(tile: IntArray) {
        if (SWAP) {
            for (i in tile.indices) {
                val v = tile[i]
                pixels.put(i, (v and 0xff00ff00.toInt()) or ((v and 0xff) shl 16) or ((v ushr 16) and 0xff))
            }
        } else {
            pixels.clear()
            pixels.put(tile)
        }
        bitmap.notifyPixelsChanged()
    }

    private companion object {
        /** Skia's own order where it is one of the two the tile's words can be written in; else RGBA, converted on drawing. */
        val NATIVE: ColorType = ColorType.N32.takeIf { it == ColorType.BGRA_8888 || it == ColorType.RGBA_8888 } ?: ColorType.RGBA_8888

        /** The tile's words are RGBA (red the low byte); BGRA wants red and blue swapped. */
        val SWAP = NATIVE == ColorType.BGRA_8888
    }
}

actual val groundPixelsWork: Boolean = true
