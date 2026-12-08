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
 * ground's own layer. This is the CPU path (§4.4); the shader path (§4.3) is the next step of the slice.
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
    internal suspend fun run(widthPx: Int, heightPx: Int, k: Float, settings: MaterialSettings, motion: Boolean) {
        val tile = MaterialTile(widthPx / k.toDouble(), heightPx / k.toDouble(), k.toDouble(), widthPx, heightPx, settings)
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
fun MaterialGround(state: MaterialGroundState, settings: MaterialSettings, motion: Boolean, modifier: Modifier = Modifier) {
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
                if (img == null || state.failed) {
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
    if (groundPixelsWork) LaunchedEffect(state, size, density, settings, motion) {
        if (size.width <= 0 || size.height <= 0) return@LaunchedEffect
        // A resize settles before the buffers are made again (§4.4); the last picture holds meanwhile.
        if (state.built) delay(SETTLE_MS)
        state.built = true
        try {
            withContext(Dispatchers.Default) { state.run(size.width, size.height, density, settings, motion) }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            // Never the app's end: the ground becomes its flat paper.
            state.failed = true
        }
    }
}

private const val SETTLE_MS = 200L
