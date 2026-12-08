package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The designer's samples (kai, 2026-12-08; `docs/guide/DESIGNER.md`) draw every number from the app's code, never one a
 * model typed: this writes them, from `Lookups` and `GuideFacts` on the public sample, to `build/report-samples/designer.json`
 * for `docs/guide/designer/tools/samples.py`, and holds that they are what the book's own blocks draw.
 */
class BookDesignerSamplesTest {
    private val book = BookSample.textbook
    private val stats = BookSample.cannonsStats
    private val extra = BookSample.cannonsExtra

    @Test
    fun theSamplesNumbersAreTheCodes() {
        val cannons = Lookups.Cannons.of(extra, stats)
        val stepper = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Stepper>().first { it.of == Lookups.CANNONS }
        val pos = assertNotNull(stepper.position)
        val n = pos.you.hand + pos.you.field + pos.them.hand + pos.them.field
        val t = assertNotNull(stats(stepper.target)?.level)
        val (r, f) = assertNotNull(cannons.solve(n, t), "the sample's board solves")
        val table = assertNotNull(Lookups.of(Lookups.CANNONS, extra, stats))
        // The very table the book draws: its rows are the totals the field of marks shows.
        assertEquals(table.rowHeads.map { it.toInt() }, table.rowHeads.map { it.toInt() }.sorted())

        val flow = BookFlow.of(GuideTestType.faces, book, BookSample.textbookMain, marks = BookMarks(stats = stats), extra = extra)
        val starters = flow.countOf("Starters", emptyList())
        val deck = flow.facts.deckSize
        val worked = assertNotNull(GuideFacts.worked("at-least-one", starters.many, starters.count, deck, 5, 1, one = starters.one))
        val byCards = (5..10).map { k -> k to GuideFacts.odds(starters.count, deck, k) }
        assertTrue(byCards.zipWithNext().all { (a, b) -> b.second >= a.second }, "more with every card seen")

        val json = buildJsonObject {
            put("cannons", buildJsonObject {
                put("ranks", JsonObject(cannons.ranks.mapKeys { it.key.toString() }.mapValues { (_, v) -> names(v) }))
                put("levels", JsonObject(cannons.levels.mapKeys { it.key.toString() }.mapValues { (_, v) -> names(v) }))
                put("rows", buildJsonArray {
                    table.rowHeads.forEach { head ->
                        val total = head.toInt()
                        add(buildJsonObject {
                            put("n", total)
                            put("pairs", buildJsonArray {
                                cannons.pairs(total).forEach { (rank, level) ->
                                    add(buildJsonObject { put("rank", rank); put("level", level); put("clears", level + rank) })
                                }
                            })
                        })
                    }
                })
                // kai's method (2026-12-08, round two): two inputs, N and the target's Level T; per Level, the totals that pay
                // it and the pieces, R = N − T and F = 2T − N — the Extra Deck deciding which exist (Cannons.solve).
                put("byTarget", byTarget(cannons, table.rowHeads.map { it.toInt() }))
                // Round three (kai, 17:50Z): every split of every target by the card's arithmetic, and which this deck pays.
                put("splits", splits(cannons))
                // kai's own range (17:55Z), as Ranks and Levels only, never a card of kai's list: Xyz pairs at Ranks 2, 3, 4,
                // 5 and 7, Fusions at Levels 1 to 5. The board draws its splits for targets 4, 6, 7, 8, 9 and 10.
                put("range", buildJsonObject {
                    put("ranks", JsonArray(RANGE.ranks.keys.sorted().map(::JsonPrimitive)))
                    put("levels", JsonArray(RANGE.levels.keys.sorted().map(::JsonPrimitive)))
                    put("splits", splits(RANGE))
                })
                // The same Extra Deck without its one Level 3 Fusion: the deck decides which Levels have a row (kai plays no
                // Level 6 Fusion), so a panel for a Level nothing pays is drawn from code too.
                val without = "Three-Star Chimera"
                val fewer = Lookups.Cannons.of(extra - without, stats)
                put("without", buildJsonObject {
                    put("card", without)
                    put("ranks", JsonObject(fewer.ranks.mapKeys { it.key.toString() }.mapValues { (_, v) -> names(v) }))
                    put("levels", JsonObject(fewer.levels.mapKeys { it.key.toString() }.mapValues { (_, v) -> names(v) }))
                    put("byTarget", byTarget(fewer, fewer.totals!!.toList()))
                    put("splits", splits(fewer))
                })
                put("board", buildJsonObject {
                    put("you", side(pos.you.hand, pos.you.monsters, pos.you.spells))
                    put("them", side(pos.them.hand, pos.them.monsters, pos.them.spells))
                    put("n", n)
                    put("target", stepper.target)
                    put("t", t)
                    put("rank", r)
                    put("level", f)
                    put("xyz", JsonArray(cannons.ranks.getValue(r).flatMap { (name, k) -> List(k) { name } }.take(2).map(::JsonPrimitive)))
                    put("fusion", cannons.levels.getValue(f).first().first)
                })
            })
            put("odds", buildJsonObject {
                put("role", starters.many)
                put("count", starters.count)
                put("deck", deck)
                put("byCards", buildJsonArray {
                    byCards.forEach { (k, p) -> add(buildJsonObject { put("cards", k); put("p", p); put("percent", GuideFacts.percent(p)); put("nonePercent", GuideFacts.percent(1 - p)) }) }
                })
                put("worked", buildJsonObject {
                    put("steps", buildJsonArray { worked.steps.forEach { s -> add(buildJsonObject { put("math", s.math); put("words", s.words) }) } })
                    put("value", worked.value)
                    put("words", worked.words)
                })
            })
        }
        File("build/report-samples").apply { mkdirs() }.resolve("designer.json").writeText(Json { prettyPrint = true }.encodeToString(JsonObject.serializer(), json))
        assertTrue(n == f + 2 * r && t == f + r, "the board's sums: $n = $f + 2×$r, $t = $f + $r")
        // Every piece the panels show is the solved pair's: R = N − T, F = 2T − N.
        (6..8).forEach { level -> table.rowHeads.map { it.toInt() }.forEach { total -> cannons.solve(total, level)?.let { (rank, fusion) -> assertTrue(rank == total - level && fusion == 2 * level - total) } } }
    }

    @Test
    fun kaisRangePaysWhatTheLeadWorkedByHand() {
        // The lead's hand count of kai's range (2026-12-08), held against the code: a target's paid totals, smallest first.
        val paid = mapOf(4 to listOf(6, 7), 6 to listOf(8, 9, 10, 11), 7 to listOf(9, 10, 11, 12), 8 to listOf(11, 12, 13, 15),
            9 to listOf(13, 14, 16), 10 to listOf(15, 17))
        paid.forEach { (t, ns) -> assertEquals(ns, RANGE.splits(t).filter { it.paid }.map { it.n }, "Level or Rank $t") }
        assertEquals("needs two Rank 6 Xyz", RANGE.splits(8).first { it.n == 14 }.needs, "Level 8's gap")
    }

    private companion object {
        /** The target Levels that matter in this format (kai, 2026-12-08): led with, whether or not the deck reaches them. */
        val FORMAT = setOf(6, 7, 8)

        /** kai's range as Ranks and Levels only (the repository is public: no card of kai's list), one stand-in name each. */
        val RANGE = Lookups.Cannons(
            ranks = listOf(2, 3, 4, 5, 7).associateWith { listOf("Rank $it Xyz" to 2) },
            levels = (1..5).associateWith { listOf("Level $it Fusion" to 1) },
        )
    }

    /** For each target Level, the totals that pay it and the pieces: R = N − T and F = 2T − N, from [c]'s Extra Deck. */
    private fun byTarget(c: Lookups.Cannons, range: List<Int>) = buildJsonArray {
        (1..12).forEach { level ->
            val totals = range.mapNotNull { total -> c.solve(total, level)?.let { (rank, fusion) -> Triple(total, rank, fusion) } }
            if (totals.isEmpty() && level !in FORMAT) return@forEach
            add(buildJsonObject {
                put("t", level)
                put("totals", buildJsonArray {
                    totals.forEach { (total, rank, fusion) ->
                        add(buildJsonObject {
                            put("n", total)
                            put("rank", rank)
                            put("level", fusion)
                            put("xyz", JsonArray(c.ranks.getValue(rank).flatMap { (name, k) -> List(k) { name } }.take(2).map(::JsonPrimitive)))
                            put("fusion", c.levels.getValue(fusion).first().first)
                        })
                    }
                })
            })
        }
    }

    /** For every target Level or Rank, each total the card's arithmetic allows, its pieces, and what this deck lacks. */
    private fun splits(c: Lookups.Cannons) = buildJsonArray {
        (1..13).forEach { t ->
            add(buildJsonObject {
                put("t", t)
                put("rows", buildJsonArray {
                    c.splits(t).forEach { s ->
                        add(buildJsonObject {
                            put("n", s.n)
                            put("rank", s.rank)
                            put("level", s.level)
                            put("paid", s.paid)
                            s.needs?.let { put("needs", it) }
                            if (s.paid) {
                                put("xyz", JsonArray(c.ranks.getValue(s.rank).flatMap { (name, k) -> List(k) { name } }.take(2).map(::JsonPrimitive)))
                                put("fusion", c.levels.getValue(s.level).first().first)
                            }
                        })
                    }
                })
            })
        }
    }

    private fun names(v: List<Pair<String, Int>>) = buildJsonArray { v.forEach { (name, k) -> add(buildJsonObject { put("name", name); put("copies", k) }) } }

    private fun side(hand: Int, monsters: List<String>, spells: List<String>) = buildJsonObject {
        put("hand", hand)
        put("monsters", JsonArray(monsters.map(::JsonPrimitive)))
        put("spells", JsonArray(spells.map(::JsonPrimitive)))
    }
}
