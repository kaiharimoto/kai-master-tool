package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.PlayChoice
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.GoalCount
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.layout.PieceLayout
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.siding.BoardFit
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.OpponentGuess
import com.kaiharimoto.mastertool.core.siding.SideChooser
import com.kaiharimoto.mastertool.core.siding.SideCoverage
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SideWorth
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.SidingLayout
import com.kaiharimoto.mastertool.core.siding.SidingMath
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.text.Dates
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebFile as OpenedWeb
import com.kaiharimoto.mastertool.core.web.WebFileDeck
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.core.world.Goals
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.2b, what the Format and Siding pages are worked out from.
 *
 * deck-web: a web's decks ordered, starred and shared out, every web kept together, and what is played.
 * siding-edits: a plan's copies put in and taken back, a deck's matchups found and put, and a deck after siding judged.
 * side-coverage: what a Side Deck covers across the field.
 * side-chooser: a Side Deck and plans chosen from the evidence.
 * siding-board: the Main Deck laid out on the board, the size its cards are, and groups spread over printings.
 * opponent-guess: cards to know an opponent by, from its name.
 * goal-count: a deck's questions about its opening hand, read and counted, and what one copy more or fewer does to them.
 * days-typed: what a person types for the day a deck is checked on.
 *
 * Cards are made up. A float or a double is its raw bits in hexadecimal.
 */
internal object ParitySiding {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("deck-web", "com.kaiharimoto.mastertool.core: web.DeckWeb, web.WebEntry, web.WebLibrary, web.WebFile.tooMany, model.Deck.tooMany, deck.PlayChoice", webs()),
        ParityLane("siding-edits", "com.kaiharimoto.mastertool.core: siding.SidePlan, Matchup, DeckSiding, Turn, SidingMath.legalAfter, duel.lounge.LoungeMatch.check", edits()),
        ParityLane("side-coverage", "com.kaiharimoto.mastertool.core.siding.SideCoverage", coverage()),
        ParityLane("side-chooser", "com.kaiharimoto.mastertool.core.siding: SideChooser, SideWorth.fromGames", chooser()),
        ParityLane("siding-board", "com.kaiharimoto.mastertool.core: siding.BoardFit, siding.SidingLayout, deck.DeckGroups (groupOf, projectedOnto)", board()),
        ParityLane("opponent-guess", "com.kaiharimoto.mastertool.core.siding.OpponentGuess", guesses()),
        ParityLane("goal-count", "com.kaiharimoto.mastertool.core: hand.GoalCount, world.Goals.parse", goals()),
        ParityLane("days-typed", "com.kaiharimoto.mastertool.core.text.Dates.parseDay", days()),
    )

    private val json = Json { encodeDefaults = true }

    /** A small run of numbers, the same every time. */
    private class Dice(seed: Long) {
        private var s = seed
        fun next(until: Int): Int {
            s = (s * 1103515245 + 12345) and 0x7fffffff
            return ((s shr 8) % until).toInt()
        }
        fun <T> of(all: List<T>): T = all[next(all.size)]
    }

    /** The lanes read from a person's words, for [ParityStir]. */
    fun stirred(): List<ParityLane> = lanes().filter { it.name in listOf("days-typed", "goal-count") }

    private fun ask(op: String, more: JsonObjectBuilder.() -> Unit = {}): JsonObject = buildJsonObject { put("op", op); more() }

    private fun strings(all: Iterable<String?>): JsonArray = buildJsonArray { all.forEach { add(it) } }

    private fun ints(all: Iterable<Int>): JsonArray = buildJsonArray { all.forEach { add(it) } }

    private fun raw(all: Iterable<CardId>): JsonArray = ints(all.map { it.value })

    private fun ids(vararg all: Int): List<CardId> = all.map(::CardId)

    private fun of(n: Int, copies: Int): List<CardId> = List(copies) { CardId(n) }

    private fun bits(x: Float): String = java.lang.Integer.toHexString(x.toRawBits()).padStart(8, '0')

    private fun bits(x: Double): String = java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

    private fun json(d: Deck): JsonObject = buildJsonObject { put("main", raw(d.main)); put("extra", raw(d.extra)); put("side", raw(d.side)) }

    // -- webs ------------------------------------------------------------------------------------------------------

    private fun text(w: DeckWeb): String = json.encodeToString(DeckWeb.serializer(), w)

    private fun text(l: WebLibrary): String = json.encodeToString(WebLibrary.serializer(), l)

    /** What is opened as a deck or a web at most: [decks] of [cards] each, with one of the Side Deck. */
    private fun limit(decks: Int, cards: Int): ParityCase {
        val deck = Deck(main = List(cards) { CardId(1) }, side = listOf(CardId(2)))
        val web = OpenedWeb("One", decks = List(decks) { WebFileDeck("d$it", "One", YdkDocument(deck)) })
        return ParityCase("$decks decks of $cards", ask("limit") { put("decks", decks); put("cards", cards) }, buildJsonObject {
            put("deck", deck.tooMany()); put("web", web.tooMany()); put("most", strings(listOf("${Deck.MOST}", "${OpenedWeb.MOST}")))
        })
    }

    private fun webs(): List<ParityCase> = buildList {
        for ((decks, cards) in listOf(0 to 0, 1 to 60, 2 to 999, 2 to 1_000, 500 to 1, 501 to 1, 501 to 1_000)) add(limit(decks, cards))
        val field = DeckWeb("w1", "Spring", "a note", listOf(WebEntry("a", true, 30, "tops"), WebEntry("b"), WebEntry("c", share = 25), WebEntry("d", true), WebEntry("e", share = 7, shareSource = "hand")), 5)
        val all = listOf(
            "five decks" to field, "none" to DeckWeb("w2", "Empty"), "one" to DeckWeb("w3", "Alone", entries = listOf(WebEntry("a"))), "two" to DeckWeb("w4", "Pair", entries = listOf(WebEntry("a"), WebEntry("b", true))),
            "a deck in it twice" to DeckWeb("w5", "Twice", entries = listOf(WebEntry("a", share = 1), WebEntry("b", share = 2), WebEntry("a", true, 4), WebEntry("c"))),
        )
        for ((name, w) in all) {
            val asked = listOf("a", "b", "c", "d", "e", "gone", "")
            add(ParityCase("a web of $name", ask("web") { put("web", text(w)); put("asked", strings(asked)) }, buildJsonObject {
                put("decks", strings(w.deckIds)); put("mine", strings(w.mine.map { it.deckId })); put("total", w.totalShare)
                put("found", strings(asked.map { d -> "${w.has(d)} ${w.position(d)} ${w.entry(d)?.share}" }))
                put("next", strings(asked.flatMap { d -> listOf(1, -1, 0, 2, 5, -7, Int.MAX_VALUE).map { w.neighbour(d, it) } }))
                put("with", strings(asked.map { text(w.with(WebEntry(it, true, 9, "estimate"))) })); put("without", strings(asked.map { text(w.without(it)) }))
                put("starred", strings(asked.flatMap { d -> listOf(true, false).map { text(w.starred(d, it)) } }))
                put("shared", strings(asked.take(3).flatMap { d -> listOf(null to null, null to "tops", 0 to null, 50 to "hand", 100 to "tops", 101 to "x", -1 to "tops").map { (n, s) -> text(w.shared(d, n, s)) } }))
                put("moved", strings(asked.flatMap { d -> listOf(0, 1, 3, 4, 9, -2).map { text(w.moved(d, it)) } }))
            }))
        }
        val libraries = listOf(WebLibrary(), WebLibrary(all.map { it.second }), WebLibrary(listOf(field, all[1].second, field.copy(name = "The same id"))))
        val put = listOf(DeckWeb("w9", "New", entries = listOf(WebEntry("a"), WebEntry("e"), WebEntry("new"))), field.copy(name = "Again", entries = listOf(WebEntry("b"))), DeckWeb("w2", "Filled", entries = listOf(WebEntry("c"))), DeckWeb("w8", "Nothing"))
        for ((i, l) in libraries.withIndex()) add(ParityCase("a library of webs, ${i + 1}", ask("library") { put("library", text(l)); put("put", strings(put.map(::text))) }, buildJsonObject {
            put("byId", strings(listOf("w1", "w4", "gone", "", null).map { l.byId(it)?.name })); put("webOf", strings(listOf("a", "e", "gone", null).map { l.webOf(it)?.name })); put("holds", buildJsonArray { listOf("a", "d", "gone").forEach { add(it in l.deckIds) } })
            put("put", strings(put.map { text(l.put(it)) })); put("removed", strings(listOf("w1", "w3", "gone").map { text(l.remove(it)) }))
        }))
        val words = listOf("TCG", "ocg", " Genesys ", "GENESYS\n", "", "g", "tcg ocg", "Gene\u015fys")
        add(ParityCase("what is played", ask("play") { put("words", strings(words)) }, buildJsonObject {
            put("choices", strings(PlayChoice.entries.map { "${it.label} ${it.format} ${it.genesys} ${it.next().label}" })); put("parsed", strings(words.map { PlayChoice.parse(it)?.label }))
            put("of", strings(Format.entries.flatMap { f -> listOf(false, true).map { g -> "${PlayChoice.of(f, g).label} ${PlayChoice.settledFormat(f, g)}" } }))
            put("sources", strings(listOf(WebEntry.SOURCE_TOPS, WebEntry.SOURCE_ESTIMATE, WebEntry.SOURCE_HAND)))
        }))
    }

    // -- plans and matchups ----------------------------------------------------------------------------------------

    private fun payload(s: DeckSiding): String = json.encodeToString(JsonObject.serializer(), buildJsonObject { put(SidingCodec.KEY, SidingCodec.node(s)) })

    private fun payload(p: SidePlan): String = payload(DeckSiding(listOf(Matchup("m", "n", first = p))))

    private fun edits(): List<ParityCase> = buildList {
        val starts = listOf(
            "an empty plan" to SidePlan(), "two of a card" to SidePlan(ids(1, 2, 1), ids(9, 9, 4), "why"), "copies picked" to SidePlan(ids(1, 1, 1, 2), ids(9, 9), "", mapOf(CardId(1) to listOf(2, 0), CardId(2) to listOf(1)), mapOf(CardId(9) to listOf(1))),
            "more picked than moved" to SidePlan(ids(1), ids(9), "", mapOf(CardId(1) to listOf(2, 0, 1), CardId(7) to listOf(0)), mapOf(CardId(4) to listOf(0))),
        )
        val at = listOf(null, 0, 1, 2, -1)
        for ((name, p) in starts) add(ParityCase("a card moved, $name", ask("moves") { put("plan", payload(p)); put("cards", ints(listOf(1, 2, 9, 4, 7))); put("at", buildJsonArray { at.forEach { add(it) } }) }, buildJsonObject {
            val asked = listOf(1, 2, 9, 4, 7).map(::CardId).flatMap { c -> at.map { c to it } }
            put("plusOut", strings(asked.map { (c, n) -> payload(p.plusOut(c, n)) })); put("plusIn", strings(asked.map { (c, n) -> payload(p.plusIn(c, n)) }))
            put("minusOut", strings(asked.map { (c, n) -> payload(p.minusOut(c, n)) })); put("minusIn", strings(asked.map { (c, n) -> payload(p.minusIn(c, n)) }))
            put("counts", ints(asked.flatMap { (c, _) -> listOf(p.outCount(c), p.inCount(c)) }))
        }))
        val plan = SidePlan(ids(5), ids(6), "new")
        val siding = DeckSiding(listOf(Matchup("m1", "Lantern", "d1", first = starts[1].second), Matchup("m2", " marsh Choir ", null, "n", second = starts[1].second), Matchup("m3", "Marsh choir", "d3"), Matchup("m4", "Marsh Choir", null), Matchup("m5", "\u0130ron", null), Matchup("m1", "Twice", "d1"), Matchup("m6", "  ", null)))
        val wanted = listOf("d1" to null, "d3" to "x", "gone" to "Lantern", "gone" to "MARSH CHOIR", null to " marsh choir", null to "\u0130RON", null to "", null to "  ", null to null, "gone" to null, null to "Twice", "d3" to "marsh choir", "d1" to "lantern", "d4" to "Tin whistle")
        // One opponent with a plan by its deck and one by its name (B23): the one made last that says anything.
        val twice = DeckSiding(listOf(
            Matchup("p1", "Marsh choir", "d3", first = plan), Matchup("p2", " Marsh Choir", null, second = plan), Matchup("p3", "marsh choir", null),
            Matchup("p4", "Lantern", null, "n"), Matchup("p5", "Lantern", "d1", first = plan), Matchup("p6", "Tin Whistle", null), Matchup("p7", "Tin Whistle", "d4"), Matchup("p8", "Tin Whistle", null),
        ))
        for ((name, s) in listOf("six matchups" to siding, "two for one opponent" to twice, "none" to DeckSiding())) add(ParityCase("a deck's siding, $name", ask("siding") { put("siding", payload(s)); put("wanted", buildJsonArray { wanted.forEach { add(strings(it.toList())) } }) }, buildJsonObject {
            // Read back, as Rust has it: a second matchup of one id is dropped as it is read.
            val read = SidingCodec.read(json.parseToJsonElement(payload(s)) as JsonObject)
            put("byId", strings(listOf("m1", "m4", "gone", null).map { read.byId(it)?.name })); put("against", strings(wanted.map { (d, n) -> read.against(d, n)?.id }))
            put("put", strings(listOf("m2", "m9").map { payload(read.put(Matchup(it, "Put", "d9"))) })); put("removed", strings(listOf("m2", "gone").map { payload(read.remove(it)) }))
            put("planned", strings(read.matchups.flatMap { m -> Turn.entries.map { t -> "${m.plan(t).out.size} " + payload(DeckSiding(listOf(m.withPlan(t, plan)))) } }))
        }))
        add(ParityCase("the turns", ask("turns"), strings(Turn.entries.flatMap { listOf(it.title, it.title.lowercase(), it.theirs.title) } + SidingCodec.COVERS.toString())))
        val forty = Deck(of(1, 3) + of(2, 3) + (10..43).flatMap { of(it, 1) }, of(80, 2) + of(81, 1), of(9, 3) + of(82, 2) + of(83, 1) + of(99, 1))
        val decks = listOf(
            "forty" to forty, "sixty" to forty.copy(main = forty.main + (100..119).map(::CardId)), "small" to forty.copy(main = forty.main.take(8)), "a full Extra Deck" to forty.copy(extra = (80..94).map(::CardId) + CardId(95)).let { it.copy(extra = it.extra.take(15)) },
            "sixty-one" to forty.copy(main = forty.main + (100..120).map(::CardId)), "sixteen in the Extra Deck" to forty.copy(extra = (80..95).map(::CardId)), "an Extra Deck card in the Main Deck" to forty.copy(main = forty.main + CardId(84)), "a Main Deck card in the Extra Deck" to forty.copy(extra = forty.extra + CardId(3)),
        )
        val plans = listOf(SidePlan(), SidePlan(ids(1), ids(9)), SidePlan(ids(1, 1), ids(9)), SidePlan(ids(1), ids(9, 9)), SidePlan(ids(1), ids(82)), SidePlan(ids(80), ids(82)), SidePlan(ids(80), ids(9)), SidePlan(ids(99), ids(9)), SidePlan(ids(1), ids(99)), SidePlan(ids(80, 1), ids(9, 82)), SidePlan(ids(1), ids(1)), SidePlan(emptyList(), ids(82, 9)))
        for ((name, d) in decks) add(ParityCase("a deck after siding, $name", ask("legal") { put("deck", json(d)); put("plans", strings(plans.map(::payload))) }, buildJsonObject {
            put("known", strings(plans.map { SidingMath.legalAfter(d, it, extraOf) })); put("unknown", strings(plans.map { SidingMath.legalAfter(d, it) { null } }))
        }))
        val swaps = listOf(forty, forty.copy(main = forty.main.drop(1), side = forty.side + CardId(1)), forty.copy(main = forty.main.drop(1)), forty.copy(main = forty.main.drop(1) + CardId(9), side = of(9, 2) + of(82, 2) + of(83, 1) + of(99, 1) + CardId(1)), forty.copy(main = forty.main.reversed()), forty.copy(main = forty.main.drop(1) + CardId(7)))
        add(ParityCase("a siding handed in", ask("check") { put("kept", json(forty)); put("proposed", buildJsonArray { swaps.forEach { add(json(it)) } }) }, strings(swaps.map { com.kaiharimoto.mastertool.core.duel.lounge.LoungeMatch.check(forty, it, extraOf) })))
    }

    /** 80 to 98 are Extra Deck cards, 99 a card nobody knows. */
    private val extraOf: (CardId) -> Boolean? = { if (it.value == 99) null else it.value in 80..98 }

    private fun cardName(id: Int) = "Card $id"

    // -- coverage --------------------------------------------------------------------------------------------------

    /** Kotlin's own order of two cards moved against one share follows an enum's identity hash: here by turn, then card. */
    private fun settled(c: SideCoverage): SideCoverage {
        val by = compareByDescending<SideCoverage.Moved> { it.share }.thenBy { it.turn }.thenBy { it.card.value }
        return SideCoverage(c.cards, c.deadCopies, c.outAgainstMost.sortedWith(by), c.inAgainstMost.sortedWith(by), c.unplannedFirst, c.unplannedSecond, c.unplanned, c.illegal, c.equalWeights, c.sideSize)
    }

    private fun coverage(): List<ParityCase> = buildList {
        val main = of(1, 3) + of(2, 3) + (10..43).flatMap { of(it, 1) }
        val deck = Deck(main, of(80, 2) + of(81, 1), of(9, 3) + of(4, 2) + of(82, 1) + of(5, 3) + of(6, 1))
        fun m(first: SidePlan = SidePlan(), second: SidePlan = SidePlan()) = Matchup("m", "n", first = first, second = second)
        val a = SidePlan(ids(1, 1), ids(9, 9)); val b = SidePlan(ids(2, 80), ids(4, 82)); val c = SidePlan(ids(1, 2, 10), ids(9, 5, 77)); val short = SidePlan(ids(1, 1), ids(9)); val wrong = SidePlan(ids(1), ids(82)); val only = SidePlan(note = "why")
        fun o(name: String, share: Int, matchup: Matchup?) = SideCoverage.Opponent(name, share, matchup)
        val fields = listOf(
            "nobody" to emptyList(), "one with no plan" to listOf(o("A", 40, null)), "one with a plan" to listOf(o("A", 40, m(a, b))), "a reason alone is no plan" to listOf(o("A", 40, m(only, a))),
            "shares" to listOf(o("A", 40, m(a, b)), o("B", 25, m(c, a)), o("C", 10, null), o("D", 5, m(short, wrong))), "no shares" to listOf(o("A", 0, m(a, b)), o("B", 0, m(c, a)), o("C", 0, null)), "one with no share" to listOf(o("A", 0, m(a, b)), o("B", 3, m(c, a))),
            "exactly half" to listOf(o("A", 50, m(a, a)), o("B", 50, m(b, b))), "two of a name" to listOf(o("A", 30, m(a, a)), o("A", 30, m(c, c)), o("B", 1, m(b))), "every copy asked for" to listOf(o("A", 9, m(SidePlan(ids(1, 1, 1, 2, 2, 2, 10, 11, 12, 80), ids(9, 9, 9, 4, 4, 5, 5, 5, 6, 82))))),
            "a card that is not known" to listOf(o("A", 9, m(SidePlan(ids(99), ids(9)), SidePlan(ids(1), ids(99))))), "thirds" to listOf(o("A", 1, m(a, b)), o("B", 1, m(a, c)), o("C", 1, m(b, a))),
        )
        val dice = Dice(41)
        val made = (1..24).map { n ->
            "made up, $n" to List(1 + dice.next(6)) { i ->
                fun plan(): SidePlan { val k = dice.next(5); return SidePlan(List(k) { CardId(dice.of(listOf(1, 1, 2, 10, 11, 80, 81, 9))) }, List(if (dice.next(5) == 0) dice.next(4) else k) { CardId(dice.of(listOf(9, 9, 4, 5, 6, 82, 70, 71, 86, 99, 26, 42))) }) }
                o("${'A' + i}", if (n % 5 == 0) 0 else dice.next(40), if (dice.next(5) == 0) null else m(plan(), plan()))
            }
        }
        for ((name, field) in fields + made) add(coverageCase(name, deck, field))
        add(coverageCase("no Side Deck", deck.copy(side = emptyList()), fields[4].second)); add(coverageCase("one card in the Side Deck", deck.copy(side = ids(5)), fields[4].second)); add(coverageCase("one card in the Side Deck, asked for by nobody", deck.copy(side = ids(59)), fields[4].second)); add(coverageCase("a Side Deck card also played", deck.copy(side = ids(1, 9, 9)), fields[2].second))
        val shares = listOf(0.0, 0.005, 0.015, 0.025, 0.125, 0.495, 0.5, 0.996, 1.0)
        add(ParityCase("shares in words", ask("pct") { put("shares", strings(shares.map(::bits))) }, strings(shares.map(SideCoverage::pct))))
    }

    private fun coverageCase(name: String, deck: Deck, field: List<SideCoverage.Opponent>) = ParityCase("the field, $name", ask("field") {
        put("deck", json(deck)); put("field", buildJsonArray { field.forEach { o -> add(buildJsonObject { put("name", o.name); put("share", o.share); put("siding", o.matchup?.let { payload(DeckSiding(listOf(it))) }) }) } })
    }, settled(SideCoverage.of(deck, field, extraOf)).let { c ->
        fun moved(all: List<SideCoverage.Moved>) = strings(all.map { "${it.card.value} ${it.turn} ${bits(it.share)}" })
        buildJsonObject {
            put("cards", strings(c.cards.map { "${it.card.value} ${it.held} ${it.needed} ${bits(it.first)} ${bits(it.second)} ${it.dead} ${it.short} ${it.against.joinToString("|")}" }))
            put("dead", c.deadCopies); put("deadWords", c.deadWords()); put("out", moved(c.outAgainstMost)); put("in", moved(c.inAgainstMost)); put("unplanned", strings(listOf(bits(c.unplannedFirst), bits(c.unplannedSecond)) + c.unplanned))
            put("illegal", strings(c.illegal.map { "${it.opponent} ${it.turn} ${it.words}" })); put("equal", c.equalWeights); put("size", c.sideSize)
            put("guide", strings(SideCoverage.guideLines(c) { cardName(it.value) })); put("words", SideCoverage.words(c) { cardName(it.value) })
        }
    })

    // -- the chooser -----------------------------------------------------------------------------------------------

    private fun json(w: SideWorth): String = "${w.card} ${w.opponent} ${bits(w.points)} ${bits(w.low)} ${bits(w.high)} ${w.source} ${w.n} ${w.first}"

    private fun chooser(): List<ParityCase> = buildList {
        fun g(n: Int, opponent: String, result: String, opening: List<Int>?) = TestGame("g$n", n.toLong(), "d", opponent, "Name", "first", result = result, opening = opening)
        val dice = Dice(7)
        val logs = listOf(
            "none" to emptyList(), "three with a card" to List(3) { g(it, "o", "W", listOf(1)) } + g(9, "o", "L", listOf(2)), "four with a card" to List(4) { g(it, "o", if (it == 0) "L" else "W", listOf(1, 1, 2)) } + g(9, "o", "L", listOf(3)),
            "every game with it" to List(5) { g(it, "o", "W", listOf(1)) }, "draws and hands unknown" to List(4) { g(it, "o", "W", listOf(1)) } + List(4) { g(10 + it, "o", "D", listOf(2)) } + List(3) { g(20 + it, "o", "L", null) },
            "another opponent" to List(4) { g(it, "p", "W", listOf(1)) } + g(9, "o", "L", listOf(2)), "the same game twice" to List(4) { g(1, "o", "W", listOf(1)) } + List(2) { g(2, "o", "L", listOf(3)) },
            "forty" to List(40) { n -> g(n, dice.of(listOf("o", "o", "p")), dice.of(listOf("W", "L", "W", "D")), List(5) { 1 + dice.next(9) }) },
        )
        for ((name, games) in logs) add(ParityCase("games, $name", ask("games") { put("games", json.encodeToJsonElement(ListSerializer(TestGame.serializer()), games)) }, buildJsonObject {
            put("plain", strings(SideWorth.fromGames(games, "o").map(::json))); put("canonical", strings(SideWorth.fromGames(games, "o") { if (it == 2) 1 else it }.map(::json)))
        }))
        fun w(card: Int, o: String, points: Double, n: Int = 10, source: String = "games", low: Double = points - 5) = SideWorth(card, o, points, low, points + 5, source, n)
        val deck = Deck(of(1, 3) + of(2, 3) + of(3, 1) + (10..43).flatMap { of(it, 1) }, of(80, 2), of(9, 3) + of(4, 2) + of(5, 3))
        val field = listOf(SideChooser.Opponent("a", "Lantern", 30.0), SideChooser.Opponent("b", "Marsh", 20.0), SideChooser.Opponent("c", "Glass", 0.0))
        val worths = listOf(
            "nothing" to emptyList(), "one card each way" to listOf(w(9, "a", 8.0), w(1, "a", -6.0)), "nothing low enough" to listOf(w(9, "a", 8.0), w(1, "a", 6.0)), "nothing high enough" to listOf(w(9, "a", -8.0), w(1, "a", -6.0)),
            "two readings of a card" to listOf(w(9, "a", 8.0, 5), w(9, "a", -3.0, 9), w(1, "a", -6.0, 5), w(1, "a", -2.0, 5, "shootout"), w(1, "a", -9.0, 5, "shootout")), "a tie of points" to listOf(w(9, "a", 8.0, low = 1.0), w(6, "a", 8.0, low = 2.0), w(5, "a", 8.0, low = 1.0), w(1, "a", -1.0), w(2, "a", -1.0)),
            "game one alone" to listOf(w(9, "a", 8.0, source = "shootout-g1"), w(1, "a", -6.0, source = "shootout-g1")), "past the plan's most" to listOf(w(9, "a", 8.0), w(4, "a", 7.0), w(5, "a", 6.0), w(6, "a", 5.0), w(50, "a", 4.0), w(1, "a", -1.0), w(2, "a", -2.0), w(3, "a", -3.0), w(10, "a", -0.4)),
            "three opponents" to listOf(w(9, "a", 8.0), w(1, "a", -6.0), w(9, "b", 2.0), w(6, "b", 9.0), w(2, "b", -4.0), w(3, "b", -4.0), w(5, "c", 30.0), w(1, "c", -4.0)), "an Extra Deck card" to listOf(w(82, "a", 8.0), w(1, "a", -6.0)), "an exact zero" to listOf(w(9, "a", 0.0), w(1, "a", -0.0), w(4, "a", 1.0)),
            "more than fifteen" to field.flatMap { o -> (50..60).map { w(it, o.id, 1.0 + (it * 7 + (o.id[0] - 'a') * 3) % 11) } + listOf(w(1, o.id, -3.0), w(2, o.id, -2.0)) },
        )
        val candidates = listOf(9, 4, 5, 6, 82, 9, 1) + (50..60)
        fun allowed(c: Int) = when (c) { 5 -> 1; 6 -> 2; 4 -> 0; else -> 3 }
        fun suggestion(d: Deck, os: List<SideChooser.Opponent>, ws: List<SideWorth>) = SideChooser.choose(d, os, ws, candidates, ::allowed, { it.value in 80..98 }) { if (it == 109) 9 else it }
        val dice2 = Dice(1234)
        val made = (1..30).map { n -> "made up, $n" to field.flatMap { o -> List(dice2.next(12)) { w(dice2.of(listOf(1, 2, 3, 10, 11, 12, 9, 5, 6, 50, 51, 52, 53, 54, 82)), o.id, (dice2.next(41) - 20) / 2.0, 1 + dice2.next(4), dice2.of(listOf("games", "shootout", "shootout-g1"))) } } }
        val none = deck.copy(side = emptyList())
        val runs = (worths + made).map { (name, ws) -> Triple(name, deck, field) to ws } + listOf(
            Triple("a full Side Deck beside what is chosen", deck.copy(side = of(50, 3) + of(51, 3) + of(52, 3) + of(53, 3) + of(9, 3)), field) to worths[7].second, Triple("a copy chosen and more of it kept", deck.copy(side = of(50, 3) + of(51, 1)), field) to listOf(w(50, "a", 8.0), w(3, "a", -3.0)),
            Triple("no Side Deck", none, field) to worths[8].second, Triple("another printing in the Side Deck", deck.copy(side = ids(109, 9, 5, 5, 1)), field) to worths[1].second, Triple("nobody", deck, emptyList<SideChooser.Opponent>()) to worths[1].second,
            Triple("no shares", deck, field.map { it.copy(share = 0.0) }) to worths[8].second, Triple("nobody and nothing", none, emptyList<SideChooser.Opponent>()) to emptyList(), Triple("a Main Deck of thirty-nine", deck.copy(main = deck.main.drop(2)), field) to worths[8].second,
            Triple("an Extra Deck card in the Main Deck", deck.copy(main = deck.main + CardId(84)), field) to worths[8].second,
        )
        for ((q, ws) in runs) {
            val (name, d, os) = q
            val s = suggestion(d, os, ws)
            add(ParityCase("chosen, $name", ask("choose") {
                put("deck", json(d)); put("field", buildJsonArray { os.forEach { add(strings(listOf(it.id, it.name, bits(it.share)))) } }); put("worth", strings(ws.map(::json))); put("candidates", ints(candidates))
            }, buildJsonObject {
                put("side", strings(s.side.map { "${it.card} ${it.copies} ${it.kept} ${bits(it.value)} ${it.worth.size}" })); put("cards", raw(s.cards)); put("plans", strings(s.plans.map { "${it.opponent} ${it.name} ${it.why} " + payload(DeckSiding(listOf(Matchup("m", "n", first = it.first, second = it.second)))) }))
                put("unrated", strings(s.unrated)); put("problems", strings(s.problems)); put("words", SideChooser.words(s, ::cardName) { "the $it" })
            }))
        }
        add(ParityCase("constants", ask("constants"), strings(listOf(SideChooser.SIZE, SideChooser.PLAN_MAX, SideWorth.MIN_GAMES, SideWorth.GAMES, SideWorth.SHOOTOUT, SideWorth.SHOOTOUT_G1).map { it.toString() })))
    }

    // -- the board -------------------------------------------------------------------------------------------------

    private fun layout(p: PieceLayout): JsonObject = buildJsonObject {
        put("columns", p.columns); put("piece", ints(p.piece.toList())); put("shiftX", ints(p.shiftX.toList())); put("shiftY", ints(p.shiftY.toList())); put("column", ints(p.column.toList())); put("rows", p.rowOf?.let { ints(it.toList()) } ?: JsonNull)
    }

    private fun board(): List<ParityCase> = buildList {
        class Fit(val name: String, val room: Pair<Float, Float>, val columns: Int, val rows: Int, val extra: Int, val side: Int, val max: Float = 200f, val span: Pair<Int, Int> = 0 to 0, val pieceGap: Float = 0f, val tab: Float = 0f)
        val fits = listOf(
            Fit("a desk", 1400f to 800f, 10, 4, 15, 15), Fit("a wide desk", 2400f to 700f, 10, 4, 15, 15), Fit("a tall room", 700f to 1600f, 10, 4, 15, 15), Fit("no Extra Deck", 1400f to 800f, 10, 4, 0, 15), Fit("no Side Deck", 1400f to 800f, 10, 4, 15, 0), Fit("nothing", 1400f to 800f, 0, 0, 0, 0),
            Fit("no room", 0f to 0f, 10, 4, 15, 15), Fit("cards held to their most", 9000f to 9000f, 10, 4, 15, 15, 96f), Fit("gaps between pieces", 1400f to 800f, 12, 5, 15, 15, span = 3 to 2, pieceGap = 11.5f, tab = 18f), Fit("gaps down a wide room", 3000f to 640f, 9, 6, 7, 3, span = 4 to 3, pieceGap = 9.25f, tab = 14f),
            Fit("gaps across a narrow room", 600f to 1600f, 12, 4, 15, 15, span = 3 to 1, pieceGap = 11.5f), Fit("a wide room and no Extra Deck", 3000f to 500f, 10, 4, 0, 15), Fit("a wide room and no Side Deck", 3000f to 500f, 10, 4, 15, 0), Fit("a narrow room and no Side Deck", 600f to 900f, 10, 4, 0, 0),
            Fit("sixty", 1400f to 800f, 10, 6, 15, 15), Fit("a row and one", 1100f to 500f, 10, 1, 11, 3), Fit("one card aside", 1100f to 500f, 10, 2, 0, 1), Fit("fewer than none", 1100f to 500f, -3, -2, -1, -4),
        )
        for (f in fits) {
            val x = BoardFit.fit(f.room.first, f.room.second, f.columns, f.rows, f.extra, f.side, 4f, 20f, 26f, 0.686f, f.max, f.span.first, f.span.second, f.pieceGap, f.tab)
            add(ParityCase("the board, ${f.name}", ask("fit") {
                put("room", strings(listOf(bits(f.room.first), bits(f.room.second), bits(f.max), bits(f.pieceGap), bits(f.tab), bits(4f), bits(20f), bits(26f), bits(0.686f)))); put("counts", ints(listOf(f.columns, f.rows, f.extra, f.side, f.span.first, f.span.second)))
            }, strings(listOf(bits(x.card), "${x.mainRows}", "${x.extraRows}", "${x.sideColumns}", "${x.rows}"))))
        }
        val groups = DeckGroups(listOf(DeckGroup("b", "Bells", 1, 1), DeckGroup("a", "Lamps", 0, 0), DeckGroup("c", "Empty", 2, 2)), linkedMapOf(CardId(1) to "a", CardId(2) to "b", CardId(3) to "a", CardId(4) to "gone", CardId(5) to "b", CardId(6) to "b"), ids(3, 1, 6, 5, 2))
        val main = of(1, 3) + of(4, 2) + of(2, 3) + of(3, 3) + (10..16).flatMap { of(it, 2) } + of(5, 3) + of(6, 2) + of(1, 1) + (20..28).map(::CardId)
        val decks = listOf("a deck" to main, "none" to emptyList(), "one card" to ids(1), "nothing in a group" to (10..19).map(::CardId), "only a group that is gone" to of(4, 3) + of(10, 2), "all in groups" to of(1, 3) + of(3, 3) + of(2, 3) + of(5, 3))
        val panes = listOf(1000f to 600f, 700f to 900f)
        for ((name, cards) in decks) add(ParityCase("laid out, $name", ask("layout") { put("cards", raw(cards)); put("groups", json(groups)); put("panes", buildJsonArray { panes.forEach { add(strings(listOf(bits(it.first), bits(it.second)))) } }) }, buildJsonObject {
            put("keys", strings(SidingLayout.keys(cards, groups)))
            put("off", layout(SidingLayout.main(cards, groups, false, GroupArrangement.FITTED, panes[0], 1.457f, 12f)))
            put("on", buildJsonArray { GroupArrangement.entries.forEach { a -> panes.forEach { p -> add(layout(SidingLayout.main(cards, groups, true, a, p, 1.457f, 12f))) } } })
        }))
        val canonical: (CardId) -> CardId = { if (it.value > 100) CardId(it.value % 100) else it }
        val asked = listOf(emptyList(), ids(1, 2, 3), ids(101, 102, 104, 110, 101, 201), ids(301, 1, 206))
        val printed = groups.copy(assignments = linkedMapOf(CardId(4) to "gone", CardId(104) to "a", CardId(101) to "b", CardId(1) to "a", CardId(2) to "b"))
        for ((name, g) in listOf("by card" to groups, "by printing" to printed, "none" to DeckGroups.EMPTY)) add(ParityCase("groups spread, $name", ask("spread") { put("groups", json(g)); put("asked", buildJsonArray { asked.forEach { add(raw(it)) } }) }, strings(asked.map { ids -> g.projectedOnto(ids, canonical).assignments.entries.joinToString { "${it.key.value}=${it.value}" } })))
    }

    private fun json(g: DeckGroups): JsonObject = buildJsonObject {
        put("groups", buildJsonArray { g.groups.forEach { add(strings(listOf(it.id, it.name, "${it.color}", "${it.order}"))) } }); put("cards", buildJsonArray { g.assignments.forEach { (c, id) -> add(strings(listOf("${c.value}", id))) } }); put("fitted", raw(g.fitted))
    }

    // -- the guess -------------------------------------------------------------------------------------------------

    private fun guesses(): List<ParityCase> = buildList {
        fun c(n: Int, name: String, type: String, frame: String, archetype: String?, text: String = "") = Card(CardId(n), name, type, frame, description = text, archetype = archetype)
        val pool = listOf(
            c(1, "Lantern Keeper", "Effect Monster", "effect", "Lantern", "Add 1 \"Lantern Road\"."), c(2, "Lantern Bearer", "Normal Monster", "normal", "Lantern", "It walks the \"Lantern Road\"."), c(3, "Lantern Road", "Spell Card", "spell", "Lantern"), c(4, "Old Friend", "Effect Monster", "effect", "Lantern", "Set 1 \"Lantern Road\"."),
            c(5, "Lantern Crowned", "Fusion Monster", "fusion", "Lantern"), c(6, "Another Road", "Trap Card", "trap", "Lantern"), c(7, "Marsh Choir", "Effect Monster", "effect", "Marsh"), c(8, "Marsh Bell", "Trap Card", "trap", "Marsh"), c(9, "Marsh Lantern Choir", "Effect Monster", "effect", "Marsh Lantern"),
            c(10, "Tin Orchard", "Spell Card", "spell", null, "For cards of tin."), c(11, "Orchard Hand", "Effect Monster", "effect", null, "You can send 1 \"Tin Orchard\"."), c(12, "Orchard Cart", "Effect Monster", "effect", null, "If \"Tin Orchard\" is on the field."), c(13, "Orchard Token", "Token", "token", "Lantern", "\"Tin Orchard\""),
            c(14, "Glass-Heron's Nest", "Effect Monster", "effect", "Glass-Heron"), c(15, "Glass Heron", "Effect Monster", "effect", "Glass-Heron"), c(16, "marsh Reed", "Effect Monster", "effect", "marsh"), c(17, "\u00c9tude", "Effect Monster", "effect", "\u00c9tude"), c(18, "Skill Lamp", "Skill Card", "skill", "Lantern"),
            c(19, "Ox", "Effect Monster", "effect", "Ox"), c(20, "Box Ox", "Effect Monster", "effect", "Ox"), c(21, "Solo", "Effect Monster", "effect", null, "Alone."), c(22, "Solo Song", "Spell Card", "spell", null, "Read \"Solo\"."),
            c(23, "Quiet Kite", "Effect Monster", "effect", null, "It flies."), c(24, "Kite", "Spell Card", "spell", null, "Let go."),
            c(25, "lantern page", "Effect Monster", "effect", "Lantern"), c(26, "A Fused Friend", "Fusion Monster", "fusion", "Lantern"), c(27, "Ox Cart", "Effect Monster", "effect", "Ox"), c(28, "Ox Bow", "Effect Monster", "effect", null, "It bends."),
        )
        val index = CardIndex.build(pool)
        val names = listOf(
            "Lantern", "lantern deck", "Marsh Lantern", "Lantern Marsh", "marsh and lantern", "Marsh", "Tin Orchard", "tin orchard", "\"Tin Orchard\"", "Tin", "Orchard", "Glass Heron", "Glass-Heron", "glassheron", "Glass Heron's nest", "Glass-Heron\u2019s Nest", "\u00e9tude", "ETUDE", "Ox", "box", "Boxes",
            "Solo", "Solo Song", "nobody", "", "  ", "\"\"", "Lanterns", "Lantern Lantern", "alone", "Lantern Road", "Ox Marsh Lantern", "Marsh Lantern Ox", "Tin\"Orchard", "\"Tin", " Ox ", "Kite", "quiet", "Kite Quiet", "Qiet Kite", "uiet", "name: Kite", "text: flies", "\ud83d\ude00 Ox", "Ox\ud83d\ude00Marsh", "road",
        )
        add(ParityCase("the archetypes a name spells", ask("archetypes") { put("names", strings(names)); put("archetypes", strings(index.archetypes)) }, buildJsonArray { names.forEach { add(strings(OpponentGuess.archetypesIn(it, index.archetypes))) } }))
        add(ParityCase("archetypes with nothing in them", ask("archetypes") { put("names", strings(listOf("a b", "-", "", "mos mo\u017f"))); put("archetypes", strings(listOf("", "-", "b", "A", "a", "A B", "Mos", "Mo\u017f"))) }, buildJsonArray { listOf("a b", "-", "", "mos mo\u017f").forEach { add(strings(OpponentGuess.archetypesIn(it, listOf("", "-", "b", "A", "a", "A B", "Mos", "Mo\u017f")))) } }))
        for (limit in listOf(0, 1, 3, 12)) add(ParityCase("cards for a name, at most $limit", ask("suggest") {
            put("pool", buildJsonArray { pool.forEach { add(strings(listOf("${it.id.value}", it.name, it.type, it.frameType, it.archetype, it.description))) } }); put("names", strings(names)); put("limit", limit)
        }, buildJsonArray { names.forEach { n -> add(raw(OpponentGuess.suggest(n, index, limit).map { it.id })) } }))
    }

    // -- the questions ---------------------------------------------------------------------------------------------

    /** What a call threw, by its words: held by their hash and length where they name a printed card. */
    private fun thrown(e: Throwable): JsonObject = buildJsonObject {
        val words = e.message.orEmpty()
        if ("Joyous" in words) put("sha256", ParityJson.sha256(words.encodeToByteArray())).also { put("units", words.length) } else put("throws", words)
    }

    private fun goals(): List<ParityCase> = buildList {
        val conditions = listOf(
            "Lamps>=1", "Lamps >= 1 & Bells>=1", "Lamps>=1 | Bells >= 2", "Lamps>=1 and Bells<=1 or Bricks=0", "Lamps>=1 AND Bells<2 OR Bricks==0", "Lamps>=1 && Bells>=1 || Bricks>3", "any(Lamps, Bells)>=2", "Any (Lamps, \"Bells\" ,, )>=1",
            "Salt & Iron>=1", "Salt and Iron>=1 & Lamps>=1", "\"Salt | Iron\"=0", "\"Salt >= 1 & Iron\"=0", "Salt & Iron | Lamps>=1", "Ungrouped<=1", "ungrouped>=3", "lamps>=1", "Lamps>1", "Lamps<1", "Lamps<0", "Lamps<=0", "Lamps=2", "Lamps==2", "Lamps>==1", "Lamps=>1", "Lamps<>1", "a=1=2", "Lamps>=01",
            "", "   ", "|", "&", "Lamps>=1 |", "| Lamps>=1", "Lamps>=1 | & Bells>=1", "Lamps>=1 &", "Lamps", "Lamps>=", ">=1", " >=1", "\"\">=1", "\">=1", "\" Lamps \">=1", "Lamps>=99999999999", "Lamps>2147483647", "Lamps>=-1", "Lamps>=1.5", "Lamps>=1 Bells>=1",
            "Lamps\t>=\t1\t&\nBells>=1\n", "La\nmps>=1", "Lamps\n>=1", "any(Lamps & Bells>=1, Salt)>=1", "any(Lamps & Bells)>=1", "any(Lamps>=1 & Bells)>=1", "(Lamps)>=1", "((Lamps>=1", ")Lamps>=1 & Bells>=1", "Lamps>=1) & Bells>=1", "\"Lamps>=1 & Bells>=1", "Nobody>=1", "any(Lamps, Nobody)>=1", "any()>=1", "reach(Lamps)>=1", "reach(Salt & Iron)>=2", "Reach (any(Lamps, Tin Cart))>=1",
            "Tin Cart>=1", "tin cart=0 & Lamps>=1", "Lamps>=1 & Lamps<=2", "Lamps>=1 & lamps<=2", "\u201cLamps\u201d>=1", "Lamps\u00a0>=1", "Lamps>=1\u2028", "Lamps>=1\u0085", "Lamps\u0085>=1", "\ud83d\ude00>=1", "Lamps>=1\u0085& Bells>=1", "band>=1 and Lamps>=1", "Lamps>=1  and  Bells>=1", "Lamps >= 1 or", "any(Lamps>=1", "Lamps>=1 | Bells>=1 | Bricks>=1 & Salt and Iron>=1", "Lamps>=1or Bells>=1", "Lamps>=7", "Lamps>=1 &Bells>=1", "Bells>=2 |||Lamps>=1",
            "\"(\">=1 & Bells>=1", "\")\">=1 & Bells>=1", "Lamps1 & Bells>=1", "Lamps>= & Bells>=1", "Lamps>0 & Bells<3 & Bricks=0", "Lamps>=1 andBells>=1", "Lamps>=1and Bells>=1", "any(Lamps>=1 and Bells)>=1", "any(Lamps>=1 or Bells)>=1", "\"Lamps>=1 and Bells\">=1", "\"Lamps>=1 or Bells\">=1", "((Lamps>=1) & Bells>=1", "Lamps and Bells>=1", "Lamps or Bells>=1", "Lamps>=1\u2028& Bells>=1", "Lamps>=1\u2029& Bells>=1", "Lamps>=1\u2029", "Lamps\u2028>=1", "Lamps\u2029>=1", "La\rmps>=1",
            "Lamps\u000b>=\u000c1\r& Bells>=1", "all(Lamps)>=1", "reacx(Lamps)>=1", "any\t(Lamps)>=1", "any\n(Lamps)>=1", "any\u000b\u000c\r(Lamps)>=1", "\"Lamps>=1 (\">=1 & Bells>=1", "Lamps)>=1 & Bells>=1", "Lamps==1&&Bells>=1", " any(Lamps)>=1",
        )
        val shaken = ParityStir.texts("conditions", conditions, listOf("Lamps", "Bells>=1", ">=", "<=", "=", " & ", " | ", " and ", " or ", "any(", "reach(", ")", "\"", ",", "2"))
        for ((i, some) in (listOf(conditions) + shaken.chunked(20)).withIndex()) add(ParityCase(if (i == 0) "conditions read" else "shaken conditions, $i", ask("read") { put("conditions", strings(some)) }, buildJsonArray {
            some.forEach { c -> add(try { val g = Goals.parse(c); buildJsonObject { put("text", g.text); put("any", buildJsonArray { g.any.forEach { all -> add(strings(all.map { "${it.word}~${it.min}~${it.max}" })) } }) } } catch (e: IllegalArgumentException) { thrown(e) }) }
        }))
        val groups = DeckGroups(listOf(DeckGroup("b", "Bells", 1, 1), DeckGroup("a", "Lamps", 0, 0), DeckGroup("c", "Bricks", 2, 2), DeckGroup("e", "Nothing", 3, 3), DeckGroup("f", "LAMPS", 4, 4)), linkedMapOf(CardId(1) to "a", CardId(2) to "b", CardId(3) to "a", CardId(4) to "gone", CardId(5) to "c", CardId(6) to "b"), emptyList())
        val names = mapOf(1 to "Lamp of Tin", 2 to "Bell of Tin", 3 to "Salt & Iron", 4 to "Tin Cart", 5 to "A Brick", 6 to "Salt and Iron", 7 to "Loose", 8 to "TIN CART", 9 to "Lamps")
        val name: (CardId) -> String? = { names[it.value] }
        val searches = mapOf(4 to setOf(1, 3), 7 to setOf(1), 30 to setOf(3), 1 to setOf(1), 2 to setOf(4))
        val main = of(1, 3) + of(3, 2) + of(2, 3) + of(6, 1) + of(5, 2) + of(4, 3) + of(7, 2) + of(8, 1) + of(9, 1) + (10..31).map(::CardId)
        val decks = listOf("forty" to main, "sixty" to main + (40..61).map(::CardId), "four cards" to ids(1, 2, 4, 7), "none" to emptyList(), "five" to ids(1, 1, 3, 5, 7))
        val asks = listOf(
            emptyList(), listOf("a" to Ask.AT_LEAST_1), listOf("a" to Ask.AT_LEAST_2), listOf("b" to Ask.AT_MOST_1), listOf("c" to Ask.NONE), listOf("a" to Ask.ANY), listOf(HandGoal.UNGROUPED to Ask.AT_MOST_1), listOf("nobody" to Ask.AT_LEAST_1), listOf("nobody" to Ask.NONE), listOf("gone" to Ask.AT_LEAST_1),
            listOf("a" to Ask.AT_LEAST_1, "b" to Ask.AT_LEAST_1, "c" to Ask.NONE), listOf("c" to Ask.AT_MOST_1, HandGoal.UNGROUPED to Ask.AT_LEAST_2, "a" to Ask.ANY),
        )
        fun json(g: HandGoal) = buildJsonObject { put("asks", buildJsonArray { g.asks.forEach { (id, a) -> add(strings(listOf(id, a.name))) } }); put("condition", g.condition) }
        fun said(o: GoalCount.Odds?): JsonElement = o?.let { strings(listOf(bits(it.first), bits(it.second))) } ?: JsonNull
        fun tried(f: () -> JsonElement): JsonElement = runCatching(f).getOrElse(::thrown)
        val finds: (Set<CardId>) -> Set<CardId> = { targets -> searches.filter { (c, to) -> CardId(c) !in targets && to.any { CardId(it) in targets } }.keys.mapTo(HashSet()) { CardId(it) } }
        val stated = asks.map { HandGoal("g", "", asks = it.toMap()) } + conditions.map { HandGoal("g", "", condition = it) } + listOf(
            HandGoal("g", "", asks = mapOf("a" to Ask.AT_LEAST_1), condition = "Bells>=1 | Bricks=0"), HandGoal("g", "", asks = mapOf("a" to Ask.AT_LEAST_1, HandGoal.UNGROUPED to Ask.AT_MOST_1), condition = "Lamps<=2"), HandGoal("g", "", asks = mapOf("a" to Ask.ANY), condition = "Nobody>=1"),
            HandGoal("g", "", condition = (listOf("Lamps", "Bells", "Bricks", "Ungrouped", "Tin Cart", "Loose", "A Brick", "Lamp of Tin", "Bell of Tin", "Salt & Iron", "Salt and Iron", "any(Lamps, Bells)", "any(Bricks, Bells)", "any(Lamps, Bricks)", "any(Loose, Bells)", "any(Loose, Bricks)", "any(Loose, Lamps)", "any(Tin Cart, Bells)", "any(Tin Cart, Lamps)", "any(Tin Cart, Bricks)", "any(Loose, Tin Cart)", "any(Loose, Tin Cart, Lamps)", "any(Loose, Tin Cart, Bells)", "any(Loose, Tin Cart, Bricks)")).joinToString(" & ") { "$it<=4" }),
            HandGoal("g", "", condition = (0..62).joinToString(" & ") { "any(${"Lamps,".repeat(it + 1)})>=1" }), HandGoal("g", "", condition = (0..61).joinToString(" & ") { "any(${"Lamps,".repeat(it + 1)})<=9" }),
        )
        fun question(op: String, deck: List<CardId>, goals: List<HandGoal>, extra: JsonObjectBuilder.() -> Unit = {}) = ask(op) {
            put("main", raw(deck)); put("groups", json(groups)); put("names", strings(names.flatMap { listOf("${it.key}", it.value) })); put("searches", buildJsonArray { searches.forEach { (c, to) -> add(ints(listOf(c) + to)) } }); put("goals", buildJsonArray { goals.forEach { add(json(it)) } }); extra()
        }
        for ((what, deck) in decks) {
            add(ParityCase("odds, $what", question("odds", deck, stated), buildJsonArray { stated.forEach { g -> add(tried { said(GoalCount.odds(g, deck, groups, name, finds)) }) } }))
            add(ParityCase("why not, $what", question("problem", deck, stated), buildJsonArray { stated.forEach { g -> add(GoalCount.problem(g, deck, groups, name)?.let { thrown(IllegalStateException(it)) } ?: JsonNull) } }))
        }
        // Every card with a name could stand in the deck: one it has none of counts as nought copies, and is named (B601).
        val known: (String) -> Boolean = { n -> names.values.any { it.equals(n, ignoreCase = true) } }
        for ((what, deck) in decks) add(ParityCase("the pool known, $what", question("known", deck, stated), buildJsonArray {
            stated.forEach { g -> add(tried { said(GoalCount.odds(g, deck, groups, name, finds, known)) }); add(strings(GoalCount.absent(g, deck, groups, name, known))) }
        }))
        val stepped = listOf(1, 2, 4, 5, 7, 99)
        val few = asks.map { HandGoal("g", "", asks = it.toMap()) } + listOf("Lamps>=1 & Bells>=1", "Tin Cart>=1", "A Brick=0", "Nobody=1").map { HandGoal("g", "", condition = it) }
        for ((what, deck) in decks.filter { it.first != "sixty" }) add(ParityCase("one copy either way, $what", question("steps", deck, few) { put("cards", ints(stepped)) }, buildJsonArray {
            few.forEach { g -> stepped.forEach { c -> add(tried { GoalCount.steps(g, deck, CardId(c), groups, name).let { s -> buildJsonArray { add(said(s.less)); add(said(s.now)); add(said(s.more)) } } }) } }
        }))
    }

    // -- the days --------------------------------------------------------------------------------------------------

    private fun days(): List<ParityCase> {
        val typed = listOf(
            "2025-05-01", "20250501", "2025 5 1", "2025/05/01", "2025.5.1", "2025 - 5 / 1", " 2025-5-1 ", "2025-5-01-", "-2025-5-1", "2024-02-29", "2025-02-29", "2000-2-29", "1900-2-29", "2025-02-30", "2025-04-31", "2025-06-30", "2025-09-31", "2025-11-30", "2025-11-31", "2025-06-31", "2025-12-31", "2025-1-32",
            "2025-13-01", "2025-00-01", "2025-01-00", "2025-1", "2025", "", "   ", "25-5-1", "02025-5-1", "2025-005-1", "2025-5-001", "2025-5-1-1", "2025050", "202505011", "20251301", "2025050a", "2025-5-a", "2025,5,1", "1 May 2025", "0000-1-1", "0001-01-01", "9999-12-31", "0000-2-29", "0100-2-29", "0400-2-29",
            "\u0662\u0660\u0662\u0665-05-01", "2025-\u0665-\u0661", "2025\u0660\u0665\u0660\u0661", "\u0662\u0660\u0662\u0665\u0660\u0665\u0660\u0661", "2025-5-\ud835\udfcf", "\u00a02025-5-1", "2025\u2013 5-1", "2025-+5-1", "2025--5--1",
        )
        val shaken = ParityStir.texts("typed days", typed, listOf("-", "/", ".", " ", "2025", "02", "29", "\u0665")).filter { runCatching { Dates.parseDay(it) }.isSuccess } // a month too long for a number throws
        return (typed + shaken).chunked(10).mapIndexed { i, some -> ParityCase("days typed, ${i + 1}", ask("days") { put("typed", strings(some)) }, buildJsonArray { some.forEach { t -> Dates.parseDay(t).let { d -> if (d == null) add(JsonNull) else add(d) } } }) }
    }
}
