package com.kaiharimoto.neue

import androidx.compose.ui.text.font.FontWeight
import kotlin.test.Test
import kotlin.test.assertEquals

/** The update window's notes are words under their headings: their markdown is never seen (B1086). */
class ReleaseWordsTest {
    @Test
    fun theHeadingsAreMediumAndNoMarkIsLeft() {
        val said = releaseWords("## Fixes\n\n- *Undo* brings `it` back.\n- **Two**: more.\n\n**Decks**\n\nWords.")
        assertEquals("Fixes\n\n– Undo brings it back.\n– Two: more.\n\nDecks\n\nWords.", said.text)
        assertEquals(listOf("Fixes", "Decks"), said.spanStyles.map { said.text.substring(it.start, it.end) })
        assertEquals(setOf(FontWeight.Medium), said.spanStyles.map { it.item.fontWeight }.toSet())
    }

    @Test
    fun aReleaseWithNoNotesSaysSo() {
        assertEquals("No notes for this release.", releaseWords(" \n").text)
    }
}
