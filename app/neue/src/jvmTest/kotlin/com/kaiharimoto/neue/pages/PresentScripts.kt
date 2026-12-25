package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.click
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.builder.BuilderScripts
import com.kaiharimoto.neue.builder.Draw
import com.kaiharimoto.neue.builder.Step
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.PresentPage
import com.kaiharimoto.neue.run
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.tools.card
import java.io.File
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What a person does on Present, a step after another, on the page itself: presentations made, found, copied and deleted, and one
 * made in the editor by its bar, its list of slides, its panel, its dialogs and its keys; after each step everything the page says
 * and the presentation as it stands.
 */
@OptIn(ExperimentalTestApi::class)
internal class PresentScript(private val n: Int, h: NeueHolders, test: ComposeUiTest) : PageScript(h, test, n) {
    private val d = Draw("PresentScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)

    /** A phone lies down for Present, and its index stands beside the page. */
    override val wide = PresentScripts.wide(n)
    private val present get() = h.present
    private lateinit var focus: FocusManager

    /** Everything there is to press but the fields; while a dialog is open, what is in it alone. */
    private fun others(): List<SemanticsNode> = inside().filter { it.pressed() && !it.field() }

    private fun fields() = inside().filter { it.field() }

    /** What stands over the page alone, a list of values or of colours, is after it all. */
    private val end get() = page.indexOfLast { words(listOf(it)) == listOf(END) }

    private fun inside(): List<SemanticsNode> {
        if (h.overlays.isOpen) return page.drop(end + 1)
        val page = page.take(end)
        if (!h.overlays.dialogOpen) return page
        // The check has a tab called as a dialog of its own is.
        val check = page.indexOfLast { words(listOf(it)) == listOf("Presentation check") }
        val from = if (check >= 0) check else page.indexOfLast { node -> !node.pressed() && !node.field() && words(listOf(node)).singleOrNull()?.let(::title) == true }
        check(from >= 0) { "no dialog in ${words(page)}" }
        return page.drop(from)
    }

    private fun title(words: String) = words in TITLES || words == "Present" && present.progress != null || words.endsWith("?") && (words.startsWith("Delete ") || words.startsWith("Make the deck")) || words.startsWith("Takes of ") || words in MODULES

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.PRESENT; shown = true }
    }

    private val said = listOf("Regional talk", "", " Two lamps ", "A", "120", "-4", "12.5", "9999", "1A2b3C")

    /** What is not pressed here: what asks the system for a file, writes one, records, or talks to Ai. */
    private fun asked(node: SemanticsNode) = own(node).any { w -> w in LEFT || w.startsWith("Build with ") || w.startsWith("Restyle with ") }

    private fun next(): Step {
        val others = others()
        val ways = others.indices.filter { !off(others[it]) && !asked(others[it]) && others[it].boundsInRoot.height > 0f }
        val at = d.below(24)
        val p = present.open
        // The first of a presentation's own menu is a file to hand out.
        fun press() = if (ways.isEmpty()) listOf("back") else d.of(ways).let { listOf("press", it, if (own(others[it]) == listOf("More")) 1 + d.below(2) else d.below(12)) }
        if (h.overlays.dialogOpen || h.overlays.isOpen) return when {
            at < 2 -> listOf("back")
            at < 8 && ways.isNotEmpty() -> listOf("press", ways.last(), d.below(12))
            at < 11 && fields().isNotEmpty() -> listOf("write", d.below(fields().size), d.of(said))
            else -> press()
        }
        if (p == null) return if (at < 2) listOf("away") else press()
        return when {
            at < 9 -> press()
            at < 14 -> listOf("key", d.of(KEYS).name)
            at < 17 && fields().isNotEmpty() && present.editingText == null -> listOf("write", d.below(fields().size), d.of(said))
            at < 19 -> listOf("picks", List(1 + d.below(3)) { d.below(6) })
            at < 20 -> listOf("back")
            at < 21 -> listOf("away")
            else -> press()
        }
    }

    /** The keys taken from what was being written, as a press anywhere else takes them. */
    private fun leave() {
        test.waitForIdle()
        // What is typed in a field is one step of Undo; in the app one begun again there goes on with it (B940).
        test.runOnIdle { if (!h.overlays.dialogOpen && !h.overlays.isOpen) present.editingText = null; focus.clearFocus(); present.seal() }
        test.waitForIdle()
    }

    /** The page once what it was asked to make is made. */
    private fun worked() {
        test.waitUntil(timeoutMillis = 30_000) { present.transfer?.isCompleted != false }
        settled()
    }

    /** What a press started that is not the page's, put away at once. */
    private fun went(): List<Any?> {
        test.waitForIdle()
        val told = listOfNotNull(
            present.playing?.let { "playing ${it.cursor.slide} ${it.rehearse}" }, present.exporting?.let { "exporting ${it.kind} ${it.slides}" },
            "away".takeIf { h.neue.page != Page.PRESENT },
        )
        // Stopped as Escape stops it, the words on the slide let go of, with no time kept: how long it ran is another each time.
        test.runOnIdle { present.playing?.let { it.rehearse = false; present.editingText = null; h.dismiss() }; present.exporting = null }
        if (h.neue.page != Page.PRESENT) away {}
        return told
    }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        if (step[0] == "away") leave()
        when (step[0]) {
            "press" -> others()[int(1)].id.let { id ->
                // A press takes the keys from what was being written.
                test.runOnIdle { focus.clearFocus() }
                look()
                val node = page.first { it.id == id }
                val words = if (h.overlays.dialogOpen) own(node) else bare(under(node))
                // A finger on a slide's row adds it to those picked while several are being selected.
                if (phone && words.singleOrNull()?.matches(ROW) == true) test.onNode(SemanticsMatcher("it") { it.id == id }, useUnmergedTree = true).performTouchInput { click() } else press(node)
                test.waitForIdle()
                val rows = when {
                    h.neue.menu != null -> menu(one(h.neue.menu!!.entries.map { it.label }, int(2))).map { it.removePrefix("* ") }
                    // A value's list; a colour's stays open.
                    words.singleOrNull()?.endsWith("…") == true && h.overlays.isOpen -> {
                        look()
                        val rows = inside().filter { it.pressed() && !it.field() }
                        val all = rows.map { own(it).joinToString(" ") }
                        press(rows[one(all, int(2))])
                        all
                    }
                    else -> null
                }
                // On a phone a row of More's opens another menu.
                test.waitForIdle()
                val more = if (h.neue.menu != null) listOf(menu(one(h.neue.menu!!.entries.map { it.label }, int(2) % 3)).map { it.removePrefix("* ") }) else emptyList()
                return listOf(words, rows) + more + went()
            }
            // Pressed, written and left: a number is taken as it is left, and what is looked for is looked for a moment after.
            "write" -> {
                val at = fields()[int(1)]
                test.runOnIdle { at.config[SemanticsActions.RequestFocus].action!!() }
                look()
                val words = step[2] as String
                if (words.isEmpty()) write(page.first { it.id == at.id }, "")
                words.indices.forEach { write(page.first { node -> node.id == at.id }, words.take(it + 1)); look() }
                test.mainClock.advanceTimeBy(1_000)
                leave()
            }
            "key" -> { test.runOnIdle { h.run(DeskAction.valueOf(step[1] as String)) }; return went() }
            // As a click or a box on the slide picks them.
            "picks" -> test.runOnIdle { present.selection = present.slide!!.elements.let { all -> (step[1] as List<*>).mapNotNull { all.getOrNull(it as Int)?.id } }.toSet() }
            "back" -> test.runOnIdle { h.dismiss() }
            "away" -> away {}
            else -> error("no such step: $step")
        }
        return null
    }

    /** What is said here: the cards on the slides are the slides' own, and drawn. */
    /** What [nodes] say but for the cards of the slides and the mark for the list on each. */
    private fun bare(nodes: List<SemanticsNode>): List<String> = words(nodes).let { all -> all.filterIndexed { at, said -> !said.startsWith("[") && !(said in MARKS && all.getOrNull(at - 1)?.startsWith("[") == true) } }

    private fun spoken(): List<String> {
        if (!h.overlays.dialogOpen && !h.overlays.isOpen) return bare(page).filterNot { it == END }.map { DAY.replace(it, "<day>") }
        val over = inside()
        val from = page.indexOfFirst { it.id == over.firstOrNull()?.id }.let { if (it < 0) page.size else it }
        // A slide shown in a dialog says no more of its cards than one on the page.
        val slide = present.composingProfile || over.firstOrNull()?.let { words(listOf(it)) } == listOf("Card choices")
        val under = bare(page.take(from))
        return (under + words(over).filterNot { slide && it.startsWith("[") } + words(page.drop(from + over.size))).filterNot { it == END }.map { DAY.replace(it, "<day>") }
    }

    /** The row chosen, but none that asks the system for a file. */
    private fun one(rows: List<String>, at: Int) = minOf(at, rows.lastIndex).let { if (rows[it] == "Picture") it - 1 else it }

    private val ids = LinkedHashMap<String, String>()

    /** What the app named by chance, called by the order it was met in, and when it was, left out. */
    private fun plain(e: JsonElement, key: String = ""): JsonElement = when (e) {
        is JsonPrimitive -> if (key.endsWith("At") && !e.isString) JsonPrimitive("<now>") else if (e.isString && e.content.matches(MADE)) JsonPrimitive(ids.getOrPut(e.content.take(9)) { "${e.content.take(1)}<${ids.size + 1}>" } + e.content.drop(9)) else e
        is JsonArray -> JsonArray(e.map { plain(it) })
        is JsonObject -> JsonObject(e.toSortedMap().mapValues { (k, v) -> plain(v, k) })
    }

    private fun left(): Map<String, Any?> {
        settled()
        // Kept at once, where the app waits a little.
        test.runOnIdle { present.flushNow() }
        settled()
        val p = present
        val slides = p.open?.slides.orEmpty().map { it.id }
        val elements = p.slide?.elements.orEmpty().map { it.id }
        val talk = p.open?.let { plain(Json.parseToJsonElement(PresentCodec.encode(it))) } ?: JsonPrimitive("")
        val words = spoken().map { said -> ids.entries.fold(said) { all, (id, name) -> all.replace(id, name) } }
        return mapOf(
            "words" to words, "presses" to others().joinToString("") { if (off(it)) "0" else "1" },
            "talk" to talk,
            "library" to p.library.map { listOf(it.name, it.slides.size) },
            "view" to listOf(slides.indexOf(p.slide?.id), p.selection.map(elements::indexOf).sorted(), p.slidesPicked.map(slides::indexOf).sorted(), p.tab.name, p.cameraPicked, p.sorterFocused, p.zoom.zoom, p.clipboard.size, p.clipboardSlides.size),
        )
    }

    fun played(): String {
        val on = if (d.rarely(6)) null else d.below(6)
        val open = if (d.rarely(3)) null else d.below(PresentScripts.kept.size)
        h.neue.update(persist = false) { NeuePreferences(autoSave = false, ai = AiPrefs(enabled = false)) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        // No card's picture is asked for of anybody.
        h.art.enable(false)
        h.neue.page = Page.PRESENT
        present.load()
        test.waitUntil(timeoutMillis = 10_000) { present.loaded }
        if (open != null) present.openIt(present.library.first { it.id == PresentScripts.kept[open].id })
        val slot = BarSlot()
        test.setContent {
            focus = LocalFocusManager.current
            Held(slot) {
                Box(Modifier.requiredSize(wide.dp, HIGH.dp)) {
                    // What the window's bar holds of the page, before it.
                    Column {
                        slot.shown?.let { bar -> Row { bar.subject?.let { Words(it) }; bar.after?.invoke(this); bar.actions?.invoke(this) } }
                        Box(Modifier.weight(1f)) { if (shown) PresentPage(h) }
                    }
                    Words(END)
                    OverlayLayer(h.overlays)
                }
            }
        }
        var was = left()
        val lines = mutableListOf(BuilderScripts.json(was).toString())
        repeat(STEPS) {
            val step = next()
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            worked()
            val said = said()
            val now = left()
            lines += BuilderScripts.json(listOf(step, answer, said, changed(was, now))).toString()
            was = now
        }
        return "{\"script\":$n${if (phone) ",\"phone\":true" else ""},\"on\":$on,\"open\":$open,\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 40

        /** A slide in the list, called by its number. */
        val ROW = Regex("\\d\\d")

        /** Written after the page, before what is laid over it. */
        const val END = "¶"
        val MADE = Regex("[a-z][a-z0-9]{8}(-.*)?")
        val MARKS = setOf("0", "1", "2")
        val DAY = Regex("\\d{1,2} [A-Z][a-z]{2}\\b")
        val TITLES = setOf(
            "New deck profile", "Profile slide", "Presentation check", "Add a card", "Add cards", "Choose the cards", "Card choices", "Frame picture", "Restyle", "Camera and microphone", "Check the profile",
        )
        val MODULES = com.kaiharimoto.mastertool.core.present.modules.Modules.all.map(com.kaiharimoto.mastertool.core.present.modules.Modules::name).toSet()
        val LEFT = setOf("Import", "OBS", "Picture", "Export", "Ways to present", "Replace", "Logo", "Logo, chosen", "Export travel copy", "Attach pictures", "Camera and microphone")
        val KEYS = listOf(
            DeskAction.SLIDE_NEW, DeskAction.PRESENT_DUPLICATE, DeskAction.PRESENT_COPY, DeskAction.PRESENT_CUT, DeskAction.PRESENT_PASTE, DeskAction.PRESENT_SELECT_ALL, DeskAction.PRESENT_GROUP, DeskAction.PRESENT_UNGROUP,
            DeskAction.BRING_FORWARD, DeskAction.SEND_BACKWARD, DeskAction.BRING_TO_FRONT, DeskAction.SEND_TO_BACK, DeskAction.NUDGE_LEFT, DeskAction.NUDGE_RIGHT, DeskAction.NUDGE_UP, DeskAction.NUDGE_DOWN_FAR,
            DeskAction.TEXT_BOLD, DeskAction.TEXT_ITALIC, DeskAction.TEXT_UNDERLINE, DeskAction.PRESENT_ZOOM_IN, DeskAction.PRESENT_ZOOM_OUT, DeskAction.PRESENT_ZOOM_FIT, DeskAction.UNDO, DeskAction.UNDO, DeskAction.REDO,
        )
    }
}

/** Tall enough for the whole of the panel and of the list of slides. */
private const val HIGH = 3000

/** The presentations there are, and a file of scripts. */
internal object PresentScripts {
    /** How wide the page is, in dp. */
    fun wide(n: Int) = if (n >= PHONES) 860 else 1920

    private const val BEGAN = 1_700_000_000_000L

    private fun made(n: Int, id: String, name: String, style: String, webcam: WebcamZone): Presentation {
        val (deck, cards, extended) = SidingScripts.decks[n]
        val snapshot = PresentEdits.snapshot(cards, DeckGroupsCodec.read(extended).groups, deck, "deck-$n", "as-is", emptyMap(), 0, BEGAN)
        return PresentEdits.newProfile(id, name, snapshot, style, "neue", webcam, "Robin Example", BEGAN + n)
    }

    /** Chance's names on its slides, named again by their order wherever they are said: the same at every run. */
    private fun again(p: Presentation): Presentation {
        val text = PresentCodec.encode(p)
        val names = LinkedHashMap<String, String>()
        for (m in Regex("\"(?:id|group)\": \"([a-z])([a-z0-9]{8})\"").findAll(text)) {
            val (kind, chance) = m.destructured
            names.getOrPut(kind + chance) { if (kind == "p") p.id else kind + "%08d".format(names.size) }
        }
        check(names.size > 1) { "nothing named by chance" }
        return PresentCodec.decode(Regex("\"([a-z][a-z0-9]{8})\"").replace(text) { m -> "\"${names[m.groupValues[1]] ?: m.groupValues[1]}\"" })!!
    }

    val kept: List<Presentation> = listOf(
        made(0, "pfirst000", "Lanterns deck profile", Presentation.STYLES[0], WebcamZone(enabled = true, preset = WebcamZone.PRESETS.first(), fill = WebcamZone.FILL_NONE)),
        made(1, "psecond00", "Two ways", Presentation.STYLES[1], WebcamZone(enabled = false, preset = WebcamZone.PRESETS.first(), fill = WebcamZone.FILL_NONE)),
        Presentation("pthird000", "Every layout", BEGAN + 5, BEGAN + 5, Presentation.STYLES[0], null, "neue", webcam = WebcamZone(enabled = false, preset = WebcamZone.PRESETS.first(), fill = WebcamZone.FILL_NONE), creator = "", slides = SlideLayouts.all.map { SlideLayouts.slide(it) }),
    ).map(::again)

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        val folder = File(Platform.dataDir, "present").also { it.deleteRecursively(); it.mkdirs() }
        kept.forEach { File(folder, "${it.id}.json").writeText(PresentCodec.encode(it)) }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, library = Dispatchers.Unconfined) { library, prefs ->
                SidingScripts.decks.forEachIndexed { at, (name, deck, extended) -> library.save("deck-$at", name, deck, extended) }
                prefs.saveWebs(WebLibrary(listOf(SidingScripts.web)))
            }
            BuilderScripts.waited { h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            lateinit var out: String
            runDesktopComposeUiTest(width = wide(n), height = HIGH, effectContext = StandardTestDispatcher(), testTimeout = 10.minutes) { out = PresentScript(n, h, this).played() }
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
        rows(kept) { Json.parseToJsonElement(PresentCodec.encode(it)) }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}
