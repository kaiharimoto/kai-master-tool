package com.kaiharimoto.neue.present

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Run
import com.kaiharimoto.mastertool.core.present.RunStyle
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.Themes
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.SlideView
import com.kaiharimoto.neue.present.paint.rememberSlideFonts
import kotlin.test.Test
import kotlin.test.assertTrue

class ProfileScaleTest {
    /** Check the visible result. A correct fit in the 1080p report used to shrink to 30% in the editor. */
    @Test fun smallLabelsKeepTheirPrintedProportionsInTheEditorAndConsole() {
        val slide = Slide("s", elements = listOf(
            Element("t", Element.TEXT, 120f, 120f, 980f, 48f, paras = listOf(
                Para(listOf(Run("Simultaneous Equation Cannons", RunStyle(size = 32f)))),
            )),
        ))
        val p = Presentation("p", "Sample", theme = Themes.NEUE, slides = listOf(slide))

        fun inkWidth(width: Int, density: Density): Float {
            val scene = ImageComposeScene(width, width * 9 / 16, density)
            try {
                scene.setContent {
                    val ctx = SlideContext(p, rememberSlideFonts(), { null }, { null })
                    SlideView(ctx, slide, null, Box(0f, 0f, 1920f, 1080f), Modifier.fillMaxSize(), final = true)
                }
                repeat(4) { scene.render(it * 16_666_667L).close() }
                scene.render(83_333_335L).use { image ->
                    val pixels = image.toComposeImageBitmap().toPixelMap()
                    var first = width
                    var last = -1
                    for (y in 0 until width / 8) for (x in 0 until width) {
                        val c = pixels[x, y]
                        if (c.alpha > 0.5f && c.red < 0.75f) {
                            first = minOf(first, x)
                            last = maxOf(last, x)
                        }
                    }
                    assertTrue(last > first, "Missing ink at $width")
                    return (last - first + 1).toFloat() / width
                }
            } finally {
                scene.close()
            }
        }

        val reference = inkWidth(1920, Density(1f))
        assertTrue(reference in 0.14f..0.38f)
        for ((width, density) in listOf(448 to Density(1f), 800 to Density(1.5f, 1.25f), 1280 to Density(2f))) {
            val relative = inkWidth(width, density) / reference
            assertTrue(relative in 0.9f..1.1f, "Label at $width is $relative of its expected width.")
        }
    }
}
