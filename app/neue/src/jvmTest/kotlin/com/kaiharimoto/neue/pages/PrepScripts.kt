package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.requiredSize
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
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.DrillStat
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.siding.SidingCodec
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
import com.kaiharimoto.neue.prep.PrepPage
import com.kaiharimoto.neue.prep.PrepTab
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.tools.card
import com.kaiharimoto.neue.tools.inDays
import com.kaiharimoto.neue.tools.near
import com.kaiharimoto.neue.prep.withOpponentCards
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
import kotlinx.serialization.json.longOrNull

/**
 * What a person does on Prep, a step after another, on the page itself: its fields written in, its choices and actions pressed on
 * all five tabs, and everything it says read after each step, with the document as it is kept.
 */
@OptIn(ExperimentalTestApi::class)
internal class PrepScript(private val n: Int, h: NeueHolders, test: ComposeUiTest) : PageScript(h, test, n) {
    private val d = Draw("PrepScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)

    /** The switches of the things to bring, each one to a reader. */
    private fun ticks() = presses.filter { SemanticsProperties.ToggleableState in it.config && own(it) == listOf("On", "Off") }

    /** Everything else there is to press. */
    private fun others() = presses.filter { it !in ticks() }

    private fun fields() = page.filter { it.field() }

    private fun isCopy(node: SemanticsNode) = own(node).firstOrNull()?.let { it.startsWith("[") || it.startsWith("#") } == true

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.PREP; shown = true }
    }

    private fun outside(): Step = when (d.below(12)) {
        0, 1 -> listOf("away")
        2, 3 -> listOf("logs", d.below(5), d.of(listOf("W", "L", "D")), d.of(listOf("FIRST", "SECOND")), 1 + d.below(3), d.of(listOf(null, "person", "ai", "self")))
        4 -> listOf("plans", d.below(4), d.below(SidingScripts.sidings.size))
        5 -> listOf("opens", d.below(6))
        6 -> h.builder.run { deck.main.indices.filter { index.byId(deck.main[it]) != null } }.let { if (it.isEmpty()) listOf("away") else listOf("loses", d.of(it)) }
        7 -> listOf("saves")
        8, 9 -> listOf("share", d.below(4), d.of(listOf(null, 0, 10, 35)))
        10 -> if (d.rarely(4)) listOf("gone", d.below(4)) else listOf("away")
        else -> if (notes.isEmpty()) listOf("away") else listOf("undo", notes.lastIndex)
    }

    private val said = listOf("Regional", "", " Autumn cup ", "120", "9", "12a4", "1000", "0", "a", "Two ways", "Reeds")

    private fun next(): Step {
        val others = others()
        val at = d.below(20)
        val tab = others.indexOfFirst { own(it) == listOf(PrepTab.PLAN.title) }
        return when {
            at < 3 && tab >= 0 -> listOf("press", tab + d.below(PrepTab.entries.size))
            at < 7 && fields().isNotEmpty() -> d.below(fields().size).let { k -> listOf("write", k, if (d.rarely(3)) d.of(listOf("<today>", "<today+3>", "<today+30>", "<today-2>")) else d.of(said)) }
            at < 9 -> outside()
            at < 11 && ticks().isNotEmpty() -> listOf("tick", d.below(ticks().size))
            at < 13 && others.any { own(it).singleOrNull()?.endsWith("…") == true && !own(it).single().contains(" · PDF") } -> listOf("menu", d.below(2), d.below(8))
            else -> {
                val copies = others.indices.filter { isCopy(others[it]) }
                if (copies.isNotEmpty() && d.below(2) == 0) return listOf(if (d.rarely(5)) "right" else "press", d.of(copies))
                val rest = others.indices.filter { k ->
                    val words = own(others[k])
                    k !in copies && !off(others[k]) && words != listOf("Copy as text") && words.singleOrNull()?.contains("PDF") != true && words.singleOrNull()?.endsWith("…") != true &&
                        (words != listOf("Remove this event") || d.rarely(6)) && (words != listOf("New event") || h.prep.doc.events.size < 4)
                }
                if (rest.isEmpty()) listOf("away") else listOf("press", d.of(rest))
            }
        }
    }

    /** [words] typed over what the field at [at] says, a letter at a time, as the page takes each. */
    private fun type(at: Int, words: String) {
        if (words.isEmpty()) write(fields()[at], "")
        words.forEachIndexed { n, letter ->
            val field = fields()[at]
            write(field, if (n == 0) "$letter" else "${field.has(SemanticsProperties.EditableText)!!.text}$letter")
            look()
        }
    }

    private fun day(words: String) = Regex("<today([+-]\\d+)?>").replace(words) { inDays(it.groupValues[1].ifEmpty { "0" }.toInt()) }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        when (step[0]) {
            "press" -> others()[int(1)].let { node ->
                val words = own(node)
                press(node)
                test.waitForIdle()
                // Siding's own page: back at once.
                if (h.neue.page == Page.SIDING || h.webs.sidingDeckId != null) away { h.webs.sidingDeckId = null }
                return words
            }
            "right" -> rightPress(others()[int(1)])
            "tick" -> press(ticks()[int(1)])
            "write" -> type(int(1), day(step[2] as String))
            "menu" -> {
                press(others().filter { own(it).singleOrNull()?.endsWith("…") == true && !own(it).single().contains("PDF") }[int(1)])
                val before = page.size
                look()
                val rows = presses.filter { it !in page.take(before) }.takeLast(page.size - before).filter { it.pressed() }
                val all = rows.map { own(it).joinToString(" ") }
                press(rows[minOf(int(2), rows.lastIndex)])
                return all
            }
            "undo" -> test.runOnIdle { notes[int(1)].onAction() }
            "away" -> away {}
            "opens" -> away { if (h.builder.deckId != "deck-${step[1]}") h.openDeck("deck-${step[1]}") }
            "loses" -> away { h.builder.run { removeAt(index.byId(deck.main[int(1)])!!, DeckSection.MAIN, int(1)) } }
            "saves" -> away { h.builder.save(quiet = true) { h.decksReload++ } }
            "share" -> test.runOnIdle { h.webs.share("web-1", "deck-${step[1]}", step[2] as Int?) }
            "gone" -> test.runOnIdle { h.webs.remove("web-1", "deck-${step[1]}") }
            "plans" -> test.runOnIdle { h.webs.saveSiding("deck-${step[1]}", SidingScripts.sidings[int(2)], h.builder) }
            // A game Ai logs while the page is open.
            "logs" -> test.runOnIdle {
                val name = SidingScripts.decks[int(1)].first
                h.prep.log(TestGame(h.prep.newId("g"), System.currentTimeMillis(), h.prep.active?.deckId, "deck-${step[1]}", name, step[3] as String, int(4), step[2] as String, source = step[5] as String?, by = "ai"))
            }
            else -> error("no such step: $step")
        }
        return null
    }

    /** [text]'s days by how far off they are, and those in digits alone: a field that takes nothing else has a day that was typed into it. */
    private fun days(text: String): String {
        val whole = (-60..60).fold(near(text)) { said, n -> said.replace(inDays(n).replace("-", ""), "<today${if (n < 0) "$n" else "+$n"} in digits>") }
        return counts().fold(whole) { said, count -> said.replace(Regex("\\b$count\\b"), COUNT) }
    }

    /** What the players' field keeps of a day that was typed into it: its first five digits, which are others in another month. */
    private fun counts(): Set<String> = (-60..60).map { inDays(it).replace("-", "").take(5) }.toSet()

    /** The same in what a press answers and what is said of it. */
    private fun days(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> if (e.isString) JsonPrimitive(days(e.content)) else e
        is JsonArray -> JsonArray(e.map(::days))
        is JsonObject -> e
    }

    /** Ids and moments, which are another at every run, and days by how far off they are. */
    private fun same(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> if (e.isString) JsonPrimitive(days(met(e.content))) else if (e.content in counts()) JsonPrimitive(COUNT) else if ((e.longOrNull ?: 0) > 1_000_000_000_000) JsonPrimitive("<now>") else e
        is JsonArray -> JsonArray(e.map(::same))
        is JsonObject -> JsonObject(e.mapValues { same(it.value) })
    }

    private var first = true

    /** The event's odds are read off the frame thread, and till then stand as if the field had no shares: as long as it has some, they are waited for a moment. */
    private fun read() {
        settled()
        val until = System.currentTimeMillis() + 10_000
        while (System.currentTimeMillis() < until && words(page).any { it.startsWith("Give the field's decks their shares") } && h.webs.library.webs.any { w -> (first || w.id == h.prep.active?.webId) && w.entries.any { (it.share ?: 0) > 0 } }) settled()
        first = false
    }

    private fun left(): Map<String, Any?> {
        read()
        val doc = Json { encodeDefaults = true }.encodeToJsonElement(PrepDoc.serializer(), h.prep.doc) as JsonObject
        return mapOf("words" to words(page).filterNot { it.startsWith("Checked against ") }.map { if (it.matches(CLOCK)) "<clock>" else days(it) }, "presses" to others().joinToString("") { if (off(it)) "0" else "1" }) + doc.mapValues { same(it.value) }
    }

    fun played(): String {
        val on = if (d.rarely(6)) null else d.below(6)
        h.neue.update(persist = false) { NeuePreferences(autoSave = false) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        h.neue.page = Page.PREP
        h.prep.stamp = { h.withOpponentCards(it) }
        val slot = BarSlot()
        test.setContent {
            LaunchedEffect(h.webs.sidingAsked) { if (h.webs.sidingAsked > 0) h.neue.go(Page.SIDING) }
            Held(slot) {
                Box(Modifier.requiredSize(wide.dp, TALL.dp)) {
                    // What the window's bar holds of the page, before it.
                    Column {
                        slot.shown?.let { bar -> Row { bar.subject?.let { Words(it) }; bar.after?.invoke(this); bar.actions?.invoke(this) } }
                        if (shown) PrepPage(h.prep, h.webs, h.builder, h.neue, h.decksReload)
                    }
                    OverlayLayer(h.overlays)
                }
            }
        }
        var was = left()
        val lines = mutableListOf(BuilderScripts.json(was).toString())
        repeat(STEPS) {
            val step = next()
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            settled()
            val said = said()
            val now = left()
            lines += JsonArray(listOf(BuilderScripts.json(step), days(BuilderScripts.json(answer)), days(BuilderScripts.json(said)), BuilderScripts.json(changed(was, now)))).toString()
            was = now
        }
        return "{\"script\":$n${if (phone) ",\"phone\":true" else ""},\"on\":$on,\"kept\":${PrepScripts.which(n)},\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 40

        /** The three minutes of a drill, which run on. */
        val CLOCK = Regex("\\d:\\d\\d")
    }
}

/** Tall enough for the whole of every tab: what is scrolled away cannot be pressed with the right button. */
private const val TALL = 4000

/** A day's first five digits, in the players' field and in what is kept of it. */
private const val COUNT = "<a day's five digits>"

/** What is prepared for, and a file of scripts. */
internal object PrepScripts {
    private fun game(n: Int, against: Int, result: String, turn: String = TestGame.FIRST, game: Int = 1, reason: String? = null, minutes: Int? = null, source: String? = null, round: Int? = null, print: String? = null, keys: List<Int> = emptyList(), cards: List<Int>? = null, by: String? = null) = TestGame(
        "g-$n", 1_000L + n, "deck-0", if (cards == null) "deck-$against" else "deck-old", if (cards == null) SidingScripts.decks[against].first.ifEmpty { "Nameless" } else "An older list", turn, game, result, reason,
        keyCards = keys, minutes = minutes, eventId = round?.let { "ev-one" }, round = round, deckPrint = print, source = source, opponentCards = cards, by = by,
    )

    private fun at(n: Int) = 900_000_000 + n

    /** Its dates are written by how far off they are, and its moments are of long ago. */
    val docs = listOf(
        PrepDoc(
            events = listOf(
                PrepEvent("ev-old", "Locals", "<today-2>"),
                PrepEvent("ev-one", "The regional", "<today+10>", tier = 2, attendance = 70, webId = "web-1", deckId = "deck-0", deadline = "<today+8>", checked = listOf("sleeves"), otherShare = 10, otherWin = 45),
            ),
            games = listOf(
                game(1, 2, "W"), game(2, 2, "L", TestGame.SECOND, 2, TestGame.REASON_BRICK, 28), game(3, 2, "W", game = 3, minutes = 31, keys = listOf(at(1), at(6))), game(4, 1, "L", reason = TestGame.REASON_OUTPLAYED, minutes = 9),
                game(5, 1, "D", TestGame.SECOND, reason = TestGame.REASON_TIME, minutes = 40), game(6, 2, "W", source = "ai", by = "ai"), game(7, 3, "L", source = "self"), game(8, 1, "W", print = "an older print", keys = listOf(at(1))),
                game(9, 2, "L", TestGame.SECOND, cards = (20..33).map(::at)), game(10, 0, "W"), game(11, 2, "W", round = 1), game(12, 1, "L", round = 2),
            ),
            drills = mapOf("m-a:FIRST" to DrillStat(3, 2, 5_000, 2), "m-a:SECOND" to DrillStat(1, 0, 9_000, 0)),
            active = "ev-one",
        ),
        PrepDoc(),
        PrepDoc(events = listOf(PrepEvent("ev-bare", "", "soon", tier = 3, attendance = 900, deckId = "deck-4")), sources = listOf("ai"), earlier = false),
    )

    fun which(n: Int) = if (n % 6 == 5) 1 else if (n % 6 == 4) 2 else 0

    private val json = Json { encodeDefaults = true }

    fun doc(n: Int): PrepDoc = json.decodeFromString(PrepDoc.serializer(), Regex("<today([+-]\\d+)>").replace(json.encodeToString(PrepDoc.serializer(), docs[which(n)])) { inDays(it.groupValues[1].toInt()) })

    /** The versions an earlier script kept of its decks: every test of a run shares one folder. */
    fun forgetVersions() = File(Platform.dataDir, DeckVersions.FOLDER).listFiles().orEmpty().filter { it.name.startsWith("deck-") }.forEach { it.deleteRecursively() }

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        forgetVersions()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, library = Dispatchers.Unconfined) { library, prefs ->
                SidingScripts.decks.forEachIndexed { at, (name, deck, extended) -> library.save("deck-$at", name, deck, extended) }
                prefs.saveWebs(WebLibrary(listOf(SidingScripts.web)))
                prefs.savePrep(doc(n))
            }
            h.prep.load()
            BuilderScripts.waited { h.prep.loaded && h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            lateinit var out: String
            runDesktopComposeUiTest(width = if (n >= PHONES) 412 else 1920, height = TALL, effectContext = StandardTestDispatcher(), testTimeout = 10.minutes) { out = PrepScript(n, h, this).played() }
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
        append("\n],\n\"sidings\":[\n")
        rows(SidingScripts.sidings) { SidingCodec.node(it) }
        append("\n],\n\"docs\":[\n")
        rows(docs) { json.encodeToJsonElement(PrepDoc.serializer(), it) }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}
