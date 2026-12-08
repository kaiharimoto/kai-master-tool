package com.kaiharimoto.mastertool.core.look.material

import kotlin.math.floor
import kotlin.math.sqrt

/**
 * `material.js`'s module-level tables and helpers, ported for exactness (MATERIAL.md §9): the expressions in its order,
 * 32-bit floats where it stores into a `Float32Array`, fdlibm through [FdMath], JavaScript's `Math.round` ([jsRound], ties
 * toward +∞), `toInt()` for `| 0`, `Int` arithmetic for `Math.imul`, `>>`, `>>>` and `&`, and `%` on doubles as `rem`.
 */
internal object MaterialTables {
    const val LUT_M = 48
    const val LUT_L = 160
    const val LUT_LO = -0.14
    const val LUT_HI = 0.18
    const val STEPS = 15
    val DEG = kotlin.math.PI / 180

    /** The Weather ambient's row. */
    const val W_SPEED = 1.4
    const val W_WASH = 1.6
    const val W_GROW = 0.25
    const val W_BRIGHT = 1.2
    const val W_SHEAR = 0.5
    const val W_BREATH = 0.06
    const val W_GUST = 0.6

    /** Each layer's speed and heading at rest (far, middle, near), the literals `material.js` gives. */
    val SPEED0 = doubleArrayOf(0.7433034373659252, 0.4657252408878007, 0.3807886552931954)
    val HEAD0 = doubleArrayOf(0.3430239404207034, 2.8809902618424523, -1.1659045405098132)
    val WANDER_P = doubleArrayOf(420.0, 660.0, 780.0)
    val PART_DEPTH = doubleArrayOf(3.0, 8.0, 16.0)

    /** Linear to sRGB bytes, 4096 steps (a `Uint8ClampedArray`). */
    val ENC = IntArray(4096) { i ->
        val c = i / 4095.0
        jsRound(255 * (if (c <= 0.0031308) 12.92 * c else 1.055 * FdMath.pow(c, 1 / 2.4) - 0.055)).toInt().coerceIn(0, 255)
    }

    /** sRGB bytes to linear (a `Float32Array`). */
    val DEC = FloatArray(256) { i ->
        val c = i / 255.0
        (if (c <= 0.04045) c / 12.92 else FdMath.pow((c + 0.055) / 1.055, 2.4)).toFloat()
    }

    val PERM = IntArray(512)
    val GX = FloatArray(256)
    val GY = FloatArray(256)

    init {
        var s = 1337L
        fun rnd(): Double {
            s = (s * 1664525L + 1013904223L) and 0xFFFFFFFFL
            return s / 4294967296.0
        }
        val p = IntArray(256) { it }
        for (i in 255 downTo 1) {
            val j = (rnd() * (i + 1)).toInt()
            val t = p[i]; p[i] = p[j]; p[j] = t
        }
        for (i in 0 until 512) PERM[i] = p[i and 255]
        for (i in 0 until 256) {
            val a = rnd() * kotlin.math.PI * 2
            GX[i] = FdMath.cos(a).toFloat()
            GY[i] = FdMath.sin(a).toFloat()
        }
    }

    fun enc(v: Double): Int = ENC[if (v <= 0) 0 else if (v >= 1) 4095 else (v * 4095).toInt()]

    /** JavaScript's `Math.round`: the nearest integer, ties toward +∞. */
    fun jsRound(x: Double): Double {
        val f = floor(x)
        return if (x - f >= 0.5) f + 1 else f
    }

    fun clamp(v: Double, a: Double, b: Double): Double = if (v < a) a else if (v > b) b else v
    fun clamp(v: Int, a: Int, b: Int): Int = if (v < a) a else if (v > b) b else v

    /** V8's `Math.hypot` of two: normalised to the larger, summed with Kahan's compensation. */
    fun hypot(x: Double, y: Double): Double {
        val ax = kotlin.math.abs(x)
        val ay = kotlin.math.abs(y)
        if (ax.isNaN() || ay.isNaN()) return Double.NaN
        var max = 0.0
        if (ax > max) max = ax
        if (ay > max) max = ay
        if (max == Double.POSITIVE_INFINITY) return Double.POSITIVE_INFINITY
        if (max == 0.0) return 0.0
        var sum = 0.0
        var compensation = 0.0
        for (v in doubleArrayOf(ax, ay)) {
            val n = v / max
            val summand = n * n - compensation
            val preliminary = sum + summand
            compensation = (preliminary - sum) - summand
            sum = preliminary
        }
        return sqrt(sum) * max
    }

    fun perlin(x: Double, y: Double): Double {
        val xi = floor(x)
        val yi = floor(y)
        val xf = x - xi
        val yf = y - yi
        val bx = xi.toInt() and 255
        val by = yi.toInt() and 255
        val u = xf * xf * xf * (xf * (xf * 6 - 15) + 10)
        val v = yf * yf * yf * (yf * (yf * 6 - 15) + 10)
        val a = PERM[bx + PERM[by]]
        val b = PERM[bx + 1 + PERM[by]]
        val c = PERM[bx + PERM[by + 1]]
        val d = PERM[bx + 1 + PERM[by + 1]]
        val n00 = GX[a] * xf + GY[a] * yf
        val n10 = GX[b] * (xf - 1) + GY[b] * yf
        val n01 = GX[c] * xf + GY[c] * (yf - 1)
        val n11 = GX[d] * (xf - 1) + GY[d] * (yf - 1)
        val x1 = n00 + u * (n10 - n00)
        val x2 = n01 + u * (n11 - n01)
        return 1.41 * (x1 + v * (x2 - x1))
    }

    fun n3(x: Double, y: Double, z: Double): Double {
        val zi = floor(z)
        val f = z - zi
        val s = f * f * (3 - 2 * f)
        val a = perlin(x + zi * 17.13, y + zi * 31.71)
        val b = perlin(x + (zi + 1) * 17.13, y + (zi + 1) * 31.71)
        return a + s * (b - a)
    }

    /** The specks' hash: an unsigned 32-bit value over 2³². */
    fun ih(x: Int, y: Int, s: Int): Double {
        var h = x * 374761393 + y * 668265263 + s * 2147483647
        h = (h xor (h ushr 13)) * 1274126177
        return ((h xor (h ushr 16)).toLong() and 0xFFFFFFFFL).toDouble() / 4294967296.0
    }

    /** A colour as `material.js` packs it: little-endian RGBA in a 32-bit word, alpha 255. */
    fun pack(r: Int, g: Int, b: Int): Int = (255 shl 24) or (b shl 16) or (g shl 8) or r

    /** FNV-1a 32 over an `IntArray`'s little-endian bytes, as eight hex digits (`material.js`'s `fnv`). */
    fun fnv(words: IntArray): String {
        var h = 0x811c9dc5.toInt()
        for (w in words) {
            for (k in 0 until 4) {
                h = h xor ((w ushr (8 * k)) and 255)
                h *= 16777619
            }
        }
        return (h.toLong() and 0xFFFFFFFFL).toString(16).padStart(8, '0')
    }

    fun fnv(bytes: ByteArray): String {
        var h = 0x811c9dc5.toInt()
        for (b in bytes) {
            h = h xor (b.toInt() and 255)
            h *= 16777619
        }
        return (h.toLong() and 0xFFFFFFFFL).toString(16).padStart(8, '0')
    }

    fun contrast(y1: Double, y2: Double): Double = (maxOf(y1, y2) + 0.05) / (minOf(y1, y2) + 0.05)

    /** Ink and quiet over a band of luminance (`material.js`'s `proof`). */
    fun proof(lo: Double, hi: Double, light: Boolean, quiet: Double): Pair<Double, Double> {
        val inkY = if (light) 1.0 else 0.0
        val inkB = if (light) 255.0 else 0.0
        var ci = 99.0
        var cq = 99.0
        for (gy in doubleArrayOf(lo, hi)) {
            val gb = ENC[if (gy <= 0) 0 else if (gy >= 1) 4095 else (gy * 4095).toInt()]
            ci = minOf(ci, contrast(inkY, gy))
            cq = minOf(cq, contrast(DEC[jsRound(quiet * inkB + (1 - quiet) * gb).toInt()].toDouble(), gy))
        }
        return ci to cq
    }
}
