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

/** The desk: a Skia bitmap allocated once, its own pixel memory written through a direct buffer over it. */
actual class GroundPixels actual constructor(cols: Int, rows: Int) {
    private val bitmap = Bitmap().apply { allocPixels(ImageInfo(cols, rows, ColorType.RGBA_8888, ColorAlphaType.OPAQUE)) }
    private val pixels: IntBuffer = bitmap.peekPixels()!!.let { pm ->
        BufferUtil.getByteBufferFromPointer(pm.addr, pm.computeByteSize()).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer()
    }

    actual val image: ImageBitmap = bitmap.asComposeImageBitmap()

    actual fun write(tile: IntArray) {
        pixels.clear()
        pixels.put(tile)
        bitmap.notifyPixelsChanged()
    }
}

actual val groundPixelsWork: Boolean = true
