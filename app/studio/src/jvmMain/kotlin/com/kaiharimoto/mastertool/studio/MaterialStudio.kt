package com.kaiharimoto.mastertool.studio

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.look.material.MaterialCadence
import com.kaiharimoto.mastertool.core.look.material.MaterialLadder
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialShaderInputs
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.neue.theme.GroundPixels
import com.kaiharimoto.neue.theme.MaterialGround
import com.kaiharimoto.neue.theme.MaterialGroundState
import com.kaiharimoto.neue.theme.MaterialLook
import java.io.File
import java.util.Locale

/**
 * Material's ground measured on its own (`docs/neue-ui/MATERIAL.md` §4.3, §4.4; `--material-cost=true`), written as
 * `<name>.ground.json` for `tools/budgets.py`'s `materialGround`:
 * - **groundMs**: the frame thread's cost of the ground a frame — whole 1920 × 1080 repaints of the ground alone (the CPU path,
 *   its picture held), less the same of Material's flat paper, medians of 30 in the studio's software Skia (budget 2 ms). A
 *   page's median with Material on less off would bury 2 ms in the page's own run-to-run noise (about 16 ms here).
 * - **groundShaderCpuPct**: the shader path's CPU half alone — the clock, the field and the pointer's state
 *   (`stepForShader`), the field image written into its bitmap, the uniforms — as a share of one core at 15 steps a
 *   second (budget 3 %; `material.js` measured 2.4 % in V8).
 * - **groundCpuPct** and **rung**: the CPU path's step (the tile and its bitmap) at kai's pixel, at 15 steps a second, and
 *   the rung the app's own ladder ([MaterialLadder]) takes for that cost. The ladder holds that path's budget at run time,
 *   so it is said, not budgeted.
 */
fun materialCostShot(map: Map<String, String>, out: File, name: String) {
    val width = map["width"]?.toInt() ?: 1920
    val height = map["height"]?.toInt() ?: 1080
    val k = map["density"]?.toFloat() ?: 1f
    fun ms(x: Double) = "%.2f".format(Locale.ROOT, x)
    fun median(xs: List<Double>) = xs.sorted()[xs.size / 2]

    // The frame thread: the ground's picture against flat paper, each a whole repaint.
    fun repaints(content: @androidx.compose.runtime.Composable () -> Unit, ready: (() -> Boolean)?): Double {
        val scene = ImageComposeScene(width, height, Density(k), content = content)
        try {
            var t = 0L
            val until = System.nanoTime() + 20_000_000_000L
            do {
                scene.render(t)
                t += 16_666_667L
                if (ready == null || ready()) break
                Thread.sleep(20)
            } while (System.nanoTime() < until)
            repeat(10) { scene.render(t); t += 16_666_667L }
            return median(List(30) {
                val started = System.nanoTime()
                scene.render(t)
                t += 16_666_667L
                (System.nanoTime() - started) / 1e6
            })
        } finally {
            scene.close()
        }
    }
    val state = MaterialGroundState()
    val ground = repaints({ MaterialGround(state, MaterialSettings.KAI, motion = false, modifier = Modifier.fillMaxSize()) }) { state.path == "cpu" && state.bitmapsMade > 0 }
    val paper = repaints({ Box(Modifier.fillMaxSize().background(MaterialLook.paper)) }, null)
    val groundMs = ground - paper

    // The worker's half of each path, at this window, warmed first so the JIT has had its say.
    val w = width / k.toDouble()
    val h = height / k.toDouble()
    fun steps(work: (MaterialTile, Double, Double) -> Unit): Double {
        val tile = MaterialTile(w, h, k.toDouble(), width, height, MaterialSettings.KAI)
        tile.step(0.0, 0.0)
        var now = 0.0
        val dt = MaterialCadence.groundDt(MaterialSettings.KAI, tile.rate, 1.0)
        fun one(): Double {
            now += 1000.0 / STEPS
            val x = w * (0.5 + 0.4 * kotlin.math.sin(now / 900))
            val y = h * (0.5 + 0.3 * kotlin.math.cos(now / 1300))
            tile.pointer(x, y, true, x / w * 2 - 1, y / h * 2 - 1, now)
            val started = System.nanoTime()
            tile.ease(1.0 / STEPS, now)
            work(tile, dt, now)
            return (System.nanoTime() - started) / 1e6
        }
        repeat(150) { one() }
        return median(List(150) { one() })
    }
    val field = MaterialShaderInputs.field(MaterialTile(w, h, k.toDouble(), width, height, MaterialSettings.KAI).also { it.step(0.0, 0.0) })
    val fieldPixels = GroundPixels(field.w, field.h)
    val words = IntArray(field.w * field.h)
    val shaderStep = steps { tile, dt, now ->
        tile.stepForShader(dt, now)
        val f = MaterialShaderInputs.field(tile)
        for (i in words.indices) {
            words[i] = (f.bytes[4 * i].toInt() and 255) or ((f.bytes[4 * i + 1].toInt() and 255) shl 8) or
                ((f.bytes[4 * i + 2].toInt() and 255) shl 16) or ((f.bytes[4 * i + 3].toInt() and 255) shl 24)
        }
        fieldPixels.write(words)
        MaterialShaderInputs.uniforms(tile, (tile.cols shr 1) + 130, (tile.rows shr 1) + 130, 64.0, 64.0)
    }
    val tilePixels = MaterialTile(w, h, k.toDouble(), width, height, MaterialSettings.KAI).let { GroundPixels(it.cols, it.rows) }
    val cpuStep = steps { tile, dt, now ->
        tile.step(dt, now)
        tilePixels.write(tile.tile)
    }
    val shaderPct = shaderStep * STEPS / 10.0
    val cpuPct = cpuStep * STEPS / 10.0
    // The rung the app's own ladder takes for this cost (MaterialLadder: 30 steps, then its hold).
    val rung = MaterialLadder(0).let { ladder ->
        repeat(MaterialLadder.WINDOW) { ladder.record((cpuStep * 1e6).toLong(), MaterialLadder.HOLD_NS + it) }
        ladder.rung
    }
    val json = "{\"name\":\"$name\",\"width\":$width,\"height\":$height,\"density\":$k," +
        "\"groundMs\":${ms(groundMs)},\"groundRepaintMs\":${ms(ground)},\"paperRepaintMs\":${ms(paper)}," +
        "\"groundShaderCpuPct\":${ms(shaderPct)},\"shaderStepMs\":${ms(shaderStep)}," +
        "\"groundCpuPct\":${ms(cpuPct)},\"cpuStepMs\":${ms(cpuStep)},\"rung\":$rung}"
    out.mkdirs()
    File(out, "$name.ground.json").writeText(json + "\n")
    println("[neue-studio] $name ground measured: $json")
}

/** Steps a second awake (MATERIAL.md §4.1). */
private const val STEPS = 15
