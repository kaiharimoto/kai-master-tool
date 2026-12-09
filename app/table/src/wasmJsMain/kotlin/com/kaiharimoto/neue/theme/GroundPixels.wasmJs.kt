package com.kaiharimoto.neue.theme

import androidx.compose.ui.graphics.ImageBitmap

/** The Lounge's page offers Light and Dark only in the first build (MATERIAL.md §12): never made here. */
actual class GroundPixels actual constructor(cols: Int, rows: Int) {
    actual val image: ImageBitmap = ImageBitmap(1, 1)

    actual fun write(tile: IntArray) = Unit
}

actual val groundPixelsWork: Boolean = false
