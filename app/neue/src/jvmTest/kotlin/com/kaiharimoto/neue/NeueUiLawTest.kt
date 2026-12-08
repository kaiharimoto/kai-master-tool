package com.kaiharimoto.neue

import androidx.compose.ui.graphics.Color
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuLook
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * Neue UI's law (`docs/neue-ui/NEUE-UI.md` §13), in **counting mode** until slice 8 (`docs/neue-ui/PLAN.md` §1): it reads
 * every source file of `neue/`, `table/` and `guest/` (every source set, tests aside), counts each law's breaches by file, and
 * fails when any count **rises** above the one committed in `tools/neue-ui/ratchet.json`. A slice that removes breaches
 * lowers the file (run with `-Dneue.ratchet.write=true`, or edit it); a count that falls is reported, never a failure, so
 * a branch that lands first never breaks another. Slice 8 sets every count to zero and this test refuses for good.
 *
 * Content keeps its look (§11, §12): the files named for content — cards, foil, group markers, Ai's face, Chessy, slides,
 * the World's paint, zen, the dice, the cursor's own drawing — are outside the chrome laws, as Master UI's law test's
 * allow-lists were; the play marks' files may draw their lines; the kit's grounds are the only fills.
 */
class NeueUiLawTest {

    private val roots = listOf(File("src"), File("../table/src"), File("../guest/src"))
    private val ratchet = File("../../tools/neue-ui/ratchet.json")

    private val sources: List<File> =
        roots.flatMap { r -> r.listFiles().orEmpty().filter { it.isDirectory && it.name.endsWith("Main") } }
            .flatMap { File(it, "kotlin").walkTopDown().filter { f -> f.isFile && f.extension == "kt" }.toList() }

    /** Content (§11): what Neue UI does not touch. The inventory's list (`tools/neue-ui/inventory.py`), and the cursor's drawing. */
    /** Material's ground (MATERIAL.md §2) is drawn there alone, its two exceptions, colour and motion: the ground, never chrome. */
    private val content = Regex("""(/cards/|Foil|Holo|GroupMarkers|AiAvatar|/chessy/|Chessy|Takeover|Gift|SlidePaint|SlideColors|WorldPaint|GuideInk|/zen/|PetToys|/dice/|Dice|CardBack|IconPaint|DeskAvatar|/cursor/|MaterialGround|GroundPixels|MaterialSksl)""")

    /** The marks on cards and play surfaces (§12): lines allowed, in these files alone. */
    private val playMarks = setOf("Pieces.kt", "GroupMarkers.kt", "DuelTable.kt", "WindowFrame.kt", "WorldPaint.kt")

    /**
     * The marks on a card the duel draws (§12, `22-play-marks`), named, never a directory (the coordinator, 2026-12-08):
     * `cards/CardMarks.kt` may draw a monster's ATK/DEF plate (an ink plate, paper numerals, the one that does not battle at
     * quiet's strength), Set, a card's counts, a token's face (paper with an ink edge) and the selected line for what has no
     * face. Lines, fills, paper and that one alpha there alone; every other law still reads it.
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

    private val File.unit: String get() = name.substringBefore('.') + ".kt"
    private val File.isContent: Boolean get() = content.containsMatchIn(invariantSeparatorsPath) && unit !in cardMarks
    /** A file's name in the ratchet: its path from `app/`, `neue/src/…`, `table/src/…`, `guest/src/…`. */
    private val File.key: String get() = canonicalFile.invariantSeparatorsPath.substringAfterLast("/app/")

    private class Law(val name: String, val pattern: Regex, val allowed: (File) -> Boolean = { false })

    private val laws: List<Law> = listOf(
        Law("boxes and lines", Regex("""\.border\(|\bBorderStroke\(|\bdrawRect\(|\bdrawLine\(|\bdrawOutline\(|\bdrawPath\(|\bdrawRoundRect\(|\bdrawCircle\(|\bdrawArc\(|\bHRule\(|\bVRule\(""")) { it.unit in playMarks || it.unit in cardMarks || it.unit in slideMarks },
        Law("fills", Regex("""\.background\(""")) { it.unit in grounds || it.unit in cardMarks },
        // Paper painted straight onto the page: on Material it hides the ground. A surface stands on `hold()` or `recede()`,
        // or on nothing (the coordinator, 2026-12-08; MATERIAL.md §10). The screenshot's picture and Chessy's layers are content.
        Law("paper on the page", Regex("""\.background\(\s*(?:\w+\.)*\w*\.?paper\b""")) { it.unit in grounds || it.unit in cardMarks },
        Law("icons", Regex("""\bImageVector\b|\bIcons\.[A-Z]|\bMuIcon\(|\bpainterResource\(|\bIcon\(|\bIconButton\(""")),
        Law("one family", Regex("""FontFamily\.Monospace|\bjetbrainsmono_|\bMuType\.mono\(|\bMono\(|\.mono\b""")) { it.unit in theme },
        Law("two weights", Regex("""FontWeight\.(Bold|SemiBold|ExtraBold|Black|Thin|ExtraLight|Light|W[0-9]00)\b""")) { it.unit in theme },
        Law("three sizes", Regex("""\b(?!(?:12|14|20)\.sp\b)\d+(?:\.\d+)?f?\.sp\b|\bTextStyle\(""")) { it.unit in theme },
        Law("two fills, one quiet", Regex("""\.ink(25|12|06)\b|\.copy\(\s*alpha\s*=|\bInverted\(""")) { it.unit in theme || it.unit in grounds || it.unit in cardMarks || it.unit in slideMarks },
        Law("no capitals", Regex("""\.uppercase\(\)|MicroCaps\.of\(""")),
        Law("Master UI's kit", Regex("""\b(MuButton|MicroLink|MuInput|MuSelect|Segmented|WordToggle|MuSwitch|MuCheckbox|MuSlider|Stepper|MuTabs|MuDialog|MuDrawer|ToastBox|Kbd|Badge|Progress|Meter|Hatch|Breathe|Micro|MenuColumn)\(""")),
    )

    /** Each law's breaches, by file (chrome only), as the ratchet file keeps them. */
    private fun counts(): Map<String, Map<String, Int>> = laws.associate { law ->
        law.name to sources.asSequence()
            .filter { !it.isContent && !law.allowed(it) }
            .mapNotNull { file ->
                val n = file.readLines().sumOf { line -> law.pattern.findAll(line.substringBefore("//")).count() }
                if (n > 0) file.key to n else null
            }
            .toMap(sortedMapOf())
    } + ("glyphs the family lacks" to lacking())

    /**
     * Characters chrome's strings use that Instrument Sans has not got (§3.3, §3.4): `✕ ✓ ▾ ⌘` and their kind are words now,
     * and a glyph the family lacks is an empty box on the Lounge's page. Counted, so they only go.
     */
    private fun lacking(): Map<String, Int> {
        val font = com.kaiharimoto.mastertool.core.pdf.TrueType(File("../table/src/commonMain/composeResources/font/guide_instrumentsans_regular.ttf").readBytes())
        val literal = Regex(""""((?:[^"\\]|\\.)*)"""")
        return sources.asSequence().filter { !it.isContent }.mapNotNull { file ->
            val n = file.readLines().sumOf { line ->
                literal.findAll(line.substringBefore("//")).sumOf { m ->
                    com.kaiharimoto.mastertool.core.pdf.TrueType.codePoints(m.groupValues[1]).count { it > 127 && !Character.isWhitespace(it) && it != 0x200B && font.glyph(it) == 0 }
                }
            }
            if (n > 0) file.key to n else null
        }.toMap(sortedMapOf())
    }

    @Test
    fun theSourcesAreThere() {
        assertTrue(sources.size > 20, "Read ${sources.size} files; the test is looking in the wrong place")
        assertTrue(ratchet.isFile, "The ratchet is at ${ratchet.absolutePath}")
    }

    /** The ratchet (PLAN §1): no law's breaches rise in any file. Lower counts are reported for the file to follow. */
    @Test
    fun noLawsBreachesRise() {
        val now = counts()
        if (System.getProperty("neue.ratchet.write") == "true") {
            ratchet.writeText(write(now))
            return
        }
        val kept = read(ratchet.readText())
        val rises = mutableListOf<String>()
        val falls = mutableListOf<String>()
        for ((law, files) in now) {
            val was = kept[law].orEmpty()
            for ((file, n) in files) {
                val allowed = was[file] ?: 0
                if (n > allowed) rises += "$law · $file: $n, the ratchet allows $allowed"
                else if (n < allowed) falls += "$law · $file: $n (was $allowed)"
            }
            for ((file, allowed) in was) if (file !in files && allowed > 0) falls += "$law · $file: 0 (was $allowed)"
        }
        if (falls.isNotEmpty()) println("Neue UI's ratchet can be lowered (-Dneue.ratchet.write=true):\n" + falls.joinToString("\n"))
        if (rises.isNotEmpty()) fail("Neue UI's law: breaches rose (NEUE-UI §13; tools/neue-ui/ratchet.json):\n" + rises.joinToString("\n"))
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

    // The ratchet file: { "law": { "path": count, … }, … }, sorted, one entry a line, so a merge conflict is a line's.
    private fun write(all: Map<String, Map<String, Int>>): String = buildString {
        append("{\n")
        all.entries.forEachIndexed { i, (law, files) ->
            append("  \"").append(law).append("\": {")
            if (files.isEmpty()) append("}") else {
                append("\n")
                files.entries.forEachIndexed { j, (file, n) ->
                    append("    \"").append(file).append("\": ").append(n).append(if (j < files.size - 1) ",\n" else "\n")
                }
                append("  }")
            }
            append(if (i < all.size - 1) ",\n" else "\n")
        }
        append("}\n")
    }

    private fun read(text: String): Map<String, Map<String, Int>> {
        val out = linkedMapOf<String, MutableMap<String, Int>>()
        var law: String? = null
        val lawLine = Regex("""^\s*"([^"]+)":\s*\{\s*(\})?""")
        val fileLine = Regex("""^\s*"([^"]+)":\s*(\d+)""")
        text.lines().forEach { line ->
            val f = fileLine.find(line)
            val l = lawLine.find(line)
            when {
                f != null && law != null -> out.getValue(law!!)[f.groupValues[1]] = f.groupValues[2].toInt()
                l != null -> {
                    law = l.groupValues[1]
                    out.getOrPut(law!!) { linkedMapOf() }
                    if (l.groupValues[2].isNotEmpty()) law = null
                }
            }
        }
        return out
    }
}
