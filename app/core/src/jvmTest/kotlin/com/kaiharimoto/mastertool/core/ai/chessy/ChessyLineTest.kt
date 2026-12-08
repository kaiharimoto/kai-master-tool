package com.kaiharimoto.mastertool.core.ai.chessy

import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.pdf.TrueType
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * chessy's line is set in JetBrains Mono alone (NEUE-UI §15): the app carries that face on every platform, the Lounge's
 * browser page included, and Compose falls back from a bundled family to nothing there. So every glyph of every line —
 * each mood's emoticon, both prompts and the caret — must be in both of its cuts.
 */
class ChessyLineTest {
    private fun cut(name: String) = TrueType(File("../table/src/commonMain/composeResources/font/$name.ttf").readBytes())

    private val cuts = mapOf("Regular" to cut("jetbrainsmono_regular"), "Medium" to cut("jetbrainsmono_medium"))

    @Test
    fun everyGlyphOfEveryLineIsJetBrainsMonos() {
        val lines = Expression.entries.flatMap { listOf(ChessyLine.line(it), ChessyLine.line(it, short = true)) }
        val missing = cuts.flatMap { (cut, font) ->
            lines.flatMap { line -> TrueType.codePoints(line).filter { font.glyph(it) == 0 }.map { "$cut lacks ${String(Character.toChars(it))} in $line" } }
        }.distinct()
        assertTrue(missing.isEmpty(), missing.joinToString("\n"))
    }

    @Test
    fun everyMoodWearsItsOwnFace() {
        val faces = Expression.entries.map(ChessyLine::of)
        assertEquals(Expression.entries.size, faces.toSet().size, "two moods wear one face: the line would not say which")
        assertTrue(faces.all { it.startsWith("(=^") }, "every face is hers: cat ears, (=^ … ^=)")
    }

    @Test
    fun theGlyphsMostKaomojiLeanOnAreRefused() {
        val refused = "･・≧≦⌒♡♥☆★♪"
        val used = Expression.entries.joinToString("") { ChessyLine.line(it) }
        assertTrue(used.none { it in refused }, "a face uses a glyph JetBrains Mono lacks")
    }

    @Test
    fun theLineIsTreatmentDStill() {
        assertEquals("chessy:~$ (=^·ω·^=)█", ChessyLine.line(Expression.IDLE))
        assertEquals("~$ (=^·ω·^=)█", ChessyLine.line(Expression.IDLE, short = true))
    }
}
