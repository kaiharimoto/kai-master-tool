package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Every place that makes a deck or a web of words from outside the app (a file, a code, a decklist handed to Ai) asks the one
 * limit, `tooMany()`, within the few lines after it. What is in the library already is never asked: it is the person's own.
 */
class DeckLimitLawTest {
    private val reads = Regex("""\b(YdkCodec\.parse|YdkeCodec\.decode|DeckCodes\.read|DeckQr\.read|WebCodec\.read|CardWords\.deckList)\(""")

    /** The readers themselves, and the Lounge's, which has a tighter limit of its own (`LoungeDecks.tooLarge`). */
    private val own = setOf("DeckQr.kt", "DeckExports.kt", "WebCodec.kt", "LoungeDecks.kt")

    @Test
    fun everyDeckFromOutsideAsksTheOneLimit() {
        val roots = listOf("../core/src", "../builder/src", "../table/src", "../guest/src", "../androidApp/src", "src").map(::File).filter { it.isDirectory }
        val files = roots.flatMap { root -> root.walkTopDown().filter { f -> f.isFile && f.extension == "kt" && f.invariantSeparatorsPath.split('/').none { it.endsWith("Test") } } }
        val wrong = mutableListOf<String>()
        val met = mutableListOf<String>()
        val readers = mutableSetOf<String>()
        for (file in files) {
            val lines = file.readLines()
            lines.forEachIndexed { i, line ->
                if (!reads.containsMatchIn(line) || line.trimStart().startsWith("*") || line.trimStart().startsWith("//")) return@forEachIndexed
                if (file.name in own) {
                    readers += file.name
                    return@forEachIndexed
                }
                met += file.name
                if (lines.subList(i, minOf(i + 15, lines.size)).none { "tooMany()" in it }) wrong += "${file.name}:${i + 1}"
            }
        }
        assertTrue(wrong.isEmpty(), "These make a deck of any size: $wrong")
        assertEquals(setOf("DeckBuilderState.kt", "AiWebs.kt", "AiDeckTools.kt", "Webs.kt", "FormatPage.kt", "MemoryGuardRunner.kt"), met.toSet())
        assertEquals(own, readers, "each of them still reads one")
    }
}
