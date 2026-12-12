package com.kaiharimoto.neue.theme

import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.neue.kit.rememberDeviceTilt
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.DrawScope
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
import com.kaiharimoto.mastertool.core.look.material.MaterialLadder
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
    internal val receded: Color by lazy { color(MaterialTile.flat(recede = true)) }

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
class MaterialGroundState(
    /** The CPU path's step cost as the ladder reads it, times this: 1 in the app; more in a test that wants rung four. */
    private val costScale: Double = 1.0,
    /** How long the ladder holds a rung: [MaterialLadder.HOLD_NS] in the app; less in a test. */
    private val ladderHoldNs: Long = MaterialLadder.HOLD_NS,
) {
    private val origin = TimeSource.Monotonic.markNow()
    internal fun wall(): Long = origin.elapsedNow().inWholeNanoseconds

    /** The picture on screen, and its pixel in device pixels: read by the draw, written by the worker. */
    internal class TileFrame(val image: ImageBitmap, val pp: Int)
    @Volatile internal var shown: TileFrame? = null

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

    /** The CPU path's rung (§4.4), 1 to 4; 1 on the shader path. */
    @Volatile var rung: Int = 1
        internal set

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

    /**
     * Bitmaps made since this ground began (§4.4: made once per size, the colour table again on a recede, **nothing native per
     * step**, on either path). `MaterialAllocTest` holds it still across steps.
     */
    @Volatile var bitmapsMade: Int = 0
        private set

    private fun pixels(w: Int, h: Int): GroundPixels {
        bitmapsMade += 1
        return GroundPixels(w, h)
    }

    /** The ground's size in device pixels and its density, from the window's thread: what the overlays draw it at. */
    @Volatile internal var size: IntSize = IntSize.Zero
    @Volatile internal var k: Float = 1f

    // Holds and recede (§10), from the window's thread. Each menu, tip or note holds a slot; the first two placed are the
    // ground's held rects (dp), published whole to the worker. Recede is a count: a dialog over a drawer is still one.
    internal class HoldSlot {
        val at = FloatArray(2)
        var rect: Rect? = null
    }
    private val slots = ArrayList<HoldSlot>(2)
    @Volatile private var held: List<MaterialTile.Hold> = emptyList()
    private var receding = 0
    @Volatile private var recedeOn = false

    /** A hold or a recede changed: the worker applies it at its next step, or draws its still frame again at rest. */
    internal var changes by mutableIntStateOf(0)

    internal fun join(slot: HoldSlot) {
        slots.add(slot)
    }

    internal fun leave(slot: HoldSlot) {
        slots.remove(slot)
        publish()
    }

    /** [slot]'s rect in the window, device pixels. */
    internal fun place(slot: HoldSlot, rect: Rect) {
        if (slot.rect == rect) return
        slot.rect = rect
        publish()
    }

    private fun publish() {
        val k = k.toDouble()
        val next = slots.mapNotNull { it.rect }.take(2).map { MaterialTile.Hold(it.left / k, it.top / k, it.width / k, it.height / k) }
        if (next == held) return
        held = next
        changes += 1
    }

    internal fun recede(on: Boolean) {
        receding = maxOf(0, receding + if (on) 1 else -1)
        if ((receding > 0) == recedeOn) return
        recedeOn = receding > 0
        changes += 1
    }

    /** The worker: holds and recede into the tile before a step. True when the colour table changed (the recede). */
    private fun apply(tile: MaterialTile): Boolean {
        tile.setHolds(held)
        val on = recedeOn
        if (on == tile.recede > 0) return false
        tile.setRecede(on)
        return true
    }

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

    // The phone's tilt (§12), written as often as the sensor speaks and read once a step: Part's target in its place.
    @Volatile private var tilted = false
    @Volatile private var tiltX = 0.0
    @Volatile private var tiltY = 0.0

    /** The phone's tilt now, −1…1 each way, or null where there is none (or it is let go at rest). Cheap. */
    fun tilt(x: Float?, y: Float?) {
        if (x == null || y == null) {
            tilted = false
            return
        }
        tiltX = x.toDouble()
        tiltY = y.toDouble()
        tilted = true
    }

    /** The worker: every pointer sample since the last, into the tile at its own awake time; then the tilt, sampled once. */
    internal fun drain(tile: MaterialTile, cadence: MaterialCadence) {
        val h = head
        if (h - tail > RING) tail = h - RING
        val tilt = tilted
        while (tail < h) {
            val i = tail % RING
            if (pin[i]) {
                tile.pointer(px[i], py[i], true, if (tilt) tiltX else pnx[i], if (tilt) tiltY else pny[i], cadence.nowMsAt(pwall[i]))
            } else {
                tile.leave()
            }
            tail += 1
        }
        if (tilt) tile.tilt(tiltX, tiltY)
    }

    /** Steps the ground for one window size until cancelled (a new size, new settings, the window gone). */
    internal suspend fun run(widthPx: Int, heightPx: Int, k: Float, settings: MaterialSettings, motion: Boolean, shaderAllowed: Boolean) {
        failed = false
        lastFailure = null
        fun fresh() = MaterialTile(widthPx / k.toDouble(), heightPx / k.toDouble(), k.toDouble(), widthPx, heightPx, settings)
        // The shader path where it compiles and may run (§4.3); the CPU path is its fallback rung, with its own budget (§4.4).
        if (shaderAllowed && !shaderBroke && shader != null) {
            runShader(fresh(), settings, motion)
            if (!shaderBroke) return
        }
        path = "cpu"
        shaderStep = null
        val tile = fresh()
        val buffers = arrayOf(pixels(tile.cols, tile.rows), pixels(tile.cols, tile.rows))
        var which = 0
        // Rung four (§4.4): the tile at twice kai's pixel while it moves, made the first time the ladder reaches it. The two
        // are one ground: the state passes between them whole (`copyStateFrom`), so kai's pixel is drawn at the same moment
        // before the ground rests or yields, and the still frame is always kai's.
        var coarse: MaterialTile? = null
        var coarseBuffers: Array<GroundPixels>? = null
        var coarseWhich = 0
        var active = tile
        fun present() {
            val t = active
            if (t === tile) {
                val b = buffers[which]
                b.write(t.tile)
                shown = TileFrame(b.image, t.pp)
                which = 1 - which
            } else {
                val b = coarseBuffers!![coarseWhich]
                b.write(t.tile)
                shown = TileFrame(b.image, t.pp)
                coarseWhich = 1 - coarseWhich
            }
            frame += 1
        }
        fun toCoarse() {
            val c = coarse ?: MaterialTile(tile.w, tile.h, tile.k, widthPx, heightPx, settings.copy(pixel = settings.pixel * 2)).also {
                coarse = it
                coarseBuffers = arrayOf(pixels(it.cols, it.rows), pixels(it.cols, it.rows))
            }
            c.copyStateFrom(active)
            active = c
        }
        fun toFine() {
            if (active === tile) return
            tile.copyStateFrom(active)
            active = tile
        }
        val cadence = MaterialCadence()
        cadence.start(wall())
        drain(tile, cadence)
        apply(tile)
        tile.step(0.0, cadence.nowMs(wall()))
        present()
        // A menu or a dialog while the ground is still: its frame drawn again at the same moment, no time passing (§10). Also
        // kai's pixel drawn at the moment rung four comes to rest.
        fun still() {
            apply(active)
            active.step(0.0, cadence.nowMs(wall()))
            present()
        }
        // Motion off (or reduced): one step at the current time, and no more but for a hold or a recede (§5).
        if (!motion) {
            cadence.rest(wall())
            while (true) {
                val seen = changes
                GroundRest.changed { changes != seen }
                still()
            }
        }
        val ladder = MaterialLadder(wall(), ladderHoldNs)
        var owed = 0.0
        while (true) {
            currentCoroutineContext().ensureActive()
            if (!Ambient.awake || GroundRest.still) {
                // Rest (§5) and the yields (§6): no steps, no frames asked; the last frame holds, and the rest is no time to
                // the ground. The pointer's samples keep arriving in the ring and are taken at the first step after. A menu
                // or a dialog meanwhile draws the still frame again.
                cadence.rest(wall())
                // On rung four, kai's pixel at this same moment before it holds (§4.4): the still frame is always kai's.
                if (active !== tile) {
                    toFine()
                    still()
                }
                val seen = changes
                if (GroundRest.awaitMoving { changes != seen }) {
                    cadence.wake(wall())
                    if (ladder.coarse) toCoarse()
                } else {
                    still()
                }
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
            val t = active
            drain(t, cadence)
            apply(t)
            t.ease(MaterialCadence.awakeDt(span), now)
            t.step(MaterialCadence.groundDt(settings, t.rate, span), now)
            present()
            // The cost as kai's pixel would have it, so rung four's cheaper steps never lift the ground off rung four.
            val scale = if (t === tile) 1.0 else tile.tile.size.toDouble() / t.tile.size
            ladder.record(((wall() - t0) * scale * costScale).toLong(), wall())
            if (ladder.coarse && active === tile) toCoarse() else if (!ladder.coarse && active !== tile) toFine()
            rung = ladder.rung
        }
    }

    /**
     * The shader path (§4.3, primary): each step the CPU takes the clock, the field and the pointer's state only
     * ([MaterialTile.stepForShader]), writes the field into one of two small images and, when the near layer has drifted past
     * the hash window's margin, the hash window again; the shader draws every pixel. The colour table is made once.
     */
    private suspend fun runShader(tile: MaterialTile, settings: MaterialSettings, motion: Boolean) {
        path = "shader"
        apply(tile)
        // The colour table, made again when a dialog recedes the ground or lets it go (§4.3): a new image, never one drawn.
        fun table() = MaterialShaderInputs.lut(tile).let { pixels(it.w, it.h).also { p -> p.write(words(it.bytes)) } }
        var lut = table()
        val nbx = (tile.cols shr 1) + 2 + 2 * MARGIN
        val nby = (tile.rows shr 1) + 2 + 2 * MARGIN
        val fieldW = tile.field.fc * 2
        val fieldH = tile.field.fr
        val fields = arrayOf(pixels(fieldW, fieldH), pixels(fieldW, fieldH))
        val hashes = arrayOf(pixels(nbx, nby), pixels(nbx, nby))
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
        fun applied() {
            if (apply(tile)) lut = table()
        }
        fun still() {
            applied()
            tile.stepForShader(0.0, cadence.nowMs(wall()))
            present()
        }
        if (!motion) {
            cadence.rest(wall())
            while (!shaderBroke) {
                val seen = changes
                GroundRest.changed { changes != seen }
                still()
            }
            return
        }
        while (!shaderBroke) {
            currentCoroutineContext().ensureActive()
            if (!Ambient.awake || GroundRest.still) {
                cadence.rest(wall())
                val seen = changes
                if (GroundRest.awaitMoving { changes != seen }) cadence.wake(wall()) else still()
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
            applied()
            tile.ease(MaterialCadence.awakeDt(steps), now)
            tile.stepForShader(MaterialCadence.groundDt(settings, tile.rate, steps), now)
            present()
        }
    }

    companion object {
        private const val RING = 64

        /** The path the last ground to step took, for the studio's measure (one window a process there). */
        @Volatile var lastPath: String? = null
            private set

        /** Diagnostics for the Android walk. Never retain the worker or its buffers. */
        @Volatile var lastFailure: String? = null
            internal set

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
fun MaterialGround(
    state: MaterialGroundState,
    settings: MaterialSettings,
    motion: Boolean,
    modifier: Modifier = Modifier,
    shaderAllowed: Boolean = false,
    tilt: Boolean = false,
) {
    if (tilt && motion && settings.react.part.on) GroundTilt(state)
    val density = LocalDensity.current.density
    var size by remember { mutableStateOf(IntSize.Zero) }
    val paper = MaterialLook.paper
    Box(
        modifier
            .onSizeChanged {
                size = it
                state.size = it
                state.k = density
            }
            .graphicsLayer {}
            .drawBehind {
                // Read here alone: a step redraws this layer, never the page over it.
                state.frame
                drawGround(state, paper)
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
            // Hold the last completed CPU tile through a failure. Retry when size or settings change.
            MaterialGroundState.lastFailure = e::class.simpleName
            state.failed = true
        }
    }
}

private const val SETTLE_MS = 200L

/**
 * Part on a phone follows the tilt (§12): the sensor listened to only while the ground may move — registered on waking,
 * let go at rest or while it yields — and handed to the worker, which reads it once a step. Its own scope, so waking and
 * resting recompose nothing else.
 */
@Composable
private fun GroundTilt(state: MaterialGroundState) {
    val on = Ambient.awake && !GroundRest.still
    val tilt = rememberDeviceTilt(on)
    LaunchedEffect(tilt, on) {
        if (!on) {
            state.tilt(null, null)
            return@LaunchedEffect
        }
        try {
            snapshotFlow { tilt.value }.collect { t -> state.tilt(t?.x, t?.y) }
        } finally {
            state.tilt(null, null)
        }
    }
}

/**
 * The ground as it stands, at its own place in the window (the caller translated there): the shader's brush, made once a step
 * here on the window's thread; or the CPU path's picture; or [paper] before either. Shared by the ground and its overlays
 * (§10), so a menu's ground and a dialog's are the very pixels under them.
 */
internal fun DrawScope.drawGround(state: MaterialGroundState, paper: Color, alpha: Float = 1f) {
    // Both values must come from the same step, even if the worker just switched resolution.
    val tile = state.shown
    val step = state.shaderStep
    val shader = state.shader
    val whole = Size(state.size.width.toFloat(), state.size.height.toFloat()).takeIf { it.width > 0 } ?: size
    if (step != null && shader != null && !state.failed) {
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
        val brush = state.brush
        if (brush != null) drawRect(brush, size = whole, alpha = alpha) else drawRect(paper, size = whole, alpha = alpha)
    } else if (tile == null) {
        drawRect(paper, size = whole, alpha = alpha)
    } else {
        val pp = tile.pp
        val img = tile.image
        // Cover a resize while the worker waits for the new dimensions to settle.
        if (img.width * pp < whole.width || img.height * pp < whole.height) drawRect(paper, size = whole, alpha = alpha)
        drawImage(
            img,
            srcOffset = IntOffset.Zero,
            srcSize = IntSize(img.width, img.height),
            dstOffset = IntOffset.Zero,
            dstSize = IntSize(img.width * pp, img.height * pp),
            alpha = alpha,
            filterQuality = FilterQuality.None,
        )
    }
}

/** The window's Material ground, for the kit's menus, tips, notes and dialogs (§10); null on a flat look. */
val LocalMaterialGround = staticCompositionLocalOf<MaterialGroundState?> { null }

/**
 * How far a held rect's ground fades into the live ground round it (§10): a 12 dp blur, of the rect grown by the blur, so
 * the ground is whole to the rect's edge (the menu's padding is on ground, as the flat looks' paper is) and fades out past it
 * with no edge. A blur of the rect itself left the page's words at half strength under a menu's padding (the studio's
 * `material-3/menu-shader`, before).
 */
private val HOLD_BLUR = 12.dp

/**
 * A menu, a tip or a note on Material (§10): its rect held, so the ground's layers fade to the flat ground inside it over
 * 28 dp, and the ground drawn again over the page there, its alpha a 12 dp blur of the rect grown by 12 dp — the words and
 * the menu's padding stand on whole ground with no edge. The blur is two gradients across and down (a blurred rectangle is
 * the product of two blurred steps), made once per size.
 */
@Composable
fun Modifier.materialHold(state: MaterialGroundState): Modifier {
    val slot = remember(state) { MaterialGroundState.HoldSlot() }
    DisposableEffect(state, slot) {
        state.join(slot)
        onDispose { state.leave(slot) }
    }
    val paper = MaterialLook.paper
    val blur = with(LocalDensity.current) { HOLD_BLUR.toPx() }
    return this
        .onGloballyPositioned { c ->
            val p = c.positionInWindow()
            slot.at[0] = p.x
            slot.at[1] = p.y
            state.place(slot, Rect(p, Size(c.size.width.toFloat(), c.size.height.toFloat())))
        }
        .drawWithCache {
            val w = size.width
            val h = size.height
            val reach = 2 * blur
            val bounds = Rect(-reach, -reach, w + reach, h + reach)
            val across = Brush.horizontalGradient(colorStops = profile(w, blur), startX = -reach, endX = w + reach)
            val down = Brush.verticalGradient(colorStops = profile(h, blur), startY = -reach, endY = h + reach)
            val layer = Paint()
            onDrawBehind {
                state.frame
                drawContext.canvas.saveLayer(bounds, layer)
                clipRect(bounds.left, bounds.top, bounds.right, bounds.bottom) {
                    translate(-slot.at[0], -slot.at[1]) { drawGround(state, paper) }
                }
                drawRect(across, bounds.topLeft, bounds.size, blendMode = BlendMode.DstIn)
                drawRect(down, bounds.topLeft, bounds.size, blendMode = BlendMode.DstIn)
                drawContext.canvas.restore()
            }
        }
}

/**
 * One edge of the held rect's blur, [len] long: the rect grown by [blur] each way and blurred [blur] either side of that,
 * so the alpha is whole over the rect and falls to nothing 2 × [blur] past it, smoothstep. The stops run over the rect and
 * that reach each way.
 */
private fun profile(len: Float, blur: Float): Array<Pair<Float, Color>> {
    val reach = 2 * blur
    val total = len + 2 * reach
    val xs = FloatArray(2 * (EDGE_STOPS + 1)) { i ->
        val t = (i % (EDGE_STOPS + 1)) / EDGE_STOPS.toFloat()
        (if (i <= EDGE_STOPS) -reach else len) + reach * t
    }
    xs.sort()
    fun edge(t: Float) = t.coerceIn(0f, 1f).let { it * it * (3 - 2 * it) }
    return Array(xs.size) { i ->
        val x = xs[i]
        ((x + reach) / total).coerceIn(0f, 1f) to Color.Black.copy(alpha = edge((x + reach) / reach) * edge((len + reach - x) / reach))
    }
}

private const val EDGE_STOPS = 6

/**
 * A dialog, the palette or a drawer on Material (§10): the ground recedes (0.03 darker, every layer at 30 %, time at 0.4×)
 * and is drawn again over the page at the veil's alpha times [alpha], so the dialog's arrival is seen as the flat looks' veil
 * fades in.
 */
@Composable
fun Modifier.materialRecede(state: MaterialGroundState, alpha: Float, veil: Float): Modifier {
    val at = remember(state) { FloatArray(2) }
    DisposableEffect(state) {
        state.recede(true)
        onDispose { state.recede(false) }
    }
    val paper = MaterialLook.receded
    val a = veil * alpha.coerceIn(0f, 1f)
    return this
        .onGloballyPositioned { c ->
            val p = c.positionInWindow()
            at[0] = p.x
            at[1] = p.y
        }
        .drawBehind {
            state.frame
            translate(-at[0], -at[1]) { drawGround(state, paper, a) }
        }
}
