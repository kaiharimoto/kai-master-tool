package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.record.Chapters
import com.kaiharimoto.mastertool.core.present.ai.PresentWriter
import com.kaiharimoto.mastertool.core.present.record.TakeEvent
import com.kaiharimoto.mastertool.core.present.stage.DeckStage
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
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

    @Test fun savedSetOrderExpandsCopiesAndKeepsUnlistedCards() {
        val d = deck.copy(main = listOf(2, 1, 1, 3, 2, 8, 8), fitted = listOf(8, 3, 3, 42))
        val inputs = ProfileInputs(d, guide, ::card)
        val expected = listOf(3, 1, 1, 8, 8, 2, 2)
        assertEquals(expected, GuideProfile.readingOrder(d, "M"))
        assertEquals(expected, GuideProfile.readingOrder(d.copy(arrangement = "SEPARATE"), "M"))
        assertEquals(d.main, GuideProfile.readingOrder(d.copy(arrangement = "AS_IS"), "M"))
        assertEquals(d.extra, GuideProfile.readingOrder(d, "E"))
        assertEquals(d.side, GuideProfile.readingOrder(d, "S"))
        val plain = d.copy(groups = emptyList(), fitted = emptyList(), main = listOf(1, 2, 1))
        assertEquals(plain.main, GuideProfile.readingOrder(plain, "M"))
        val p = inputs.compile(GuideProfile.outline(inputs, "My groups"), "p", 1)
        val cards = p.slides.drop(1).first().elements.flatMap { it.cards }
        assertEquals(expected, cards)
        assertEquals(expected.distinct(), p.slides.mapNotNull { it.source?.takeIf { s -> s.zone == "M" }?.focus })
        assertEquals(d.main, p.deck?.main)
    }

    @Test fun groupsAndRatiosComeFromTheThreeSavedPilesNotGuideCopy() {
        val outline = GuideProfile.outline(data, "Talk", chapterIds = listOf("c"))
        val p = data.compile(ProfilePlan.read(ProfilePlan.write(outline)), "p", 12)
        assertEquals(9, p.slides.count { it.source?.focus != null })
        assertEquals(2, p.slides.count { it.source?.focus == 2 })
        val focus = p.slides.first { it.source?.focus == 1 }
        assertEquals(2, focus.source?.copies)
        assertEquals("2", focus.elements.single { it.name == "Copies" }.plainText)
        assertEquals("Hold it for the second search.", focus.notes)
        assertTrue(focus.elements.none { it.plainText == focus.notes })
        assertTrue(ProfileReview.check(p, data).any { "different copy count" in it.message })
        assertEquals("", p.slides.first { it.source?.focus == 8 }.notes)
        assertTrue(ProfileReview.uncovered(p).isEmpty())
        assertEquals("The hand starts with Card 1.", p.slides.last().notes)
        val encoded = PresentCodec.encode(p)
        assertFalse("Not for export" in encoded)
        assertEquals(p, PresentCodec.decode(encoded))
        assertTrue(ProfileReview.check(p, data).any { it.message.startsWith("No speaker") })
        assertEquals(listOf("M" to 1), ProfileReview.uncovered(p.copy(slides = p.slides.map { if (it == focus) it.copy(hidden = true) else it })))
    }

    @Test fun choicesStayPrivateUntilAnsweredAndRespectPileAndUserFormatting() {
        val p = data.compile(GuideProfile.outline(data, "Talk"), "p", 1)
        val choices = ProfileReasons.choices(p)
        val a = choices.first { it.id == 2 && it.zone == "M" }
        val b = choices.first { it.id == 2 && it.zone == "S" }
        assertNotEquals(a.question, b.question)
        assertTrue(a.empty && b.empty)
        assertFalse(PresentCodec.encode(p).contains(a.question))
        val answer = "The set card can cover a second push."
        val updated = ProfileReasons.answer(a.slide, answer, "Private card choice")
        val e = updated.elements.single { it.name == "Explanation" }
        assertEquals(answer, e.plainText)
        assertEquals(e.id, a.field?.id)
        assertEquals("Private card choice", updated.notes)
        assertEquals(updated, ProfileReasons.answer(updated, answer, updated.notes))
        assertEquals(updated.source?.factsStamp, updated.elements.profileFacts("card"))
        val locked = updated.copy(elements = updated.elements.map { if (it.id == e.id) it.copy(locked = true) else it })
        assertFailsWith<IllegalArgumentException> { ProfileReasons.answer(locked, "replace", "No") }
        assertEquals("Allowed", ProfileReasons.answer(locked, answer, "Allowed").notes)
        val hidden = p.copy(slides = p.slides.map { if (it.id == b.slide.id) it.copy(hidden = true) else it })
        assertEquals(choices - b, ProfileReasons.choices(hidden))

        val ctx = PresentWriter.Context(card = { null })
        val op = Json.parseToJsonElement("""{"action":"edit_slide","slide":"${a.slide.id}","notes":"Private card choice","slots":{"body":"$answer"}}""").jsonObject
        val result = PresentWriter.apply(p, listOf(op), ctx)
        assertTrue(result.ok, result.lines.toString())
        assertEquals(updated, result.presentation.slides[a.index])
        assertEquals(b.slide, result.presentation.slides[b.index])
        val lockedP = p.copy(slides = p.slides.map { if (it.id == locked.id) locked else it })
        val bad = Json.parseToJsonElement("""{"action":"edit_slide","slide":"${a.slide.id}","slots":{"body":"replace"}}""").jsonObject
        assertFalse(PresentWriter.apply(lockedP, listOf(bad), ctx).ok)
    }

    @Test fun shorthandIsLocalToTheGuideAndCannotDisguiseAnotherPrint() {
        val aliases = mapOf("A" to "Card 1", "Card 1" to "Card 3", "b" to "Card 2", "B" to "Card 3")
        val source = ProfileInputs(deck, guide.copy(cardAliases = aliases), ::card)
        val pages = GuideProfile.outline(source, "Profile").pages
        assertEquals(listOf("A", "Card 3"), pages.first { it.title == "Starters" }.points.map { it.title })
        assertEquals("Card 1", pages.first { it.layout == "card" }.title)
    }

    @Test fun groupExplanationsAreExactCitedAndUnambiguous() {
        fun outline(vararg blocks: Block): List<ProfilePage> {
            val book = guide.copy(chapters = listOf(guide.chapters.single().copy(
                sections = listOf(GuideBook.Section("s", "My list", blocks.toList())))))
            return GuideProfile.outline(ProfileInputs(deck, book, ::card), "Deck").pages
        }
        val note = Block.Cells(captions = mapOf("Starters" to "Keep [[Card 1]] in hand.", "Side Deck" to "For the mirror."))
        val pages = outline(note, Block.CardNotes(listOf(ReaderGuide.RoleCard("Card 1", "I want three.", 3))))
        val group = pages.first { it.title == "Starters" }
        assertEquals("Keep Card 1 in hand.", group.body)
        assertEquals("s", group.topic)
        assertEquals(listOf("c"), group.chapters)
        assertTrue(group.notes.contains("2 × Card 1"))
        assertEquals("For the mirror.", pages.first { it.zone == "S" && it.layout == "group" }.body)
        assertTrue(pages.none { "I want three." in it.body })
        assertEquals("I want three.", pages.first { it.layout == "card" && it.cards == listOf(1) }.notes)
        val other = note.copy(captions = mapOf("Starters" to "Discard it."))
        assertEquals("3 cards", outline(note, other).first { it.title == "Starters" }.body)
    }

    @Test fun indexKeepsSeparateJobsForOneCardAndRefusesAmbiguity() {
        fun part(name: String, id: String, quote: String) = GuideBook.Section(id, name, listOf(
            Block.CardNotes(listOf(ReaderGuide.RoleCard("Card 2", quote, 1))),
        ))
        val primary = part("Monsters", "m", "This copy starts the turn.")
        val second = part("Side Deck", "s", "My second copy is for the mirror.")
        fun pages(vararg sections: GuideBook.Section): Map<String, ProfilePage> {
            val index = guide.copy(chapters = listOf(guide.chapters.single().copy(sections = sections.toList())))
            return GuideProfile.outline(ProfileInputs(deck, index, ::card), "Profile").pages
                .filter { it.layout == "card" && it.cards == listOf(2) }.associateBy { it.zone }
        }
        for (pages in listOf(pages(primary, second), pages(second, primary))) {
            assertEquals("This copy starts the turn.", pages.getValue("M").body)
            assertEquals("My second copy is for the mirror.", pages.getValue("S").notes)
        }
        assertTrue(pages(primary).values.all { it.notes.isEmpty() })
        assertEquals("", pages(second).getValue("M").body)
        assertEquals("My second copy is for the mirror.", pages(second).getValue("S").body)
    }

    /** B158: the roles' note is the Main Deck's by default, and says nothing of whose an unheaded chapter's note is. */
    @Test fun aRolesNoteNeverHandsAChaptersToTheSideDeck() {
        fun card(quote: String) = ReaderGuide.RoleCard("Card 2", quote, 1)
        fun pages(section: String): Map<String, ProfilePage> {
            val part = GuideBook.Section("m", section, listOf(Block.CardNotes(listOf(card("It starts the turn.")))))
            val book = guide.copy(
                roles = listOf(ReaderGuide.Role("Starters", listOf(card("One of three starters.")))),
                chapters = listOf(guide.chapters.single().copy(sections = listOf(part))),
            )
            return GuideProfile.outline(ProfileInputs(deck, book, ::card), "Profile").pages
                .filter { it.layout == "card" && it.cards == listOf(2) }.associateBy { it.zone }
        }
        val unheaded = pages("Monsters")
        assertEquals("One of three starters.", unheaded.getValue("M").body)
        assertTrue("It starts the turn." !in unheaded.getValue("S").body + unheaded.getValue("S").notes)
        // B159: "side" is the Side Deck where it is the heading, or beside a word that makes it one.
        for (plain in listOf("Side by side", "Which side to choose", "The other side")) {
            assertTrue("It starts the turn." !in pages(plain).getValue("S").let { it.body + it.notes }, plain)
        }
        for (pile in listOf("Side", "The Side", "Side Deck", "Side-deck cards", "Sideboard", "Siding", "Side plan", "Side in")) {
            assertTrue("It starts the turn." in pages(pile).getValue("S").let { it.body + it.notes }, pile)
        }
    }

    @Test fun anOutlineNeverSilentlyDiscardsAnAudienceField() {
        val row = ProfilePage("row", "Cards", cards = listOf(1))
        listOf(
            row.copy(metric = "52%"), row.copy(points = listOf(ProfilePoint("One"))), row.copy(reveal = true),
            row.copy(layout = "cover", cards = listOf(1, 2, 3, 4)), row.copy(layout = "cover", image = "art.jpg"),
            row.copy(layout = "link", cards = emptyList(), address = "http://example.org"),
            row.copy(layout = "group", zone = "M", cards = listOf(1, 1)),
            row.copy(layout = "cannons", total = 12, target = 8),
            row.copy(layout = "side", cards = listOf(8), points = listOf(ProfilePoint("unshown", card = 1))),
        ).forEach { bad -> assertFailsWith<IllegalArgumentException> { data.checkPage(bad) } }
    }

    @Test fun aNewCitationDoesNotMarkAnOldOneAsReviewed() {
        val page = ProfilePage("row", "Source", cards = listOf(1), chapters = listOf("c"))
        val original = data.compile(plan(page, page), "p", 0)
        val changed = ProfileInputs(deck, guide.copy(chapters = listOf(guide.chapters.single().copy(summary = "New"))), ::card)
        val newSlide = changed.compile(plan(page), "s", 1).slides.single()
        val combined = original.copy(slides = original.slides + newSlide, profile = changed.origin(false))
        assertEquals(listOf(0, 1), ProfileReview.check(combined, changed)
            .filter { "updated guide" in it.message }.map { it.slide })
    }

    @Test fun aBriefIncludesOnlyPublicGuideAndDeckDataAndUsesTheSameImportRules() {
        val deckPlan = GuideProfile.outline(data, "New talk", chapterIds = listOf("c"))
        val brief = ProfileBrief.prepare(data, deckPlan)
        assertTrue("Hold it for the second search" in brief)
        assertFalse("Not for export" in brief)
        val inner = Json.parseToJsonElement(brief).jsonObject.getValue("startingPlan").toString()
        val again = ProfilePlan.read(inner)
        assertEquals(deckPlan, again)
        again.requireEvidence()
        assertFailsWith<IllegalArgumentException> { again.copy(chapters = emptyMap()).requireEvidence() }
        assertFailsWith<IllegalArgumentException> { again.copy(listStamp = "").requireEvidence() }
        val talk = data.compile(again, "my", 1)
        val hidden = talk.slides.last().copy(id = "hidden", notes = "Do not speak", hidden = true)
        val script = ProfileBrief.cues(talk.copy(slides = talk.slides + hidden))
        assertTrue("The hand starts with Card 1." in script)
        assertFalse("Do not speak" in script)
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

    @Test fun pictureDetailsStayInSourceCoordinatesAndSurviveTheTravelCodec() {
        val crop = listOf(.31f, .24f, .82f, .7f)
        val page = ProfilePage("picture", "Search", image = "chapter.png", crop = crop, reveal = true)
        val doc = data.compile(plan(page), "p", 0, mapOf("chapter.png" to "chapter.png"))
        val s = requireNotNull(PresentCodec.decode(PresentCodec.encode(doc))).slides.single()
        val base = s.elements.first { it.type == Element.IMAGE }
        val pair = assertNotNull(PictureDetail.pair(s, base))
        assertEquals(setOf("chapter.png"), doc.pictureNames())
        assertEquals(crop, pair.last.crop)
        val cues = com.kaiharimoto.mastertool.core.present.play.Builds.compile(s)
        assertEquals(2, cues.count)
        fun visible(step: Int) = s.elements.filter {
            it.type == Element.IMAGE && com.kaiharimoto.mastertool.core.present.play.Builds.state(cues, it, step, 1000).visible
        }
        assertEquals(listOf(base), visible(0))
        assertEquals(listOf(pair.last), visible(1))
        val off = PictureDetail.reframe(s, pair.last.id, emptyList(), false)
        assertEquals(emptyList(), off.elements.single { it.type == Element.IMAGE }.crop)
        for (bad in listOf(emptyList(), listOf(.5f, 0f, .2f, 1f), listOf(-1f, 0f, 1f, 1f), listOf(Float.NaN, 0f, 1f, 1f))) {
            assertFailsWith<IllegalArgumentException> { data.checkPage(page.copy(crop = bad)) }
        }
        assertFailsWith<IllegalArgumentException> { data.checkPage(ProfilePage("cover", "No", crop = crop)) }
    }

    @Test fun resolutionDistinguishesTheEarlierRankFromTheFreshThree() {
        val round = ProfilePage("resolution", "Returns", total = 12, target = 8, reveal = true)
        val second = round.copy(total = 14, prior = PriorCannons(12, 8))
        val talk = data.compile(plan(round, second), "p", 0)
        val (a, b) = talk.slides
        assertEquals(listOf(4, 5, 6), a.elements.flatMap { it.cards })
        assertEquals(listOf(7, 7, 6, 5), b.elements.flatMap { it.cards })
        fun Slide.returns() = elements.filter { it.name == "Destination" }.map { it.plainText == "Back to Extra Deck" }
        assertEquals(listOf(true, false, true), a.returns())
        assertEquals(listOf(false, false, true, true), b.returns())
        assertEquals(2, CompiledShow(talk).builds.first().count)
        assertFailsWith<IllegalArgumentException> { data.compile(plan(second.copy(prior = null)), "p", 0) }
    }

    @Test fun secondCannonsNeedsAPriorMatchAndThreeFreshCards() {
        val example = data.example(14, 8, PriorCannons(12, 8))!!
        assertEquals(4, example.returnRank)
        assertEquals(5, example.spare)
        assertEquals(listOf(7, 7), example.pair)
        assertEquals(6, example.fusion)
        assertEquals(null, data.example(14, 8))
        assertEquals(null, data.example(14, 8, PriorCannons(9, 5)))
        assertEquals(null, data.example(12, 8, PriorCannons(12, 8)))
        val extraCopy = ProfileInputs(deck.copy(extra = deck.extra + 5), guide, ::card)
        assertEquals(listOf(4, 5), extraCopy.example(12, 8, PriorCannons(12, 8))!!.pair)
        val p = data.compile(plan(ProfilePage("cannons", "Second", total = 14, target = 8,
            prior = PriorCannons(12, 8), reveal = true)), "s", 0)
        assertEquals(listOf(5, 7, 7, 6), p.slides.single().elements.flatMap { it.cards })
        assertEquals(3, CompiledShow(p).builds.single().count)
        assertFalse(ProfileReview.check(p, data).any { "cannot pay" in it.message })
    }

    @Test fun openingPairsComeFromTheEntireMainDeck() {
        val full = ProfileInputs(deck.copy(main = List(3) { 1 } + List(3) { 2 } + List(3) { 3 } + List(31) { 4 }), guide, ::card)
        assertEquals("9.8%", full.openingPair(listOf(1, 2), 5).percent)
        assertEquals("17.3%", full.openingPair(listOf(1, 2, 3), 5).percent)
        assertFailsWith<IllegalArgumentException> { full.openingPair(listOf(1, 1), 5) }
        assertFailsWith<IllegalArgumentException> { full.openingPair(listOf(1, 5), 5) }
        val p = full.compile(plan(ProfilePage("pair", "Find both", zone = "M", cards = listOf(1, 2, 3))), "s", 0)
        assertEquals("17.3%", p.slides.single().elements.single { it.name == "Figure" }.plainText)
    }

    @Test fun everyLayoutAvoidsTheCameraAtEveryPreset() {
        val points = (1..4).map { ProfilePoint("P$it", "A line", card = it) }
        val pages = listOf(
            ProfilePage("cover", "Deck", image = "cover.jpg", companion = "cover.jpg", emblem = "cover.jpg"),
            ProfilePage("group", "Starters", cards = listOf(1, 2), zone = "M"),
            ProfilePage("link", "Read", address = "https://example.com/"),
            ProfilePage("link", "Read", address = "https://example.com/", image = "cover.jpg"),
            ProfilePage("index", "Topics", points = points + points.take(2)),
            ProfilePage("index", "Four topics", points = points.map { it.copy(card = null) }),
            ProfilePage("slot", zone = "E", cards = listOf(4), total = 12, target = 8),
            ProfilePage("totals", "Totals", target = 8),
            ProfilePage("sequence", "Choices", points = points),
            ProfilePage("metric", "Price", metric = "20%", cards = listOf(1, 2)),
            ProfilePage("pair", "Any partner", zone = "M", cards = listOf(1, 2, 3)),
            ProfilePage("resolution", "Returns", total = 12, target = 8),
            ProfilePage("resolution", "Earlier Rank", total = 14, target = 8, prior = PriorCannons(12, 8)),
            ProfilePage("cannons", "Second", total = 14, target = 8, prior = PriorCannons(12, 8)),
            ProfilePage("card", zone = "S", cards = listOf(2), partner = 3),
            ProfilePage("row", "Hand", cards = listOf(1, 2, 3)),
            ProfilePage("spread", "In one view", zone = "M"),
            ProfilePage("picture", "Book", image = "cover.jpg"),
            ProfilePage("cannons", "Cannons", total = 12, target = 8),
            ProfilePage("side", "Bring in", cards = listOf(8), points = listOf(ProfilePoint("", card = 1))),
        )
        assertEquals(EditorialSlides.layouts, pages.map { it.layout }.toSet())
        val full = ProfileInputs(deck.copy(main = deck.main + List(36) { 3 }), guide, ::card)
        for (where in WebcamZone.PRESETS - WebcamZone.CUSTOM + ProfileInputs.OFF) {
            val p = full.compile(plan(*pages.toTypedArray()).copy(camera = where), "p", 0, mapOf("cover.jpg" to "a.jpg"))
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

    @Test fun aSlotShowsTheSelectedPrintAndTheTotalsKeepARealGap() {
        val e = listOf(4, 5, 6, 7, 7, 9, 10, 10, 11)
        val pool = ProfileInputs(deck.copy(extra = e), guide) { id ->
            card(id) ?: Card(CardId(id), "Print $id", "Monster",
                if (id == 10) "xyz" else "fusion", level = if (id == 10) 7 else if (id == 9) 1 else 4)
        }
        val table = ProfilePage("totals", "Numbers", target = 8)
        val slot = ProfilePage("slot", cards = listOf(11), zone = "E", total = 12, target = 8)
        val compiled = pool.compile(plan(table, slot), "p", 0)
        val elements = compiled.slides.first().elements
        assertEquals(listOf("12", "13", "14", "15"), elements.filter { it.name == "Count" }.map { it.plainText })
        assertTrue(elements.any { it.plainText == "No Rank 6 pair" })
        assertEquals(listOf(11, 4, 5, 11), compiled.slides.last().elements.flatMap { it.cards })
        assertEquals(11, compiled.slides.last().source?.focus)
        assertFailsWith<IllegalArgumentException> { pool.make(slot.copy(cards = listOf(10)), WebcamZone()) }
        assertFailsWith<IllegalArgumentException> { pool.make(table.copy(target = 2), WebcamZone()) }
        val source = plan(slot.copy(section = "Extra"), table.copy(section = "Extra"))
        assertEquals(listOf("Extra", null), pool.compile(source, "p", 0).slides.map { it.section })
    }

    @Test fun notesFollowTheRevealAndRemainReadableAfterReordering() {
        val cue = "On arrival.\r\n\r\nA second paragraph.\r\n ---  \r\nAfter the click."
        val first = ProfilePage("row", title = "One decision", body = "Answer", notes = cue, cards = listOf(1), reveal = true)
        val p = data.compile(plan(first), "p", 0)
        val show = CompiledShow(p)
        val cues = show.cues.single()
        assertTrue(cues.split)
        assertEquals("On arrival.\n\nA second paragraph.", cues.at(0))
        assertEquals("After the click.", cues.at(1))
        assertTrue("Click 1\nAfter the click." in ProfileBrief.cues(p))
        val rebuilt = data.compile(plan(first.copy(reveal = false)), "p", 0)
        assertTrue(ProfileReview.check(rebuilt, data).any { "2 cues" in it.message })
        assertEquals(cue, CompiledShow(rebuilt).cues.single().at(0))
        assertEquals("one---two", SpeakerCues.forSlide(Slide("a", notes = "one---two"), 3).at(2))
    }

    @Test fun wholeDeckGoesToTheRightCopyAndChaptersRespectAuthoredSections() {
        fun entry(name: String, chapter: String = "", zone: String = "M") =
            ProfilePage("card", title = name, cards = listOf(2), section = chapter, zone = zone)
        val source = plan(entry("First", "Main Deck"), entry("Middle"), entry("Side", "Side Deck", "S"),
            entry("Fourth"), entry("Last", "Closing"))
        val p = data.compile(source, "p", 0)
        val show = CompiledShow(p)
        assertEquals(listOf(0, 2, 4), show.sectionStarts)
        assertEquals(0, show.slideFor(DeckStage.key("M", 2, 0)))
        assertEquals(2, show.slideFor(DeckStage.key("S", 2, 0)))
        val events = (0..4).map { TakeEvent(it * 15000L, TakeEvent.GO, it) }
        assertEquals("0:00 Main Deck\n0:30 Side Deck\n1:00 Closing", Chapters.text(Chapters.of(p, events, 80_000)))
    }

    @Test fun handEditsToAComputedEquationGetFlaggedButSpeakerOrHeadlineEditsDoNot() {
        val p = data.compile(plan(ProfilePage("cannons", title = "Twelve", total = 12, target = 8)), "p", 0)
        val original = p.slides.single()
        fun replace(name: String) = p.copy(slides = listOf(original.copy(notes = "Check this", elements = original.elements.map {
            if (it.name == name) it.copy(paras = listOf(Para.of("13", RunStyle()))) else it
        })))
        assertTrue(ProfileReview.check(replace("Banish"), data).any { "generated value" in it.message })
        assertFalse(ProfileReview.check(replace("Title"), data).any { "generated value" in it.message })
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
