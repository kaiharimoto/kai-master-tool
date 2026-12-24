package com.kaiharimoto.neue.ai.chessy

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.unit.Density
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import org.jetbrains.skia.EncodedImageFormat
import java.io.File
import kotlin.test.Test

/**
 * The takeover held still at named moments over a made-up app of plain boxes, for the Rust rewrite to be held to (R7.8e).
 * Written only into the folder `NEUE_CHESSY_SHEETS` names; without it this does nothing. Her own figure and Ai's face are
 * alive and never the same twice, so what is compared is the rest.
 */
class TakeoverSheetsTest {
    private val out = System.getenv("NEUE_CHESSY_SHEETS")?.let(::File)

    @Test
    fun theTakeoverAtItsMoments() {
        if (out == null) return
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val ai = TestHolders.make(scope).ai
        val wide = listOf(1f, 2.3f, 3.4f, 5.5f, 6.6f, 7.4f, 8.7f, 9.1f, 9.45f, 12f, 20f, 29.6f, 30.3f, 31.5f, 31.9f, 34.5f, 35.95f, 37f, 43.8f)
        runBlocking(Dispatchers.Swing) {
            shots(ai, "wide-light", NuLook.LIGHT, 960, 600, 1f, wide)
            shots(ai, "wide-dark", NuLook.DARK, 960, 600, 1f, listOf(3.4f, 8.7f, 34.5f, 43.8f))
            shots(ai, "tall-light", NuLook.LIGHT, 540, 1200, 1.3125f, listOf(3.4f, 8.7f, 12f, 30.3f, 34.5f, 43.8f))
        }
        scope.cancel()
    }

    private suspend fun shots(ai: AiState, name: String, look: NuLook, w: Int, h: Int, density: Float, moments: List<Float>) {
        val scene = ImageComposeScene(w, h, Density(density), coroutineContext = kotlin.coroutines.coroutineContext) {
            NuTheme(look) {
                App(ai)
                TakeoverLayer(ai)
            }
        }
        var frame = 0L
        try {
            for ((i, at) in moments.withIndex()) {
                ai.takeovers.freeze(at)
                // the fonts and her pictures are read off this thread
                repeat(if (i == 0) 60 else 8) { scene.render(frame++ * 16_666_667L); delay(20) }
                File(out, "takeover-$name-$at.png").writeBytes(scene.render(frame++ * 16_666_667L).encodeToData(EncodedImageFormat.PNG)!!.bytes)
            }
        } finally {
            scene.close()
        }
    }

    /** Forty plain boxes on the look's paper, held as the window holds the live app. */
    @Composable
    private fun App(ai: AiState) {
        val layer = rememberGraphicsLayer()
        Box(
            Modifier.fillMaxSize().drawWithContent {
                layer.record { this@drawWithContent.drawContent() }
                ai.takeovers.layer = layer
                drawLayer(layer)
            }.hold(),
        ) {
            Canvas(Modifier.fillMaxSize()) {
                for (i in 0 until 40) {
                    val colour = Color((i * 53) % 256, (i * 97) % 256, (i * 151) % 256)
                    val at = Offset((i * 137 % 100) / 100f * size.width, (i * 61 % 100) / 100f * size.height)
                    drawRect(colour, Offset(kotlin.math.floor(at.x), kotlin.math.floor(at.y)), Size(40f + i % 7 * 12f, 30f + i % 5 * 14f))
                }
            }
        }
    }
}
