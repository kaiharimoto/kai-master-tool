package com.kaiharimoto.neue

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toComposeImageBitmap
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Themes
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.SlideView
import com.kaiharimoto.neue.present.paint.rememberSlideFonts
import com.kaiharimoto.neue.qr.QrMatrix
import java.awt.image.BufferedImage
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import org.jetbrains.skia.EncodedImageFormat

/**
 * Every kind of thing a slide holds, drawn as the Rust rewrite's painter is held to it (`docs/rust/R0.md`): the made-up
 * presentation in `fixtures/ui/present/kinds.json`, each slide at 1920 by 1080, two of them in every theme.
 *
 * With `NEUE_SLIDES_WRITE=1` the pictures are written beside it as `kind-<slide>-<theme>.png`; without, the file is read
 * and nothing is drawn. What a line of words looks like depends on the system, so they are Linux's.
 */
class SlideKindsPicturesTest {
    private val folder = File("../../fixtures/ui/present")

    /** A made-up picture, by a rule the Rust test follows too: two colours running into each other under a check. */
    private fun made(w: Int, h: Int, seed: Int): ImageBitmap {
        val image = BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB)
        for (y in 0 until h) for (x in 0 until w) {
            val check = if ((x / 10 + y / 10) % 2 == 0) 60 + seed * 20 else 200
            image.setRGB(x, y, (0xFF shl 24) or ((x * 255 / w) shl 16) or ((y * 255 / h) shl 8) or check)
        }
        return image.toComposeImageBitmap()
    }

    /** Words a slide's code may hold: digits, an address, letters of Latin-1 and ones it has not, at lengths that change its form. */
    private fun codes(): List<String> = listOf("", "7", "42", "123", "https://example.com/a-made-up-deck", "Caf\u00e9", "\u6c34 and fire \ud83c\udccf", "MADE UP") +
        listOf(5, 17, 40, 77, 230, 231, 700, 1400, 2331, 2953).flatMap { n ->
            listOf("0123456789".repeat(n / 10 + 1).take(n), "a made-up word ".repeat(n / 15 + 1).take(n), "MADE-UP ".repeat(n / 8 + 1).take(n))
        }

    /** `fixtures/ui/qr/words.txt`: each code's width, the FNV-1a hash of its modules and its words. */
    @Test
    fun theCodesAreWhatKotlinMakes() {
        val now = codes().joinToString("") { words ->
            val code = assertNotNull(QrMatrix.of(words))
            var hash = 0xcbf29ce484222325uL
            for (y in 0 until code.size) for (x in 0 until code.size) hash = (hash xor (if (code[x, y]) 1uL else 0uL)) * 0x100000001b3uL
            "${code.size} ${hash.toString(16)} $words\n"
        }
        val file = File("../../fixtures/ui/qr/words.txt")
        if (System.getenv("NEUE_SLIDES_WRITE") == "1") file.writeText(now)
        assertEquals(now, file.readText())
    }

    @Test
    fun everyKindIsDrawn() {
        val p = assertNotNull(PresentCodec.decode(File(folder, "kinds.json").readText()))
        if (System.getenv("NEUE_SLIDES_WRITE") != "1") return
        val pictures = mapOf("made-up.png" to made(160, 90, 0)) + (1..6).associate { "card-$it.png" to made(100, 146, it) }
        val names = (1..6).associateWith { Card(CardId(it), "Made-up card $it", "Normal Monster", "normal") }
        val everywhere = setOf("words", "focus")
        for (slide in p.slides) {
            val themes = if (slide.id in everywhere) Themes.all.map { it.id } else listOf(Themes.NEUE, Themes.ARENA)
            for (theme in themes) {
                val show = CompiledShow(p.copy(theme = theme))
                val index = show.slides.indexOfFirst { it.id == slide.id }
                val scene = ImageComposeScene(1920, 1080)
                scene.setContent {
                    val ctx = SlideContext(show.presentation, rememberSlideFonts(), { names[it] }, { pictures[it] })
                    // Compose's stroke paint begins out of step with itself: until some line has asked for another corner, a round
                    // one is drawn sharp. In the app one always has; here this one does.
                    Canvas(Modifier) { drawLine(Color.Transparent, Offset.Zero, Offset(1f, 1f)); drawRect(Color.Transparent, style = Stroke(1f)) }
                    SlideView(
                        ctx, show.slides[index], show.zone(index), show.stage(index), Modifier.fillMaxSize(),
                        deck = if (slide.deck != null) ({ show.deckFrame(index) }) else null,
                        deckKeys = show.deckFrame(index)?.cards?.map { it.key }.orEmpty(),
                    )
                }
                // The faces are read off the frame's thread: a few frames with room between them.
                var t = 0L
                repeat(8) {
                    scene.render(t)
                    t += 16_000_000L
                    Thread.sleep(60)
                }
                val data = assertNotNull(scene.render(t).encodeToData(EncodedImageFormat.PNG))
                File(folder, "kind-${slide.id}-$theme.png").writeBytes(data.bytes)
                scene.close()
            }
        }
    }
}
