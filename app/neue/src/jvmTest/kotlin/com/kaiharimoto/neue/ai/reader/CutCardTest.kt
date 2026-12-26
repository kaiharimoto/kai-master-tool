package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.RecordingInk
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** B641: a card in a cut box was made as small as the cut, and stood outside it: one set face down in a guide showed its front. */
@OptIn(ExperimentalTestApi::class)
class CutCardTest {
    private fun drawn(what: (RecordingInk) -> Unit): Drawing = RecordingInk().also(what).drawing(W, H)

    @Test
    fun aBackCutInPartsIsTheBackWhole() = runDesktopComposeUiTest(300, 200) {
        val whole = drawn { it.back(5f, 5f, 60f, 87f) }
        // As a set card's back is drawn (`Pen.setFade`): bands of it one under another, and the rest.
        val cut = drawn { ink ->
            var y = 0f
            while (y < 40f) { ink.clip(5f, 5f + y, 60f, 1f) { ink.back(5f, 5f, 60f, 87f) }; y += 1f }
            ink.clip(5f, 45f, 60f, 47f) { ink.back(5f, 5f, 60f, 87f) }
        }
        var shown by mutableStateOf(whole)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                // At a zoom whose points are no whole pixels, too: neighbouring cuts share an edge.
                NuTheme(NuLook.LIGHT) { Box(Modifier.background(Color.White)) { DrawingView(shown, Z, { null }) } }
            }
        }
        // Both in one place: a picture is sampled by where it stands.
        val pictures = listOf(whole, cut).map {
            shown = it
            waitForIdle()
            val pixels = onRoot().captureToImage().toPixelMap()
            List(pixels.height) { y -> List(pixels.width) { x -> pixels[x, y] } }
        }
        val (one, other) = pictures.map { it.flatten() }
        assertEquals(0, one.zip(other).count { (a, b) -> a != b }, "of ${one.size} pixels")
        assertTrue(one.count { it != Color.White } > 60 * 87, "a back is there")
    }

    private companion object {
        const val W = 80f
        const val H = 100f
        const val Z = 1.3f
    }
}
