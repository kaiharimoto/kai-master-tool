package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import java.awt.Color
import java.awt.Font
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.Base64
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The sample book as the page a browser shows, with a stand-in picture for every card — its frame's colour, its name in
 * the art window — so the layouts can be photographed without the card library (`build/report-samples/book-shots.html`).
 * The deck list carries an Extra and a Side Deck, as a page made from a known deck does.
 */
class BookHtmlSampleTest {
    @Test
    fun theSamplePageWithPictures() {
        val book = BookSample.labrynth
        val cache = HashMap<String, String>()
        val dir = System.getenv("GUIDE_ART_DIR")?.let(::File)
        val asked = java.util.LinkedHashSet<String>()
        val art: (String) -> String? = { name -> if (BookGlossary.find(name) != null) null else cache.getOrPut(name) {
            asked += name
            val real = dir?.resolve(name.replace(Regex("[^A-Za-z0-9]"), "_") + ".jpg")?.takeIf { it.exists() }
            if (real != null) "data:image/jpeg;base64," + Base64.getEncoder().encodeToString(real.readBytes()) else picture(name)
        } }
        val html = BookHtml.render(book, GuideTestType.raw, GuideTestType.faces, art, "4 December 2026", fallback = GuideTestType.fallback, extra = EXTRA, side = SIDE)
        File("build/report-samples").apply { mkdirs() }.resolve("book-shots.html").writeText(html)
        File("build/report-samples/names.txt").writeText(asked.joinToString("\n"))
        // Each picture once in the page, however many copies the two layouts draw.
        val defined = Regex("<image id=\"(p\\d+)\"").findAll(html).map { it.groupValues[1] }.toList()
        assertTrue(defined.size == defined.toSet().size && defined.size <= cache.size)
        assertTrue(Regex("href=\"data:image/(png|jpeg)").findAll(html).count() == defined.size)
    }

    private fun picture(name: String): String {
        val w = 210
        val h = 307
        val img = BufferedImage(w, h, BufferedImage.TYPE_INT_RGB)
        val g = img.createGraphics()
        g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
        val frame = when {
            name in SPELLS -> Color(0x1d9e74)
            name in TRAPS -> Color(0xbc5a84)
            name in EXTRA_DECK -> Color(0x5a4a8a)
            else -> Color(0xd9822b)
        }
        g.color = frame
        g.fillRect(0, 0, w, h)
        // The art window where a printed card has it, a colour of its own a name.
        val hue = (name.hashCode() and 0xffff) / 65535f
        g.color = Color.getHSBColor(hue, 0.45f, 0.85f)
        g.fillRect(25, 56, 160, 160)
        g.color = Color.getHSBColor(hue, 0.6f, 0.55f)
        g.fillOval(55, 86, 100, 100)
        g.color = Color(0xf4efe4)
        g.fillRect(14, 228, 182, 66)
        g.color = Color.BLACK
        g.font = Font(Font.SANS_SERIF, Font.BOLD, 14)
        g.drawString(name.take(24), 14, 34)
        g.font = Font(Font.SANS_SERIF, Font.PLAIN, 11)
        name.chunked(28).take(3).forEachIndexed { i, l -> g.drawString(l, 20, 246 + i * 14) }
        g.dispose()
        val out = ByteArrayOutputStream()
        ImageIO.write(img, "png", out)
        return "data:image/png;base64," + Base64.getEncoder().encodeToString(out.toByteArray())
    }

    companion object {
        val EXTRA = listOf(
            "Muckraker From the Underworld", "S:P Little Knight", "Knightmare Unicorn", "Underworld Goddess of the Closed World",
            "Elder Entity N'tss", "Garura, Wings of Resonant Life", "Garura, Wings of Resonant Life", "Number 41: Bagooska the Terribly Tired Tapir",
            "Number 60: Dugares the Timeless", "Relinquished Anima", "Gruesome Grave Squirmer", "Knightmare Phoenix",
            "Accesscode Talker", "I:P Masquerena", "Cherubini, Ebon Angel of the Burning Abyss",
        )
        val SIDE = listOf(
            "Dimension Shifter", "Rescue-ACE Impulse", "Dimension Shifter", "Rescue-ACE Impulse", "Rescue-ACE Impulse",
            "Different Dimension Ground", "Eradicator Epidemic Virus", "Lord of the Heavenly Prison", "Lord of the Heavenly Prison",
            "Dominus Purge", "Ghost Belle & Haunted Mansion", "Ghost Belle & Haunted Mansion", "Droll & Lock Bird",
            "Nibiru, the Primal Being", "Nibiru, the Primal Being",
        )
        private val EXTRA_DECK = EXTRA.toSet()
        private val SPELLS = setOf("Harpie's Feather Duster", "Dominus Purge", "Lord of the Heavenly Prison")
        private val TRAPS = setOf(
            "Welcome Labrynth", "Big Welcome Labrynth", "Trap Trick", "Destructive Daruma Karma Cannon", "Simultaneous Equation Cannons",
            "Transaction Rollback", "Dominus Impulse", "Absolute King Back Jack", "Infinite Impermanence", "Different Dimension Ground",
            "Eradicator Epidemic Virus", "Rescue-ACE Impulse",
        )
    }
}
