package com.kaiharimoto.neue.ai.chessy

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.ai.avatar.MarkList
import com.kaiharimoto.mastertool.core.ai.avatar.MarkShape
import com.kaiharimoto.mastertool.core.ai.chessy.toys.Rope
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftBody
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftKind
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftMeshes
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftModel
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.neue.cards.HoloCache
import com.kaiharimoto.neue.ai.chessy.PetToysInk.catnip
import com.kaiharimoto.neue.ai.chessy.PetToysInk.mouse
import com.kaiharimoto.neue.ai.chessy.PetToysInk.wand
import com.kaiharimoto.neue.ai.chessy.PetToysInk.yarn
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import org.jetbrains.skia.EncodedImageFormat
import java.io.File
import kotlin.test.Test

/**
 * What of her room is drawn the same every time, as sheets for the Rust rewrite to be held to (R7.8e): each toy turned and
 * tipped, the marks a finger leaves, her box with a line half typed. Written only into the folder `NEUE_CHESSY_SHEETS` names;
 * without it this does nothing. The room itself is alive and never the same twice.
 */
class ChessySheetsTest {
    private val out = System.getenv("NEUE_CHESSY_SHEETS")?.let(::File)

    /** `cells` of 200 dp, five to a row, drawn in [look] at two pixels a dp. */
    private fun sheet(name: String, look: NuLook, cells: List<@Composable () -> Unit>) {
        val folder = out ?: return
        val rows = (cells.size + 4) / 5
        runBlocking(Dispatchers.Swing) {
            val scene = ImageComposeScene(2000, rows * 400, Density(2f), coroutineContext = coroutineContext) {
                NuTheme(look) {
                    Column(Modifier.fillMaxSize().background(Nu.colors.paper)) {
                        for (row in cells.chunked(5)) Row { for (cell in row) Box(Modifier.size(200.dp)) { cell() } }
                    }
                }
            }
            try {
                // the fonts are read off this thread
                repeat(30) { scene.render(it * 16_666_667L); delay(20) }
                File(folder, "$name.png").writeBytes(scene.render(600_000_000L).encodeToData(EncodedImageFormat.PNG)!!.bytes)
            } finally {
                scene.close()
            }
        }
    }

    private fun drawn(draws: DrawScope.(NuColors) -> Unit): @Composable () -> Unit = {
        val c = Nu.colors
        Canvas(Modifier.fillMaxSize()) { draws(c) }
    }

    /** A rope hanging from ([x], [y]), swung to one side. */
    private fun rope(links: Int, x: Float, y: Float, step: Float): Rope = Rope(links, step).also { r ->
        for (i in 0..r.n) { r.x[i] = x + kotlin.math.sin(i * .5f) * step * 1.4f; r.y[i] = y + i * step }
    }

    @Test fun toys() {
        fun turned(w: Double, x: Double, y: Double, z: Double) = Quat(w, x, y, z).normalized()
        val turns = listOf(turned(1.0, .0, .0, .0), turned(.8, .5, -.2, .3), turned(.2, -.6, .7, .1))
        for ((word, look) in listOf("light" to NuLook.LIGHT, "dark" to NuLook.DARK)) sheet("chessy-toys-$word", look, listOf(
            drawn { c -> yarn(200f, 200f, 90f, turns[0], c, null, 2f) },
            drawn { c -> yarn(200f, 160f, 80f, turns[1], c, rope(8, 220f, 230f, 16f), 2f) },
            drawn { c -> yarn(200f, 160f, 40f, turns[2], c, rope(8, 200f, 190f, 16f), 2f) },
            drawn { c -> mouse(200f, 200f, 240f, turns[0], 0f, c, null, 2f) },
            drawn { c -> mouse(200f, 200f, 240f, turned(.97, .0, .26, .0), .8f, c, rope(6, 90f, 200f, 18f), 2f) },
            drawn { c -> mouse(200f, 200f, 150f, turned(.1, .0, 1.0, .0), 2.2f, c, null, 2f) },
            drawn { c -> mouse(200f, 200f, 240f, turns[1], 1.4f, c, null, 2f) },
            drawn { c -> wand(60f, 330f, 300f, 60f, null, 0f, 120f, c, 2f) },
            drawn { c -> wand(60f, 200f, 260f, 40f, rope(7, 260f, 40f, 22f), 1400f, 110f, c, 2f) },
            drawn { c -> catnip(200f, 200f, 200f, c, 2f) },
            drawn { c -> catnip(200f, 200f, 200f, c, 2f, angle = 125f, fill = .4f) },
            drawn { c -> catnip(200f, 200f, 120f, c, 2f, angle = -30f, fill = 0f) },
            drawn { c -> catnip(200f, 200f, 200f, c, 2f, faded = true) },
        ))
    }

    @Test fun touch() {
        fun particles(vararg marks: Triple<MarkShape, Float, Float>) = MarkList(8).also { l -> for ((i, m) in marks.withIndex()) l.add(m.first, m.second, m.third, 26f + i * 8f, 1f - i * .2f, rot = i * 30f) }
        for ((word, look) in listOf("light" to NuLook.LIGHT, "dark" to NuLook.DARK)) sheet("chessy-touch-$word", look, listOf(
            drawn { c -> with(ChessyInk) { drawPaw(Offset(200f, 200f), 8f, false, c.ink, c.paper) } },
            drawn { c -> with(ChessyInk) { drawPaw(Offset(200f, 200f), 8f, true, c.ink, c.paper) } },
            drawn { c -> with(ChessyInk) { touchPrint(Offset(120f, 120f), 40f, 4f, .2f, c.ink, c.paper); touchPrint(Offset(280f, 280f), -70f, 4f, .7f, c.ink, c.paper) } },
            drawn { _ -> with(ChessyInk) { touchRipple(Offset(100f, 200f), 2f, .1f); touchRipple(Offset(280f, 200f), 2f, .6f) } },
            drawn { _ -> with(ChessyInk) { touchRing(Offset(110f, 200f), 2f, 0f); touchRing(Offset(290f, 200f), 2f, 1f) } },
            drawn { _ -> with(ChessyInk) { particles(particles(Triple(MarkShape.HEART, 100f, 120f), Triple(MarkShape.STAR, 280f, 140f), Triple(MarkShape.HEART, 200f, 300f)), Offset(.3f, -.2f)) } },
        ))
    }

    /** Her gifts as solids: each as it rests and turned, the crystal at three moments, the chest open, the box coming into being. */
    @Test fun gifts() {
        fun turned(w: Double, x: Double, y: Double, z: Double) = Quat(w, x, y, z).normalized()
        fun solid(model: GiftModel, q: Quat, t: Float, unit: Float, drawer: Double = .0, alpha: Float = 1f): @Composable () -> Unit = {
            val c = Nu.colors
            Canvas(Modifier.fillMaxSize()) {
                with(GiftInk) { drawModel(model, 200f, 200f, unit, q, c, t, shift = { if (it == 1) V3(.0, .0, drawer) else V3.ZERO }, stars = HoloCache(), alpha = alpha) }
            }
        }
        fun coming(made: Float, slot: Int): @Composable () -> Unit = {
            val c = Nu.colors
            val still = Modifier.offset(50.dp, 50.dp).size(100.dp)
            with(GiftInk) { Canvas(still.glitchIn({ made }, { slot })) { drawModel(GiftMeshes.box, 100f, 100f, 100f, GiftBody.BOX_REST, c, 0f) } }
        }
        val heart = GiftMeshes.of(GiftKind.HEART)
        val side = turned(.8, .1, .55, -.1)
        for ((word, look) in listOf("light" to NuLook.LIGHT, "dark" to NuLook.DARK)) sheet("chessy-gifts-$word", look, listOf(
            solid(heart, GiftBody.restOf(GiftKind.HEART), 0f, 260f), solid(heart, side, 3.3f, 260f), solid(heart, turned(.3, -.4, .8, .2), 17.9f, 260f),
            solid(GiftMeshes.of(GiftKind.CUPCAKE), GiftBody.restOf(GiftKind.CUPCAKE), 0f, 260f), solid(GiftMeshes.of(GiftKind.CUPCAKE), side, 0f, 260f),
            solid(GiftMeshes.of(GiftKind.NOTE), GiftBody.restOf(GiftKind.NOTE), 0f, 240f), solid(GiftMeshes.of(GiftKind.CARD), side, 0f, 240f),
            solid(GiftMeshes.of(GiftKind.PHOTO), turned(.2, .1, .9, .0), 0f, 240f),
            solid(GiftMeshes.chest, GiftBody.CHEST_REST, 0f, 300f), solid(GiftMeshes.chest, GiftBody.CHEST_REST, 0f, 300f, drawer = .35),
            solid(GiftMeshes.box, GiftBody.BOX_REST, 0f, 260f), solid(GiftMeshes.box, side, 0f, 260f, alpha = .4f),
            coming(.3f, 7), coming(.65f, 40), coming(.95f, 41),
        ))
    }

    /** Her box: a line half typed with its caret, one all typed, one that is thrown and leans. In letters her family has. */
    @Test fun says() {
        val said = listOf(Triple("Ten more minutes, please. The mouse is not tired yet.", 19, 0f), Triple("Again!", 99, 0f), Triple("Hold still, it is only a small paw.", 99, -4f))
        sheet("chessy-says", NuLook.LIGHT, said.map { (line, typed, tilt) ->
            { Box(Modifier.offset(12.dp, 12.dp)) { ChessySay(line, typed, "Chessy", tilt, { true }, Modifier.widthIn(max = 170.dp), textSize = 18.sp) } }
        })
    }
}
