package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.meta.DeckAnalysis
import com.kaiharimoto.mastertool.core.ai.meta.FieldArchive
import com.kaiharimoto.mastertool.core.ai.meta.FieldBuilder
import com.kaiharimoto.mastertool.core.ai.meta.FieldProfiles
import com.kaiharimoto.mastertool.core.ai.meta.FieldShares
import com.kaiharimoto.mastertool.core.ai.meta.FieldWords
import com.kaiharimoto.mastertool.core.ai.meta.StrategyRatios
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.parity.ParityWorldPages.near
import com.kaiharimoto.mastertool.core.remote.TournamentDeck
import com.kaiharimoto.mastertool.core.search.CardIndex
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.7a, `field-words`: the field in words for Ai (`FieldWords`), how often a strategy tops and its trend (`FieldShares`),
 * the kept fields' names (`FieldArchive`) and a deck in numbers (`DeckAnalysis`). The fields are `ParityField`'s made-up
 * ones, the deck's cards `ParityWorldPages`'.
 */
internal object ParityFieldWords {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("field-words", "com.kaiharimoto.mastertool.core.ai.meta: FieldWords, FieldShares, FieldArchive, DeckAnalysis", fields() + archive() + decks()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")
    private fun all(decks: List<TournamentDeck>) = JsonArray(decks.map { ParityField.json(it) })
    private fun ids(d: List<CardId>) = d.joinToString(" ") { "${it.value}" }

    /** A share or an age's weight goes through `pow`, whose last digit is the processor's (R4): held by value. */
    private fun row(of: FieldShares.Presence) = JsonArray(listOf(p(of.name), p(of.lists), near(of.share), near(of.presence), near(of.conversion)))

    private fun fields(): List<ParityCase> = buildList {
        val index = CardIndex.build(ParityField.POOL)
        val name = { id: CardId -> index.byId(id)?.name ?: "#${id.value}" }
        val sets = listOf("nothing" to emptyList(), "one" to ParityField.field(1, 3), "a few" to ParityField.field(6, 19), "a field" to ParityField.field(40, 11), "another" to ParityField.field(60, 101), "a third" to ParityField.field(25, 77))
        for ((what, decks) in sets) for (budget in listOf(false, true)) {
            val weighting = if (budget) FieldShares.Weighting.BUDGET else FieldShares.Weighting.RESULTS
            val weigh = FieldShares.weigher(decks, weighting)
            val aged = FieldShares.weigher(decks, weighting, if (decks.size == 6) 0 else 10) { it.daysAgo - 7 }
            val clusters = FieldBuilder.build(decks, 12, index::byId, weigh)
            val profile = FieldProfiles.of(clusters, index::byId, weigh)
            val yours = ParityField.field(1, 17)[0].deck
            val ratios = clusters.take(2).flatMap { c ->
                listOf(yours, Deck(emptyList(), emptyList(), emptyList()), c.decks[0].deck).mapIndexed { i, d -> FieldWords.compare(StrategyRatios.of(c.name, c.decks, d, index::byId, weigh), "Mine", if (i == 1) null else 0.125 * (i + 2), name) }
            }
            val none = { _: TournamentDeck -> 0.0 }
            add(case("$what${if (budget) ", by event" else ""}", "words", "decks" to all(decks), "budget" to p(budget), "yours" to words(listOf(ids(yours.main), ids(yours.extra), ids(yours.side))), expect = JsonArray(
                words(listOf(FieldWords.profile(profile, name), FieldWords.profile(profile, name, 1), FieldWords.presence(FieldShares.presence(clusters, weigh)), FieldShares.shares(clusters, weigh), FieldShares.presence(clusters, none), weighting.words) + ratios) +
                    listOf<JsonElement>(JsonArray(FieldShares.presence(clusters, weigh).map(::row)), JsonArray(decks.map { near(aged(it)) })),
            )))
        }
        val days = listOf("2026-01-01", "2026-09-18", "2026-02-10", "2026-05-14", "2026-09-19", "soon", "2026-04-11")
        for ((i, w) in listOf(ParityField.field(20, 5) to ParityField.field(20, 9), ParityField.field(40, 11) to ParityField.field(12, 7), emptyList<TournamentDeck>() to ParityField.field(9, 2), ParityField.field(9, 2) to emptyList(), emptyList<TournamentDeck>() to emptyList(), ParityField.field(3, 5).map { it.copy(day = null) } to ParityField.field(5, 6), ParityField.field(70, 23) to ParityField.field(80, 31), ParityField.field(4, 5) to ParityField.field(60, 101), ParityField.field(9, 5).map { it.copy(day = "2026-02-10") } to ParityField.field(9, 6).map { it.copy(day = "2026-09-18") }, ParityField.field(9, 5).map { it.copy(day = "2026-01-31") } to ParityField.field(9, 6).map { it.copy(day = "2026-09-19") }).withIndex()) {
            val (older, newer) = w
            val top = listOf(12, 3)[i % 2]
            val t = FieldShares.trend(older, newer, index::byId, top, days)
            add(case("a trend ${i + 1}", "trend", "older" to all(older), "newer" to all(newer), "top" to p(top), "days" to words(days), expect = words(t.rows.map { "${it.name} ${it.before} ${it.beforeOf} ${it.after} ${it.afterOf} ${it.was} ${it.now} ${it.change} ${it.range} ${it.moved}" } + t.banlists)))
        }
    }

    private fun archive(): List<ParityCase> = buildList {
        val names = listOf(
            "2026-09-10-TCG-t2-d45.json", "2026-09-10-TCG-t2-d14.json", "2026-09-10-TCG-t3-d45.json", "2026-09-10-OCG-t2-d45.json", "2026-08-01-TCG-t2-d45.json", "2026-08-01-TCG-t2-d90.json", "2025-12-31-TCG-t1-d7.json", "2026-13-40-TCG-t2-d45.json", "2026-02-31-TCG-t2-d45.json", "2026-09-10-tcg-t2-d45.json", "2026-9-10-TCG-t2-d45.json", "2026-09-10--t2-d45.json", "2026-09-10-TCG-t12-d45.json", "2026-09-10-TCG-t2-d.json", "2026-09-10-TCG-t2-d45.json\n", "2026-09-10-TCG-t2-d45_json", "x2026-09-10-TCG-t2-d45.json", "", "latest.json", FieldArchive.name("2026-07-04", "genesys", 2, 30), FieldArchive.name("a day", "X y", -1, 0),
        )
        add(case("kept names", "keys", "of" to words(names), "folder" to p(FieldArchive.FOLDER), expect = words(names.map { FieldArchive.key(it) })))
        ParityStir.texts("a kept field's name", names, listOf("TCG", "OCG", "-", "t2", "d45", ".json", "2026", "1", "t", "d")).filter { runCatching { FieldArchive.key(it) }.isSuccess }.chunked(40).forEachIndexed { i, some -> add(case("shaken names $i", "keys", "of" to words(some), "folder" to p(FieldArchive.FOLDER), expect = words(some.map { FieldArchive.key(it) }))) }
        val asked = listOf("2026-09-10", "2026-09-09", "2026-08-01", "2026-07-31", "2025-12-30", "2030-01-01", "soon", "2026-13-40", " 2026-09-10", "2026-09-10T08:00", "").flatMap { d -> listOf("TCG", "tcg", "OCG", "Genesys").flatMap { f -> listOf("- -", "2 -", "2 45", "- 45", "3 -", "2 14", "9 9").map { listOf(d, f) + it.split(' ') } } }
        val sets = listOf(names, names.reversed(), names.take(3), emptyList())
        for ((i, some) in sets.withIndex()) add(case("the one to read $i", "pick", "names" to words(some), "asked" to steps(asked), expect = words(asked.map { (d, f, t, w) -> FieldArchive.pick(some, d, f, t.toIntOrNull(), w.toIntOrNull()) })))
    }

    private fun decks(): List<ParityCase> = buildList {
        val other = CardId(900008888)
        val index = CardIndex.build(ParityWorldPages.cards.map { c ->
            when (c.name) { "Pond Newt" -> c.copy(alternateIds = listOf(other)); "Quiet Bell" -> c.copy(description = "(Quick Effect): " + c.description); "Reed Otter" -> c.copy(description = "(Quick Effect): You can discard this card; draw 1 card."); "Marsh Tuner", "Pond Warden" -> c.copy(frameType = "normal"); "Reed Dancer" -> c.copy(description = "A dancer of the reeds."); "Pond Heron" -> c.copy(frameType = "normal", description = "A quiet heron."); else -> c }.let { it.copy(archetype = it.archetype ?: it.name.takeIf { n -> "Quiet" !in n }) }
        })
        val main = index.cards.filter { !it.isExtraDeck }
        val extra = index.cards.filter { it.isExtraDeck }
        fun of(copies: Int, of: List<Int>, more: Int = 0) = of.flatMap { i -> List(copies) { main[i % main.size].id } } + List(more) { CardId(900009999) }
        val groups = DeckGroups(
            listOf(DeckGroup("s", "Starters", 0, 1), DeckGroup("h", "Hand traps", 1, 0), DeckGroup("n", "Nowhere", 2, 2)),
            mapOf(main[0].id to "s", main[1].id to "s", main[5].id to "h", main[9].id to "h", extra[0].id to "s", main[3].id to "gone", index.cards.first { it.name == "Pond Newt" }.id to "s"),
        )
        val sets = listOf(
            "nothing" to Deck(), "one card" to Deck(of(1, listOf(0))), "forty" to Deck(of(3, (0..12).toList()) + main[4].id, extra.map { it.id }, of(1, (0..14).toList())), "forty again" to Deck(of(3, (0..12).toList()) + main[13].id), "sixty" to Deck(of(3, (0..19).toList())), "four of one" to Deck(of(4, (0..9).toList())), "plain ones" to Deck(of(20, listOf(4)) + of(20, listOf(3))), "another printing" to Deck(List(3) { other } + of(3, (0..11).toList())), "cards unknown" to Deck(of(2, (0..18).toList(), 4)), "all one" to Deck(of(40, listOf(9))), "five" to Deck(of(1, listOf(0, 1, 2, 9, 9))),
        )
        val rules = listOf<Pair<String, DeckRules?>>("-" to null, "tcg" to DeckRules(Format.TCG), "ocg" to DeckRules(Format.OCG), "noted" to DeckRules(Format.TCG, asOf = "2026-01-02", note = "The list of that day is not known."), "genesys" to DeckRules(Format.TCG, genesysCap = 100))
        for ((what, d) in sets) for ((r, how) in rules) for (g in if (r == "-") listOf(true, false) else listOf(true)) {
            val format = if (what.length % 2 == 0) Format.OCG else Format.TCG
            add(case("$what, $r${if (g) "" else ", no groups"}", "describe", "deck" to words(listOf(ids(d.main), ids(d.extra), ids(d.side))), "rules" to p(r), "format" to p(format), "groups" to steps(if (g) groups.groups.map { listOf(it.id, it.name, it.order) } else emptyList()), "in" to steps(if (g) groups.assignments.map { listOf(it.key.value, it.value) } else emptyList()),
                expect = p(DeckAnalysis.describe(d, index::byId, format, if (g) groups else DeckGroups.EMPTY, how, "2026-10-10"))))
        }
        val hands = listOf(0, 1, 3, 9, 39, 40, 41, -2).flatMap { k -> listOf(40, 60, 5, 0, -1).flatMap { n -> listOf(5, 6, 0, 70).map { h -> listOf(k, n, h) } } }
        add(case("at least one", "hands", "of" to steps(hands), expect = words(hands.map { (k, n, h) -> DeckAnalysis.atLeastOne(k, n, h) })))
    }
}
