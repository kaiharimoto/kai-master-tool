package com.kaiharimoto.mastertool.core.look.material

import com.kaiharimoto.mastertool.core.look.material.MaterialTables.DEC
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.HEAD0
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_HI
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_L
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_LO
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.LUT_M
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.PART_DEPTH
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.SPEED0
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.WANDER_P
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.clamp
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.enc
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.hypot
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.ih
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.jsRound
import com.kaiharimoto.mastertool.core.look.material.MaterialTables.pack
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log2
import kotlin.math.max
import kotlin.math.min

/**
 * Material's ground on the CPU (MATERIAL.md §3, §4.4): `material.js`'s `Ground`, ported for exactness and held to its goldens
 * by `MaterialGoldenTest`. [w] × [h] is the window in dp and [k] device pixels a dp; [cw] × [ch] the canvas in device pixels.
 * [holds] are the rects (dp) a menu stands on; [recede] says a dialog is open. One [step] writes [tile]: [cols] × [rows]
 * pixels of [pp] device pixels each, little-endian RGBA. Not thread-safe: one tile is stepped by one worker at a time.
 */
class MaterialTile(
    val w: Double,
    val h: Double,
    val k: Double = 1.0,
    val cw: Int = jsRound(w * k).toInt(),
    val ch: Int = jsRound(h * k).toInt(),
    val settings: MaterialSettings = MaterialSettings.KAI,
    holds: List<Hold> = emptyList(),
    recede: Boolean = false,
) {
    /** A held rect, in dp. */
    data class Hold(val x: Double, val y: Double, val w: Double, val h: Double)

    val pp: Int = max(1, jsRound(settings.pixel * k).toInt())
    val cols: Int = ceil(cw.toDouble() / pp).toInt()
    val rows: Int = ceil(ch.toDouble() / pp).toInt()
    val tile = IntArray(cols * rows)
    val sh: Int = max(1, min(4, jsRound(log2(16 * k / pp)).toInt()))
    val nc: Int = (cols shr sh) + 2
    val nr: Int = (rows shr sh) + 2
    private val nodeCount = nc * nr
    private val cF = IntArray(nodeCount * 2)
    private val fO = FloatArray(nodeCount * 2)
    private val dO = FloatArray(nodeCount * 2)
    private val mI = IntArray(nodeCount)
    private val cS = IntArray(nodeCount * 2 * 3)
    private val dS = FloatArray(nodeCount)
    private val thrN = FloatArray(nodeCount)
    private val leanN = FloatArray(nodeCount)
    private val lv = ByteArray(cols * rows)
    private val thr = FloatArray(nc)
    private val lean = FloatArray(nc)
    val c4: Int = ceil(w / 4).toInt()
    val r4: Int = ceil(h / 4).toInt()
    private val chold = FloatArray(c4 * r4)
    /** The rects a menu stands on, in dp (at most two are read by the shader). Changed by [setHolds]. */
    var holds: List<Hold> = holds
        private set

    /** The field, swapped for a scratch one while [band] measures. */
    var field = MaterialField(w, h)
        private set

    /** The ground's own clock (MATERIAL.md §5): it stops while the ground rests. */
    val clock = Clock()

    /** The pointer's state (MATERIAL.md §3): eased, aged, and kept through a rest. */
    val pointer = Pointer()

    class Clock {
        var t = 0.0
        var field = 0.0
        val off = DoubleArray(6)
        fun copyFrom(o: Clock) { t = o.t; field = o.field; o.off.copyInto(off) }
    }

    /** A point of the wake's trail: where, and when in ms of awake time. */
    data class TrailPoint(val x: Double, val y: Double, val t: Double)

    class Pointer {
        var x = -1e4
        var y = -1e4
        var nx = 0.0
        var ny = 0.0
        var snx = 0.0
        var sny = 0.0
        var env = 0.0
        var inside = false
        var lastMove = -1e9
        var trail: MutableList<TrailPoint> = ArrayList()
        fun copyFrom(o: Pointer) {
            x = o.x; y = o.y; nx = o.nx; ny = o.ny; snx = o.snx; sny = o.sny; env = o.env; inside = o.inside; lastMove = o.lastMove
            trail = ArrayList(o.trail)
        }
    }

    /** A step's parameters (`params`): the envelope, the pointer, ground time, the layers' offsets, the weighted trail. */
    class Params(var env: Double, var x: Double, var y: Double, var t: Double, val off: DoubleArray, var trail: List<Weighted>)

    data class Weighted(val x: Double, val y: Double, val w: Double)

    // Scratch for one colour's conversion (`material.js`'s TMP and LY), declared before anything that converts.
    private val sample = MaterialField.Sample()
    private val tmp = FloatArray(3)
    private var ly = 0.0

    // Colours and amounts, set by [setRecede].
    var recede = 0.0
        private set
    var rate = 1.0
        private set
    /** True when the ground takes light ink (`material.js`'s `ink === "light"`). */
    val lightInk: Boolean = inkFor(settings.ground)
    private var aA = 0.0
    private var bA = 0.0
    private var aB = 0.0
    private var bB = 0.0
    private var groundL = 0.0
    private var dotA = 0.0
    private var cm = 0.0
    /** The dots' strength, `A` (§3): what the shader's `uLook.x` is. */
    val dotStrength: Double get() = dotA
    var farF = 0.0
        private set
    var q = 0.0
        private set
    var range = 0.0
        private set
    var spark = 0.0
        private set
    val lut = IntArray(LUT_M * LUT_L)
    val luty = FloatArray(LUT_M * LUT_L)

    // What a step leaves behind: the band this step can draw, the speck's top chance, the layers' offsets in tile pixels.
    var uLo = 0.0
        private set
    var uHi = 0.0
        private set
    var dMax = 0.0
        private set
    var fx = 0.0
        private set
    var fy = 0.0
        private set
    var mx = 0.0
        private set
    var my = 0.0
        private set
    var nxOff = 0.0
        private set
    var nyOff = 0.0
        private set
    var lastParams: Params? = null
        private set

    init {
        placeHolds()
        setRecede(recede)
    }

    /** The hold grid (4 dp cells): 1 inside a held rect, fading to 0 over 28 dp outside it, the most over the rects held. */
    private fun placeHolds() {
        chold.fill(0f)
        for (r in holds) {
            var qi = 0
            for (j in 0 until r4) for (i in 0 until c4) {
                val x = (i + 0.5) * 4
                val y = (j + 0.5) * 4
                val dx = maxOf(maxOf(r.x - x, 0.0), x - r.x - r.w)
                val dy = maxOf(maxOf(r.y - y, 0.0), y - r.y - r.h)
                chold[qi] = maxOf(chold[qi].toDouble(), clamp(1 - hypot(dx, dy) / 28, 0.0, 1.0)).toFloat()
                qi++
            }
        }
    }

    /**
     * The rects menus stand on now (MATERIAL.md §10), live: a menu opened or moved. The grid is placed again only when they
     * change; the next step draws them. The same arithmetic as a tile built with them, so a held tile's pixels are the page's.
     */
    fun setHolds(next: List<Hold>) {
        if (next == holds) return
        holds = next
        placeHolds()
    }

    private fun okLin(l0: Double, a: Double, b: Double) {
        val l_ = l0 + 0.3963377774 * a + 0.2158037573 * b
        val m_ = l0 - 0.1055613458 * a - 0.0638541728 * b
        val s_ = l0 - 0.0894841775 * a - 1.2914855480 * b
        val l = l_ * l_ * l_
        val m = m_ * m_ * m_
        val s = s_ * s_ * s_
        tmp[0] = (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s).toFloat()
        tmp[1] = (-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s).toFloat()
        tmp[2] = (-0.0041960863 * l - 0.7034186147 * m + 1.7076956850 * s).toFloat()
    }

    private fun okPack(l0: Double, a: Double, b: Double): Int {
        okLin(l0, a, b)
        val r = enc(tmp[0].toDouble())
        val g = enc(tmp[1].toDouble())
        val bl = enc(tmp[2].toDouble())
        ly = 0.2126 * DEC[r] + 0.7152 * DEC[g] + 0.0722 * DEC[bl]
        return pack(r, g, bl)
    }

    private fun inkFor(ground: Double): Boolean {
        okLin(ground, 0.0, 0.0)
        val y = 0.2126 * DEC[enc(tmp[0].toDouble())] + 0.7152 * DEC[enc(tmp[1].toDouble())] + 0.0722 * DEC[enc(tmp[2].toDouble())]
        return y < 0.18
    }

    /** Colours and amounts; a dialog moves the ground 0.03 toward the ink's opposite and keeps 30 % of every layer. */
    fun setRecede(on: Boolean) {
        val st = settings
        val hA = st.inkA.hue * MaterialTables.DEG
        val hB = st.inkB.hue * MaterialTables.DEG
        aA = st.inkA.chroma * FdMath.cos(hA)
        bA = st.inkA.chroma * FdMath.sin(hA)
        aB = st.inkB.chroma * FdMath.cos(hB)
        bB = st.inkB.chroma * FdMath.sin(hB)
        recede = if (on) 0.7 else 0.0
        rate = if (on) 0.4 else 1.0
        groundL = st.ground + recede * (if (lightInk) -0.03 else 0.025)
        dotA = 0.025 + 0.10 * st.intensity
        cm = 0.45 + 0.6 * st.intensity
        farF = max(1.0, 1 + (2 * st.farScale - 1) * st.boldness)
        q = max(2.0, farF * 1.4142135623730951)
        range = (0.15 + 0.85 * st.boldness) * (0.025 + 0.10 * st.intensity) / 0.075
        spark = st.specks
        for (mi in 0 until LUT_M) {
            val m = mi / (LUT_M - 1).toDouble()
            val a = (aA + (aB - aA) * m) * cm
            val b = (bA + (bB - bA) * m) * cm
            for (li in 0 until LUT_L) {
                val qi = mi * LUT_L + li
                lut[qi] = okPack(groundL + LUT_LO + (LUT_HI - LUT_LO) * li / (LUT_L - 1), a, b)
                luty[qi] = ly.toFloat()
            }
        }
    }

    // ── the clock: dt is seconds of ground time (awake time × speed × the dialog's 0.4) ──

    private fun velocity(l: Int, t: Double, out: DoubleArray) {
        val a0 = HEAD0[l] + 2 * kotlin.math.PI * t / WANDER_P[l]
        val gust = 1 + MaterialTables.W_GUST * 0.9 * FdMath.cos(2 * kotlin.math.PI * t / 37 + l)
        out[0] = SPEED0[l] * FdMath.cos(a0) * MaterialTables.W_SPEED * gust
        out[1] = SPEED0[l] * FdMath.sin(a0) * MaterialTables.W_SPEED * gust
    }

    private val vel = DoubleArray(2)

    fun advance(dt: Double) {
        val c = clock
        c.t += dt
        c.field += dt * MaterialTables.W_WASH
        for (l in 0 until 3) {
            velocity(l, c.t, vel)
            c.off[2 * l] += vel[0] * dt
            c.off[2 * l + 1] += vel[1] * dt
        }
    }

    // ── the pointer: x, y in dp; nx, ny the pointer across the window, −1…1 (or the tilt); now in ms of awake time ──

    fun pointer(x: Double, y: Double, inside: Boolean, nx: Double, ny: Double, now: Double) {
        val p = pointer
        p.inside = inside
        p.nx = nx
        p.ny = ny
        if (!inside) return
        val last = p.trail.lastOrNull()
        val gap = max(8.0, settings.react.wake.r / 4)
        if (last == null || hypot(x - last.x, y - last.y) > gap) {
            p.trail.add(TrailPoint(x, y, now))
            if (p.trail.size > 40) p.trail.removeAt(0)
        }
        p.x = x
        p.y = y
        p.lastMove = now
    }

    fun leave() {
        pointer.inside = false
    }

    /**
     * Everything that moves, from [o], a tile of the same window at another pixel (rung four, MATERIAL.md §4.4): the clock,
     * the field and its parity, the pointer, the holds and the recede. None of it depends on the pixel, so the next step here
     * is the one [o] would have taken, drawn at this tile's pixel.
     */
    fun copyStateFrom(o: MaterialTile) {
        require(o.w == w && o.h == h && o.k == k) { "tiles of different windows" }
        clock.copyFrom(o.clock)
        pointer.copyFrom(o.pointer)
        field.copyFrom(o.field)
        setHolds(o.holds)
        if ((o.recede > 0) != (recede > 0)) setRecede(o.recede > 0)
    }

    /**
     * Part follows the phone's tilt (MATERIAL.md §12), −1…1 each way, in place of the pointer's place across the window:
     * the parallax's target, eased as the pointer's is. Light and Wake still follow the finger.
     */
    fun tilt(nx: Double, ny: Double) {
        pointer.nx = nx
        pointer.ny = ny
    }

    /** Each step: the envelope and the parallax ease, the trail ages. */
    fun ease(dt: Double, now: Double) {
        val p = pointer
        val c = settings.character
        val active = p.inside && now - p.lastMove < 3000
        val tau = 0.08 + 0.5 * c
        p.env += ((if (active) 1 else 0) - p.env) * (1 - FdMath.exp(-dt / (if (active) tau else tau * 3)))
        val tp = 0.12 + 0.5 * c
        p.snx += (p.nx - p.snx) * (1 - FdMath.exp(-dt / tp))
        p.sny += (p.ny - p.sny) * (1 - FdMath.exp(-dt / tp))
        p.trail = p.trail.filterTo(ArrayList()) { now - it.t < 1600 }
    }

    // ── a step: the field, the nodes, the rows, the specks; dt seconds of ground time, now ms of awake time ──

    fun step(dt: Double, now: Double): IntArray {
        if (dt != 0.0 && !dt.isNaN()) advance(dt)
        stepField()
        val p = params(now)
        lastParams = p
        nodes(p)
        rowsOf(0, rows)
        specks()
        return tile
    }

    /** The field for this step (the shader path calls this and [params] each step, never [nodes], rows or specks). */
    fun stepField() {
        field.step(settings.band, clock.field, !field.warm)
        field.warm = true
    }

    fun params(now: Double): Params {
        val p = pointer
        val part = settings.react.part
        val off = clock.off.copyOf()
        if (part.on) for (l in 0 until 3) {
            off[2 * l] += p.snx * PART_DEPTH[l] * part.s * 1.6
            off[2 * l + 1] += p.sny * PART_DEPTH[l] * part.s * 1.6
        }
        return Params(p.env, p.x, p.y, clock.t, off, p.trail.map { Weighted(it.x, it.y, max(0.0, 1 - (now - it.t) / 1600)) })
    }

    private fun at(mi: Int, dl: Double, sc: Double, top: Int): Int {
        var li = ((dl - LUT_LO) * sc + 0.5).toInt()
        li = if (li < 0) 0 else if (li > top) top else li
        return mi + li
    }

    private fun fall(d2: Double, r: Double): Double {
        if (r <= 0 || d2 >= r * r) return 0.0
        val u = 1 - d2 / (r * r)
        return u * u
    }

    /** Every colour and amount a pixel can take near each node (nodes 2^sh tile pixels apart, about 16 dp). */
    fun nodes(p: Params) {
        val s = k / pp
        val hn = 1 shl (sh - 1)
        val react = settings.react
        val sc = (LUT_L - 1) / (LUT_HI - LUT_LO)
        val top = LUT_L - 1
        val k2 = q * q / kotlin.math.PI
        val env = p.env
        val px = p.x
        val py = p.y
        val live = env > 0.01
        val reach = if (live) (if (react.light.on) react.light.r else 0.0) else 0.0
        val reach2 = reach * reach
        val tr = if (react.wake.on) p.trail else emptyList()
        val wr = react.wake.r
        var tx0 = 1e9
        var ty0 = 1e9
        var tx1 = -1e9
        var ty1 = -1e9
        for (pt in tr) {
            if (pt.x < tx0) tx0 = pt.x
            if (pt.x > tx1) tx1 = pt.x
            if (pt.y < ty0) ty0 = pt.y
            if (pt.y > ty1) ty1 = pt.y
        }
        tx0 -= wr; ty0 -= wr; tx1 += wr; ty1 += wr
        var yLo = 1.0
        var yHi = 0.0
        var dm = 0.0
        val f = field
        val smp = sample
        var qi = 0
        for (j in 0 until nr) for (i in 0 until nc) {
            val x = min(w, ((i shl sh) + hn) / s)
            val y = min(h, ((j shl sh) + hn) / s)
            f.sample(x, y, smp)
            val sn = smp.sn
            val snf = smp.snf
            val snc = smp.snc
            val sb = smp.sb
            val ci4 = clamp((x / 4).toInt(), 0, c4 - 1)
            val ri4 = clamp((y / 4).toInt(), 0, r4 - 1)
            val g = 1 - max(chold[ri4 * c4 + ci4].toDouble(), recede)
            val dx = x - px
            val dy = y - py
            val d2 = dx * dx + dy * dy
            val near = live && d2 < reach2
            var dark = 0.42 - 0.7 * snc + (MaterialTables.W_GROW * sb + MaterialTables.W_BREATH * FdMath.sin(2 * kotlin.math.PI * p.t / 11 + 4 * snc))
            if (near && react.light.on) dark -= react.light.s * 0.3 * fall(d2, react.light.r) * env
            if (tr.isNotEmpty() && x > tx0 && x < tx1 && y > ty0 && y < ty1) {
                var wt = 0.0
                for (pt in tr) {
                    val ex = x - pt.x
                    val ey = y - pt.y
                    wt += fall(ex * ex + ey * ey, wr) * pt.w
                }
                dark -= react.wake.s * 0.45 * min(1.0, wt)
            }
            thrN[qi] = (clamp(dark, 0.03, 0.8) * k2).toFloat()
            leanN[qi] = (0.0 + MaterialTables.W_SHEAR * sb * q * 0.3).toFloat()
            val mix = clamp(0.5 + 0.9 * sn + 0.45 * sb, 0.0, 1.0)
            val mi = ((clamp(mix, 0.0, 1.0) * (LUT_M - 1)) + 0.5).toInt()
            mI[qi] = min(mi, LUT_M - 1) * LUT_L
            val dot = (dotA * (0.7 * sn + 0.75 * sb * MaterialTables.W_BRIGHT) + 0.024) * g
            val spk = spark * g
            var sd = (0.01 + 0.06 * sb + 0.025 * max(0.0, snf - 0.1)) * (0.5 + 0.9 * settings.intensity) * 0.8 * g
            if (near && react.light.on) sd *= 1 + 4 * react.light.s * fall(d2, react.light.r) * env
            dS[qi] = sd.toFloat()
            if (sd > dm) dm = sd
            for (kk in 0 until 2) {
                val fo = (if (kk != 0) 0.0 else -0.055) * range * g
                val b = qi * 2 + kk
                fO[b] = fo.toFloat()
                dO[b] = (0.41 * fo + 0.59 * dot).toFloat()
                var a = at(mI[qi], fo, sc, top)
                cF[b] = lut[a]
                if (luty[a] < yLo) yLo = luty[a].toDouble()
                if (luty[a] > yHi) yHi = luty[a].toDouble()
                a = at(mI[qi], dO[b].toDouble(), sc, top)
                if (luty[a] > yHi) yHi = luty[a].toDouble()
                for (lvl in 0 until 3) {
                    a = at(mI[qi], (1 - SPK[lvl]) * fo + SPK[lvl] * spk, sc, top)
                    cS[b * 3 + lvl] = lut[a]
                    if (luty[a] > yHi) yHi = luty[a].toDouble()
                }
            }
            qi++
        }
        uLo = yLo
        uHi = yHi
        dMax = dm
        offsets(p)
    }

    /**
     * The layers' offsets for the step, in tile pixels (the end of `material.js`'s `nodes`): the far and the middle layer in
     * sixteenths of a pixel at character 1, the near in whole pixels. The shader path takes them without the nodes.
     */
    fun offsets(p: Params) {
        val s = k / pp
        val qz = FdMath.pow(2.0, -4 * settings.character)
        fun qn(v: Double) = jsRound(v / qz) * qz
        fx = qn(p.off[0] * s) + BIAS
        fy = qn(p.off[1] * s) + BIAS
        mx = qn(p.off[2] * s)
        my = qn(p.off[3] * s)
        nxOff = jsRound(p.off[4] * s) + BIAS
        nyOff = jsRound(p.off[5] * s) + BIAS
    }

    /**
     * A step of the shader path (MATERIAL.md §4.3): the clock, the field, the step's parameters and the layers' offsets, and
     * nothing per pixel; [shaderInputs] then hands the shader what it reads.
     */
    fun stepForShader(dt: Double, now: Double) {
        if (dt != 0.0 && !dt.isNaN()) advance(dt)
        stepField()
        val p = params(now)
        lastParams = p
        offsets(p)
    }

    /** The far layer (clusters on a 45° screen of pitch Q) and Drift's dots (one pixel in each 2 × 2, shared by area). */
    fun rowsOf(r0: Int, r1: Int) {
        val d = tile
        val hn = 1 shl (sh - 1)
        val qq = q
        val hh = qq / 2 - 0.5
        val sc = (LUT_L - 1) / (LUT_HI - LUT_LO)
        val top = LUT_L - 1
        val mxi = floor(mx)
        val myi = floor(my)
        val fxm = mx - mxi
        val fym = my - myi
        for (v in r0 until r1) {
            val j = (v + hn) shr sh
            val r0n = j * nc
            val yy = v + fy
            val w0 = v * cols
            for (i in 0 until nc) {
                thr[i] = thrN[r0n + i]
                lean[i] = leanN[r0n + i]
            }
            var a = ((fx - yy) % qq + qq) % qq
            var c = ((fx + yy) % qq + qq) % qq
            val py = (v - myi).toInt() and 1
            val wy = if (py == 0) 1 - fym else fym
            for (u in 0 until cols) {
                val n = (u + hn) shr sh
                val la = a + lean[n]
                val da = (if (la >= qq) la - qq else if (la < 0) la + qq else la) - hh
                val dc = c - hh
                val kk = if (da * da + dc * dc < thr[n]) 0 else 1
                val qn = r0n + n
                val b = qn * 2 + kk
                lv[w0 + u] = kk.toByte()
                val pxp = (u - mxi).toInt() and 1
                val wgt = (if (pxp == 0) 1 - fxm else fxm) * wy
                if (wgt <= 0.02) {
                    d[w0 + u] = cF[b]
                } else {
                    // Read back as doubles before they meet, as `material.js` reads its Float32Arrays.
                    val fob = fO[b].toDouble()
                    val dl = fob + (dO[b].toDouble() - fob) * wgt
                    var li = ((dl - LUT_LO) * sc + 0.5).toInt()
                    li = if (li < 0) 0 else if (li > top) top else li
                    d[w0 + u] = lut[mI[qn] + li]
                }
                a += 1
                if (a >= qq) a -= qq
                c += 1
                if (c >= qq) c -= qq
            }
        }
    }

    /** Drift's specks, in front: at most one in each 2 × 2 cell, at one of three strengths by how far its chance is passed. */
    fun specks() {
        val d = tile
        val hn = 1 shl (sh - 1)
        val nxi = nxOff.toInt()
        val nyi = nyOff.toInt()
        val bx0 = nxi shr 1
        val by0 = nyi shr 1
        val ox = nxi and 1
        val oy = nyi and 1
        val nbx = (cols shr 1) + 2
        val nby = (rows shr 1) + 2
        val dm = dMax
        for (j in 0 until nby) {
            val vc = clamp(j * 2 - oy, 0, rows - 1)
            val qr = ((vc + hn) shr sh) * nc
            for (i in 0 until nbx) {
                val hh = ih(bx0 + i, by0 + j, 3)
                if (hh >= dm || hh >= dS[qr + ((clamp(i * 2 - ox, 0, cols - 1) + hn) shr sh)] * 1.25) continue
                val u = i * 2 + (if (ih(bx0 + i, by0 + j, 4) < 0.5) 0 else 1) - ox
                val v = j * 2 + (if (ih(bx0 + i, by0 + j, 5) < 0.5) 0 else 1) - oy
                if (u < 0 || v < 0 || u >= cols || v >= rows) continue
                val qn = ((v + hn) shr sh) * nc + ((u + hn) shr sh)
                if (hh < dS[qn]) {
                    val f = (dS[qn] - hh) / 0.008
                    d[v * cols + u] = cS[(qn * 2 + lv[v * cols + u]) * 3 + (if (f < 0.4) 0 else if (f < 0.75) 1 else 2)]
                }
            }
        }
    }

    /**
     * The contrast proof's band (`material.js`'s `band`): the luminance the ground can draw anywhere at field moments
     * [times] after now, the pointer at [at] (else the middle) with every reaction at full strength. The clock, the pointer
     * and the field are left as they were.
     */
    fun band(times: DoubleArray, atX: Double? = null, atY: Double? = null): Pair<Double, Double> {
        val keepClock = Clock().also { it.copyFrom(clock) }
        val keepPointer = Pointer().also { it.copyFrom(pointer) }
        val p = params(0.0)
        p.env = 1.0
        p.x = atX ?: (w / 2)
        p.y = atY ?: (h / 2)
        p.trail = List(40) { i -> Weighted(p.x - 200 + i * 10, p.y, 1.0) }
        var lo = 1.0
        var hi = 0.0
        val f2 = MaterialField(w, h)
        val kept = field
        field = f2
        for (dt in times) {
            f2.step(settings.band, clock.field + dt, true)
            p.t = clock.t + dt
            nodes(p)
            lo = min(lo, uLo)
            hi = max(hi, uHi)
        }
        field = kept
        clock.copyFrom(keepClock)
        pointer.copyFrom(keepPointer)
        return lo to hi
    }

    companion object {
        private const val BIAS = 840.0 * 10000
        private val SPK = doubleArrayOf(0.35, 0.6, 0.9)

        /**
         * The ground with no layer (§10's `hold` at full strength): the colour table at lightness offset 0, in the middle of
         * the two inks' mix — the flat fill the kit's `paper` is on Material. Little-endian RGBA, alpha 255.
         */
        fun flat(settings: MaterialSettings = MaterialSettings.KAI, recede: Boolean = false): Int {
            val t = MaterialTile(4.0, 4.0, 1.0, settings = settings, recede = recede)
            val sc = (LUT_L - 1) / (LUT_HI - LUT_LO)
            val li = ((0 - LUT_LO) * sc + 0.5).toInt()
            val mi = ((0.5 * (LUT_M - 1)) + 0.5).toInt()
            return t.lut[mi * LUT_L + li]
        }

        /** The band of luminance kai's Material keeps to (MATERIAL.md §7, proved by `MaterialProofTest`). */
        const val BAND_LOW = 0.01735
        const val BAND_HIGH = 0.06691
    }
}
