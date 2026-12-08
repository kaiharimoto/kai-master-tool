package com.kaiharimoto.neue.theme

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import com.kaiharimoto.mastertool.core.look.material.MaterialCadence
import com.kaiharimoto.mastertool.core.look.material.MaterialShaderInputs
import com.kaiharimoto.mastertool.ui.gpu.StageShader
import com.kaiharimoto.mastertool.ui.gpu.brush
import com.kaiharimoto.mastertool.ui.gpu.compileStageShader
import androidx.compose.ui.graphics.Brush
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlin.concurrent.Volatile
import kotlin.time.TimeSource

/**
 * Material (`docs/neue-ui/MATERIAL.md`): Neue UI's third look, a ground that is a coloured pixel matrix, subtle, layered and
 * alive, between Light and Dark — kai's choice of 2026-12-08. **The one file in chrome allowed Material's colour and motion**
 * (the law's "Material's two exceptions"): the look's tokens ([MaterialLook]) and the ground itself ([MaterialGround]).
 *
 * The ground is `core`'s [MaterialTile] (the port of `material.js`, held to its goldens), stepped off the frame thread at 15
 * steps a second of awake time ([MaterialCadence]), resting with [Ambient] (after a minute with no input, at once when the
 * window loses focus), each step written into one of two bitmaps ([GroundPixels]) and drawn with one `drawImage` in the
 * ground's own layer: the CPU path (§4.4). Where the platform has runtime shaders and draws on a GPU, the shader path (§4.3)
 * draws instead — the worker then steps the field and the pointer only, and the shader every pixel; the CPU path stays as its
 * fallback rung, with its own ladder. `MaterialGroundPathTest` holds both to the port.
 */
object MaterialLook {
    private fun color(v: Int) = Color(red = v and 255, green = (v ushr 8) and 255, blue = (v ushr 16) and 255)

    /** The ground with no layer, and the same under a dialog (§10): the kit's paper and its veil on Material. */
    val paper: Color by lazy { color(MaterialTile.flat()) }
    private val receded: Color by lazy { color(MaterialTile.flat(recede = true)) }

    private val standard by lazy { build(high = false) }
    private val high by lazy { build(high = true) }

    /** The words' colours over the ground (§1): white ink at 8.98 : 1 or more over its band, quiet white at 62 %. */
    fun colors(high: Boolean): NuColors = if (high) this.high else standard

    private fun build(high: Boolean): NuColors {
        val ink = Color.White
        return NuColors(
            ground = Ground(
                paper = paper,
                veil = receded.copy(alpha = if (high) 0.94f else 0.88f),
                bandLow = MaterialTile.BAND_LOW.toFloat(),
                bandHigh = MaterialTile.BAND_HIGH.toFloat(),
                isDarkish = true,
                stepsPerSecond = 15,
            ),
            ink = ink,
            quiet = ink.copy(alpha = if (high) NuColors.QUIET_HIGH else NuColors.QUIET),
            selection = ink.copy(alpha = if (high) 0.30f else 0.24f),
            caret = ink,
            look = NuLook.MATERIAL,
            high = high,
        )
    }
}

/**
 * The ground's state across steps: the picture presented, and the pointer as the window saw it. The window's thread feeds
 * the pointer ([feed]) and draws ([shown]); the ground's worker steps. Made once per window ([rememberMaterialGround]).
 */
class MaterialGroundState {
    private val origin = TimeSource.Monotonic.markNow()
    internal fun wall(): Long = origin.elapsedNow().inWholeNanoseconds

    /** The picture on screen, and its pixel in device pixels: read by the draw, written by the worker. */
    @Volatile internal var shown: ImageBitmap? = null
    @Volatile internal var pp: Int = 1

    /** A step presented: read by the draw alone, so a step redraws the ground's layer and nothing else. */
    internal var frame by mutableIntStateOf(0)

    /**
     * The shader path's step (§4.3): its uniforms and its three images, published by the worker; the draw makes the brush from
     * it once a step, on the window's thread (on Android a brush is one shader whose uniforms are set where it is drawn).
     */
    internal class ShaderStep(val uniforms: Map<String, DoubleArray>, val field: ImageBitmap, val lut: ImageBitmap, val hash: ImageBitmap)
    @Volatile internal var shaderStep: ShaderStep? = null
    internal var brushFor: ShaderStep? = null
    internal var brush: Brush? = null

    /** Compiled once, where the platform has runtime shaders: null where it has none or the driver refuses. */
    internal val shader: StageShader? by lazy { compileStageShader(MaterialSksl.SOURCE) }

    /** Which path drew the last step: "shader" or "cpu" (said in the studio's measure and the handoff). */
    @Volatile var path: String = "cpu"
        internal set(value) {
            field = value
            lastPath = value
        }

    /** Set by the draw when the shader could not be filled with (a driver's refusal): the ground starts again by the CPU path. */
    internal var shaderBroke by mutableStateOf(false)

    /** Whether the buffers have been made once (a resize waits for the window to settle before making them again). */
    internal var built = false

    /** Set if the ground could not be drawn: it is then its flat paper. */
    internal var failed by mutableStateOf(false)

    // The pointer, one producer (the window's thread) and one consumer (the worker): a ring with a volatile head.
    private val px = DoubleArray(RING)
    private val py = DoubleArray(RING)
    private val pnx = DoubleArray(RING)
    private val pny = DoubleArray(RING)
    private val pin = BooleanArray(RING)
    private val pwall = LongArray(RING)
    @Volatile private var head = 0
    private var tail = 0

    /** The pointer at [x], [y] dp in a window [w] × [h] dp, or gone from it. Cheap enough for every move. */
    fun feed(x: Double, y: Double, w: Double, h: Double, inside: Boolean) {
        val i = head % RING
        px[i] = x
        py[i] = y
        pnx[i] = if (w > 0) x / w * 2 - 1 else 0.0
        pny[i] = if (h > 0) y / h * 2 - 1 else 0.0
        pin[i] = inside
        pwall[i] = wall()
        head += 1
    }

    /** The worker: every pointer sample since the last, into the tile at its own awake time. */
    internal fun drain(tile: MaterialTile, cadence: MaterialCadence) {
        val h = head
        if (h - tail > RING) tail = h - RING
        while (tail < h) {
            val i = tail % RING
            if (pin[i]) tile.pointer(px[i], py[i], true, pnx[i], pny[i], cadence.nowMsAt(pwall[i])) else tile.leave()
            tail += 1
        }
    }

    /** Steps the ground for one window size until cancelled (a new size, new settings, the window gone). */
    internal suspend fun run(widthPx: Int, heightPx: Int, k: Float, settings: MaterialSettings, motion: Boolean, shaderAllowed: Boolean) {
        fun fresh() = MaterialTile(widthPx / k.toDouble(), heightPx / k.toDouble(), k.toDouble(), widthPx, heightPx, settings)
        // The shader path where it compiles and may run (§4.3); the CPU path is its fallback rung, with its own budget (§4.4).
        if (shaderAllowed && !shaderBroke && shader != null) {
            runShader(fresh(), settings, motion)
            if (!shaderBroke) return
        }
        path = "cpu"
        shaderStep = null
        val tile = fresh()
        val buffers = arrayOf(GroundPixels(tile.cols, tile.rows), GroundPixels(tile.cols, tile.rows))
        var which = 0
        fun present() {
            val b = buffers[which]
            b.write(tile.tile)
            pp = tile.pp
            shown = b.image
            which = 1 - which
            frame += 1
        }
        val cadence = MaterialCadence()
        cadence.start(wall())
        drain(tile, cadence)
        tile.step(0.0, cadence.nowMs(wall()))
        present()
        // Motion off (or reduced): one step at the current time, and no more (§5).
        if (!motion) return
        val ladder = Ladder(wall())
        var owed = 0.0
        while (true) {
            currentCoroutineContext().ensureActive()
            if (!Ambient.awake) {
                // Rest (§5): no steps, no frames asked; the last frame holds, and the rest is no time to the ground.
                cadence.rest(wall())
                Ambient.awaitAwake()
                cadence.wake(wall())
                continue
            }
            val due = cadence.dueIn(wall())
            if (due > 0) {
                delay((due + 999_999) / 1_000_000)
                continue
            }
            val steps = cadence.take(wall()) ?: continue
            owed += steps
            // The ladder's rungs (§4.4): every second or third step taken while the CPU costs more than 10 % of a core.
            if (owed < ladder.every) continue
            val span = minOf(owed, 4.0)
            owed = 0.0
            val t0 = wall()
            val now = cadence.nowMs(t0)
            drain(tile, cadence)
            tile.ease(MaterialCadence.awakeDt(span), now)
            tile.step(MaterialCadence.groundDt(settings, tile.rate, span), now)
            present()
            ladder.record(wall() - t0, wall())
        }
    }

    /**
     * The shader path (§4.3, primary): each step the CPU takes the clock, the field and the pointer's state only
     * ([MaterialTile.stepForShader]), writes the field into one of two small images and, when the near layer has drifted past
     * the hash window's margin, the hash window again; the shader draws every pixel. The colour table is made once.
     */
    private suspend fun runShader(tile: MaterialTile, settings: MaterialSettings, motion: Boolean) {
        path = "shader"
        val lutInput = MaterialShaderInputs.lut(tile)
        val lut = GroundPixels(lutInput.w, lutInput.h).also { it.write(words(lutInput.bytes)) }
        val nbx = (tile.cols shr 1) + 2 + 2 * MARGIN
        val nby = (tile.rows shr 1) + 2 + 2 * MARGIN
        val fieldW = tile.field.fc * 2
        val fieldH = tile.field.fr
        val fields = arrayOf(GroundPixels(fieldW, fieldH), GroundPixels(fieldW, fieldH))
        val hashes = arrayOf(GroundPixels(nbx, nby), GroundPixels(nbx, nby))
        var which = 0
        // The hash window: the cells in view and MARGIN more each way, placed again only when the near layer passes its margin.
        // Each buffer keeps the origin it was written for and is written only as it is about to be shown, never while drawn.
        var hx0 = 0
        var hy0 = 0
        var placed = false
        val written = arrayOf<IntArray?>(null, null)
        var made: IntArray? = null
        fun present() {
            val bx0 = tile.nxOff.toInt() shr 1
            val by0 = tile.nyOff.toInt() shr 1
            if (!placed || bx0 - hx0 !in 0..2 * MARGIN || by0 - hy0 !in 0..2 * MARGIN) {
                placed = true
                hx0 = bx0 - MARGIN
                hy0 = by0 - MARGIN
                made = null
            }
            val at = written[which]
            if (at == null || at[0] != hx0 || at[1] != hy0) {
                val h = made ?: words(MaterialShaderInputs.hash(hx0, hy0, nbx, nby).bytes).also { made = it }
                hashes[which].write(h)
                written[which] = intArrayOf(hx0, hy0)
            }
            val f = MaterialShaderInputs.field(tile)
            fields[which].write(words(f.bytes))
            val uniforms = MaterialShaderInputs.uniforms(tile, nbx, nby, (bx0 - hx0).toDouble(), (by0 - hy0).toDouble())
            shaderStep = ShaderStep(uniforms, fields[which].image, lut.image, hashes[which].image)
            which = 1 - which
            frame += 1
        }
        val cadence = MaterialCadence()
        cadence.start(wall())
        drain(tile, cadence)
        tile.stepForShader(0.0, cadence.nowMs(wall()))
        present()
        if (!motion) return
        while (!shaderBroke) {
            currentCoroutineContext().ensureActive()
            if (!Ambient.awake) {
                cadence.rest(wall())
                Ambient.awaitAwake()
                cadence.wake(wall())
                continue
            }
            val due = cadence.dueIn(wall())
            if (due > 0) {
                delay((due + 999_999) / 1_000_000)
                continue
            }
            val steps = cadence.take(wall()) ?: continue
            val now = cadence.nowMs(wall())
            drain(tile, cadence)
            tile.ease(MaterialCadence.awakeDt(steps), now)
            tile.stepForShader(MaterialCadence.groundDt(settings, tile.rate, steps), now)
            present()
        }
    }

    /**
     * The CPU path's ladder (§4.4), held to 10 % of one core awake: 15 steps a second, 7.5, or 5, chosen from the last 30
     * steps' cost and changed at most every 10 s, so it never flickers. The motion stays continuous on every rung: the
     * offsets integrate time, so fewer steps are a coarser cadence, not a slower ground.
     */
    private class Ladder(private var changed: Long) {
        private val costs = LongArray(WINDOW)
        private var n = 0
        var every = 1
            private set

        fun record(costNs: Long, wallNs: Long) {
            costs[n % WINDOW] = costNs
            n += 1
            if (n < WINDOW || wallNs - changed < HOLD_NS) return
            val median = costs.sortedArray()[WINDOW / 2]
            val rate = if (median <= 0) Double.MAX_VALUE else BUDGET / (median / 1e9)
            val next = if (rate >= 15) 1 else if (rate >= 7.5) 2 else 3
            if (next != every) {
                every = next
                changed = wallNs
            }
        }

        companion object {
            const val WINDOW = 30
            const val HOLD_NS = 10_000_000_000L
            const val BUDGET = 0.10
        }
    }

    companion object {
        private const val RING = 64

        /** The path the last ground to step took, for the studio's measure (one window a process there). */
        @Volatile var lastPath: String? = null
            private set

        /** The hash window's margin in cells each way (§4.3: about a minute and a half of Weather's drift). */
        private const val MARGIN = 64

        /** RGBA bytes as the little-endian words [GroundPixels] writes. */
        private fun words(bytes: ByteArray): IntArray = IntArray(bytes.size / 4) { i ->
            (bytes[4 * i].toInt() and 255) or ((bytes[4 * i + 1].toInt() and 255) shl 8) or ((bytes[4 * i + 2].toInt() and 255) shl 16) or ((bytes[4 * i + 3].toInt() and 255) shl 24)
        }
    }
}

@Composable
fun rememberMaterialGround(): MaterialGroundState = remember { MaterialGroundState() }

/**
 * The window's pointer, to the ground (kai's Part, Wake and Light): watched on the way in, never consumed. On an ancestor of
 * everything the pointer can reach, since a ground drawn under the page is a sibling the page's own targets hide.
 */
fun Modifier.materialPointer(state: MaterialGroundState): Modifier = pointerInput(state) {
    awaitPointerEventScope {
        while (true) {
            val e = awaitPointerEvent(PointerEventPass.Initial)
            val c = e.changes.firstOrNull() ?: continue
            val k = density.toDouble()
            val w = size.width / k
            val h = size.height / k
            if (e.type == PointerEventType.Exit) state.feed(0.0, 0.0, w, h, inside = false)
            else state.feed(c.position.x / k, c.position.y / k, w, h, inside = true)
        }
    }
}

/**
 * Material's ground (MATERIAL.md §3–§5), filling [modifier]'s box: drawn under the page as one picture a step, its own layer
 * redrawn alone when a step is presented. Where [GroundPixels] does not work, or the ground failed, it is its flat paper.
 */
@Composable
fun MaterialGround(state: MaterialGroundState, settings: MaterialSettings, motion: Boolean, modifier: Modifier = Modifier, shaderAllowed: Boolean = false) {
    val density = LocalDensity.current.density
    var size by remember { mutableStateOf(IntSize.Zero) }
    val paper = MaterialLook.paper
    Box(
        modifier
            .onSizeChanged { size = it }
            .graphicsLayer {}
            .drawBehind {
                // Read here alone: a step redraws this layer, never the page over it.
                state.frame
                val img = state.shown
                val step = state.shaderStep
                val shader = state.shader
                if (step != null && shader != null && !state.failed) {
                    // The shader path: the brush made once a step, here on the window's thread, and one rectangle filled.
                    if (state.brushFor !== step) state.brush = runCatching {
                        shader.brush {
                            for ((name, v) in step.uniforms) {
                                when {
                                    name == "uTrail" -> floats(name, FloatArray(v.size) { v[it].toFloat() })
                                    v.size == 1 -> float(name, v[0].toFloat())
                                    v.size == 2 -> float2(name, v[0].toFloat(), v[1].toFloat())
                                    v.size == 3 -> float3(name, v[0].toFloat(), v[1].toFloat(), v[2].toFloat())
                                    else -> float4(name, v[0].toFloat(), v[1].toFloat(), v[2].toFloat(), v[3].toFloat())
                                }
                            }
                            // The field and the hashes are numbers, unconverted; the colour table is sRGB colour (§4.5).
                            image("field", step.field, nearest = true, data = true)
                            image("lut", step.lut, nearest = true)
                            image("hash", step.hash, nearest = true, data = true)
                        }
                    }.getOrElse {
                        // Never the app's end: the worker goes on by the CPU path, the paper meanwhile.
                        state.shaderBroke = true
                        state.shaderStep = null
                        null
                    }.also { state.brushFor = step }
                    state.brush?.let { drawRect(it) } ?: drawRect(paper)
                } else if (img == null || state.failed) {
                    drawRect(paper)
                } else {
                    val pp = state.pp
                    drawImage(
                        img,
                        srcOffset = IntOffset.Zero,
                        srcSize = IntSize(img.width, img.height),
                        dstOffset = IntOffset.Zero,
                        dstSize = IntSize(img.width * pp, img.height * pp),
                        filterQuality = FilterQuality.None,
                    )
                }
            },
    )
    val broke = state.shaderBroke
    if (groundPixelsWork) LaunchedEffect(state, size, density, settings, motion, shaderAllowed, broke) {
        if (size.width <= 0 || size.height <= 0) return@LaunchedEffect
        // A resize settles before the buffers are made again (§4.4); the last picture holds meanwhile.
        if (state.built) delay(SETTLE_MS)
        state.built = true
        try {
            withContext(Dispatchers.Default) { state.run(size.width, size.height, density, settings, motion, shaderAllowed) }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            // Never the app's end: the ground becomes its flat paper.
            state.failed = true
        }
    }
}

private const val SETTLE_MS = 200L
