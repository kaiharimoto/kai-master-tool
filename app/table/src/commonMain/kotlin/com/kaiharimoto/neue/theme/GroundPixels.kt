package com.kaiharimoto.neue.theme

import androidx.compose.ui.graphics.ImageBitmap

/**
 * One bitmap of Material's tile, made once per size and written in place each step (`docs/neue-ui/MATERIAL.md` §2, §4.4):
 * on Skia the bitmap's own pixel memory, on Android `Bitmap.setPixels`. Nothing native is made per step. Two of these are
 * the ground's double buffer: one written while the other is drawn.
 */
expect class GroundPixels(cols: Int, rows: Int) {
    /** The bitmap, as Compose draws it. */
    val image: ImageBitmap

    /** Writes a step's tile (little-endian RGBA words, `MaterialTile.tile`) into the bitmap. */
    fun write(tile: IntArray)
}

/** Whether this platform has [GroundPixels]; where it has not (the Lounge's page, for now), Material is its flat ground. */
expect val groundPixelsWork: Boolean
