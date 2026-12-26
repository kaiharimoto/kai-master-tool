package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskContext
import com.kaiharimoto.mastertool.core.input.DeskMouse
import com.kaiharimoto.mastertool.core.input.DeskScope
import com.kaiharimoto.mastertool.core.input.DeskShortcut
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.DeskTouch
import com.kaiharimoto.mastertool.core.input.KeyChord
import com.kaiharimoto.mastertool.core.input.MouseAction
import com.kaiharimoto.mastertool.core.input.MouseGesture
import com.kaiharimoto.mastertool.core.input.MouseTarget
import com.kaiharimoto.mastertool.core.input.TouchGesture
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.IdentityHashMap

/**
 * The desk's three input tables (R3, `docs/perf/RUST-PLAN.md`): the keyboard (`DeskShortcuts`), the mouse (`DeskMouse`)
 * and a finger (`DeskTouch`), each as data and the pure functions that read it. The Rust port's tables are held equal to
 * these, row for row, and its resolvers to these answers.
 *
 * A context (`DeskContext`) is given in two ways. By name, as a test writes one: only the flags set, the rest the data
 * class's defaults (`onBuilder` and `ai` are true). Or as a number, for the questions asked over many contexts at once:
 * bit `i` is the `i`-th property of `DeskContext` in its declared order ([FLAGS]), every flag given. The `bits` cases
 * spell the numbering out, so the runner's reading of a number is held too.
 *
 * Over every one of the 2^14 contexts, `live` is answered in blocks of 256 as a SHA-256 of the rows live in each
 * context: the whole function, in a few lines. The named contexts answer the same thing in rows, to read.
 */
internal object ParityInput {
    fun lanes(): List<ParityLane> = listOf(deskShortcuts(), deskMouse(), deskTouch())

    // ---------------------------------------------------------------------------------------------------------
    // Contexts and chords as JSON.
    // ---------------------------------------------------------------------------------------------------------

    /** `DeskContext`'s properties in their declared order: bit `i` of a context's number is the `i`-th. */
    private val FLAGS = listOf(
        "textInputFocused", "searchFocused", "overlayOpen", "onBuilder", "ai", "onPresent", "presenting", "onDuel",
        "replaying", "choosing", "onWorld", "onShootout", "onMapper", "browserInFront",
    )

    private fun set(c: DeskContext, flag: String, on: Boolean): DeskContext = when (flag) {
        "textInputFocused" -> c.copy(textInputFocused = on)
        "searchFocused" -> c.copy(searchFocused = on)
        "overlayOpen" -> c.copy(overlayOpen = on)
        "onBuilder" -> c.copy(onBuilder = on)
        "ai" -> c.copy(ai = on)
        "onPresent" -> c.copy(onPresent = on)
        "presenting" -> c.copy(presenting = on)
        "onDuel" -> c.copy(onDuel = on)
        "replaying" -> c.copy(replaying = on)
        "choosing" -> c.copy(choosing = on)
        "onWorld" -> c.copy(onWorld = on)
        "onShootout" -> c.copy(onShootout = on)
        "onMapper" -> c.copy(onMapper = on)
        "browserInFront" -> c.copy(browserInFront = on)
        else -> error("DeskContext has no $flag")
    }

    private fun values(c: DeskContext): List<Boolean> = listOf(
        c.textInputFocused, c.searchFocused, c.overlayOpen, c.onBuilder, c.ai, c.onPresent, c.presenting, c.onDuel,
        c.replaying, c.choosing, c.onWorld, c.onShootout, c.onMapper, c.browserInFront,
    )

    private fun contextJson(c: DeskContext): JsonObject = buildJsonObject { FLAGS.zip(values(c)).forEach { (flag, on) -> put(flag, on) } }

    internal fun fromBits(bits: Int): DeskContext = FLAGS.foldIndexed(DeskContext()) { i, c, flag -> set(c, flag, (bits shr i) and 1 == 1) }

    internal fun bit(vararg flags: String): Int = flags.fold(0) { bits, flag -> bits or (1 shl FLAGS.indexOf(flag).also { require(it >= 0) { flag } }) }

    private fun named(flags: Map<String, Boolean>): DeskContext = flags.entries.fold(DeskContext()) { c, (flag, on) -> set(c, flag, on) }

    private fun flagsJson(flags: Map<String, Boolean>): JsonObject = buildJsonObject { flags.forEach { (flag, on) -> put(flag, on) } }

    private fun chord(key: String, ctrl: Boolean = false, shift: Boolean = false, alt: Boolean = false) = KeyChord(key, ctrl = ctrl, shift = shift, alt = alt)

    private fun chordJson(c: KeyChord): JsonObject = buildJsonObject { put("key", c.key); put("ctrl", c.ctrl); put("shift", c.shift); put("alt", c.alt) }

    private fun floatBits(f: Float): String = java.lang.Integer.toHexString(f.toRawBits()).padStart(8, '0')

    // ---------------------------------------------------------------------------------------------------------
    // DeskShortcuts (core/input/DeskShortcuts.kt): the keyboard.
    // ---------------------------------------------------------------------------------------------------------

    private val rows: List<DeskShortcut> get() = DeskShortcuts.all

    /** Each row by itself, not by equality: two rows that were equal would still be two rows. */
    private val index: IdentityHashMap<DeskShortcut, Int> by lazy { IdentityHashMap<DeskShortcut, Int>().also { m -> rows.forEachIndexed { i, row -> m[row] = i } } }

    private fun rowJson(row: DeskShortcut): JsonObject = buildJsonObject {
        put("chord", chordJson(row.chord))
        put("action", row.action.name)
        put("scope", row.scope.name)
        put("description", row.description)
        put("allowedInTextInput", row.allowedInTextInput)
        put("repeatable", row.repeatable)
        put("hold", row.hold)
        put("yieldsToTabs", row.yieldsToTabs)
    }

    private fun liveRows(c: DeskContext): List<Int> = DeskShortcuts.live(c).map { index.getValue(it) }

    private fun names(actions: Collection<DeskAction>): JsonArray = buildJsonArray { actions.forEach { add(it.name) } }

    /** Contexts by name: what a page and what is on it set, from the defaults. */
    private val namedContexts: List<Pair<String, Map<String, Boolean>>> = run {
        val pages = listOf("onPresent", "onDuel", "onWorld", "onShootout", "onMapper")
        val off = FLAGS.associateWith { false }
        listOf(
            "the builder" to mapOf(),
            "typing a deck name" to mapOf("textInputFocused" to true),
            "searching the pool" to mapOf("textInputFocused" to true, "searchFocused" to true),
            "the search field focused and no text field" to mapOf("searchFocused" to true),
            "covered" to mapOf("overlayOpen" to true),
            "covered while searching" to mapOf("overlayOpen" to true, "textInputFocused" to true, "searchFocused" to true),
            "the builder with Ai off" to mapOf("ai" to false),
            "typing a deck name with Ai off" to mapOf("ai" to false, "textInputFocused" to true),
            "the decks page" to mapOf("onBuilder" to false),
            "the decks page, typing" to mapOf("onBuilder" to false, "textInputFocused" to true),
            "the decks page, searching" to mapOf("onBuilder" to false, "textInputFocused" to true, "searchFocused" to true),
            "editing slides" to mapOf("onBuilder" to false, "onPresent" to true),
            "typing on a slide" to mapOf("onBuilder" to false, "onPresent" to true, "textInputFocused" to true),
            "editing slides with Ai off" to mapOf("onBuilder" to false, "onPresent" to true, "ai" to false),
            "editing slides, covered" to mapOf("onBuilder" to false, "onPresent" to true, "overlayOpen" to true),
            "slides with the builder still set" to mapOf("onPresent" to true),
            "presenting" to mapOf("onBuilder" to false, "onPresent" to true, "presenting" to true),
            "presenting, typing" to mapOf("onBuilder" to false, "onPresent" to true, "presenting" to true, "textInputFocused" to true),
            "presenting, covered" to mapOf("onBuilder" to false, "onPresent" to true, "presenting" to true, "overlayOpen" to true),
            "presenting over the builder" to mapOf("presenting" to true),
            "presenting with no page" to mapOf("onBuilder" to false, "presenting" to true),
            "the duel" to mapOf("onBuilder" to false, "onDuel" to true),
            "the duel with Ai off" to mapOf("onBuilder" to false, "onDuel" to true, "ai" to false),
            "the duel, typing" to mapOf("onBuilder" to false, "onDuel" to true, "textInputFocused" to true),
            "the duel, typing with Ai off" to mapOf("onBuilder" to false, "onDuel" to true, "textInputFocused" to true, "ai" to false),
            "the duel, covered" to mapOf("onBuilder" to false, "onDuel" to true, "overlayOpen" to true),
            "the duel with the builder still set" to mapOf("onDuel" to true),
            "a replay" to mapOf("onBuilder" to false, "onDuel" to true, "replaying" to true),
            "a replay, typing" to mapOf("onBuilder" to false, "onDuel" to true, "replaying" to true, "textInputFocused" to true),
            "a replay with Ai off" to mapOf("onBuilder" to false, "onDuel" to true, "replaying" to true, "ai" to false),
            "the Shortcut window" to mapOf("onBuilder" to false, "onDuel" to true, "choosing" to true),
            "the Shortcut window, typing" to mapOf("onBuilder" to false, "onDuel" to true, "choosing" to true, "textInputFocused" to true),
            "a replay while choosing" to mapOf("onBuilder" to false, "onDuel" to true, "replaying" to true, "choosing" to true),
            "the Shortcut window with the builder still set" to mapOf("onDuel" to true, "choosing" to true),
            "Ai World" to mapOf("onBuilder" to false, "onWorld" to true),
            "Ai World, typing" to mapOf("onBuilder" to false, "onWorld" to true, "textInputFocused" to true),
            "Ai World, covered" to mapOf("onBuilder" to false, "onWorld" to true, "overlayOpen" to true),
            "Ai World's Browser in front" to mapOf("onBuilder" to false, "onWorld" to true, "browserInFront" to true),
            "Ai World's Browser in front, typing" to mapOf("onBuilder" to false, "onWorld" to true, "browserInFront" to true, "textInputFocused" to true),
            "Ai World's Browser in front, covered" to mapOf("onBuilder" to false, "onWorld" to true, "browserInFront" to true, "overlayOpen" to true),
            "Ai World's Browser in front with the builder still set" to mapOf("onWorld" to true, "browserInFront" to true),
            "the Browser in front off Ai World" to mapOf("onBuilder" to false, "browserInFront" to true),
            "Ai World's Browser in front with Ai off" to mapOf("onBuilder" to false, "onWorld" to true, "browserInFront" to true, "ai" to false),
            "a Shootout" to mapOf("onBuilder" to false, "onShootout" to true),
            "a Shootout, typing" to mapOf("onBuilder" to false, "onShootout" to true, "textInputFocused" to true),
            "a Shootout, covered" to mapOf("onBuilder" to false, "onShootout" to true, "overlayOpen" to true),
            "a Shootout with Ai off" to mapOf("onBuilder" to false, "onShootout" to true, "ai" to false),
            "a Shootout with the builder still set" to mapOf("onShootout" to true),
            "Gameplay Mapper" to mapOf("onBuilder" to false, "onMapper" to true),
            "Gameplay Mapper, typing" to mapOf("onBuilder" to false, "onMapper" to true, "textInputFocused" to true),
            "Gameplay Mapper, covered" to mapOf("onBuilder" to false, "onMapper" to true, "overlayOpen" to true),
            "Gameplay Mapper with the builder still set" to mapOf("onMapper" to true),
            "every page at once" to (pages.associateWith { true } + ("onBuilder" to false)),
            "every page at once with the builder" to pages.associateWith { true },
            "every page at once, typing" to (pages.associateWith { true } + mapOf("onBuilder" to false, "textInputFocused" to true)),
            "every flag set" to FLAGS.associateWith { true },
            "every flag clear" to off,
        ) + FLAGS.map { flag -> "only $flag set" to (off + (flag to true)) } +
            FLAGS.map { flag -> "$flag turned from the default" to mapOf(flag to !values(DeskContext())[FLAGS.indexOf(flag)]) }
    }

    /** Single questions, each a chord in a context by name, after `DeskShortcutsTest` and the scopes' edges. */
    private val resolves: List<Pair<KeyChord, Map<String, Boolean>>> = run {
        val builder = mapOf<String, Boolean>()
        val typing = mapOf("textInputFocused" to true)
        val searching = mapOf("textInputFocused" to true, "searchFocused" to true)
        val covered = mapOf("overlayOpen" to true)
        val decks = mapOf("onBuilder" to false)
        val slides = mapOf("onBuilder" to false, "onPresent" to true)
        val typingOnASlide = slides + ("textInputFocused" to true)
        val presenting = slides + ("presenting" to true)
        val duel = mapOf("onBuilder" to false, "onDuel" to true)
        val replay = duel + ("replaying" to true)
        val choosing = duel + ("choosing" to true)
        val world = mapOf("onBuilder" to false, "onWorld" to true)
        val browser = world + ("browserInFront" to true)
        val shootout = mapOf("onBuilder" to false, "onShootout" to true)
        val mapper = mapOf("onBuilder" to false, "onMapper" to true)
        listOf(
            chord("k", ctrl = true) to covered,
            chord("k", ctrl = true) to presenting,
            chord("escape") to typing,
            chord("escape") to (covered + typing),
            chord("e", ctrl = true, shift = true) to covered,
            chord("e", ctrl = true, shift = true) to typing,
            chord("3", ctrl = true) to typing,
            chord("comma", ctrl = true) to searching,
            chord("2", ctrl = true) to covered,
            chord("2", ctrl = true) to presenting,
            chord("b") to covered,
            chord("b") to typing,
            chord("b") to builder,
            chord("i") to searching,
            chord("delete") to searching,
            chord("delete") to builder,
            chord("k") to builder,
            chord("down") to searching,
            chord("enter") to searching,
            chord("enter", shift = true) to searching,
            chord("enter") to typing,
            chord("enter") to builder,
            chord("up") to builder,
            chord("z", ctrl = true) to decks,
            chord("enter") to decks,
            chord("s", ctrl = true) to decks,
            chord("s", ctrl = true) to presenting,
            chord("6", ctrl = true) to builder,
            chord("f5") to slides,
            chord("f5") to builder,
            chord("z", ctrl = true) to slides,
            chord("left") to slides,
            chord("b", ctrl = true) to typingOnASlide,
            chord("b", ctrl = true) to builder,
            chord("delete") to typingOnASlide,
            chord("i", ctrl = true) to slides,
            chord("pagedown") to presenting,
            chord("space") to presenting,
            chord("left") to (builder + ("presenting" to true)),
            chord("space") to (builder + ("presenting" to true)),
            chord("left", shift = true) to presenting,
            chord("y") to duel,
            chord("y") to (duel + ("ai" to false)),
            chord("y", shift = true) to (duel + ("ai" to false)),
            chord("i", ctrl = true) to (builder + ("ai" to false)),
            chord("m") to duel,
            chord("m") to (duel + typing),
            chord("m", alt = true) to (duel + typing),
            chord("l", ctrl = true) to (duel + typing),
            chord("l", ctrl = true) to world,
            chord("left") to replay,
            chord("s", alt = true) to replay,
            chord("enter") to choosing,
            chord("z", ctrl = true) to choosing,
            chord("z", ctrl = true) to (replay + ("choosing" to true)),
            chord("1", ctrl = true) to browser,
            chord("1", ctrl = true) to world,
            chord("1", ctrl = true) to (browser + ("onBuilder" to true)),
            chord("1", ctrl = true) to (browser + ("overlayOpen" to true)),
            chord("m", ctrl = true, shift = true) to browser,
            chord("1") to shootout,
            chord("1") to builder,
            chord("1") to (shootout + typing),
            chord("period", ctrl = true) to shootout,
            chord("period", ctrl = true) to mapper,
            chord("minus") to mapper,
            chord("K") to builder,
            chord("k", ctrl = true, alt = true) to builder,
        )
    }

    /** Chords the table does not hold: near misses of ones it does. */
    private val strangers = listOf(
        chord("K"), chord("K", ctrl = true), chord("Escape"), chord("esc"), chord(""), chord("f12"), chord("plus"),
        chord("k", ctrl = true, alt = true), chord("z", ctrl = true, shift = true, alt = true), chord("escape", shift = true),
        chord("y", alt = true), chord("left", ctrl = true, shift = true, alt = true), chord("0", ctrl = true, shift = true),
        chord("space", alt = true), chord("period"), chord("enter", ctrl = true, shift = true),
    )

    private fun deskShortcuts(): ParityLane {
        val chords = (rows.map { it.chord } + strangers).distinct()
        val keys = (rows.map { it.chord.key } + listOf("f12", "Escape", "esc", "", "plus", "numpadenter", "PageUp", "page up", "f2", "1a")).distinct()
        // The pages one at a time, each with what may be on it. A page with the builder still set, and a covered window,
        // are the live blocks' and the named contexts' to ask: they hold the same few rows.
        val pages = listOf(0, bit("onBuilder"), bit("onPresent"), bit("onDuel"), bit("onWorld"), bit("onShootout"), bit("onMapper"))
        val with = listOf(0, bit("searchFocused"), bit("presenting"), bit("replaying"), bit("choosing"), bit("replaying", "choosing"), bit("browserInFront"))
        val toggles = listOf(bit("textInputFocused"), bit("ai"))
        val random = SplitMix(0x3e5c)
        return ParityLane(
            "desk-shortcuts",
            "com.kaiharimoto.mastertool.core.input.DeskShortcuts: all, resolve, resolveShortcut, live, chordFor, kbd; DeskAction, DeskScope, DeskContext",
            buildList {
                add(ParityCase("actions", buildJsonObject { put("op", "actions") }, buildJsonObject { put("names", names(DeskAction.entries)) }))
                add(ParityCase("scopes", buildJsonObject { put("op", "scopes") }, buildJsonObject {
                    put("scopes", buildJsonArray { DeskScope.entries.forEach { s -> add(buildJsonObject { put("name", s.name); put("heading", s.heading) }) } })
                }))
                add(ParityCase("sets", buildJsonObject { put("op", "sets") }, buildJsonObject {
                    put("ai", names(DeskAction.AI)); put("held", names(DeskAction.HELD)); put("withoutAi", names(DeskAction.WITHOUT_AI)); put("personOnly", names(DeskAction.PERSON_ONLY))
                }))
                add(ParityCase("the default context", buildJsonObject { put("op", "defaultContext") }, contextJson(DeskContext())))
                add(ParityCase("the Mac's glyphs", buildJsonObject { put("op", "macGlyphs") }, buildJsonObject {
                    put("command", DeskShortcuts.MAC_COMMAND); put("shift", DeskShortcuts.MAC_SHIFT); put("option", DeskShortcuts.MAC_OPTION)
                }))
                add(ParityCase("the table", buildJsonObject { put("op", "table") }, buildJsonObject { put("rows", rows.size) }))
                rows.forEachIndexed { i, row ->
                    add(ParityCase("row $i", buildJsonObject { put("op", "row"); put("index", i) }, rowJson(row)))
                }
                DeskAction.entries.forEach { action ->
                    add(ParityCase("action ${action.name}", buildJsonObject { put("op", "action"); put("name", action.name) }, buildJsonObject {
                        put("chordFor", DeskShortcuts.chordFor(action)?.let(::chordJson) ?: JsonNull)
                        put("aiMayRun", DeskAction.aiMayRun(action))
                    }))
                }
                (listOf(0) + FLAGS.indices.map { 1 shl it } + listOf((1 shl FLAGS.size) - 1, random.below(1 shl FLAGS.size), random.below(1 shl FLAGS.size))).forEach { bits ->
                    add(ParityCase("bits $bits", buildJsonObject { put("op", "bits"); put("bits", bits) }, contextJson(fromBits(bits))))
                }
                namedContexts.forEach { (name, flags) ->
                    add(ParityCase("live: $name", buildJsonObject { put("op", "live"); put("context", flagsJson(flags)) }, buildJsonObject {
                        put("rows", buildJsonArray { liveRows(named(flags)).forEach { add(it) } })
                    }))
                }
                // Every context, 256 at a time: the rows live in each, a line a context, by their SHA-256.
                for (from in 0 until (1 shl FLAGS.size) step 256) {
                    val lines = StringBuilder()
                    var total = 0
                    for (bits in from until from + 256) {
                        val live = liveRows(fromBits(bits))
                        total += live.size
                        lines.append(live.joinToString(",")).append('\n')
                    }
                    add(ParityCase("live block ${from / 256}", buildJsonObject { put("op", "liveBlock"); put("from", from); put("count", 256) }, buildJsonObject {
                        put("total", total); put("sha256", ParityJson.sha256(lines.toString().encodeToByteArray()))
                    }))
                }
                resolves.forEachIndexed { i, (c, flags) ->
                    val context = named(flags)
                    add(ParityCase("resolve $i", buildJsonObject { put("op", "resolve"); put("chord", chordJson(c)); put("context", flagsJson(flags)) }, buildJsonObject {
                        put("action", DeskShortcuts.resolve(c, context)?.name?.let(::JsonPrimitive) ?: JsonNull)
                        put("row", DeskShortcuts.resolveShortcut(c, context)?.let { JsonPrimitive(index.getValue(it)) } ?: JsonNull)
                    }))
                }
                // Each chord over every page and what may be on it, typing or not, with Ai on and off: the row and the action
                // each context resolves, counted by row and in full by their SHA-256.
                chords.forEachIndexed { i, c ->
                    val counts = sortedMapOf<Int, Int>()
                    var none = 0
                    val lines = StringBuilder()
                    for (page in pages) for (extra in with) for (t in 0 until (1 shl toggles.size)) {
                        val bits = toggles.foldIndexed(page or extra) { j, b, toggle -> if ((t shr j) and 1 == 1) b or toggle else b }
                        val context = fromBits(bits)
                        val row = DeskShortcuts.resolveShortcut(c, context)?.let { index.getValue(it) }
                        if (row == null) none++ else counts[row] = (counts[row] ?: 0) + 1
                        lines.append(row ?: -1).append(':').append(DeskShortcuts.resolve(c, context)?.name ?: "-").append('\n')
                    }
                    add(ParityCase("chord $i", buildJsonObject {
                        put("op", "across"); put("chord", chordJson(c))
                        put("pages", buildJsonArray { pages.forEach { add(it) } }); put("with", buildJsonArray { with.forEach { add(it) } })
                        put("toggles", buildJsonArray { toggles.forEach { add(it) } })
                    }, buildJsonObject {
                        put("rows", buildJsonArray { counts.forEach { (row, n) -> add(buildJsonArray { add(row); add(n) }) } })
                        put("none", none)
                        put("sha256", ParityJson.sha256(lines.toString().encodeToByteArray()))
                    }))
                }
                // `kbd` for every key the table uses and a few it does not, under every set of modifiers: bit 0 Ctrl,
                // bit 1 Shift, bit 2 Alt.
                keys.forEach { key ->
                    add(ParityCase("kbd \"$key\"", buildJsonObject { put("op", "kbd"); put("key", key) }, buildJsonObject {
                        for ((label, mac) in listOf("plain" to false, "mac" to true)) {
                            put(label, buildJsonArray { for (m in 0 until 8) add(DeskShortcuts.kbd(KeyChord(key, ctrl = m and 1 != 0, shift = m and 2 != 0, alt = m and 4 != 0), mac)) })
                        }
                    }))
                }
            },
        )
    }

    // ---------------------------------------------------------------------------------------------------------
    // DeskMouse (core/input/DeskMouse.kt): the mouse.
    // ---------------------------------------------------------------------------------------------------------

    private fun deskMouse() = ParityLane(
        "desk-mouse", "com.kaiharimoto.mastertool.core.input.DeskMouse: all, resolve, forPool, gestureFor; MouseTarget, MouseGesture, MouseAction",
        buildList {
            add(ParityCase("targets", buildJsonObject { put("op", "targets") }, buildJsonObject {
                put("targets", buildJsonArray { MouseTarget.entries.forEach { t -> add(buildJsonObject { put("name", t.name); put("heading", t.heading) }) } })
            }))
            add(ParityCase("gestures", buildJsonObject { put("op", "gestures") }, buildJsonObject {
                put("gestures", buildJsonArray { MouseGesture.entries.forEach { g -> add(buildJsonObject { put("name", g.name); put("label", g.label) }) } })
            }))
            add(ParityCase("actions", buildJsonObject { put("op", "actions") }, buildJsonObject { put("names", buildJsonArray { MouseAction.entries.forEach { add(it.name) } }) }))
            add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                put("holdMs", DeskMouse.HOLD_MS); put("doubleClickMs", DeskMouse.DOUBLE_CLICK_MS)
            }))
            add(ParityCase("the table", buildJsonObject { put("op", "table") }, buildJsonObject { put("rows", DeskMouse.all.size) }))
            DeskMouse.all.forEachIndexed { i, b ->
                add(ParityCase("row $i", buildJsonObject { put("op", "row"); put("index", i) }, buildJsonObject {
                    put("target", b.target.name); put("gesture", b.gesture.name); put("action", b.action.name); put("description", b.description)
                }))
            }
            for (target in MouseTarget.entries) for (gesture in MouseGesture.entries) {
                add(ParityCase("resolve ${target.name} ${gesture.name}", buildJsonObject { put("op", "resolve"); put("target", target.name); put("gesture", gesture.name) }, buildJsonObject {
                    put("action", DeskMouse.resolve(target, gesture)?.name?.let(::JsonPrimitive) ?: JsonNull)
                }))
            }
            for (target in MouseTarget.entries) for (action in MouseAction.entries) {
                add(ParityCase("gestureFor ${target.name} ${action.name}", buildJsonObject { put("op", "gestureFor"); put("target", target.name); put("action", action.name) }, buildJsonObject {
                    put("gesture", DeskMouse.gestureFor(target, action)?.name?.let(::JsonPrimitive) ?: JsonNull)
                }))
            }
            for (action in MouseAction.entries) for (sideFirst in listOf(false, true)) {
                add(ParityCase("forPool ${action.name} $sideFirst", buildJsonObject { put("op", "forPool"); put("action", action.name); put("sideFirst", sideFirst) }, buildJsonObject {
                    put("action", DeskMouse.forPool(action, sideFirst).name)
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeskTouch (core/input/DeskTouch.kt): a finger. Its times are Longs, which wrap, and its distances Floats, given
    // as their bits.
    // ---------------------------------------------------------------------------------------------------------

    private fun deskTouch(): ParityLane {
        val random = SplitMix(0x70c4)
        val randomFloat = { Float.fromBits(random.next().toInt()) }
        val holds = listOf(Long.MIN_VALUE, Long.MIN_VALUE + 1, -500L, -1L, 0L, 1L, 299L, 300L, 399L, 400L, 401L, 450L, 500L, 1_000L,
            Int.MAX_VALUE.toLong(), Long.MAX_VALUE - 1, Long.MAX_VALUE) + List(6) { random.next() }
        // down, up, travel, slop, hold
        class Tap(val down: Long, val up: Long, val travel: Float, val slop: Float, val hold: Long)
        val taps = listOf(
            Tap(0, 120, 3f, 8f, 400), Tap(0, 900, 3f, 8f, 400), Tap(0, 120, 30f, 8f, 400),
            Tap(0, 550, 0f, 0f, 400), Tap(0, 551, 0f, 0f, 400), Tap(0, 549, 0f, 0f, 400), Tap(1_000, 1_550, 1f, 1f, 400),
            Tap(100, 0, 0f, 8f, 400), Tap(0, 0, 8f, 8f, 0), Tap(0, 0, Math.nextUp(8f), 8f, 0), Tap(0, 150, 0f, 0f, 0), Tap(0, 151, 0f, 0f, 0),
            Tap(0, 0, -0f, 0f, 0), Tap(0, 0, 0f, -0f, 0), Tap(0, 0, Float.NaN, 8f, 0), Tap(0, 0, 3f, Float.NaN, 0),
            Tap(0, 0, Float.POSITIVE_INFINITY, Float.POSITIVE_INFINITY, 0), Tap(0, 0, Float.NEGATIVE_INFINITY, -1f, 0),
            Tap(0, -151, 0f, 0f, -301), Tap(0, -150, 0f, 0f, -300), Tap(-200, -50, 0f, 0f, 0),
            // Long arithmetic wraps: up - down, and hold + 150, past either end.
            Tap(Long.MIN_VALUE, 0, 0f, 0f, 400), Tap(0, Long.MIN_VALUE, 0f, 0f, 400), Tap(-1, Long.MAX_VALUE, 0f, 0f, 400),
            Tap(1, Long.MIN_VALUE, 0f, 0f, 400), Tap(Long.MAX_VALUE, Long.MIN_VALUE, 0f, 0f, 400), Tap(Long.MIN_VALUE, Long.MAX_VALUE, 0f, 0f, 400),
            Tap(0, 120, 0f, 0f, Long.MAX_VALUE), Tap(0, 120, 0f, 0f, Long.MAX_VALUE - 150), Tap(0, 120, 0f, 0f, Long.MAX_VALUE - 149),
            Tap(0, Long.MIN_VALUE, 0f, 0f, Long.MIN_VALUE), Tap(0, 0, 0f, 0f, Long.MIN_VALUE), Tap(0, -200, 0f, 0f, Long.MIN_VALUE),
        ) + List(24) { Tap(random.next(), random.next(), randomFloat(), randomFloat(), random.next()) } +
            List(24) { val down = random.below(5_000).toLong(); Tap(down, down + random.below(1_200), random.below(40).toFloat() / 2, random.below(30).toFloat() / 2, random.below(800).toLong()) }
        // dx, dy: the finger's cone and the mouse's, exactly at their edges and either side, then anything at all.
        val dys = listOf(0f, -0f, 1f, -1f, 4f, 10f, 20f, -20f, 0.766f, 1e-3f, Float.MIN_VALUE, 1e30f, Float.MAX_VALUE, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, Float.NaN)
        val pairs = listOf(4f to 20f, 20f to 4f, 0.643f to 0.766f, 0f to 20f, 0f to 0f, -0f to 0f, 7f to 10f, Float.NaN to 0f, Float.NaN to Float.NaN, 1f to Float.NaN) +
            dys.flatMap { dy ->
                val cone = DeskTouch.PICK_UP_RATIO * kotlin.math.abs(dy)
                val level = kotlin.math.abs(dy)
                listOf(cone to dy, Math.nextDown(cone) to dy, Math.nextUp(cone) to dy, -cone to dy, level to dy, Math.nextDown(level) to dy, -Math.nextDown(level) to dy)
            } + List(24) { randomFloat() to randomFloat() } + List(16) { (random.below(400) - 200).toFloat() / 8 to (random.below(400) - 200).toFloat() / 8 }
        return ParityLane(
            "desk-touch", "com.kaiharimoto.mastertool.core.input.DeskTouch: all, window, windowAction, resolve, holdMs, isTap, picksUp and its constants; TouchGesture",
            buildList {
                add(ParityCase("gestures", buildJsonObject { put("op", "gestures") }, buildJsonObject {
                    put("gestures", buildJsonArray { TouchGesture.entries.forEach { g -> add(buildJsonObject { put("name", g.name); put("label", g.label) }) } })
                }))
                add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                    put("doubleTapMs", DeskTouch.DOUBLE_TAP_MS); put("chipDelayMs", DeskTouch.CHIP_DELAY_MS); put("labelLingerMs", DeskTouch.LABEL_LINGER_MS)
                    put("chipMinCardDp", floatBits(DeskTouch.CHIP_MIN_CARD_DP)); put("pressEchoMs", DeskTouch.PRESS_ECHO_MS); put("phoneViewMs", DeskTouch.PHONE_VIEW_MS)
                    put("phoneTap", DeskTouch.PHONE_TAP); put("revealMs", DeskTouch.REVEAL_MS); put("minHoldMs", DeskTouch.MIN_HOLD_MS)
                    put("pickUpRatio", floatBits(DeskTouch.PICK_UP_RATIO))
                }))
                add(ParityCase("the tables", buildJsonObject { put("op", "tables") }, buildJsonObject { put("rows", DeskTouch.all.size); put("window", DeskTouch.window.size) }))
                DeskTouch.all.forEachIndexed { i, b ->
                    add(ParityCase("row $i", buildJsonObject { put("op", "row"); put("index", i) }, buildJsonObject {
                        put("target", b.target.name); put("gesture", b.gesture.name); put("action", b.action.name); put("description", b.description)
                    }))
                }
                DeskTouch.window.forEachIndexed { i, w ->
                    add(ParityCase("window $i", buildJsonObject { put("op", "window"); put("index", i) }, buildJsonObject {
                        put("gesture", w.gesture.name); put("action", w.action.name); put("description", w.description)
                    }))
                }
                // What each gesture does to what is on screen: in the keyboard's own contexts by name, a dialog open, a box that is
                // typed in and a page with nothing to undo among them; and over every context there is.
                namedContexts.forEach { (name, flags) ->
                    val context = named(flags)
                    add(ParityCase("windowAction: $name", buildJsonObject { put("op", "windowAction"); put("context", flagsJson(flags)) }, buildJsonObject {
                        put("actions", buildJsonArray { TouchGesture.entries.forEach { add(DeskTouch.windowAction(it, context)?.name?.let(::JsonPrimitive) ?: JsonNull) } })
                    }))
                }
                for (from in 0 until (1 shl FLAGS.size) step 256) {
                    val lines = StringBuilder()
                    var total = 0
                    for (bits in from until from + 256) {
                        val context = fromBits(bits)
                        val said = TouchGesture.entries.map { DeskTouch.windowAction(it, context)?.name.orEmpty() }
                        total += said.count { it.isNotEmpty() }
                        lines.append(said.joinToString(",")).append('\n')
                    }
                    add(ParityCase("windowAction block ${from / 256}", buildJsonObject { put("op", "windowActionBlock"); put("from", from); put("count", 256) }, buildJsonObject {
                        put("total", total); put("sha256", ParityJson.sha256(lines.toString().encodeToByteArray()))
                    }))
                }
                for (target in MouseTarget.entries) for (gesture in TouchGesture.entries) for (drafting in listOf(false, true)) {
                    add(ParityCase("resolve ${target.name} ${gesture.name} $drafting", buildJsonObject {
                        put("op", "resolve"); put("target", target.name); put("gesture", gesture.name); put("drafting", drafting)
                    }, buildJsonObject { put("action", DeskTouch.resolve(target, gesture, drafting)?.name?.let(::JsonPrimitive) ?: JsonNull) }))
                }
                holds.forEachIndexed { i, system ->
                    add(ParityCase("holdMs $i", buildJsonObject { put("op", "holdMs"); put("system", system) }, buildJsonObject { put("hold", DeskTouch.holdMs(system)) }))
                }
                taps.forEachIndexed { i, t ->
                    add(ParityCase("isTap $i", buildJsonObject {
                        put("op", "isTap"); put("down", t.down); put("up", t.up); put("travel", floatBits(t.travel)); put("slop", floatBits(t.slop)); put("hold", t.hold)
                    }, buildJsonObject { put("tap", DeskTouch.isTap(t.down, t.up, t.travel, t.slop, t.hold)) }))
                }
                // Each pair asked for the pool and the deck, by a finger and by a mouse, on a deck fitted and one that scrolls.
                pairs.forEachIndexed { i, (dx, dy) ->
                    add(ParityCase("picksUp $i", buildJsonObject { put("op", "picksUp"); put("dx", floatBits(dx)); put("dy", floatBits(dy)) }, buildJsonObject {
                        put("picksUp", buildJsonArray {
                            for (target in MouseTarget.entries) for (finger in listOf(true, false)) for (scrolls in listOf(false, true)) {
                                add(DeskTouch.picksUp(target, dx, dy, finger = finger, scrolls = scrolls))
                            }
                        })
                    }, note = "dx ${dx}, dy $dy"))
                }
            },
        )
    }
}
