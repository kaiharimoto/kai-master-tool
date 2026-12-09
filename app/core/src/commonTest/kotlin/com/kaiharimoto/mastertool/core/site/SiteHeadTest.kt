package com.kaiharimoto.mastertool.core.site

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SiteHeadTest {
    private val page = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Labrynth · a guide</title></head><body></body></html>"

    @Test
    fun thePageGainsTheMarkAndWhatAPreviewerReads() {
        val out = SiteHead.into(page, "Labrynth", SiteHead.description("Labrynth", "lab"), "https://labrynth.info")
        // Right after the charset, which stays the head's first line.
        assertTrue(out.startsWith("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">" + SiteHead.MARK))
        listOf(
            "<link rel=\"icon\" href=\"favicon.svg\" type=\"image/svg+xml\">",
            "<link rel=\"icon\" href=\"favicon.ico\"",
            "<link rel=\"apple-touch-icon\" href=\"apple-touch-icon.png\">",
            "<meta property=\"og:title\" content=\"Labrynth\">",
            "<meta property=\"og:image\" content=\"https://labrynth.info/mark-512.png\">",
            "<meta property=\"og:url\" content=\"https://labrynth.info/\">",
            "<meta name=\"twitter:card\" content=\"summary\">",
        ).forEach { assertTrue(it in out, "the head lacks $it") }
        // Every file the head names is one the publish writes beside the page.
        Regex("href=\"([^\"]+)\"").findAll(out).map { it.groupValues[1] }.forEach { assertTrue(it in SiteHead.ASSETS, "$it is not written") }
        assertTrue(SiteHead.PICTURE in SiteHead.ASSETS)
    }

    @Test
    fun theTagsGoInOnce() {
        val once = SiteHead.into(page, "Labrynth", "d", "https://labrynth.info")
        assertEquals(once, SiteHead.into(once, "Labrynth", "d", "https://labrynth.info"))
        assertEquals(1, Regex(Regex.escape(SiteHead.MARK)).findAll(once).count())
    }

    @Test
    fun withNoAddressNoPictureIsNamedAndAPageWithNoCharsetIsLeftAlone() {
        val out = SiteHead.into(page, "Labrynth", "d", "")
        assertFalse("og:image" in out, "a previewer needs an absolute picture; with no address there is none to name")
        assertTrue("favicon.svg" in out)
        assertEquals("<html><head></head></html>", SiteHead.into("<html><head></head></html>", "t", "d", "https://x.org"))
    }

    @Test
    fun wordsInTheTagsAreEscaped() {
        val out = SiteHead.into(page, "Fire \"King\" <Snake-Eye> & co", "d", "https://labrynth.info")
        assertTrue("content=\"Fire &quot;King&quot; &lt;Snake-Eye&gt; &amp; co\"" in out)
    }
}
