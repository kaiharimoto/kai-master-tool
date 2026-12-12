package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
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
        fun chapter(title: String, heading: String, vararg blocks: Block) = GuideBook.Chapter(
            title = title, sections = listOf(GuideBook.Section(title = heading, blocks = blocks.toList())),
        )
        val book = GuideBook(
            title = "The comet guide",
            home = GuideHome(enabled = true, artwork = "none"),
            chapters = listOf(
                chapter("Opening turns", "The first decision",
                    Block.Text("Keep [[$blue]] for the last action."),
                    Block.Callout("Wait for the next turn.", kind = "note", card = red),
                ),
                chapter("Card choices", "Cards to keep",
                    Block.CardNotes(listOf(
                        ReaderGuide.RoleCard(blue, "This copy closes the turn.", 2),
                        ReaderGuide.RoleCard(missing, "An alternative when the first card is unavailable."),
                    )),
                ),
            ),
        )
        val fonts = AiDocs.bookType()
        val page = GuideHomePage.render(
            book, mapOf(Weight.REGULAR to fonts.regular.bytes, Weight.MEDIUM to fonts.medium.bytes),
            listOf(blue, blue, red, missing), art = pictures::get, marks = BookMarks(card = { it }),
        )
        for (data in pictures.values) assertTrue(data in page, "The guide dropped a card picture")
        File("build/guide-browser/index.html").apply { parentFile.mkdirs() }.writeText(page)
    }
}
