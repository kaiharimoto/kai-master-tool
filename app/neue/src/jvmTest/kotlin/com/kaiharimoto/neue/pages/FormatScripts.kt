package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebCodec
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebFile
import com.kaiharimoto.mastertool.core.web.WebFileDeck
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.builder.BuilderScripts
import com.kaiharimoto.neue.builder.Draw
import com.kaiharimoto.neue.builder.Step
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.LocalOverlays
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shell.LocalBarSlot
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.tools.card
import java.util.concurrent.atomic.AtomicLong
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
 * What a person does on Format, a step after another, on the page itself: its webs, a web's decks and their menus, its matchups and
 * its event pressed and written in, and after each step everything it says, with the webs and every deck as they are kept.
 */
@OptIn(ExperimentalTestApi::class)
internal class FormatScript(private val n: Int, h: NeueHolders, test: ComposeUiTest) : PageScript(h, test) {
    private val d = Draw("FormatScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)

    /** Everything there is to press but the fields; while something is asked, its two answers alone. */
    private fun others() = presses.let { all -> all.indexOfLast { own(it) == listOf("Cancel") }.let { at -> if (at < 0) all else all.drop(at) } }

    private fun fields() = page.filter { it.field() }

    /** The decks' tiles: their covers, their counts. */
    private fun tiles() = presses.filter { node -> own(node).any { it.matches(COUNTS) } }

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.FORMAT; shown = true }
    }

    private fun outside(): Step = when (d.below(13)) {
        0, 1 -> listOf("away")
        2 -> listOf("opens", d.below(6))
        3 -> h.builder.run { deck.main.indices.filter { index.byId(deck.main[it]) != null } }.let { if (it.isEmpty()) listOf("away") else listOf("loses", d.of(it)) }
        4 -> listOf("saves")
        5, 6 -> listOf("share", d.below(4), d.of(listOf(null, 0, 10, 35)), d.of(listOf(null, WebEntry.SOURCE_TOPS, WebEntry.SOURCE_ESTIMATE, WebEntry.SOURCE_HAND)))
        7 -> listOf("plans", d.below(4), d.below(SidingScripts.sidings.size))
        8, 9 -> listOf("logs", d.below(5), d.of(listOf("W", "L", "D")), d.of(listOf("FIRST", "SECOND")), 1 + d.below(3))
        10 -> if (d.rarely(3)) listOf("gone", d.below(4)) else listOf("star", d.below(4), d.below(2) == 0)
        11 -> listOf("adopt", d.below(FormatScripts.others.size))
        else -> if (d.rarely(3)) listOf("forget", d.below(2) + 1) else listOf("away")
    }

    private val said = listOf("Regional", "", " Autumn cup ", TWO, "Locals", "…", "What people side")

    private fun next(): Step {
        val others = others()
        if (own(others.first()) == listOf("Cancel")) return listOf("press", d.below(2))
        val at = d.below(20)
        val views = others.indexOfFirst { own(it) == listOf("The field") }
        val tiles = tiles().size
        return when {
            at < 3 && views >= 0 -> listOf("press", views + d.below(3))
            at < 5 && fields().isNotEmpty() -> d.below(fields().size).let { k -> listOf("write", k, d.of(if (k == 0) said - TWO else said)) }
            at < 8 -> outside()
            at < 13 && tiles > 0 -> listOf("menu", d.below(tiles), d.below(8), d.below(10))
            at < 14 && named("Add from library") != null -> listOf("library", 1 + d.below(3))
            else -> {
                val rest = others.indices.filter { k ->
                    val words = own(others[k])
                    !off(others[k]) && words.singleOrNull()?.contains("PDF") != true && words !in LEFT_OUT && (words != listOf("Delete web") || d.rarely(4)) && (words != listOf("New web") || h.webs.library.webs.size < 4)
                }
                if (rest.isEmpty()) listOf("away") else listOf("press", d.of(rest))
            }
        }
    }

    /** Where a press went, and back at once. */
    private fun went(): List<Any?> {
        test.waitForIdle()
        val to = h.neue.page
        if (to == Page.FORMAT) return emptyList()
        val asked = if (to == Page.SIDING) listOf(h.webs.sidingDeckId?.let(::met), h.webs.sidingAgainst?.let(::met)) else emptyList()
        away {}
        return listOf(to.name) + asked
    }

    /** A file's words, the ids the app made in them named, and a payload's keys in the order of their letters: they are read into another's. */
    private fun told(text: String) = MADE.replace(text.lines().joinToString("\n") { if (it.startsWith("{")) sorted(Json.parseToJsonElement(it)).toString() else it }) { met(it.value) }

    private fun sorted(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> e
        is JsonArray -> JsonArray(e.map(::sorted))
        is JsonObject -> JsonObject(e.toSortedMap().mapValues { sorted(it.value) })
    }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        when (step[0]) {
            "press" -> others()[int(1)].let { node ->
                val words = own(node)
                val file = if (words == listOf("Export .ydkw")) runBlocking { h.webs.fileText(h.webs.selected!!) } else null
                press(node)
                return listOf(words) + listOfNotNull(file?.let(::told)) + went()
            }
            "write" -> write(fields()[int(1)], step[2] as String)
            "menu" -> {
                rightPress(tiles()[int(1)])
                val rows = menu(int(2))
                test.waitForIdle()
                return listOf(rows) + (if (h.neue.menu != null) listOf(menu(int(3))) else emptyList()) + went()
            }
            "library" -> { press("Add from library"); return menu(int(1)) }
            "away" -> away {}
            "opens" -> away { if (h.builder.deckId != "deck-${step[1]}") h.openDeck("deck-${step[1]}") }
            "loses" -> away { h.builder.run { removeAt(index.byId(deck.main[int(1)])!!, DeckSection.MAIN, int(1)) } }
            "saves" -> away { h.builder.save(quiet = true) { h.decksReload++ } }
            "share" -> test.runOnIdle { h.webs.share("web-1", "deck-${step[1]}", step[2] as Int?, step[3] as String?) }
            "star" -> test.runOnIdle { h.webs.star("web-1", "deck-${step[1]}", step[2] as Boolean) }
            "gone" -> test.runOnIdle { h.webs.remove("web-1", "deck-${step[1]}") }
            "plans" -> test.runOnIdle { h.webs.saveSiding("deck-${step[1]}", SidingScripts.sidings[int(2)], h.builder) }
            // As a sync brings a web, or takes one away.
            "adopt" -> test.runOnIdle { h.webs.adopt(FormatScripts.others[int(1)]) }
            "forget" -> test.runOnIdle { h.webs.forget("web-${step[1]}") }
            "logs" -> test.runOnIdle {
                val name = SidingScripts.decks[int(1)].first
                h.prep.log(TestGame(h.prep.newId("g"), System.currentTimeMillis(), h.prep.active?.deckId, "deck-${step[1]}", name, step[3] as String, int(4), step[2] as String))
            }
            else -> error("no such step: $step")
        }
        return null
    }

    /** Its label stands over the whole of them and heads a column: once alone, they are not read yet. The event's odds are read off the frame thread, and till then stand as nothing known. */
    private fun read() {
        settled()
        val until = System.currentTimeMillis() + 40_000
        while (named("Read the field") != null && words(page).let { w -> w.count { it == "Your match win" } < 2 && w.none { it.startsWith("Give the decks their shares") } }) {
            check(System.currentTimeMillis() < until) { "never read: ${words(page)}" }
            settled()
        }
    }

    private fun left(): Map<String, Any?> {
        read()
        val webs = h.webs.library.webs.map { w -> listOf(met(w.id), w.name, w.notes, w.entries.map { listOf(met(it.deckId), it.mine, it.share, it.shareSource) }) }
        val decks = runBlocking { h.deps.deckRepository.all() }.map { s ->
            listOf(met(s.entry.id), s.entry.name, s.entry.deck.run { listOf(main.size, extra.size, side.size) }, s.extended?.keys?.sorted(), s.extended?.get(SidingCodec.KEY)?.let(::renamed))
        }.sortedBy { it[0] as String }
        return mapOf(
            "words" to words(page), "presses" to others().joinToString("") { if (off(it)) "0" else "1" }, "webs" to webs, "decks" to decks,
            "open" to h.webs.selected?.id?.let(::met), "view" to if (h.webs.showMatchups) 2 else if (h.webs.showEvent) 1 else 0,
            "builder" to listOf(h.builder.deckId?.let(::met), h.builder.dirty),
        )
    }

    fun played(): String {
        val on = if (d.rarely(6)) null else d.below(6)
        h.neue.update(persist = false) { NeuePreferences(autoSave = false) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        h.neue.page = Page.FORMAT
        val slot = BarSlot()
        test.setContent {
            LaunchedEffect(h.webs.sidingAsked) { if (h.webs.sidingAsked > 0) h.neue.go(Page.SIDING) }
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalEffectsHolders provides h, LocalBarSlot provides slot, LocalOverlays provides h.overlays) {
                    Box(Modifier.requiredSize(1920.dp, TALL.dp)) {
                        // What the window's bar holds of the page, before it.
                        Column {
                            slot.shown?.let { bar -> Row { bar.subject?.let { Words(it) }; bar.after?.invoke(this); bar.actions?.invoke(this) } }
                            if (shown) FormatPage(h.deps, h.webs, h.builder, h.neue, h.decksReload, onOpenDeck = h::openDeck)
                        }
                        OverlayLayer(h.overlays)
                    }
                }
            }
        }
        var was = left()
        val lines = mutableListOf(BuilderScripts.json(was).toString())
        repeat(STEPS) {
            val step = next()
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            read()
            val said = said()
            val now = left()
            lines += BuilderScripts.json(listOf(step, answer, said, changed(was, now))).toString()
            was = now
        }
        return "{\"script\":$n,\"on\":$on,\"kept\":${PrepScripts.which(n)},\"webs\":${FormatScripts.which(n)},\"file\":${FormatScripts.file(n)},\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 40
        val COUNTS = Regex("\\d+ · \\d+ · \\d+( · on the builder)?")

        /** What only the network can answer, and what opens a menu, which is a step of its own. */
        val LEFT_OUT = listOf(listOf("Read the field"), listOf("Read again"), listOf("Add from library"))

        /** Of two lines, as notes may be. */
        const val TWO = "One\nand two"
        val MADE = Regex("[0-9a-f]{8}-[0-9a-f-]{27}")
    }
}

/** Tall enough for the whole of every view. */
private const val TALL = 4000

/** The webs there are, the files a person picks, and a file of scripts. */
internal object FormatScripts {
    /** The webs a script begins with: the field with an empty one beside it, the field alone, or none. */
    private val webs = listOf(
        listOf(SidingScripts.web.copy(notes = "Mostly Reeds."), DeckWeb("web-2", " ")),
        listOf(SidingScripts.web),
        emptyList(),
    )

    fun which(n: Int) = if (n % 8 == 7) 2 else n % 2

    /** Webs as another device has them: the field without one deck and another yours, the empty one named, and one with a deck that is not here. */
    val others = listOf(
        SidingScripts.web.copy(name = "The regional, again", entries = SidingScripts.web.entries.drop(1).map { it.copy(mine = it.deckId == "deck-3") }),
        DeckWeb("web-2", "Locals", "Small."),
        DeckWeb("web-3", "Elsewhere", entries = listOf(WebEntry("deck-far", share = 40, shareSource = WebEntry.SOURCE_TOPS), WebEntry("deck-5", mine = true))),
    )

    private val field = WebCodec.write(
        WebFile("Autumn", "Two rooms.", SidingScripts.decks.take(3).mapIndexed { at, (name, deck, extended) -> WebFileDeck("deck-$at", name, YdkDocument(deck, extended = extended), at == 0, if (at == 1) 25 else null) }),
    )

    /** What the picker hands over: a web, a deck, words that are neither, a web cut short, and nothing. */
    private val files = listOf(
        ImportedFile("Autumn.ydkw", field),
        ImportedFile("A new.list.ydk", "#main\n900000001\n900000001\n900000002\n#extra\n900000008\n!side\n900000007\n"),
        ImportedFile("notes.txt", "Hello."),
        ImportedFile("cut.ydkw", field.lines().take(1).joinToString("\n")),
        null,
    )

    fun file(n: Int) = n % files.size

    private val json = Json { encodeDefaults = true }

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        PrepScripts.forgetVersions()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            // Each write is a moment after the last, as a person's are.
            val clock = AtomicLong(1_000)
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, clock = clock::incrementAndGet, picked = files[file(n)], library = Dispatchers.Unconfined) { library, prefs ->
                SidingScripts.decks.forEachIndexed { at, (name, deck, extended) -> library.save("deck-$at", name, deck, extended) }
                prefs.saveWebs(WebLibrary(webs[which(n)]))
                prefs.savePrep(PrepScripts.doc(n))
            }
            h.prep.load()
            BuilderScripts.waited { h.prep.loaded && h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            lateinit var out: String
            // What the page reads off the frame thread comes back on it, as in the app: written from another, it can be lost.
            runDesktopComposeUiTest(width = 1920, height = TALL, effectContext = StandardTestDispatcher(), testTimeout = 10.minutes) { out = FormatScript(n, h, this).played() }
            return out
        } finally {
            scope.cancel()
        }
    }

    private fun web(web: DeckWeb) = json.encodeToJsonElement(DeckWeb.serializer(), web)

    fun file(which: List<Int>): String = buildString {
        fun <T> rows(all: List<T>, row: (T) -> Any?) = append(all.joinToString(",\n") { BuilderScripts.json(row(it)).toString() })
        append("{\"format\":1,\n\"cards\":[\n").append(BuilderScripts.pool.joinToString(",\n") { card(it).toString() })
        append("\n],\n\"decks\":[\n")
        rows(SidingScripts.decks) { (name, deck, extended) -> listOf(name, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, extended) }
        append("\n],\n\"web\":[\n")
        rows(SidingScripts.web.entries) { listOf(it.deckId, it.mine, it.share) }
        append("\n],\n\"sidings\":[\n")
        rows(SidingScripts.sidings) { SidingCodec.node(it) }
        append("\n],\n\"docs\":[\n")
        rows(PrepScripts.docs) { json.encodeToJsonElement(PrepDoc.serializer(), it) }
        append("\n],\n\"webs\":[\n")
        rows(webs) { of -> of.map(::web) }
        append("\n],\n\"others\":[\n")
        rows(others, ::web)
        append("\n],\n\"files\":[\n")
        rows(files) { file -> file?.let { JsonObject(mapOf("name" to JsonPrimitive(it.name), "text" to JsonPrimitive(it.content))) } }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}
