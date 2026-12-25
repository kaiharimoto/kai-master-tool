package com.kaiharimoto.mastertool.core.update

import com.kaiharimoto.mastertool.core.update.ReleaseNotesText.Line
import kotlin.test.Test
import kotlin.test.assertEquals

class ReleaseNotesTextTest {
    /** Stars, `#`s and backticks are for the release's page: the window says the words (B1086). */
    @Test
    fun notesArePlainWordsUnderTheirHeadings() {
        val notes = """
            # Made up 1.2.3

            - **Windows:** `made-up-1.2.3.msi`. Installs for *your* user.
            - **Linux:** `made-up.deb`.

            ---

            ## Fixes

            **Decks**

            - **The *Undo* of `groups`** brings a group back. (B1)
              It keeps its colour.
            1. Close the app.
            2. Open it.

            Words over
            two lines, 2 * 3 of them.
        """.trimIndent()
        assertEquals(
            listOf(
                Line("Made up 1.2.3", heading = true), Line(""),
                Line("– Windows: made-up-1.2.3.msi. Installs for your user."), Line("– Linux: made-up.deb."), Line(""),
                Line("Fixes", heading = true), Line(""),
                Line("Decks", heading = true), Line(""),
                Line("– The Undo of groups brings a group back. (B1) It keeps its colour."), Line(""),
                Line("1. Close the app."), Line("2. Open it."), Line(""),
                Line("Words over two lines, 2 * 3 of them."),
            ),
            ReleaseNotesText.lines(notes),
        )
    }

    @Test
    fun aTableIsItsRowsAndNothingIsNothing() {
        assertEquals(
            listOf(Line("Switch · Default"), Line("Studies · off")),
            ReleaseNotesText.lines("| Switch | Default |\n|---|---|\n| **Studies** | off |"),
        )
        assertEquals(emptyList(), ReleaseNotesText.lines(" \n\n---\n"))
    }
}
