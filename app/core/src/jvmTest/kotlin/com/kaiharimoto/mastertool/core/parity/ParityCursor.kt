package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.input.ActionEcho
import com.kaiharimoto.mastertool.core.input.BackChain
import com.kaiharimoto.mastertool.core.input.BackFlags
import com.kaiharimoto.mastertool.core.input.CarryOffset
import com.kaiharimoto.mastertool.core.input.CursorBox
import com.kaiharimoto.mastertool.core.input.CursorBusy
import com.kaiharimoto.mastertool.core.input.CursorCaption
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.CursorTarget
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskMenu
import com.kaiharimoto.mastertool.core.input.DeskMenuBar
import com.kaiharimoto.mastertool.core.input.DeskMenuItem
import com.kaiharimoto.mastertool.core.input.DeskWords
import com.kaiharimoto.mastertool.core.input.KeyboardLetGo
import com.kaiharimoto.mastertool.core.input.KeyboardState
import com.kaiharimoto.mastertool.core.input.MultiTap
import com.kaiharimoto.mastertool.core.input.TapBurst
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.input.TriangleCursor
import com.kaiharimoto.mastertool.core.input.TwoFinger
import com.kaiharimoto.mastertool.core.input.Unwind
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * The cursor and the hand around the desk's tables (R3): the triangle cursor and what it says (`TriangleCursor`,
 * `CursorTarget`), a finger's taps, carried card, two fingers and the chrome it needs (`TapBurst`, `CarryOffset`,
 * `TwoFinger`, `MultiTap`, `TouchMetrics`), what Esc and Back unwind (`BackChain`), the soft keyboard letting go
 * (`KeyboardLetGo`), the hints in a hand's own words (`DeskWords`) and the Mac's menu bar (`DeskMenuBar`, `ActionEcho`).
 *
 * A float given is its bits in hexadecimal; a float answered is `Float.toString`, or its bits inside a SHA-256. A
 * sweep (a product of a few values each way) is answered as a SHA-256 of a line a question, beside a count, and the
 * readable cases beside it say the same things one at a time.
 */
internal object ParityCursor {
    fun lanes(): List<ParityLane> =
        listOf(triangleCursor(), tapBurst(), carryOffset(), backChain(), twoFinger(), touchMetrics(), keyboardLetGo(), deskWords(), deskMenuBar())

    private fun b(f: Float): String = java.lang.Integer.toHexString(f.toRawBits()).padStart(8, '0')

    private fun s(f: Float): String = f.toString()

    private fun op(name: String, block: JsonObjectBuilder.() -> Unit = {}): JsonObject = buildJsonObject { put("op", name); block() }

    private fun text(v: String?): JsonElement = v?.let(::JsonPrimitive) ?: JsonNull

    private fun floats(vararg values: Float): JsonArray = buildJsonArray { values.forEach { add(s(it)) } }

    private fun bits(values: List<Float>): JsonArray = buildJsonArray { values.forEach { add(b(it)) } }

    private fun digest(lines: CharSequence): String = ParityJson.sha256(lines.toString().encodeToByteArray())

    // ---------------------------------------------------------------------------------------------------------
    // TriangleCursor and CursorTarget (core/input/TriangleCursor.kt, CursorTarget.kt).
    // ---------------------------------------------------------------------------------------------------------

    private fun boxIn(box: CursorBox): JsonArray = bits(listOf(box.x, box.y, box.w, box.h))

    /** A target as the screen declares it: its mode and bounds, and only what differs from `CursorTarget`'s defaults. */
    private fun targetIn(t: CursorTarget?): JsonElement {
        if (t == null) return JsonNull
        val d = CursorTarget(t.mode, t.bounds)
        return buildJsonObject {
            put("mode", t.mode.name)
            put("bounds", boxIn(t.bounds))
            if (t.caption != d.caption) put("caption", text(t.caption))
            if (t.label != d.label) put("label", text(t.label))
            if (t.showsWords != d.showsWords) put("showsWords", t.showsWords)
            if (t.reason != d.reason) put("reason", text(t.reason))
            if (t.value != d.value) put("value", text(t.value))
            if (t.fontSize.toRawBits() != d.fontSize.toRawBits()) put("fontSize", b(t.fontSize))
            if (t.singleLine != d.singleLine) put("singleLine", t.singleLine)
            if (t.focused != d.focused) put("focused", t.focused)
            if (t.readOnly != d.readOnly) put("readOnly", t.readOnly)
            if (t.slider != d.slider) put("slider", t.slider)
            if (t.emphasis != d.emphasis) put("emphasis", t.emphasis)
        }
    }

    private fun busyIn(busy: CursorBusy?): JsonElement =
        busy?.let { buildJsonObject { put("label", text(it.label)); put("pct", it.pct?.let { p -> JsonPrimitive(b(p)) } ?: JsonNull) } } ?: JsonNull

    private fun captionOut(c: CursorCaption?): JsonElement =
        c?.let { buildJsonObject { put("text", it.text); put("value", it.value); put("shown", it.shown) } } ?: JsonNull

    private fun captionLine(mode: CursorMode, t: CursorTarget?, busy: CursorBusy?, tip: String?): String =
        try {
            TriangleCursor.caption(mode, t, busy, tip)?.let { "${it.text}\t${it.value}\t${it.shown}" } ?: "-"
        } catch (e: IllegalArgumentException) {
            "!"
        }

    private fun triangleCursor(): ParityLane {
        val box = CursorBox(100f, 100f, 80f, 24f)
        // What the caption reads of a target: every field it looks at, set and unset.
        val targets: List<CursorTarget?> = listOf(
            null,
            CursorTarget(CursorMode.POINTER, box),
            CursorTarget(CursorMode.POINTER, box, caption = "Open"),
            CursorTarget(CursorMode.POINTER, box, label = "Settings"),
            CursorTarget(CursorMode.POINTER, box, label = "Settings", showsWords = true),
            CursorTarget(CursorMode.POINTER, box, caption = "Add", label = "Card"),
            CursorTarget(CursorMode.POINTER, box, caption = "Open", showsWords = true),
            CursorTarget(CursorMode.NO, box, reason = "Not yet: no deck is open"),
            CursorTarget(CursorMode.NO, box, caption = "Export", reason = "Nothing to export"),
            CursorTarget(CursorMode.NO, box, caption = "Export"),
            CursorTarget(CursorMode.DRAG, box, value = "42%"),
            CursorTarget(CursorMode.DRAG, box, caption = "Gap", value = "1.5"),
            CursorTarget(CursorMode.DRAG, box, label = "Zoom", value = "120%"),
            CursorTarget(CursorMode.DRAG, box, label = "Zoom"),
            CursorTarget(CursorMode.TEXT, box, caption = "Rename", focused = true),
            CursorTarget(CursorMode.TEXT, box, readOnly = true),
            CursorTarget(CursorMode.TEXT, box, caption = "", label = "Name"),
            CursorTarget(CursorMode.PAW, box, label = "", value = ""),
            CursorTarget(CursorMode.PAW, box, caption = "Stroke her"),
        )
        val busies: List<CursorBusy?> = listOf(
            null, CursorBusy(), CursorBusy("Saving"), CursorBusy(pct = 42.4f), CursorBusy("Sync", 42.5f), CursorBusy("Sync", 99.5f),
            CursorBusy("Sync", -0.5f), CursorBusy("Sync", -1.5f), CursorBusy("Sync", Float.NaN), CursorBusy("Sync", Float.POSITIVE_INFINITY),
            CursorBusy("Sync", Float.NEGATIVE_INFINITY), CursorBusy("Sync", 3e9f), CursorBusy("", 0.49999997f), CursorBusy("Sync", 8388609f),
        )
        val tips = listOf(null, "Export the deck \u00b7 Ctrl E", "")
        // What the pointer and the placement read of a target: its bounds, a slider, emphasis.
        val shapes: List<CursorTarget?> = listOf(
            null,
            CursorTarget(CursorMode.POINTER, box),
            CursorTarget(CursorMode.DRAG, CursorBox(440f, 0f, 8f, 900f)),
            CursorTarget(CursorMode.DRAG, CursorBox(0f, 0f, 8f, 40f), slider = true),
            CursorTarget(CursorMode.DRAG, CursorBox(0f, 0f, 8f, 12f)),
            CursorTarget(CursorMode.DRAG, CursorBox(0f, 0f, 8f, Math.nextUp(12f))),
            CursorTarget(CursorMode.DRAG, CursorBox(0f, 0f, Float.NaN, 40f)),
            CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, 480f, 24f)),
            CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, Math.nextDown(480f), 24f)),
            CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, 40f, 72f)),
            CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, 40f, Math.nextDown(72f))),
            CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, 40f, 40f), emphasis = true),
            CursorTarget(CursorMode.POINTER, CursorBox(0f, 0f, Float.NaN, Float.NaN)),
        )
        val random = SplitMix(0xc0c5)
        return ParityLane(
            "triangle-cursor",
            "com.kaiharimoto.mastertool.core.input.TriangleCursor: triangle, focusMark, focusAt, innermost, modeOf, pointerOf, caption, byPointer, stepped, captionAt; CursorBox, CursorTarget, CursorCaption",
            buildList {
                add(ParityCase("constants", op("constants"), buildJsonObject {
                    with(TriangleCursor) {
                        listOf(
                            "HEIGHT" to HEIGHT, "WIDTH" to WIDTH, "LEAN_DEGREES" to LEAN_DEGREES, "EDGE" to EDGE, "HOLLOW" to HOLLOW, "HALO" to HALO,
                            "STEP" to STEP, "GAP" to GAP, "BESIDE" to BESIDE, "BELOW" to BELOW, "MARGIN" to MARGIN, "WIDE_W" to WIDE_W, "TALL_H" to TALL_H,
                            "FOCUS_W" to FOCUS_W, "FOCUS_H" to FOCUS_H, "FOCUS_GAP" to FOCUS_GAP, "CARET_H" to CARET_H, "CARET_CAP" to CARET_CAP,
                        ).forEach { (name, value) -> put(name, s(value)) }
                    }
                }))
                add(ParityCase("enums", op("enums"), buildJsonObject {
                    put("pointers", buildJsonArray { TriangleCursor.Pointer.entries.forEach { add(it.name) } })
                    put("modes", buildJsonArray { CursorMode.entries.forEach { add(it.name) } })
                }))
                add(ParityCase("triangle", op("triangle"), buildJsonObject { put("corners", floats(*TriangleCursor.triangle())) }))
                add(ParityCase("focus mark", op("focusMark"), buildJsonObject { put("corners", floats(*TriangleCursor.focusMark())) }))
                // A box: its edges and area, and whether it holds each point (its own corners, just inside, outside, NaN).
                listOf(
                    box, CursorBox(0f, 0f, 0f, 0f), CursorBox(-5f, -5f, 10f, 10f), CursorBox(10f, 10f, -4f, 8f), CursorBox(0f, 0f, 1e30f, 1e30f),
                    CursorBox(0f, 0f, Float.MAX_VALUE, 2f), CursorBox(Float.NaN, 0f, 10f, 10f), CursorBox(0f, 0f, Float.NaN, 10f),
                    CursorBox(16777216f, 0f, 1f, 1f), CursorBox(0.1f, 0.2f, 0.3f, 0.4f), CursorBox(-0f, -0f, Float.POSITIVE_INFINITY, 5f),
                ).forEachIndexed { i, r ->
                    val points = listOf(
                        r.x to r.y, r.right to r.y, r.x to r.bottom, Math.nextDown(r.right) to Math.nextDown(r.bottom), r.x - 1f to r.y,
                        r.x + r.w / 2f to r.y + r.h / 2f, Float.NaN to r.y, r.x to Float.NaN, Float.POSITIVE_INFINITY to Float.POSITIVE_INFINITY,
                    )
                    add(ParityCase("box $i", op("box") { put("box", boxIn(r)); put("points", buildJsonArray { points.forEach { (x, y) -> add(bits(listOf(x, y))) } }) }, buildJsonObject {
                        put("right", s(r.right)); put("bottom", s(r.bottom)); put("area", s(r.area))
                        put("contains", buildJsonArray { points.forEach { (x, y) -> add(r.contains(x, y)) } })
                    }))
                }
                listOf(CursorBox(200f, 100f, 80f, 24f), CursorBox(0f, 0f, 10f, 10f), CursorBox(12f, 0f, 1f, 1f), CursorBox(11.5f, 3f, 1f, 9f),
                    CursorBox(-40f, -40f, 10f, 10f), CursorBox(Float.NaN, 5f, 1f, 1f), CursorBox(30f, Float.NaN, 1f, 1f), CursorBox(30f, 0.5f, 1f, 0.25f),
                ).forEachIndexed { i, r ->
                    add(ParityCase("focusAt $i", op("focusAt") { put("box", boxIn(r)) }, buildJsonObject {
                        val (x, y) = TriangleCursor.focusAt(r); put("at", floats(x, y))
                    }))
                }
                // innermost: the smallest box holding the point; of two the same size the later; an infinite area never.
                val outer = CursorBox(0f, 0f, 500f, 800f)
                val inner = CursorBox(10f, 10f, 100f, 140f)
                val written = listOf(
                    listOf(outer, inner) to (50f to 50f), listOf(outer, inner) to (300f to 300f), listOf(outer, inner) to (900f to 900f),
                    listOf(inner, outer) to (50f to 50f), listOf(inner, CursorBox(10f, 10f, 140f, 100f)) to (50f to 50f),
                    listOf(CursorBox(10f, 10f, 140f, 100f), inner) to (50f to 50f), listOf(CursorBox(0f, 0f, 1e30f, 1e30f)) to (5f to 5f),
                    listOf(CursorBox(0f, 0f, 1e30f, 1e30f), outer) to (5f to 5f), listOf(CursorBox(0f, 0f, 0f, 0f)) to (0f to 0f),
                    listOf(outer, CursorBox(Float.NaN, 0f, 10f, 10f)) to (5f to 5f), emptyList<CursorBox>() to (0f to 0f),
                    listOf(outer, inner, outer) to (300f to 300f), listOf(CursorBox(-10f, -10f, 20f, 20f), CursorBox(-5f, -5f, 10f, 10f)) to (-5f to -5f),
                    listOf(outer) to (500f to 0f), listOf(outer) to (Math.nextDown(500f) to Math.nextDown(800f)),
                )
                val drawn = List(24) {
                    List(1 + random.below(6)) {
                        CursorBox(random.below(8).toFloat() * 10f, random.below(8).toFloat() * 10f, (1 + random.below(8)).toFloat() * 10f, (1 + random.below(8)).toFloat() * 10f)
                    } to (random.below(140).toFloat() / 2f to random.below(140).toFloat() / 2f)
                }
                (written + drawn).forEachIndexed { i, (boxes, point) ->
                    add(ParityCase("innermost $i", op("innermost") {
                        put("boxes", buildJsonArray { boxes.forEach { add(boxIn(it)) } }); put("at", bits(listOf(point.first, point.second)))
                    }, buildJsonObject {
                        val found = TriangleCursor.innermost(boxes.indices.toList(), point.first, point.second) { boxes[it] }
                        put("index", found?.let(::JsonPrimitive) ?: JsonNull)
                    }))
                }
                val modeTargets = listOf<CursorTarget?>(null) + CursorMode.entries.map { CursorTarget(it, box) }
                add(ParityCase("modeOf", op("modeOf") { put("targets", buildJsonArray { modeTargets.forEach { add(targetIn(it)) } }) }, buildJsonObject {
                    put("idle", buildJsonArray { modeTargets.forEach { add(TriangleCursor.modeOf(it, null).name) } })
                    put("busy", buildJsonArray { modeTargets.forEach { add(TriangleCursor.modeOf(it, CursorBusy()).name) } })
                }))
                // Every mode over every shape, pressed or not, hidden or not.
                add(ParityCase("pointerOf", op("pointerOf") { put("targets", buildJsonArray { shapes.forEach { add(targetIn(it)) } }) }, buildJsonObject {
                    for (mode in CursorMode.entries) {
                        put(mode.name, buildJsonArray {
                            for (t in shapes) for (pressed in listOf(false, true)) for (hidden in listOf(false, true)) add(TriangleCursor.pointerOf(mode, t, pressed, hidden).name)
                        })
                    }
                }))
                add(ParityCase("byPointer", op("byPointer") { put("targets", buildJsonArray { shapes.forEach { add(targetIn(it)) } }) }, buildJsonObject {
                    for (mode in CursorMode.entries) put(mode.name, buildJsonArray { shapes.forEach { add(TriangleCursor.byPointer(mode, it)) } })
                }))
                // The caption: one at a time to read, then every mode, target, busy and tip, a line each.
                val picks = listOf(
                    Triple(CursorMode.POINTER, 4, 0) to 0, Triple(CursorMode.POINTER, 3, 0) to 0, Triple(CursorMode.POINTER, 6, 0) to 0,
                    Triple(CursorMode.POINTER, 4, 0) to 1, Triple(CursorMode.POINTER, 2, 0) to 1, Triple(CursorMode.POINTER, 0, 0) to 1,
                    Triple(CursorMode.POINTER, 0, 0) to 0, Triple(CursorMode.POINTER, 5, 0) to 0, Triple(CursorMode.DEFAULT, 0, 0) to 1,
                    Triple(CursorMode.DEFAULT, 2, 0) to 2, Triple(CursorMode.NO, 7, 0) to 1, Triple(CursorMode.NO, 8, 0) to 0,
                    Triple(CursorMode.NO, 9, 0) to 0, Triple(CursorMode.NO, 1, 0) to 1, Triple(CursorMode.TEXT, 1, 0) to 0,
                    Triple(CursorMode.TEXT, 14, 0) to 0, Triple(CursorMode.TEXT, 14, 0) to 1, Triple(CursorMode.TEXT, 15, 0) to 0,
                    Triple(CursorMode.TEXT, 16, 0) to 0, Triple(CursorMode.TEXT, 0, 0) to 1, Triple(CursorMode.DRAG, 10, 0) to 0,
                    Triple(CursorMode.DRAG, 11, 0) to 0, Triple(CursorMode.DRAG, 12, 0) to 0, Triple(CursorMode.DRAG, 13, 0) to 0,
                    Triple(CursorMode.DRAG, 17, 0) to 0, Triple(CursorMode.DRAG, 17, 0) to 2, Triple(CursorMode.PAW, 18, 0) to 0,
                    Triple(CursorMode.PAW, 1, 0) to 1, Triple(CursorMode.NATIVE, 2, 0) to 1, Triple(CursorMode.BUSY, 0, 0) to 0,
                    Triple(CursorMode.BUSY, 0, 1) to 0, Triple(CursorMode.BUSY, 2, 2) to 1, Triple(CursorMode.BUSY, 0, 3) to 0,
                    Triple(CursorMode.BUSY, 0, 4) to 0, Triple(CursorMode.BUSY, 0, 5) to 0, Triple(CursorMode.BUSY, 0, 6) to 0,
                    Triple(CursorMode.BUSY, 0, 7) to 0, Triple(CursorMode.BUSY, 0, 8) to 0, Triple(CursorMode.BUSY, 0, 9) to 0,
                    Triple(CursorMode.BUSY, 0, 10) to 0, Triple(CursorMode.BUSY, 0, 11) to 0, Triple(CursorMode.BUSY, 0, 12) to 0,
                    Triple(CursorMode.BUSY, 0, 13) to 0, Triple(CursorMode.POINTER, 2, 8) to 0,
                )
                picks.forEachIndexed { i, (pick, tip) ->
                    val (mode, t, busy) = pick
                    add(ParityCase("caption $i", op("caption") {
                        put("mode", mode.name); put("target", targetIn(targets[t])); put("busy", busyIn(busies[busy])); put("tip", text(tips[tip]))
                    }, ParityJson.outcome { captionOut(TriangleCursor.caption(mode, targets[t], busies[busy], tips[tip])) }))
                }
                add(ParityCase("caption sweep", op("captionSweep") {
                    put("targets", buildJsonArray { targets.forEach { add(targetIn(it)) } })
                    put("busies", buildJsonArray { busies.forEach { add(busyIn(it)) } })
                    put("tips", buildJsonArray { tips.forEach { add(text(it)) } })
                }, buildJsonObject {
                    for (mode in CursorMode.entries) {
                        val lines = StringBuilder()
                        for (t in targets) for (busy in busies) for (tip in tips) lines.append(captionLine(mode, t, busy, tip)).append('\n')
                        put(mode.name, digest(lines))
                    }
                }))
                val steps = listOf(
                    listOf(300f, 210f, 323f, 210f), listOf(300f, 210f, 324f, 210f), listOf(300f, 210f, 300f, 186f), listOf(300f, 210f, 277f, 233f),
                    listOf(0f, 0f, 24f, 0f), listOf(0f, 0f, -24f, 0f), listOf(0f, 0f, Math.nextDown(24f), 0f), listOf(0f, 0f, 0f, -24f),
                    listOf(Float.NaN, 0f, 0f, 0f), listOf(0f, 0f, 0f, Float.NaN), listOf(0f, 0f, Float.POSITIVE_INFINITY, 0f),
                    listOf(Float.POSITIVE_INFINITY, 0f, Float.POSITIVE_INFINITY, 0f), listOf(1e8f, 0f, 100000024f, 0f), listOf(16777216f, 0f, 16777239f, 0f),
                    listOf(-0f, 0f, 0f, 0f), listOf(5f, 5f, 5f, 5f),
                )
                add(ParityCase("stepped", op("stepped") { put("moves", buildJsonArray { steps.forEach { add(bits(it)) } }) }, buildJsonObject {
                    put("stepped", buildJsonArray { steps.forEach { (a, c, d, e) -> add(TriangleCursor.stepped(a, c, d, e)) } })
                }))
                // captionAt, one at a time: the tests' own, each flip just either side of its edge, a window smaller than
                // the caption, the rounding's ties and past the Int's ends, and what is not a number.
                val near = CursorBox(1880f, 1050f, 30f, 24f)
                val row = CursorBox(0f, 200f, 600f, 24f)
                data class At(val t: CursorBox?, val by: Boolean, val x: Float, val y: Float, val w: Float, val h: Float, val ww: Float, val wh: Float)
                val ats = listOf(
                    At(box, false, 120f, 110f, 90f, 16f, 1920f, 1080f), At(row, true, 300f, 210f, 40f, 16f, 1920f, 1080f),
                    At(near, false, 1890f, 1060f, 80f, 16f, 1920f, 1080f), At(null, true, 2f, 2f, 3000f, 16f, 1920f, 1080f),
                    At(null, true, 1826f, 10f, 76f, 16f, 1920f, 1080f), At(null, true, 1826f, 10f, 77f, 16f, 1920f, 1080f),
                    At(null, true, 100f, 1042f, 10f, 16f, 1920f, 1080f), At(null, true, 100f, 1043f, 10f, 16f, 1920f, 1080f),
                    At(box, false, 100f, 100f, 10f, 1056f, 1920f, 1080f), At(box, false, 100f, 100f, 10f, 1057f, 1920f, 1080f),
                    At(box, true, 120f, 110f, 90f, 16f, 1920f, 1080f), At(null, false, 120f, 110f, 90f, 16f, 1920f, 1080f),
                    At(null, true, 10f, 10f, 40f, 16f, 30f, 20f), At(null, true, -50f, -50f, 40f, 16f, 1920f, 1080f),
                    At(null, true, 0.5f, 0.5f, 10f, 10f, 1920f, 1080f), At(null, true, 1.5f, 2.5f, 10f, 10f, 1920f, 1080f),
                    At(null, true, Math.nextDown(2.5f), Math.nextDown(0.5f), 10f, 10f, 1920f, 1080f), At(null, true, -9.5f, -13.5f, 10f, 10f, 1920f, 1080f),
                    At(null, true, 8388595f, 8388591f, 10f, 10f, 3e7f, 3e7f), At(null, true, 3e9f, 3e9f, 10f, 10f, 1e10f, 1e10f),
                    At(null, true, 1e12f, 1e12f, 10f, 10f, Float.POSITIVE_INFINITY, Float.POSITIVE_INFINITY),
                    At(null, true, Float.POSITIVE_INFINITY, 10f, 10f, 10f, Float.POSITIVE_INFINITY, 1080f),
                    At(null, true, Float.NaN, 10f, 10f, 10f, 1920f, 1080f), At(null, true, 10f, Float.NaN, 10f, 10f, 1920f, 1080f),
                    At(null, true, 10f, 10f, 10f, 10f, Float.NaN, 1080f), At(null, true, 10f, 10f, 10f, 10f, 1920f, Float.NaN),
                    At(null, true, 10f, 10f, Float.NaN, 10f, 1920f, 1080f), At(CursorBox(0f, Float.NaN, 10f, 10f), false, 10f, 10f, 10f, 10f, 1920f, 1080f),
                    At(null, true, -0f, -0f, 0f, 0f, 0f, 0f), At(null, true, 10f, 10f, -40f, -16f, 1920f, 1080f),
                    At(null, true, 10f, 10f, 10f, 10f, Float.NEGATIVE_INFINITY, Float.NEGATIVE_INFINITY),
                )
                ats.forEachIndexed { i, a ->
                    add(ParityCase("captionAt $i", op("captionAt") {
                        put("target", a.t?.let(::boxIn) ?: JsonNull); put("byPointer", a.by)
                        put("at", bits(listOf(a.x, a.y))); put("caption", bits(listOf(a.w, a.h))); put("window", bits(listOf(a.ww, a.wh)))
                    }, ParityJson.outcome {
                        val (x, y) = TriangleCursor.captionAt(a.t, a.by, a.x, a.y, a.w, a.h, a.ww, a.wh); floats(x, y)
                    }))
                }
                // And every one of a few values each way: the place's bits, or ! where Kotlin throws.
                val sweepTargets = listOf(null, box, near, CursorBox(0f, 0f, 1920f, 1080f), CursorBox(-50f, -50f, 20f, 20f))
                val xs = listOf(-10f, 0f, 3.5f, 120f, 1890f, 1906.5f, 1919.5f, 2500f)
                val ys = listOf(-10f, 0f, 110f, 1040f, 1058f, 1060f, 1079.5f, 2000f)
                val ws = listOf(0f, 40f, 90f, 1900f, 3000f)
                val hs = listOf(0f, 16f, 40f, 1200f)
                val windows = listOf(1920f to 1080f, 800f to 600f, 30f to 20f, 0f to 0f)
                for ((wi, window) in windows.withIndex()) {
                    val lines = StringBuilder()
                    var thrown = 0
                    for (t in sweepTargets) for (by in listOf(false, true)) for (x in xs) for (y in ys) for (w in ws) for (h in hs) {
                        try {
                            val (cx, cy) = TriangleCursor.captionAt(t, by, x, y, w, h, window.first, window.second)
                            lines.append(b(cx)).append(' ').append(b(cy)).append('\n')
                        } catch (e: IllegalArgumentException) {
                            thrown++
                            lines.append("!\n")
                        }
                    }
                    add(ParityCase("captionAt sweep $wi", op("captionAtSweep") {
                        put("targets", buildJsonArray { sweepTargets.forEach { add(it?.let(::boxIn) ?: JsonNull) } })
                        put("xs", bits(xs)); put("ys", bits(ys)); put("widths", bits(ws)); put("heights", bits(hs)); put("window", bits(listOf(window.first, window.second)))
                    }, buildJsonObject { put("thrown", thrown); put("sha256", digest(lines)) }))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // TapBurst (core/input/TapBurst.kt): a finger's taps, as scripts of presses, lifts and resets.
    // ---------------------------------------------------------------------------------------------------------

    private sealed interface Ev
    private class Press(val at: Long, val x: Float, val y: Float, val key: Int) : Ev
    private class Lift(val at: Long) : Ev
    private object Reset : Ev
    private object Words : Ev

    private fun tapBurst(): ParityLane {
        val random = SplitMix(0x7a9b)
        fun tap(down: Long, up: Long, x: Float, y: Float, key: Int) = listOf(Press(down, x, y, key), Lift(up))
        data class Script(val name: String, val repeats: Boolean, val window: Long?, val events: List<Ev>)
        val written = listOf(
            Script("a drift into the gap is the first card's", false, null, tap(0, 60, 760f, 420f, 0) + tap(180, 240, 772f, 424f, 1) + Words),
            Script("past the reach", false, null, tap(0, 60, 760f, 420f, 0) + tap(180, 240, 790f, 424f, 1)),
            Script("past the time", false, null, tap(0, 60, 760f, 420f, 0) + tap(380, 440, 772f, 424f, 1)),
            Script("a bounce", false, null, tap(0, 60, 10f, 10f, 3) + tap(99, 130, 10f, 10f, 3) + Words),
            Script("the bounce's edge", false, null, tap(0, 60, 10f, 10f, 3) + tap(100, 130, 10f, 10f, 3)),
            Script("the window's edge", false, null, tap(0, 60, 10f, 10f, 3) + tap(360, 400, 10f, 10f, 3)),
            Script("just past the window", false, null, tap(0, 60, 10f, 10f, 3) + tap(361, 400, 10f, 10f, 3)),
            Script("the reach's edge", false, null, tap(0, 60, 0f, 0f, 1) + tap(100, 130, 24f, 0f, 2)),
            Script("just past the reach", false, null, tap(0, 60, 0f, 0f, 1) + tap(100, 130, Math.nextUp(24f), 0f, 2)),
            Script("the reach on a slant", false, null, tap(0, 60, 0f, 0f, 1) + tap(100, 130, 14.4f, 19.2f, 2) + tap(1000, 1060, 0f, 0f, 1) + tap(1100, 1130, 16.97f, 16.98f, 2)),
            Script("taps in the pool repeat", true, null, tap(0, 50, 5f, 5f, 7) + tap(150, 200, 6f, 5f, 8) + tap(300, 350, 7f, 5f, 9) + tap(450, 500, 5f, 5f, 9) + Words),
            Script("taps in the deck end at the double", false, null, tap(0, 50, 5f, 5f, 7) + tap(150, 200, 6f, 5f, 8) + tap(300, 350, 7f, 5f, 9) + tap(450, 500, 5f, 5f, 9) + Words),
            Script("a reset ends the burst", true, null, tap(0, 50, 5f, 5f, 7) + Reset + Words + tap(150, 200, 6f, 5f, 8) + tap(300, 350, 6f, 5f, 8)),
            Script("a reset between a double and its repeat", true, null, tap(0, 50, 5f, 5f, 7) + tap(150, 200, 6f, 5f, 8) + Reset + tap(300, 350, 7f, 5f, 9)),
            Script("a lift with no press", false, null, listOf(Lift(500), Words, Lift(600), Words)),
            Script("a press with no lift is replaced", false, null, listOf(Press(0, 1f, 1f, 1), Press(10, 2f, 2f, 2), Lift(20), Words)),
            Script("a press before the last lift", false, null, tap(1000, 1060, 0f, 0f, 1) + tap(900, 1100, 0f, 0f, 2)),
            Script("time wraps past the Long's end", false, null, tap(Long.MAX_VALUE - 100, Long.MAX_VALUE, 0f, 0f, 1) + tap(Long.MIN_VALUE + 50, Long.MIN_VALUE + 60, 0f, 0f, 2) + Words),
            Script("a far press wraps to no gap", false, null, tap(0, 100, 0f, 0f, 1) + tap(Long.MIN_VALUE, Long.MIN_VALUE + 1, 0f, 0f, 2) + Words),
            Script("a negative lift in the words", false, null, tap(-1_234_567, -1_234_500, -3.7f, -0.2f, 4) + Words),
            Script("what toInt makes of a place", false, null, tap(0, 10, Float.NaN, 3e10f, 1) + Words + tap(100, 110, -3e10f, Float.NEGATIVE_INFINITY, 2) + Words + tap(1000, 1010, 2.9999998f, -2.9999998f, 3) + Words),
            Script("a NaN place is never near", false, null, tap(0, 10, Float.NaN, 0f, 1) + tap(100, 110, Float.NaN, 0f, 2)),
            Script("a long window", false, 1_000L, tap(0, 60, 0f, 0f, 1) + tap(900, 950, 0f, 0f, 2) + tap(2000, 2010, 0f, 0f, 3) + tap(3011, 3020, 0f, 0f, 4)),
            Script("a window shorter than a bounce", true, 10L, tap(0, 60, 0f, 0f, 1) + tap(80, 90, 0f, 0f, 2) + tap(95, 99, 0f, 0f, 3)),
            Script("a negative window", false, -5L, tap(0, 60, 0f, 0f, 1) + tap(55, 70, 0f, 0f, 2)),
        )
        val drawn = List(24) { n ->
            var now = random.below(1_000).toLong()
            val events = buildList<Ev> {
                repeat(14) {
                    when (random.below(10)) {
                        0 -> add(Reset)
                        1 -> add(Words)
                        else -> {
                            now += random.below(420).toLong()
                            add(Press(now, random.below(80).toFloat() / 2f, random.below(80).toFloat() / 2f, random.below(4)))
                            now += random.below(500).toLong()
                            add(Lift(now))
                        }
                    }
                }
                add(Words)
            }
            Script("drawn ${n + 1}", random.below(2) == 1, listOf(null, 1_000L, 10L)[random.below(3)], events)
        }
        return ParityLane(
            "tap-burst", "com.kaiharimoto.mastertool.core.input.TapBurst: press, release, reset, toString; MIN_GAP_MS, SLOP_DP",
            buildList {
                add(ParityCase("constants", op("constants"), buildJsonObject {
                    put("minGapMs", TapBurst.MIN_GAP_MS); put("slopDp", s(TapBurst.SLOP_DP))
                    put("kinds", buildJsonArray { TapBurst.Kind.entries.forEach { add(it.name) } })
                }))
                (written + drawn).forEach { script ->
                    val burst = if (script.window == null) TapBurst(script.repeats) else TapBurst(script.repeats, script.window)
                    add(ParityCase(script.name, op("script") {
                        put("repeats", script.repeats); put("window", script.window?.let(::JsonPrimitive) ?: JsonNull)
                        put("events", buildJsonArray {
                            script.events.forEach { e ->
                                when (e) {
                                    is Press -> add(buildJsonArray { add("press"); add(e.at); add(b(e.x)); add(b(e.y)); add(e.key) })
                                    is Lift -> add(buildJsonArray { add("release"); add(e.at) })
                                    Reset -> add(buildJsonArray { add("reset") })
                                    Words -> add(buildJsonArray { add("words") })
                                }
                            }
                        })
                    }, buildJsonObject {
                        put("answers", buildJsonArray {
                            script.events.forEach { e ->
                                when (e) {
                                    is Press -> { burst.press(e.at, e.x, e.y, e.key); add(JsonNull) }
                                    is Lift -> { val r = burst.release(e.at); add(buildJsonArray { add(r.kind.name); add(r.key) }) }
                                    Reset -> { burst.reset(); add(JsonNull) }
                                    Words -> add(burst.toString())
                                }
                            }
                        })
                    }))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // CarryOffset (core/input/CarryOffset.kt): where a carried card is drawn and where it lands.
    // ---------------------------------------------------------------------------------------------------------

    private fun carryOffset(): ParityLane {
        data class Carry(val px: Float, val py: Float, val w: Float, val h: Float, val finger: Boolean, val density: Float)
        val written = listOf(
            Carry(500f, 400f, 80f, 116f, false, 1f), Carry(500f, 400f, 80f, 116f, true, 1f), Carry(500f, 400f, 40f, 58f, true, 1f),
            Carry(500f, 400f, 40f, 58f, true, 2.625f), Carry(500f, 400f, 200f, 290f, true, 2f), Carry(500f, 400f, 0f, 58f, true, 2f),
            Carry(500f, 400f, -10f, 58f, true, 1f), Carry(0f, 0f, 0f, 0f, false, 1f), Carry(0f, 0f, 0f, 0f, true, 0f),
            Carry(0f, 0f, -0f, 10f, true, -0f), Carry(10f, 10f, 64f, 93f, true, 1f), Carry(10f, 10f, Math.nextDown(64f), 93f, true, 1f),
            Carry(Float.NaN, 10f, 64f, 93f, true, 1f), Carry(10f, 10f, Float.NaN, 93f, true, 1f), Carry(10f, 10f, 64f, 93f, true, Float.NaN),
            Carry(10f, 10f, Float.NaN, 93f, false, 1f), Carry(1e30f, 1e30f, 1e30f, 1e30f, true, 1e30f), Carry(3f, 7f, 0.1f, 0.3f, true, 0.7f),
            Carry(10f, 10f, Float.POSITIVE_INFINITY, 93f, true, 1f), Carry(-5f, -5f, 33f, 47f, false, 3f),
        )
        val random = SplitMix(0xca44)
        val drawn = List(16) {
            Carry(random.below(4000).toFloat() / 4f, random.below(4000).toFloat() / 4f, random.below(1200).toFloat() / 8f, random.below(1600).toFloat() / 8f,
                random.below(2) == 1, listOf(1f, 1.5f, 2f, 2.625f, 3.5f)[random.below(5)])
        }
        return ParityLane(
            "carry-offset", "com.kaiharimoto.mastertool.core.input.CarryOffset: carried, dropPoint, Drawn, and its constants",
            buildList {
                add(ParityCase("constants", op("constants"), buildJsonObject {
                    put("liftDp", s(CarryOffset.LIFT_DP)); put("minWidthDp", s(CarryOffset.MIN_WIDTH_DP))
                    put("hysteresisDp", s(CarryOffset.HYSTERESIS_DP)); put("pickupDp", s(CarryOffset.PICKUP_DP))
                }))
                (written + drawn).forEachIndexed { i, c ->
                    add(ParityCase("carried $i", op("carried") {
                        put("pointer", bits(listOf(c.px, c.py))); put("card", bits(listOf(c.w, c.h))); put("finger", c.finger); put("density", b(c.density))
                    }, buildJsonObject {
                        val d = CarryOffset.carried(c.px, c.py, c.w, c.h, c.finger, c.density)
                        val (dx, dy) = CarryOffset.dropPoint(d)
                        put("drawn", floats(d.left, d.top, d.width, d.height)); put("centre", floats(d.centreX, d.centreY)); put("drop", floats(dx, dy))
                    }))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // BackChain (core/input/BackChain.kt): what Esc and Back unwind next.
    // ---------------------------------------------------------------------------------------------------------

    /** `BackFlags`' properties in their declared order: bit `i` of a number is the `i`-th. */
    private val BACK_FLAGS = listOf(
        "updateDialog", "overlay", "top", "coverPicker", "goal", "draft", "focus", "siding", "palettes", "isolation", "selection",
        "immersive", "offBuilder", "settingsNavigation",
    )

    private fun backFlags(bits: Int): BackFlags {
        fun on(i: Int) = (bits shr i) and 1 == 1
        return BackFlags(
            updateDialog = on(0), overlay = on(1), top = on(2), coverPicker = on(3), goal = on(4), draft = on(5), focus = on(6), siding = on(7),
            palettes = on(8), isolation = on(9), selection = on(10), immersive = on(11), offBuilder = on(12), settingsNavigation = on(13),
        )
    }

    private fun backChain(): ParityLane = ParityLane(
        "back-chain", "com.kaiharimoto.mastertool.core.input.BackChain: esc, back; Unwind, BackFlags",
        buildList {
            add(ParityCase("unwinds", op("unwinds"), buildJsonObject { put("names", buildJsonArray { Unwind.entries.forEach { add(it.name) } }) }))
            add(ParityCase("nothing open", op("chain") { put("flags", buildJsonObject {}) }, buildJsonObject {
                put("esc", BackChain.esc(BackFlags())?.name?.let(::JsonPrimitive) ?: JsonNull); put("back", BackChain.back(BackFlags())?.name?.let(::JsonPrimitive) ?: JsonNull)
            }))
            // Each flag alone, then each with the one declared after it, then every flag: by name, from BackFlags' defaults.
            val sets = BACK_FLAGS.map { listOf(it) } + BACK_FLAGS.zipWithNext { a, c -> listOf(a, c) } +
                listOf(listOf("focus", "selection", "offBuilder"), listOf("settingsNavigation", "coverPicker"), listOf("offBuilder", "immersive"), BACK_FLAGS)
            sets.forEach { set ->
                val flags = backFlags(set.fold(0) { bits, name -> bits or (1 shl BACK_FLAGS.indexOf(name)) })
                add(ParityCase("open: ${set.joinToString(" ")}", op("chain") { put("flags", buildJsonObject { set.forEach { put(it, true) } }) }, buildJsonObject {
                    put("esc", BackChain.esc(flags)?.name?.let(::JsonPrimitive) ?: JsonNull); put("back", BackChain.back(flags)?.name?.let(::JsonPrimitive) ?: JsonNull)
                }))
            }
            // Every set of flags, 4,096 at a time: bit i the i-th property of BackFlags, a line each of Esc's and Back's answers.
            for (from in 0 until (1 shl BACK_FLAGS.size) step 4096) {
                val lines = StringBuilder()
                for (bits in from until from + 4096) {
                    val flags = backFlags(bits)
                    lines.append(BackChain.esc(flags)?.name ?: "-").append(' ').append(BackChain.back(flags)?.name ?: "-").append('\n')
                }
                add(ParityCase("every set from $from", op("sweep") { put("from", from); put("count", 4096) }, buildJsonObject { put("sha256", digest(lines)) }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // TwoFinger and MultiTap (core/input/TwoFinger.kt).
    // ---------------------------------------------------------------------------------------------------------

    private fun twoFinger(): ParityLane {
        data class Two(val start: Float, val apart: Float, val dx: Float, val dy: Float, val groups: Boolean, val atOne: Boolean, val hidden: Boolean)
        val written = listOf(
            Two(100f, 100f, 0f, 0f, true, true, false), Two(100f, 111.9f, 0f, 0f, true, true, false), Two(100f, 112f, 0f, 0f, false, false, false),
            Two(100f, 130f, 0f, 0f, false, true, false), Two(100f, 120f, 0f, 0f, false, true, false), Two(100f, 121f, 0f, 0f, false, true, false),
            Two(100f, 70f, 0f, 0f, false, true, true), Two(100f, 85f, 0f, 0f, false, true, true), Two(100f, 84f, 0f, 0f, false, true, true),
            Two(100f, 130f, 0f, 0f, false, true, true), Two(100f, 70f, 0f, 0f, false, true, false), Two(100f, 130f, 0f, 0f, false, false, false),
            Two(100f, 100f, 0f, 20f, true, true, false), Two(100f, 100f, 0f, 20f, false, true, false), Two(100f, 100f, 20f, 0f, true, true, false),
            Two(100f, 100f, 15f, 15f, true, true, false), Two(100f, 100f, 15f, -15f, true, true, false), Two(100f, 115f, 0f, 15f, true, true, false),
            Two(100f, 116f, 0f, 15f, true, true, false), Two(0f, 30f, 0f, 0f, false, true, false), Two(-10f, 30f, 0f, 0f, false, true, false),
            Two(100f, 100f, 11.999999f, -11.999999f, true, true, false), Two(100f, 100f, -12f, 0f, true, true, false),
            Two(Float.NaN, 100f, 0f, 0f, true, true, false), Two(100f, 100f, Float.NaN, 20f, true, true, false), Two(100f, 100f, 20f, Float.NaN, true, true, false),
            Two(100f, Float.POSITIVE_INFINITY, 0f, 0f, false, true, false), Two(Float.POSITIVE_INFINITY, Float.POSITIVE_INFINITY, 0f, 0f, false, true, false),
            Two(100f, 100f, -0f, -20f, true, true, false), Two(1e-30f, 13f, 0f, 0f, false, true, false),
        )
        val pool = listOf(0f, -0f, 11.999999f, 12f, 30f, -30f, 100f, Float.NaN)
        val downsUps = listOf(
            listOf(0L, 10L) to listOf(100L, 120L), listOf(0L, 150L) to listOf(200L, 300L), listOf(0L, 151L) to listOf(200L, 300L),
            listOf(0L, 10L) to listOf(100L, 350L), listOf(0L, 10L) to listOf(100L, 351L), listOf(0L, 10L, 20L) to listOf(100L, 110L, 120L),
            listOf(0L) to listOf(100L), listOf(0L, 10L, 20L, 30L) to listOf(100L, 110L, 120L, 130L), listOf(0L, 10L) to listOf(100L),
            emptyList<Long>() to emptyList(), listOf(50L, 10L) to listOf(300L, 360L), listOf(50L, 10L) to listOf(300L, 361L),
            listOf(100L, 0L, 150L) to listOf(200L, 210L, 220L), listOf(Long.MIN_VALUE, Long.MAX_VALUE) to listOf(0L, 0L),
            listOf(Long.MAX_VALUE, Long.MAX_VALUE - 5) to listOf(Long.MIN_VALUE, Long.MIN_VALUE), listOf(-100L, -50L) to listOf(-10L, 0L),
            listOf(0L, 0L) to listOf(0L, 0L), listOf(10L, 0L) to listOf(0L, 5L),
        )
        val travels = listOf(0f to 8f, 8f to 8f, Math.nextUp(8f) to 8f, Float.NaN to 8f, 3f to Float.NaN, -0f to 0f)
        return ParityLane(
            "two-finger", "com.kaiharimoto.mastertool.core.input.TwoFinger.classify, MultiTap.classify, and their constants",
            buildList {
                add(ParityCase("constants", op("constants"), buildJsonObject {
                    put("decideDp", s(TwoFinger.DECIDE_DP)); put("hideRatio", s(TwoFinger.HIDE_RATIO)); put("showRatio", s(TwoFinger.SHOW_RATIO))
                    put("gapStep", s(TwoFinger.GAP_STEP)); put("gapStepDp", s(TwoFinger.GAP_STEP_DP))
                    put("downSpreadMs", MultiTap.DOWN_SPREAD_MS); put("holdLimitMs", MultiTap.HOLD_LIMIT_MS)
                    put("kinds", buildJsonArray { TwoFinger.Kind.entries.forEach { add(it.name) } })
                }))
                written.forEachIndexed { i, t ->
                    add(ParityCase("two $i", op("two") {
                        put("apart", bits(listOf(t.start, t.apart))); put("centroid", bits(listOf(t.dx, t.dy)))
                        put("groupsOn", t.groups); put("zoomAtOne", t.atOne); put("panesHidden", t.hidden)
                    }, buildJsonObject { put("kind", TwoFinger.classify(t.start, t.apart, t.dx, t.dy, t.groups, t.atOne, t.hidden).name) }))
                }
                // Every value of the pool four ways, under each of the three switches: a line a question.
                for (flags in 0 until 8) {
                    val (groups, atOne, hidden) = Triple(flags and 1 != 0, flags and 2 != 0, flags and 4 != 0)
                    val lines = StringBuilder()
                    for (a in pool) for (c in pool) for (x in pool) for (y in pool) lines.append(TwoFinger.classify(a, c, x, y, groups, atOne, hidden).name).append('\n')
                    add(ParityCase("two sweep $flags", op("twoSweep") { put("pool", bits(pool)); put("groupsOn", groups); put("zoomAtOne", atOne); put("panesHidden", hidden) },
                        buildJsonObject { put("sha256", digest(lines)) }))
                }
                var n = 0
                for ((downs, ups) in downsUps) for ((travel, slop) in travels) {
                    add(ParityCase("taps ${n++}", op("taps") {
                        put("downs", buildJsonArray { downs.forEach { add(it) } }); put("ups", buildJsonArray { ups.forEach { add(it) } })
                        put("travel", b(travel)); put("slop", b(slop))
                    }, buildJsonObject { put("gesture", MultiTap.classify(downs, ups, travel, slop)?.name?.let(::JsonPrimitive) ?: JsonNull) }))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // TouchMetrics (core/input/TouchMetrics.kt): a finger's chrome, in dp.
    // ---------------------------------------------------------------------------------------------------------

    /** Three cases, so the controls change a first, a middle and a last one, as they do every lane's. */
    private fun touchMetrics(): ParityLane = ParityLane(
        "touch-metrics", "com.kaiharimoto.mastertool.core.input.TouchMetrics",
        with(TouchMetrics) {
            listOf(
                ParityCase("a finger apart", op("pitch"), buildJsonObject { put("MIN_PITCH", MIN_PITCH); put("SEGMENT", SEGMENT); put("ICON", ICON) }),
                ParityCase("chips", op("chips"), buildJsonObject { put("CHIP", CHIP); put("CHIP_GAP", CHIP_GAP); put("CHIP_PAD", CHIP_PAD) }),
                ParityCase("rows", op("rows"), buildJsonObject { put("LINK", LINK); put("MENU_ROW", MENU_ROW); put("SETTING_ROW", SETTING_ROW) }),
            )
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // KeyboardLetGo (core/input/KeyboardLetGo.kt): when the soft keyboard put away lets go of its field.
    // ---------------------------------------------------------------------------------------------------------

    private fun keyboardLetGo(): ParityLane {
        val S = KeyboardState.SHOWN
        val H = KeyboardState.HIDDEN
        val M = KeyboardState.MOVING
        // A step is a state and the session in force, or null for "what the rule holds" (words).
        val written: List<Pair<String, List<Pair<KeyboardState, Long?>?>>> = listOf(
            "up, then put away" to listOf(S to 1L, null, H to 1L, null),
            "put away after another field took the typing" to listOf(S to 1L, H to 2L),
            "a failed show tried again" to listOf(M to 1L, H to 1L, M to 1L, S to 1L, H to 1L),
            "a switch with the keyboard up" to listOf(S to 1L, S to 2L, null, H to 2L),
            "a keyboard with no typing serves nobody" to listOf(S to null, null, S to 3L, null, H to 3L, null, S to 3L, H to 3L),
            "a close with nothing served" to listOf(H to 1L, H to null, null),
            "a slide changes nothing" to listOf(S to 1L, M to 2L, M to null, H to 1L),
            "the session ends before the close" to listOf(S to 4L, H to null),
            "a foreign keyboard then typing" to listOf(S to null, S to 5L, M to 5L, H to 5L, S to 5L, null, H to 5L),
            "sessions at the Long's ends" to listOf(S to Long.MIN_VALUE, H to Long.MIN_VALUE, S to Long.MAX_VALUE, null, H to Long.MAX_VALUE),
            "nothing yet" to listOf(null, M to null, null),
        )
        val random = SplitMix(0x6b1e)
        val drawn = List(16) { n ->
            "drawn ${n + 1}" to List(18) {
                when (random.below(9)) {
                    0 -> null
                    else -> KeyboardState.entries[random.below(3)] to listOf(null, 1L, 2L, 3L)[random.below(4)]
                }
            }
        }
        return ParityLane(
            "keyboard-let-go", "com.kaiharimoto.mastertool.core.input.KeyboardLetGo: next, words; KeyboardState",
            buildList {
                add(ParityCase("states", op("states"), buildJsonObject { put("names", buildJsonArray { KeyboardState.entries.forEach { add(it.name) } }) }))
                (written + drawn).forEach { (name, steps) ->
                    val rule = KeyboardLetGo()
                    add(ParityCase(name, op("script") {
                        put("steps", buildJsonArray {
                            steps.forEach { step -> add(step?.let { (state, session) -> buildJsonArray { add(state.name); add(session?.let(::JsonPrimitive) ?: JsonNull) } } ?: JsonPrimitive("words")) }
                        })
                    }, buildJsonObject {
                        put("answers", buildJsonArray { steps.forEach { step -> if (step == null) add(rule.words()) else add(rule.next(step.first, step.second)) } })
                    }))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // DeskWords (core/input/DeskWords.kt): the builder's hints in the words of the hand in front of it.
    // ---------------------------------------------------------------------------------------------------------

    private fun deskWords(): ParityLane = ParityLane(
        "desk-words", "com.kaiharimoto.mastertool.core.input.DeskWords",
        listOf(
            ParityCase("constants", op("constants"), buildJsonObject {
                put("touchIntro", DeskWords.TOUCH_INTRO); put("touchFooter", DeskWords.TOUCH_FOOTER); put("phonePoolDrag", DeskWords.PHONE_POOL_DRAG)
            }),
            ParityCase("by hand", op("byHand"), buildJsonObject {
                for (touch in listOf(false, true)) {
                    put(if (touch) "touch" else "desk", buildJsonObject {
                        put("inspectorEmpty", DeskWords.inspectorEmpty(touch))
                        put("emptySection", buildJsonArray { add(DeskWords.emptySection(touch, false)); add(DeskWords.emptySection(touch, true)) })
                        put("groupsHelp", DeskWords.groupsHelp(touch))
                        put("poolDrag", DeskWords.poolDrag(touch))
                    })
                }
            }),
            ParityCase("touch sentences", op("touchSentences"), buildJsonObject { put("sentences", buildJsonArray { DeskWords.touchSentences.forEach { add(it) } }) }),
        ),
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeskMenuBar and ActionEcho (core/input/DeskMenuBar.kt): the Mac's menu bar, read off DeskShortcuts.
    // ---------------------------------------------------------------------------------------------------------

    private fun deskMenuBar(): ParityLane {
        // The menus as the app shows them with Ai on or off: `aiShown` set for the read and put back as it was found, so
        // the lane never depends on what another test left in it.
        fun menusWith(ai: Boolean): List<DeskMenu> {
            val shown = DeskMenuBar.aiShown
            DeskMenuBar.aiShown = ai
            try {
                return DeskMenuBar.menus
            } finally {
                DeskMenuBar.aiShown = shown
            }
        }
        fun menus(ai: Boolean): JsonArray = buildJsonArray {
            menusWith(ai).forEach { m ->
                add(buildJsonObject {
                    put("title", m.title)
                    put("items", buildJsonArray { m.items.forEach { add(buildJsonObject { put("action", it.action.name); put("label", it.label); put("ruleAfter", it.ruleAfter) }) } })
                })
            }
        }
        val items = menusWith(true).flatMap { it.items }
        val pages = listOf(0, ParityInput.bit("onBuilder"), ParityInput.bit("onPresent"), ParityInput.bit("onDuel"), ParityInput.bit("onWorld"),
            ParityInput.bit("onShootout"), ParityInput.bit("onMapper"))
        val with = listOf(0, ParityInput.bit("searchFocused"), ParityInput.bit("presenting"), ParityInput.bit("replaying"), ParityInput.bit("choosing"),
            ParityInput.bit("browserInFront"), ParityInput.bit("overlayOpen"))
        val toggles = listOf(ParityInput.bit("textInputFocused"), ParityInput.bit("ai"))
        val echoes = listOf(
            "one press arriving twice" to (null to listOf(DeskAction.SAVE to 1_000L, DeskAction.SAVE to 1_005L, DeskAction.SAVE to 1_035L, DeskAction.UNDO to 1_050L, DeskAction.REDO to 1_051L)),
            "the echo's edge" to (null to listOf(DeskAction.SAVE to 0L, DeskAction.SAVE to 24L, DeskAction.SAVE to 49L, DeskAction.SAVE to 74L)),
            "time going back" to (null to listOf(DeskAction.SAVE to 100L, DeskAction.SAVE to 99L, DeskAction.SAVE to 99L)),
            "the first press at the Long's ends" to (null to listOf(DeskAction.SAVE to Long.MIN_VALUE, DeskAction.SAVE to Long.MIN_VALUE + 3, DeskAction.UNDO to Long.MAX_VALUE, DeskAction.UNDO to Long.MIN_VALUE)),
            "a wrap that lands in the window" to (null to listOf(DeskAction.ZEN to Long.MAX_VALUE - 5, DeskAction.ZEN to Long.MIN_VALUE + 5)),
            "a longer window" to (100L to listOf(DeskAction.SAVE to 0L, DeskAction.SAVE to 99L, DeskAction.SAVE to 199L, DeskAction.SAVE to 299L)),
            "no window at all" to (0L to listOf(DeskAction.SAVE to 0L, DeskAction.SAVE to 0L)),
            "a negative window" to (-10L to listOf(DeskAction.SAVE to 0L, DeskAction.SAVE to 0L, DeskAction.SAVE to -5L)),
        )
        return ParityLane(
            "desk-menu-bar", "com.kaiharimoto.mastertool.core.input.DeskMenuBar: menus, accelerated, enabled; ActionEcho",
            buildList {
                add(ParityCase("menus with Ai", op("menus") { put("aiShown", true) }, buildJsonObject { put("menus", menus(true)) }))
                add(ParityCase("menus without Ai", op("menus") { put("aiShown", false) }, buildJsonObject { put("menus", menus(false)) }))
                // accelerated reads only the item's action: every action, with a label of its own name.
                add(ParityCase("accelerated", op("accelerated"), buildJsonObject {
                    put("chords", buildJsonObject {
                        DeskAction.entries.forEach { a ->
                            put(a.name, DeskMenuBar.accelerated(DeskMenuItem(a, a.name))?.let { c -> buildJsonObject { put("key", c.key); put("ctrl", c.ctrl); put("shift", c.shift); put("alt", c.alt) } } ?: JsonNull)
                        }
                    })
                }))
                // enabled, for each item of the menus, over every page and what may be on it: a 1 for each context it may run in.
                items.forEach { item ->
                    add(ParityCase("enabled ${item.action.name}", op("enabled") {
                        put("action", item.action.name); put("pages", buildJsonArray { pages.forEach { add(it) } }); put("with", buildJsonArray { with.forEach { add(it) } })
                        put("toggles", buildJsonArray { toggles.forEach { add(it) } })
                    }, buildJsonObject {
                        val ones = StringBuilder()
                        for (page in pages) for (extra in with) for (t in 0 until (1 shl toggles.size)) {
                            val bits = toggles.foldIndexed(page or extra) { j, acc, toggle -> if ((t shr j) and 1 == 1) acc or toggle else acc }
                            ones.append(if (DeskMenuBar.enabled(item.action, ParityInput.fromBits(bits))) '1' else '0')
                        }
                        put("enabled", ones.toString())
                    }))
                }
                add(ParityCase("echo constants", op("echoConstants"), buildJsonObject { put("echoMs", ActionEcho.ECHO_MS) }))
                // Heard by the window's keys and by the menu in turn, then all by the keys.
                (echoes.map { Triple(it.first, it.second, true) } + echoes.take(2).map { Triple("${it.first}, by one way alone", it.second, false) }).forEach { (name, script, turns) ->
                    val window = script.first
                    val presses = script.second.mapIndexed { i, (a, at) -> Triple(a, at, turns && i % 2 == 1) }
                    val echo = if (window == null) ActionEcho() else ActionEcho(window)
                    add(ParityCase("echo: $name", op("echo") {
                        put("window", window?.let(::JsonPrimitive) ?: JsonNull)
                        put("presses", buildJsonArray { presses.forEach { (a, at, menu) -> add(buildJsonArray { add(a.name); add(at); add(menu) }) } })
                    }, buildJsonObject { put("admitted", buildJsonArray { presses.forEach { (a, at, menu) -> add(echo.admit(a, at, menu)) } }) }))
                }
            },
        )
    }
}
