package com.kaiharimoto.neue.ai.reader

import androidx.compose.ui.geometry.Rect
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideReferencesTest {
    private val book = GuideBook(
        "Test",
        chapters = listOf(
            GuideBook.Chapter("plan", "Game plan", "Start with Welcome.", listOf(
                GuideBook.Section("first", "Going first", listOf(
                    Block.Text("Set Welcome. Save Welcome for later.", id = "set"),
                    Block.Text("Activate [[Welcome Labrynth]].", id = "activate"),
                )),
                GuideBook.Section("second", "Going second", listOf(
                    Block.Text("Use Welcome against Knights.", id = "later"),
                )),
            )),
        ),
        cardAliases = mapOf("Welcome" to "Welcome Labrynth", "Knights" to "Phantom Knights"),
        archetypes = mapOf("Phantom Knights" to "A Rank 3 deck."),
    )
    private val index = GuideCardIndex.build(book) { if (it == "Welcome Labrynth") 15 else null }

    @Test
    fun mapNamesChaptersAndSectionsAndKeepsOneJumpPerPassage() {
        val card = guidePassages(book, index, 15)
        assertEquals(listOf("plan", "set", "activate", "later"), card.map { it.destination })
        assertEquals(listOf("plan", "first", "first", "second"), card.map { it.group })
        assertEquals("Game plan · Going first", card[1].heading)
        assertEquals("Activate Welcome Labrynth.", card[2].excerpt)
        assertEquals("later", guidePassages(book, index, index.archetypes.keys.single()).single().destination)
        assertTrue(guidePassages(book, index, 100).isEmpty())
    }

    private fun line(words: String, y: Float, x: Float = 0f) =
        Drawing.Text(Weight.REGULAR, 16f, x, y, words, 0f, 0f)

    private fun targets(vararg ops: Drawing.Op): List<Drawing.Tag> {
        val drawing = Drawing(352f, 100f, ops.toList())
        return guideWordTargets(layers(drawing), drawing.tags(), index) { o, start, end ->
            Rect(o.x + start * 8, o.baseline - 12, o.x + end * 8, o.baseline + 4)
        }
    }

    @Test
    fun wrappedCardAndArchetypeNamesKeepEachLinesOwnHitArea() {
        val links = targets(line("Set Welcome", 16f), line("Labrynth now.", 40f), line("Knights", 64f, 24f))
        assertEquals(
            listOf(
                Drawing.Tag("entry:15", 32f, 4f, 56f, 16f),
                Drawing.Tag("entry:15", 0f, 28f, 64f, 16f),
                Drawing.Tag("entry:-1", 24f, 52f, 56f, 16f),
            ),
            links,
        )
    }

    @Test
    fun aMultirowBlockCanFindItsPassageInArtOrWrappedWords() {
        val cards = Drawing(352f, 72f, listOf(Drawing.Artwork("Welcome Labrynth", 0f, 0f, 52f, 52f)))
        val text = Drawing(352f, 72f, listOf(line("Against Phantom", 16f), line("Knights", 40f)))
        assertTrue(cards.mentions(index, 15))
        assertFalse(cards.mentions(index, -1))
        assertTrue(text.mentions(index, -1))
        assertFalse(text.mentions(index, 15))
    }

    @Test
    fun clipsAndExistingLinksTakePriorityOverGeneratedTargets() {
        val links = targets(
            line("Welcome", 16f), Drawing.Tag("chapter:plan", 0f, 0f, 352f, 24f),
            line("Welcome", 40f), Drawing.Tag("card:Welcome Labrynth", 0f, 24f, 104f, 24f),
            Drawing.Clip(16f, 48f, 80f, 24f, listOf(line("Welcome", 64f))),
            Drawing.Faded(0f, listOf(line("Welcome", 88f))),
        )
        assertEquals(listOf(Drawing.Tag("entry:15", 16f, 52f, 40f, 16f)), links)
    }
}
