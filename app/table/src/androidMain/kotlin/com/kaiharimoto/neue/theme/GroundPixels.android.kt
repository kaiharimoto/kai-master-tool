package com.kaiharimoto.neue.theme

import android.graphics.Bitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap

/** Android: a bitmap made once, its pixels set each step (`setPixels` wants ARGB words; the tile is little-endian RGBA). */
actual class GroundPixels actual constructor(private val cols: Int, private val rows: Int) {
    private val bitmap: Bitmap = Bitmap.createBitmap(cols, rows, Bitmap.Config.ARGB_8888).apply {
        density = Bitmap.DENSITY_NONE
        setHasAlpha(false)
    }
    private val argb = IntArray(cols * rows)

    actual val image: ImageBitmap = bitmap.asImageBitmap()

    actual fun write(tile: IntArray) {
        for (i in tile.indices) {
            val v = tile[i]
            argb[i] = (v and 0xff00ff00.toInt()) or ((v and 0xff) shl 16) or ((v ushr 16) and 0xff)
        }
        bitmap.setPixels(argb, 0, cols, 0, 0, cols, rows)
    }
}

actual val groundPixelsWork: Boolean = true
