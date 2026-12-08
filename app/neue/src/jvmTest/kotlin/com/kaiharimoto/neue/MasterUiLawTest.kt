package com.kaiharimoto.neue

import androidx.compose.ui.graphics.Color
import com.kaiharimoto.neue.theme.MuColors
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * Master UI's linter (`check.mjs`), for Kotlin: it reads every source file in
 * Neue and fails on the things §15 forbids. The kit's own linter reads CSS and
 * TSX; this is the same list of laws, spelled the way Compose spells them.
 *
 * Only the files kai granted may name a colour: the foil on a card's face (content,
 * §17), the markers the user draws on their own deck, Ai's face (1.0.52), drawn in its
 * character's colours, a slide's own paint (1.0.70), and what Ai pins to a world's
 * boards (1.0.97, `WorldPaint.kt`: "ink, with colour as content" — a chart's series, a
 * web's groups, a heatmap's shades). The boards keep every other law: square, flat.
 * Chessy's marks (kai, 2026-10, `ChessyInk.kt`) wear her colours as Ai's wear Ai's. Material's ground (kai, 2026-12-08,
 * `MaterialGround.kt`) is the third look's own colour, under the page.
 */
class MasterUiLawTest {

    // Every source set's Kotlin: the shared code and each platform's own (1.0.20), Neue's, the table's, which
    // Neue draws with and the Lounge's browser table is (`:table`), and the Lounge's page (`:guest`, docs/LOUNGE.md).
    private val root = File("src")
    private val roots = listOf(root, File("../table/src"), File("../guest/src"))
    // Chessy's gifts (kai, 1.1.31: a crystal heart "that glistens prismatically", a cupcake, a polaroid) are content, as card art is.
    // The reader's guide's card thumbnails wear their frame's colours (frame A, FORMAT.md §6a), in `GuideInk.kt` alone.
    private val colourAllowed = setOf("Foil.kt", "Holo.kt", "GroupMarkers.kt", "AiAvatar.kt", "SlidePaint.kt", "SlideColors.kt", "WorldPaint.kt", "ChessyInk.kt", "TakeoverInk.kt", "GiftInk.kt", "GuideInk.kt", "MaterialGround.kt")

    /**
     * Slides are the creator's content (kai, 1.0.70: "slides are content: full colour"): what
     * Present draws *on a slide* may be rounded, shadowed and graded as the creator chooses,
     * in the slide painter's files alone. The editor around the slide keeps every law.
     */
    private val slideAllowed = setOf("SlidePaint.kt", "SlideColors.kt")

    private val sources: List<File> =
        roots.flatMap { r -> r.listFiles().orEmpty().filter { it.isDirectory && it.name.endsWith("Main") } }
            .flatMap { File(it, "kotlin").walkTopDown().filter { f -> f.isFile && f.extension == "kt" }.toList() }

    /** A file's name for the allow-lists: a platform's half of `ZenShadows.kt` (`ZenShadows.jvm.kt`) is still that file. */
    private val File.unit: String get() = name.substringBefore('.') + ".kt"

    private data class Breach(val file: File, val line: Int, val text: String, val law: String) {
        override fun toString() = "${file.relativeTo(File("."))}:$line · $law · ${text.trim()}"
    }

    private fun scan(law: String, pattern: Regex, allowIn: Set<String> = emptySet()): List<Breach> =
        sources.filter { it.unit !in allowIn }.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                val code = line.substringBefore("//")
                if (pattern.containsMatchIn(code)) Breach(file, i + 1, line, law) else null
            }
        }

    private fun assertNone(breaches: List<Breach>) {
        if (breaches.isNotEmpty()) fail(breaches.joinToString("\n", prefix = "\n"))
    }

    /**
     * Contrast (Phase I, I.3): every step of the ramp clears the bar `Mu.kt` gives it, on both fills and in both ramps,
     * worked out as the screen shows it — the step's ink laid over its paper at its alpha, then WCAG's relative luminance.
     */
    @Test
    fun everyStepOfTheRampClearsItsBar() {
        fun channel(v: Float): Double = if (v <= 0.04045f) v / 12.92 else Math.pow((v + 0.055) / 1.055, 2.4)
        fun luminance(c: Color): Double = 0.2126 * channel(c.red) + 0.7152 * channel(c.green) + 0.0722 * channel(c.blue)
        fun over(top: Color, under: Color): Color = Color(
            red = top.red * top.alpha + under.red * (1 - top.alpha),
            green = top.green * top.alpha + under.green * (1 - top.alpha),
            blue = top.blue * top.alpha + under.blue * (1 - top.alpha),
        )
        fun contrast(a: Color, b: Color): Double {
            val (hi, lo) = listOf(luminance(a), luminance(b)).sortedDescending()
            return (hi + 0.05) / (lo + 0.05)
        }
        val bars = listOf<Triple<String, (MuColors) -> Color, Double>>(
            Triple("ink (text)", { it.ink }, 7.0),
            Triple("ink70 (body text)", { it.ink70 }, 7.0),
            Triple("ink45 (small text)", { it.ink45 }, 4.5),
            Triple("ink25 (a control's outline)", { it.ink25 }, 3.0),
        )
        val misses = buildList {
            for (ink in listOf(false, true)) for (high in listOf(false, true)) {
                val c = MuColors.of(ink, high)
                for ((step, of, bar) in bars) {
                    val ratio = contrast(over(of(c), c.paper), c.paper)
                    if (ratio < bar) add("${if (ink) "ink" else "paper"}${if (high) " high" else ""}: $step is ${"%.2f".format(ratio)}:1, under $bar:1")
                }
            }
        }
        assertTrue(misses.isEmpty(), misses.joinToString("\n"))
    }

    /**
     * Words are never drawn fainter than the small-text step (I.3): `ink25`, `ink12` and `ink06` are outlines, hairlines and
     * washes, under the 4.5:1 a word needs. A glyph that carries no word (a `/` between crumbs, a `·`) may be drawn faint.
     */
    @Test
    fun wordsAreNeverFainterThanSmallText() {
        val call = Regex("""\b(MuText|Small|Micro|Mono|Body|Numeral|RowText|Help|Hint|H1|H2)\(""")
        val faint = Regex("""color\s*=\s*[\w.]*\.ink(25|12|06)\b""")
        val literal = Regex("""\b(?:MuText|Small|Micro|Mono|Body|Numeral|RowText|Help|Hint|H1|H2)\(\s*"([^"]*)"""")
        val breaches = sources.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                val code = line.substringBefore("//")
                if (!call.containsMatchIn(code) || !faint.containsMatchIn(code)) return@mapIndexedNotNull null
                val words = literal.find(code)?.groupValues?.get(1)
                if (words != null && words.none { it.isLetterOrDigit() } && !words.contains('$')) null
                else Breach(file, i + 1, line, "§5 · words at least ink45 (4.5:1)")
            }
        }
        assertNone(breaches)
    }

    @Test
    fun theSourcesAreThere() {
        assertTrue(sources.size > 20, "Read ${sources.size} files from ${root.absolutePath}; the test is looking in the wrong place")
    }

    @Test
    fun zeroRadius() = assertNone(
        // and Chessy's speech box, round as the takeover's (kai, 2026-10: "apply the same text box styling"), in her ink file
        scan("§1 law 2 · zero radius", Regex("""RoundedCornerShape|CircleShape|CutCornerShape|CornerRadius\(|drawRoundRect|clip\(\s*RoundedCorner"""), allowIn = slideAllowed + "ChessyInk.kt"),
    )

    @Test
    fun noDepth() = assertNone(
        // kai's one exception: a card floating in zen casts a shadow, drawn in that file alone.
        scan(
            "§1 law 3 · no shadows or blur",
            Regex("""\.shadow\(|shadowElevation|\.blur\(|BlurEffect|MaskFilter\.makeBlur|BlurMaskFilter|elevation\s*="""),
            allowIn = setOf("ZenShadows.kt") + slideAllowed,
        ),
    )

    @Test
    fun noGradientsOutsideTheFoil() = assertNone(
        scan("§1 law 3 · no gradients", Regex("""Brush\.(linear|radial|sweep|horizontal|vertical)Gradient"""), allowIn = colourAllowed),
    )

    @Test
    fun twoFillsOnly() {
        // Black, white, and alphas of them — written as copies of Color.Black / Color.White.
        val literal = Regex("""Color\(\s*0x([0-9A-Fa-f]{8})\s*\)""")
        val breaches = sources.filter { it.unit !in colourAllowed }.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                literal.findAll(line.substringBefore("//")).map { it.groupValues[1].uppercase().drop(2) }
                    .firstOrNull { it != "000000" && it != "FFFFFF" }
                    ?.let { Breach(file, i + 1, line, "§1 law 1 · two fills") }
            }
        } + scan(
            "§1 law 1 · two fills",
            Regex("""Color\.(Red|Green|Blue|Yellow|Cyan|Magenta|Gray|LightGray|DarkGray)\b|Color\(\s*red\s*=|Color\(\s*[0-9.]+f?\s*,"""),
            allowIn = colourAllowed,
        )
        assertNone(breaches)
    }

    @Test
    fun noMaterial() = assertNone(
        scan("§15 · the family builds its own components", Regex("""import androidx\.compose\.material|MasterToolPalette|MasterToolTheme""")),
    )

    @Test
    fun weightsAre400500And700() = assertNone(
        scan("§3 · weights", Regex("""FontWeight\.(SemiBold|ExtraBold|Black|Thin|ExtraLight|Light|W600|W800|W900|W100|W200|W300)""")),
    )

    @Test
    fun noSpringsOrBounces() = assertNone(
        scan("§7 · one easing, no springs", Regex("""\bspring\(|Spring\.|FastOutSlowInEasing|scaleIn\(|scaleOut\(""")),
    )

    /**
     * Nothing moves by itself (§7), and kai waived that for named things only: the cards' lean, zen, the dice — and, in
     * Ai World (1.1.x, `docs/world/DESKTOP.md` §5.1, §12.3), Ai's avatar, in `DeskAvatar.kt` alone. Elsewhere in
     * `neue/world/` a window moves only under the person's hand: no animated offsets, no translation. Fades stay allowed.
     */
    @Test
    fun movementIsNamed() {
        val moving = Regex("""animateOffsetAsState|animateDpAsState|animateIntOffsetAsState|Animatable\([^)]*Offset|translationX|translationY""")
        val world = sources.filter { f -> f.invariantSeparatorsPath.contains("/neue/world/") && f.unit != "DeskAvatar.kt" }
        assertTrue(world.isNotEmpty(), "Read no files from neue/world/: the test is looking in the wrong place")
        val breaches = world.flatMap { file ->
            file.readLines().mapIndexedNotNull { i, line ->
                if (moving.containsMatchIn(line.substringBefore("//"))) Breach(file, i + 1, line, "§7 · only the named move (DeskAvatar.kt)") else null
            }
        }
        assertNone(breaches)
        // The avatar's file is where the movement is: if it stops moving, the waiver should go with it.
        val avatar = sources.firstOrNull { it.name == "DeskAvatar.kt" }
        assertTrue(avatar != null && "offset" in avatar.readText(), "DeskAvatar.kt is the one file in neue/world/ allowed to move")
    }

    @Test
    fun aQuietVoice() {
        // Exclamation marks and the Mac command glyph in string literals (§9).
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
