package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.text.CommandHelp
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.DuelInputAction
import com.kaiharimoto.mastertool.core.input.DuelMouse
import com.kaiharimoto.mastertool.core.input.DuelTarget
import com.kaiharimoto.mastertool.core.input.DuelTouch
import com.kaiharimoto.mastertool.core.input.MapperAction
import com.kaiharimoto.mastertool.core.input.MapperMouse
import com.kaiharimoto.mastertool.core.input.MapperTarget
import com.kaiharimoto.mastertool.core.input.MapperTouch
import com.kaiharimoto.mastertool.core.input.PresentAction
import com.kaiharimoto.mastertool.core.input.PresentGestures
import com.kaiharimoto.mastertool.core.input.PresentMouse
import com.kaiharimoto.mastertool.core.input.PresentPress
import com.kaiharimoto.mastertool.core.input.PresentTarget
import com.kaiharimoto.mastertool.core.input.PresentTouch
import com.kaiharimoto.mastertool.core.input.ShootoutAction
import com.kaiharimoto.mastertool.core.input.ShootoutMouse
import com.kaiharimoto.mastertool.core.input.ShootoutTarget
import com.kaiharimoto.mastertool.core.input.ShootoutTouch
import com.kaiharimoto.mastertool.core.layout.FollowScroll
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialTables
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import com.kaiharimoto.mastertool.core.model.Hsb
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonArray
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * The window's frame (R7.1a): what the help and the palette read (`page-gestures`, `command-help`, `follow-scroll`), what the
 * settings come to where the window reads them (`settings-in-force`), and Material's ground (`material-ground`).
 *
 * A float is its raw bits in hexadecimal. A picture is its hash (`MaterialTables.fnv`) and its colours never listed.
 * `CommandHelp.SPOKEN` names a real card among its made-up phrases, so its rows are held by SHA-256 (UTF-8) and length.
 */
internal object ParityFrame {
    fun lanes(): List<ParityLane> = listOf(pageGestures(), commandHelp(), followScroll(), settingsInForce(), materialGround(), hsb())

    private fun op(name: String, more: Map<String, JsonElement> = emptyMap()): JsonObject = JsonObject(mapOf("op" to JsonPrimitive(name)) + more)

    private fun bits(x: Float): String = java.lang.Integer.toHexString(x.toRawBits()).padStart(8, '0')

    private fun bits(x: Double): String = java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

    // ---------------------------------------------------------------------------------------------------------
    // The pages' own mice and fingers (core/input/{Duel,Present,Shootout,Mapper}Input.kt).
    // ---------------------------------------------------------------------------------------------------------

    /** One page's pair of tables, as text: its targets with their headings, its actions, its rows. */
    private class Pages(val name: String, val targets: List<Pair<String, String>>, val actions: List<String>, val mouse: List<List<String>>, val touch: List<List<String>>)

    private fun pages(): List<Pages> = listOf(
        Pages(
            "duel", DuelTarget.entries.map { it.name to it.heading }, DuelInputAction.entries.map { it.name },
            DuelMouse.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
            DuelTouch.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
        ),
        Pages(
            "present", PresentTarget.entries.map { it.name to it.heading }, PresentAction.entries.map { it.name },
            PresentMouse.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
            PresentTouch.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
        ),
        Pages(
            "shootout", ShootoutTarget.entries.map { it.name to it.heading }, ShootoutAction.entries.map { it.name },
            ShootoutMouse.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
            ShootoutTouch.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
        ),
        Pages(
            "mapper", MapperTarget.entries.map { it.name to it.heading }, MapperAction.entries.map { it.name },
            MapperMouse.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
            MapperTouch.all.map { listOf(it.target.name, it.gesture, it.action.name, it.description) },
        ),
    )

    /** What a press on a slide is described by, each word one of [PresentPress]' fields away from its default. */
    private val facts: List<Pair<String, (PresentPress) -> PresentPress>> = listOf(
        "finger" to { p -> p.copy(finger = true) }, "secondary" to { p -> p.copy(secondary = true) },
        "shift" to { p -> p.copy(shift = true) }, "ctrl" to { p -> p.copy(ctrl = true) }, "alt" to { p -> p.copy(alt = true) },
        "double" to { p -> p.copy(taps = 2) }, "held" to { p -> p.copy(held = true) }, "moved" to { p -> p.copy(moved = true) },
        "two" to { p -> p.copy(fingers = 2) }, "spread" to { p -> p.copy(spread = true) }, "wheel" to { p -> p.copy(wheel = true) },
        "round" to { p -> p.copy(roundHandle = true) }, "corner" to { p -> p.copy(corner = true) },
        "several" to { p -> p.copy(selectSeveral = true) }, "keep" to { p -> p.copy(keepShape = true) },
        "duplicated" to { p -> p.copy(afterDuplicate = true) }, "grip" to { p -> p.copy(onGrip = true) },
        "laser" to { p -> p.copy(laser = true) }, "left" to { p -> p.copy(leftHalf = true) },
    )

    /** Every target under every two and three facts at once, a case a target and a first fact: what each press is, or null. */
    private fun presses(): List<ParityCase> = PresentTarget.entries.flatMap { target ->
        facts.mapIndexed { i, (first, change) ->
            val asked = facts.drop(i).flatMapIndexed { k, (second, also) ->
                facts.drop(i + k).map { (third, too) -> listOf(first, second, third) to too(also(change(PresentPress(target)))) }
            }
            ParityCase(
                "present: a press on ${target.name}, $first",
                op("press", mapOf("page" to JsonPrimitive("present"), "target" to JsonPrimitive(target.name), "facts" to JsonArray(asked.map { (names, _) -> JsonPrimitive(names.distinct().joinToString(" ")) }))),
                JsonArray(asked.map { (_, press) -> JsonPrimitive(PresentGestures.classify(press)?.name) }),
            )
        } + ParityCase(
            "present: a plain press on ${target.name}",
            op("press", mapOf("page" to JsonPrimitive("present"), "target" to JsonPrimitive(target.name), "facts" to JsonArray(listOf(JsonPrimitive(""))))),
            JsonArray(listOf(JsonPrimitive(PresentGestures.classify(PresentPress(target))?.name))),
        )
    }

    private fun pageGestures(): ParityLane = ParityLane(
        "page-gestures", "com.kaiharimoto.mastertool.core.input: DuelMouse, DuelTouch, PresentMouse, PresentTouch, PresentGestures, ShootoutMouse, ShootoutTouch, MapperMouse, MapperTouch",
        buildList {
            for (page in pages()) {
                val named = mapOf("page" to JsonPrimitive(page.name))
                page.targets.forEachIndexed { i, (name, heading) ->
                    add(ParityCase("${page.name}: target ${i + 1}", op("target", named + ("at" to JsonPrimitive(i))), buildJsonObject { put("name", name); put("heading", heading) }))
                }
                add(ParityCase("${page.name}: the names", op("names", named), buildJsonObject {
                    putJsonArray("targets") { page.targets.forEach { add(it.first) } }
                    putJsonArray("actions") { page.actions.forEach { add(it) } }
                }))
                for ((hand, rows) in listOf("mouse" to page.mouse, "touch" to page.touch)) {
                    val table = named + ("hand" to JsonPrimitive(hand))
                    add(ParityCase("${page.name}: the $hand's rows", op("size", table), JsonPrimitive(rows.size)))
                    rows.forEachIndexed { i, row ->
                        add(ParityCase("${page.name}: $hand ${i + 1}", op("row", table + ("at" to JsonPrimitive(i))), buildJsonObject {
                            put("target", row[0]); put("gesture", row[1]); put("action", row[2]); put("description", row[3])
                        }))
                    }
                }
            }
            addAll(presses())
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // Hsb (core/model/Hsb.kt): what a slide's colour picker turns a colour by.
    // ---------------------------------------------------------------------------------------------------------

    /** A row of colours each way: every step of green and blue beside a red, and every shade of a hue, one past either end too. */
    private fun hsb(): ParityLane = ParityLane(
        "hsb", "com.kaiharimoto.mastertool.core.model.Hsb: fromRgb, toRgb",
        buildList {
            val steps = listOf(0, 1, 37, 64, 127, 128, 200, 254, 255)
            for (r in steps) {
                val asked = steps.flatMap { g -> steps.map { b -> Triple(r, g, b) } }
                add(ParityCase(
                    "from: red $r",
                    op("from", mapOf("rgb" to buildJsonArray { asked.forEach { (r, g, b) -> add((r shl 16) or (g shl 8) or b) } })),
                    buildJsonArray { asked.forEach { (r, g, b) -> add(buildJsonArray { Hsb.fromRgb(r, g, b).forEach { add(bits(it)) } }) } },
                ))
            }
            val parts = listOf(0f, 0.001f, 0.25f, 0.5f, 0.73f, 0.999f, 1f)
            for (hue in (0..24).map { it / 24f } + listOf(0.999f, -0.2f, 1.37f)) {
                val asked = parts.flatMap { s -> parts.map { b -> s to b } }
                add(ParityCase(
                    "to: hue $hue",
                    op("to", mapOf("hue" to JsonPrimitive(bits(hue)), "shades" to buildJsonArray { asked.forEach { (s, b) -> add(buildJsonArray { add(bits(s)); add(bits(b)) }) } })),
                    buildJsonArray { asked.forEach { (s, b) -> add("%08x".format(Hsb.toRgb(hue, s, b))) } },
                ))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // CommandHelp (core/duel/text/CommandHelp.kt): the help's section on Command mode.
    // ---------------------------------------------------------------------------------------------------------

    private fun digest(text: String): JsonObject = buildJsonObject {
        put("sha256", ParityJson.sha256(text.encodeToByteArray()))
        put("units", text.length)
    }

    private fun commandHelp(): ParityLane = ParityLane(
        "command-help", "com.kaiharimoto.mastertool.core.duel.text.CommandHelp: notation, letters, examples, spoken, keys, opening",
        buildList {
            val lists = listOf(
                "notation" to CommandHelp.notation, "letters" to CommandHelp.letters, "examples" to CommandHelp.examples, "spoken" to CommandHelp.spoken, "keys" to CommandHelp.keys,
            )
            for ((name, rows) in lists) {
                val list = mapOf("list" to JsonPrimitive(name))
                add(ParityCase("$name: its rows", op("size", list), JsonPrimitive(rows.size)))
                rows.forEachIndexed { i, row ->
                    // A phrase to say is the one place a real card is named: held by its digest.
                    val left = if (name == "spoken") digest(row.left) else JsonPrimitive(row.left)
                    val right = if (name == "spoken") digest(row.right) else JsonPrimitive(row.right)
                    add(ParityCase("$name ${i + 1}", op("row", list + ("at" to JsonPrimitive(i))), buildJsonObject { put("left", left); put("right", right) }))
                }
            }
            add(ParityCase("opening", op("opening"), buildJsonArray {
                CommandHelp.opening.forEach { row ->
                    addJsonObject {
                        put("row", DeskShortcuts.all.indexOfFirst { it === row })
                        put("action", row.action.name)
                        put("description", row.description)
                    }
                }
            }))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // FollowScroll (core/layout/FollowScroll.kt): the palette's list.
    // ---------------------------------------------------------------------------------------------------------

    /** Every story of one to three moves: the keys' highlight, the pointer's, a hand's scroll. */
    private fun followScroll(): ParityLane = ParityLane(
        "follow-scroll", "com.kaiharimoto.mastertool.core.layout.FollowScroll: follows, scrolledByHand, released",
        buildList {
            add(ParityCase("just opened", buildJsonObject { putJsonArray("moves") {} }, buildJsonArray {}))
            var stories = listOf(emptyList<String>())
            repeat(3) {
                stories = stories.flatMap { story -> listOf("keys", "pointer", "hand").map { story + it } }
                for (story in stories) {
                    val list = FollowScroll()
                    add(ParityCase(story.joinToString(", "), buildJsonObject { putJsonArray("moves") { story.forEach { add(it) } } }, buildJsonArray {
                        for (move in story) {
                            val follows = when (move) {
                                "hand" -> { list.scrolledByHand(); JsonNull }
                                else -> JsonPrimitive(list.follows(byKeys = move == "keys"))
                            }
                            addJsonObject { put("follows", follows); put("released", list.released) }
                        }
                    }))
                }
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // NeuePreferences (core/prefs/NeuePreferences.kt): the look, the text and the interface's size in force.
    // ---------------------------------------------------------------------------------------------------------

    private fun settingsInForce(): ParityLane = ParityLane(
        "settings-in-force", "com.kaiharimoto.mastertool.core.prefs.NeuePreferences: lookInForce, textScaleOn, zoomedIn, zoomedOut, SCALES, TABLET_TEXT_SCALE",
        buildList {
            add(ParityCase("constants", op("constants"), buildJsonObject {
                putJsonArray("scales") { NeuePreferences.SCALES.forEach { add(bits(it)) } }
                put("tablet", bits(NeuePreferences.TABLET_TEXT_SCALE))
            }))
            for (theme in NeueTheme.entries) for (look in listOf(null, "material", "chalk")) for (built in listOf(emptyList(), listOf("material"), listOf("light", "chalk"))) {
                val prefs = NeuePreferences(theme = theme, look = look)
                add(ParityCase(
                    "look: ${theme.name}, ${look ?: "none"}, built ${built.joinToString("+").ifEmpty { "nothing" }}",
                    op("look", mapOf("theme" to JsonPrimitive(theme.name), "look" to JsonPrimitive(look), "built" to buildJsonArray { built.forEach { add(it) } })),
                    JsonPrimitive(prefs.lookInForce { it in built }),
                ))
            }
            for (chosen in listOf(null, 0.9f, 1f, 1.3f)) for (touch in listOf(false, true)) for (phone in listOf(false, true)) {
                add(ParityCase(
                    "text: ${chosen ?: "as the device"}, touch $touch, phone $phone",
                    op("text", mapOf("chosen" to JsonPrimitive(chosen?.let(::bits)), "touch" to JsonPrimitive(touch), "phone" to JsonPrimitive(phone))),
                    JsonPrimitive(bits(NeuePreferences(textScale = chosen).textScaleOn(touch, phone))),
                ))
            }
            // Every step, a hair either side of one, between two, and past both ends.
            val near = NeuePreferences.SCALES.flatMap { listOf(it - 0.002f, it - 0.0005f, it, it + 0.0005f, it + 0.002f) }
            for (scale in near + listOf(0.1f, 0.95f, 1.2f, 1.6f, 3f, Float.NaN)) {
                val prefs = NeuePreferences(scale = scale)
                add(ParityCase("zoom: $scale", op("zoom", mapOf("scale" to JsonPrimitive(bits(scale)))), buildJsonObject {
                    put("in", bits(prefs.zoomedIn().scale))
                    put("out", bits(prefs.zoomedOut().scale))
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // Material's ground (core/look/material/).
    // ---------------------------------------------------------------------------------------------------------

    private fun hex(word: Int): String = java.lang.Integer.toHexString(word).padStart(8, '0')

    /** The settings a stored `material` of [text] comes to: read and sanitised with the settings it stands in. */
    private fun material(text: String): MaterialSettings =
        Json.decodeFromString(NeuePreferences.serializer(), "{\"material\":$text}").sanitised().material

    /** One step of a story: seconds of ground time, milliseconds of awake time, and what happens before it. */
    private class Move(
        val dt: Double, val now: Double, val at: List<Double>? = null, val leave: Boolean = false, val tilt: List<Double>? = null,
        val holds: List<List<Double>>? = null, val recede: Boolean? = null,
    )

    private fun numbers(xs: List<Double>): JsonElement = buildJsonArray { xs.forEach { add(bits(it)) } }

    private fun story(name: String, cw: Int, ch: Int, k: Double, settings: String, moves: List<Move>): ParityCase {
        val tile = MaterialTile(cw / k, ch / k, k, cw, ch, material(settings))
        val input = op("tile", mapOf(
            "cw" to JsonPrimitive(cw), "ch" to JsonPrimitive(ch), "k" to JsonPrimitive(bits(k)), "settings" to JsonPrimitive(settings),
            "moves" to buildJsonArray {
                for (m in moves) addJsonObject {
                    put("dt", bits(m.dt)); put("now", bits(m.now))
                    // Where it is, whether it is over the window, and where that is across it.
                    m.at?.let { put("pointer", numbers(it)) }
                    if (m.leave) put("leave", true)
                    m.tilt?.let { put("tilt", numbers(it)) }
                    m.holds?.let { holds -> put("holds", buildJsonArray { holds.forEach { add(numbers(it)) } }) }
                    m.recede?.let { put("recede", it) }
                }
            },
        ))
        return ParityCase(name, input, buildJsonObject {
            put("pp", tile.pp); put("cols", tile.cols); put("rows", tile.rows)
            putJsonArray("steps") {
                for (m in moves) {
                    m.at?.let { tile.pointer(it[0], it[1], it[2] > 0.0, it[3], it[4], m.now) }
                    if (m.leave) tile.leave()
                    m.tilt?.let { tile.tilt(it[0], it[1]) }
                    m.holds?.let { holds -> tile.setHolds(holds.map { MaterialTile.Hold(it[0], it[1], it[2], it[3]) }) }
                    m.recede?.let { tile.setRecede(it) }
                    if (m.dt > 0.0) tile.ease(1.0 / MaterialTables.STEPS, m.now)
                    val hash = MaterialTables.fnv(tile.step(m.dt, m.now))
                    addJsonArray {
                        add(hash)
                        // The least and the most luminance the step can draw, as the table holds them.
                        add(bits(tile.uLo)); add(bits(tile.uHi))
                        add(tile.recede > 0)
                    }
                }
            }
        })
    }

    private const val STEP = 0.14666666666666667

    private fun still(vararg moves: Move): List<Move> = listOf(Move(0.0, 0.0)) + moves

    private fun moving(steps: Int, first: Int = 1, change: (Int) -> Move? = { null }): List<Move> =
        (first until first + steps).map { i -> change(i) ?: Move(STEP, i * 1000.0 / 15.0) }

    private fun materialGround(): ParityLane = ParityLane(
        "material-ground", "com.kaiharimoto.mastertool.core.look.material: MaterialTile, MaterialField, MaterialTables",
        buildList {
            for (x in listOf(-2.5, -1.5, -0.5, -0.49999999999999994, 0.0, 0.49999999999999994, 0.5, 1.5, 2.5, 1e9 + 0.5, -1e9 - 0.5)) {
                add(ParityCase("round $x", op("round", mapOf("x" to JsonPrimitive(bits(x)))), JsonPrimitive(bits(MaterialTables.jsRound(x)))))
            }
            for ((x, y) in listOf(0.0 to 0.0, 3.0 to 4.0, -3.0 to 4.0, 1.0 to 1.0, 0.1 to 0.2, 1e-200 to 1e-200, 1e200 to 1e200, 7.3 to -0.4, Double.NaN to 1.0, 1.0 to Double.POSITIVE_INFINITY, 123.456 to 654.321)) {
                add(ParityCase("hypot $x $y", op("hypot", mapOf("x" to JsonPrimitive(bits(x)), "y" to JsonPrimitive(bits(y)))), JsonPrimitive(bits(MaterialTables.hypot(x, y)))))
            }
            for ((x, y, s) in listOf(Triple(0, 0, 3), Triple(1, 0, 3), Triple(0, 1, 3), Triple(4200000, 4200000, 4), Triple(-1, -7, 5), Triple(Int.MAX_VALUE, Int.MIN_VALUE, 3))) {
                add(ParityCase("hash $x $y $s", op("hash", mapOf("x" to JsonPrimitive(x), "y" to JsonPrimitive(y), "s" to JsonPrimitive(s))), JsonPrimitive(bits(MaterialTables.ih(x, y, s)))))
            }
            // The settings that move the picture, each by itself, and a paper that takes dark ink.
            val settings = listOf(
                "as chosen" to "{}",
                "a light ground" to """{"ground":0.9}""",
                "bold" to """{"boldness":1.0,"farScale":6.0}""",
                "faint" to """{"boldness":0.0,"farScale":1.0,"intensity":0.2}""",
                "many specks" to """{"specks":0.18}""",
                "a coarse pixel" to """{"pixel":3.0}""",
                "whole pixels" to """{"character":0.0}""",
                "half a character" to """{"character":0.5}""",
                "a slanted band" to """{"band":{"every":12.0,"width":0.8,"angle":35.0,"strength":0.7}}""",
                "a band the other way" to """{"band":{"every":9.0,"width":0.3,"angle":-120.0,"strength":1.0}}""",
                "loud inks" to """{"inkA":{"hue":20.0,"chroma":0.12},"inkB":{"hue":250.0,"chroma":0.15}}""",
                "no reactions" to """{"react":{"part":{"on":false},"wake":{"on":false},"light":{"on":false}}}""",
                "near reactions" to """{"react":{"part":{"on":true,"s":1.0,"r":0.0},"wake":{"on":true,"s":1.0,"r":60.0},"light":{"on":true,"s":1.0,"r":40.0}}}""",
                "out of bounds" to """{"ground":7.0,"boldness":-3.0,"specks":9.0,"pixel":0.0,"intensity":44.0,"character":-2.0}""",
            )
            for ((name, text) in settings) {
                for (recede in listOf(false, true)) {
                    add(ParityCase("flat: $name${if (recede) ", receded" else ""}", op("flat", mapOf("settings" to JsonPrimitive(text), "recede" to JsonPrimitive(recede))), JsonPrimitive(hex(MaterialTile.flat(material(text), recede)))))
                }
                add(story("tile: $name", 118, 83, 1.0, text, still() + moving(3) { i -> if (i == 2) Move(STEP, 133.0, at = listOf(40.0, 30.0, 1.0, -0.3, -0.2)) else null }))
            }
            for ((name, size, k) in listOf(Triple("a small window", 40 to 24, 1.0), Triple("at one and a half", 151 to 90, 1.5), Triple("a phone", 270 to 420, 2.625), Triple("a fraction of a cell", 97 to 61, 1.25), Triple("four a dp", 320 to 200, 4.0))) {
                add(story("tile: $name", size.first, size.second, k, "{}", still() + moving(2)))
            }
            // A menu held, a second beside it, both let go; a dialog over it, and the ground come back.
            val menu = listOf(20.0, 12.0, 40.0, 22.0)
            val tip = listOf(70.0, 50.0, 18.5, 9.25)
            add(story("tile: held", 118, 83, 1.0, "{}", still(Move(0.0, 0.0, holds = listOf(menu)), Move(0.0, 0.0, holds = listOf(menu, tip)), Move(0.0, 0.0, holds = listOf(tip)), Move(0.0, 0.0, holds = emptyList()))))
            add(story("tile: receded", 118, 83, 1.0, "{}", still(Move(0.0, 0.0, recede = true), Move(0.0, 0.0, holds = listOf(menu)), Move(0.0, 0.0, recede = false), Move(STEP, 66.0))))
            // The pointer comes, moves on, rests past three seconds, leaves; the wake ages and the light goes out slowly.
            add(story("tile: a pointer", 236, 166, 1.0, """{"react":{"part":{"on":true,"s":1.0,"r":0.0},"wake":{"on":true,"s":1.0,"r":60.0},"light":{"on":true,"s":1.0,"r":60.0}}}""", still() + moving(14) { i ->
                when {
                    i <= 6 -> Move(STEP, i * 66.0, at = listOf(20.0 + i * 24.0, 40.0 + i * 9.0, 1.0, i / 7.0 - 0.5, 0.25))
                    i == 7 -> Move(STEP, 1500.0)
                    i == 8 -> Move(STEP, 3500.0)
                    // Beside the last point of its wake, which is gone by now.
                    i == 9 -> Move(STEP, 3566.0, at = listOf(166.0, 95.0, 1.0, 0.0, 0.0))
                    i == 10 -> Move(STEP, 3632.0, leave = true)
                    i == 12 -> Move(STEP, 3764.0, at = listOf(5.0, 5.0, 0.0, -1.0, -1.0))
                    else -> Move(STEP, 3000.0 + i * 66.0)
                }
            }))
            // More points than the trail keeps, close together and far apart.
            add(story("tile: a long wake", 160, 120, 1.0, """{"react":{"wake":{"on":true,"s":1.0,"r":30.0}}}""", still() + moving(45) { i ->
                // Nine dp a step, there and back across the window: past the eight the trail asks, and more than it keeps.
                Move(STEP, i * 20.0, at = listOf(if (i <= 16) 9.0 * i else 9.0 * (32 - i % 32), 2.5 * i, 1.0, 0.0, 0.0))
            }))
            // A hand that hardly moves adds nothing to its wake, which ages under it.
            add(story("tile: a small move", 160, 120, 1.0, """{"react":{"wake":{"on":true,"s":1.0,"r":60.0}}}""", still() + moving(6) { i ->
                Move(STEP, i * 240.0, at = listOf(70.0 + 1.5 * i, 60.0, 1.0, 0.0, 0.0))
            }))
            // The band crosses, and comes again.
            add(story("tile: a band come again", 118, 83, 1.0, """{"band":{"every":8.0,"width":0.3,"angle":0.0,"strength":1.0}}""", still() + moving(9) { i -> Move(1.1, i * 66.0) }))
            add(story("tile: a phone tilted", 135, 210, 1.3125, "{}", still(Move(STEP, 66.0, tilt = listOf(0.8, -0.4)), Move(STEP, 133.0, tilt = listOf(-1.0, 1.0)), Move(STEP, 200.0))))
        },
    )
}
