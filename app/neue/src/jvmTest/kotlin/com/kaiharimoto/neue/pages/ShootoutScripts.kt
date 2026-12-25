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
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.hand.HandGoals
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.web.WebLibrary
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
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.run
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shell.LocalBarSlot
import com.kaiharimoto.neue.shootout.ShootoutBarItems
import com.kaiharimoto.neue.shootout.ShootoutPage
import com.kaiharimoto.neue.shootout.ShootoutVersus
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.card
import java.io.File
import java.math.BigDecimal
import java.math.MathContext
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
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive

/**
 * What a person does on Shootout, a step after another, on the page itself: hands judged alone and against an opponent, before and
 * after siding, one card against another, the results read and the hands behind them changed and erased, and after each step
 * everything the page says with every hand as it is kept.
 */
@OptIn(ExperimentalTestApi::class)
internal class ShootoutScript(private val n: Int, h: NeueHolders, test: ComposeUiTest, private val passes: (Long) -> Unit) : PageScript(h, test) {
    private val d = Draw("ShootoutScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)
    private val s: Shootouts get() = h.shootout

    /** A dialog is open over the page: the hands behind a number, the results for the guide, how far Ai is trusted, its rules, or a card's substitute. */
    private val asks get() = s.behind != null || s.deckReading.writeUp != null || s.teach.trustOpen || s.teach.rubricOpen || s.view == Shootouts.View.VERSUS && s.versus.choosing

    /** Everything there is to press but the fields; while a dialog is open, what is in it alone. */
    private fun others(): List<SemanticsNode> {
        val from = if (asks) page.indexOfLast { !it.pressed() && title(words(listOf(it)).singleOrNull() ?: "") } + 1 else 0
        check(from > 0 || !asks) { "no dialog in ${words(page)}" }
        return page.drop(from).filter { it.pressed() && !it.field() }
    }

    private fun title(words: String) = words in listOf("Choose its substitute", "Trust", "Rubric") || words.startsWith("Into the guide of ") || " behind this number, newest first." in words

    private fun fields() = page.filter { it.field() }

    private fun isCopy(node: SemanticsNode) = own(node).firstOrNull()?.startsWith("[") == true

    private fun isMenu(node: SemanticsNode) = own(node).singleOrNull()?.endsWith("…") == true

    /** Nothing of Shootout's under way any more, and the page drawn after it. */
    private fun worked() {
        fun busy() = s.loading || s.thinking || s.versus.thinking || s.scope.coroutineContext[Job]!!.children.any { it.isActive }
        var still = 0
        while (still < 2) {
            if (!SwingUtilities.isEventDispatchThread()) SwingUtilities.invokeAndWait {}
            still = if (busy()) 0 else still + 1
            if (still == 0) Thread.sleep(1)
        }
    }

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.SHOOTOUT; shown = true }
    }

    private fun outside(): Step = when (d.below(9)) {
        0, 1 -> listOf("away")
        2 -> listOf("opens", d.below(6))
        3 -> h.builder.run { deck.main.indices.filter { index.byId(deck.main[it]) != null } }.let { if (it.isEmpty()) listOf("away") else listOf("loses", d.of(it)) }
        4 -> listOf("saves")
        5, 6 -> listOf("plans", d.below(3), d.below(ShootoutScripts.sidings.size))
        7 -> listOf("share", d.below(4))
        else -> if (notes.isEmpty()) listOf("away") else listOf("undo", notes.lastIndex)
    }

    private val sought = listOf("quiet", "hollow", "tide", "zzz", "", "snare", "a", "pike", "ash")

    /** How long a hand is looked at: a moment, or now and then far longer. */
    private fun looked() = if (d.rarely(9)) 40_000 + d.below(60_000) else 1_500 + d.below(9_000)

    /** Whether hands are being judged now. */
    private val judging get() = s.running || s.versus.running

    private fun next(): Step {
        val others = others()
        val at = d.below(24)
        // What is scrolled out of sight is not pressed; and an interview is a talk with Ai, and there is none here to talk.
        fun ways() = others.indices.filter { k -> others[k].boundsInRoot.height > 0f && !off(others[k]) && !isMenu(others[k]) && own(others[k]).none { "interview" in it } }
        if (asks) return when {
            at in 12..14 && others.any(::isMenu) -> listOf("menu", d.below(others.count(::isMenu)), d.below(6))
            fields().isNotEmpty() && at < 8 -> listOf("write", 0, d.of(sought))
            at > 18 || ways().isEmpty() -> listOf("back")
            else -> listOf("press", d.of(if (at < 12) ways().takeLast(4) else ways()))
        }
        val menus = others.count(::isMenu)
        fun press(of: (SemanticsNode) -> Boolean) = ways().filter { of(others[it]) }.let { if (it.isEmpty()) null else listOf("press", d.of(it)) }
        val v = s.versus
        val sets = s.view == Shootouts.View.SETUP && s.bench != null
        val picks = s.view == Shootouts.View.VERSUS && !judging && v.phase != ShootoutVersus.Phase.RESULTS
        return when {
            s.asking != null && at < 6 -> listOf("write", 0, d.of(listOf("They had it.", "", " Two lamps ")))
            s.asking != null && at < 12 -> listOf(d.of(listOf("back", "done")))
            judging && at < 11 -> listOf("plays", d.of(listOf(1, 3, 8, 24)))
            sets && s.opponentId == null && menus > 1 && at < 5 -> listOf("menu", 1, 1 + d.below(3))
            sets && at < 11 -> if (d.below(3) == 0) press { own(it) == listOf("Compare two cards") } else null ?: listOf("key", "SHOOTOUT_START")
            // A card of the deck, then what might take its place, then the hands.
            picks && at < 14 -> when {
                v.card == null -> press { own(it).lastOrNull()?.startsWith("×") == true }
                v.substitute == null || d.rarely(6) -> press { own(it) == listOf("Choose a card") || own(it) == listOf("Change") }
                else -> listOf("key", "SHOOTOUT_START")
            }
            at < 13 && !judging && !sets && !picks -> press { own(it).singleOrNull()?.let { w -> w !in listOf("Setup", "Shootout") } == true }
            at < 15 -> outside()
            at < 16 -> listOf("key", d.of(KEYS).name)
            at < 17 -> listOf("back")
            at < 18 -> listOf("waits", d.of(listOf(20_000, 65_000, 400_000)))
            at < 19 && menus > 0 -> listOf("menu", d.below(menus), d.below(8))
            else -> press { true }
        } ?: listOf("away")
    }

    /** What a hand is worth to who judges it here: by its cards, and a little by chance. */
    private fun worth(cards: List<Int>) = cards.sumOf { WORTH[it - 900_000_000] ?: 0 } + d.below(3) - 1

    private fun answered(worth: Int) = when { worth >= 5 -> "1"; worth >= 3 -> "2"; worth >= 1 -> "3"; worth >= -1 -> "4"; else -> "5" }

    private fun does(key: String) = when (key) {
        "done" -> h.run(DeskAction.SHOOTOUT_START)
        "back" -> h.dismiss()
        else -> h.run(DeskAction.valueOf("SHOOTOUT_" + PLAYED.getValue(key)))
    }

    /** Hands judged one after another: what was done to each and how long it was looked at. */
    private fun plays(hands: Int): List<List<Any>> {
        val all = mutableListOf<List<Any>>()
        fun one(key: String, ms: Int = 0) {
            passes(ms.toLong())
            test.runOnIdle { does(key) }
            worked()
            all += listOf(key, ms)
        }
        repeat(hands) {
            val versus = s.versus.deal.takeIf { s.versus.running }
            if (versus == null && !s.running) return all
            if (d.rarely(6)) one(d.of(listOf("D", "E", "B", "I", "O", "T", "C")))
            val key = if (versus != null) answered(worth(s.versus.myShown(versus).let { it.opening + listOfNotNull(it.draw) })) else when (val p = s.proposal) {
                is Proposal.Rate -> answered(worth(s.myHand(p).let { it.opening + listOfNotNull(it.draw) }))
                is Proposal.Compare -> s.myPair(p).let { (left, right) -> if (worth(left.opening) >= worth(right.opening)) "L" else "R" }
                null -> return all
            }
            one(key, looked())
            if (s.asking != null) one(d.of(listOf("C", "B", "done")))
            if (s.asking != null) one(d.of(listOf("back", "done")))
        }
        return all
    }

    /** Where a press led, and back at once. */
    private fun went(): List<Any?> {
        worked()
        test.waitForIdle()
        val asked = h.builder.asking != null
        if (asked) test.runOnIdle { h.builder.answer(save = false) }
        test.waitForIdle()
        worked()
        val to = h.neue.page
        if (to == Page.SHOOTOUT) return emptyList()
        val told = listOf(to.name, h.builder.deckId?.let(::met), h.webs.sidingDeckId, h.webs.sidingAgainst)
        // Siding's own page: a card sided out goes out as it opens.
        away { h.webs.sidingDeckId = null; h.webs.sidingAgainst = null }
        return told + listOfNotNull("asked".takeIf { asked })
    }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        when (step[0]) {
            "press" -> others()[int(1)].let { node ->
                val words = own(node)
                press(node)
                return listOf(words) + went()
            }
            "write" -> {
                write(fields()[int(1)], step[2] as String)
                // What is looked for is looked for a moment after it was written.
                test.mainClock.advanceTimeBy(1_000)
            }
            "menu" -> {
                press(others().filter(::isMenu)[int(1)])
                val before = page.size
                look()
                val rows = page.drop(before).filter { it.pressed() && !it.field() }
                val all = rows.map { own(it).joinToString(" ") }
                press(rows[minOf(int(2), rows.lastIndex)])
                return all
            }
            "plays" -> return plays(int(1))
            "key" -> test.runOnIdle { h.run(DeskAction.valueOf(step[1] as String)) }
            "back" -> test.runOnIdle { h.dismiss() }
            "done" -> test.runOnIdle { does("done") }
            "waits" -> passes(int(1).toLong())
            "undo" -> test.runOnIdle { notes[int(1)].onAction() }
            "away" -> away {}
            "opens" -> away { if (h.builder.deckId != "deck-${step[1]}") { h.openDeck("deck-${step[1]}"); if (h.builder.asking != null) h.builder.answer(save = false) } }
            "loses" -> away { h.builder.run { removeAt(index.byId(deck.main[int(1)])!!, DeckSection.MAIN, int(1)) } }
            "saves" -> away { h.builder.save(quiet = true) { h.decksReload++ } }
            "plans" -> away { h.webs.saveSiding("deck-${step[1]}", ShootoutScripts.sidings[int(2)], h.builder) }
            "share" -> test.runOnIdle { h.webs.share("web-1", "deck-${step[1]}", 20) }
            else -> error("no such step: $step")
        }
        return null
    }

    /** How little chance the fit gave the answer, to nine figures: the last ones are the computer's own. */
    private fun near(trial: JsonObject) = JsonObject(trial.mapValues { (key, v) -> if (key == "surprised") JsonPrimitive(BigDecimal(v.jsonPrimitive.double).round(MathContext(9)).toDouble()) else v })

    private fun left(): Map<String, Any?> {
        worked()
        settled()
        val folder = File(Platform.dataDir, "shootout")
        val files = folder.walkTopDown().filter { it.isFile }.sortedBy { it.path }.associate { it.relativeTo(folder).invariantSeparatorsPath to Json.parseToJsonElement(it.readText()) as JsonObject }
        return mapOf(
            "words" to words(page).map { WHEN.replace(it, "<then>") }, "presses" to others().joinToString("") { if (off(it)) "0" else "1" }, "view" to listOf(s.view.name, s.versus.phase.name),
            "games" to files.flatMap { (name, file) -> (file["trials"] as? JsonArray).orEmpty().map { listOf(name, near(it as JsonObject)) } },
            "kept" to files.mapValues { (_, file) -> JsonObject(file - "trials") as JsonElement },
        )
    }

    fun played(): String {
        val on = if (d.rarely(8)) null else d.of(listOf(0, 0, 0, 1, 2, 3, 4, 5))
        val ai = ShootoutScripts.ai(n)
        h.neue.update(persist = false) { NeuePreferences(autoSave = false, ai = AiPrefs(enabled = ai)) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        h.neue.page = Page.SHOOTOUT
        val slot = BarSlot()
        test.setContent {
            LaunchedEffect(h.webs.sidingAsked) { if (h.webs.sidingAsked > 0) h.neue.go(Page.SIDING) }
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalEffectsHolders provides h, LocalBarSlot provides slot, LocalOverlays provides h.overlays) {
                    Box(Modifier.requiredSize(1920.dp, HIGH.dp)) {
                        // What the window's bar holds of the page, before it; a session's own while one runs.
                        Column {
                            if (h.shootout.running) Row { ShootoutBarItems(h, narrow = false) }
                            else slot.shown?.let { bar -> Row { bar.subject?.let { Words(it) }; bar.after?.invoke(this); bar.actions?.invoke(this) } }
                            Box(Modifier.weight(1f)) { if (h.neue.page == Page.SIDING) SidingPage(h.webs, h.builder, h.neue, h.decksReload, onSave = {}, holders = h) else if (shown) ShootoutPage(h) }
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
            passes(1_000)
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            worked()
            settled()
            val said = said()
            val now = left()
            lines += BuilderScripts.json(listOf(step, answer, said, changed(was, now))).toString()
            was = now
        }
        return "{\"script\":$n,\"on\":$on,\"ai\":$ai,\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 40

        /** What a card is worth in a hand, by its place in the pool. */
        val WORTH = mapOf(1 to 2, 2 to 1, 3 to -2, 4 to 1, 6 to 0, 7 to -2, 14 to -1, 20 to 2, 21 to -1, 22 to 1, 24 to -2, 50 to 1)
        val PLAYED = mapOf(
            "1" to "ANSWER_1", "2" to "ANSWER_2", "3" to "ANSWER_3", "4" to "ANSWER_4", "5" to "ANSWER_5", "L" to "LEFT", "R" to "RIGHT", "D" to "DRAW_MINE", "E" to "DRAW_THEIRS",
            "B" to "TAG_BRICKED", "I" to "TAG_INTERRUPTED", "O" to "TAG_OUT_RESOURCED", "T" to "TAG_THEY_BRICKED", "C" to "DECIDING",
        )
        val KEYS = PLAYED.values.map { DeskAction.valueOf("SHOOTOUT_$it") } + listOf(DeskAction.SHOOTOUT_START, DeskAction.SHOOTOUT_STOP, DeskAction.SHOOTOUT_RESULTS, DeskAction.SHOOTOUT_RESULTS, DeskAction.SHOOTOUT_ACCEPT)

        /** A moment in the list of hands: said where the computer stands. */
        val WHEN = Regex("\\d{1,2} [A-Z][a-z]{2}, \\d\\d:\\d\\d")
    }
}

/** Tall enough for the whole of the results. */
private const val HIGH = 6000

/** The decks judged, the web they stand in, and a file of scripts. */
internal object ShootoutScripts {
    /** Whether Ai is on, though connected to nothing. */
    fun ai(n: Int) = n % 4 == 3

    private fun of(vararg n: Int) = n.map { DeckToolScenes.id(it) }

    private val groups = DeckGroups(
        listOf(DeckGroup("g-start", "Starters", 2, 0), DeckGroup("g-wall", "Walls", 0, 1), DeckGroup("g-none", "Nobody", 1, 2)),
        (of(1, 2, 50).associateWith { "g-start" }) + of(6, 7, 4).associateWith { "g-wall" },
    )

    private fun plan(out: List<CardId>, into: List<CardId>) = SidePlan(out, into, "", emptyMap())

    /** Plans a deck has, and those that come to it. */
    val sidings = listOf(
        DeckSiding(listOf(Matchup("m-a", "Two ways", "deck-1", first = plan(of(3, 14), of(20, 4)), second = plan(of(1, 14), of(20, 20))), Matchup("m-b", "Full", "deck-2", first = plan(of(14), of(20))))),
        DeckSiding(listOf(Matchup("m-c", "Lanterns", "deck-0", first = plan(of(21), of(24)), second = plan(of(21, 6), of(24, 24))))),
        DeckSiding(listOf(Matchup("m-d", "Full", "deck-2", first = plan(of(20, 21), of(1, 1)), second = plan(emptyList(), emptyList())), Matchup("m-e", "Gone", "deck-gone"))),
        DeckSiding.EMPTY,
    )

    private fun payload(siding: Int, grouped: Boolean) = SidingCodec.write(if (grouped) DeckGroupsCodec.write(null, StoredGroups(groups, Lens.DECK, HandGoals.EMPTY)) else null, sidings[siding])

    /** The first four are of a web; the others stand on their own. */
    val decks: List<Triple<String, Deck, JsonObject?>> = listOf(
        Triple("Lanterns", Deck(of(1, 1, 1, 2, 2, 2, 3, 103, 4, 6, 6, 6, 7, 7, 14, 14, 14, 50, 150), of(8, 9), of(20, 20, 20, 4, 8)), payload(0, true)),
        Triple("Two ways", Deck(of(20, 20, 20, 21, 21, 21, 22, 22, 6, 6, 50, 151), of(8), of(24, 24)), payload(1, false)),
        Triple("Full", Deck((20..29).flatMap { of(it, it) }, of(40), of(1, 1, 7)), null),
        Triple("", Deck(of(3, 3, 4), emptyList(), emptyList()), null),
        Triple("On its own", Deck(of(20, 20, 21, 21, 22, 5, 24), of(8), of(1, 1, 9)), payload(2, false)),
        Triple("Strange", Deck(of(5, 5, 13, 11, 8, 14) + CardId(912_345_678), of(1, 9), of(12, 12, 9)), null),
    )

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        File(Platform.dataDir, "shootout").deleteRecursively()
        PrepScripts.forgetVersions()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            var now = DeckToolScenes.BEGAN
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, clock = { now }, library = Dispatchers.Unconfined) { library, prefs ->
                decks.forEachIndexed { at, (name, deck, extended) -> now++; library.save("deck-$at", name, deck, extended) }
                prefs.saveWebs(WebLibrary(listOf(SidingScripts.web)))
            }
            BuilderScripts.waited { h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            lateinit var out: String
            runDesktopComposeUiTest(width = 1920, height = HIGH, effectContext = StandardTestDispatcher(), testTimeout = 10.minutes) { out = ShootoutScript(n, h, this) { now += it }.played() }
            return out
        } finally {
            scope.cancel()
        }
    }

    fun file(which: List<Int>): String = buildString {
        fun <T> rows(all: List<T>, row: (T) -> Any?) = append(all.joinToString(",\n") { BuilderScripts.json(row(it)).toString() })
        append("{\"format\":1,\n\"began\":${DeckToolScenes.BEGAN},\n\"cards\":[\n").append(BuilderScripts.pool.joinToString(",\n") { card(it).toString() })
        append("\n],\n\"decks\":[\n")
        rows(decks) { (name, deck, extended) -> listOf(name, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, extended) }
        append("\n],\n\"web\":[\n")
        rows(SidingScripts.web.entries) { listOf(it.deckId, it.mine, it.share) }
        append("\n],\n\"sidings\":[\n")
        rows(sidings) { SidingCodec.node(it) }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}
