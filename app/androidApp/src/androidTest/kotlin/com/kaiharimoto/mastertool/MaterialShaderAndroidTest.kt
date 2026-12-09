package com.kaiharimoto.mastertool

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.ColorSpace
import android.graphics.HardwareRenderer
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.RenderNode
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.hardware.HardwareBuffer
import android.media.ImageReader
import android.util.Log
import androidx.annotation.RequiresApi
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialShaderInputs
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.neue.theme.MaterialSksl
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Material's shader on Android (`docs/neue-ui/MATERIAL.md` §9): `material.sksl` through `RuntimeShader`, drawn by the
 * hardware renderer as the app's ground is, against the port's own tile, at steps with the pointer arriving, crossing and
 * leaving. The field and the hashes reach it as buffers (unconverted), the colour table as an sRGB colour, as in the app.
 * The bar is the desk's (`MaterialShaderParityTest`): at least 99.95 % of pixels identical, none more than 12 of 255 apart.
 */
@RunWith(AndroidJUnit4::class)
@SdkSuppress(minSdkVersion = 33)
@RequiresApi(33)
class MaterialShaderAndroidTest {
    @Test
    fun theShaderDrawsThePortsTileThroughRuntimeShader() {
        val (w, h, k) = Triple(320, 200, 1.0)
        val tile = MaterialTile(w / k, h / k, k, w, h, MaterialSettings.KAI)
        val effect = RuntimeShader(MaterialSksl.SOURCE)
        val report = StringBuilder()
        var same = 0L
        var all = 0L
        var far = 0
        fun check(step: Int) {
            val (s, a, f) = compare(effect, tile, MaterialShaderInputs.of(tile))
            report.append("step $step: ${"%.4f".format(s * 100.0 / a)} %, at most $f\n")
            assertTrue("step $step: ${s * 100.0 / a} % identical, under 99.95 %", s * 10_000 >= a * 9_995)
            assertTrue("step $step: a pixel $f of 255 apart, over 12", f <= 12)
            same += s; all += a; far = maxOf(far, f)
        }
        tile.step(0.0, 0.0)
        check(0)
        // The pointer arrives at the left, crosses to the right, and leaves: light, wake and parallax all in play.
        for (i in 1..24) {
            val now = i * 1000.0 / 15
            if (i <= 18) {
                val x = 20.0 + i * 15.0
                val y = 60.0 + i * 4.0
                tile.pointer(x, y, true, x / w * 2 - 1, y / h * 2 - 1, now)
            } else if (i == 19) {
                tile.leave()
            }
            tile.ease(1.0 / 15, now)
            tile.step(1.0 / 15, now)
            if (i % 6 == 0) check(i)
        }
        Log.i("MaterialShader", "MATERIAL SHADER ANDROID: ${"%.4f".format(same * 100.0 / all)} % identical, at most $far\n$report")
    }

    /** The shader drawn at the tile's own size by the hardware renderer against [tile]: identical, all, farthest. */
    private fun compare(effect: RuntimeShader, tile: MaterialTile, inputs: MaterialShaderInputs): Triple<Long, Long, Int> {
        for ((name, v) in inputs.uniforms) {
            val f = FloatArray(v.size) { v[it].toFloat() }
            when {
                name == "uPP" -> effect.setFloatUniform(name, 1f)
                name == "uTrail" -> effect.setFloatUniform(name, f)
                f.size == 1 -> effect.setFloatUniform(name, f[0])
                f.size == 2 -> effect.setFloatUniform(name, f[0], f[1])
                f.size == 3 -> effect.setFloatUniform(name, f[0], f[1], f[2])
                else -> effect.setFloatUniform(name, f[0], f[1], f[2], f[3])
            }
        }
        fun bitmap(img: MaterialShaderInputs.Image): Bitmap {
            val px = IntArray(img.w * img.h) { i ->
                val r = img.bytes[4 * i].toInt() and 255
                val g = img.bytes[4 * i + 1].toInt() and 255
                val b = img.bytes[4 * i + 2].toInt() and 255
                (255 shl 24) or (r shl 16) or (g shl 8) or b
            }
            return Bitmap.createBitmap(px, img.w, img.h, Bitmap.Config.ARGB_8888)
        }
        fun input(img: MaterialShaderInputs.Image) = BitmapShader(bitmap(img), Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply {
            filterMode = BitmapShader.FILTER_MODE_NEAREST
        }
        effect.setInputBuffer("field", input(inputs.field))
        effect.setInputShader("lut", input(inputs.lut))
        effect.setInputBuffer("hash", input(inputs.hash))

        val w = tile.cols
        val h = tile.rows
        val reader = ImageReader.newInstance(w, h, PixelFormat.RGBA_8888, 1, HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE or HardwareBuffer.USAGE_GPU_COLOR_OUTPUT)
        val node = RenderNode("material").apply { setPosition(0, 0, w, h) }
        val canvas = node.beginRecording()
        canvas.drawRect(0f, 0f, w.toFloat(), h.toFloat(), Paint().apply { shader = effect })
        node.endRecording()
        val renderer = HardwareRenderer().apply {
            setSurface(reader.surface)
            setContentRoot(node)
        }
        val shown: Bitmap
        try {
            renderer.createRenderRequest().setWaitForPresent(true).syncAndDraw()
            val image = reader.acquireNextImage()
            val buffer = image.hardwareBuffer ?: error("no hardware buffer")
            shown = Bitmap.wrapHardwareBuffer(buffer, ColorSpace.get(ColorSpace.Named.SRGB))!!.copy(Bitmap.Config.ARGB_8888, false)
            buffer.close()
            image.close()
        } finally {
            renderer.destroy()
            reader.close()
        }
        val px = IntArray(w * h)
        shown.getPixels(px, 0, w, 0, 0, w, h)
        var same = 0L
        var far = 0
        for (i in 0 until w * h) {
            val v = tile.tile[i]
            val c = px[i]
            val d = maxOf(
                kotlin.math.abs(((c ushr 16) and 255) - (v and 255)),
                kotlin.math.abs(((c ushr 8) and 255) - ((v ushr 8) and 255)),
                kotlin.math.abs((c and 255) - ((v ushr 16) and 255)),
            )
            if (d == 0) same++ else far = maxOf(far, d)
        }
        return Triple(same, (w * h).toLong(), far)
    }
}
