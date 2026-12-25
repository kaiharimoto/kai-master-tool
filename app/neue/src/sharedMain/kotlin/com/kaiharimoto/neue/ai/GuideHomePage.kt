package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.CardKind
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardLinks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideDeckFit
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.ai.report.book.GuideMethodologyHtml
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.neue.res.Res
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

/** The live cover and reading layout B share a single renderer for Preview, HTML and site publishing.
 * The book supplies data, never a script. Each export carries its artwork, depth, fonts and renderer. */
@OptIn(ExperimentalEncodingApi::class)
internal object GuideHomePage {
    private val tokens = Regex("__([A-Z_]+?)__")
    private fun esc(s: String) = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")
    private fun uri(mime: String, bytes: ByteArray) = "data:$mime;base64," + Base64.encode(bytes)
    private fun hidden(hide: Boolean) = if (hide) "hidden" else ""

    suspend fun bytes(name: String): ByteArray = Res.readBytes("files/guide/$name")
    private suspend fun text(name: String) = bytes(name).decodeToString()
    /** Replace slots in the trusted template in one pass. User strings resembling template tokens stay literal. */
    private suspend fun template(file: String, values: Map<String, String>) =
        tokens.replace(text(file)) { values.getValue(it.groupValues[1]) }

    private fun navigation(book: GuideBook, values: MutableMap<String, String>) {
        val chapters = book.chapters
        val cover = StringBuilder()
        val links = StringBuilder()
        chapters.forEachIndexed { i, c ->
            val number = (i + 1).toString().padStart(2, '0')
            val title = esc(c.title)
            val href = "#chapter-${i + 1}"
            cover.append("""<li><a href="$href"><span class="cover-ordinal">$number</span><span>$title</span></a></li>""")
            links.append("""<li class="nav-chapter" data-part="${esc(c.part)}">""")
            if (c.part.isNotBlank() && c.part != chapters.getOrNull(i - 1)?.part) {
                links.append("""<div class="guide-part">${esc(c.part)}</div>""")
            }
            links.append("""<a href="$href"><span class="nav-ordinal">$number</span><span>$title</span></a>""")
            if (c.sections.isNotEmpty()) {
                links.append("""<ol class="nav-sections">""")
                c.sections.forEach { s -> links.append("""<li><a href="#d-${esc(s.id)}">${esc(s.title)}</a></li>""") }
                links.append("</ol>")
            }
            links.append("</li>")
        }
        values["COVER_CONTENTS"] = if (chapters.isEmpty()) "" else
            """<nav class="cover-contents" id="cover-contents" aria-label="Chapter contents"><h2>Contents</h2><ol style="--contents-rows:${(chapters.size + 1) / 2}">$cover</ol>${GuideMethodologyHtml.link(book)}</nav>"""
        values["CHAPTER_LINKS"] = links.toString()
        values["GUIDE_RAIL"] = """<nav class="guide-rail" aria-label="Guide contents" tabindex="0"><ol>$links</ol></nav>"""
    }

    suspend fun render(
        source: GuideBook,
        fonts: Map<Weight, ByteArray>,
        deck: List<String>?,
        notes: BookNotes = BookNotes(),
        art: (String) -> String? = { null },
        extra: List<String>? = null,
        marks: BookMarks = BookMarks.NONE,
        coverImage: String? = null,
        tuner: Boolean = false,
        preview: Boolean = false,
        side: List<String>? = null,
        kind: CardKind? = null,
        back: String? = null,
        card: ((String) -> Card?)? = null,
        fit: GuideDeckFit? = null,
    ): String {
        val book = GuideBook.forExport(source).withIds()
        val home = book.home
        require(home.enabled && home.problem() == null) { "Check the guide design before rendering." }
        val values = mutableMapOf(
            "TITLE" to esc(book.title),
            "FONT_REGULAR" to uri("font/ttf", fonts.getValue(Weight.REGULAR)),
            "FONT_MEDIUM" to uri("font/ttf", fonts.getValue(Weight.MEDIUM)),
            "ART_SCRIPT" to "", "TUNER_LINK" to "",
        )
        val bundle = if (home.artwork == "custom") GuideArtwork.files(home.assetId) else emptyMap()
        val image = when {
            home.artwork == "custom" -> {
                val canTune = preview && "tuner.html" in bundle
                if (tuner) require("tuner.html" in bundle) { "No tuner in this design." }
                val component = GuideComponent(home, bundle, tuner)
                val script = component.script(text("component.js"))
                if (tuner) return component.fullPage(script)
                if (canTune) values["TUNER_LINK"] = """<div class="dialog-foot"><a id="tune-art" href="tuner.html">Fine-tune artwork</a></div>"""
                values["ART_SCRIPT"] = script
                """<figure class="illustration">${component.frame()}</figure>"""
            }
            home.artwork == "cover" && coverImage != null -> """<figure class="illustration"><img class="cover-image" src="${esc(coverImage)}" alt=""></figure>"""
            else -> ""
        }
        values["ILLUSTRATION"] = image
        values["ART_CLASS"] = if (image.isEmpty()) "no-art" else "art-${home.artwork}"
        values["DESKTOP_SIZE"] = home.desktopSize
        values["MOBILE_SIZE"] = home.mobileSize
        values["HOME_CSS"] = home.css
        values["EXTRAS"] = if (home.elements.isBlank()) "" else """<div class="home-extras">${home.elements}</div>"""
        val links = card?.let { GuideCardLinks(book, deck.orEmpty() + extra.orEmpty() + side.orEmpty(), it) }
        fun words(s: String) = links?.words(s) ?: esc(s)
        values["IDEA"] = GuideReadingHtml.line(book, book.bigIdea.ifBlank { book.subtitle }, marks, links)
        values["COVER_TITLE"] = words(book.title)
        val facts = GuideFacts.of(book.roles, deck)
        val tagline = book.keyTagline.resolve(facts)
        values["MAIN_DECK_COUNT"] = facts.deckSize.toString()
        values["DECK_HIDDEN"] = hidden(facts.deckSize == 0 || book.keyTagline.template == KeyTagline.DECK_SIZE)
        values["TAG_HIDDEN"] = hidden(tagline == null)
        values["VALUE_HIDDEN"] = hidden(tagline?.value.isNullOrBlank())
        values["TAGLINE_VALUE"] = esc(tagline?.value.orEmpty())
        values["TAGLINE_TEXT"] = GuideReadingHtml.line(book, tagline?.text.orEmpty(), marks, links)
        values["CARD_CSS"] = if (links != null) text("cards.css") else ""
        values["CARD_JS"] = if (links != null) text("cards.js") else ""
        values["NAV_CSS"] = text("navigation.css")
        values["NAV_JS"] = text("navigation.js")
        values["LAYOUTS_CSS"] = text("layouts.css")
        values["COVER_CONTENTS_CSS"] = text("contents.css")
        values["GUIDE_READER_CSS"] = text("reader.css")
        navigation(book, values)
        values["CONTINUOUS_GUIDE"] = GuideReadingHtml.render(
            book, deck, notes, art, extra, marks, side, kind, back, links,
            imageBytes = { name -> GuideArtwork.store.illustration(bundle, name) },
            fit = fit,
        )
        return template("home.html", values)
    }
}
