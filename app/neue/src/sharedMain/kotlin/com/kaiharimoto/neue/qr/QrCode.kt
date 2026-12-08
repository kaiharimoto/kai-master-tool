package com.kaiharimoto.neue.qr

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color

/*
 * A QR code's picture, named content (NEUE-UI §12; the lead's ruling, 2026-12-08). This file draws only that: black modules
 * on white with the quiet zone round them, in both looks, since a scanner reads black on white. Every word round a code is
 * its dialog's.
 */

/**
 * The modules on white, each a whole number of pixels so no edge is blurred by
 * antialiasing, with the quiet zone round them, centred in the square it is given.
 */
@Composable
fun QrPicture(matrix: QrMatrix, modifier: Modifier = Modifier) {
    Canvas(modifier) {
        drawRect(Color.White)
        val span = matrix.size + QrMatrix.QUIET * 2
        val module = kotlin.math.floor(minOf(size.width, size.height) / span).coerceAtLeast(1f)
        val left = kotlin.math.floor((size.width - module * span) / 2) + module * QrMatrix.QUIET
        val top = kotlin.math.floor((size.height - module * span) / 2) + module * QrMatrix.QUIET
        for (y in 0 until matrix.size) {
            var x = 0
            while (x < matrix.size) {
                if (!matrix[x, y]) {
                    x++
                    continue
                }
                // A run of dark modules along the row is one rectangle.
                val start = x
                while (x < matrix.size && matrix[x, y]) x++
                drawRect(Color.Black, Offset(left + start * module, top + y * module), Size((x - start) * module, module))
            }
        }
    }
}
