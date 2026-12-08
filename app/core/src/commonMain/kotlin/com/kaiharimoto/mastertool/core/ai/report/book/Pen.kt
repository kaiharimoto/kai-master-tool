package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.layout.ArtFrame
import com.kaiharimoto.mastertool.core.layout.ArtWindow
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.siding.GuideFonts

/**
 * The book's one typeface family (FORMAT.md §1, §10, kai: "Let's go with Instrument Sans family"): Regular and Medium, the
 * bold slot pointing at Medium (nothing in the guide draws 700), and a fallback family — Inter — for the characters the
 * family lacks, set character by character. Every word, number and label in the PDF, the slides, the HTML and the reader is
 * set in it; its figures are tabular by default in the shipped cuts, so numbers line up without a font feature.
 */
class BookType(
    val regular: TrueType,
    val medium: TrueType,
    val bold: TrueType = medium,
    val fallbackRegular: TrueType? = null,
    val fallbackMedium: TrueType? = fallbackRegular,
) {
    companion object {
        /** The guide's files: `composeResources/font/guide_instrumentsans_{regular,medium}.ttf` in the app (`tools/fonts`). */
        const val REGULAR_FILE = "font/guide_instrumentsans_regular.ttf"
        const val MEDIUM_FILE = "font/guide_instrumentsans_medium.ttf"

        /** A book set in an older pair (tests, or a build before frame A): its sans, its monospace left out. */
        fun of(fonts: GuideFonts) = BookType(fonts.regular, fonts.medium, fonts.medium)
    }
}

/**
 * The guide's faces, measured from the book's one family ([BookType]). [mono] is the figures' role — numbers, folios,
 * counts — set in the family's regular face, whose default figures are tabular.
 */
class Faces(val regular: Face, val medium: Face, val bold: Face, val mono: Face) {
    val byWeight: Map<Weight, Face> = mapOf(Weight.REGULAR to regular, Weight.MEDIUM to medium, Weight.BOLD to bold, Weight.MONO to mono)

    /** The figures' face: the family's own, under the name every drawing already uses for them. */
    val figures: Face get() = mono

    companion object {
        fun of(type: BookType) = Faces(
            Face(Weight.REGULAR, type.regular, type.fallbackRegular),
            Face(Weight.MEDIUM, type.medium, type.fallbackMedium),
            Face(Weight.BOLD, type.bold, type.fallbackMedium),
            Face(Weight.MONO, type.regular, type.fallbackRegular),
        )

        fun of(fonts: GuideFonts) = of(BookType.of(fonts))
    }
}

/**
 * Words and cards set on an [Ink] on the guide's grid (frame A, FORMAT.md §2–§6): words hang from a grid line by their
 * capital's height, the same arithmetic whether the ink is a PDF page or a recording for the app and the HTML. Three sizes
 * ([BookGrid.Scale]), one family ([BookType]), black on white; the cards the only colour.
 */
class Pen(val faces: Faces, var ink: Ink, val deck: String, val grid: BookGrid = BookGrid.PHONE) {
    /** Who the names in `[[…]]` are: a set line draws each one's mark before it. None by default. */
    var marks: BookMarks = BookMarks.NONE

    val regular get() = faces.regular
    val medium get() = faces.medium
    val bold get() = faces.bold
    val mono get() = faces.mono

    /** The face a [type] is set in: a label is always Medium (§3). */
    fun face(type: BookGrid.Type): Face = faces.byWeight.getValue(type.weight)

    /** A baseline for a line of [type] whose line box starts at the grid line [lineTop]: the capital's top on the line. */
    fun baseline(lineTop: Float, type: BookGrid.Type, face: Face = face(type)): Float = lineTop + face.capHeight(type.size)

    /** Words broken into lines no wider than [width]; a word longer than the line is cut. */
    fun wrap(text: String, face: Face, size: Float, width: Float, tracking: Float = 0f): List<String> =
        wrapWith(clean(text), { face.width(it, size, tracking) }, width)

    /** The tracking [type] is set with: a big line a hundredth of an em tighter (§3). */
    fun tracking(type: BookGrid.Type): Float = if (type == grid.type.big) type.size * BookGrid.BIG_TRACKING else 0f

    /**
     * [text] at [type] from the grid line [lineTop], in [width]: each line's capital on its line, the next [BookGrid.Type.lead]
     * below (a wrapped label 16 below). `[[names]]` draw their marks and `**words**` set in Medium. The height it took, whole
     * lines: one line of any size takes one grid line.
     */
    fun set(
        text: String, x: Float, lineTop: Float, width: Float, type: BookGrid.Type,
        face: Face = face(type), gray: Float = INK, max: Int = Int.MAX_VALUE,
    ): Float {
        val lines = layout(text, width, type, face).take(max)
        lines.forEachIndexed { i, l -> line(l, x, lineTop + leadOf(type) * i, type, face, gray) }
        return heightOf(lines.size, type)
    }

    /** The height [text] takes [set] at [type] in [width], whole grid lines. */
    fun setHeight(text: String, width: Float, type: BookGrid.Type, face: Face = face(type), max: Int = Int.MAX_VALUE): Float =
        heightOf(minOf(layout(text, width, type, face).size, max), type)

    /** How many lines [text] makes at [type] in [width]. */
    fun lineCount(text: String, width: Float, type: BookGrid.Type, face: Face = face(type)): Int = layout(text, width, type, face).size

    /** The distance between two of [type]'s lines: its leading, a wrapped label's 16. */
    fun leadOf(type: BookGrid.Type): Float = if (type.weight == Weight.MEDIUM && type.size < 16f) type.wrapLead else type.lead

    /** [n] lines of [type] as the grid lines they take. */
    fun heightOf(n: Int, type: BookGrid.Type): Float = if (n <= 0) 0f else grid.linesOf(leadOf(type) * (n - 1) + BookGrid.LINE) * BookGrid.LINE

    /** [text] (paragraphs split on new lines) as laid-out lines: words, marks before named things, Medium for `**`. */
    fun layout(text: String, width: Float, type: BookGrid.Type, face: Face = face(type)): List<MarkedLine> {
        val medium = if (face.weight == Weight.REGULAR || face.weight == Weight.MONO) faces.medium else face
        return text.split('\n').filter { it.isNotBlank() }.flatMap { MarkedWords.lines(it, marks, face, medium, type.size, width, tracking(type)) }
    }

    /** One laid-out line in the line box from [lineTop]: each mark on the line (§6a), then its words. */
    fun line(l: MarkedLine, x: Float, lineTop: Float, type: BookGrid.Type, face: Face = face(type), gray: Float = INK) {
        val base = baseline(lineTop, type, face)
        val medium = if (face.weight == Weight.REGULAR || face.weight == Weight.MONO) faces.medium else face
        l.runs.forEach { r ->
            when (r) {
                is MarkedRun.Words -> {
                    val f = if (r.medium) medium else face
                    ink.text(f, type.size, x + r.x, base, r.text, gray, tracking(type))
                    // A reference: a place a reader can touch that goes where it names (the PDF links it, the page and the reader too).
                    if (r.link != null) ink.tag("link:${r.link}", x + r.x, lineTop, f.width(r.text, type.size, tracking(type)), BookGrid.LINE)
                }
                is MarkedRun.Mark -> BookMarks.draw(ink, r.mark, x + r.x, base, face.capHeight(type.size))
            }
        }
    }

    /** One line of words right-aligned at [right]. */
    fun right(text: String, right: Float, lineTop: Float, type: BookGrid.Type, face: Face = face(type), gray: Float = INK) {
        val t = clean(text)
        ink.text(face, type.size, right - face.width(t, type.size, tracking(type)), baseline(lineTop, type, face), t, gray, tracking(type))
    }

    /** A label (12 Medium) from the grid line [lineTop]: what names a block, above it (§3). The height it took. */
    fun label(text: String, x: Float, lineTop: Float, width: Float = Float.MAX_VALUE): Float = set(text, x, lineTop, width, grid.type.label)

    fun fit(text: String, face: Face, size: Float, width: Float): String {
        if (face.width(text, size) <= width) return text
        var t = text
        while (t.isNotEmpty() && face.width("$t…", size) > width) t = t.dropLast(1)
        return "${t.trimEnd()}…"
    }

    // ---- the three kinds of card picture (§6) ---------------------------------------------------------------------

    /** (b) The printed card on a field, [w] wide at the card's shape; a place a reader can touch. [set] fades it into the back. */
    fun printed(name: String, x: Float, top: Float, w: Float, set: Boolean = false) {
        val h = w * CARD
        ink.group("card") {
            ink.card(name, x, top, w, h)
            if (set) setFade(x, top, w, h)
        }
        ink.tag("card:$name", x, top, w, h)
    }

    /**
     * kai's card back faded in over a set card (§6b): nothing above 40 % of its height, all of it below 75 %, a smoothstep
     * between — drawn as one-point bands of the back, each at the fade's opacity at its middle, so every painter draws it
     * with the alpha it has (no gradient).
     */
    fun setFade(x: Float, top: Float, w: Float, h: Float) {
        val from = h * FADE_FROM
        val to = h * FADE_TO
        var y = from
        while (y < to) {
            val band = minOf(1f, to - y)
            val a = fade((y + band / 2) / h)
            if (a > 0.005f) ink.clip(x, top + y, w, band) { ink.faded(a) { ink.back(x, top, w, h) } }
            y += band
        }
        ink.clip(x, top + to, w, h - to) { ink.back(x, top, w, h) }
    }

    /** (c) A card's square art alone, [w] on a side: no frame, no bands. */
    fun square(name: String, x: Float, top: Float, w: Float) {
        ink.group("card") { ink.artwork(name, x, top, w, w) }
        ink.tag("card:$name", x, top, w, w)
    }

    /** A card's name short enough to sit under a small picture: "Arianna", "Lady Labrynth", "Stovie Torbie". */
    fun short(name: String): String {
        val at = listOf(" the ", " of ").map { name.indexOf(it) }.filter { it > 0 }.minOrNull()
        val s = if (at != null) name.substring(0, at) else name
        // The deck's own name is the reader's already: "Big Welcome Labrynth" is Big Welcome, "Lady Labrynth" is Lady.
        val words = s.split(' ')
        val kept = words.filterNot { it.equals(deck, ignoreCase = true) }
        return if (kept.isNotEmpty() && kept.size < words.size) kept.joinToString(" ") else s
    }

    /** [draw] recorded at (0, 0) for [width]: the picture as a [Drawing], its height what [draw] returns. */
    fun record(width: Float, draw: Pen.() -> Float): Drawing {
        val rec = RecordingInk()
        val pen = Pen(faces, rec, deck, grid).also { it.marks = marks }
        val h = pen.draw()
        return rec.drawing(width, h)
    }

    companion object {
        /** A card's 1 : 1.4583 (the printed card's 813 : 1185). */
        const val CARD = 1.4583f

        const val INK = 0f
        const val PAPER = 1f

        /** Where a set card's back begins to show, and where it is whole (§6b). */
        const val FADE_FROM = 0.40f
        const val FADE_TO = 0.75f

        /** The set card's back at [t] of its height, 0 to 1: a smoothstep from [FADE_FROM] to [FADE_TO]. */
        fun fade(t: Float): Float {
            val u = ((t - FADE_FROM) / (FADE_TO - FADE_FROM)).coerceIn(0f, 1f)
            return u * u * (3 - 2 * u)
        }

        fun two(n: Int) = n.toString().padStart(2, '0')

        /** Markup a reader should not see: `[[Card]]` is the card's name, `**x**` is x. */
        fun clean(text: String): String = text.replace("[[", "").replace("]]", "").replace("**", "")

        /** A card with no picture writes its name at the label's size, Medium — or not at all. */
        const val PLACEHOLDER = 12f

        /**
         * The lines of [name] a card with no picture writes in its [w] × [h] box, at [PLACEHOLDER]: every word whole and every
         * line inside the box, or none at all — the name is beside the picture already.
         */
        fun placeholder(name: String, measure: (String) -> Float, w: Float, h: Float): List<String> {
            val room = w - 6
            if (name.split(' ').any { it.isNotEmpty() && measure(it) > room }) return emptyList()
            val lines = wrapWith(name, measure, room)
            return if (lines.size * 16f + 4f <= h) lines else emptyList()
        }

        /** Words broken into lines no wider than [width] as [measure] measures them. */
        fun wrapWith(text: String, measure: (String) -> Float, width: Float): List<String> {
            val out = mutableListOf<String>()
            text.split('\n').forEach { para ->
                var line = ""
                para.split(' ').filter { it.isNotEmpty() }.forEach { word ->
                    val trial = if (line.isEmpty()) word else "$line $word"
                    if (measure(trial) <= width) {
                        line = trial
                    } else {
                        if (line.isNotEmpty()) out += line
                        var rest = word
                        while (measure(rest) > width && rest.length > 1) {
                            var cut = rest.length - 1
                            while (cut > 1 && measure(rest.substring(0, cut)) > width) cut--
                            out += rest.substring(0, cut)
                            rest = rest.substring(cut)
                        }
                        line = rest
                    }
                }
                if (line.isNotEmpty()) out += line
            }
            return out
        }

        /**
         * Where to draw a whole card so its art window covers the box ([x], [top], [w], [h]): the
         * card's own x, top, width and height, the rest to be clipped away.
         */
        fun coverArt(x: Float, top: Float, w: Float, h: Float): FloatArray {
            val win = ArtWindow.of(ArtFrame.STANDARD)
            val winW = win.right - win.left
            val winH = (win.bottom - win.top) * CARD
            val cardW = maxOf(w / winW, h / winH)
            val cardH = cardW * CARD
            val cx = x + w / 2 - (win.left + winW / 2) * cardW
            val cy = top + h / 2 - (win.top + (win.bottom - win.top) / 2) * cardH
            return floatArrayOf(cx, cy, cardW, cardH)
        }
    }
}
