package com.kaiharimoto.neue.pages

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.SemanticsPropertyKey
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.rightClick
import androidx.compose.ui.text.AnnotatedString
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.builder.BuilderScripts
import com.kaiharimoto.neue.builder.Draw
import com.kaiharimoto.neue.builder.Step
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.LocalOverlays
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shell.LocalBarSlot
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** A page of the app composed in a test, read as a screen reader reads it and pressed by its own controls. */
@OptIn(ExperimentalTestApi::class)
internal abstract class PageScript(protected val h: NeueHolders, protected val test: ComposeUiTest, n: Int) {
    /** Whether the page is a phone's, touched by a finger: the scripts from [PHONES] on. */
    protected val phone = n >= PHONES

    /** How wide the page is, in dp. */
    protected open val wide = if (phone) 412 else 1920

    init {
        if (phone) { h.neue.form = FormFactor.PHONE; h.neue.posture = Posture.TALL; h.neue.touchOverride = true }
    }

    /** What the window gives the page round it: its bar's [slot], none for a page that is to say all of itself, its menus, and whether it is a phone. */
    @Composable
    protected fun Held(slot: BarSlot?, content: @Composable () -> Unit) {
        NuTheme(NuLook.LIGHT) {
            CompositionLocalProvider(LocalEffectsHolders provides h, LocalBarSlot provides slot, LocalOverlays provides h.overlays, LocalPhone provides phone, LocalTouchFirst provides phone, content = content)
        }
    }

    /** The notes with an Undo said so far. */
    protected val notes = mutableListOf<Note>()

    /** Ids the app made, by the order they were met in. */
    protected val made = LinkedHashMap<String, String>()

    /** The page as it stands: everything on it in the order it is read, and which of it is in a card. */
    protected var page: List<SemanticsNode> = emptyList()

    protected fun <T> SemanticsNode.has(key: SemanticsPropertyKey<T>): T? = config.getOrNull(key)

    protected fun SemanticsNode.pressed() = SemanticsActions.OnClick in config

    protected fun SemanticsNode.field() = SemanticsProperties.EditableText in config

    /** The card it is a picture of, by its place in the pool. */
    protected fun SemanticsNode.picture(): Int? = has(SemanticsProperties.ContentDescription)?.firstOrNull()?.let { name -> BuilderScripts.pool.indexOfFirst { it.name == name } }?.takeIf { it >= 0 }

    protected fun under(node: SemanticsNode): List<SemanticsNode> = listOf(node) + node.children.flatMap(::under)

    /** What [nodes] say: words as they are, a field's after `=`, a card as `[its place in the pool]` alone, though its name stands there until its art has come. */
    protected fun words(nodes: List<SemanticsNode>): List<String> {
        val all = nodes.flatMap { node ->
            node.picture()?.let { at -> return@flatMap if (node.pressed() && node.children.flatMap(::under).any { it.picture() == at }) emptyList() else listOf("[$at]") }
            listOfNotNull(node.has(SemanticsProperties.EditableText)?.let { "=${it.text}" }) + node.has(SemanticsProperties.Text).orEmpty().map { if (it.text.startsWith("Snake-Eye, ")) "a name" else it.text }
        }
        val said = all.filterIndexed { at, words -> words.isNotEmpty() && all.getOrNull(at + 1).let { next -> next == null || next != "[${BuilderScripts.pool.indexOfFirst { it.name == words }}]" } }
        // Those moved against one share of the field stand as a map's hashes have them, another order in each run: here by their words.
        val moved = said.indices.filter { " — a candidate for " in said[it] }
        return if (moved.isEmpty()) said else said.take(moved.first()) + said.slice(moved).sorted() + said.drop(moved.last() + 1)
    }

    protected fun look() {
        test.waitForIdle()
        // A pop-up over the page is a root of its own, made after the page's.
        page = under(test.onAllNodes(SemanticsMatcher("the page") { it.isRoot }, useUnmergedTree = true).fetchSemanticsNodes().minBy { it.id })
    }

    /** The page once nothing is being worked out behind it any more: its odds are, off the frame thread. */
    protected fun settled() {
        var still = 0
        val until = System.currentTimeMillis() + 20_000
        while (still < 6 && System.currentTimeMillis() < until) {
            test.waitForIdle()
            // One of our own behind all that waits to begin: a worker that is only waking is not yet seen at work, and on a busy
            // computer it may wake for longer than this looks.
            runBlocking { withContext(Dispatchers.Default) {}; withContext(Dispatchers.IO) {} }
            val busy = Thread.getAllStackTraces().keys.any { it.name.startsWith("DefaultDispatcher-worker") && it.state == Thread.State.RUNNABLE && it.stackTrace.firstOrNull()?.methodName != "park" }
            still = if (busy) 0 else still + 1
            Thread.sleep(2)
        }
        look()
    }

    protected fun own(node: SemanticsNode) = words(under(node))

    protected fun off(node: SemanticsNode) = SemanticsProperties.Disabled in node.config

    protected val presses get() = page.filter { it.pressed() && !it.field() }

    protected fun press(node: SemanticsNode) = test.runOnIdle { node.config[SemanticsActions.OnClick].action!!() }

    protected fun named(words: String): SemanticsNode? = presses.firstOrNull { own(it) == listOf(words) }

    protected fun press(words: String) = press(named(words) ?: error("nothing says $words on ${words(page)}"))

    protected fun rightPress(node: SemanticsNode) = test.onNode(SemanticsMatcher("it") { it.id == node.id }, useUnmergedTree = true).performMouseInput { rightClick() }

    protected fun write(field: SemanticsNode, words: String) = test.runOnIdle { field.config[SemanticsActions.SetText].action!!(AnnotatedString(words)) }

    /** The menu a press opened: its rows, the chosen one starred, and the [at]th chosen. */
    protected fun menu(at: Int): List<String> {
        test.waitForIdle()
        val rows = h.neue.menu!!.entries
        test.runOnIdle {
            h.neue.menu = null
            rows.getOrNull(at)?.takeIf { it.enabled }?.onClick?.invoke()
        }
        return rows.map { (if (it.chosen) "* " else "") + (if (it.enabled) "" else "- ") + it.label }
    }

    /** On a phone a press may open a menu, and a row of it another: the [at]th of each chosen, of the second the first two alone. */
    protected fun menus(at: Int): List<List<String>> {
        if (!phone) return emptyList()
        test.waitForIdle()
        val first = if (h.neue.menu != null) menu(at) else return emptyList()
        test.waitForIdle()
        return listOf(first) + if (h.neue.menu != null) listOf(menu(at % 2)) else emptyList()
    }

    /** A press on the [at]th of what is there; on a phone with the row of the menu it may open. */
    protected fun pressing(at: Int, d: Draw): Step = if (phone) listOf("press", at, d.below(8)) else listOf("press", at)

    protected fun met(id: String): String = if (!id.matches(MINTED)) id else made.getOrPut(id) { "${if (id.length == 36) "deck" else id.substringBefore('-')}-<${made.size + 1}>" }

    protected fun renamed(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> if (e.isString) JsonPrimitive(met(e.content)) else e
        is JsonArray -> JsonArray(e.map(::renamed))
        is JsonObject -> JsonObject(e.mapValues { renamed(it.value) })
    }

    /** A file's words, the ids the app made in them named, and a payload's keys in the order of their letters: they are read into another's. */
    protected fun told(text: String) = MADE.replace(text.lines().joinToString("\n") { if (it.startsWith("{")) sorted(Json.parseToJsonElement(it)).toString() else it }) { met(it.value) }

    private fun sorted(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> e
        is JsonArray -> JsonArray(e.map(::sorted))
        is JsonObject -> JsonObject(e.toSortedMap().mapValues { sorted(it.value) })
    }

    /** Every deck as it is kept: its name, how many cards, what is written of it and its plans. */
    protected fun decks() = runBlocking { h.deps.deckRepository.all() }.map { s ->
        listOf(met(s.entry.id), s.entry.name, s.entry.deck.run { listOf(main.size, extra.size, side.size) }, s.extended?.keys?.sorted(), s.extended?.get(SidingCodec.KEY)?.let(::renamed))
    }.sortedBy { it[0] as String }

    /** What the step said, and whether it can be taken back. */
    protected fun said(): Any? {
        h.builder.toast?.let { toast -> h.builder.consumeToast(); return listOf(toast.message, false) }
        return h.neue.note?.let { note ->
            h.neue.note = null
            if (note.action != null) notes += note
            listOf(note.message, note.action != null)
        }
    }

    /** What changed from [was]: words, events and games by where they differ, how many went and what came. */
    protected fun changed(was: Map<String, Any?>, now: Map<String, Any?>): Map<String, Any?> = now.filter { (k, v) -> BuilderScripts.json(v) != BuilderScripts.json(was[k]) }.mapValues { (k, v) ->
        if (k !in setOf("words", "events", "games")) return@mapValues v
        val (a, b) = (was[k] as List<*>) to (v as List<*>)
        val front = a.zip(b).takeWhile { it.first == it.second }.size
        val back = minOf(a.size, b.size).minus(front).let { most -> a.asReversed().zip(b.asReversed()).take(most).takeWhile { it.first == it.second }.size }
        listOf(front, a.size - front - back, b.subList(front, b.size - back))
    }

    private companion object {
        /** A deck's or a web's, somewhere in a text. */
        val MADE = Regex("[0-9a-f]{8}-[0-9a-f-]{27}")

        /** An id the app made: a matchup's, a deck's, an event's or a game's. */
        val MINTED = Regex("m-[0-9a-z]{6,}|[0-9a-f]{8}-[0-9a-f-]{27}|(ev|g|r)-[0-9a-z]{6,}-[0-9a-z]+")
    }
}

/** The first script that is on a phone. */
internal const val PHONES = 1000
