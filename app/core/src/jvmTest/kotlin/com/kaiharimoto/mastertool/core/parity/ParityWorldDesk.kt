package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.RunRecord
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.BrowserTabs
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.mastertool.core.world.desk.DeskArea
import com.kaiharimoto.mastertool.core.world.desk.DeskCodec
import com.kaiharimoto.mastertool.core.world.desk.DeskGrid
import com.kaiharimoto.mastertool.core.world.desk.DeskOp
import com.kaiharimoto.mastertool.core.world.desk.DeskPlacer
import com.kaiharimoto.mastertool.core.world.desk.DeskPoint
import com.kaiharimoto.mastertool.core.world.desk.DeskRect
import com.kaiharimoto.mastertool.core.world.desk.DeskSize
import com.kaiharimoto.mastertool.core.world.desk.DeskTidy
import com.kaiharimoto.mastertool.core.world.desk.IconCell
import com.kaiharimoto.mastertool.core.world.desk.Edge
import com.kaiharimoto.mastertool.core.world.desk.FocusArrival
import com.kaiharimoto.mastertool.core.world.desk.FocusDecision
import com.kaiharimoto.mastertool.core.world.desk.FocusPolicy
import com.kaiharimoto.mastertool.core.world.desk.Frame
import com.kaiharimoto.mastertool.core.world.desk.NoticeKind
import com.kaiharimoto.mastertool.core.world.desk.PageLead
import com.kaiharimoto.mastertool.core.world.desk.PersonState
import com.kaiharimoto.mastertool.core.world.desk.Snap
import com.kaiharimoto.mastertool.core.world.desk.SnapZones
import com.kaiharimoto.mastertool.core.world.desk.TabStrip
import com.kaiharimoto.mastertool.core.world.desk.TabTitles
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.mastertool.core.world.desk.WorldHome
import com.kaiharimoto.mastertool.core.world.desk.WorldNotices
import com.kaiharimoto.mastertool.core.world.WorldPaths
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.hypot

/*
 * R7.6a, the World's desktop: `core/world/desk` but for Ai's avatar, which is ParityWorldAvatar's.
 *
 * Every number stands in words, a decimal as Kotlin writes it, which reads back as the same. What is done to a value is
 * written in the case, a step a list of words, and done here from those words as the runner does it. A long run is held
 * by the digest of what stood after each step, and whole at its end.
 */
internal object ParityWorldDesk {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("world-geometry", "com.kaiharimoto.mastertool.core.world.desk: DeskPoint, DeskRect, DeskArea, DeskPlacer, DeskGrid, SnapZones; kotlin.math.hypot", geometry()),
        ParityLane("world-desk", "com.kaiharimoto.mastertool.core.world.desk: Desk.step (DeskReducer), DeskTidy, DeskCodec, AppRef, BuiltInApp", desks()),
        ParityLane("world-focus", "com.kaiharimoto.mastertool.core.world.desk: FocusPolicy, PersonState.busy", focus()),
        ParityLane("world-tabs", "com.kaiharimoto.mastertool.core.world.desk: BrowserTabs, TabStrip, TabTitles", tabs()),
        ParityLane("world-address", "com.kaiharimoto.mastertool.core.world.desk.WorldAddress; core.world.WorldPaths", addresses()),
        ParityLane("world-notices", "com.kaiharimoto.mastertool.core.world.desk.WorldNotices", notices()),
        ParityLane("world-home", "com.kaiharimoto.mastertool.core.world.desk: WorldHome, PageLead", home()),
    ))

    internal fun words(xs: Collection<Any?>): JsonArray = JsonArray(xs.map { JsonPrimitive("$it") })
    internal fun steps(xs: List<List<Any?>>): JsonArray = JsonArray(xs.map(::words))
    internal fun case(name: String, op: String, vararg input: Pair<String, JsonElement>, expect: JsonElement) =
        ParityCase(name, JsonObject(linkedMapOf<String, JsonElement>("op" to JsonPrimitive(op)) + input), expect)
    internal fun tried(f: () -> Any?): String = try { "${f()}" } catch (e: IllegalArgumentException) { "threw" }
    internal fun sha(t: String) = ParityJson.sha256(t.encodeToByteArray()).take(16)
    private fun opt(s: Any?): String? = "$s".takeIf { it != "-" }

    /** A number of a kind a window meets: whole, a fraction with no end, now and then far off. */
    internal fun number(r: SplitMix, most: Int): Double = when (r.below(5)) {
        0, 1 -> r.below(most).toDouble()
        2 -> r.below(most * 7) / 7.0
        3 -> -r.below(most) / 3.0
        else -> r.below(most) + r.below(1000) / 1000.0
    }

    private fun rect(ws: List<String>) = DeskRect(ws[0].toDouble(), ws[1].toDouble(), ws[2].toDouble(), ws[3].toDouble())
    private fun area(ws: List<String>) = DeskArea(rect(ws), ws[4].toDouble())
    internal val areas = listOf(
        listOf("0.0", "0.0", "1366.0", "676.0", "120.0"), listOf("0.0", "48.0", "1920.0", "988.0", "208.0"), listOf("0.0", "36.57142857142857", "1097.142857142857", "550.3", "112.0"),
        listOf("0.0", "0.0", "360.0", "640.0", "0.0"), listOf("12.5", "48.0", "3840.0", "2068.0", "500.0"), listOf("0.0", "0.0", "300.0", "180.0", "400.0"),
    )

    // ---- world-geometry -----------------------------------------------------------------------------------------------

    private fun geometry(): List<ParityCase> = buildList {
        val r = SplitMix(7_601)
        val pairs = listOf(0.0 to 0.0, 3.0 to 4.0, -5.0 to 12.0, 1e-9 to 1.0, 1.0 to 1e20, 1e200 to 1e200, 3e300 to 4e300, 1e-170 to 2e-170, 0.1 to 0.1, 1.5 to 1.4999999, 1e155 to 3.0, 2.0 to 1.0, Double.POSITIVE_INFINITY to 1.0, Double.NaN to Double.NEGATIVE_INFINITY, Double.NaN to 1.0, 2.0 to Double.NaN, 1e300 to 0.0, 1e-200 to 0.0, 1e-310 to 3e-310, 4e-310 to 1e-312, 5e-324 to 5e-324, 0.0 to 1e-310, 1e-300 to 1e-305, 1.0 to 8.673617379884035e-19, 1.0 to 1e-18, 1e150 to 1e150, 1e160 to 1e155) + List(600) { number(r, 4000) / (1 + r.below(9)) to number(r, 4000) / (1 + r.below(9)) }
        add(case("the length of a line", "hypot", "pairs" to steps(pairs.map { listOf(it.first, it.second) }), expect = words(pairs.map { hypot(it.first, it.second) })))
        val flat = listOf(listOf("0.0", "0.0", "100.0", "0.0"), listOf("0.0", "0.0", "0.0", "100.0"), listOf("5.0", "5.0", "-1.0", "9.0"), listOf("0.0", "0.0", "50.0", "20.0"))
        add(case("a desktop with no room", "flat", "of" to steps(flat), expect = words(flat.map { "${DeskArea(rect(it)).frame(DeskRect(10.0, 10.0, 20.0, 5.0))} ${tried { DeskArea(rect(it), 9.0).work }}" })))
        for ((i, a) in areas.withIndex()) {
            val at = area(a)
            val rects = List(40) { listOf("${number(r, 1500)}", "${number(r, 900)}", "${number(r, 1600)}", "${number(r, 1000)}") } + listOf(a.take(4), listOf("0.1", "0.1", "5000.0", "5000.0"), listOf("-3.0", "9999.0", "1.0", "1.0"))
            add(case("rectangles on area ${i + 1}", "rects", "area" to words(a), "rects" to steps(rects), expect = JsonArray(rects.map { ws ->
                val x = rect(ws)
                words(listOf(tried { x.inside(at.full) }, tried { x.inside(at.full, DeskPlacer.MIN) }, tried { at.work }, at.frame(x), at.rect(Frame(ws[0].toDouble() / 1000, 0.25, ws[2].toDouble() / 1600, 0.3)), x.right, x.bottom, x.center, x.moved(3.5, -2.25), x.contains(DeskPoint(100.0, 50.0)), x.contains(DeskPoint(x.x, x.y)), x.contains(DeskPoint(x.right, x.bottom))))
            })))
            val edges = listOf(at.full.x, at.full.x + 8, at.full.x + 8.01, at.full.x + 100, at.full.right - 8.01, at.full.right - 8, at.full.right, at.full.right + 5)
            val downs = listOf(at.full.y - 1, at.full.y + 8, at.full.y + 8.5, at.full.y + 90, at.full.bottom - 8.5, at.full.bottom - 8, at.full.bottom)
            val points = edges.flatMap { x -> downs.map { y -> listOf("$x", "$y") } }
            add(case("snapping on area ${i + 1}", "snap", "area" to words(a), "points" to steps(points), expect = words(points.map { SnapZones.zone(DeskPoint(it[0].toDouble(), it[1].toDouble()), at.full) } + Snap.entries.map { SnapZones.frame(it, at.full) })))
            val apps = BuiltInApp.entries.map { it.id } + listOf("app:one", "app:two")
            val sizes = listOf("-", "100.0 100.0", "480.0 360.0", "5000.0 5000.0", "733.3 512.9")
            val asked = apps.flatMap { app -> (0..17 step 3).map { listOf(app, "$it", sizes[(it / 3 + app.length) % sizes.size]) } } + listOf(listOf("files", "-9", "-"), listOf("app:one", "7", "640.0 480.0"))
            add(case("where windows open on area ${i + 1}", "place", "area" to words(a), "asked" to steps(asked), expect = words(asked.map { (app, n, size) ->
                val of = opt(size)?.split(' ')?.let { DeskSize(it[0].toDouble(), it[1].toDouble()) }
                val ref = checkNotNull(AppRef.parse(app))
                tried { DeskPlacer.place(ref, at, n.toInt(), of) } + " " + tried { DeskPlacer.comfort(ref, at.work, of) }
            })))
            val counts = listOf(0, 1, 5, 6, 7, 8, 13, 32, -2)
            add(case("icon columns on area ${i + 1}", "grid", "area" to words(a), "apps" to words(counts), expect = words(counts.map { "${DeskGrid.rows(at.full.h)} ${DeskGrid.columns(it, DeskGrid.rows(at.full.h))} ${DeskGrid.width(it, at.full.h)} ${DeskGrid.area(at, it).iconColumns} ${DeskGrid.columns(it, 0)}" })))
        }
        // Icons where they stand on desktops of every height, moved ones among them, and where a tile let go is put.
        val own = listOf("files" to (0 to 1), "editor" to (1 to 2), "browser" to (9 to 0), "app:a3" to (0 to 7), "nobody" to (2 to 0), "effects" to (1 to 0), "files" to (1 to 0), "browser" to (0 to 1), "nobody" to (0 to 1))
        for ((i, h) in listOf(12.0, 335.9, 336.0, 588.0, 640.0, 655.9, 656.0, 748.0, 1301.5).withIndex()) for (w in listOf(100.0, 471.9, 1024.0)) {
            val moved = own.drop(i).take(2 + i % 4)
            val drops = listOf(-90.0 to -300.0, 16.0 to 16.0, 63.9 to 55.9, 64.0 to 56.0, 112.0 to 284.0, 208.0 to 300.0, 700.0 to 540.0, 5000.0 to 5000.0)
            add(case("icons on $w x $h", "icons", "w" to JsonPrimitive("$w"), "h" to JsonPrimitive("$h"), "made" to words(List(i * 2) { "app:a$it" }), "own" to steps(moved.map { (app, at) -> listOf(app, "${at.first}", "${at.second}") }), "drops" to steps(drops.map { (x, y) -> listOf("$x", "$y") }), expect = words(
                listOf("${DeskGrid.built(h)} ${DeskGrid.left(2)} ${(0..3).map { DeskGrid.top(it, h) }}") +
                    DeskGrid.cells(List(i * 2) { "app:a$it" }, moved.map { (app, at) -> IconCell(app, at.first, at.second) }, w, h).map { "${it.app} ${it.col} ${it.row}" } +
                    drops.map { (x, y) -> "${DeskGrid.under(x, y, w, h)}" },
            )))
        }
    }

    // ---- what is done to a desk, in words -------------------------------------------------------------------------------

    private fun size(s: String): DeskSize? = opt(s)?.split(' ')?.let { DeskSize(it[0].toDouble(), it[1].toDouble()) }
    private fun app(s: String): AppRef = if (s.startsWith(AppRef.MADE)) AppRef.Made(s.removePrefix(AppRef.MADE)) else checkNotNull(BuiltInApp.of(s)).ref

    internal fun op(w: List<String>, d: Desk): DeskOp = when (w[0]) {
        "open" -> DeskOp.Open(app(w[1]), w[2].toLong(), w[3], w[4] == "true", size(w[5]))
        "focus" -> DeskOp.Focus(w[1], w[2].toLong(), w[3] == "true")
        "unfocus" -> DeskOp.Unfocus
        "drag-start" -> DeskOp.DragStart(w[1], DeskPoint(w[2].toDouble(), w[3].toDouble()), w[4].toLong())
        "drag" -> DeskOp.Drag(w[1], w[2].toDouble(), w[3].toDouble())
        "drag-end" -> DeskOp.DragEnd(w[1], DeskPoint(w[2].toDouble(), w[3].toDouble()))
        "resize" -> DeskOp.Resize(w[1], Edge.valueOf(w[2]), w[3].toDouble(), w[4].toDouble())
        "maximise" -> DeskOp.ToggleMaximise(w[1], w[2].toLong())
        "minimise" -> DeskOp.Minimise(w[1])
        "snap-key" -> DeskOp.SnapKey(w[1], DeskOp.Direction.valueOf(w[2]), w[3].toLong())
        "close" -> DeskOp.Close(w[1], w[2] == "true")
        "keep" -> DeskOp.Keep(w[1], w[2] == "true")
        "cycle" -> DeskOp.Cycle(w[1] == "true", w[2].toLong())
        "minimise-all" -> DeskOp.MinimiseAll
        "tidy-icons" -> DeskOp.TidyIcons
        "put-away" -> DeskOp.PutAway
        "icon" -> DeskOp.MoveIcon(w[1], w[2].toInt(), w[3].toInt())
        "turn-start" -> DeskOp.TurnStart(w[1].toLong())
        "arrive" -> DeskOp.Arrive(app(w[1]), FocusDecision.valueOf(w[2]), w[3].toLong(), size(w[4]))
        "showed" -> DeskOp.AiShowed
        "made" -> DeskOp.AiMadeApp(w[1])
        "turn-end" -> DeskOp.TurnEnd(w[1].toLong())
        "tabs" -> DeskOp.Tabs(tab(w.drop(1), d.tabs))
        else -> error(w[0])
    }

    private fun tab(w: List<String>, t: BrowserTabs): BrowserTabs = when (w[0]) {
        "open" -> t.open(w[1], w[2].toLong(), w[3], w[4].toInt(), w[5] == "true", opt(w[6]))
        "show" -> t.show(w[1], w[2].toLong(), w[5] == "true", w[4].toInt(), w[3], opt(w[6]))
        "go" -> t.go(w[1], w[2])
        "back" -> t.back(w[1])
        "forward" -> t.forward(w[1])
        "close" -> t.close(w[1])
        "select" -> t.select(w[1])
        "step" -> t.step(w[1].toInt())
        "jump" -> t.jump(w[1].toInt())
        "move" -> t.move(w[1], w[2].toInt())
        "keep" -> t.keep(w[1], w[2] == "true")
        "changed" -> t.changed(w[1])
        "tidy" -> DeskTidy.tidyTabs(t, w[1].toInt())
        else -> error(w[0])
    }

    private fun tabStep(r: SplitMix, now: Long): List<String> {
        fun pick(vararg xs: String) = xs[r.below(xs.size)]
        val id = "t${1 + r.below(26)}"
        val page = pick("world://home", "world://boards/b${r.below(12)}", "world://files/a.js", "world://runs/k${r.below(4)}")
        val how = listOf("$now", pick("you", "ai", "ai"), "${r.below(5)}", "${r.below(2) == 0}", pick("-", "-", "g1", "g2"))
        return when (r.below(16)) {
            0, 1, 2, 3 -> listOf("open", page) + how
            4, 5 -> listOf("show", "b${r.below(12)}") + how
            6, 7 -> listOf("go", id, page)
            8 -> listOf("back", id)
            9 -> listOf("forward", id)
            10 -> listOf("close", id)
            11 -> listOf("select", id)
            12 -> pick("step", "jump").let { listOf(it, "${r.between(-12, 12)}") }
            13 -> listOf("move", id, "${r.between(-2, 25)}")
            14 -> listOf("keep", id, "${r.below(3) > 0}")
            else -> if (r.below(3) == 0) listOf("tidy", "${r.below(6)}") else listOf("changed", page)
        }
    }

    private val made = (1..11).map { "app:tool-$it" }

    private fun step(r: SplitMix, now: Long, crowd: Boolean, d: Desk): List<String> {
        fun <X> pick(xs: List<X>): X = xs[r.below(xs.size)]
        val all = BuiltInApp.entries.map { it.id } + (if (crowd) made else made.take(3))
        // Mostly a window that is there: what is done to one that is not is nothing.
        val app = if (d.windows.isNotEmpty() && r.below(if (crowd) 3 else 5) > 0) pick(d.windows).app else pick(all)
        val fit = if (app.startsWith("app:") && r.below(2) == 0) "${100 + r.below(1500)}.0 ${100 + r.below(1000)}.5" else "-"
        val x = "${number(r, 1400)}"; val y = "${number(r, 700)}"
        val by = "${number(r, 500)}"; val down = "${number(r, 400)}"
        return when (r.below(if (crowd) 22 else 34)) {
            0, 1, 2, 3 -> listOf("open", if (crowd) pick(all) else app, "$now", if (r.below(3) == 0) "ai" else "you", "${r.below(4) == 0}", fit)
            4, 5 -> listOf("arrive", app, pick(FocusDecision.entries).name, "$now", fit)
            6 -> listOf("turn-start", "$now")
            7 -> listOf("turn-end", "$now")
            8 -> listOf("made", "tool-${1 + r.below(3)}")
            9 -> listOf("showed")
            10 -> listOf("close", app, "${r.below(3) > 0}")
            11 -> listOf("focus", app, "$now", "${r.below(2) == 0}")
            12 -> listOf("minimise", app)
            13 -> listOf("keep", app, "${r.below(3) > 0}")
            14 -> listOf("cycle", "${r.below(2) == 0}", "$now")
            15 -> listOf(pick(listOf("unfocus", "minimise-all", "put-away", "reload")))
            16, 17, 18 -> listOf("tabs") + tabStep(r, now)
            19 -> listOf("icon", app, "${r.between(-1, 3)}", "${r.between(-1, 3)}")
            20 -> listOf("maximise", app, "$now")
            21 -> listOf("snap-key", app, pick(DeskOp.Direction.entries).name, "$now")
            22, 23, 24 -> listOf("drag-start", app, x, y, "$now")
            25, 26, 27 -> listOf("drag", app, by, down)
            28, 29 -> listOf("drag-end", app, if (r.below(2) == 0) pick(listOf("0.0", "4.0", "1364.0")) else x, if (r.below(2) == 0) pick(listOf("0.0", "672.0")) else y)
            else -> listOf("resize", app, pick(Edge.entries).name, by, down)
        }
    }

    private fun stands(d: Desk, gone: List<String>, on: DeskArea): String = buildString {
        append(DeskCodec.encode(d)); append('\n')
        append(listOf(d.working, d.ai, d.closedThisTurn, d.facts.pages, d.facts.apps, d.facts.last, gone, DeskTidy.answer(d), d.visible.map { it.app }, d.recent.map { it.app }))
        (d.windows.map { it.app } + "files").forEach { append(" ${d.hidden(it)} ${d.isOpen(it)}") }
        d.windows.forEach { w -> append('\n'); append(tried { w.rect(on) }) }
    }

    private fun walked(from: String?, on: List<String>, todo: List<List<String>>): JsonArray {
        var d = DeskCodec.decode(from)
        val at = area(on)
        val seen = todo.map { w ->
            var gone = emptyList<String>()
            val threw = tried {
                if (w[0] == "reload") d = DeskCodec.decode(DeskCodec.encode(d)) else { val s = d.step(op(w, d), at); d = s.desk; gone = s.evicted }
                "ok"
            }
            sha(threw + stands(d, gone, at))
        }
        return words(seen + stands(d, emptyList(), at))
    }

    private fun desks(): List<ParityCase> = buildList {
        add(case("the apps", "apps", "keys" to words(listOf("files", "effects", "Files", "app:", "app:a", "app:A", "app:a b", "app:" + "a".repeat(32), "app:" + "a".repeat(33), "", "app:a-1", "app:a_1")), expect = words(
            BuiltInApp.entries.map { "${it.id} ${it.title} ${it.alt} ${it.pinned} ${it.comfortW} ${it.comfortH}" } +
                listOf("files", "effects", "Files", "app:", "app:a", "app:A", "app:a b", "app:" + "a".repeat(32), "app:" + "a".repeat(33), "", "app:a-1", "app:a_1").map { "${AppRef.parse(it)?.key}" },
        )))
        for (run in 1..70) {
            val r = SplitMix(76_100L + run)
            val on = areas[if (run % 7 == 0) r.below(areas.size) else r.below(2)]
            var now = 1_000L
            var d = Desk()
            // Told as it goes, so that a step is made for the desk that stands.
            val todo = List(45) {
                now += r.below(900)
                step(r, now, run % 3 == 0, d).also { w -> d = if (w[0] == "reload") DeskCodec.decode(DeskCodec.encode(d)) else try { d.step(op(w, d), area(on)).desk } catch (e: IllegalArgumentException) { d } }
            }
            add(case("a desk, run $run", "walk", "area" to words(on), "steps" to steps(todo), expect = walked(null, on, todo)))
        }
        val full = made.map { listOf("open", it, "${10 + it.length}", "you", "false", "-") } + BuiltInApp.entries.map { listOf("open", it.id, "30", "you", "false", "-") }
        val ais = listOf(listOf("open", "files", "1", "you", "false", "-"), listOf("turn-start", "2")) + made.take(8).map { listOf("arrive", it, "RAISE", "3", "-") } + listOf(listOf("arrive", made[8], "BEHIND", "4", "-"), listOf("arrive", "files", "MARK", "5", "-")) + BuiltInApp.entries.drop(1).map { listOf("open", it.id, "6", "you", "false", "-") } + listOf(listOf("turn-end", "9"))
        val swaps = listOf(listOf("icon", "files", "0", "0"), listOf("icon", "editor", "0", "1"), listOf("icon", "files", "0", "1"), listOf("icon", "browser", "0", "1"), listOf("icon", "browser", "-4", "2"), listOf("tidy-icons"), listOf("icon", "editor", "3", "1"))
        // Every way to snap twice, and more of Ai's tabs than are kept, of this turn and of the ones before.
        val halves = listOf(listOf("open", "files", "1", "you", "false", "-")) + DeskOp.Direction.entries.flatMap { a -> DeskOp.Direction.entries.flatMap { b -> listOf(a, b).map { listOf("snap-key", "files", it.name, "2") } + listOf(listOf("open", "files", "3", "you", "false", "-")) } }
        val tabs = List(9) { listOf("tabs", "open", "world://boards/b$it", "$it", "ai", "3", "false", "-") } + listOf(listOf("tabs", "tidy", "3"), listOf("tabs", "tidy", "4"))
        for ((name, todo) in listOf("snapped every way" to halves, "Ai's tabs put away" to tabs, "every app opened" to full, "Ai's own of the turn" to ais, "icons change places" to swaps, "all of them again, quiet" to full.map { it.toMutableList().also { w -> w[4] = "true" } }))
            add(case("a desk, $name", "walk", "area" to words(areas[0]), "steps" to steps(todo), expect = walked(null, areas[0], todo)))
        for ((name, text) in kept()) {
            val todo = listOf(listOf("minimise", "app:none"), listOf("open", "files", "9", "you", "false", "-"), listOf("tabs", "back", "t1"), listOf("tabs", "open", "world://home", "9", "you", "0", "true", "-"))
            add(case("a desk kept: $name", "walk", "from" to JsonPrimitive(text), "area" to words(areas[0]), "steps" to steps(todo), expect = walked(text, areas[0], todo)))
        }
    }

    /** A desk's file as this build writes one, as others might, and none at all. */
    private fun kept(): List<Pair<String, String>> {
        val whole = """{"windows":[{"app":"files","frame":{"x":0.05,"y":0.1,"w":0.3,"h":0.6},"touched":true,"used":12},{"app":"app:odds","mode":"snapped","snap":"top-right","by":"ai","turn":3,"used":40},{"app":"browser","mode":"maximised","minimised":true,"kept":true,"used":41}],"front":"app:odds","tabs":{"tabs":[{"id":"t1","address":"world://boards/b1","by":"ai","turn":2,"opened":7,"group":"r1"},{"id":"t4","back":["world://home"],"forward":["world://files/a.js"],"mark":true}],"selected":"t4","next":5},"icons":[{"app":"files","col":0,"row":1}],"turn":3,"cascade":6}"""
        val told = listOf(
            "nothing" to "", "blank" to " \n", "no JSON" to "a desk", "a list" to "[]", "null" to "null", "a word" to "\"desk\"", "empty" to "{}", "whole" to whole,
            "an app nobody knows" to """{"windows":[{"app":"radio"},{"app":"files"},{"app":"app:Not A Slug"}],"front":"radio"}""",
            "a window twice" to """{"windows":[{"app":"files","used":1},{"app":"files","used":2}],"front":"files","icons":[{"app":"a","col":1,"row":1},{"app":"a","col":2,"row":2}]}""",
            "the front one minimised" to """{"windows":[{"app":"files","minimised":true}],"front":"files"}""",
            "a mode nobody knows" to """{"windows":[{"app":"files","mode":"tilted","snap":"middle"}],"front":"files"}""",
            "a window that will not read" to """{"windows":[{"app":"files","used":"soon"},{"used":4},{"app":"editor","frame":{"x":"0.25","y":" 0.5"},"turn":" 2 "}],"front":"editor","turn":"4","cascade":" 7 ","icons":[{"app":"files"},{"app":"editor","col":1,"row":"2"}]}""",
            "tabs that will not read" to """{"tabs":{"tabs":[{"id":"t9","opened":true},{"address":"x"},{"id":"t2","turn":"1"},{"id":"other"}],"selected":"t2","next":"no"},"front":7}""",
            "tabs that are a list" to """{"tabs":[1],"windows":{"app":"files"},"turn":1.5}""",
            "the selected tab gone" to """{"tabs":{"tabs":[{"id":"t2"},{"id":"t2","mark":true},{"id":"t17"}],"selected":"t9","next":3}}""",
            "a number past the last" to """{"tabs":{"tabs":[{"id":"t2147483647"}],"next":2}}""",
            "nulls" to """{"windows":null,"front":null,"tabs":null,"icons":null,"turn":null,"cascade":null}""",
            "words with no quotes" to """{windows:[{app:files,by:ai,turn:3}],front:files,more:{x:[1]}}""",
            "a comma missing" to """{"windows":[{"app":"files" "used":3}] "front":"files"}""",
            "a long way back" to """{"tabs":{"tabs":[{"id":"t1","back":["world://home"],"forward":[${List(60) { "\"world://boards/b$it\"" }.joinToString()}]}],"selected":"t1"}}""",
            "a frame far off" to """{"windows":[{"app":"files","frame":{"x":-4.0,"y":9.0,"w":3.0,"h":0.0}},{"app":"editor","frame":{"x":1e999}}]}""",
        )
        return told + ParityStir.documents("a desk", listOf(whole) + told.map { it.second }.filter { it.length > 60 }).withIndex().map { (i, t) -> "shaken ${i + 1}" to t }
    }

    // ---- world-focus --------------------------------------------------------------------------------------------------

    private fun focus(): List<ParityCase> = buildList {
        val asked = buildList {
            for (typing in listOf(true, false)) for (overlay in listOf(true, false)) for (closed in listOf(true, false)) for (follow in listOf(true, false))
                for ((last, now) in listOf(0L to 0L, 0L to 1_000L, 1L to 2L, 1_000L to 4_999L, 1_000L to 5_000L, 1_000L to 5_001L, -5L to -1L, 9_000L to 1_000L)) add(listOf(typing, overlay, closed, follow, last, now))
        }
        for ((i, some) in asked.chunked(32).withIndex()) add(case("arrivals ${i + 1}", "arrive", "asked" to steps(some), expect = words(some.map { (t, o, c, f, l, n) ->
            val p = PersonState(t as Boolean, l as Long, o as Boolean, n as Long)
            "${p.busy} ${FocusPolicy.decide(FocusArrival("editor", c as Boolean), p, f as Boolean)}"
        })))
    }

    private operator fun <X> List<X>.component6(): X = this[5]

    // ---- world-tabs ---------------------------------------------------------------------------------------------------

    private fun tabbed(t: BrowserTabs): String = "$t ${t.current?.parsed} ${t.tabs.indices.map { t.startsGroup(it) }} ${t.startsGroup(-1)} ${t.showing("world://home")?.id} ${t.tabs.map { it.byAi }}"

    private fun tabs(): List<ParityCase> = buildList {
        for (run in 1..40) {
            val r = SplitMix(76_300L + run)
            var now = 0L
            val todo = List(60) { now += r.below(50); tabStep(r, now).let { w -> if (run % 4 == 0 && w[0] == "close") listOf("open", "world://home", "$now", "you", "0", "false", "-") else w } }
            var t = BrowserTabs()
            val seen = todo.map { w -> t = tab(w, t); sha(tabbed(t)) }
            add(case("tabs, run $run", "walk", "steps" to steps(todo), expect = words(seen + tabbed(t))))
        }
        val far = List(56) { listOf("go", "t1", "world://boards/b$it") } + List(54) { listOf("back", "t1") } + List(53) { listOf("forward", "t1") }
        val todo = listOf(listOf("open", "world://home", "1", "you", "0", "true", "-")) + far
        var t = BrowserTabs()
        add(case("a long history", "walk", "steps" to steps(todo), expect = words(todo.map { w -> t = tab(w, t); sha(tabbed(t)) } + tabbed(t))))

        for ((name, crowd) in listOf("the person's own" to List(25) { listOf("open", "world://boards/b$it", "${100 - it}", "you", "0", "${it % 2 == 0}", "-") }, "none that may go" to List(23) { if (it % 2 == 0) listOf("open", "world://home", "$it", "ai", "0", "true", "-") else listOf("keep", "t${(it + 1) / 2}", "true") } + List(12) { listOf("open", "world://home", "$it", "ai", "0", "true", "-") }.flatMapIndexed { i, w -> listOf(w, listOf("keep", "t${13 + i}", "true")) })) {
            var all = BrowserTabs()
            add(case("many tabs, $name", "walk", "steps" to steps(crowd), expect = words(crowd.map { w -> all = tab(w, all); sha(tabbed(all)) } + tabbed(all))))
        }
        val rooms = listOf(0.0, 31.0, 32.0, 100.0, 207.9, 208.0, 260.0, 261.5, 436.0, 900.0, 1366.0, 1919.7, 3840.0)
        add(case("the strip's measure", "fit", "asked" to steps(rooms.flatMap { room -> (0..24 step 3).map { listOf(room, it) } + listOf(listOf(room, -1), listOf(room, 1), listOf(room, 2)) }), expect = words(rooms.flatMap { room -> ((0..24 step 3) + listOf(-1, 1, 2)).map { TabStrip.fit(room, it).let { f -> "$f ${f.overflows}" } } })))
        val follows = buildList { for (first in listOf(-3, 0, 2, 7, 99)) for (selected in listOf(-1, 0, 1, 4, 5, 9)) for ((shown, count) in listOf(3 to 10, 0 to 10, 10 to 10, 12 to 10, 1 to 1, 4 to 0)) add(listOf(first, selected, shown, count)) }
        add(case("the strip follows", "follow", "asked" to steps(follows), expect = words(follows.map { (a, b, c, d) -> TabStrip.follow(a, b, c, d) })))

        val named = listOf(
            "What each lantern is worth to Openers \u2265 1", "When Openers \u2265 1 fails", "The Kettle deck: opening hands", "The Kettle deck: ratio of lamps", "The Kettle deck \u2014 matchups by turn", "Short", "  spread   out\ttitle \n of many words ",
            "\u201cQuoted all round as a title is\u201d", "\"plain quotes\" in the \u2018middle\u2019 of things", "Averyveryverylongsinglewordthatdoesnotfit", "to the of and in on at by", "\u01c6ungla and other lands far away", "\u01c5ungla and other lands far away", "\u24d0lpha title that goes on for long", "\ud83d\ude00\ud83d\ude00 smiling title of a long page \ud83d\ude00",
            "\u00dfharp title goes on for a while", "one\u00a0two three four five six seven", "a - b \u00b7 c | d / e : f \u2013 g and the rest", "", " ", "'''", "\u0130stanbul and THE rest of WHAT is said", "word\u2003word\u2003word\u2003word\u2003word", "\u01c8a and other lands far away", "\u01cba and other lands far away", "\u01f2a and other lands far away", "one\u000btwo\u000cthree four five six seven", "twelve chars", "exactly13char",
        )
        val sets = listOf(emptyList(), named.take(5), named.take(2), named.subList(2, 5), named, listOf("The Kettle deck", "the kettle DECK", "Kettle"))
        val asks = named.flatMap { title -> listOf(-4, 0, 12, 13, 14, 20, 27, 40).flatMap { max -> sets.indices.filter { (it + max + title.length) % 3 != 0 }.map { listOf(title, "$max", "$it") } } }
        add(case("titles", "titles", "clean" to words(named), "sets" to steps(sets), "asked" to steps(asks), expect = words(named.map { TabTitles.clean(it) } + asks.map { (title, max, set) -> TabTitles.short(title, max.toInt(), sets[set.toInt()]) })))
        val shaken = ParityStir.texts("tab titles", named, listOf("the ", "of", "\u201c", "\"", " - ", "\u00b7", "Kettle ", "  ", "\u01c6", "\u0130"))
        for ((i, some) in shaken.chunked(20).withIndex()) add(case("shaken titles ${i + 1}", "titles", "clean" to words(emptyList<String>()), "sets" to steps(listOf(some.take(6))), "asked" to steps(some.flatMap { listOf(listOf(it, "16", "0"), listOf(it, "30", "0")) }), expect = words(emptyList<String>() + some.flatMap { x -> listOf(16, 30).map { TabTitles.short(x, it, some.take(6)) } })))
    }

    // ---- world-address ------------------------------------------------------------------------------------------------

    private fun addressed(raw: String): String {
        val a = WorldAddress.parse(raw)
        return "$a ${a.format()} ${WorldAddress.parse(a.format()) == a} ${WorldAddress.encode(raw)} ${WorldAddress.decode(raw)} ${WorldPaths.safe(raw)} ${WorldPaths.lang(raw)}"
    }

    private fun addresses(): List<ParityCase> = buildList {
        val said = listOf(
            "", " ", "home", "HOME", "world://home", "World://Home", "WORLD://boards/b1", "world://home?q=hand", "world://home?q=two+words%21", "world://home?q=", "world://home?q=+", "world://home?x=1&q=a=b&q=c", "world://home?qq=1", "home/", "home//", "home/x", "home?q=\u00e9t\u00e9", "home?q=%C3%A9", "home?q=\ud83d\ude00", "home?q=%F0%9F%98%80", "home?q=%f0%9f",
            "boards/b3", "boards/b3/", "boards/", "boards", "boards/a b", "boards/" + "b".repeat(40), "boards/" + "b".repeat(41), "boards/B_-9", "boards/\u00e9", "boards/x/y", "files/a.js", "files/lib/one.js", "files/../x", "files/a%2Fb.js", "files/a+b.js", "files/.hidden", "files/", "files", "files//a//b", "FILES/a.js", "files/a%zz", "files/a%4", "files/%41%2e%6A%73",
            "runs/k3f", "runs/K3F", "runs/-1", "runs/+a", "runs/", "runs/0", "runs/1y2p0ij32e8e7", "runs/1y2p0ij32e8e8", "runs/zzzzzzzzzzzzzzz", "runs/a!", "runs/\uff21", "runs/\u0663", "instruments/openings", "instruments/OPENINGS", "instruments/card_web", "instruments/card-web", "instruments/", "instruments/a/b", "apps/odds", "apps/Odds", "apps/", "apps/a-1", "radio/x", "world://", "world://?q=x",
            "http://somewhere.example/x", "//x", "a://b", "boards/b1?q=x", "boards/b1#x", "?", "/", "/homely", " world://home ", "world:/homely", "%41", "%", "%4", "%+5", "%-1", "%-80", "a%20b", "100%", "a~b_c.d-e", "\u2003home\u2003",
            "C:\\x\\y.js", "./a.js", "././a.js", ".\\a.js", "a\\b\\c.py", "a/b/c/d/e/f.js", "a/b/c/d/e/f/g.js", "x".repeat(64) + ".js", "x".repeat(64), "x".repeat(65), ("abcdefghi/".repeat(17)), "abc/".repeat(5) + "x".repeat(60) + "/" + "y".repeat(64), "a..b/c", "a/./b", "a/..", "notes/plan.md", "A.JS", "a.MJS", "a.Py", "a.js.txt", "a.", ".js", "js",
        )
        for ((i, some) in said.chunked(40).withIndex()) add(case("addresses ${i + 1}", "parse", "raw" to words(some), expect = words(some.map(::addressed))))
        for ((i, some) in ParityStir.texts("addresses", said, listOf("world://", "boards/", "files/", "runs/", "?q=", "%", "%2", "%C3", "+", "..", "/", "\\", ".js", "&", "=", "\u00e9")).filter { "/home/" !in it }.chunked(40).withIndex())
            add(case("shaken addresses ${i + 1}", "parse", "raw" to words(some), expect = words(some.map(::addressed))))
        val times = listOf(0L, 1L, 35L, 36L, 1_700_000_000_000L, Long.MAX_VALUE, -1L, Long.MIN_VALUE)
        add(case("a run's address", "runs", "times" to words(times), expect = words(times.map { WorldAddress.Run(it).format() } + listOf(null, "", "  ", " a b ", "q&a=1").map { WorldAddress.Home(it).format() })))
    }

    // ---- world-notices ------------------------------------------------------------------------------------------------

    private fun notice(w: List<String>) = when (w[1]) {
        "app-made" -> WorldNotices.appMade(w[2], w[3])
        "run-finished" -> WorldNotices.runFinished(w[2], w[3].toLong(), w[4].toInt(), w[5].toLong(), w[6] == "true")
        "run-failed" -> WorldNotices.runFailed(w[2], w[3], w[4].toLong())
        "new-pages" -> WorldNotices.newPages(w[2].toInt(), w[3] == "true", opt(w[4]))
        "ai-is-in" -> WorldNotices.aiIsIn(w[2], w[3])
        "waiting" -> WorldNotices.waiting()
        "app-failed" -> WorldNotices.appFailed(w[2], w[3], w[4], opt(w[5])?.toInt())
        "window-closed" -> WorldNotices.windowClosed(w[2])
        else -> error(w[1])
    }

    private fun notices(): List<ParityCase> = buildList {
        val made = listOf(
            listOf("post", "app-made", "Hand odds", "hand-odds"), listOf("post", "app-made", "", ""), listOf("post", "run-finished", "a.js", "412", "0", "99", "false"), listOf("post", "run-finished", "a.js", "3000", "1", "99", "true"), listOf("post", "run-finished", "a.js", "3001", "1", "99", "true"), listOf("post", "run-finished", "b.py", "61999", "4", "1700000000000", "false"), listOf("post", "run-finished", "b.py", "999", "-1", "0", "false"), listOf("post", "run-finished", "b.py", "1000", "2", "0", "false"),
            listOf("post", "run-failed", "a.js", "TypeError: no\r\nat line 2", "7"), listOf("post", "run-failed", "a.js", "", "7"), listOf("post", "run-failed", "a.js", "x".repeat(200), "7"), listOf("post", "new-pages", "1", "false", "-"), listOf("post", "new-pages", "3", "false", "world://boards/b1"), listOf("post", "new-pages", "3", "true", "-"), listOf("post", "new-pages", "0", "false", "-"),
            listOf("post", "ai-is-in", "editor", "Editor"), listOf("post", "ai-is-in", "app:hand-odds", "Hand odds"), listOf("post", "waiting"), listOf("post", "app-failed", "Hand odds", "hand-odds", "on(press draw)", "41"), listOf("post", "app-failed", "Hand odds", "hand-odds", "view", "-"), listOf("post", "window-closed", "Library"),
        )
        add(case("what is said", "said", "asked" to steps(made), expect = words(made.map { w -> notice(w).let { n -> "$n ${n?.action} ${n?.let { x -> (BuiltInApp.entries.map { it.id } + "app:hand-odds").filter { a -> WorldNotices.answers(x, a) } }}" } } + NoticeKind.entries.map { it.action } + listOf(0L, 999L, 1_000L, 1_099L, 1_100L, 61_950L, -5L).map { WorldNotices.seconds(it) })))
        for (run in 1..40) {
            val r = SplitMix(76_500L + run)
            var now = if (run % 5 == 0) 0L else 10_000L
            val todo = List(if (run % 8 == 0) 90 else 40) {
                now += if (r.below(3) == 0) r.below(6_000) else r.below(900)
                when (r.below(if (run % 8 == 0) 7 else 14)) {
                    0, 1, 2, 3, 4, 5, 6 -> listOf("$now") + made[r.below(made.size)]
                    7, 8 -> listOf("$now", "tick")
                    9 -> listOf("$now", "hold", "${r.below(2) == 0}")
                    10 -> listOf("$now", "looked", (BuiltInApp.entries.map { it.id } + "app:hand-odds")[r.below(9)])
                    11 -> listOf("$now", "acted", "${1 + r.below(20)}")
                    12 -> listOf("$now", listOf("dismiss", "read-all")[r.below(2)])
                    else -> listOf("$now", if (r.below(4) == 0) "clear" else "tick")
                }
            }
            var n = WorldNotices()
            val seen = todo.map { all ->
                val at = all[0].toLong(); val w = all.drop(1)
                n = when (w[0]) {
                    "post" -> notice(w)?.let { n.post(it, at) } ?: n
                    "tick" -> n.tick(at)
                    "hold" -> n.hold(w[1] == "true", at)
                    "looked" -> n.looked(w[1])
                    "acted" -> n.acted(w[1].toLong())
                    "dismiss" -> n.dismiss()
                    "read-all" -> n.readAll()
                    else -> n.clear()
                }
                sha("$n ${n.unread}")
            }
            add(case("notices, run $run", "walk", "steps" to steps(todo), expect = words(seen + "$n ${n.unread}")))
        }
    }

    // ---- world-home ---------------------------------------------------------------------------------------------------

    private fun home(): List<ParityCase> = buildList {
        fun board(id: String, title: String, at: Long, note: String = "", source: String? = null, kind: String = "stat") = Board(id, title, kind, source = source, updated = at, note = note)
        val world = World("w1", boards = listOf(board("a", "Opening odds", 5, "Exact"), board("b", "Ratios", 9, source = "lib/Ratio.js"), board("c", "Odds again", 9), board("d", "A web", 2, "\u0130n the Deck", kind = "graph"), board("e", "Lone", 7), board("f", "\u00c9t\u00e9", 1, kind = "newer")))
        fun ran(t: Long, vararg ids: String, path: String? = null, own: String? = null, text: String = "ran") = WorldEvent(t, WorldEvent.Kind.RUN, path = path, text = text, run = RunRecord(path = own, boards = ids.toList()))
        val logs = listOf(emptyList(), listOf(ran(10, "a", "b", path = "one.js"), ran(20, "b", "c", own = "two.js"), ran(30, "d"), WorldEvent(40, WorldEvent.Kind.SHOW, board = "e", run = RunRecord(boards = listOf("e"))), WorldEvent(41, WorldEvent.Kind.RUN)), listOf(ran(10, "a"), ran(10, "b", path = "same.js"), ran(10, "a", "f", text = "")))
        for ((i, log) in logs.withIndex()) for (q in listOf(null, "", " ", "odds", " ODDS ", "ratio.js", "graph", "rap", "GRAPH", "i\u0307n", "\u00e9", "nothing", "exact")) {
            add(case("pages by run, log $i, ${q ?: "all"}", "groups", "world" to JsonPrimitive(WorldCodec.encode(world)), "log" to JsonPrimitive(log.joinToString("\n") { WorldCodec.line(it) }), *listOfNotNull(q?.let { "q" to JsonPrimitive(it) }).toTypedArray(),
                expect = words(WorldHome.groups(world, log, q).map { g -> "${g.title}|${g.run}|${g.at}|${g.boards.map { it.id }}" })))
        }
        val counts = listOf(Triple(0, 0, 0), Triple(1, 1, 1), Triple(16, 6, 1), Triple(0, 2, 0), Triple(-1, 1, 5))
        add(case("a world in a line", "summary", "counts" to steps(counts.map { listOf(it.first, it.second, it.third) }), expect = words(counts.map { WorldHome.summary(it.first, it.second, it.third) })))

        val pages = listOf(
            "chart" to """{"cards":true,"labels":["Lantern","Kettle","Plum"],"values":[1,3,3]}""", "chart" to """{"cards":true,"labels":["Lantern","Kettle"],"series":[{"name":"x","values":[-3,-1]},{"name":"y","values":[9,0]}]}""", "chart" to """{"labels":["Lantern"],"values":[1]}""", "chart" to """{"cards":true,"labels":[],"values":[]}""", "chart" to """{"type":"scatter","points":[[1,2]]}""", "chart" to "no",
            "table" to """{"columns":["Card","N"],"rows":[[" ","1"],["Plum","2"]],"cards":[0]}""", "table" to """{"columns":["N","Card"],"rows":[["1","Kettle"]],"cards":["card"]}""", "table" to """{"columns":["Card"],"rows":[["Plum"]]}""", "table" to """{"columns":["Card"],"rows":[["  "]],"cards":true}""",
            "graph" to """{"nodes":[{"id":"a","label":"Lantern","card":true},{"id":"b","card":"true"},{"id":"c"}],"edges":[["a","b"],["b","c"],["c","b"]]}""", "flow" to """{"nodes":[{"id":"a","card":true},{"id":"b","label":"Bee","card":true}],"edges":[["a","a"],["b","c"]]}""", "graph" to """{"edges":[["a","b"]]}""", "graph" to """{"nodes":[{"id":"x","card":true},{"id":"y","card":true}]}""",
            "table" to """{"columns":["A","B"],"rows":[["","Kettle"],["Plum","Lantern"],["Moss","Fern"]],"cards":[0,1]}""", "cards" to "2 Lantern\nKettle", "cards" to "", "cards" to "## Starters\n- 3x Plum", "line" to "[[Lantern]] adds [[Kettle]]\nthen attack", "line" to "go on\n[[Plum]] ends it", "line" to "nothing here", "board" to "monsters: Lantern, Kettle\nhand: Plum", "board" to "hand: 2 Plum", "board" to "extra: Kettle\nspells: Plum", "board" to "see [[Lantern]]",
            "markdown" to "a [[ Lantern ]] and [[Kettle]]", "markdown" to "[[]] [[a[b]] none", "markdown" to "[[" + "x".repeat(81) + "]] [[ok]]", "markdown" to "[[ ]] [[b]]", "stat" to """{"value":"[[Lantern]]"}""", "image" to "out/[[Lantern]].png", "newer" to "[[Lantern]]", "CARDS" to "Lantern",
        )
        add(case("the card a page is led by", "lead", "pages" to steps(pages.map { listOf(it.first, it.second) }), expect = words(pages.map { (k, p) -> PageLead.card(Board("b", kind = k, payload = p)) })))
        for ((i, some) in ParityStir.texts("page leads", pages.map { it.second }, listOf("[[", "]]", "Kettle", "\n", "- ", "hand: ", "monsters: ", "2x ")).chunked(20).withIndex())
            add(case("shaken pages ${i + 1}", "lead", "pages" to steps(some.flatMap { p -> listOf("chart", "table", "graph", "cards", "line", "board", "markdown").map { listOf(it, p) } }), expect = words(some.flatMap { p -> listOf("chart", "table", "graph", "cards", "line", "board", "markdown").map { PageLead.card(Board("b", kind = it, payload = p)) } })))
    }
}
