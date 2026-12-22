package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.pdf.LineCap
import com.kaiharimoto.mastertool.core.pdf.PdfDocument
import com.kaiharimoto.mastertool.core.pdf.PdfFont
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.PdfPage
import com.kaiharimoto.mastertool.core.pdf.PdfPath
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.ydk.Zlib
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * The app's own fonts, which every layout is measured with. A lane reads no file, so `ParityFixturesTest`, the package's one
 * reader, hands these in; a case that uses one holds its SHA-256, so a font changed changes the fixture.
 */
internal object ParityFonts {
    val NAMES = listOf("guide_instrumentsans_regular", "guide_instrumentsans_medium", "inter_regular", "inter_medium", "jetbrainsmono_regular", "jetbrainsmono_medium")

    /** Every file the lanes are handed: the PDF's six, and the bold the plain sheets are set in. */
    val FILES = NAMES + "inter_bold"
    var bytes: Map<String, ByteArray> = emptyMap()
    private val read = HashMap<String, TrueType>()

    /** A float as its bits, as every layout lane writes one. */
    fun bits(x: Float): JsonPrimitive = JsonPrimitive(x.toBits().toUInt().toString(16).padStart(8, '0'))

    fun of(name: String): TrueType = read.getOrPut(name) { TrueType(bytes.getValue(name)) }

    fun hashes(names: List<String> = NAMES): JsonObject = buildJsonObject { names.forEach { put(it, ParityJson.sha256(bytes.getValue(it))) } }
}

/*
 * R6.3, `pdf`: the font file as the app reads it (`TrueType`) and the PDF the app writes with it (`PdfDocument`). The app's
 * fonts are asked whole, by digest; the shapes a font may have beside theirs, and every operator of a page, on fonts of a few
 * glyphs made here, whose documents are compared byte for byte. A document is a list of steps both sides follow, its numbers
 * written as text.
 */
internal object ParityPdf {
    fun lanes(): List<ParityLane> = listOf(pdf())

    // ---- fonts made here -------------------------------------------------------------------------------------------------

    private fun be16(vararg n: Int): List<Int> = n.flatMap { listOf((it shr 8) and 0xFF, it and 0xFF) }
    private fun be32(vararg n: Int): List<Int> = n.flatMap { be16(it ushr 16, it and 0xFFFF) }

    private fun font(tables: List<Pair<String, List<Int>>>): String {
        var at = 12 + 16 * tables.size
        val head = be32(0x00010000) + be16(tables.size, 0, 0, 0)
        val dir = tables.flatMap { (tag, data) -> (tag.map { it.code } + be32(0, at, data.size)).also { at += data.size } }
        return hex((head + dir + tables.flatMap { it.second }).map { it.toByte() }.toByteArray())
    }

    private fun hex(b: ByteArray): String = b.joinToString("") { (it.toInt() and 0xFF).toString(16).padStart(2, '0') }
    private fun unhex(s: String): ByteArray = s.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    private val HEAD = "head" to be16(*IntArray(9)) + be16(1000) + be16(*IntArray(8)) + be16(-20, -250, 1100, 950)
    private val HHEA = "hhea" to be16(0, 0, 905, -212) + be16(*IntArray(13)) + be16(3)
    private val MAXP = "maxp" to be16(0, 1, 5)
    private val HMTX = "hmtx" to be16(500, 0, 611, 0, 333, 0, 0, 0)
    private val OS2 = "OS/2" to be16(2) + be16(*IntArray(43)) + be16(700)
    private val POST = "post" to be16(3, 0, -12, 0x8000) + be32(0, 1)

    /** `A`-`B` by a delta, `a`-`c` through the glyph array (one of them missing), and the closing segment. */
    private val FOUR = be16(4, 0, 0, 6, 0, 0, 0) + be16(0x42, 0x63, 0xFFFF) + be16(0) + be16(0x41, 0x61, 0xFFFF) + be16(1 - 0x41, 1, 1) + be16(0, 4, 0) + be16(3, 0, 1)
    private val TWELVE = be16(12, 0) + be32(0, 0, 2) + be32(0x20, 0x21, 1) + be32(0x1F0CF, 0x1F0D0, 3)

    private fun cmap(vararg subs: Triple<Int, Int, List<Int>>): Pair<String, List<Int>> {
        var at = 4 + 8 * subs.size
        return "cmap" to be16(0, subs.size) + subs.flatMap { (p, e, d) -> (be16(p, e) + be32(at)).also { at += d.size } } + subs.flatMap { it.third }
    }

    private val four = cmap(Triple(3, 1, FOUR))
    private val made: List<Pair<String, String>> = listOf(
        "every table" to font(listOf(HEAD, HHEA, MAXP, HMTX, OS2, POST, four)), "no OS/2 or post" to font(listOf(HEAD, HHEA, MAXP, HMTX, four)), "an old OS/2" to font(listOf(HEAD, HHEA, MAXP, HMTX, "OS/2" to be16(1) + be16(*IntArray(44)), four)),
        "format 12" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(3, 10, TWELVE)))), "both, 12 last" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(0, 3, FOUR), Triple(3, 10, TWELVE)))), "both, 12 first" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(0, 4, TWELVE), Triple(3, 1, FOUR)))),
        "two of format 4" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(3, 1, FOUR), Triple(0, 3, be16(4, 0, 0, 2, 0, 0, 0) + be16(0xFFFF, 0, 0xFFFF, 1, 0))))), "a symbol's map" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(3, 0, FOUR)))), "a Mac's map" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(1, 0, FOUR)))),
        "format 6" to font(listOf(HEAD, HHEA, MAXP, HMTX, cmap(Triple(3, 1, be16(6, 0, 0, 0, 0))))), "no head" to font(listOf(HHEA, MAXP, HMTX, four)), "no map" to font(listOf(HEAD, HHEA, MAXP, HMTX)), "no glyphs" to font(listOf(HEAD, HHEA, "maxp" to be16(0, 1, 0), HMTX, four)), "cut short" to font(listOf(HEAD, HHEA, MAXP, four, "hmtx" to be16(500))), "nothing" to "", "words" to "68656c6c6f",
    )

    private val texts = listOf("", "AB", "abc", "A b", " !", "\ud83c\udccf\ud83c\udcd0", "The quick brown fox, 1,234.5%", "\u00e9\u2019\u2014\u00d7 \u2212", "\u4e00")
    private val sizes = listOf("10.0", "7.5", "0.1", "30.24")

    private fun metrics(t: TrueType, last: Int): JsonElement = buildJsonObject {
        put("numbers", buildJsonArray { (listOf(t.unitsPerEm, t.ascent, t.descent, t.capHeight, t.glyphCount) + t.bbox.toList()).forEach { add(JsonPrimitive(it)) } })
        put("italic", ParityFonts.bits(t.italicAngle)); put("fixed", t.fixedPitch)
        // Every character the font draws, with its glyph and its width.
        val glyphs = StringBuilder()
        for (c in 0..last) { val g = t.glyph(c); if (g != 0) glyphs.append("$c $g ${t.advance(g)} ${t.advance1000(g)}\n") }
        put("glyphs", if (glyphs.length < 200) JsonPrimitive(glyphs.toString()) else JsonPrimitive(ParityJson.sha256(glyphs.toString().encodeToByteArray())))
        put("past", buildJsonArray { listOf(-1, t.glyphCount, 99999).forEach { add(JsonPrimitive(t.advance(it))) } })
        put("widths", buildJsonArray { texts.forEach { w -> sizes.forEach { s -> add(ParityFonts.bits(t.width(w, s.toFloat()))) } } })
        val f = PdfDocument().font(t)
        put("tracked", buildJsonArray { texts.forEach { w -> listOf("0", "0.35", "-1").forEach { k -> add(ParityFonts.bits(f.width(w, 10f, k.toFloat()))) } } })
        put("rises", buildJsonArray { sizes.forEach { s -> add(ParityFonts.bits(f.ascent(s.toFloat()))); add(ParityFonts.bits(f.capHeight(s.toFloat()))) } })
    }

    // ---- documents ---------------------------------------------------------------------------------------------------------

    /** A packing no library makes: the bytes from last to first. */
    private object Backwards : Zlib {
        override fun deflate(bytes: ByteArray): ByteArray = bytes.reversedArray()
        override fun inflate(bytes: ByteArray, limit: Int): ByteArray? = null
    }

    private class Drawn(val doc: PdfDocument, val fonts: List<PdfFont>, val images: List<PdfImage>) { val pages = ArrayList<PdfPage>() }

    private fun shape(p: PdfPath, steps: JsonArray) = steps.forEach { s ->
        val a = s as JsonArray
        fun f(i: Int) = a[i].jsonPrimitive.content.toFloat()
        when (a[0].jsonPrimitive.content) {
            "m" -> p.moveTo(f(1), f(2)); "l" -> p.lineTo(f(1), f(2)); "c" -> p.curveTo(f(1), f(2), f(3), f(4), f(5), f(6)); "h" -> p.close(); "o" -> p.circle(f(1), f(2), f(3))
            else -> p.polygon((1 until a.size step 2).map { f(it) to f(it + 1) })
        }
    }

    private fun draw(d: Drawn, page: PdfPage, steps: JsonArray) {
        for (s in steps) {
            val a = s as JsonArray
            fun t(i: Int) = a[i].jsonPrimitive.content
            fun f(i: Int) = t(i).toFloat()
            fun o(i: Int): Float? = if (a[i] is JsonNull) null else f(i)
            when (t(0)) {
                "rect" -> page.fillRect(f(1), f(2), f(3), f(4), f(5)); "rgb" -> page.fillRgb(f(1), f(2), f(3), f(4), a[5].jsonPrimitive.int)
                "box" -> page.strokeRect(f(1), f(2), f(3), f(4), f(5), f(6), o(7)); "line" -> page.line(f(1), f(2), f(3), f(4), f(5), f(6), o(7))
                "fill" -> page.fill(page.path { shape(this, a[1] as JsonArray) }, f(2)); "both" -> page.fillStroke(page.path { shape(this, a[1] as JsonArray) }, f(2), f(3), f(4))
                "stroke" -> page.stroke(page.path { shape(this, a[1] as JsonArray) }, f(2), f(3), o(4), LineCap.valueOf(t(5)), a[6].jsonPrimitive.content == "true")
                "clip" -> page.clip(f(1), f(2), f(3), f(4)) { draw(d, page, a[5] as JsonArray) }; "faded" -> page.faded(f(1)) { draw(d, page, a[2] as JsonArray) }
                "text" -> page.text(d.fonts[a[1].jsonPrimitive.int], f(2), f(3), f(4), t(5), f(6), f(7)); "image" -> page.image(d.images[a[1].jsonPrimitive.int], f(2), f(3), f(4), f(5))
                "link" -> page.link(f(1), f(2), f(3), f(4), d.pages[a[5].jsonPrimitive.int], f(6))
                else -> error(t(0))
            }
        }
    }

    private fun marks(d: Drawn, list: JsonArray): List<PdfDocument.Bookmark> = list.map { m ->
        val a = m as JsonArray
        PdfDocument.Bookmark(a[0].jsonPrimitive.content, d.pages[a[1].jsonPrimitive.int], a[2].jsonPrimitive.content.toFloat(), marks(d, a[3] as JsonArray))
    }

    private fun write(input: JsonObject, fonts: List<TrueType>): ByteArray {
        val doc = PdfDocument(if (input.getValue("packed").jsonPrimitive.content == "true") Backwards else null, input.getValue("title").jsonPrimitive.content, input.getValue("author").jsonPrimitive.content)
        val images = listOf(PdfImage(2, 1, byteArrayOf(1, 2, 3, 40, 50, 60)), PdfImage.jpeg(3, 4, "not a jpeg".encodeToByteArray()), PdfImage(2, 1, byteArrayOf(1, 2, 3, 40, 50, 60)))
        val d = Drawn(doc, fonts.map { doc.font(it) }, images)
        val pages = input.getValue("pages") as JsonArray
        pages.forEach { p -> val a = p as JsonArray; d.pages += doc.page(a[0].jsonPrimitive.content.toFloat(), a[1].jsonPrimitive.content.toFloat()) }
        pages.forEachIndexed { i, p -> draw(d, d.pages[i], (p as JsonArray)[2] as JsonArray) }
        doc.bookmarks += marks(d, input.getValue("marks") as JsonArray)
        check(doc.pageCount == pages.size)
        return doc.write()
    }

    private val shapes = """[["m","1","2"],["l","3.005","4"],["c","1","2","3","4","5","6.666"],["h"]]"""
    private val documents: List<Pair<String, String>> = listOf(
        "nothing" to """"pages":[],"marks":[]""", "an empty page" to """"pages":[["595.28","841.89",[]]],"marks":[]""",
        "every line and fill" to """"pages":[["200","100.5",[["rect","1","2","3","4","0"],["rect","-1.005","0.125","0.015","0.025","0.5"],["rgb","0","0","10","10",12362322],["rgb","0","0","1","1",0],["box","5","5","20","10","0","1",null],["box","5","5","20","10","0.88","0.5","2"],["line","0","0","9.999","9.994","0.3","0.25",null],["line","0","0","5","5","0","1","1.5"]]]],"marks":[]""",
        "every shape" to """"pages":[["100","100",[["fill",$shapes,"0.2"],["both",[["o","50","50","10"]],"1","0","0.75"],["stroke",[["p","1","1","2","2","3","1"]],"0","1",null,"BUTT",false],["stroke",$shapes,"0.4","2","3","ROUND",false],["stroke",$shapes,"0.4","2",null,"SQUARE",true],["stroke",$shapes,"0","1",null,"BUTT",true],["fill",[["p"]],"0"]]]],"marks":[]""",
        "words" to """"pages":[["100","100",[["text",0,"10","5","20","AB a","0","0"],["text",0,"10","5","30","","0","9"],["text",0,"10","5","30","A","0.5","0.35"],["text",1,"7.5","5","40"," !\ud83c\udccf","0","0.35"],["text",0,"10","5","50","b\u4e00","0","0"]]],["50","50",[["text",1,"10","0","0","!","0","1"]]]],"marks":[]""",
        "a spacing inside a clip" to """"pages":[["100","100",[["text",0,"10","5","20","A","0","1"],["clip","1","2","30","40",[["text",0,"10","5","20","A","0","2"],["faded","0.455",[["text",0,"10","5","20","A","0","2"],["text",0,"10","5","20","A","0","0"]]],["text",0,"10","5","20","A","0","2"]]],["text",0,"10","5","20","A","0","1"],["faded","-1",[]],["faded","2",[]],["faded","0.455",[]],["faded","0.29",[]]]]],"marks":[]""",
        "pictures" to """"pages":[["100","100",[["image",1,"0","0","10","10"],["image",0,"0.5","0","10","10"],["image",1,"5","5","1","1"]]],["100","100",[["image",2,"0","0","10","10"],["image",0,"0","0","10","10"]]]],"marks":[]""",
        "links and bookmarks" to """"pages":[["100","200",[["link","1","2","30","10.5",1,"0"],["link","1","20","30","10",0,"33.333"]]],["100","300",[["link","0","0","1","1",0,"5"]]]],"marks":[["One \u00e9\ud83c\udccf",0,"0",[["In",1,"10",[["Deep",1,"0",[]]]],["Last",0,"4.5",[]]]],["Two",1,"0",[]],["Three",0,"0",[["Only",0,"0",[]]]]]""",
    )

    private fun latin(b: ByteArray): JsonElement = JsonPrimitive(b.map { (it.toInt() and 0xFF).toChar() }.toCharArray().concatToString())

    private fun pdf(): ParityLane {
        val cases = ArrayList<ParityCase>()
        for (n in ParityFonts.NAMES) cases += ParityCase("the font $n", buildJsonObject { put("op", "app"); put("font", n); put("fonts", ParityFonts.hashes(listOf(n))); put("texts", ParityGuide.strs(texts)); put("sizes", ParityGuide.strs(sizes)) }, metrics(ParityFonts.of(n), 0x1FFFF))
        for ((n, h) in made) cases += ParityCase("a font with $n", buildJsonObject { put("op", "made"); put("font", h); put("texts", ParityGuide.strs(texts)); put("sizes", ParityGuide.strs(sizes)) }, ParityGuide.thrown { metrics(TrueType(unhex(h)), 0x1FFFF) })
        val two = listOf(made[0].second, made[4].second)
        for ((n, rest) in documents) for (packed in listOf(false, true)) {
            val input = Json.parseToJsonElement("""{"op":"document","title":"A (title) \u00e9","author":"","packed":$packed,"fonts":["${two[0]}","${two[1]}"],$rest}""") as JsonObject
            cases += ParityCase("a document of $n${if (packed) ", packed" else ""}", input, latin(write(input, two.map { TrueType(unhex(it)) })))
        }
        val many = (0x21..0x17F).filter { it !in 0x7F..0xA0 }.map { it.toChar() }.toCharArray().concatToString()
        val steps = buildJsonArray { add(buildJsonArray { listOf("text", "0", "9", "10", "20", many, "0", "0").forEach { add(JsonPrimitive(it)) } }); add(buildJsonArray { listOf("text", "1", "9", "10", "40", many, "0", "0").forEach { add(JsonPrimitive(it)) } }) }
        val names = listOf("guide_instrumentsans_regular", "jetbrainsmono_medium")
        val input = buildJsonObject { put("op", "appDocument"); put("title", ""); put("author", "a"); put("packed", false); put("fonts", ParityFonts.hashes(names)); put("names", ParityGuide.strs(names)); put("marks", JsonArray(emptyList())); put("pages", buildJsonArray { add(buildJsonArray { add(JsonPrimitive("595.28")); add(JsonPrimitive("841.89")); add(steps) }) }) }
        val file = write(input, names.map { ParityFonts.of(it) })
        cases += ParityCase("a document in the app's own fonts", input, buildJsonObject { put("bytes", file.size); put("sha256", ParityJson.sha256(file)) })
        val numbers = listOf("0", "-0.0", "0.004", "0.005", "0.015", "-0.005", "1.005", "12", "12.3", "12.345", "1e7", "123456.78", "-3.999", "3e9", "1e20")
        cases += ParityCase("numbers", buildJsonObject { put("op", "numbers"); put("numbers", ParityGuide.strs(numbers)) }, ParityGuide.strs(numbers.map { PdfPage.num(it.toFloat()) }))
        val sheet = PdfDocument().page()
        cases += ParityCase("a sheet of paper", buildJsonObject { put("op", "paper") }, buildJsonArray { add(ParityFonts.bits(sheet.width)); add(ParityFonts.bits(sheet.height)) })
        cases += ParityCase("a picture of the wrong size", buildJsonObject { put("op", "picture"); put("bytes", 5) }, ParityGuide.thrown { PdfImage(2, 1, ByteArray(5)); JsonNull })
        return ParityLane("pdf", "com.kaiharimoto.mastertool.core.pdf.TrueType, PdfDocument", cases)
    }
}
