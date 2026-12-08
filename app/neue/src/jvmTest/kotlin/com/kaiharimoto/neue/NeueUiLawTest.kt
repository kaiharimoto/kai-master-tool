package com.kaiharimoto.neue

import androidx.compose.ui.graphics.Color
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuLook
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail

// Chrome's laws by name, as the failures and the named files' allowances say them.
private const val LINES = "boxes and lines"
private const val FILLS = "fills"
private const val PAPER = "paper on the page"
private const val ICONS = "icons"
private const val FAMILY = "one family"
private const val WEIGHTS = "two weights"
private const val SIZES = "three sizes"
private const val ALPHAS = "two fills, one quiet"
private const val CAPITALS = "no capitals"
private const val KIT = "Master UI's kit"

/**
 * Neue UI's law (`docs/neue-ui/NEUE-UI.md` §13). It reads every source file of `neue/`, `table/` and `guest/` (every source
 * set, tests aside) and **refuses** a breach of any of chrome's laws (slice 8; the counting ratchet of slices 2 to 7, and its
 * `tools/neue-ui/ratchet.json`, are gone).
 *
 * Content keeps its look (§11, §12): the files named for content — cards, foil, group markers, Ai's face, Chessy, slides,
 * the World's paint, zen, the dice, the cursor's own drawing — are outside the chrome laws, as Master UI's law test's
 * allow-lists were; the play marks' files may draw their lines; the kit's grounds are the only fills. Content that lives in
 * chrome's tree — a chart, a picture, a PDF's font — is in a file of its own named in [named] (the lead's ruling,
 * 2026-12-08), allowed exactly the laws its drawing needs and held to every other; a named file holds only that content.
 */
class NeueUiLawTest {

    private val roots = listOf(File("src"), File("../table/src"), File("../guest/src"))

    private val sources: List<File> =
        roots.flatMap { r -> r.listFiles().orEmpty().filter { it.isDirectory && it.name.endsWith("Main") } }
            .flatMap { File(it, "kotlin").walkTopDown().filter { f -> f.isFile && f.extension == "kt" }.toList() }

    /** Content (§11): what Neue UI does not touch. The inventory's list (`tools/neue-ui/inventory.py`), and the cursor's drawing. */
    /** Material's ground (MATERIAL.md §2) is drawn there alone, its two exceptions, colour and motion: the ground, never chrome. */
    private val content = Regex("""(/cards/|Foil|Holo|GroupMarkers|AiAvatar|/chessy/|Chessy|Takeover|Gift|SlidePaint|SlideColors|WorldPaint|GuideInk|/zen/|PetToys|/dice/|Dice|CardBack|IconPaint|DeskAvatar|/cursor/|MaterialGround|GroundPixels|MaterialSksl)""")

    /**
     * The marks on cards and play surfaces (§12): lines allowed, in these files alone. `builder/Pieces.kt` also draws a
     * section's landing ring and the bar where a carried card will land (the lead's ruling, 2026-12-08).
     */
    private val playMarks = setOf("Pieces.kt", "GroupMarkers.kt", "DuelTable.kt", "WindowFrame.kt", "WorldPaint.kt")

    /**
     * The marks on a card the duel draws (§12, `22-play-marks`), named, never a directory (the coordinator, 2026-12-08):
     * `cards/CardMarks.kt` may draw a monster's ATK/DEF plate (an ink plate, paper numerals, the one that does not battle at
     * quiet's strength), Set, a card's counts, a token's face (paper with an ink edge), the selected line for what has no
     * face, a card position's line drawing, and an empty zone's outline in ink12 or ink06 on a board Ai draws (the lead's
     * ruling, 2026-12-08). Lines, fills, paper and those alphas there alone; every other law still reads it.
     */
    private val cardMarks = setOf("CardMarks.kt")

    /**
     * The editor's marks over a slide (§12, the coordinator, 2026-12-08), named: `present/SlideMarks.kt` may draw the safe
     * margin, a selected element's outline, the resize and turning handles, the picked camera's frame, the snapping guides,
     * the marquee and a slide's edge on the page, in ink and paper and their alphas there alone. kai decides whether they stay.
     */
    private val slideMarks = setOf("SlideMarks.kt")

    /** The kit's grounds (§6.9, §6.10): the only `.background(` chrome has. */
    private val grounds = setOf("Grounds.kt")

    /** The theme, where the one family, its weights and its sizes are defined. */
    private val theme = setOf("NuType.kt", "Nu.kt", "NuWidths.kt")

    /** What a named file draws, and the laws that drawing needs: no other law is lifted for it. */
    private class Named(val laws: Set<String>, val draws: String)

    /**
     * Content in chrome's tree, file by file (the lead's ruling, 2026-12-08), by its path under `com/kaiharimoto/`. Each may
     * break only the laws listed, to draw only what its line says; [namedAllowancesAreExact] fails when one no longer needs a
     * law it is allowed.
     */
    private val named: Map<String, Named> = mapOf(
        "neue/shootout/ShootoutCharts.kt" to Named(setOf(LINES), "Shootout's charts: the rule at zero or the base rate, an estimate's square with its 80 % and 95 % ranges, the turn's draw as a hollow square, the agreement bar and the person's bar"),
        "neue/mapper/MapperCharts.kt" to Named(setOf(LINES), "the Mapper's charts: the boards' points by count (filled where unbeaten, the one in view ringed) and the training curves with their points"),
        "neue/ai/ChartMarks.kt" to Named(setOf(LINES, FILLS, ALPHAS), "the marks of a chart Ai writes in a reply: bars, lines and points, the fourth series' hatching, the value rules and the baseline in ink12, and the legend's swatches"),
        "neue/ai/ScoreCharts.kt" to Named(setOf(LINES, FILLS, ALPHAS), "Ai's scores: Test scores' puzzle scale, the ladder's bar on its ink25 track, and the living doc's session bars in ink, quiet and ink25 with ink12 rules and their legend's swatches"),
        "neue/duel/ReplayCharts.kt" to Named(setOf(LINES), "the replay's timeline (its steps, turn, phase and note marks, the review's marks, where it stands) and the misplays' monthly bar with its range"),
        "neue/ai/EvalPictures.kt" to Named(setOf(LINES, ALPHAS, FAMILY, WEIGHTS, SIZES, CAPITALS), "the decklist pictures Test scores shows a model, drawn as a person's notes, photo or screenshot would show a decklist: their own fonts, weights, sizes and capitals, rules, bands, shade and grain, black and white only"),
        "neue/ai/reader/DrawingView.kt" to Named(setOf(LINES, ALPHAS, SIZES), "the reader's guide's pictures, painted from the book's `Drawing`s as the PDF paints them: its rects, lines and paths in the theme's greys, its bands, and its words at the drawing's own sizes"),
        "neue/prep/DecklistPdf.kt" to Named(setOf(FAMILY), "the decklist sheet's PDF, set in the PDF's fonts (Inter and JetBrains Mono), as the siding guide is"),
        "neue/pages/GuideExport.kt" to Named(setOf(FAMILY), "the siding guide's PDF, kai's, set in the PDF's fonts (Inter and JetBrains Mono)"),
        "neue/ai/AiDocs.kt" to Named(setOf(FAMILY), "the PDFs of Ai's documents, set in the PDF's fonts (Inter and JetBrains Mono)"),
        "neue/shot/ShotDesigns.kt" to Named(setOf(FILLS), "the screenshot's picture: its filled planes, a group's band in its marker's colour and the ink rules and squares"),
        "neue/qr/QrCode.kt" to Named(setOf(LINES), "a QR code's picture: black modules on white with the quiet zone round them, in both looks"),
        "neue/art/CropMarks.kt" to Named(setOf(LINES, ALPHAS), "the crop box over a picture: paper at 72 % outside it, its ink edge with a paper line inside, and its four handles"),
        "neue/CrashReport.kt" to Named(setOf(FILLS, FAMILY, SIZES), "the crash report, drawn before and without the theme so it renders when the theme cannot: white ground, black words at 20, 14 and 12 sp, the trace in the platform's monospace"),
        "neue/WindowIcons.kt" to Named(setOf(ICONS), "the windows' icons for the system's title bar, taskbar and Dock: the app's mark, Ai's or the basic one"),
        "neue/shell/NeueMark.kt" to Named(setOf(LINES), "the app's basic mark, its logo: the ink square and its three paper cards, from the numbers `tools/neue/mark.py` writes into the icon files"),
    )

    private val File.unit: String get() = name.substringBefore('.') + ".kt"
    private val File.isContent: Boolean get() = content.containsMatchIn(invariantSeparatorsPath) && unit !in cardMarks
    private val File.key: String get() = canonicalFile.invariantSeparatorsPath.substringAfterLast("/app/")
    private fun File.isNamed(tail: String): Boolean = invariantSeparatorsPath.endsWith("/kotlin/com/kaiharimoto/$tail")
    /** Whether this file is named for content that needs [law] (`named`). */
    private fun File.mayBreak(law: String): Boolean = named.any { (tail, n) -> law in n.laws && isNamed(tail) }

    private class Law(val name: String, val pattern: Regex, val allowed: (File) -> Boolean = { false })

    private val laws: List<Law> = listOf(
        Law(LINES, Regex("""\.border\(|\bBorderStroke\(|\bdrawRect\(|\bdrawLine\(|\bdrawOutline\(|\bdrawPath\(|\bdrawRoundRect\(|\bdrawCircle\(|\bdrawArc\(|\bHRule\(|\bVRule\(""")) { it.unit in playMarks || it.unit in cardMarks || it.unit in slideMarks },
        Law(FILLS, Regex("""\.background\(""")) { it.unit in grounds || it.unit in cardMarks },
        // Paper painted straight onto the page: on Material it hides the ground. A surface stands on `hold()` or `recede()`,
        // or on nothing (the coordinator, 2026-12-08; MATERIAL.md §10). The screenshot's picture and Chessy's layers are content.
        Law(PAPER, Regex("""\.background\(\s*(?:\w+\.)*\w*\.?paper\b""")) { it.unit in grounds || it.unit in cardMarks },
        Law(ICONS, Regex("""\bImageVector\b|\bIcons\.[A-Z]|\bMuIcon\(|\bpainterResource\(|\bIcon\(|\bIconButton\(""")),
        Law(FAMILY, Regex("""FontFamily\.Monospace|\bjetbrainsmono_|\bMuType\.mono\(|\bMono\(|\.mono\b""")) { it.unit in theme },
        Law(WEIGHTS, Regex("""FontWeight\.(Bold|SemiBold|ExtraBold|Black|Thin|ExtraLight|Light|W[0-9]00)\b""")) { it.unit in theme },
        Law(SIZES, Regex("""\b(?!(?:12|14|20)\.sp\b)\d+(?:\.\d+)?f?\.sp\b|\bTextStyle\(""")) { it.unit in theme },
        Law(ALPHAS, Regex("""\.ink(25|12|06)\b|\.copy\(\s*alpha\s*=|\bInverted\(""")) { it.unit in theme || it.unit in grounds || it.unit in cardMarks || it.unit in slideMarks },
        Law(CAPITALS, Regex("""\.uppercase\(\)|MicroCaps\.of\(""")),
        Law(KIT, Regex("""\b(MuButton|MicroLink|MuInput|MuSelect|Segmented|WordToggle|MuSwitch|MuCheckbox|MuSlider|Stepper|MuTabs|MuDialog|MuDrawer|ToastBox|Kbd|Badge|Progress|Meter|Hatch|Breathe|Micro|MenuColumn)\(""")),
    )

    /**
     * `x.copy(alpha = …)` is a colour's alpha unless the file declares `x` with a type that is not a colour: an element's
     * state on a slide (`val built: ElementState`) carries an alpha of its own, which is no fill (the lead, 2026-12-08).
     * Nothing else is excused: an `x` with no declared type, or declared a `Color`, is held to the law.
     */
    private fun notAColour(file: File, before: String): Boolean {
        val receiver = Regex("""(\w+)\s*$""").find(before)?.groupValues?.get(1) ?: return false
        val type = Regex("""\b(?:val|var)\s+$receiver\s*:\s*([\w.]+)""").find(file.readText())?.groupValues?.get(1) ?: return false
        return type.substringAfterLast('.') != "Color"
    }

    /** Every breach of chrome's laws, a line each: `path:line · law · the line`. */
    private fun breaches(): List<String> = laws.flatMap { law ->
        sources.filter { !it.isContent && !law.allowed(it) && !it.mayBreak(law.name) }.flatMap { file ->
            file.readLines().flatMapIndexed { i, line ->
                val code = line.substringBefore("//")
                law.pattern.findAll(code)
                    .filterNot { law.name == ALPHAS && it.value.startsWith(".copy") && notAColour(file, code.substring(0, it.range.first)) }
                    .map { "${file.key}:${i + 1} · ${law.name} · ${line.trim()}" }.toList()
            }
        }
    } + lacking()

    /**
     * Characters chrome's strings use that Instrument Sans has not got (§3.3, §3.4): `✕ ✓ ▾ ⌘` and their kind are words now,
     * and a glyph the family lacks is an empty box on the Lounge's page.
     */
    private fun lacking(): List<String> {
        val font = com.kaiharimoto.mastertool.core.pdf.TrueType(File("../table/src/commonMain/composeResources/font/guide_instrumentsans_regular.ttf").readBytes())
        val literal = Regex(""""((?:[^"\\]|\\.)*)"""")
        return sources.filter { !it.isContent }.flatMap { file ->
            file.readLines().flatMapIndexed { i, line ->
                literal.findAll(line.substringBefore("//")).flatMap { m ->
                    com.kaiharimoto.mastertool.core.pdf.TrueType.codePoints(m.groupValues[1])
                        .filter { it > 127 && !Character.isWhitespace(it) && it != 0x200B && font.glyph(it) == 0 }
                        .map { "${file.key}:${i + 1} · glyphs the family lacks · ${String(Character.toChars(it))} in ${line.trim()}" }
                }.toList()
            }
        }
    }

    @Test
    fun theSourcesAreThere() {
        assertTrue(sources.size > 20, "Read ${sources.size} files; the test is looking in the wrong place")
    }

    /** Chrome keeps every law (slice 8): any breach outside content and the named files' own allowances fails. */
    @Test
    fun chromeKeepsEveryLaw() {
        val all = breaches()
        if (all.isNotEmpty()) fail("Neue UI's law (NEUE-UI §13), ${all.size} breaches:\n" + all.joinToString("\n"))
    }

    /** Each named file is where it is named and still breaks every law it is allowed, so no allowance is wider than its drawing. */
    @Test
    fun namedAllowancesAreExact() {
        val wide = buildList {
            for ((tail, n) in named) {
                val file = sources.singleOrNull { it.isNamed(tail) }
                if (file == null) { add("$tail is named in the law and is not there"); continue }
                for (law in laws.filter { it.name in n.laws }) {
                    if (file.readLines().none { law.pattern.containsMatchIn(it.substringBefore("//")) }) add("$tail is allowed '${law.name}' and no longer needs it")
                }
            }
        }
        assertTrue(wide.isEmpty(), "Take these out of the law's named files:\n" + wide.joinToString("\n"))
    }

    /** The precise alpha rule above reads a declared type, never a line's position: a colour's copy is still refused. */
    @Test
    fun anAlphaOnAColourIsStillRefused() {
        val file = File.createTempFile("law", ".kt")
        try {
            file.writeText("val built: ElementState = state(e)\nval tint: Color = c.ink\nval bare = c.ink\n")
            assertTrue(notAColour(file, "    built"))
            assertTrue(!notAColour(file, "    tint"))
            assertTrue(!notAColour(file, "    bare"))
            assertTrue(!notAColour(file, "    c.ink"))
        } finally {
            file.delete()
        }
    }

    /** The crash report renders when the theme cannot (CLAUDE.md): nothing of the kit or the theme in its file. */
    @Test
    fun theCrashReportIsThemeFree() {
        val file = sources.single { it.isNamed("neue/CrashReport.kt") }
        val reach = Regex("""com\.kaiharimoto\.neue\.(kit|theme)\b|\bNu\.colors\b|\bLocalNu\w*|\bNuTheme\b""")
        val hits = file.readLines().filter { reach.containsMatchIn(it.substringBefore("//")) }
        assertTrue(hits.isEmpty(), "CrashReport.kt reaches the kit or the theme:\n" + hits.joinToString("\n"))
    }

    /**
     * Contrast (§4, §10): every look's words over its ground, standard and High contrast — ink at 7 : 1 or better, quiet at
     * 4.5 : 1 or better — worked out as the screen shows them, the word's colour laid over the ground at its alpha.
     */
    @Test
    fun inkAndQuietClearTheirBarsOverEveryGround() {
        fun channel(v: Float): Double = if (v <= 0.04045f) v / 12.92 else Math.pow((v + 0.055) / 1.055, 2.4)
        fun luminance(c: Color): Double = 0.2126 * channel(c.red) + 0.7152 * channel(c.green) + 0.0722 * channel(c.blue)
        fun over(top: Color, under: Color) = Color(
            red = top.red * top.alpha + under.red * (1 - top.alpha),
            green = top.green * top.alpha + under.green * (1 - top.alpha),
            blue = top.blue * top.alpha + under.blue * (1 - top.alpha),
        )
        fun contrast(a: Color, b: Color): Double {
            val (hi, lo) = listOf(luminance(a), luminance(b)).sortedDescending()
            return (hi + 0.05) / (lo + 0.05)
        }
        // A ground that is not flat (Material) is held at the ends of its band too (MATERIAL.md §7): a grey of that luminance.
        fun grey(y: Float): Color {
            val v = if (y <= 0.0031308f) 12.92f * y else (1.055 * Math.pow(y.toDouble(), 1 / 2.4) - 0.055).toFloat()
            return Color(v, v, v)
        }
        val misses = buildList {
            for (look in NuLook.entries) for (high in listOf(false, true)) {
                val c = NuColors.of(look, high)
                val grounds = if (c.ground.bandLow == c.ground.bandHigh) listOf(c.paper) else listOf(c.paper, grey(c.ground.bandLow), grey(c.ground.bandHigh))
                for (ground in grounds) for ((name, colour, bar) in listOf(Triple("ink", c.ink, 7.0), Triple("quiet", c.quiet, 4.5))) {
                    val ratio = contrast(over(colour, ground), ground)
                    if (ratio < bar) add("$look${if (high) " high" else ""}: $name is ${"%.2f".format(ratio)}:1 over $ground, under $bar:1")
                }
            }
        }
        assertTrue(misses.isEmpty(), misses.joinToString("\n"))
    }

    /** The kit is the one place `.background(` lives, and its two grounds are paper and the veil (§6.9, §13). */
    @Test
    fun theGroundsAreTheOnlyFillsTheKitHas() {
        val kit = sources.filter { it.invariantSeparatorsPath.contains("/neue/kit/") && it.unit !in grounds }
        assertTrue(kit.isNotEmpty())
        val fills = kit.flatMap { f -> f.readLines().mapIndexedNotNull { i, l -> if (".background(" in l.substringBefore("//")) "${f.name}:${i + 1}" else null } }
        assertTrue(fills.isEmpty(), "the kit draws a fill outside its grounds:\n" + fills.joinToString("\n"))
    }

    // ---------------------------------------------------------------------------------------------- the old law, kept (§13)
    // Master UI's own law test went in slice 8; these of its rules stand, for every file, content's included, as before.

    /**
     * The files kai granted colour: the foil on a card's face, the markers the user draws on their own deck, Ai's face, a
     * slide's own paint, what Ai pins to a world's boards, Chessy's marks and gifts, the reader's guide's thumbnails, and
     * Material's ground. Each keeps every other law.
     */
    private val colourAllowed = setOf("Foil.kt", "Holo.kt", "GroupMarkers.kt", "AiAvatar.kt", "SlidePaint.kt", "SlideColors.kt", "WorldPaint.kt", "ChessyInk.kt", "TakeoverInk.kt", "GiftInk.kt", "GuideInk.kt", "MaterialGround.kt")

    /** Slides are the creator's content (kai, 1.0.70): rounded, shadowed and graded as the creator chooses, there alone. */
    private val slideAllowed = setOf("SlidePaint.kt", "SlideColors.kt")

    private data class Breach(val file: File, val line: Int, val text: String, val law: String) {
        override fun toString() = "${file.relativeTo(File("."))}:$line · $law · ${text.trim()}"
    }

    private fun scan(law: String, pattern: Regex, allowIn: Set<String> = emptySet()): List<Breach> =
        sources.filter { it.unit !in allowIn }.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                if (pattern.containsMatchIn(line.substringBefore("//"))) Breach(file, i + 1, line, law) else null
            }
        }

    private fun assertNone(breaches: List<Breach>) {
        if (breaches.isNotEmpty()) fail(breaches.joinToString("\n", prefix = "\n"))
    }

    /**
     * Words are never drawn in content's faint shades (I.3): `ink25`, `ink12` and `ink06` are lines and washes, under the
     * 4.5 : 1 a word needs. A glyph that carries no word (a `/` between crumbs, a `·`) may be drawn faint.
     */
    @Test
    fun wordsAreNeverFainterThanQuiet() {
        val call = Regex("""\b(NuText|Words|Label|Title|Figure)\(""")
        val faint = Regex("""color\s*=\s*[\w.]*\.ink(25|12|06)\b""")
        val literal = Regex("""\b(?:NuText|Words|Label|Title|Figure)\(\s*"([^"]*)"""")
        val breaches = sources.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                val code = line.substringBefore("//")
                if (!call.containsMatchIn(code) || !faint.containsMatchIn(code)) return@mapIndexedNotNull null
                val words = literal.find(code)?.groupValues?.get(1)
                if (words != null && words.none { it.isLetterOrDigit() } && !words.contains('$')) null
                else Breach(file, i + 1, line, "§4 · words at least quiet (4.5:1)")
            }
        }
        assertNone(breaches)
    }

    @Test
    fun zeroRadius() = assertNone(
        // and Chessy's speech box, round as the takeover's (kai, 2026-10), in her ink file
        scan("§1 · zero radius", Regex("""RoundedCornerShape|CircleShape|CutCornerShape|CornerRadius\(|drawRoundRect|clip\(\s*RoundedCorner"""), allowIn = slideAllowed + "ChessyInk.kt"),
    )

    @Test
    fun noDepth() = assertNone(
        // kai's one exception: a card floating in zen casts a shadow, drawn in that file alone.
        scan(
            "§1 · no shadows or blur",
            Regex("""\.shadow\(|shadowElevation|\.blur\(|BlurEffect|MaskFilter\.makeBlur|BlurMaskFilter|elevation\s*="""),
            allowIn = setOf("ZenShadows.kt") + slideAllowed,
        ),
    )

    @Test
    fun noGradientsOutsideTheColourFiles() = assertNone(
        scan("§1 · no gradients", Regex("""Brush\.(linear|radial|sweep|horizontal|vertical)Gradient"""), allowIn = colourAllowed),
    )

    @Test
    fun noColourLiterals() {
        // Black, white, and alphas of them — written as copies of Color.Black / Color.White.
        val literal = Regex("""Color\(\s*0x([0-9A-Fa-f]{8})\s*\)""")
        val breaches = sources.filter { it.unit !in colourAllowed }.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                literal.findAll(line.substringBefore("//")).map { it.groupValues[1].drop(2) }
                    .firstOrNull { !it.equals("000000", ignoreCase = true) && !it.equals("FFFFFF", ignoreCase = true) }
                    ?.let { Breach(file, i + 1, line, "§4 · two fills") }
            }
        } + scan(
            "§4 · two fills",
            Regex("""Color\.(Red|Green|Blue|Yellow|Cyan|Magenta|Gray|LightGray|DarkGray)\b|Color\(\s*red\s*=|Color\(\s*[0-9.]+f?\s*,"""),
            allowIn = colourAllowed,
        )
        assertNone(breaches)
    }

    @Test
    fun noMaterialDesign() = assertNone(
        scan("§13 · the family builds its own components", Regex("""import androidx\.compose\.material|MasterToolPalette|MasterToolTheme""")),
    )

    @Test
    fun noWeightBetweenMediumAndBold() = assertNone(
        scan("§3 · weights", Regex("""FontWeight\.(SemiBold|ExtraBold|Black|Thin|ExtraLight|Light|W600|W800|W900|W100|W200|W300)""")),
    )

    @Test
    fun noSpringsOrBounces() = assertNone(
        scan("§5 · no springs", Regex("""\bspring\(|Spring\.|FastOutSlowInEasing|scaleIn\(|scaleOut\(""")),
    )

    /**
     * Nothing moves by itself (§5), and kai waived that for named things only: the cards' lean, zen, the dice — and, in
     * Ai World (`docs/world/DESKTOP.md` §5.1, §12.3), Ai's avatar, in `DeskAvatar.kt` alone. Elsewhere in `neue/world/` a
     * window moves only under the person's hand: no animated offsets, no translation. Fades stay allowed.
     */
    @Test
    fun movementIsNamed() {
        val moving = Regex("""animateOffsetAsState|animateDpAsState|animateIntOffsetAsState|Animatable\([^)]*Offset|translationX|translationY""")
        val world = sources.filter { f -> f.invariantSeparatorsPath.contains("/neue/world/") && f.unit != "DeskAvatar.kt" }
        assertTrue(world.isNotEmpty(), "Read no files from neue/world/: the test is looking in the wrong place")
        val breaches = world.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                if (moving.containsMatchIn(line.substringBefore("//"))) Breach(file, i + 1, line, "§5 · only the named move (DeskAvatar.kt)") else null
            }
        }
        assertNone(breaches)
        // The avatar's file is where the movement is: if it stops moving, the waiver should go with it.
        val avatar = sources.firstOrNull { it.name == "DeskAvatar.kt" }
        assertTrue(avatar != null && "offset" in avatar.readText(), "DeskAvatar.kt is the one file in neue/world/ allowed to move")
    }

    @Test
    fun aQuietVoice() {
        // Exclamation marks and the Mac command glyph in string literals.
        val literal = Regex(""""([^"\\]|\\.)*"""")
        val breaches = sources.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                val code = line.substringBefore("//")
                literal.findAll(code).map { it.value }.firstOrNull { s ->
                    (s.contains("!") && !s.contains("!=") && s.trimEnd('"').endsWith("!")) || s.contains("⌘")
                }?.let { Breach(file, i + 1, line, "§9 · no exclamation marks, no ⌘") }
            }
        }
        assertNone(breaches)
    }
}
