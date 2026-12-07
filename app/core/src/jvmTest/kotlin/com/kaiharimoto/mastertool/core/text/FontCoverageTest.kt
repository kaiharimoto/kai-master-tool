package com.kaiharimoto.mastertool.core.text

import com.kaiharimoto.mastertool.core.pdf.TrueType
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The family is one font (NEUE-UI §3.4): Compose has no fallback from one bundled family to another, so a character
 * Instrument Sans lacks is an empty box on the Lounge's browser page. Every character the card pool's names use
 * (`tools/fonts/card_name_chars.txt`) and the figures' signs are in both cuts — borrowed from Inter by
 * `tools/fonts/instrument_sans.py` where the family has none.
 */
class FontCoverageTest {
    private fun cut(name: String) = TrueType(File("../table/src/commonMain/composeResources/font/$name.ttf").readBytes())

    private val cuts = mapOf(
        "Regular" to cut("guide_instrumentsans_regular"),
        "Medium" to cut("guide_instrumentsans_medium"),
    )

    private val names: String = File("../../tools/fonts/card_name_chars.txt").readLines()
        .filterNot { it.startsWith("#") }.joinToString("")

    @Test
    fun everyCharacterOfTheCardPoolsNamesIsInBothCuts() {
        assertTrue(names.length > 60, "read ${names.length} characters: the list is not where the test looks")
        val missing = cuts.flatMap { (cut, font) ->
            TrueType.codePoints(names).filter { font.glyph(it) == 0 }.map { "$cut lacks U+${it.toString(16).uppercase().padStart(4, '0')} ${String(Character.toChars(it))}" }
        }
        assertTrue(missing.isEmpty(), missing.joinToString("\n"))
    }

    @Test
    fun theFiguresSignsAreInBothCuts() {
        // A minus, a range, an approximation, a tolerance, a bound (§3.2, §6.15), and the separators the kit sets.
        val signs = "−–—≈±≥≤%·…→←↑↓×‹›"
        val missing = cuts.flatMap { (cut, font) -> TrueType.codePoints(signs).filter { font.glyph(it) == 0 }.map { "$cut lacks ${String(Character.toChars(it))}" } }
        assertTrue(missing.isEmpty(), missing.joinToString("\n"))
    }
}
