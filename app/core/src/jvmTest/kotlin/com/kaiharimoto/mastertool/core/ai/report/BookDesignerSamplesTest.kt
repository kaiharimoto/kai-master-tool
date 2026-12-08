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
    }

    private fun names(v: List<Pair<String, Int>>) = buildJsonArray { v.forEach { (name, k) -> add(buildJsonObject { put("name", name); put("copies", k) }) } }

    private fun side(hand: Int, monsters: List<String>, spells: List<String>) = buildJsonObject {
        put("hand", hand)
        put("monsters", JsonArray(monsters.map(::JsonPrimitive)))
        put("spells", JsonArray(spells.map(::JsonPrimitive)))
    }
}
