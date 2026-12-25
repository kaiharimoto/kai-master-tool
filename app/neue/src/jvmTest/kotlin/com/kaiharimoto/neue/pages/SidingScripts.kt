package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.hand.HandGoals
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.builder.BuilderScripts
import com.kaiharimoto.neue.builder.Draw
import com.kaiharimoto.neue.builder.Step
import com.kaiharimoto.neue.run
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.card
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What a person does on the Siding page, a step after another, on the page itself: composed as the app composes it, its own
 * controls pressed, and everything it says read after each step, with every deck's plans as they are kept.
 */
@OptIn(ExperimentalTestApi::class)
internal class SidingScript(private val n: Int, h: NeueHolders, test: ComposeUiTest) : PageScript(h, test, n) {
    private val d = Draw("SidingScript".hashCode() * 1_000_003L + n)
    private var shown by mutableStateOf(true)
    /** The matchups down the left, the coverage first; on a phone their tags, the coverage last. */
    private fun rows() = presses.filter { if (phone) own(it).let { w -> w.firstOrNull() == "Coverage" || w.lastOrNull()?.matches(MARKS) == true } else it.boundsInRoot.left == 12f && it.boundsInRoot.right == 212f }

    private fun head(turn: Turn) = page.indexOfFirst { it.pressed() && own(it).let { w -> w.size == 2 && w[0] == turn.title } }

    /** What turns the page to [turn]: its plan's head, or on a phone, which has one plan at a time, a choice over it. */
    private fun turn(turn: Turn) = if (phone) named(turn.title)!! else page[head(turn)]

    private fun making() = named("New opponent") ?: named("+ Opponent")

    private fun board() = page.indexOfFirst { words(listOf(it)) == listOf("Main Deck") }

    private fun isCopy(node: SemanticsNode) = own(node).firstOrNull()?.let { it.startsWith("[") || it.startsWith("#") } == true

    /** What is pressed to take a copy of [turn]'s plan back: what goes out, and then what comes in. */
    private fun moved(turn: Turn): List<SemanticsNode> {
        val from = head(turn)
        val to = if (turn == Turn.FIRST && !phone) head(Turn.SECOND) else board()
        return if (from < 0) emptyList() else page.subList(from + 1, to).filter { it.pressed() && !it.field() }
    }

    /** The copies on the board: the main deck's, the extra's while it is shown, the side's. */
    private fun copies() = board().let { at -> if (at < 0) emptyList() else page.drop(at).filter { it.pressed() && isCopy(it) } }

    /** What is written in: the matchup's note, and each turn's why. */
    private fun fields() = page.filter { it.field() }

    private fun me(): String? = h.webs.sidingDeckId ?: h.builder.deckId

    private fun kept(id: String) = runBlocking { h.deps.deckRepository.byId(id) }

    private fun siding(): DeckSiding = me()?.let(::kept)?.let { h.webs.sidingOf(it, h.builder) } ?: DeckSiding.EMPTY

    private fun away(does: () -> Unit) {
        test.runOnIdle { shown = false }
        test.waitForIdle()
        test.runOnIdle(does)
        test.waitForIdle()
        test.runOnIdle { h.neue.page = Page.SIDING; shown = true }
    }

    private fun next(): Step {
        // What was taken away is put back often, with something else done between, on this deck or another.
        if (notes.isNotEmpty() && d.rarely(6)) return listOf("undo", if (d.rarely(3)) d.below(notes.size) else notes.lastIndex)
        if (named("Remove") != null && d.rarely(6)) return listOf("remove")
        val copies = copies().size
        val rows = rows().size
        val outside = { ->
            when (d.below(13)) {
                0, 1 -> listOf("asked", d.below(6), if (d.rarely(3)) null else d.below(6))
                2 -> listOf("opens", d.below(6))
                3 -> listOf("away")
                4 -> listOf("escape")
                // Not over a deck open with edits: a sync offers it again (`NeueSyncLocal.put`).
                5, 6 -> d.below(6).let { of -> if (h.builder.dirty && h.builder.deckId == "deck-$of") listOf("away") else listOf("came", of, d.below(SidingScripts.sidings.size)) }
                7, 8 -> listOf("ai", if (d.rarely(2)) d.below(6) else null, d.below(SidingScripts.sidings.size))
                9, 10 -> listOf("side out", d.below(6), d.below(6), d.below(2), d.below(2))
                11 -> h.builder.run { deck.main.indices.filter { index.byId(deck.main[it]) != null } }.let { if (it.isEmpty()) listOf("away") else listOf("loses", d.of(it)) }
                else -> listOf("saves")
            }
        }
        if (copies == 0) {
            // The coverage, or a page with nobody to side against, or none to side.
            if (named("Save the deck") != null) return if (d.below(3) == 0) outside() else listOf("save")
            return when {
                d.below(3) == 0 -> outside()
                rows > 0 && d.below(5) > 0 -> listOf("to", d.below(rows))
                making() != null -> opponent()
                else -> outside()
            }
        }
        return when (d.below(48)) {
            in 0..15 -> listOf("copy", d.below(copies))
            in 16..18 -> listOf("right", d.below(copies))
            in 19..21 -> Turn.entries[d.below(2)].let { t -> moved(t).size.let { if (it == 0) listOf("turn", d.below(2)) else listOf("back", t.ordinal, d.below(it)) } }
            in 22..24 -> listOf("turn", d.below(2))
            in 25..29 -> listOf("to", d.below(rows))
            in 30..32 -> listOf("write", d.below(if (phone) 2 else 3), d.of(listOf("", "Slow.", "Hold it for\ntheir second turn", "Why not")))
            33 -> listOf("press", d.of(listOf("Art", "List")))
            34 -> listOf("press", d.of(listOf("Groups", "As is", "Fitted", "Separate").filter { named(it) != null }.ifEmpty { listOf("List") }))
            35 -> presses.map(::own).firstOrNull { it.firstOrNull()?.startsWith("Extra Deck ") == true }?.let { listOf("press", it[0]) } ?: listOf("press", "How they side")
            36 -> if (d.rarely(3)) listOf("press", "How they side") else opponent()
            37 -> opponent()
            38, 39 -> if (named("Remove") != null) listOf("remove") else listOf("copy", d.below(copies))
            40 -> if (named("Name and cards") != null) edited() else opponent()
            41 -> when {
                named("Unlink") != null -> listOf("press", "Unlink")
                named("Link a decklist") != null || named("Change decklist") != null -> listOf("link", d.below(5))
                else -> listOf("turn", d.below(2))
            }
            42 -> if (presses.any { own(it).singleOrNull()?.startsWith("Side as ") == true }) listOf("side as") else if (h.webs.webOf(me()) != null) listOf("as", d.below(4)) else outside()
            43 -> if (notes.isEmpty()) listOf("turn", d.below(2)) else listOf("undo", if (d.rarely(3)) d.below(notes.size) else notes.lastIndex)
            44 -> if (h.webs.webOf(me()) != null) listOf("web") else listOf("copy", d.below(copies))
            else -> outside()
        }
    }

    private fun opponent(): Step = listOf("opponent", d.of(listOf("Lantern", " Lanterns of old ", "Reeds", "Tide pool", "", "Two ways", "Full")), List(d.below(3)) { d.below(14) }, d.below(5) > 0)

    private fun edited(): Step = listOf("edited", d.of(listOf(null, "Lantern", "", " Full ")), List(d.below(3)) { d.below(14) }, d.below(5) > 0)

    /** The dialog of an opponent: its name written, cards picked and put back, then kept or not. What it says before it closes. */
    private fun dialog(title: String, name: String?, picks: List<*>, keep: Boolean): List<String> {
        look()
        fun from() = page.indexOfFirst { words(listOf(it)) == listOf(title) && !it.pressed() }.also { check(it >= 0) { "no $title in ${words(page)}" } }
        val done = if (title == "New opponent") "Add the opponent" else "Save"
        fun inside() = page.drop(from()).let { all -> all.take(all.indexOfFirst { words(listOf(it)) == listOf(done) } + 1) }
        fun settled() {
            val guess = inside().first { it.field() }.has(SemanticsProperties.EditableText)!!.text.trim()
            if (guess.isNotEmpty()) test.waitUntil(timeoutMillis = 10_000) {
                look()
                words(inside()).let { w -> "Suggested for “$guess”" in w || "No archetype in that name: search the pool below." in w }
            }
            look()
        }
        settled()
        if (name != null) write(inside().first { it.field() }, name)
        look()
        settled()
        picks.forEach { k ->
            val cards = inside().filter { it.pressed() && own(it).singleOrNull()?.startsWith("[") == true }
            // One more than three is not to be had: the press says so and does nothing.
            cards.getOrNull(k as Int)?.let(::press)
            look()
        }
        val said = words(inside())
        val last = inside().last { it.pressed() && own(it) == listOf(done) }
        if (keep && SemanticsProperties.Disabled !in last.config) press(last) else press(inside().last { it.pressed() && own(it) == listOf("Cancel") })
        return said
    }

    private fun play(step: Step): Any? {
        fun int(at: Int) = step[at] as Int
        when (step[0]) {
            "copy" -> press(copies()[int(1)])
            "right" -> rightPress(copies()[int(1)])
            "back" -> press(moved(Turn.entries[int(1)])[int(2)])
            "turn" -> press(turn(Turn.entries[int(1)]))
            "to" -> press(rows()[int(1)])
            "write" -> write(fields()[int(1)], step[2] as String)
            "press" -> press(step[1] as String)
            "remove" -> press("Remove")
            "undo" -> test.runOnIdle { notes[int(1)].onAction() }
            "opponent" -> { press(making()!!); return dialog("New opponent", step[1] as String, step[2] as List<*>, step[3] as Boolean) }
            "edited" -> { press("Name and cards"); return dialog("Edit opponent", step[1] as String?, step[2] as List<*>, step[3] as Boolean) }
            "link" -> { press(named("Link a decklist") ?: named("Change decklist")!!); return menu(int(1)) }
            "as" -> { press(if (phone) page.drop(page.indexOfFirst { words(listOf(it)) == listOf("Siding as") }).first { it.pressed() } else presses.first { it.boundsInRoot.top < 40 && it.boundsInRoot.left > 100 }); return menu(int(1)) }
            "side as" -> press(presses.first { own(it).singleOrNull()?.startsWith("Side as ") == true })
            "web" -> { press(presses.first()); test.waitForIdle(); check(h.neue.page == Page.FORMAT); away {} }
            "save" -> press("Save the deck")
            "away" -> away {}
            "asked" -> away { h.webs.side("deck-${step[1]}", step[2]?.let { "deck-$it" }) }
            "side out" -> away {
                val deck = SidingScripts.decks[int(1)].second
                h.webs.sidingOut = Turn.entries[int(3)] to (if (deck.main.isEmpty()) CardId(900_000_001) else deck.main[int(4) * (deck.main.size - 1)])
                h.webs.side("deck-${step[1]}", "deck-${step[2]}")
            }
            "opens" -> away { if (h.builder.deckId != "deck-${step[1]}") h.openDeck("deck-${step[1]}") }
            // As Escape does with nothing else open: nothing, where no deck was asked for.
            "escape" -> test.runOnIdle { if (h.webs.sidingDeckId != null) { h.webs.sidingDeckId = null; h.webs.sidingAgainst = null } }
            "loses" -> away { h.builder.run { removeAt(index.byId(deck.main[int(1)])!!, DeckSection.MAIN, int(1)) } }
            "saves" -> away { h.run(DeskAction.SAVE) }
            // The plans Ai writes, of the deck in view or another, while the page is open.
            "ai" -> test.runOnIdle { h.webs.saveSiding(step[1]?.let { "deck-$it" } ?: me() ?: "deck-0", SidingScripts.sidings[int(2)], h.builder) }
            // A deck as another device left it.
            "came" -> test.runOnIdle {
                val (name, deck, extended) = SidingScripts.decks[int(1)]
                val stood = h.builder.stands()
                val stored = runBlocking { h.deps.deckRepository.save("deck-${step[1]}", name, deck, SidingCodec.write(extended, SidingScripts.sidings[int(2)])) }
                h.webs.came(stored)
                h.builder.arrived(stored, stood)
                h.decksReload++
            }
            else -> error("no such step: $step")
        }
        return null
    }

    private fun left(): Map<String, Any?> {
        look()
        val all = runBlocking { h.deps.deckRepository.all() }.sortedBy { if (it.entry.id.startsWith("deck-")) it.entry.id else "e" }
        return mapOf("words" to words(page)) + all.associate { "kept ${met(it.entry.id)}" to (it.extended?.get(SidingCodec.KEY)?.let(::renamed) ?: JsonPrimitive("")) } +
            mapOf("builder" to listOf(h.builder.deckId?.let(::met), h.builder.dirty, h.builder.extendedNow()?.get(SidingCodec.KEY)?.let(::renamed)))
    }

    fun played(): String {
        val on = if (d.rarely(6)) null else d.below(6)
        val (theirs, view) = (d.below(3) > 0) to d.of(listOf(NeuePreferences.SIDING_ART, NeuePreferences.SIDING_LIST))
        h.neue.update(persist = false) { NeuePreferences(autoSave = false, sidingTheirs = theirs, sidingView = view) }
        if (on != null) runBlocking { h.builder.load("deck-$on", KeepFirst.NEVER) }
        h.builder.consumeToast()
        h.neue.note = null
        h.neue.page = Page.SIDING
        test.setContent {
            LaunchedEffect(h.webs.sidingAsked) { if (h.webs.sidingAsked > 0) h.neue.go(Page.SIDING) }
            LaunchedEffect(h.builder.deckId) { if (h.webs.sidingDeckId != null && h.webs.sidingDeckId != h.builder.deckId) h.webs.sidingDeckId = null }
            // As the window has them (`NeueApp`).
            Held(null) {
                Box(Modifier.requiredSize(wide.dp, SidingScripts.tall(n).dp)) {
                    if (shown) SidingPage(h.webs, h.builder, h.neue, h.decksReload, onSave = { h.run(DeskAction.SAVE) }, holders = h)
                }
            }
        }
        var was = left()
        val lines = mutableListOf(BuilderScripts.json(was).toString())
        repeat(STEPS) {
            val step = next()
            val answer = try { play(step) } catch (why: Throwable) { throw IllegalStateException("script $n, step ${lines.size}, $step", why) }
            test.waitForIdle()
            val said = said()
            val now = left()
            lines += BuilderScripts.json(listOf(step, answer, said, changed(was, now))).toString()
            was = now
        }
        return "{\"script\":$n${if (phone) ",\"phone\":true" else ""},\"on\":$on,\"theirs\":$theirs,\"view\":\"$view\",\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }

    private companion object {
        const val STEPS = 30

        /** A matchup's two marks. */
        val MARKS = Regex("[–·•] [–·•]")
    }
}

/** The decks sided, the web they stand in, and a file of scripts. */
internal object SidingScripts {
    /** How tall the page is: a phone's is one column, all of it in sight. */
    fun tall(n: Int) = if (n >= PHONES) 6000 else 1400

    private fun of(vararg n: Int) = n.map { DeckToolScenes.id(it) }

    private fun plan(out: List<CardId> = emptyList(), into: List<CardId> = emptyList(), note: String = "", outs: Map<CardId, List<Int>> = emptyMap()) = SidePlan(out, into, note, outs)

    private val stranger = Matchup("m-c", "Stranger", covers = of(8, 1), first = plan(of(2), of(4)))
    private val slow = Matchup(
        "m-a", "What it was called", "deck-1", "Slow.",
        first = plan(of(1, 1, 103), of(7, 7), "They cannot stop it.", mapOf(DeckToolScenes.id(1) to listOf(2, 0))),
        // One more than the deck holds, and a card its Side Deck has not got.
        second = plan(of(6, 6, 6), of(4, 21)),
    )

    /** Plans a deck has, and those that come to it. */
    val sidings = listOf(
        DeckSiding(listOf(slow, Matchup("m-b", " full ", first = plan(of(14), note = "By its name alone.")), stranger, Matchup("m-d", "Short", "deck-4"))),
        DeckSiding.EMPTY,
        DeckSiding(listOf(Matchup("m-e", "Lanterns", "deck-0", first = plan(of(2, 20), of(1), "They fear it."), second = plan(note = "Nothing to do.")))),
        DeckSiding(listOf(stranger, slow.copy(note = "", second = plan(of(3), of(8))))),
        DeckSiding(listOf(Matchup("m-x", "Pond", "deck-1", first = plan(of(20), of(1))), Matchup("m-y", "Reeds", "deck-gone", "Gone from the library.", covers = of(8)))),
    )

    private val groups = DeckGroups(
        listOf(DeckGroup("g-start", "Starters", 2, 0), DeckGroup("g-wall", "Walls", 0, 1), DeckGroup("g-none", "Nobody", 1, 2)),
        (of(1, 2).associateWith { "g-start" }) + of(6, 7, 4).associateWith { "g-wall" },
    )
    private val goals = HandGoals(listOf(HandGoal("q-opens", "Opens", asks = mapOf("g-start" to Ask.AT_LEAST_1)), HandGoal("q-odd", "", condition = "Walls>=1 | Starters>=2")))

    private fun payload(siding: Int, grouped: Boolean) = SidingCodec.write(if (grouped) DeckGroupsCodec.write(null, StoredGroups(groups, Lens.DECK, goals)) else null, sidings[siding])

    /** The first four are of a web; the others stand on their own. */
    val decks: List<Triple<String, Deck, JsonObject?>> = listOf(
        Triple("Lanterns", Deck(of(1, 1, 1, 2, 2, 3, 103, 4, 6, 6, 7, 14, 14, 50, 150), of(8, 9, 10, 51), of(7, 7, 4, 8, 20)), payload(0, true)),
        Triple("Two ways", Deck(of(1, 2, 2, 6, 6, 50, 151, 20, 20, 21), of(8, 161), of(1)), payload(2, true)),
        Triple("Full", Deck((20..33).flatMap { of(it, it, it) }, of(40, 40, 41), of(1, 1, 2, 2, 3, 4, 6, 6, 7, 7, 7, 14, 14, 14, 50)), null),
        Triple("", Deck(of(3, 3, 4), emptyList(), emptyList()), null),
        Triple("One short", Deck(of(20, 20, 21, 5), of(8), of(1, 9)), payload(4, false)),
        Triple("Strange", Deck(of(5, 5, 13, 11, 8) + CardId(912_345_678), of(1, 9), of(12, 12, 9)), null),
    )
    val web = DeckWeb("web-1", "The regional", entries = listOf(WebEntry("deck-2", share = 30), WebEntry("deck-0", mine = true, share = 5), WebEntry("deck-1", mine = true), WebEntry("deck-3", share = 12)))

    @OptIn(ExperimentalTestApi::class)
    private fun script(n: Int): String {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val h = TestHolders.make(scope, cards = BuilderScripts.pool, clock = { DeckToolScenes.BEGAN }, library = Dispatchers.Unconfined) { library, prefs ->
                decks.forEachIndexed { at, (name, deck, extended) -> library.save("deck-$at", name, deck, extended) }
                prefs.saveWebs(WebLibrary(listOf(web)))
            }
            BuilderScripts.waited { h.webs.loaded && h.builder.toast != null && !h.builder.isSyncing }
            lateinit var out: String
            runDesktopComposeUiTest(width = if (n >= PHONES) 412 else 1920, height = tall(n)) { out = SidingScript(n, h, this).played() }
            return out
        } finally {
            scope.cancel()
        }
    }

    fun file(which: List<Int>): String = buildString {
        fun <T> rows(all: List<T>, row: (T) -> Any?) = append(all.joinToString(",\n") { BuilderScripts.json(row(it)).toString() })
        append("{\"format\":1,\n\"cards\":[\n").append(BuilderScripts.pool.joinToString(",\n") { card(it).toString() })
        append("\n],\n\"decks\":[\n")
        rows(decks) { (name, deck, extended) -> listOf(name, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, extended) }
        append("\n],\n\"web\":[\n")
        rows(web.entries) { listOf(it.deckId, it.mine, it.share) }
        append("\n],\n\"sidings\":[\n")
        rows(sidings) { SidingCodec.node(it) }
        append("\n],\n\"scripts\":[\n").append(which.joinToString(",\n", transform = ::script)).append("\n]}\n")
    }
}
