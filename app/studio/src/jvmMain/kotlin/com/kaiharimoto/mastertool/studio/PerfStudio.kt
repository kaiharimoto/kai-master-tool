package com.kaiharimoto.mastertool.studio

import androidx.compose.runtime.Composer
import androidx.compose.runtime.CompositionTracer
import androidx.compose.runtime.InternalComposeTracingApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.motion.ZenPhase
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.kit.Ambient
import jdk.jfr.Configuration
import jdk.jfr.Recording
import kotlinx.coroutines.delay
import java.io.File
import java.util.Locale

/**
 * The studio's performance measures for Part 2 of the performance work (`docs/PERFORMANCE.md` §2): `--perf=zen`, `--perf=pointer`,
 * `--perf=open`, `--perf=inspector`, `--perf=settings`, `--perf=thumb`. Each writes `<name>.perf.txt` (and a JFR recording where it says so) beside the picture. Measuring only: in
 * nothing shipped, and a run's numbers are software Skia's on the machine it ran on.
 */
internal object PerfStudio {
    /** Counts the composable functions run (recomposed or composed afresh), by name, while [on]. */
    @OptIn(InternalComposeTracingApi::class)
    private object Recompositions : CompositionTracer {
        @Volatile var on = false
        val byName = HashMap<String, Int>()
        var total = 0
        /** Nanoseconds spent inside the outermost composable calls: the composition's own time. */
        var composingNanos = 0L
        private var depth = 0
        private var since = 0L

        override fun isTraceInProgress(): Boolean = on

        /** By the innermost enclosing composable whose name [section] matches (Settings' sections), while [on]. */
        val bySection = HashMap<String, Int>()
        var section: Regex? = null
        private val stack = ArrayList<String>()

        override fun traceEventStart(key: Int, dirty1: Int, dirty2: Int, info: String) {
            if (depth++ == 0) since = System.nanoTime()
            total++
            // "com.kaiharimoto.neue.builder.DeckColumn (DeckColumn.kt:250)" -> the function and its file.
            val fn = info.substringBefore(" (").substringAfterLast('.')
            byName.merge(fn + " " + info.substringAfter(" (", "").substringBefore(":"), 1, Int::plus)
            section?.let { r ->
                // who runs the effects and animations: the nearest caller that is not Compose's own
                if (fn in OWNED) {
                    val owner = stack.lastOrNull { it !in OWNED && it.first().isUpperCase() && it !in COMPOSE } ?: "?"
                    byOwner.merge("$fn in $owner", 1, Int::plus)
                }
                stack += fn
                val owner = stack.lastOrNull { r.matches(it) } ?: "(outside a section)"
                bySection.merge(owner, 1, Int::plus)
            }
        }

        val byOwner = HashMap<String, Int>()
        private val OWNED = setOf("LaunchedEffect", "SideEffect", "DisposableEffect", "animateColorAsState", "animateValueAsState", "animateFloatAsState", "rememberUpdatedState")
        private val COMPOSE = setOf("Box", "Row", "Column", "Layout", "BasicText", "Text", "Canvas", "Spacer", "ReusableComposeNode", "ComposeNode")

        override fun traceEventEnd() {
            if (depth > 0 && --depth == 0) composingNanos += System.nanoTime() - since
            if (section != null && stack.isNotEmpty()) stack.removeAt(stack.size - 1)
        }

        fun install() = Composer.setTracer(this)

        fun reset() { byName.clear(); bySection.clear(); byOwner.clear(); stack.clear(); total = 0; composingNanos = 0L; depth = 0 }
    }

    private class Lines(val name: String, val out: File) {
        val lines = ArrayList<String>()
        fun add(s: String) { lines += s; println("[neue-studio] perf $s") }
        fun write() = File(out, "$name.perf.txt").writeText(lines.joinToString("\n") + "\n")
    }

    private fun ms(x: Double) = String.format(Locale.ROOT, "%.1f", x)

    private fun stats(xs: List<Double>): String {
        if (xs.isEmpty()) return "none"
        val s = xs.sorted()
        return "median ${ms(s[s.size / 2])} ms, p95 ${ms(s[(s.size * 95 / 100).coerceAtMost(s.size - 1)])} ms, worst ${ms(s.last())} ms, n ${s.size}"
    }

    /** Frames the scene asks for over [millis] of real time, drawn only when it asks, as a window would (NeueStudio's rest measure). */
    private suspend fun asked(scene: ImageComposeScene, clock: FrameClock, millis: Long): Pair<Int, Double> {
        var frames = 0
        val started = System.nanoTime()
        val until = started + millis * 1_000_000
        while (System.nanoTime() < until) {
            if (scene.hasInvalidations() && (FrameAskers.wantsFrame(scene) ?: true)) {
                clock.timed()
                frames++
            } else {
                delay(2)
            }
        }
        return frames to frames * 1e9 / (System.nanoTime() - started)
    }

    private fun recording(): Recording = Recording(Configuration.getConfiguration("profile")).apply { start() }

    private fun Recording.save(to: File) {
        stop()
        dump(to.toPath())
        close()
    }

    suspend fun run(kind: String, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, width: Int, height: Int, out: File, name: String, rounds: Int = 20) {
        Recompositions.install()
        val l = Lines("$name-$kind", out)
        when (kind) {
            "zen" -> zen(l, scene, clock, h)
            "pointer" -> pointer(l, scene, clock, h, width, height, out, name)
            "open" -> open(l, scene, clock, h)
            "hand" -> hand(l, scene, clock, width, height)
            "inspector" -> inspector(l, scene, clock, h, out, name, rounds)
            "settings" -> settings(l, scene, clock, h)
            "thumb" -> thumb(l, scene, clock, h, width, height)
            else -> l.add("unknown --perf=$kind")
        }
        l.write()
    }

    // ---- 0. a hand on any page ----------------------------------------------------------------------------------------

    /**
     * What a hand does on the page as it stands, for the Rust rewrite's `weak_machine.rs` (`what_is_slowest_on_each_page`), whose
     * places and turns these are: the pointer moved over it and the wheel turned, or on an upright window a finger drawn along it.
     */
    private suspend fun hand(l: Lines, scene: ImageComposeScene, clock: FrameClock, width: Int, height: Int) {
        // Every frame is a picture of the whole window that only a collection lets go of: at 3840 by 2160, 33 MB. Collected apart
        // from what is timed, or sixty of them fill the machine.
        var drawn = 0
        fun took(): Double = (clock.timed() / 1e6).also { if (++drawn % 12 == 0) System.gc() }
        repeat(60) { took() }
        fun at(x: Double, y: Double) = Offset((width * x).toFloat(), (height * y).toFloat())
        fun middle(xs: List<Double>) = xs.sorted().getOrElse(xs.size / 2) { 0.0 }
        val again = middle(List(10) { took() })
        val moves = ArrayList<Double>()
        val lists = ArrayList<Double>()
        // A frame for what was done, where one is asked for: a window draws no other.
        fun frame(into: MutableList<Double>) {
            if (scene.hasInvalidations()) into += took()
        }
        if (height > width) {
            for (x in listOf(0.2, 0.5, 0.8)) {
                val list = ArrayList<Double>()
                scene.sendPointerEvent(PointerEventType.Press, at(x, 0.75), type = androidx.compose.ui.input.pointer.PointerType.Touch)
                took()
                for (i in 1..13) {
                    scene.sendPointerEvent(PointerEventType.Move, at(x, 0.75 - i * 0.02), type = androidx.compose.ui.input.pointer.PointerType.Touch)
                    if (i > 2) frame(list) else took()
                }
                scene.sendPointerEvent(PointerEventType.Release, at(x, 0.49), type = androidx.compose.ui.input.pointer.PointerType.Touch)
                repeat(60) { took() }
                if (list.size > 6) lists += middle(list)
            }
        } else {
            for (i in 0 until 40) {
                scene.sendPointerEvent(PointerEventType.Move, at(0.05 + 0.0225 * i, 0.25 + 0.012 * i))
                frame(moves)
            }
            for (x in listOf(0.1, 0.3, 0.5, 0.7, 0.9)) {
                scene.sendPointerEvent(PointerEventType.Move, at(x, 0.55))
                repeat(3) { took() }
                val list = ArrayList<Double>()
                for (i in 0 until 8) {
                    scene.sendPointerEvent(PointerEventType.Scroll, at(x, 0.55), scrollDelta = Offset(0f, if (i % 4 < 2) 1f else -1f))
                    frame(list)
                }
                if (list.size > 3) lists += middle(list)
            }
        }
        val sorted = moves.sorted()
        l.add(
            "hand again ${ms(again)} moves ${ms(sorted.getOrElse(sorted.size * 9 / 10) { 0.0 })} middle ${ms(middle(moves))} " +
                "lists ${ms(lists.maxOrNull() ?: 0.0)}",
        )
    }

    // ---- 0b. a thumb on a phone ---------------------------------------------------------------------------------------

    /**
     * What a thumb feels on an upright phone, beside the Rust app's (`neue-host`'s `slow` example, `docs/release/SLOW.md`): the pool's first scroll, a
     * card opened large, each of the tabs' pages, and a deck opened. The first time and the least of five more, since this
     * machine's code is made as it runs.
     */
    private suspend fun thumb(l: Lines, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, width: Int, height: Int) {
        Ambient.restNow()
        settle(scene, clock)
        val touch = androidx.compose.ui.input.pointer.PointerType.Touch
        for (round in 1..3) {
            val list = ArrayList<Double>()
            scene.sendPointerEvent(PointerEventType.Press, Offset(width * 0.5f, height * 0.85f), type = touch)
            clock.timed()
            for (i in 1..30) {
                scene.sendPointerEvent(PointerEventType.Move, Offset(width * 0.5f, height * (0.85f - i * 0.01f)), type = touch)
                list += clock.timed() / 1e6
            }
            scene.sendPointerEvent(PointerEventType.Release, Offset(width * 0.5f, height * 0.55f), type = touch)
            val s = list.sorted()
            l.add("pool scroll $round: middle ${ms(s[15])} p95 ${ms(s[28])} most ${ms(s[29])}")
            settle(scene, clock)
        }
        suspend fun timed(what: String, there: suspend () -> Boolean = { true }, back: () -> Unit, does: () -> Unit) {
            val firsts = ArrayList<Double>()
            repeat(6) {
                val t0 = System.nanoTime()
                does()
                clock.timed()
                while (!there()) { delay(1); clock.timed() }
                firsts += (System.nanoTime() - t0) / 1e6
                settle(scene, clock)
                back()
                settle(scene, clock)
                System.gc()
            }
            l.add("$what: first ${ms(firsts[0])}, then the least ${ms(firsts.drop(1).min())}, middle ${ms(firsts.drop(1).sorted()[2])}")
        }
        for (p in listOf(Page.DECKS, Page.SIDING, Page.FORMAT, Page.PREP, Page.SHOOTOUT, Page.SETTINGS)) {
            timed("page ${p.title}", back = { h.neue.page = Page.BUILDER }) { h.neue.page = p }
        }
        val from = h.builder.deckId
        val ids = h.deps.deckRepository.all().map { it.entry.id }.filter { it != from }
        var at = 0
        for (from in listOf(Page.DECKS, Page.BUILDER)) {
            h.neue.page = from
            settle(scene, clock)
            var id = ""
            timed("a deck opened from ${from.title}", { h.builder.deckId == id }, { h.neue.page = from }) { id = ids[at++ % ids.size]; h.openDeck(id) }
        }
        val card = h.builder.deck.main.first()
        timed("a card large", back = { h.neue.viewing = null }) { h.neue.viewing = Viewing(h.builder.index.byId(card) ?: error("no card"), DeckSection.MAIN, 0) }
    }

    // ---- 1. zen -----------------------------------------------------------------------------------------------------------

    private suspend fun zen(l: Lines, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders) {
        h.neue.immersive = true
        clock.run(90)
        Ambient.input()
        // The builder in immersive mode, before zen: what a repaint costs and whether it asks for frames at rest.
        val plain = List(40) { clock.timed() / 1e6 }
        Ambient.restNow()
        clock.run(30)
        val (plainFrames, plainFps) = asked(scene, clock, 3_000)
        l.add("immersive builder, not zen: repaint ${stats(plain)}; at rest $plainFrames frames in 3 s (${ms(plainFps)} a second)")

        Ambient.input()
        h.neue.zen = ZenPhase.DEEP
        // The fades: 2.6 s in at most, a frame each 16 ms of the scene's clock.
        clock.run(200)
        l.add("zen deep: amount ${h.zen.deep}, quiet ${h.zen.quiet}, floating time ${ms(h.zen.time.toDouble())} s")
        l.add("zen deep waiters: ${FrameAskers.of(scene).ifEmpty { listOf("none") }}")
        Recompositions.reset(); Recompositions.on = true
        val deep = List(60) { clock.timed() / 1e6 }
        Recompositions.on = false
        l.add("zen deep: repaint ${stats(deep)}; composables run in 60 frames: ${Recompositions.total}")
        Recompositions.byName.entries.sortedByDescending { it.value }.take(12).forEach { (n, c) -> l.add("  zen deep recomposed $n ×$c") }
        val (awakeFrames, awakeFps) = asked(scene, clock, 3_000)
        l.add("zen deep, awake: $awakeFrames frames in 3 s (${ms(awakeFps)} a second, each one drawn as soon as asked)")
        Ambient.restNow()
        val (restFrames, restFps) = asked(scene, clock, 3_000)
        l.add("zen deep, Ambient at rest (no input for a minute, or the window unfocused): $restFrames frames in 3 s (${ms(restFps)} a second)")
        Ambient.gone()
        val (goneFrames, goneFps) = asked(scene, clock, 3_000)
        l.add("zen deep, Ambient away (minimised): $goneFrames frames in 3 s (${ms(goneFps)} a second); waiters ${FrameAskers.of(scene)}")
        Ambient.input()
        // Away (ten minutes idle, minimised, locked), then input: the float holds, then floats on from where it was.
        Ambient.gone()
        clock.run(5)
        val heldAt = h.zen.time
        clock.run(30)
        val stillAt = h.zen.time
        Ambient.input()
        clock.run(30)
        l.add("zen deep, the float's clock: ${ms(heldAt.toDouble())} s when away began, ${ms(stillAt.toDouble())} s after 30 frames away, " +
            "${ms(h.zen.time.toDouble())} s after 30 frames back")
        // What a frame of zen changes: the float's clock is read in each card's layer and in the shadows' draw.
        val shadowsOff = h.zen.deep
        l.add("zen deep: the float's clock advances while deep > 0 ($shadowsOff); nothing in ZenClockwork reads focus, Ambient or time since input")
    }

    // ---- 2. the pointer ---------------------------------------------------------------------------------------------------

    private class Sweep(val label: String, val from: Offset, val to: Offset)

    private suspend fun pointer(l: Lines, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, width: Int, height: Int, out: File, name: String) {
        clock.run(60)
        val w = width.toFloat()
        val ht = height.toFloat()
        // A still frame with nothing changed: what a repaint costs when only Compose is asked to draw again.
        val still = List(30) { clock.timed() / 1e6 }
        l.add("builder, a repaint with nothing changed: ${stats(still)}")
        val deckCard = h.drag.boxOf(DeckSection.MAIN, 3)
        val deckLast = h.drag.boxOf(DeckSection.MAIN, (h.builder.deck[DeckSection.MAIN].size - 1).coerceAtLeast(0))
        l.add("deck card 3 at $deckCard; last at $deckLast; window ${width}x$height")
        val sweeps = buildList {
            // Across the main deck's first row of cards, left to right.
            if (deckCard != null) add(Sweep("across the deck", Offset(deckCard.left - deckCard.width * 3, deckCard.center.y), Offset(deckCard.right + deckCard.width * 5, deckCard.center.y)))
            // Down the pool's results.
            add(Sweep("down the pool", Offset(w * 0.08f, ht * 0.25f), Offset(w * 0.08f, ht * 0.85f)))
            // Along the top bar's empty middle.
            add(Sweep("along the bar", Offset(w * 0.40f, 20f), Offset(w * 0.60f, 20f)))
            // Over the paper under the deck: no target.
            if (deckLast != null) add(Sweep("paper under the deck", Offset(deckLast.left, (deckLast.bottom + 12f).coerceAtMost(ht - 4f)), Offset(deckLast.left + deckLast.width * 4, (deckLast.bottom + 12f).coerceAtMost(ht - 4f))))
        }
        val rec = recording()
        for (s in sweeps) {
            scene.sendPointerEvent(PointerEventType.Move, s.from)
            clock.run(10)
            Recompositions.reset(); Recompositions.on = true
            val times = ArrayList<Double>()
            val per = ArrayList<Int>()
            val n = 120
            for (k in 1..n) {
                val before = Recompositions.total
                scene.sendPointerEvent(PointerEventType.Move, s.from + (s.to - s.from) * (k / n.toFloat()))
                times += clock.timed() / 1e6
                per += Recompositions.total - before
            }
            Recompositions.on = false
            l.add("move ${s.label}: frame ${stats(times)}; composables run a move: mean ${ms(per.average())}, most ${per.max()}")
            Recompositions.byName.entries.sortedByDescending { it.value }.take(15).forEach { (nm, c) -> l.add("  ${s.label}: $nm ×$c") }
            clock.run(20)
            // The same path back, Compose's own work only (no raster): what a pointer move costs before Skia draws a pixel.
            composeOnlySweep(l, scene, clock, s.label, s.to, s.from, null)
        }
        // A card carried across the deck: pressed, dragged over the other cards, let go where it was taken (undone).
        if (deckCard != null) {
            val primary = PointerButtons(isPrimaryPressed = true)
            val from = deckCard.center
            val to = Offset(deckCard.center.x + deckCard.width * 4, deckCard.center.y + deckCard.height * 1.2f)
            scene.sendPointerEvent(PointerEventType.Move, from)
            clock.run(4)
            scene.sendPointerEvent(PointerEventType.Press, from, buttons = primary, button = PointerButton.Primary)
            clock.run(2)
            Recompositions.reset(); Recompositions.on = true
            val times = ArrayList<Double>()
            val per = ArrayList<Int>()
            val n = 120
            for (k in 1..n) {
                val before = Recompositions.total
                val f = k / n.toFloat()
                // There and back, so the card passes over its neighbours twice.
                val g = if (f < 0.5f) f * 2 else (1 - f) * 2
                scene.sendPointerEvent(PointerEventType.Move, from + (to - from) * g, buttons = primary)
                times += clock.timed() / 1e6
                per += Recompositions.total - before
            }
            Recompositions.on = false
            l.add("carry a card: held ${h.drag.held?.card?.name}; frame ${stats(times)}; composables run a move: mean ${ms(per.average())}, most ${per.max()}")
            Recompositions.byName.entries.sortedByDescending { it.value }.take(15).forEach { (nm, c) -> l.add("  carry: $nm ×$c") }
            // There and back again, Compose's own work only.
            composeOnlySweep(l, scene, clock, "carry", from, to, primary, thereAndBack = true)
            scene.sendPointerEvent(PointerEventType.Release, from, buttons = PointerButtons(), button = PointerButton.Primary)
            clock.run(30)
            if (h.builder.dirty) h.builder.undo()
            h.neue.viewing = null
            clock.run(10)
        }
        rec.save(File(out, "$name-pointer.jfr"))
    }

    /**
     * [n] moves from [from] to [to] (there and back when [thereAndBack]), each frame Compose's work alone (FrameClock.composeOnly):
     * the whole of it, the composition's share, and the frames that recomposed most beside the rest.
     */
    private suspend fun composeOnlySweep(l: Lines, scene: ImageComposeScene, clock: FrameClock, label: String, from: Offset, to: Offset, buttons: PointerButtons?, thereAndBack: Boolean = false, n: Int = 120) {
        val whole = ArrayList<Double>()
        val composing = ArrayList<Double>()
        val runs = ArrayList<Int>()
        // What the heavy moves ran, by name, summed over them.
        val heavyNames = HashMap<String, Int>()
        Recompositions.reset(); Recompositions.on = true
        for (k in 1..n) {
            val before = HashMap(Recompositions.byName)
            val f = k / n.toFloat()
            val g = if (!thereAndBack) f else if (f < 0.5f) f * 2 else (1 - f) * 2
            val c0 = Recompositions.composingNanos
            val r0 = Recompositions.total
            if (buttons != null) scene.sendPointerEvent(PointerEventType.Move, from + (to - from) * g, buttons = buttons)
            else scene.sendPointerEvent(PointerEventType.Move, from + (to - from) * g)
            whole += clock.composeOnly() / 1e6
            composing += (Recompositions.composingNanos - c0) / 1e6
            runs += Recompositions.total - r0
            if (Recompositions.total - r0 >= 200) Recompositions.byName.forEach { (nm, c) -> val d = c - (before[nm] ?: 0); if (d > 0) heavyNames.merge(nm, d, Int::plus) }
        }
        Recompositions.on = false
        val heavy = runs.indices.filter { runs[it] >= 200 }
        val light = runs.indices.filter { runs[it] < 200 }
        l.add("$label, Compose only: ${stats(whole)}; composition alone ${stats(composing)}")
        if (heavy.isNotEmpty()) {
            l.add("$label, Compose only, the ${heavy.size} moves that ran 200+ composables (mean ${heavy.map { runs[it] }.average().toInt()}): ${stats(heavy.map { whole[it] })}; " +
                "composition ${stats(heavy.map { composing[it] })}; the other ${light.size}: ${stats(light.map { whole[it] })}")
            heavyNames.entries.sortedByDescending { it.value }.take(25).forEach { (nm, c) -> l.add("  $label heavy: $nm ×${c / heavy.size} a move") }
        }
    }

    /**
     * The carry's guard (F1, `tools/budgets.json`'s `carryMost`): a card pressed and carried across the main deck's cells and
     * back, Compose's own work only (no raster), the composables run each move counted; let go where it was taken and undone.
     * Returns the most any one move ran and the mean, or null with no deck to carry across; the pickup is counted apart
     * ([pickup]). Before F1 a move into a new cell recomposed every card in the deck, up to 2,628 composables.
     */
    /** The composables the last [carryComposables]'s pickup ran: the card lifting, once a carry. */
    var pickup = 0
        private set

    suspend fun carryComposables(scene: ImageComposeScene, clock: FrameClock, h: NeueHolders): Pair<Int, Double>? {
        Recompositions.install()
        val deckCard = h.drag.boxOf(DeckSection.MAIN, 3) ?: return null
        val primary = PointerButtons(isPrimaryPressed = true)
        val from = deckCard.center
        val to = Offset(deckCard.center.x + deckCard.width * 4, deckCard.center.y + deckCard.height * 1.2f)
        scene.sendPointerEvent(PointerEventType.Move, from)
        clock.run(4)
        scene.sendPointerEvent(PointerEventType.Press, from, buttons = primary, button = PointerButton.Primary)
        clock.run(2)
        // The pickup apart (the card lifts and the deck learns it is carried: once a carry, not a move's cost): a fifth of a
        // card's width, past the touch slop, and a few frames for it to settle.
        Recompositions.reset(); Recompositions.on = true
        scene.sendPointerEvent(PointerEventType.Move, from + Offset(deckCard.width * .2f, 0f), buttons = primary)
        clock.composeOnly()
        Recompositions.on = false
        pickup = Recompositions.total
        clock.run(4)
        val per = ArrayList<Int>()
        Recompositions.reset(); Recompositions.on = true
        val n = 80
        for (k in 1..n) {
            val f = k / n.toFloat()
            val g = if (f < 0.5f) f * 2 else (1 - f) * 2
            val before = Recompositions.total
            scene.sendPointerEvent(PointerEventType.Move, from + (to - from) * g, buttons = primary)
            clock.composeOnly()
            per += Recompositions.total - before
        }
        Recompositions.on = false
        scene.sendPointerEvent(PointerEventType.Release, from, buttons = PointerButtons(), button = PointerButton.Primary)
        clock.run(30)
        if (h.builder.dirty) h.builder.undo()
        h.neue.viewing = null
        clock.run(10)
        val sorted = per.sorted()
        p90 = sorted[(sorted.size * 9) / 10]
        big = per.count { it > 500 }
        return per.max() to per.average()
    }

    /** The last [carryComposables]'s 90th percentile of composables a move, and how many moves ran more than 500. */
    var p90 = 0
        private set
    var big = 0
        private set

    // ---- 2b. the inspector (F2) --------------------------------------------------------------------------------------------

    /**
     * The inspector shown a new card again and again, as a hover across the deck shows one (`neue.hovered`): Compose's own work
     * for each new card (composition, layout, the draw recorded; no raster), the composables it ran and what by name, the same
     * card again for the floor, and a JFR recording of the whole for where the time goes.
     */
    private suspend fun inspector(l: Lines, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, out: File, name: String, rounds: Int) {
        val byId = h.builder.index
        val cards = h.builder.deck.main.distinct().mapNotNull { byId.byId(it) }.take(12)
        l.add("inspector: ${cards.size} cards of the deck, shown in turn")
        repeat(3) { cards.forEach { c -> h.neue.hovered = c; clock.composeOnly() } } // warm: every card's text laid out once
        val whole = ArrayList<Double>()
        val composing = ArrayList<Double>()
        val runs = ArrayList<Int>()
        val names = HashMap<String, Int>()
        val rec = recording()
        Recompositions.reset(); Recompositions.on = true
        repeat(rounds) {
            for (c in cards) {
                val c0 = Recompositions.composingNanos
                val r0 = Recompositions.total
                val before = HashMap(Recompositions.byName)
                h.neue.hovered = c
                whole += clock.composeOnly() / 1e6
                composing += (Recompositions.composingNanos - c0) / 1e6
                runs += Recompositions.total - r0
                Recompositions.byName.forEach { (nm, k) -> val d = k - (before[nm] ?: 0); if (d > 0) names.merge(nm, d, Int::plus) }
            }
        }
        Recompositions.on = false
        rec.save(File(out, "$name-inspector.jfr"))
        l.add("a new card in the inspector, Compose only: ${stats(whole)}; composition alone ${stats(composing)}; composables a card: mean ${runs.average().toInt()}, most ${runs.max()}")
        names.entries.sortedByDescending { it.value }.take(30).forEach { (nm, k) -> l.add("  a new card: $nm ×${k / runs.size} a card") }
        // The floor: the same card again changes nothing.
        val same = ArrayList<Double>()
        repeat(60) { h.neue.hovered = cards.first(); same += clock.composeOnly() / 1e6 }
        l.add("the same card again, Compose only: ${stats(same)}")
        h.neue.hovered = null
        clock.composeOnly()
    }

    // ---- 4b. Settings, the slowest page to open ---------------------------------------------------------------------------

    /** Settings opened [n] times: its first frame and composables, and what it composes by name (where the 6,748 are). */
    private suspend fun settings(l: Lines, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders) {
        Ambient.restNow()
        clock.run(30)
        // Each composable counted against the innermost section it sits in (the `…Section` functions, and SettingsPage's own
        // columns under "SettingsPage").
        Recompositions.section = Regex(""".*Section|SettingsPage""")
        repeat(3) { round ->
            h.neue.page = Page.SETTINGS
            Recompositions.reset(); Recompositions.on = true
            val (first, frames, total) = settle(scene, clock)
            Recompositions.on = false
            l.add("open Settings (${if (round == 0) "first" else "again"}): first frame ${ms(first)} ms, composition ${ms(Recompositions.composingNanos / 1e6)} ms, ${Recompositions.total} composables; settled after $frames frames, ${ms(total)} ms")
            if (round == 0) Recompositions.bySection.entries.sortedByDescending { it.value }.forEach { (nm, k) -> l.add("  by section: $nm ×$k") }
            if (round == 0) Recompositions.byOwner.entries.sortedByDescending { it.value }.take(30).forEach { (nm, k) -> l.add("  run by: $nm ×$k") }
            if (round == 0) Recompositions.byName.entries.sortedByDescending { it.value }.take(40).forEach { (nm, k) -> l.add("  Settings composes: $nm ×$k") }
            h.neue.page = Page.BUILDER
            settle(scene, clock)
        }
        Recompositions.section = null
    }

    // ---- 4. opening things ------------------------------------------------------------------------------------------------

    /** Frames until the scene stops asking (at most [cap]): the first frame's time, the frames, and the whole time. */
    private suspend fun settle(scene: ImageComposeScene, clock: FrameClock, cap: Int = 240): Triple<Double, Int, Double> {
        val t0 = System.nanoTime()
        val first = clock.timed() / 1e6
        var frames = 1
        var quiet = 0
        while (frames < cap && quiet < 3) {
            if (scene.hasInvalidations() && (FrameAskers.wantsFrame(scene) ?: true)) { clock.timed(); frames++; quiet = 0 } else { quiet++; delay(16) }
        }
        return Triple(first, frames, (System.nanoTime() - t0) / 1e6)
    }

    private suspend fun open(l: Lines, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders) {
        Ambient.restNow()
        clock.run(30)
        val pages = listOf(Page.DECKS, Page.SIDING, Page.FORMAT, Page.PREP, Page.PRESENT, Page.DUEL, Page.WORLD, Page.SHOOTOUT, Page.MAPPER, Page.SETTINGS)
        for (round in listOf("first", "again")) {
            for (p in pages) {
                h.neue.page = p
                Recompositions.reset(); Recompositions.on = true
                val (first, frames, total) = settle(scene, clock)
                Recompositions.on = false
                l.add("open ${p.title} ($round): first frame ${ms(first)} ms, ${Recompositions.total} composables; settled after $frames frames, ${ms(total)} ms")
                h.neue.page = Page.BUILDER
                settle(scene, clock)
            }
        }
        // The pool's first search, and a second: from the key to the results on screen.
        for (q in listOf("dragon", "ash blossom", "light and darkness")) {
            val before = h.builder.results
            val t0 = System.nanoTime()
            h.builder.onQueryChange(q)
            var frames = 0
            while (h.builder.results === before && frames < 2_000) { clock.timed(); frames++; delay(1) }
            val found = (System.nanoTime() - t0) / 1e6
            val (first, _, _) = settle(scene, clock)
            l.add("search \"$q\": results after ${ms(found)} ms (the debounce included), ${h.builder.results.size} shown; the next frame ${ms(first)} ms")
        }
        h.builder.onQueryChange("")
        settle(scene, clock)
    }
}
