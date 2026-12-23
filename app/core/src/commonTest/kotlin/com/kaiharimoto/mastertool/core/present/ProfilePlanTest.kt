package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class ProfilePlanTest {
    private val deck = DeckSnapshot(
        deckId = "owned", name = "The deck", main = listOf(1, 1, 2, 3), extra = listOf(4, 5, 6, 7, 7),
        side = listOf(2, 8), groups = listOf(SnapGroup("g", "Starters")), assignments = mapOf(1 to "g", 3 to "g"),
    )
    private val guide = GuideBook(
        "A guide", bigIdea = "The opening pair", writingStyle = "Not for export",
        chapters = listOf(GuideBook.Chapter("c", "A chapter", "The hand starts with [[Card 1]].",
            listOf(GuideBook.Section("s", "A section", listOf(
                Block.CardNotes(listOf(ReaderGuide.RoleCard("Card 1", "Hold it for the second search.", 99))),
            ))))),
    )
    private fun card(id: Int) = if (id in 1..8) Card(CardId(id), "Card $id", "Monster",
        when (id) { 4, 5, 7 -> "xyz"; 6 -> "fusion"; else -> "effect" }, level = if (id == 7) 5 else 4) else null
    private val data = ProfileInputs(deck, guide, ::card)
    private fun plan(vararg slides: ProfilePage) = ProfilePlan(deckId = "owned", name = "Talk", pages = slides.toList())

    @Test fun groupsAndRatiosComeFromTheThreeSavedPilesNotGuideCopy() {
        val outline = GuideProfile.outline(data, "Talk", chapterIds = listOf("c"))
        val p = data.compile(ProfilePlan.read(ProfilePlan.write(outline)), "p", 12)
        assertEquals(9, p.slides.count { it.source?.focus != null })
        assertEquals(2, p.slides.count { it.source?.focus == 2 })
        val focus = p.slides.first { it.source?.focus == 1 }
        assertEquals(2, focus.source?.copies)
        assertEquals("2", focus.elements.single { it.name == "Copies" }.plainText)
        assertEquals("Hold it for the second search.", focus.notes)
        assertEquals("", p.slides.first { it.source?.focus == 8 }.notes)
        assertTrue(ProfileReview.uncovered(p).isEmpty())
        assertEquals("The hand starts with Card 1.", p.slides.last().notes)
        val encoded = PresentCodec.encode(p)
        assertFalse("Not for export" in encoded)
        assertEquals(p, PresentCodec.decode(encoded))
        assertTrue(ProfileReview.check(p, data).any { it.message.startsWith("No speaker") })
        assertEquals(listOf("M" to 1), ProfileReview.uncovered(p.copy(slides = p.slides.map { if (it == focus) it.copy(hidden = true) else it })))
    }

    @Test fun mismatchesFailBeforeCreatingAnySlideInTheLibrary() {
        val focus = ProfilePage("card", "Name", cards = listOf(1), zone = "M", chapters = listOf("c"), topic = "s")
        val good = plan(focus)
        assertFailsWith<IllegalArgumentException> { data.compile(good.copy(deckId = "x"), "p", 0) }
        assertFailsWith<IllegalArgumentException> { data.compile(good.copy(complete = true), "p", 0) }
        assertFailsWith<IllegalArgumentException> { data.compile(good.copy(chapters = mapOf("c" to "changed")), "p", 0) }
        assertFailsWith<IllegalArgumentException> { data.compile(good.copy(listStamp = "changed"), "p", 0) }
        listOf(focus.copy(zone = "S"), focus.copy(cards = listOf(123)), focus.copy(chapters = listOf("other")),
            focus.copy(topic = "other"), focus.copy(layout = "invented"), focus.copy(layout = "picture", image = "../foo.jpg"),
            focus.copy(layout = "side", cards = listOf(2, 2), zone = "", points = listOf(ProfilePoint("", card = 1), ProfilePoint("", card = 1))),
        ).forEach { bad ->
            val e = assertFailsWith<IllegalArgumentException> { data.compile(plan(focus, bad), "p", 0) }
            assertTrue("Slide 2." in e.message.orEmpty())
        }
    }

    @Test fun rawOutlineIsStrictAndPlainTextStaysText() {
        val recipe = plan(ProfilePage("cover", "Title", body = "<script>alert(1)</script>"))
        val encoded = ProfilePlan.write(recipe)
        assertFailsWith<IllegalArgumentException> { ProfilePlan.read(encoded.replace("neue-profile/1", "other")) }
        assertFailsWith<IllegalArgumentException> { ProfilePlan.read(encoded.replace("\"theme\"", "\"them\"")) }
        assertEquals(recipe, ProfilePlan.read("\uFEFF$encoded"))
    }

    @Test fun cannonsUsesTwoRealXyzAndAFusionWithSeparateReveals() {
        val problem = ProfilePage("cannons", "One Level 8", total = 12, target = 8, reveal = true)
        val p = data.compile(plan(problem), "p", 0)
        val s = p.slides.single()
        assertEquals(listOf(4, 5, 6), s.elements.flatMap { it.cards })
        assertEquals(4, CompiledShow(p).builds.single().count)
        assertTrue(s.elements.any { it.plainText == "12 − 8 = 4" })
        assertTrue(s.elements.any { it.plainText == "8 − 4 = 4" })
        val doubles = data.compile(plan(problem.copy(total = 14, target = 9)), "p", 0)
        assertEquals(listOf(7, 7, 6), doubles.slides.single().elements.flatMap { it.cards })
        assertFailsWith<IllegalArgumentException> { data.compile(plan(problem.copy(total = 11)), "p", 0) }
        val missing = ProfileInputs(deck.copy(extra = listOf(4, 6)), guide, ::card)
        assertFailsWith<IllegalArgumentException> { missing.compile(plan(problem), "p", 0) }
        assertTrue(ProfileReview.check(p, missing).any { "cannot pay" in it.message })
    }

    @Test fun everyLayoutAvoidsTheCameraAtEveryPreset() {
        val points = (1..4).map { ProfilePoint("P$it", "A line", card = it) }
        val pages = listOf(
            ProfilePage("cover", "Deck", image = "cover.jpg"),
            ProfilePage("index", "Topics", points = points + points.take(2)),
            ProfilePage("sequence", "Choices", points = points),
            ProfilePage("metric", "Price", metric = "20%", cards = listOf(1, 2)),
            ProfilePage("card", zone = "S", cards = listOf(2)),
            ProfilePage("row", "Hand", cards = listOf(1, 2, 3)),
            ProfilePage("spread", "In one view", zone = "M"),
            ProfilePage("picture", "Book", image = "cover.jpg"),
            ProfilePage("cannons", "Cannons", total = 12, target = 8),
            ProfilePage("side", "Bring in", cards = listOf(8), points = listOf(ProfilePoint("", card = 1))),
        )
        assertEquals(EditorialSlides.layouts, pages.map { it.layout }.toSet())
        for (where in WebcamZone.PRESETS - WebcamZone.CUSTOM + ProfileInputs.OFF) {
            val p = data.compile(plan(*pages.toTypedArray()).copy(camera = where), "p", 0, mapOf("cover.jpg" to "a.jpg"))
            val compiled = CompiledShow(p)
            for ((i, s) in p.slides.withIndex()) {
                val cam = compiled.zone(i)
                for (e in s.elements) {
                    val b = Geometry.box(e, compiled.stage(i))
                    assertTrue(b.x >= -0.01 && b.y >= -0.01 && b.right <= 1920.01 && b.bottom <= 1080.01, "$where $i ${e.name}")
                    assertFalse(cam?.intersects(b) == true, "$where $i ${e.name}")
                }
            }
        }
    }

    @Test fun changesToSideAndGuideSurfaceWithoutAlteringAnExistingTalk() {
        val p = data.compile(GuideProfile.outline(data, "Profile"), "p", 0)
        val saved = PresentCodec.encode(p)
        val fresh = ProfileInputs(deck.copy(side = listOf(8)), guide.copy(chapters = listOf(guide.chapters.single().copy(summary = "Changed"))), ::card)
        val notes = ProfileReview.check(p, fresh)
        assertTrue(notes.any { "Side Deck" in it.message })
        assertNotNull(notes.firstOrNull { "updated guide" in it.message }?.slide)
        assertNotEquals(fresh.listStamp, data.listStamp)
        assertEquals(data.listStamp, deck.copy(main = deck.main.reversed()).profileStamp())
        assertEquals(saved, PresentCodec.encode(p))
    }
}
