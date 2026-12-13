package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardLinks
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import kotlinx.coroutines.runBlocking
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.Base64
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertTrue

/** The browser check in tools/harness/guide.cjs opens this offline export. No local deck or art store required. */
class GuideBrowserTest {
    private fun picture(rgb: Int): String {
        val image = BufferedImage(48, 70, BufferedImage.TYPE_INT_RGB)
        for (y in 0 until image.height) for (x in 0 until image.width) image.setRGB(x, y, rgb)
        val bytes = ByteArrayOutputStream()
        check(ImageIO.write(image, "png", bytes))
        return "data:image/png;base64," + Base64.getEncoder().encodeToString(bytes.toByteArray())
    }

    @Test fun exportForBrowser() = runBlocking {
        val blue = "aBC & the Blue Comet"
        val red = "X/Y, the Red Comet"
        val missing = "Star Without Art"
        val pictures = mapOf(blue to picture(0x2060dc), red to picture(0xdc4820))
        val cards = listOf(
            Card(CardId(101), blue, "Effect Monster", "effect", "Add one star to your hand.", atk = 1300, def = 600, level = 3),
            Card(CardId(102), red, "Trap Card", "trap", "Return one star to the Deck.", race = "Normal"),
        ).associateBy { it.name }
        fun chapter(title: String, heading: String, vararg blocks: Block) = GuideBook.Chapter(
            title = title, sections = listOf(GuideBook.Section(title = heading, blocks = blocks.toList())),
        )
        val book = GuideBook(
            title = "The comet guide",
            home = GuideHome(enabled = true, artwork = "none", css = "#deck-size { --guide-reader: progress; }"),
            cardAliases = mapOf("Comet A" to blue),
            archetypes = mapOf("Celestial" to "Celestial cards build a hand of stars over two turns."),
            chapters = listOf(
                chapter("Opening turns", "The first decision",
                    Block.Text("Keep [[$blue]] for the last action. Celestial cards reward patience. See [[#card-choices]]."),
                    Block.Callout("Wait for the next turn.", kind = "note", card = red),
                ),
                chapter("Card choices", "Cards to keep",
                    Block.CardNotes(listOf(
                        ReaderGuide.RoleCard(blue, "This copy closes the turn.", 2),
                        ReaderGuide.RoleCard(missing, "An alternative when the first card is unavailable."),
                    )),
                    Block.Text("Comet A starts the Celestial turn. See [[#opening-turns/the-first-decision]]."),
                ),
            ),
        )
        val fonts = AiDocs.bookType()
        val page = GuideHomePage.render(
            book, mapOf(Weight.REGULAR to fonts.regular.bytes, Weight.MEDIUM to fonts.medium.bytes),
            listOf(blue, blue, red, missing), art = pictures::get, marks = BookMarks(card = { it }),
            card = cards::get,
        )
        for (data in pictures.values) assertTrue(data in page, "The guide dropped a card picture")
        File("build/guide-browser/index.html").apply { parentFile.mkdirs() }.writeText(page)
        val fixed = BookHtml.render(book.withIds(), mapOf(Weight.REGULAR to fonts.regular.bytes, Weight.MEDIUM to fonts.medium.bytes),
            Faces.of(fonts), pictures::get, links = GuideCardLinks(book, emptyList(), cards::get),
            cardJs = GuideHomePage.bytes("cards.js").decodeToString(), cardCss = GuideHomePage.bytes("cards.css").decodeToString())
        File("build/guide-browser/fixed.html").writeText(fixed)
        // A deck file is only offered when every zone matches the displayed copies.
        val file = "I21haW4KMTAxCjEwMQoxMDIKI2V4dHJhCjEwMgohc2lkZQoxMDEK" // Main 101, 101, 102. Extra 102. Side 101.
        val download = book.copy(
            home = book.home.copy(css = "#deck-size { --guide-reader: progress; --guide-ydk: '$file'; }"),
            chapters = listOf(chapter("List", "Groups", Block.Cells("list", "fitted"))),
        )
        for ((stem, reserve) in listOf("matched" to blue, "stale" to red)) {
            val export = GuideHomePage.render(download, mapOf(Weight.REGULAR to fonts.regular.bytes, Weight.MEDIUM to fonts.medium.bytes),
                listOf(blue, blue, red), art = pictures::get, extra = listOf(red), side = listOf(reserve), card = cards::get)
            File("build/guide-browser/$stem.html").writeText(export)
        }
    }
}
