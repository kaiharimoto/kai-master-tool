package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class BookWriterTest {
    private val names = listOf("Arianna the Labrynth Servant", "Welcome Labrynth", "Lady Labrynth of the Silver Castle", "Ash Blossom & Joyous Spring")
    private val ctx = BookWriter.Context(
        known = { n -> names.firstOrNull { it.equals(n.trim(), ignoreCase = true) } },
        deck = List(3) { "Arianna the Labrynth Servant" } + List(3) { "Welcome Labrynth" } + List(34) { "Lady Labrynth of the Silver Castle" },
        now = 1000L,
    )

    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    @Test fun methodologyIsPublicAndOnlyTheAuthorCanChangeIt() {
        val text = "Tested in December.\n\nhttps://example.org/data"
        val draft = GuideBook("A", methodology = text, writingStyle = "Private style")
        val saved = assertNotNull(GuideBook.read(GuideBook.write(draft)))
        val request = obj("""{"action":"set_front","methodology":"An invented endorsement"}""")
        val refused = ReaderGuideTool.run(saved, request, ctx)
        assertFalse(refused.ok)
        assertEquals(draft, refused.book)
        val front = BookWriter.setFront(saved, obj("""{"title":"B","reset_home":true}"""), ctx)
        assertTrue(front.ok, front.message)
        val planned = BookWriter.setOutline(front.book, listOf(obj("""{"title":"Lines"}"""))).book
        val chapter = obj("""{"title":"Lines","sections":[{"title":"Section","blocks":[{"type":"text","text":"Draw a card."}]}]}""")
        val updated = BookWriter.writeChapter(planned, chapter, ctx)
        assertTrue(updated.ok, updated.message)
        val shared = GuideBook.forExport(updated.book)
        assertEquals(text, shared.methodology)
        assertEquals("", shared.writingStyle)
    }

    @Test fun readerAppearanceIsLocalToItsBookAndSurvivesOtherEdits() {
        val first = GuideBook("A")
        val light = BookWriter.setFront(first, obj("""{"reader_theme":"light"}"""), ctx).book
        assertEquals("light", GuideBook.read(GuideBook.write(light))?.readerTheme)
        assertEquals("light", BookWriter.setFront(light, obj("""{"title":"B"}"""), ctx).book.readerTheme)
        assertFalse(BookWriter.setFront(light, obj("""{"reader_theme":"invalid"}"""), ctx).ok)
        assertEquals("", BookWriter.setFront(light, obj("""{"reader_theme":""}"""), ctx).book.readerTheme)
        assertEquals("", first.readerTheme)
    }

    @Test fun partsSurviveReorderingAndWritingAndOnlyStartOnce() {
        val outline = listOf("A", "B").map { obj("""{"title":"$it","part":"Learn & play"}""") }
        val book = BookWriter.setOutline(GuideBook("Guide"), outline).book
        val chapter = obj("""{"title":"B","sections":[{"title":"Section","blocks":[{"type":"text","text":"Draw a card."}]}]}""")
        val written = BookWriter.writeChapter(book, chapter, ctx)
        assertTrue(written.ok, written.message)
        val next = BookWriter.setOutline(written.book, listOf(obj("""{"title":"B"}"""), obj("""{"title":"A"}"""))).book
        assertTrue(next.chapters.first().written)
        assertEquals(listOf("Learn & play", "Learn & play"), next.chapters.map { it.part })
        val html = com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml.render(next, null)
        assertEquals(1, html.split("Learn &amp; play").size - 1)
        assertTrue("Part — Learn & play" in BookWriter.outline(next))
        val clear = BookWriter.setOutline(next, listOf(obj("""{"title":"B","part":""}"""))).book
        assertEquals("", clear.chapters.first().part)
    }

    /** B893: one chapter given another's title was written over that other, and an outline that did it dropped the other. */
    @Test
    fun aChapterGivenAnothersTitleNeverTakesItsPlace() {
        fun words(id: String, title: String, text: String) = obj("""{"id":"$id","title":"$title","sections":[{"title":"S","blocks":[{"type":"text","text":"$text"}]}]}""")
        var book = GuideBook("Guide")
        for ((id, title, text) in listOf(Triple("a", "First", "The first words."), Triple("b", "Second", "The second words."))) {
            val r = BookWriter.writeChapter(book, words(id, title, text), ctx)
            assertTrue(r.ok, r.message)
            book = r.book
        }
        val taken = BookWriter.writeChapter(book, words("b", "first", "New words."), ctx)
        assertFalse(taken.ok, taken.message)
        assertTrue("First" in taken.message, taken.message)
        assertEquals(book, taken.book)
        // The base asked for is of the chapter it would replace, whose id it has.
        assertTrue("\"Second\"" in BookWriter.baseRefusal(book, words("b", "First", "x"), null).orEmpty())
        // A new title of its own is a new title.
        val renamed = BookWriter.writeChapter(book, words("b", "Third", "New words."), ctx)
        assertTrue(renamed.ok, renamed.message)
        assertEquals(listOf("First", "Third"), renamed.book.chapters.map { it.title })
        // An outline that gives one the other's title drops neither.
        val outlined = BookWriter.setOutline(book, listOf(obj("""{"id":"b","title":"First"}"""))).book
        assertEquals(listOf("The second words.", "The first words."), outlined.chapters.map { (it.sections.single().blocks.single() as Block.Text).text })
    }

    @Test
    fun aChaptersTitleIsNeverAnothersIdAndARemovalAsksByIdFirst() {
        fun words(id: String, title: String, text: String) = obj("""{"id":"$id","title":"$title","sections":[{"title":"S","blocks":[{"type":"text","text":"$text"}]}]}""")
        val book = GuideBook.read("""{"title":"T","chapters":[${words("a", "First", "One.")},${words("lines", "What wins", "Two.")}]}""")!!
        for (title in listOf("Lines", " lines ", "what wins ")) {
            for (r in listOf(BookWriter.writeChapter(book, words("a", title, "One."), ctx), BookWriter.reviseProse(book, words("a", title, "One."), ctx), BookWriter.writeChapter(book, words("", "Lines", "New."), ctx))) {
                assertFalse(r.ok, r.message)
                assertTrue("What wins" in r.message, r.message)
                assertEquals(book, r.book)
            }
        }
        // A title is kept without the room round it, and found so.
        assertEquals("Third", BookWriter.writeChapter(book, words("a", " Third ", "One."), ctx).book.chapters[0].title)
        assertEquals("Third", BookWriter.reviseProse(book, words("a", " Third ", "One."), ctx).book.chapters[0].title)
        assertEquals(listOf("a", "lines"), BookWriter.writeChapter(book, words("", "First ", "New."), ctx).book.chapters.map { it.id })
        // A book that has such a title already: the one with the id goes, not the one before it with the title.
        val made = book.copy(chapters = book.chapters.map { if (it.id == "a") it.copy(title = "Lines") else it })
        assertEquals(listOf("a"), BookWriter.removeChapter(made, "lines").book.chapters.map { it.id })
        // And two of one title already: each may be written and revised under the title it has.
        val twins = book.copy(chapters = book.chapters.map { it.copy(title = "First") })
        val second = BookWriter.writeChapter(twins, words("lines", "First", "New words. More."), ctx)
        assertTrue(second.ok, second.message)
        assertEquals("One.", (second.book.chapters[0].sections.single().blocks.single() as Block.Text).text)
        val revised = BookWriter.reviseProse(twins, words("lines", "First", "Two, then."), ctx)
        assertTrue(revised.ok, revised.message)
        assertEquals("Two, then.", (revised.book.chapters[1].sections.single().blocks.single() as Block.Text).text)
    }

    @Test
    fun guideLabelsBelongToTheReaderAndNeverChangeTheStoredKinds() {
        val kinds = mapOf(
            "tip" to "Tip", "misplay" to "Common misplay", "choke" to "Choke point",
            "ruling" to "Ruling", "note" to "Note", " NOTE " to "Note", "warning" to "Warning",
            "warn" to "Not ready", "GY ruling" to "GY ruling", "eXceed" to "eXceed", "  " to "",
        )
        val blocks = kinds.keys.joinToString { """{"type":"callout","kind":"$it","text":"Wait."}""" }
        val request = obj("""{"action":"write_chapter","chapter":{"title":"Plan","sections":[{"title":"Labels","blocks":[$blocks]}]}}""")
        val result = ReaderGuideTool.run(GuideBook("Labels"), request, ctx)
        assertTrue(result.ok, result.message)
        val raw = GuideBook.write(result.book)
        assertFalse("kindLabel" in raw)
        val saved = assertNotNull(GuideBook.read(raw))
        val callouts = saved.chapters.single().sections.single().blocks.map { it as Block.Callout }
        assertEquals(kinds.keys.toList(), callouts.map { it.kind })
        assertEquals(kinds.values.toList(), callouts.map { it.kindLabel })
        val claims = Block.Claim.KINDS.map { Block.Claim("A claim.", kind = it) }
        assertEquals(listOf("Thesis", "Strength", "Weakness"), claims.map { it.kindLabel })
    }

    @Test
    fun theOutlineComesFirstAndKeepsWrittenChapters() {
        val r = BookWriter.setOutline(GuideBook("Labrynth"), listOf(obj("""{"title":"Lessons","summary":"What decides games"}"""), obj("""{"title":"Lines"}""")))
        assertTrue(r.ok)
        assertEquals(listOf("lessons", "lines"), r.book.chapters.map { it.id })
        assertTrue(r.book.chapters.none { it.written })

        val written = BookWriter.writeChapter(r.book, obj("""{"title":"Lines","sections":[{"title":"One card","blocks":[{"type":"text","text":"Summon [[arianna the labrynth servant]]."}]}]}"""), ctx)
        assertTrue(written.ok, written.message)
        // A new outline without the written chapter keeps it at the end, never drops it.
        val again = BookWriter.setOutline(written.book, listOf(obj("""{"title":"Matchups"}""")))
        assertEquals(listOf("Matchups", "Lines"), again.book.chapters.map { it.title })
        assertTrue(again.book.chapters.last().written)
    }

    @Test
    fun aChapterIsCheckedBeforeItIsKept() {
        val book = GuideBook("Labrynth")
        val bad = BookWriter.writeChapter(
            book,
            obj("""{"title":"Lines","sections":[{"title":"Broken","blocks":[{"type":"line","line":{"name":"L","steps":[{"card":"","action":"x"}]}},{"type":"lesson","maxim":"m","card":"Not A Card"}]}]}"""),
            ctx,
        )
        assertFalse(bad.ok)
        assertTrue("names no card" in bad.message, bad.message)
        assertTrue("Not A Card" in bad.message, bad.message)
        assertEquals(book, bad.book)

        val shape = BookWriter.writeChapter(book, obj("""{"title":"X","sections":[{"title":"Y","blocks":[{"type":"poem","text":"?"}]}]}"""), ctx)
        assertFalse(shape.ok)
        assertTrue("\"type\"" in shape.message, shape.message)
    }

    @Test
    fun namesAreWrittenAsPrintedAndRewritesReplace() {
        val first = BookWriter.writeChapter(
            GuideBook("Labrynth"),
            obj("""{"title":"Lessons","sections":[{"title":"Open Welcome","blocks":[{"type":"lesson","maxim":"Open Welcome","card":"welcome labrynth","number":"74%"}]}]}"""),
            ctx,
        )
        assertTrue(first.ok, first.message)
        val lesson = first.book.chapters.single().sections.single().blocks.single() as Block.Lesson
        assertEquals("Welcome Labrynth", lesson.card)
        assertTrue(lesson.id.isNotBlank())

        val second = BookWriter.writeChapter(
            first.book,
            obj("""{"title":"lessons","sections":[{"title":"Two","blocks":[{"type":"text","text":"a"}]},{"title":"Three","blocks":[{"type":"text","text":"b"}]}]}"""),
            ctx,
        )
        assertEquals(1, second.book.chapters.size)
        assertEquals(2, second.book.chapters.single().sections.size)
        assertEquals(first.book.chapters.single().id, second.book.chapters.single().id)
    }

    @Test
    fun aConnectorCanReadSetAndUndoOnlyTheKeyTagline() {
        val before = BookSample.labrynth
        val request = obj("""{"action":"set_front","key_tagline":{"template":"custom","text":"Turn-zero access","value":"58.9%"}}""")
        val result = ReaderGuideTool.run(before, request, ctx)
        assertTrue(result.ok, result.message)
        assertEquals(before.copy(keyTagline = KeyTagline(template = KeyTagline.CUSTOM, text = "Turn-zero access", value = "58.9%"), updatedAt = ctx.now), result.book)
        assertTrue("58.9%" in BookWriter.outline(result.book))
        assertEquals(result.book.keyTagline, BookWriter.setFront(result.book, obj("""{"subtitle":"Update"}"""), ctx).book.keyTagline)
        val rejected = ReaderGuideTool.run(result.book, obj("""{"action":"set_front","title":"Other","key_tagline":{"template":"unrecognized"}}"""), ctx)
        assertFalse(rejected.ok)
        assertEquals(result.book, rejected.book)
        val oldJson = GuideBook.write(before)
        val newJson = GuideBook.write(result.book)
        val change = BookReview.changes(oldJson, newJson).single()
        val reverted = GuideBook.read(BookReview.revert(oldJson, newJson, change.entry, change.added))
        assertEquals(before.keyTagline, reverted?.keyTagline)
    }

    @Test
    fun theFrontSetsRolesAndTheFactsAreWorkedOut() {
        val front = BookWriter.setFront(
            GuideBook("Labrynth"),
            obj("""{"title":"Labrynth","big_idea":"Every trap is a card.","roles":[{"name":"Starters","cards":[{"card":"arianna the labrynth servant","copies":3},{"card":"Welcome Labrynth","copies":3}]},{"name":"Boss","cards":[{"card":"Lady Labrynth of the Silver Castle","copies":34}]}]}"""),
            ctx,
        )
        assertTrue(front.ok, front.message)
        assertEquals("Arianna the Labrynth Servant", front.book.roles.first().cards.first().card)
        val facts = BookWriter.facts(front.book, ctx)
        assertTrue("Deck: 40 cards" in facts, facts)
        // Six starters in forty: 1 − C(34,5)/C(40,5) ≈ 58%.
        assertTrue("58%" in facts, facts)

        val unknown = BookWriter.setFront(GuideBook("x"), obj("""{"roles":[{"name":"A","cards":[{"card":"Nope","copies":1}]}]}"""), ctx)
        assertFalse(unknown.ok)
    }

    @Test
    fun aReviewNamesWhatChangedAChapterAtATime() {
        val book = BookSample.labrynth.withIds()
        val before = GuideBook.write(book)
        val last = book.chapters.last()
        val changed = book.copy(chapters = book.chapters.dropLast(1) + last.copy(sections = last.sections.map { it.copy(title = it.title + " now") }))
        val (added, removed) = BookReview.diff(before, GuideBook.write(changed))
        assertEquals(1, added.size, added.toString())
        assertTrue(added.single().startsWith("Reworded: ${last.title}"), added.toString())
        assertTrue(removed.isEmpty(), removed.toString())
        assertEquals(Pair(emptyList(), emptyList()), BookReview.diff(before, before))

        // A block added is a rewrite, named by its section.
        val steps = last.sections.first().let { s -> s.copy(blocks = s.blocks + Block.Text("An added paragraph.", id = "added")) }
        val rewritten = book.copy(chapters = book.chapters.dropLast(1) + last.copy(sections = listOf(steps) + last.sections.drop(1)))
        val words = BookReview.diff(before, GuideBook.write(rewritten)).first.single()
        assertEquals("Rewritten: ${last.title} — ${steps.title}", words)
    }

    @Test
    fun anEntryUndoneTakesBackItsChapterAndNothingElse() {
        val book = BookSample.labrynth.withIds()
        val before = GuideBook.write(book)
        val first = book.chapters.first()
        val last = book.chapters.last()
        val fresh = GuideBook.Chapter(id = "fresh", title = "A new chapter", sections = last.sections.take(1))
        val run = book.copy(
            chapters = listOf(first.copy(summary = first.summary + " Reworded."), fresh) + book.chapters.drop(1).dropLast(1),
            bigIdea = "Another idea.",
        )
        val now = GuideBook.write(run)
        val (added, removed) = BookReview.diff(before, now)
        assertEquals(listOf(BookReview.FRONT, "Reworded: ${first.title}", "New: A new chapter"), added)
        assertEquals(listOf(last.title), removed)

        // Each entry alone: the new chapter goes, the rest of the run stays.
        val noFresh = GuideBook.read(BookReview.revert(before, now, "New: A new chapter", added = true))!!
        assertTrue(noFresh.chapters.none { it.id == "fresh" })
        assertEquals("Another idea.", noFresh.bigIdea)
        assertEquals(first.summary + " Reworded.", noFresh.chapters.first().summary)

        // The removed chapter comes back where it stood, after the one before it.
        val back = GuideBook.read(BookReview.revert(before, now, last.title, added = false))!!
        assertEquals(last, back.chapters.last())
        assertEquals(book.chapters[book.chapters.size - 2].id, back.chapters[back.chapters.size - 2].id)

        // The front, and the reworded chapter, each as before.
        assertEquals(book.bigIdea, GuideBook.read(BookReview.revert(before, now, BookReview.FRONT, added = true))!!.bigIdea)
        assertEquals(first, GuideBook.read(BookReview.revert(before, now, "Reworded: ${first.title}", added = true))!!.chapters.first())

        // Every entry undone in turn is the book as it was; an entry no longer listed changes nothing.
        val all = (added.map { it to true } + removed.map { it to false }).fold(now as String?) { t, (e, a) -> BookReview.revert(before, t, e, a) }
        assertEquals(book, GuideBook.read(all))
        assertEquals(now, BookReview.revert(before, now, "New: Not a chapter", added = true))

        // A book that was not there before goes when its last chapter does.
        val alone = GuideBook.write(GuideBook("Fresh", chapters = listOf(fresh)))
        assertEquals(null, BookReview.revert(null, alone, "New: A new chapter", added = true))
    }

    @Test
    fun theSampleRoundTripsAndOldFilesStillRead() {
        val text = GuideBook.write(BookSample.labrynth)
        assertEquals(BookSample.labrynth, GuideBook.read(text))
        // A file from an older build, with keys this one does not know, still reads.
        val old = """{"title":"Old","chapters":[{"title":"A","sections":[{"title":"B","blocks":[{"type":"text","text":"t","colour":"red"}]}]}],"future":1}"""
        val read = assertNotNull(GuideBook.read(old))
        assertEquals("t", (read.chapters.single().sections.single().blocks.single() as Block.Text).text)
        val parsed = Json.parseToJsonElement(text).jsonObject
        assertTrue(parsed["chapters"]!!.jsonArray.isNotEmpty())
        assertTrue((parsed["chapters"]!!.jsonArray.first() as JsonObject)["sections"] != null)
    }

    // ---- the textbook's blocks (TEXTBOOK.md §7) -----------------------------------------------------------------------

    private fun chapter(vararg blocks: String) = obj("""{"title":"Maths","sections":[{"title":"A","blocks":[${blocks.joinToString(",")}]}]}""")

    private fun refused(vararg blocks: String): String {
        val r = BookWriter.writeChapter(GuideBook("Labrynth"), chapter(*blocks), ctx)
        assertFalse(r.ok, "kept: ${blocks.toList()}")
        return r.message
    }

    @Test
    fun theTextbooksBlocksAreKeptWhenWhole() {
        val r = BookWriter.writeChapter(GuideBook("Labrynth"), chapter(
            """{"type":"chart","kind":"copies","cards":["Ash Blossom & Joyous Spring"]}""",
            """{"type":"chart","kind":"bars","unit":"%","source":"Logged games","bars":[{"label":"Maliss","value":62,"low":55,"high":69}]}""",
            """{"type":"formula","math":"P = 1 - frac(binom(D - c, h), binom(D, h))"}""",
            """{"type":"worked","compute":"at-least-one","cards":["Welcome Labrynth"]}""",
            """{"type":"matrix","rows":{"label":"Them","heads":["A","B"]},"cols":{"label":"You","heads":["X","Y"]},"cells":[["1","2"],["3","4"]]}""",
            """{"type":"lookup","of":"cannons"}""",
        ), ctx)
        assertTrue(r.ok, r.message)
    }

    @Test
    fun aThinOrBrokenTextbookBlockIsRefusedWithWhatToFix() {
        assertTrue("counts a role or cards" in refused("""{"type":"chart","kind":"copies"}"""))
        assertTrue("says where its numbers come from" in refused("""{"type":"chart","kind":"bars","bars":[{"label":"Maliss","value":62}]}"""))
        assertTrue("0 to 100" in refused("""{"type":"chart","kind":"bars","source":"x","bars":[{"label":"Maliss","value":162}]}"""))
        assertTrue("kind is one of" in refused("""{"type":"chart","kind":"pie","role":"Starters"}"""))
        assertTrue("does not read" in refused("""{"type":"formula","math":"frac(1, 2"}"""))
        assertTrue("ends on its result" in refused("""{"type":"worked","steps":[{"math":"1 + 1 = 2"},{"math":"2 = 2"}]}"""))
        assertTrue("computes one of" in refused("""{"type":"worked","compute":"magic","role":"Starters"}"""))
        assertTrue("a row of cells for each" in refused("""{"type":"matrix","rows":{"heads":["A"]},"cols":{"heads":["X"]},"cells":[]}"""))
        assertTrue("a lookup is one of" in refused("""{"type":"lookup","of":"dice"}"""))
        assertTrue("starts from a position" in refused("""{"type":"stepper","of":"cannons"}"""))
    }

    @Test
    fun aStepperIsHeldToWhatTheExtraDeckCanAnswer() {
        val extra = BookSample.cannonsExtra
        // The made-up Extra Deck's and board's names are cards here.
        val c = BookWriter.Context({ it.trim() }, ctx.deck, 1000L, extra = extra, stats = BookSample.cannonsStats)
        fun write(json: String) = BookWriter.writeChapter(GuideBook("Labrynth"), chapter(json), c)
        // Eleven cards has three pairs; sixteen has none (the totals run 5 to 15).
        val ok = write("""{"type":"stepper","of":"cannons","target":"Seven-Star Dragon","position":{"you":{"hand":2,"spells":["Welcome Labrynth","Welcome Labrynth"]},"them":{"hand":4,"monsters":["Seven-Star Dragon","Arianna the Labrynth Servant"],"spells":["Welcome Labrynth"]}}}""")
        assertTrue(ok.ok, ok.message)
        val none = write("""{"type":"stepper","of":"cannons","position":{"you":{"hand":6,"spells":["Welcome Labrynth"]},"them":{"hand":9}}}""")
        assertFalse(none.ok)
        assertTrue("no pair for 16" in none.message, none.message)
        val noExtra = BookWriter.writeChapter(GuideBook("Labrynth"), chapter("""{"type":"lookup","of":"cannons"}"""), BookWriter.Context(ctx.known, ctx.deck, 1000L, extra = listOf("Welcome Labrynth"), stats = BookSample.cannonsStats))
        assertFalse(noExtra.ok)
        assertTrue("two Xyz Monsters of one Rank" in noExtra.message, noExtra.message)
    }

    @Test
    fun aWrittenChartsValuesAreReadAsThePercentagesTheyAre() {
        val texts = BookWriter.numberTexts(chapter("""{"type":"chart","kind":"bars","unit":"%","source":"x","bars":[{"label":"Maliss","value":62,"low":55.5,"high":69}]}"""))
        assertTrue("Maliss: 62%" in texts && "Maliss: 55.5%" in texts && "Maliss: 69%" in texts, "$texts")
        val shares = BookWriter.numberTexts(chapter("""{"type":"chart","kind":"line","unit":"","source":"x","series":[{"name":"Five","points":[[1,0.125]]}]}"""))
        assertTrue("Five: 12.5%" in shares, "$shares")
        // A computed chart states nothing of the writer's.
        val computed = BookWriter.numberTexts(chapter("""{"type":"chart","kind":"copies","role":"Starters"}"""))
        assertTrue(computed.none { it.endsWith("%") }, "$computed")
    }

    @Test
    fun aClaimWithoutItsMechanismOrEvidenceIsRefusedButAShortOneIsKept() {
        // Short, concrete, grounded: kept. There is no length to reach.
        val ok = BookWriter.writeChapter(GuideBook("Labrynth"), chapter(
            """{"type":"claim","kind":"strength","claim":"It wins long games.","mechanism":"[[Lady Labrynth of the Silver Castle]] sets a trap each turn.","evidence":"Three in five of its plays happen on their turn.","consequence":"Trade early."}""",
        ), ctx)
        assertTrue(ok.ok, ok.message)
        assertTrue("needs its mechanism" in refused("""{"type":"claim","claim":"It is good.","evidence":"62% of games.","consequence":"Play it."}"""))
        assertTrue("names nothing concrete" in refused("""{"type":"claim","claim":"It is good.","mechanism":"It is just very strong overall.","evidence":"See 2 games.","consequence":"Play it."}"""))
        assertTrue("rests on nothing" in refused("""{"type":"claim","claim":"It is good.","mechanism":"[[Welcome Labrynth]] sets.","evidence":"Everyone knows it is good.","consequence":"Play it."}"""))
        assertTrue("says the claim again" in refused("""{"type":"claim","claim":"The deck wins long grinding games easily","mechanism":"[[Welcome Labrynth]] means the deck wins long grinding games easily","evidence":"Two games.","consequence":"Play it."}"""))
        assertTrue("kind is one of" in refused("""{"type":"claim","kind":"opinion","claim":"x","mechanism":"[[Welcome Labrynth]]","evidence":"2","consequence":"y"}"""))
    }

    @Test
    fun aCardChoiceNeedsItsReasonAndTheReasonForItsCount() {
        assertTrue("needs why it is in the deck" in refused("""{"type":"choice","card":"Welcome Labrynth","copies":3,"count":"Three, because two misses too often."}"""))
        assertTrue("and not one fewer or more" in refused("""{"type":"choice","card":"Welcome Labrynth","copies":3,"why":"It starts the deck."}"""))
        // The deck in the context runs three Welcome Labrynth.
        assertTrue("the deck runs 3 Welcome Labrynth, not 2" in refused("""{"type":"choice","card":"Welcome Labrynth","copies":2,"why":"It starts.","count":"Two keep room for a hand trap."}"""))
    }

    @Test
    fun aChapterThatSaysAThingTwiceOrPointsAtNothingIsRefused() {
        val twice = "Set the trap first and pass the turn so that it is ready."
        assertTrue("said twice" in refused("""{"type":"text","text":"$twice"}""", """{"type":"text","text":"Then: $twice"}"""))
        assertTrue("names nothing" in refused("""{"type":"text","text":"See [[#nowhere]]."}"""))
        // A reference to a caption in the same chapter is found.
        val ok = BookWriter.writeChapter(GuideBook("Labrynth"), chapter(
            """{"type":"table","header":["A"],"rows":[["1"]]}""", """{"type":"caption","text":"A table.","ref":"t"}""", """{"type":"text","text":"As [[#t]] shows."}""",
        ), ctx)
        assertTrue(ok.ok, ok.message)
    }

    @Test
    fun theOutlineListsWhatATextbookStillLacksAndNeverRefusesForIt() {
        // A guide of the older kind is told nothing new.
        assertFalse("Still to do for a textbook" in BookWriter.outline(BookSample.labrynth, ctx))
        val r = BookWriter.writeChapter(GuideBook("Labrynth"), chapter(
            """{"type":"choice","card":"Welcome Labrynth","copies":3,"why":"It starts the deck.","count":"Two would miss a hand in four more."}""",
        ), ctx)
        assertTrue(r.ok, r.message)
        val outline = BookWriter.outline(r.book, ctx)
        assertTrue("Still to do for a textbook" in outline, outline)
        assertTrue("Arianna the Labrynth Servant" in outline && "cards no \"choice\" explains yet" in outline, outline)
        assertTrue("no \"abstract\" first: Maths" in outline && "no \"objectives\": Maths" in outline, outline)
    }

    @Test
    fun aCopiesChartOfACardStopsAtWhatADeckMayRun() {
        // Three of a card at most; four and more only for a role, charted as a group.
        assertTrue("at most 3 of Ash Blossom & Joyous Spring" in refused("""{"type":"chart","kind":"copies","cards":["Ash Blossom & Joyous Spring"],"to":5}"""))
        val role = BookWriter.writeChapter(GuideBook("Labrynth"), chapter("""{"type":"chart","kind":"copies","role":"Starters","to":16}"""), ctx)
        assertTrue(role.ok, role.message)
        // A card the list in force limits to one: one copy at most.
        val limited = BookWriter.Context(ctx.known, ctx.deck, 1000L, stats = { n -> if (n == "Welcome Labrynth") com.kaiharimoto.mastertool.core.ai.report.book.CardStats("trap", limit = 1) else null })
        val r = BookWriter.writeChapter(GuideBook("Labrynth"), chapter("""{"type":"chart","kind":"copies","cards":["Welcome Labrynth"],"to":2}"""), limited)
        assertFalse(r.ok)
        assertTrue("at most 1 of Welcome Labrynth" in r.message, r.message)
    }

    @Test
    fun aBuildThatWouldNotKeepTheNewKindsNeverWritesThem() {
        listOf("1.2.15", "1.2.20", "1.4.92", "1.4.95", "1.5.0", "2.0.0", "dev").forEach { assertTrue(BookWriter.keepsUnknownBlocks(it), it) }
        listOf("1.2.14", "1.4.91", "1.3.40", "1.1.99").forEach { assertFalse(BookWriter.keepsUnknownBlocks(it), it) }
        val old = BookWriter.Context(ctx.known, ctx.deck, 1000L, appVersion = "1.2.14")
        val r = BookWriter.writeChapter(GuideBook("Labrynth"), chapter("""{"type":"abstract","text":"What it holds."}""", """{"type":"text","text":"Words."}"""), old)
        assertFalse(r.ok)
        assertTrue("older than neue-v1.2.15 / v1.4.92" in r.message, r.message)
        // The older kinds are still written by it.
        assertTrue(BookWriter.writeChapter(GuideBook("Labrynth"), chapter("""{"type":"text","text":"Words."}"""), old).ok)
    }

    /** B1391: a matchup's siding with three cards in and one out, none of them in the deck, was answered "Kept". */
    @Test
    fun aMatchupsSidingIsJudgedOnTheGuidesDeckAndAnOldOneStandsInNobodysWay() {
        var wrong = listOf("Ash Blossom & Joyous Spring is not in the Side Deck, so it cannot come in")
        val judged = BookWriter.Context(ctx.known, ctx.deck, ctx.now, sided = { _, into -> if (into.isEmpty()) emptyList() else wrong })
        fun ledger(into: String, plan: String = "Slow") = """{"type":"ledger","side":{"matchup":"Marsh","sideIn":[$into],"sideOut":["Welcome Labrynth"],"plan":"$plan"}}"""
        fun chapter(ledger: String) = obj("""{"title":"Matchups","sections":[{"title":"Marsh","blocks":[$ledger,{"type":"text","text":"Go slow."}]}]}""")
        val bad = ledger("\"Ash Blossom & Joyous Spring\"")
        val refused = BookWriter.writeChapter(GuideBook("A"), chapter(bad), judged)
        assertFalse(refused.ok)
        assertTrue("the siding against Marsh: ${wrong.single()}." in refused.message, refused.message)
        assertTrue(refused.book.chapters.isEmpty(), "nothing of it is kept")
        assertTrue(BookWriter.writeChapter(GuideBook("A"), chapter(ledger("")), judged).ok)
        // Written before, on another list: every other block of its chapter can still be mended, and the plan itself only by a right one.
        val old = BookWriter.writeChapter(GuideBook("A"), chapter(bad), ctx).book
        val c = old.chapters.single()
        val (side, words) = c.sections.single().blocks.map { it.id }
        assertTrue(BookWriter.replaceBlock(old, c.id, words, obj("""{"type":"text","text":"Go slower."}"""), judged).ok)
        assertTrue(BookWriter.addSection(old, c.id, null, obj("""{"title":"More","blocks":[{"type":"text","text":"Another thing."}]}"""), judged).ok)
        assertFalse(BookWriter.addSection(old, c.id, null, obj("""{"title":"More","blocks":[${ledger("\"Ash Blossom & Joyous Spring\"", "Fast")}]}"""), judged).ok)
        assertFalse(BookWriter.replaceBlock(old, c.id, side, obj(ledger("\"Ash Blossom & Joyous Spring\"", "Fast")), judged).ok)
        wrong = emptyList()
        assertTrue(BookWriter.replaceBlock(old, c.id, side, obj(bad), judged).ok)
    }
}
