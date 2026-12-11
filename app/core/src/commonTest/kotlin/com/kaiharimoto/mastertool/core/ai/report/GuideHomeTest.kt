package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideHomeTest {
    private val context = BookWriter.Context({ it }, null, 4200)
    private val before = GuideBook(
        "Demo",
        chapters = listOf(GuideBook.Chapter("first", "First steps")),
        keyTagline = KeyTagline(KeyTagline.CUSTOM, "An opening play", "72%"),
    )
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject
    private val finish = obj("""{"depth":42,"layers":[{"theme":"night","mix":0.35}],"caption":"</script>"}""")
    private val design = GuideHome(
        enabled = true,
        artwork = "custom",
        assetId = "ab".repeat(32),
        component = """<style>img { width:100% }</style><img src="images/header.png"><script>document.title = window.guideFinish.caption</script>""",
        css = """.home-extras .caption { font-weight:500 } @media (max-width:799px) { .intro { grid-column:1 / -1 } }""",
        elements = """<p class="caption">A &amp; B<br><strong>Go second</strong></p>""",
        finish = finish,
    )

    @Test
    fun aDesignIsPortableWithoutChangingTheOtherChaptersOrOlderGuides() {
        val legacy = GuideBook.read("""{"title":"Older"}""")!!
        assertEquals(GuideHome(), legacy.home)
        assertFalse("home" in obj(GuideBook.write(legacy)))
        assertNull(design.problem())
        assertEquals(design, GuideHome.parse(GuideHome.write(design)))
        assertNull(GuideHome.parse("""{"artowrk":"custom"}"""))
        val styled = before.copy(home = design)
        assertEquals(styled, GuideBook.read(GuideBook.write(styled)))
        assertEquals(design, GuideBook.forExport(styled).home)
        assertEquals(design, BookWriter.setOutline(styled, listOf(obj("""{"title":"Opening"}"""))).book.home)
        assertEquals(design, BookWriter.setFront(styled, obj("""{"title":"Edited"}"""), context).book.home)
        assertTrue("read_home" in GuidePages.outline(styled))
    }

    @Test
    fun theConnectorReadsEditsClearsAndUndoesTheDesignIndependentlyOfTheTagline() {
        val read = obj("""{"action":"read_home"}""")
        val set = obj("""{"action":"set_front","home":${GuideHome.write(design)}}""")
        assertNull(ToolArgs.problem(AiTools.readerGuide, set))
        assertEquals(setOf(ToolTier.READ), ToolTiers.tiersOf(AiTools.readerGuide, read))
        assertEquals(setOf(ToolTier.WRITE), ToolTiers.tiersOf(AiTools.readerGuide, set))
        val saved = ReaderGuideTool.run(before, set, context)
        assertTrue(saved.ok, saved.message)
        assertEquals(before.copy(home = design, updatedAt = context.now), saved.book)
        val fetched = ReaderGuideTool.run(saved.book, read, context)
        assertTrue(fetched.ok)
        assertEquals(saved.book, fetched.book)
        assertEquals(design, GuideHome.parse(fetched.message))
        val patched = ReaderGuideTool.run(saved.book, obj("""{"action":"set_front","home":{"css":".lede { margin-top:24px }"}}"""), context)
        assertTrue(patched.ok)
        assertEquals(design.copy(css = ".lede { margin-top:24px }"), patched.book.home)
        val cleared = ReaderGuideTool.run(patched.book, obj("""{"action":"set_front","reset_home":true}"""), context)
        assertTrue(cleared.ok)
        assertEquals(before.copy(updatedAt = context.now), cleared.book)
        val oldJson = GuideBook.write(before)
        val newJson = GuideBook.write(saved.book.copy(title = "A newer edit"))
        val changes = BookReview.changes(oldJson, newJson)
        assertEquals(setOf(BookReview.FRONT, BookReview.HOME), changes.map { it.entry }.toSet())
        val undone = GuideBook.read(BookReview.revert(oldJson, newJson, BookReview.HOME, true))
        assertEquals(before.copy(title = "A newer edit", updatedAt = context.now), undone)
        val kept = GuideBook.read(BookReview.revert(oldJson, newJson, BookReview.FRONT, true))
        assertEquals(saved.book, kept)
    }

    @Test
    fun theConnectorSupportsStandaloneCodeOrASeparatePackAndJsonSettings() {
        val home = AiTools.readerGuide.schema.getValue("properties").jsonObject.getValue("home").jsonObject
        val properties = home.getValue("properties").jsonObject
        assertTrue(properties.keys.containsAll(listOf("assetId", "component", "finish")))
        assertNull(design.copy(component = "").problem())
        assertNull(design.copy(assetId = "", component = "<script>document.body.textContent = 'Test'</script>").problem())
        assertNotNull(design.copy(assetId = "", component = "").problem())
        for (id in listOf("a".repeat(63), "A".repeat(64), "demo.png", "../file", "g".repeat(64))) {
            assertNotNull(design.copy(assetId = id).problem())
        }
        assertNull(design.copy(finish = obj("""{"depth":0,"layers":[null,145.5],"extra":{"name":"dawn"}}""")).problem())
        for (bad in listOf("""{"depth":161}""", """{"response":1.1}""", """{"roughness":"48"}""",
            """{"lightElevation":null}""", """{"lightingAngle":[] }""", """{"reflectionStrength":201}""")) {
            assertNotNull(design.copy(finish = obj(bad)).problem(), bad)
        }
    }

    @Test
    fun sizesAreUtf8BytesAndLongCodeRoundTripsInWholePages() {
        assertNull(design.copy(component = "ø".repeat(16384)).problem())
        assertNotNull(design.copy(component = "ø".repeat(16385)).problem())
        assertNull(design.copy(finish = obj("""{"a":"${"å".repeat(4092)}"}""")).problem())
        assertNotNull(design.copy(finish = obj("""{"a":"${"å".repeat(4093)}"}""")).problem())
        val code = "<script>const stars='" + "🌟".repeat(3000) + "'</script>" + "\"".repeat(15000)
        val big = design.copy(component = code)
        val saved = ReaderGuideTool.run(before, obj("""{"action":"set_front","home":${GuideHome.write(big)}}"""), context)
        assertTrue(saved.ok, saved.message)
        val rebuilt = StringBuilder()
        var offset = 0
        do {
            val page = ReaderGuideTool.run(saved.book, obj("""{"action":"read_home","from":$offset}"""), context)
            assertTrue(page.ok)
            assertTrue(page.message.length <= GuidePages.PAGE)
            val data = obj(page.message)
            assertEquals(rebuilt.length, data.getValue("from").jsonPrimitive.int)
            val chunk = data.getValue("chunk").jsonPrimitive.content
            assertFalse(chunk.first().isLowSurrogate() || chunk.last().isHighSurrogate())
            rebuilt.append(chunk)
            offset = data["next_from"]?.jsonPrimitive?.int ?: break
            assertEquals(rebuilt.length, offset)
        } while (true)
        assertEquals(big, GuideHome.parse(rebuilt.toString()))
    }

    @Test
    fun invalidEditsLeaveTheOriginalGuideIntact() {
        for (fields in listOf(
            """"home":{"artwork":"unknown"}""", """"home":{"mobileSize":"huge"}""",
            """"home":{"finish":{"depth":-1}}""", """"home":{"wrong":"style"}""",
            """"home":{"assetId":"outside"}""", """"home":{"artwork":"custom"}""",
            """"home":{"enabled":true},"reset_home":true""", """"home":false""",
        )) {
            val result = ReaderGuideTool.run(before, obj("""{"action":"set_front","title":"Other",$fields}"""), context)
            assertFalse(result.ok, fields)
            assertEquals(before, result.book)
        }
    }

    @Test
    fun markupAndStyleStayInsideTheCover() {
        val css = """/* print */ @supports (display:grid) { .lede::after { content:"{art}" } }"""
        assertNull(design.copy(css = css, elements = """<aside class='example a'><h3>Title</h3><br/>Words</aside>""").problem())
        for (value in listOf(
            "</div>", "<script>1</script>", "<a>external</a>", "<img>", "<p onclick='run()'>x</p>",
            "<p class='outside' id='cover'>x</p>", "<div><span></div></span>", "<section>", "<br></br>", "X".repeat(3001),
        )) assertNotNull(design.copy(elements = value).problem(), value.take(40))
        for (value in listOf(
            "}</style>", "} body { color:red } .other {", "@import 'file';", "p { color:red", "p { /*",
            "p { background: URL(test) }", "a { mask: image-set('test' 1x) }", "x { fill: u\\72l(test) }",
            "p { content:'x\ny' }", "x".repeat(6001),
        )) assertNotNull(design.copy(css = value).problem(), value.take(40))
    }
}
