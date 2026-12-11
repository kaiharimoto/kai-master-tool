package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookType
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.neue.ai.AiFiles
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.jsonObject

class GuideHomeSaveTest {
    private val home = GuideHome(
        enabled = true, artwork = "custom", assetId = "a".repeat(64),
        css = ".home-extras .caption { font-weight: 500 }",
        elements = """<p class="caption">Board notes</p>""",
    )

    @Test
    fun tunerImportRoundTripsAndSavingMergesTheLatestChaptersAndTagline() {
        val folder = Files.createTempDirectory("home-editor").toFile()
        try {
            val files = AiFiles(folder)
            val path = GuideBook.path("test")
            val original = """{"title":"Test","chapters":[{"id":"first","title":"Latest"}],"home":{"future":true},"experimental":1}"""
            files.write(path, original)
            val tagline = KeyTagline(KeyTagline.CUSTOM, "An answer", "42%")
            saveKeyTagline(files, "test", KeyTagline(), tagline)
            val design = home.withPicks("Art picks v2\r\n" + """{"prism":72,"motionMode":"follow","custom":{"layers":[1,2]}}""")
            assertNull(design.problem())
            assertEquals(design, GuideHome.parse(GuideHome.write(design)))
            assertFailsWith<IllegalArgumentException> { home.withPicks("Art picks v2\n[1, 2]") }
            assertFailsWith<IllegalArgumentException> { saveGuideHome(files, "test", GuideHome(), home.withPicks("""{"depth":161}""")) }
            saveGuideHome(files, "test", GuideHome(), design)
            val saved = files.read(path)!!
            val current = GuideBook.read(saved)!!
            assertEquals(design, current.home)
            assertEquals(tagline, current.keyTagline)
            assertEquals("Latest", current.chapters.single().title)
            assertTrue(current.updatedAt > 0)
            val json = GuideBook.json.parseToJsonElement(saved).jsonObject
            assertEquals("1", json["experimental"].toString())
            assertEquals("true", json.getValue("home").jsonObject["future"].toString())
            saveGuideHome(files, "test", GuideHome(), design)
            assertFailsWith<IllegalStateException> { saveGuideHome(files, "test", GuideHome(), home) }
            assertEquals(saved, files.read(path))
            saveGuideHome(files, "test", design, design.withPicks(""))
            assertEquals(home, GuideBook.read(files.read(path))!!.home)
        } finally {
            folder.deleteRecursively()
        }
    }

    private val faces by lazy {
        fun font(path: String) = TrueType(File("../table/src/commonMain/composeResources", path).readBytes())
        Faces.of(BookType(font(BookType.REGULAR_FILE), font(BookType.MEDIUM_FILE)))
    }

    private val guide = GuideBook(
        title = "A deck", bigIdea = "The guide starts here.", home = home,
        keyTagline = KeyTagline(KeyTagline.CUSTOM, "See a response on turn zero", "50%"),
        chapters = List(16) { i ->
            GuideBook.Chapter("chapter-$i", "Rulings that change a play", "Summary",
                listOf(GuideBook.Section("section-$i", "The one-trap limit",
                    listOf(
                        Block.Text("**Their plan:** Grind.\n\n**Our plan:** Answer.", id = "topic-$i"),
                        Block.Callout("A new ruling", "ruling", "Trap Trick", "ruling-$i"),
                    ),
                )),
            )
        },
    )

    @Test
    fun theNativeCoverKeepsEveryTargetAndOnlyCountsTheMainDeck() {
        val deck = List(41) { "A" }
        val layouts = listOf(BookFlow.Scroll.PHONE, BookFlow.Scroll.DESK, BookFlow.Scroll.WIDE)
        for (scroll in layouts) {
            val grid = if (scroll == BookFlow.Scroll.PHONE) BookGrid.PHONE else BookGrid.DESK
            val flow = BookFlow.of(faces, guide, deck, grid = grid, scroll = scroll)
            val cover = homeCover(flow)
            val tags = cover.drawing.tags()
            assertEquals(guide.chapters.map { "chapter:" + it.id }, tags.map { it.tag })
            assertTrue(tags.all { it.w > 0 && it.x + it.w <= cover.drawing.width && it.top + it.h <= cover.drawing.height })
            assertTrue(tags.zipWithNext().all { (a, b) -> a.top + a.h <= b.top })
            if (grid == BookGrid.PHONE) {
                assertEquals(grid.span(3), cover.artWidth)
                assertEquals(grid.col(4), cover.artX)
                assertTrue(tags.first().top > cover.artHeight)
            } else {
                assertTrue(tags.first().x > cover.artWidth)
            }
            val words = cover.drawing.flat().filterIsInstance<Drawing.Text>().joinToString(" ") { it.text }
            assertTrue(words.contains("41 cards in the Main Deck"), words)
            assertTrue(words.contains("50%"), words)
        }
    }

    @Test
    fun aCodeOnlyComponentNeedsNoPackOrEmptyPosterColumn() {
        val inline = home.copy(assetId = "", component = """<canvas></canvas><script>document.querySelector('canvas').width=250</script>""")
        assertNull(inline.problem())
        assertEquals(inline, GuideHome.parse(GuideHome.write(inline)))
        val flow = BookFlow.of(faces, guide.copy(home = inline), grid = BookGrid.DESK, scroll = BookFlow.Scroll.DESK)
        val cover = homeCover(flow)
        assertEquals(0f, cover.artWidth)
        assertEquals(0f, cover.drawing.tags().first().x)
        assertEquals(guide.chapters.size, cover.drawing.tags().size)
    }

    @Test
    fun hierarchyOnlyAffectsCustomHomeScrolls() {
        val desk = BookFlow.of(faces, guide, grid = BookGrid.DESK, scroll = BookFlow.Scroll.DESK)
        val page = BookFlow.of(faces, guide, grid = BookGrid.DESK)
        val standard = BookFlow.of(faces, guide.copy(home = GuideHome()), grid = BookGrid.DESK, scroll = BookFlow.Scroll.DESK)
        fun BookFlow.Item.words() = pieces.flatMap { it.drawing.flat().filterIsInstance<Drawing.Text>() }
        val chapter = desk.chapters().first()
        assertEquals(24f, chapter.opener.first().words().first().size)
        val items = chapter.sections.single().items
        val heading = items.first().words().first()
        assertEquals(16f, heading.size)
        assertEquals(Weight.MEDIUM, heading.weight)
        val cue = items[1].words().first()
        assertEquals(12f, cue.size)
        assertEquals(0f, cue.x)
        assertEquals(BookFlow.Gap.TWO, items.last().gap)
        assertTrue(items.last().pieces.first().drawing.tags().any { it.tag == "card:Trap Trick" })
        for (unchanged in listOf(page, standard)) {
            assertEquals(24f, unchanged.chapters().first().sections.single().items.first().words().first().size)
        }
    }
}
