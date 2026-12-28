package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.MouseButton
import androidx.compose.ui.test.MouseInjectionScope
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.WorldPrefs
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.DeskCodec
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.builder.BuilderScripts
import com.kaiharimoto.neue.builder.Draw
import com.kaiharimoto.neue.builder.Step
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.run
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.tools.card
import com.kaiharimoto.neue.world.WorldBarItems
import com.kaiharimoto.neue.world.Worlds
import com.kaiharimoto.neue.world.desk.WorldDeskPage
import com.kaiharimoto.neue.world.desk.WorldDeskState
import java.io.File
import javax.swing.SwingUtilities
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull

/**
 * What a person does in Ai World, a step after another, on the page itself: icons, windows, the taskbar, the launcher and what each
 * program holds pressed and written in, and after each step everything the page says, with the desktop and every file as it is kept.
 */
@OptIn(ExperimentalTestApi::class)
internal class WorldScript(private val n: Int, h: NeueHolders, test: ComposeUiTest) : PageScript(h, test, n) {
    private val d = Draw("WorldScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)
    private val world get() = h.world
    private val desk get() = h.world.desk
    private lateinit var focus: FocusManager

    private val scope = Worlds::class.java.getDeclaredField("scope").also { it.isAccessible = true }.get(h.world) as CoroutineScope

    private fun fields() = page.filter { it.field() && !pictured(it) }

    /** In a page's picture, a quarter of its size, which answers no hand. */
    private fun pictured(node: SemanticsNode) = (world.browser.overview || world.browser.peek != null) && node.boundsInRoot.height > 0f && node.boundsInRoot.height < 16f

    /** A card's name in a line of words, beside its picture there, which is pressed alike. */
    private fun linked(node: SemanticsNode) = own(node).isEmpty() && node.boundsInRoot.height < 40f

    /** What is pressed; the launcher's, the tray's and a dialog's own ground only keep a press from what is under them. */
    private fun others() = presses.filterNot { node -> desk.launcherOpen && node.boundsInRoot.width == 560f || own(node).let { it.firstOrNull() == "Notices" && "Clear" in it } || desk.dialog != null && node.boundsInRoot.height > 100f || pictured(node) || linked(node) }

    /** The window in front, where it stands on the page. */
    private fun front() = desk.desk.front?.let(desk.desk::window)?.takeIf { !it.minimised }

    private fun at(x: Double, y: Double) = desk.origin + Offset(x.toFloat(), y.toFloat())

    private fun pointer() = test.onNode(SemanticsMatcher("the page") { it.isRoot && it.id == page.first().id }, useUnmergedTree = true)

    private fun hand(at: Offset, how: String) {
        pointer().performMouseInput {
            moveTo(at)
            val button = if (how == "right") MouseButton.Secondary else MouseButton.Primary
            repeat(if (how == "double") 2 else 1) { press(button); advanceEventTime(40); release(button); advanceEventTime(40) }
            advanceEventTime(1_000)
            moveTo(Offset(wide - 2f, 2f))
        }
        test.waitForIdle()
    }

    /** Nothing of the World's under way any more, and the page drawn after it. */
    private fun worked() {
        test.waitForIdle()
        var still = 0
        val until = System.currentTimeMillis() + 30_000
        while (still < 3) {
            check(System.currentTimeMillis() < until) { "never done: running ${world.running}, ${scope.coroutineContext[Job]!!.children.toList()}" }
            if (!SwingUtilities.isEventDispatchThread()) SwingUtilities.invokeAndWait {}
            still = if (world.running != null || scope.coroutineContext[Job]!!.children.any { it.isActive }) 0 else still + 1
            Thread.sleep(1)
        }
        settled()
    }

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.WORLD; shown = true }
    }

    private val lines = listOf("help", "ls", "ls lib", "run openings.js", "run broken.js", "cat README.md", "cat zzz", "js 6 * 7", "open notes/plan.md", "tool", "zzz", "")
    private val said = listOf("open", "lamp", "zzz", "", "notes/new.md", "lib/more.js", "../out.md", "world://home", "world://board/b2", "3", "README.md", " two ", "Second")

    private fun next(): Step {
        val others = others()
        // The effects are another page's ground, and Settings another page.
        val ways = others.indices.filter { !off(others[it]) && own(others[it]).none { w -> w == "Effects" || w.startsWith("World settings") } && others[it].boundsInRoot.height > 0f }
        fun press() = if (ways.isEmpty()) listOf("back") else listOf("press", d.of(ways), d.below(12))
        val at = d.below(40)
        val fields = fields()
        val covered = desk.launcherOpen || desk.dialog != null || desk.trayOpen
        val front = front()
        return when {
            desk.dialog != null && at < 12 && fields.isNotEmpty() -> listOf("write", fields.lastIndex, d.of(said), d.below(3) == 0)
            desk.dialog != null && at < 34 -> listOf("press", ways.last(), 0)
            at < 9 && fields.isNotEmpty() -> (if (covered) fields.lastIndex else d.below(fields.size)).let { k ->
                val tall = fields[k].boundsInRoot.height > 60f
                listOf("write", k, d.of(if (front?.app == BuiltInApp.TERMINAL.id) lines else said), !tall && d.below(3) > 0)
            }
            at < 15 -> listOf("key", d.of(KEYS))
            at < 17 && !covered && front == null -> listOf("icon", d.of(ICONS).id, d.of(HOWS), d.below(5))
            at < 19 && !covered && front != null -> listOf("bar", d.of(listOf("double", "right")), d.below(6))
            at < 20 && !covered && front != null -> front.rect(desk.area).let { r ->
                // Within the page, where the hand is.
                val by = listOf((d.below(9) * 60 - 240).coerceIn(-r.x.toInt(), 1880 - r.x.toInt()), (d.below(9) * 40 - 160).coerceIn(-r.y.toInt(), 940 - r.y.toInt()))
                // One that goes nowhere is a click, and the next a double one by the test's clock.
                if (by.all { it in -20..20 }) listOf("back") else listOf("drag") + by
            }
            at < 24 && !covered && front?.app == BuiltInApp.FILES.id && world.files.isNotEmpty() -> listOf("file", d.of(world.files), d.of(HOWS), d.below(5))
            at < 25 -> listOf("back")
            at < 26 -> listOf("away")
            at < 27 && world.open != null -> listOf("wrote", d.of(listOf("README.md", "notes/late.md")), d.of(listOf("Later.\n", "# Two\n\nlamps")))
            else -> press()
        }
    }

    /** What a press started that is not the page's, and back at once. */
    private fun went(): List<Any?> {
        worked()
        // A card opened large over it.
        val card = h.neue.viewing?.let { v -> "card ${v.card.id.value}" }
        test.runOnIdle { h.neue.viewing = null }
        val to = h.neue.page
        if (to == Page.WORLD) return listOfNotNull(card)
        away {}
        return listOfNotNull(card, to.name)
    }

    /** The menu a press opened, and the one a row of it opened; or a value's list, which stands after all the page. */
    private fun rows(at: Int, value: Boolean = false): List<Any?> {
        val before = page.size
        worked()
        if (value && h.overlays.isOpen) {
            look()
            val rows = page.drop(before).filter { it.pressed() && !it.field() }
            val all = rows.map { own(it).joinToString(" ") }
            press(rows[minOf(at, rows.lastIndex)])
            worked()
            return listOf(all)
        }
        val first = if (h.neue.menu != null) menu(at) else return emptyList()
        worked()
        return listOf(first) + if (h.neue.menu != null) listOf(menu(at % 3)) else emptyList()
    }

    private fun leave() {
        test.waitForIdle()
        test.runOnIdle { focus.clearFocus() }
        test.waitForIdle()
    }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        when (step[0]) {
            "press" -> others()[int(1)].id.let { id ->
                leave()
                look()
                val node = page.first { it.id == id }
                val words = own(node)
                press(node)
                return listOf(words) + rows(int(2), words.singleOrNull()?.endsWith("…") == true) + went()
            }
            "write" -> {
                val asked = fields()[int(1)]
                test.runOnIdle { asked.config[SemanticsActions.RequestFocus].action!!() }
                look()
                // One that is made anew as it takes the keys stands where it stood.
                val id = (page.firstOrNull { it.id == asked.id } ?: fields()[int(1)]).id
                write(page.first { it.id == id }, step[2] as String)
                test.waitForIdle()
                if (step[3] as Boolean) test.onNode(SemanticsMatcher("it") { it.id == id }, useUnmergedTree = true).performKeyInput { pressKey(Key.Enter) }
                worked()
                leave()
                return went()
            }
            "key" -> { test.runOnIdle { h.run(DeskAction.valueOf(step[1] as String)) }; return went() }
            "icon" -> {
                val title = AppRef.parse(step[1] as String)!!.let { desk.title(it.key) }
                val icon = page.first { it.boundsInRoot.width == TILE && title in own(it) && !it.pressed() }
                hand(icon.boundsInRoot.center, step[2] as String)
                return rows(int(3)) + went()
            }
            "bar" -> {
                val r = front()!!.rect(desk.area)
                hand(at(r.x + 14, r.y + 16), step[1] as String)
                return rows(int(2)) + went()
            }
            "drag" -> {
                val r = front()!!.rect(desk.area)
                val from = at(r.x + 14, r.y + 16)
                val by = Offset(int(1).toFloat(), int(2).toFloat())
                // A frame between one move and the next: the window is under the hand again before it goes on.
                fun hand(does: MouseInjectionScope.() -> Unit) { pointer().performMouseInput(does); test.waitForIdle() }
                hand { moveTo(from); press() }
                hand { moveTo(from + by / 2f) }
                hand { moveTo(from + by) }
                hand { release(); advanceEventTime(1_000) }
                hand { moveTo(Offset(wide - 2f, 2f)) }
            }
            "file" -> {
                val name = (step[1] as String).substringAfterLast('/')
                val r = front()!!.rect(desk.area)
                val top = at(r.x, r.y).y + 32
                val row = page.first { words(listOf(it)) == listOf(name) && it.boundsInRoot.top >= top && it.boundsInRoot.left >= at(r.x, r.y).x && it.boundsInRoot.left < at(r.x + r.w, r.y).x }
                hand(row.boundsInRoot.center, step[2] as String)
                return rows(int(3)) + went()
            }
            "back" -> test.runOnIdle { h.dismiss() }
            "away" -> away {}
            "wrote" -> runBlocking { world.write(step[1] as String, step[2] as String, WorldEvent.YOU) }.getOrThrow()
            else -> error("no such step: $step")
        }
        return went().ifEmpty { null }
    }

    private val ids = LinkedHashMap<String, String>()

    /** What a script's own engine says of a mistake is the engine's. What is named by the moment it was made, by the order it was met in; a moment and how long a run took, left out. */
    private fun plain(said: String): String {
        val named = MOMENTS.replace(BROKEN.replace(said, "$1 (")) { m -> ids.getOrPut(m.value) { "${m.value.first()}<${ids.size + 1}>" } }
        return TOOK.replace(CLOCK.replace(named, "<clock>"), "<n> ms")
    }

    private fun plain(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> if (e.isString) JsonPrimitive(plain(e.content)) else if ((e.doubleOrNull ?: 0.0) > 1e12) JsonPrimitive("<then>") else e
        is JsonArray -> JsonArray(e.map(::plain))
        is JsonObject -> JsonObject(e.toSortedMap().mapValues { (k, v) -> if (k == "ms") JsonPrimitive("<ms>") else plain(v) })
    }

    /** What the page says; a card's picture set in a line of words, a `•` in them and the picture after them, is its name's own. */
    private fun spoken(): List<String> {
        var pictures = 0
        return words(page).mapNotNull { said ->
            if (pictures > 0 && said.startsWith("[")) { pictures--; return@mapNotNull null }
            pictures = if (said.length > 1) said.count { it == '•' } else 0
            plain(if (pictures > 0) said.replace("•", "") else said)
        }
    }

    private fun left(): Map<String, Any?> {
        worked()
        val folder = File(Platform.dataDir, "world")
        // The desk is kept a moment after it changes, and is asked as it stands; so its file is passed by, half written too.
        val files = folder.walkTopDown().filter { it.isFile && !it.name.removePrefix(".").startsWith(DeskCodec.FILE) }.sortedBy { it.path }.associate { f ->
            val name = plain(f.relativeTo(folder).invariantSeparatorsPath)
            val text = f.readText()
            name to when (f.extension) {
                "json" -> plain(Json.parseToJsonElement(text))
                "jsonl" -> JsonArray(text.lines().filter { it.isNotBlank() }.map { plain(Json.parseToJsonElement(it)) })
                else -> JsonPrimitive(plain(text))
            }
        }
        return mapOf(
            "words" to spoken(), "presses" to others().joinToString("") { if (off(it)) "0" else "1" },
            "desk" to plain(Json.parseToJsonElement(DeskCodec.encode(desk.desk))), "files" to files,
            "open" to listOf(world.open?.title, world.editorPath, world.edited, desk.selectedIcon, desk.launcherOpen, desk.trayOpen, h.neue.prefs.world.pinned),
        )
    }

    fun played(): String {
        val on = if (d.rarely(4)) null else 0
        h.neue.update(persist = false) { NeuePreferences(autoSave = false, ai = AiPrefs(enabled = false), world = WorldPrefs(open = if (d.rarely(6)) null else WorldScripts.FIRST)) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        h.art.enable(false)
        h.neue.page = Page.WORLD
        world.load()
        worked()
        test.setContent {
            focus = LocalFocusManager.current
            h.focus = focus
            Held(BarSlot()) {
                Box(Modifier.requiredSize(wide.dp, HIGH.dp)) {
                    Column {
                        Row(Modifier.fillMaxWidth()) { WorldBarItems(h, narrow = false) }
                        Box(Modifier.requiredSize(wide.dp, DESK.dp)) { if (shown) WorldDeskPage(h) }
                    }
                    OverlayLayer(h.overlays)
                }
            }
        }
        var was = left()
        val open = h.neue.prefs.world.open
        val lines = mutableListOf(BuilderScripts.json(was).toString())
        repeat(STEPS) {
            val step = next()
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            worked()
            val said = said()
            val now = left()
            lines += BuilderScripts.json(listOf(step, answer, said, changed(was, now))).toString()
            was = now
            // A notice goes in its own time, which is another by each app's clock: here before the next step.
            test.runOnIdle { desk.noticesNow { it.dismiss() } }
            settled()
        }
        return "{\"script\":$n,\"on\":$on,\"open\":${open?.let { "\"$it\"" }},\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 40
        const val TILE = 88f
        val HOWS = listOf("click", "double", "double", "right")
        val ICONS = BuiltInApp.entries - BuiltInApp.EFFECTS
        val KEYS = listOf(
            "WORLD_APP_FILES", "WORLD_APP_EDITOR", "WORLD_APP_TERMINAL", "WORLD_APP_BROWSER", "WORLD_APP_THOUGHTS", "WORLD_APP_INSTRUMENTS", "WORLD_APP_LIBRARY", "WORLD_LAUNCHER", "WORLD_CLOSE", "WORLD_MINIMISE",
            "WORLD_SNAP_UP", "WORLD_SNAP_LEFT", "WORLD_SNAP_RIGHT", "WORLD_SNAP_DOWN", "WORLD_NEXT_WINDOW", "WORLD_PREVIOUS_WINDOW", "WORLD_RUN", "WORLD_TAB_NEW", "WORLD_TAB_NEXT", "WORLD_TAB_PREVIOUS", "WORLD_TAB_BACK", "WORLD_TAB_FORWARD",
            "WORLD_TAB_1", "WORLD_TAB_2", "WORLD_FOLLOW", "WORLD_NEW",
        )

        /** A board, a world, a run or what one pinned, each called by when it was. */
        // A world's name is `w` and its moment in base 36, which begins with an m or an n until 2029 and may have no figure in it.
        val MOMENTS = Regex("b\\d+-[0-9a-z]{3,}|\\bw[mn][0-9a-z]{7}\\b|[/@]\\d{10,}")
        val BROKEN = Regex("((?:Reference|Type|Syntax)Error): [^\\n]*? \\((?=[^()\\n]*, line \\d+\\))")
        val CLOCK = Regex("\\b\\d\\d:\\d\\d\\b")
        val TOOK = Regex("\\b\\d+ ms\\b")
    }
}

/** How tall the page is, and the desktop under its bar. */
private const val HIGH = 1048
private const val DESK = 1000

/** The worlds there are, and a file of scripts. */
internal object WorldScripts {
    const val FIRST = "wone"
    private const val BEGAN = 1_700_000_000_000L

    private fun board(at: Int, kind: String, title: String, payload: String, note: String = "") =
        Board("b$at", title, kind, payload, source = "openings.js".takeIf { at < 5 }, updated = BEGAN + at, note = note)

    private val boards = listOf(
        board(1, "stat", "Lamps lit", """{"value":"63.4%","label":"Opens a lamp","detail":"Of 1,000 made-up hands."}""", "Seeded, so it can be run again."),
        board(2, "chart", "Seen", """{"type":"hbar","title":"","labels":["Lantern Warden","Quiet Harbour"],"series":[{"name":"in hand","values":[38.1,33.2]}],"unit":"%"}"""),
        board(3, "table", "Every card", """{"columns":["Card","Copies"],"rows":[["Lantern Warden","3"],["Quiet Harbour","2"]],"cards":["Card"]}"""),
        board(4, "markdown", "What I found", "## Openings\n\n- [[Lantern Warden]] starts every line.\n- Two is **enough**."),
        board(5, "line", "The line", "1. [[Lantern Warden]] Normal Summon\n2. End on two lamps"),
        board(6, "timeline", "From a newer build", "{}"),
    )

    /** Every file of the worlds, by its path under `world/`. */
    val kept: List<Pair<String, String>> = buildList {
        val first = World(FIRST, "Lantern openings", World.SCOPE_DECK + "deck-0", BEGAN, BEGAN + 9, boards, "openings.js")
        add("$FIRST/world.json" to WorldCodec.encode(first))
        add("$FIRST/files/README.md" to "# Lantern openings\n\nHow often the deck opens a lamp.\n")
        add("$FIRST/files/openings.js" to "// Lamps.\nvar d = ygo.deck();\nprint((d ? d.main.length : 0) + ' cards');\nygo.show.stat({ value: '42', label: 'Lamps' });\n")
        add("$FIRST/files/broken.js" to "print('before');\nthrow new Error('no lamps');\n")
        add("$FIRST/files/lib/hands.js" to "// Hands.\nfunction hands(n) {\n  return n;\n}\n")
        add("$FIRST/files/notes/plan.md" to "1. Count lamps\n2. Count again\n")
        add("$FIRST/files/data/shares.csv" to "deck,share\nPond,30\nReed,12\n")
        add("wtwo/world.json" to WorldCodec.encode(World("wtwo", "Second look", null, BEGAN - 5, BEGAN - 5)))
        add("wtwo/files/README.md" to "# Second look\n")
    }

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        // The desk of the script before is written a moment after its last step.
        Thread.sleep(WorldDeskState.SAVE_AFTER_MS + 200)
        // What another page's scripts kept would stand in the Library.
        listOf("ai", "deckversions", "duel", "effects", "field", "present", "shootout").forEach { File(Platform.dataDir, it).deleteRecursively() }
        val folder = File(Platform.dataDir, "world").also { it.deleteRecursively() }
        kept.forEach { (path, text) -> File(folder, path).also { it.parentFile.mkdirs() }.writeText(text) }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, library = Dispatchers.Unconfined) { library, prefs ->
                SidingScripts.decks.forEachIndexed { at, (name, deck, extended) -> library.save("deck-$at", name, deck, extended) }
                prefs.saveWebs(WebLibrary(listOf(SidingScripts.web)))
            }
            BuilderScripts.waited { h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            // A script's run asks for the banlists where none are kept, over the network: there are some here, and nothing in them.
            Format.entries.forEach { h.banlists.use(it, BanlistDoc(region = it, checked = System.currentTimeMillis())) }
            lateinit var out: String
            runDesktopComposeUiTest(width = 1920, height = HIGH, effectContext = StandardTestDispatcher(), testTimeout = 10.minutes) { out = WorldScript(n, h, this).played() }
            return out
        } finally {
            scope.cancel()
        }
    }

    fun file(which: List<Int>): String = buildString {
        fun <T> rows(all: List<T>, row: (T) -> Any?) = append(all.joinToString(",\n") { BuilderScripts.json(row(it)).toString() })
        append("{\"format\":1,\n\"cards\":[\n").append(BuilderScripts.pool.joinToString(",\n") { card(it).toString() })
        append("\n],\n\"decks\":[\n")
        rows(SidingScripts.decks) { (name, deck, extended) -> listOf(name, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, extended) }
        append("\n],\n\"web\":[\n")
        rows(SidingScripts.web.entries) { listOf(it.deckId, it.mine, it.share) }
        append("\n],\n\"sidings\":[\n\n],\n\"kept\":[\n")
        rows(kept) { listOf(it.first, it.second) }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}
