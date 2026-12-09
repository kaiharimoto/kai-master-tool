package com.kaiharimoto.mastertool.core.look.material

import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_HI
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_L
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_LO
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_M
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.ih
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.jsRound
import kotlin.math.PI
import kotlin.math.floor
import kotlin.math.min

/**
 * What `material.sksl` is handed for the step just taken (MATERIAL.md §4.3; `material.js`'s `shaderInputs()`): its uniforms
 * by name, each as the floats it declares, and three small opaque images as RGBA bytes, read at texel centres with no
 * filtering — the field (the wash and the fine octave, 24-bit fixed point over [−2, 2)), kai's colour table, and a window of
 * the near layer's cells' hashes (bitwise arithmetic the shader languages do not have, §4.5). Held to `material.js` by
 * `MaterialShaderInputsTest`. The offsets are reduced here in doubles: a 32-bit float would lose the sixteenths of a pixel
 * against the large bias.
 */
class MaterialShaderInputs(val uniforms: Map<String, DoubleArray>, val field: Image, val lut: Image, val hash: Image) {
    /** An opaque image: [w] × [h] RGBA bytes, row after row. */
    class Image(val w: Int, val h: Int, val bytes: ByteArray)

    companion object {
        const val TRAIL = 40

        /** The colour table as the shader reads it: kai's [MaterialTile.lut], lightness across, mix down. */
        fun lut(tile: MaterialTile): Image {
            val b = ByteArray(LUT_L * LUT_M * 4)
            for (i in 0 until LUT_L * LUT_M) {
                val c = tile.lut[i]
                b[4 * i] = (c and 255).toByte()
                b[4 * i + 1] = ((c ushr 8) and 255).toByte()
                b[4 * i + 2] = ((c ushr 16) and 255).toByte()
                b[4 * i + 3] = 255.toByte()
            }
            return Image(LUT_L, LUT_M, b)
        }

        /** The field for the step just taken: two texels a fine-grid point, the wash then its fine octave. */
        fun field(tile: MaterialTile): Image {
            val f = tile.field
            val b = ByteArray(f.fc * 2 * f.fr * 4)
            fun fixed(o: Int, v: Double) {
                val n = jsRound((v + 2) * 4194304).toLong().toInt()
                b[o] = ((n ushr 16) and 255).toByte()
                b[o + 1] = ((n ushr 8) and 255).toByte()
                b[o + 2] = (n and 255).toByte()
                b[o + 3] = 255.toByte()
            }
            for (j in 0 until f.fr) for (i in 0 until f.fc) {
                val k = j * f.fc + i
                val o = (j * f.fc * 2 + 2 * i) * 4
                fixed(o, f.n[k].toDouble())
                fixed(o + 4, f.nf[k].toDouble())
            }
            return Image(f.fc * 2, f.fr, b)
        }

        /**
         * The near layer's cells' hashes from cell ([bx0], [by0]), [nbx] × [nby] of them: each `floor(h·2²²)·4` plus the speck's
         * place in its cell. Taken whole for the cells in view by [of]; the ground keeps a wider window and makes it again only
         * when the near layer drifts past its margin (§4.3).
         */
        fun hash(bx0: Int, by0: Int, nbx: Int, nby: Int): Image {
            val b = ByteArray(nbx * nby * 4)
            for (j in 0 until nby) for (i in 0 until nbx) {
                val n = floor(ih(bx0 + i, by0 + j, 3) * 4194304).toInt() * 4 +
                    (if (ih(bx0 + i, by0 + j, 4) < 0.5) 0 else 1) + 2 * (if (ih(bx0 + i, by0 + j, 5) < 0.5) 0 else 1)
                val o = (j * nbx + i) * 4
                b[o] = ((n ushr 16) and 255).toByte()
                b[o + 1] = ((n ushr 8) and 255).toByte()
                b[o + 2] = (n and 255).toByte()
                b[o + 3] = 255.toByte()
            }
            return Image(nbx, nby, b)
        }

        /** Everything for the step [tile] has just taken (by `step` or `stepForShader`), the hash window being the cells in view. */
        fun of(tile: MaterialTile): MaterialShaderInputs {
            val nbx = (tile.cols shr 1) + 2
            val nby = (tile.rows shr 1) + 2
            return MaterialShaderInputs(
                uniforms(tile, nbx, nby, 0.0, 0.0),
                field(tile),
                lut(tile),
                hash(tile.nxOff.toInt() shr 1, tile.nyOff.toInt() shr 1, nbx, nby),
            )
        }

        /**
         * The uniforms for the step [tile] has just taken, with a hash window of [nbx] × [nby] cells whose origin is ([ox], [oy])
         * cells from the cells in view (`uSpeck.zw`: 0, 0 for a window taken whole for them).
         */
        fun uniforms(tile: MaterialTile, nbx: Int, nby: Int, ox: Double, oy: Double): Map<String, DoubleArray> {
            val f = tile.field
            val p = tile.lastParams ?: error("no step taken")
            val st = tile.settings
            val react = st.react
            val q = tile.q
            val mxi = floor(tile.mx)
            val myi = floor(tile.my)
            fun par(n: Double) = ((n % 2) + 2) % 2
            val trail = DoubleArray(TRAIL * 3)
            for (i in 0 until TRAIL) {
                val t = p.trail.getOrNull(i) ?: continue
                trail[3 * i] = t.x
                trail[3 * i + 1] = t.y
                trail[3 * i + 2] = t.w
            }
            val holds = tile.holds
            fun hold(i: Int) = holds.getOrNull(i)?.let { doubleArrayOf(it.x, it.y, it.w, it.h) } ?: DoubleArray(4)
            fun d(vararg v: Double) = v
            val nx = tile.nxOff.toInt()
            val ny = tile.nyOff.toInt()
            return linkedMapOf(
                "uTile" to d(tile.cols.toDouble(), tile.rows.toDouble()),
                "uPP" to d(tile.pp.toDouble()),
                "uS" to d(tile.k / tile.pp),
                "uStep" to d((1 shl tile.sh).toDouble()),
                "uHalf" to d((1 shl (tile.sh - 1)).toDouble()),
                "uWH" to d(tile.w, tile.h),
                "uGrid" to d(f.fc.toDouble(), f.fr.toDouble()),
                "uC4" to d(tile.c4.toDouble(), tile.r4.toDouble()),
                "uBand" to d(f.sx, f.sy, f.s, f.bw),
                "uBs" to d(f.bs),
                "uAmb" to d(MaterialTables.W_GROW, MaterialTables.W_BREATH, MaterialTables.W_BRIGHT, MaterialTables.W_SHEAR),
                "uBreath" to d(((2 * PI * p.t / 11) % (2 * PI) + 2 * PI) % (2 * PI)),
                "uLook" to d(tile.dotStrength, tile.range, tile.spark, st.intensity),
                "uQ" to d(q),
                "uK2" to d(q * q / PI),
                "uSc" to d((LUT_L - 1) / (LUT_HI - LUT_LO)),
                "uRecede" to d(tile.recede),
                "uHolds" to d(holds.size.toDouble()),
                "uHold0" to hold(0),
                "uHold1" to hold(1),
                "uPtr" to d(p.x, p.y, p.env),
                "uLight" to (if (react.light.on) d(react.light.s, react.light.r) else d(0.0, 0.0)),
                "uWake" to (if (react.wake.on) d(react.wake.s, react.wake.r) else d(0.0, 0.0)),
                "uTrailN" to d(if (react.wake.on) min(TRAIL, p.trail.size).toDouble() else 0.0),
                "uTrail" to trail,
                "uScreen" to d(((tile.fx - tile.fy) % q + q) % q, ((tile.fx + tile.fy) % q + q) % q),
                "uDots" to d(tile.mx - mxi, tile.my - myi, par(-mxi), par(-myi)),
                "uSpeck" to d((nx and 1).toDouble(), (ny and 1).toDouble(), ox, oy),
                "uHashSize" to d(nbx.toDouble(), nby.toDouble()),
            )
        }
    }
}
