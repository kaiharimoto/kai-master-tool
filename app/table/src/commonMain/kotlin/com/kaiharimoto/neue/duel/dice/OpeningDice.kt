package com.kaiharimoto.neue.duel.dice

import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.mastertool.core.duel.text.HandWords
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Opening
import com.kaiharimoto.mastertool.core.duel.dice.DiceRuns
import com.kaiharimoto.mastertool.core.duel.dice.DiceSim
import com.kaiharimoto.mastertool.core.duel.dice.DiceStage
import com.kaiharimoto.mastertool.core.duel.dice.DiceThrow
import com.kaiharimoto.mastertool.core.duel.dice.DieFaces
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.layout.ClearOf
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.DuelSpot
import com.kaiharimoto.mastertool.core.layout.Slot
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.ink06
import com.kaiharimoto.neue.theme.ink12
import com.kaiharimoto.neue.theme.ink25
import kotlin.math.cos
import kotlin.math.sin

/** A seat's two dice in the person's hand: carried to (x, y) on the table, turned [held], before the throw. */
data class DiceCarry(val seat: Int, val x: Float, val y: Float, val held: List<Quat>)

/** One die to draw: where in its seat's arena, how turned, the numbers on its faces. */
data class DieShot(val seat: Int, val p: V3, val q: Quat, val label: List<Int>)

/** How the dice lie in front of the field before they are thrown: square to the table, a little turned. */
val RESTING: List<Quat> = listOf(
    yaw(0.32),
    // A quarter turn about x first, so the second die shows another face on top.
    (yaw(-0.27) * Quat(0.70710678, 0.70710678, 0.0, 0.0)).normalized(),
)

fun yaw(a: Double): Quat = Quat(cos(a / 2), 0.0, 0.0, sin(a / 2))

/**
 * The opening roll on the table (1.0.87): each seat's two dice — resting in front of its field, carried in the
 * person's hand, or thrown and tumbling across the field frame by frame — and, over the shared row, who has
 * rolled what and the winner's choice.
 *
 * The throw is [DiceSim]'s, run to rest at once and played back in real time; each die's faces are relabelled
 * ([DieFaces.relabel]) so the face the physics put on top reads the stamped value, chosen before the first frame is
 * drawn, so every frame shows the same die. Drawn in paper and ink: faces turned from the light shaded in steps of
 * ink, crisp ink edges and pips — no shadow, no colour.
 */
@Composable
fun OpeningDice(duels: Duels, s: DuelState, layout: DuelLayout, playsBoth: Boolean) {
    val o = s.opening ?: return
    if (o.decided) return
    val stage = remember(layout) { DiceStage(layout) }
    // Each throw played out once (1.0.92): the second seat's throw no longer plays the first seat's out again, and a
    // throw made here was run ahead off this thread ([DiceRuns.warm]) — the same run, frame for frame.
    val runs = remember(o.throws) { o.throws.map { t -> t?.let(DiceRuns::of) } }
    // A throw already on the table when it was first drawn (the page opened mid-roll) stands at rest; a new one plays.
    val known = remember { mutableStateMapOf<Int, DiceThrow?>().apply { o.throws.forEachIndexed { i, t -> put(i, t) } } }
    val started = remember { mutableStateMapOf<Int, Long>() }
    var now by remember { mutableLongStateOf(0L) }
    LaunchedEffect(o.throws) {
        // not ambient: dice in the air: frames until every throw has landed, then it ends
        while (true) {
            val t = withFrameNanos { it }
            now = t
            o.throws.forEachIndexed { seat, th ->
                if (known[seat] != th) {
                    known[seat] = th
                    if (th == null) started.remove(seat) else started[seat] = t
                }
            }
            val rolling = runs.indices.filter { seat -> playing(runs[seat], started[seat], t) }.toSet()
            if (duels.diceRolling != rolling) duels.diceRolling = rolling
            if (rolling.isEmpty()) break
        }
    }
    DisposableEffect(Unit) { onDispose { duels.diceRolling = emptySet() } }
    fun elapsed(seat: Int): Double {
        // A throw just made, not yet met by a frame: its first frame, never a glimpse of where it ends.
        if (known[seat] != o.throws.getOrNull(seat)) return 0.0
        val start = started[seat] ?: return Double.MAX_VALUE
        return (now - start).coerceAtLeast(0L) / 1e9
    }
    fun settled(seat: Int): Boolean = runs.getOrNull(seat)?.let { elapsed(seat) >= it.duration } ?: false

    val carry = duels.diceCarry
    val shots = buildList {
        for (seat in 0..1) {
            val arena = stage.arena(seat) ?: continue
            val run = runs.getOrNull(seat)
            val values = o.dice.getOrNull(seat).orEmpty()
            when {
                carry != null && carry.seat == seat -> {
                    val at = stage.under(seat, carry.x, carry.y, DiceThrow.HELD)
                    carry.held.forEachIndexed { d, q ->
                        val side = if (d == 0) -DiceThrow.SPREAD / 2 else DiceThrow.SPREAD / 2
                        add(DieShot(seat, at + V3(side, 0.0, 0.0), q, DieFaces.STANDARD))
                    }
                }
                run != null && values.size == 2 -> {
                    val poses = run.at(elapsed(seat))
                    val first = run.frames.first().dice
                    poses.forEachIndexed { d, pose ->
                        // The faces in view as the dice left the hand keep their numbers where they can.
                        val seen = DieFaces.NORMALS.indices.filter { f -> faceSeen(stage, seat, first[d].p, first[d].q, f) }.toSet()
                        val label = DieFaces.relabel(run.up[d], values[d], DieFaces.STANDARD, seen, variety = o.round + d)
                        add(DieShot(seat, pose.p, pose.q, label))
                    }
                }
                else -> arena.rest.forEachIndexed { d, p -> add(DieShot(seat, p, RESTING[d], DieFaces.STANDARD)) }
            }
        }
    }
    val c = Nu.colors
    Canvas(Modifier.fillMaxSize().zIndex(DICE_Z)) {
        // Back to front: the die farthest from the eye first.
        shots.sortedByDescending { (stage.toTable(it.seat, it.p) - stage.eye).length }.forEach { drawDie(stage, it, c) }
    }
    // What a press on resting dice does, for the family cursor: the table's one arbiter takes the press itself.
    for (seat in 0..1) {
        if (carry != null || !o.waitsOn(seat) || !duels.mayRoll(seat, playsBoth)) continue
        val r = restBox(stage, seat) ?: continue
        RestMarks(r, towardMiddle = if (seat == layout.bottom || !layout.twoSided) Side.ABOVE else Side.BELOW)
        Box(Modifier.zIndex(DICE_Z).offset(r.left.dp, r.top.dp).size(r.width.dp, r.height.dp).cursorPointer(caption = "Throw"))
    }
    // Where every die will lie once still: a thrown die where its run ends (known from the throw), an unthrown one at rest.
    val resting = remember(runs, o.dice, stage) {
        (0..1).flatMap { seat ->
            val run = runs.getOrNull(seat)
            when {
                run != null && o.dice.getOrNull(seat).orEmpty().size == 2 -> run.at(run.duration).map { dieBox(stage, seat, it.p, it.q) }
                else -> stage.arena(seat)?.rest.orEmpty().mapIndexed { d, p -> dieBox(stage, seat, p, RESTING[d]) }
            }
        }
    }
    OpeningPanel(duels, s, o, layout, playsBoth, settled = (0..1).map { o.thrown(it) && settled(it) }, resting = resting)
}

private enum class Side { ABOVE, BELOW }

/**
 * The resting dice asking to be thrown (kai, 1.0.95: "have an indicator around them to signal the user to use them"):
 * crop marks at the four corners of their box, in ink, and a caption on the side toward the middle of the table, where
 * the hand is not. Still — nothing on the table asks for frames while it waits.
 */
@Composable
private fun RestMarks(r: Slot, towardMiddle: Side) {
    val c = Nu.colors
    val pad = MARK_PAD
    val box = Slot(r.left - pad, r.top - pad, r.width + 2 * pad, r.height + 2 * pad)
    Canvas(Modifier.zIndex(DICE_Z).offset(box.left.dp, box.top.dp).size(box.width.dp, box.height.dp)) {
        val arm = MARK_ARM.dp.toPx().coerceAtMost(size.minDimension / 3f)
        val w = 1.5f.dp.toPx()
        val h = w / 2f
        listOf(Offset(h, h) to Offset(1f, 1f), Offset(size.width - h, h) to Offset(-1f, 1f),
            Offset(h, size.height - h) to Offset(1f, -1f), Offset(size.width - h, size.height - h) to Offset(-1f, -1f),
        ).forEach { (at, d) ->
            drawLine(c.ink, at, Offset(at.x + d.x * arm, at.y), strokeWidth = w)
            drawLine(c.ink, at, Offset(at.x, at.y + d.y * arm), strokeWidth = w)
        }
    }
    val y = if (towardMiddle == Side.ABOVE) box.top - CAPTION_H else box.bottom
    Box(
        Modifier.zIndex(DICE_Z).offset((box.centerX - CAPTION_W / 2f).dp, y.dp).size(CAPTION_W.dp, CAPTION_H.dp),
        contentAlignment = Alignment.Center,
    ) {
        Label("Drag to throw", Modifier.holdOver().padding(horizontal = 4.dp))
    }
}

private const val MARK_PAD = 6f
private const val MARK_ARM = 10f
private const val CAPTION_W = 120f
private const val CAPTION_H = 16f

private fun playing(run: DiceSim.Run?, start: Long?, now: Long): Boolean =
    run != null && start != null && (now - start) / 1e9 < run.duration

/** The z the dice are drawn at: over the cards, the chain well and the opening roll's panel, under a carried card and the Spotlight. */
const val DICE_Z = 55f

/** The opening roll's panel (1.1.9): over the arrows (50), under the dice that roll across it. */
private const val PANEL_Z = DICE_Z - 1f

/** Where [seat]'s resting dice are drawn, on the table in dp, grown a little to take a press: null when it has none. */
fun restBox(stage: DiceStage, seat: Int): Slot? {
    val arena = stage.arena(seat) ?: return null
    val pts = arena.rest.flatMap { p -> listOf(-0.75, 0.75).flatMap { dx -> listOf(-0.75, 0.75).map { dy -> stage.toTable(seat, p + V3(dx, dy, 0.0)) } } }
    val l = pts.minOf { it.x }.toFloat()
    val t = pts.minOf { it.y }.toFloat()
    return Slot(l, t, pts.maxOf { it.x }.toFloat() - l, pts.maxOf { it.y }.toFloat() - t)
}

/** Where a die at [p] turned [q] is drawn, on the table in dp: the box round its eight corners. */
fun dieBox(stage: DiceStage, seat: Int, p: V3, q: Quat): Slot {
    val seen = CUBE.map { corner -> stage.project(stage.toTable(seat, p + q.rotate(corner))) }
    val l = seen.minOf { it.x }
    val t = seen.minOf { it.y }
    return Slot(l, t, seen.maxOf { it.x } - l, seen.maxOf { it.y } - t)
}

private val CUBE: List<V3> = listOf(-0.5, 0.5).flatMap { x -> listOf(-0.5, 0.5).flatMap { y -> listOf(-0.5, 0.5).map { z -> V3(x, y, z) } } }

fun faceSeen(stage: DiceStage, seat: Int, p: V3, q: Quat, face: Int): Boolean {
    val n = stage.dirToTable(seat, q.rotate(DieFaces.NORMALS[face]))
    val at = stage.toTable(seat, p + q.rotate(DieFaces.NORMALS[face] * 0.5))
    return stage.faces(at, n)
}

/** The light, from above the person's left shoulder: a face's shade in ink is how far it turns from it. */
val LIGHT = V3(-0.45, 0.35, 1.0).normalized()

/** A pip's outline: twelve points round a circle, for any face's plane. */
private val PIP_RING: List<Pair<Double, Double>> = List(12) { i -> val a = i * kotlin.math.PI / 6; cos(a) to sin(a) }

fun DrawScope.drawDie(stage: DiceStage, die: DieShot, c: NuColors) {
    val px = density
    fun screen(body: V3): Offset {
        val seen = stage.project(stage.toTable(die.seat, die.p + die.q.rotate(body)))
        return Offset(seen.x * px, seen.y * px)
    }
    val scale = (stage.arena(die.seat)?.scale ?: 40f)
    val edge = (scale * 0.028f).coerceIn(1f, 1.75f) * px
    for (face in 0 until 6) {
        val normal = stage.dirToTable(die.seat, die.q.rotate(DieFaces.NORMALS[face]))
        val centre = stage.toTable(die.seat, die.p + die.q.rotate(DieFaces.NORMALS[face] * 0.5))
        if (!stage.faces(centre, normal)) continue
        val outline = Path().apply {
            DieFaces.corners(face).forEachIndexed { i, b -> val o = screen(b); if (i == 0) moveTo(o.x, o.y) else lineTo(o.x, o.y) }
            close()
        }
        drawPath(outline, c.paper)
        shade(normal dot LIGHT, c)?.let { drawPath(outline, it) }
        // The pips, round on the face, drawn in its perspective.
        val (au, av) = DieFaces.axes(face)
        DieFaces.pips(die.label[face]).forEach { (u, v) ->
            val centrePip = DieFaces.pipAt(face, u, v)
            val pip = Path().apply {
                PIP_RING.forEachIndexed { i, (cu, sv) ->
                    val o = screen(centrePip + au * (cu * DieFaces.PIP_RADIUS) + av * (sv * DieFaces.PIP_RADIUS))
                    if (i == 0) moveTo(o.x, o.y) else lineTo(o.x, o.y)
                }
                close()
            }
            drawPath(pip, c.ink)
        }
        drawPath(outline, c.ink, style = Stroke(width = edge))
    }
}

/** Steps of ink over a face as it turns from the light: none on top, the faintest to the darkest down the sides. */
fun shade(lit: Double, c: NuColors): Color? = when {
    lit > 0.8 -> null
    lit > 0.45 -> c.ink06
    lit > 0.1 -> c.ink12
    else -> c.ink25
}

/**
 * Over the shared row: who has thrown what, and the winner's choice. The sums show once each seat's dice have come
 * to rest — the log has them at once, the table lets them land first.
 */
@Composable
private fun OpeningPanel(duels: Duels, s: DuelState, o: Opening, l: DuelLayout, playsBoth: Boolean, settled: List<Boolean>, resting: List<Slot>) {
    val chain = l[DuelSpot.Chain] ?: return
    val (left, w) = l.overTable(PANEL_W)
    val both = settled.all { it }
    val touch = LocalTouchFirst.current
    val key = if (LocalHardwareKeyboard.current) DeskShortcuts.chordFor(DeskAction.DUEL_ROLL)?.let(DeskShortcuts::kbd) else null
    // Over the shared row; where the table has room above it (a phone upright), there, off the dice's way.
    val above = l.spots.values.minOfOrNull { it.top } ?: 0f
    val top = if (above >= PANEL_ROOM) (above - PANEL_ROOM) / 2f + 4f else (chain.centerY - PANEL_H / 2f).coerceAtLeast(4f)
    // Under the dice (1.1.9, kai: "let the dice roll over the opening roll window instead of under it"): the dice's canvas
    // takes no press, so the panel's buttons still take every click where no die is. Where the dice come to rest, the
    // panel stands clear of them (kai, 2026-12-08: a die rested on "Go second"), at its measured height.
    val density = LocalDensity.current
    var height by remember { mutableFloatStateOf(PANEL_H) }
    val at = remember(resting, left, top, w, height, l.width, l.height) {
        ClearOf.place(Slot(left, top, w, height), resting, within = l.overTable(Float.MAX_VALUE).let { (from, room) -> Slot(from, 4f, room, l.height - 8f) })
    }
    Column(
        // Over the table on held paper, as the table's other windows (NEUE-UI §6.9): no frame.
        Modifier.zIndex(PANEL_Z).offset(at.left.dp, at.top.dp).width(w.dp)
            .onSizeChanged { height = with(density) { it.height.toDp().value } }
            .holdOver().padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Label(if (o.round > 1) "Opening roll · round ${o.round}" else "Opening roll", quiet = true)
        // The far seat above, the near seat below, as they sit.
        listOf(1 - l.bottom, l.bottom).filter { l.twoSided || it == l.bottom }.forEach { seat ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Words(DuelWords.seatName(s, seat), Modifier.width(110.dp), maxLines = 1)
                val dice = o.dice.getOrNull(seat).orEmpty()
                val words = when {
                    dice.isEmpty() -> "To throw"
                    !settled[seat] -> "Rolling…"
                    else -> "${dice[0]} + ${dice[1]} = ${dice.sum()}"
                }
                Label(words, quiet = dice.isEmpty() || !settled[seat])
            }
        }
        val w0 = o.winner
        when {
            w0 != null && both -> {
                Words("${DuelWords.seatName(s, w0)} wins the roll: first or second?", maxLines = 2)
                if (duels.mayRoll(w0, playsBoth)) {
                    // The one to press last on its line (§6.1): Go first.
                    Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Action("Go second", { duels.goFirst(w0, false) })
                        Action("Go first", { duels.goFirst(w0, true) }, primary = true)
                    }
                } else Words("${DuelWords.seatName(s, w0)} chooses.", quiet = true)
            }
            o.tied && both -> Words("A tie at ${o.sum(0)}: both throw again.")
            (0..1).any { o.waitsOn(it) && duels.mayRoll(it, playsBoth) } ->
                Words(HandWords.roll(touch, key), quiet = true)
        }
    }
}

private const val PANEL_W = 300f
private const val PANEL_H = 120f
/** The panel's room at its tallest: the room above the table it stands in instead of the shared row. */
private const val PANEL_ROOM = 170f
