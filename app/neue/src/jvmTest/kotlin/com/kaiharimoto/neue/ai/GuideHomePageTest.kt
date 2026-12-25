package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.book.*
import com.kaiharimoto.mastertool.core.site.SiteHead
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideHomePageTest {
    private val fonts = mapOf(Weight.REGULAR to byteArrayOf(1), Weight.MEDIUM to byteArrayOf(2))
    private val home = GuideHome(
        enabled = true, artwork = "custom", component = """<canvas></canvas><script>window.paint()</script>""", css = ".caption { font-weight: 500 }",
        elements = """<p class="caption">First question</p>""",
        finish = Json.parseToJsonElement("""{"prism":98,"lightTravel":"fixed"}""").jsonObject,
    )
    private val book = GuideBook(
        title = "<One> __TITLE__", home = home, bigIdea = "Read me.",
        keyTagline = KeyTagline(KeyTagline.DECK_SIZE),
        chapters = listOf(
            GuideBook.Chapter("closed", "Private outline"),
            GuideBook.Chapter("start", "New & old", part = "Play & learn", sections = listOf(
                GuideBook.Section("now", "An example", listOf(Block.Text("**Their plan:** The first move.")))
            )),
        ),
    )

    @Test fun customDesignUsesThisBookAndItsLiveDeck() = runBlocking {
        // The cover's words are read as the guide's are (B891): no brackets, no stars.
        val named = GuideHomePage.render(book.copy(bigIdea = "One [[Lamp]] a **turn**."), fonts, null)
        assertTrue("One <span class=\"cg-card\">Lamp</span> a <strong>turn</strong>." in named)
        val page = GuideHomePage.render(book, fonts, List(43) { "A" })
        assertFalse("guide-methodology" in page)
        assertTrue("&lt;One&gt; __TITLE__" in page)
        assertTrue("""id="tag-value" >43</p>""" in page)
        assertTrue("#chapter-1" in page && "#d-now" in page && "Private outline" !in page)
        assertTrue("cg-reader new b" in page && "New &amp; old" in page)
        assertTrue("id=\"passage-search\"" in page)
        assertTrue("""class="guide-part">Play &amp; learn</div>""" in page)
        assertTrue("class=\"cue\"" in page && "@scope (#landing)" in page)
        assertTrue(home.elements in page && home.css in page)
        assertTrue("sandbox=\"allow-scripts\"" in page && "allow-same-origin" !in page)
        assertTrue("window.paint()" in page && "<script>window.paint()" !in page)
        assertFalse("id=\"tune-art\"" in page)
        val studio = GuideComponent(home, mapOf("tuner.html" to "<h1>Settings</h1>".encodeToByteArray()), true)
        val html = studio.fullPage(studio.script("function start(){}"))
        assertTrue("Settings" in html && "<h1>Settings</h1>" !in html)
        assertTrue("sandbox=\"allow-scripts\"" in html)
    }

    @Test fun customContentsLinksToThePublicDisclosureOutsideTheChapterList() = runBlocking {
        val draft = book.copy(methodology = "Our review <script>alert(1)</script>", writingStyle = "Private instructions")
        val record = ReviewRecord("r", ReviewStatus.TESTING, reviewer = "Private reviewer")
        val notes = BookNotes(reviews = mapOf("methodology" to record), reviewScope = "Private scope")
        val page = GuideHomePage.render(draft, fonts, null, notes = notes)
        val cover = page.substringAfter("""id="cover-contents"""").substringBefore("</nav>")
        assertTrue("""href="#guide-methodology"""" in cover.substringAfter("</ol>"))
        assertEquals(1, Regex("id=\"guide-methodology\"").findAll(page).count())
        assertTrue("Our review &lt;script&gt;alert(1)&lt;/script&gt;" in page)
        assertFalse("Private instructions" in page || "Private reviewer" in page || "Private scope" in page)
        assertFalse("<script>alert(1)</script>" in page)
    }

    @Test fun coverPulseIsAvailableBeforeTheComponentOpens() = runBlocking {
        val css = ".illustration::before { animation:guide-cover-pulse 4s infinite }"
        val page = GuideHomePage.render(book.copy(home = home.copy(css = css)), fonts, null)
        val head = page.substringBefore("</head>")
        assertTrue("@keyframes guide-cover-pulse" in head)
        assertTrue(css in head.substringAfter("@scope (#landing)"))
        assertTrue("window.guideArtworkReady" in page && "data-art-painted" in page)
        assertFailsWith<IllegalArgumentException> {
            GuideHomePage.render(book.copy(home = home.copy(css = "@keyframes arbitrary { to { opacity:0 } }")), fonts, null)
        }
        Unit
    }

    // Preview (openGuideHome), the HTML export (deliverBookHtml) and publishing (SitePublisher, through SiteHead) all
    // render through GuideHomePage, so the pulse paints before the artwork and the frame alone may mark it ready in each.
    @Test fun coverPulseReachesPreviewExportAndPublishing() = runBlocking {
        val css = ".illustration::before { animation:guide-cover-pulse 4s infinite }"
        val designed = book.copy(home = home.copy(css = css))
        val export = GuideHomePage.render(designed, fonts, null)
        val preview = GuideHomePage.render(designed, fonts, null, preview = true)
        val published = SiteHead.into(export, "Guide", "A guide.", "https://example.invalid/")
        for ((name, page) in listOf("export" to export, "preview" to preview, "published" to published)) {
            val head = page.substringBefore("</head>")
            val pulse = head.indexOf("@keyframes guide-cover-pulse")
            assertTrue(pulse >= 0 && pulse < head.indexOf("@scope (#landing)"), "$name: the pulse is trusted and comes first")
            assertTrue(css in head.substringAfter("@scope (#landing)"), "$name: the design's own CSS stays scoped")
            assertTrue("default-src 'none'" in head, "$name: the page's policy")
            assertTrue("""id="guide-component" sandbox="allow-scripts" referrerpolicy="no-referrer"""" in page, "$name: the frame")
            assertFalse("allow-same-origin" in page, "$name: the frame stays opaque")
            assertTrue("""window.guideArtworkReady = () => parent.postMessage({type:"guide-artwork-ready"},"*");""" in page, name)
            assertTrue("""if (event.source !== frame.contentWindow || event.data?.type !== "guide-artwork-ready") return;""" in page, name)
            assertTrue("""window.removeEventListener("message", artworkReady);""" in page, name)
        }
    }

    @Test fun noArtCarriesNoTexturesAndImportsAreCheckedAgain() = runBlocking {
        val page = GuideHomePage.render(book.copy(home = home.copy(artwork = "none")), fonts, null)
        assertFalse("data:image/" in page)
        assertTrue("class=\"no-art\"" in page)
        assertFailsWith<IllegalArgumentException> {
            GuideHomePage.render(book.copy(home = home.copy(css = "</style>")), fonts, null)
        }
        Unit
    }
}
