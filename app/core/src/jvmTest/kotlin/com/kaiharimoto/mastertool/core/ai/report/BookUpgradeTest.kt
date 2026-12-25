package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookUpgrade
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The upgrade pass, planned (the orchestrator, 2026-12-08): chapters written with the older blocks, found by title and named
 * by section and block id, never by position, and nothing written. The book here is made up in the older blocks' shapes;
 * the repository is public, so no real guide is in it.
 */
class BookUpgradeTest {
    private val roles = ReaderGuideSample.labrynth.roles

    private fun chapter(title: String, summary: String, vararg sections: Pair<String, List<Block>>) =
        GuideBook.Chapter(title = title, summary = summary, sections = sections.map { (t, b) -> GuideBook.Section(title = t, blocks = b) })

    /** Six chapters as a crew wrote them before the textbook's blocks, out of order, one title worded differently. */
    private val old = GuideBook(
        "Labrynth", roles = roles,
        chapters = listOf(
            chapter(
                "The math", "How often the deck opens.",
                "Opening odds" to listOf(
                    Block.Text("With fourteen starters, 90% of five-card hands hold at least one."),
                    Block.Odds(listOf(Block.Odds.Row("At least one starter", role = "Starters"))),
                ),
            ),
            chapter(
                "Start here", "What the deck does and how to read this guide.",
                "The plan" to listOf(Block.Text("Set traps, pass, and answer their turn one play at a time.")),
            ),
            chapter(
                "Strengths and weaknesses", "Where the deck is strong, and where it breaks.",
                "At a glance" to listOf(
                    Block.Table(listOf("Strength", "Why"), listOf(listOf("It wins long games", "Every trap that resolves sets the next."))),
                    Block.Text("Weakness: removal on their first turn breaks the loop before it starts."),
                ),
            ),
            chapter(
                "Simultaneous Equation Cannons, explained", "How to read the card.",
                "The sums" to listOf(
                    Block.Text("The Fusion's Level and twice the Rank make the total: F + 2R."),
                    Block.Table(listOf("Cards", "Rank", "Level"), listOf(listOf("9", "4", "1"), listOf("11", "4", "3"))),
                ),
            ),
            chapter(
                "Why this deck is good", "The case for the deck.",
                "It plays on their turn" to listOf(Block.Text("Most of its work happens on your opponent's turn.", label = "Why")),
            ),
            chapter(
                "The theory of the card choices", "Why each card, and why that many.",
                "The starters" to listOf(Block.CardNotes(listOf(roles.first().cards.first()))),
                "The counts" to listOf(Block.Table(listOf("Card", "Copies", "Why"), listOf(listOf("Trap Trick", "3", "Becomes the trap you need.")))),
            ),
        ),
    ).withIds()

    @Test
    fun eachChapterIsFoundByItsTitleWhereverItStands() {
        BookUpgrade.TEXTBOOK_TITLES.forEach { assertNotNull(BookUpgrade.find(old, it), it) }
        assertEquals("Simultaneous Equation Cannons, explained", BookUpgrade.find(old, "Simultaneous Equation Cannons")!!.title)
        assertEquals("The math", BookUpgrade.find(old, "the MATH")!!.title)
        assertNull(BookUpgrade.find(old, "Side decking"))
        // An id works as well as a title.
        assertEquals("Start here", BookUpgrade.find(old, old.chapters[1].id)!!.title)
    }

    /** B22: such a title is no Latin word, and every name asked held those none. */
    @Test
    fun aChapterTitledInAnotherScriptIsFoundByItsOwnTitleAlone() {
        val b = old.copy(chapters = listOf(GuideBook.Chapter("ja", "\u5148\u653b\u306e\u52d5\u304d", sections = old.chapters[0].sections)) + old.chapters)
        assertEquals("The math", BookUpgrade.find(b, "the MATH")!!.title)
        assertNull(BookUpgrade.find(b, "Side decking"))
        assertEquals("ja", BookUpgrade.find(b, " \u5148\u653b\u306e\u52d5\u304d")!!.id)
        assertNull(BookUpgrade.find(b, "\u5f8c\u653b"))
        assertNull(BookUpgrade.find(b, " "))
    }

    /** B22: a chapter still planned has nowhere to put a block, whatever it is called. */
    @Test
    fun aPlannedChapterGainsNothingAndStopsNothing() {
        val b = GuideBook("T", chapters = listOf(GuideBook.Chapter("p", "Simultaneous Equation Cannons")))
        assertEquals(emptyList(), BookUpgrade.plan(b, listOf("Simultaneous Equation Cannons")).single().steps)
    }

    @Test
    fun thePlanNamesBlocksByIdKeepsEveryWordAndWritesNothing() {
        val plans = BookUpgrade.plan(old)
        assertEquals(6, plans.size)
        val ids = old.chapters.flatMap { c -> c.sections.flatMap { s -> listOf(s.id) + s.blocks.map { it.id } } }.toSet()
        plans.forEach { p ->
            assertNotNull(p.id, p.asked)
            assertTrue(p.words > 0, p.asked)
            p.steps.forEach { s -> assertTrue(s.after in ids && s.section in ids, "${p.asked}: ${s.after}") }
        }
        fun of(title: String) = plans.single { it.asked == title }.steps.map { it.kind }
        assertTrue("worked" in of("The math") && "chart" in of("The math") && "formula" in of("The math"), of("The math").toString())
        assertTrue(of("Strengths and weaknesses").count { it.startsWith("claim") } >= 2, of("Strengths and weaknesses").toString())
        assertTrue("claim (thesis)" in of("Why this deck is good"))
        assertEquals(2, of("The theory of the card choices").count { it == "choice" })
        assertTrue("lookup (cannons)" in of("Simultaneous Equation Cannons") && "stepper" in of("Simultaneous Equation Cannons"))
        assertTrue(plans.all { p -> p.steps.any { it.kind == "objectives" } })
        // A kind a chapter needs once is planned once, the most particular way first.
        plans.forEach { p -> listOf("abstract", "formula", "lookup (cannons)", "stepper", "objectives", "claim (thesis)").forEach { k -> assertTrue(p.steps.count { it.kind == k } <= 1, "${p.asked}: $k") } }
        assertEquals(1, plans.single { it.asked == "The math" }.steps.count { it.kind == "worked" })

        // Through the tool: words only, the book unchanged; one chapter by title; a title with no chapter said.
        val ctx = BookWriter.Context({ it }, null, 1000L)
        val all = ReaderGuideTool.run(old, Json.parseToJsonElement("""{"action":"plan_upgrade"}""").jsonObject, ctx)
        assertTrue(all.ok && all.book === old, all.message)
        assertTrue("nothing is written" in all.message && "all kept" in all.message, all.message)
        val one = ReaderGuideTool.run(old, Json.parseToJsonElement("""{"action":"plan_upgrade","id":"The math"}""").jsonObject, ctx)
        assertTrue("\"The math\"" in one.message && "Start here" !in one.message, one.message)
        val none = ReaderGuideTool.run(old, Json.parseToJsonElement("""{"action":"plan_upgrade","id":"Side decking"}""").jsonObject, ctx)
        assertTrue("no chapter by that title" in none.message, none.message)

        File("build/report-samples").apply { mkdirs() }.resolve("upgrade-plan.txt").writeText(all.message)
    }
}
