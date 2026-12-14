package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.look.material.MaterialShaderInputs
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.neue.theme.MaterialSksl
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.FilterTileMode
import org.jetbrains.skia.Image
import org.jetbrains.skia.ImageInfo
import org.jetbrains.skia.Paint
import org.jetbrains.skia.Rect
import org.jetbrains.skia.RuntimeEffect
import org.jetbrains.skia.RuntimeShaderBuilder
import org.jetbrains.skia.SamplingMode
import org.jetbrains.skia.Surface
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The shader path draws the CPU path's pixels (MATERIAL.md §9): `material.sksl` on Skia's CPU raster backend (Skiko, which
 * runs runtime effects in 32-bit floats as a GPU does), from the port's own inputs, against the port's own tile, at seven
 * steps of every golden case — at least 99.95 % of the pixels identical and none more than 12 of 255 apart. Measured with
 * skia-python against material.js: 99.993 % or more, the worst step 99.976 %.
 */
class MaterialShaderParityTest {
    private val golden = File("../../docs/neue-ui/material/golden")
    private val at = setOf(0, 12, 24, 36, 48, 60, 80)

    @Test
    fun theSourceIsTheToolsShaderWordForWord() {
        // Git can check out CRLF on Windows. Kotlin normalizes the embedded literal to LF.
        assertEquals(File("../../tools/neue-ui-material/material.sksl").readText().replace("\r\n", "\n"), MaterialSksl.SOURCE)
    }

    @Test
    fun theShaderDrawsTheCpuPathsPixels() {
        val effect = RuntimeEffect.makeForShader(MaterialSksl.SOURCE)
        val cases = Json.parseToJsonElement(File(golden, "cases.json").readText()).jsonObject["cases"]!!.jsonArray.map { it.jsonObject }
        val report = StringBuilder()
        for (case in cases) {
            val name = case["name"]!!.jsonPrimitive.content
            val holds = case["hold"]?.jsonArray?.map { r -> val o = r.jsonObject; MaterialTile.Hold(o["x"]!!.jsonPrimitive.double, o["y"]!!.jsonPrimitive.double, o["w"]!!.jsonPrimitive.double, o["h"]!!.jsonPrimitive.double) } ?: emptyList()
            val g = MaterialTile(case["W"]!!.jsonPrimitive.double, case["H"]!!.jsonPrimitive.double, case["k"]!!.jsonPrimitive.double, holds = holds, recede = case["recede"]?.jsonPrimitive?.booleanOrNull ?: false)
            var same = 0L
            var all = 0L
            var far = 0
            fun check(step: Int) {
                if (step !in at) return
                val (s, a, f) = compare(effect, g, MaterialShaderInputs.of(g))
                same += s; all += a; far = maxOf(far, f)
                assertTrue(s >= a * 0.9995, "$name step $step: ${s * 100.0 / a} % identical, under 99.95 %")
                assertTrue(f <= 12, "$name step $step: a pixel $f of 255 apart, over 12")
            }
            g.step(0.0, 0.0)
            check(0)
            for ((i, e) in case["inputs"]!!.jsonArray.map { it.jsonObject }.withIndex()) {
                val now = e["now"]!!.jsonPrimitive.double
                e["ptr"]?.takeIf { it is JsonObject }?.jsonObject?.let { p ->
                    g.pointer(p["x"]!!.jsonPrimitive.double, p["y"]!!.jsonPrimitive.double, p["inside"]!!.jsonPrimitive.boolean, p["nx"]!!.jsonPrimitive.double, p["ny"]!!.jsonPrimitive.double, now)
                }
                if (e["leave"]?.jsonPrimitive?.booleanOrNull == true) g.leave()
                g.ease(1.0 / 15, now)
                g.step(e["dt"]!!.jsonPrimitive.double, now)
                check(i + 1)
            }
            report.append("MATERIAL SHADER $name: ${"%.4f".format(same * 100.0 / all)} % identical, at most $far of 255 apart\n")
        }
        print(report)
    }

    /** The shader drawn at the tile's own size (one device pixel a tile pixel) against [g]'s tile: identical, all, farthest. */
    private fun compare(effect: RuntimeEffect, g: MaterialTile, inputs: MaterialShaderInputs): Triple<Long, Long, Int> {
        val b = RuntimeShaderBuilder(effect)
        for ((name, v) in inputs.uniforms) {
            val f = FloatArray(v.size) { v[it].toFloat() }
            when {
                name == "uPP" -> b.uniform(name, 1f)
                name == "uTrail" -> b.uniform(name, f)
                f.size == 1 -> b.uniform(name, f[0])
                f.size == 2 -> b.uniform(name, f[0], f[1])
                f.size == 3 -> b.uniform(name, f[0], f[1], f[2])
                else -> b.uniform(name, f[0], f[1], f[2], f[3])
            }
        }
        for ((name, img) in listOf("field" to inputs.field, "lut" to inputs.lut, "hash" to inputs.hash)) {
            val image = Image.makeRaster(ImageInfo(img.w, img.h, ColorType.RGBA_8888, ColorAlphaType.OPAQUE), img.bytes, img.w * 4)
            b.child(name, image.makeShader(FilterTileMode.CLAMP, FilterTileMode.CLAMP, SamplingMode.DEFAULT, null))
        }
        val w = g.cols
        val h = g.rows
        val surface = Surface.makeRaster(ImageInfo(w, h, ColorType.RGBA_8888, ColorAlphaType.PREMUL))
        surface.canvas.drawRect(Rect.makeWH(w.toFloat(), h.toFloat()), Paint().apply { shader = b.makeShader() })
        val read = org.jetbrains.skia.Bitmap().apply { allocPixels(ImageInfo(w, h, ColorType.RGBA_8888, ColorAlphaType.PREMUL)) }
        check(surface.readPixels(read, 0, 0)) { "no pixels read" }
        val px = read.readPixels() ?: error("no pixels read")
        var same = 0L
        var far = 0
        for (i in 0 until w * h) {
            val v = g.tile[i]
            var d = 0
            for (c in 0 until 3) d = maxOf(d, kotlin.math.abs((px[4 * i + c].toInt() and 255) - ((v ushr (8 * c)) and 255)))
            if (d == 0) same++ else far = maxOf(far, d)
        }
        return Triple(same, (w * h).toLong(), far)
    }
}
