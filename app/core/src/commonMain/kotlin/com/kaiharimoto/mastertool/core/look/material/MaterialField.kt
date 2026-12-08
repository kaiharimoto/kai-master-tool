package com.kaiharimoto.mastertool.core.look.material

import com.kaiharimoto.mastertool.core.look.material.MaterialTables.clamp
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.n3
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/**
 * The field (`material.js`'s `makeField`, `stepField`, `sample`): a slow octave on a 48 dp grid, a fine one on a 16 dp grid
 * (half its rows a step, by [phase]), their wash, and the band. [phase] and the fine octave's rows are state (MATERIAL.md §4.2).
 */
class MaterialField(val w: Double, val h: Double) {
    val g = 16
    val gc = 48
    val fc = ceil(w / g).toInt() + 3
    val fr = ceil(h / g).toInt() + 3
    val cc = ceil(w / gc).toInt() + 3
    val cr = ceil(h / gc).toInt() + 3
    val nc = FloatArray(cc * cr)
    val nf = FloatArray(fc * fr)
    val n = FloatArray(fc * fr)
    var sx = 0.0
    var sy = 1.0
    var s = 0.0
    var bw = 1.0
    var bs = 1.0
    var t = 0.0
    var phase = 0
    var warm = false

    /** One step at field time [time]: every row of the fine octave when [full], else the rows of the step's parity. */
    /** Everything [o] holds, into this field of the same size (rung four's two tiles, MATERIAL.md §4.4). */
    fun copyFrom(o: MaterialField) {
        require(o.fc == fc && o.fr == fr && o.cc == cc && o.cr == cr) { "fields of different sizes" }
        o.nc.copyInto(nc)
        o.nf.copyInto(nf)
        o.n.copyInto(n)
        sx = o.sx; sy = o.sy; s = o.s; bw = o.bw; bs = o.bs; t = o.t; phase = o.phase; warm = o.warm
    }

    fun step(band: MaterialSettings.Band, time: Double, full: Boolean) {
        phase += 1
        val half = phase and 1
        t = time
        var k = 0
        for (j in 0 until cr) for (i in 0 until cc) {
            nc[k] = n3(((i - 1) * gc) / 300.0, ((j - 1) * gc) / 300.0 - time * 0.010, time * 0.022).toFloat()
            k++
        }
        k = 0
        for (j in 0 until fr) for (i in 0 until fc) {
            val x = ((i - 1) * g).toDouble()
            val y = ((j - 1) * g).toDouble()
            if (full || (j and 1) == half) nf[k] = n3(x / 80 + time * 0.025, y / 80, time * 0.06 + 2).toFloat()
            val cx = x / gc + 1
            val cy = y / gc + 1
            val ci = min(cc - 2, max(0, floor(cx).toInt()))
            val cj = min(cr - 2, max(0, floor(cy).toInt()))
            val tx = cx - ci
            val ty = cy - cj
            val q = cj * cc + ci
            val ncv = (nc[q] * (1 - tx) + nc[q + 1] * tx) * (1 - ty) + (nc[q + cc] * (1 - tx) + nc[q + cc + 1] * tx) * ty
            n[k] = (0.62 * ncv + 0.38 * nf[k]).toFloat()
            k++
        }
        val a = band.angle * MaterialTables.DEG
        sx = FdMath.sin(a)
        sy = FdMath.cos(a)
        val p1 = w * sx
        val p2 = h * sy
        val p3 = w * sx + h * sy
        val p0 = minOf(minOf(0.0, p1), minOf(p2, p3))
        val span = maxOf(maxOf(0.0, p1), maxOf(p2, p3)) - p0
        bw = max(40.0, band.width * span * 0.5)
        s = p0 - 1.6 * bw + (((time / band.every) % 1 + 1) % 1) * (span + 3.2 * bw)
        bs = band.strength
    }

    /** The field at a point (`sample`): the wash, its fine octave, its slow one, the band. */
    fun sample(x: Double, y: Double, out: Sample) {
        val fx = x / g + 1
        val fy = y / g + 1
        val i = min(fc - 2, max(0, fx.toInt()))
        val j = min(fr - 2, max(0, fy.toInt()))
        val tx = clamp(fx - i, 0.0, 1.0)
        val ty = clamp(fy - j, 0.0, 1.0)
        val k = j * fc + i
        val w00 = (1 - tx) * (1 - ty)
        val w10 = tx * (1 - ty)
        val w01 = (1 - tx) * ty
        val w11 = tx * ty
        val sn = n[k] * w00 + n[k + 1] * w10 + n[k + fc] * w01 + n[k + fc + 1] * w11
        val snf = nf[k] * w00 + nf[k + 1] * w10 + nf[k + fc] * w01 + nf[k + fc + 1] * w11
        out.sn = sn
        out.snf = snf
        out.snc = (sn - 0.38 * snf) / 0.62
        val d = (x * sx + y * sy - s) / bw
        out.sb = bs * FdMath.exp(-d * d)
    }

    /** What [sample] read at one point: the wash, its fine octave, its slow one, the band. */
    class Sample {
        var sn = 0.0
        var snf = 0.0
        var snc = 0.0
        var sb = 0.0
    }
}
