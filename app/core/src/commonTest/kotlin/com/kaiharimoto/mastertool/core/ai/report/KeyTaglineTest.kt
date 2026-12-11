package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class KeyTaglineTest {
    private val names = List(40) { if (it < 3) "Starter" else "Other" }
    private val roles = listOf(
        ReaderGuide.Role("Engine", listOf(ReaderGuide.RoleCard("Other"))),
        ReaderGuide.Role("Starters", listOf(ReaderGuide.RoleCard("Starter"))),
    )
    private val facts = GuideFacts.of(roles, names)

    @Test fun oldBooksKeepTheirActualNamedStarterRole() {
        val legacy = assertNotNull(GuideBook.read("""{"title":"Before taglines"}"""))
        val line = assertNotNull(legacy.keyTagline.resolve(facts))
        assertEquals(GuideFacts.percent(GuideFacts.odds(3, 40, 5)), line.value)
        assertTrue(line.computed)
        assertFalse("keyTagline" in GuideBook.write(legacy))
        assertNull(legacy.keyTagline.resolve(GuideFacts.of(emptyList(), names)))
    }

    @Test fun templatesReadTheCurrentDeckAndRespectTheHandSize() {
        val second = KeyTagline(KeyTagline.STARTER_SECOND, text = "Starter by my first draw")
        assertEquals(GuideFacts.percent(GuideFacts.odds(3, 40, 6)), second.resolve(facts)?.value)
        assertEquals("Starter by my first draw", second.resolve(facts)?.text)
        assertEquals("41", KeyTagline(KeyTagline.DECK_SIZE).resolve(GuideFacts.of(roles, names + "Other"))?.value)
        assertNull(KeyTagline(KeyTagline.DECK_SIZE).resolve(GuideFacts.of(emptyList(), null)))
        assertNull(KeyTagline(KeyTagline.NONE).resolve(facts))
    }

    @Test fun aCustomFigureOrLineOfTextTravelsWithTheBook() {
        val custom = KeyTagline(KeyTagline.CUSTOM, text = "Turn-zero access", value = "62.3%")
        val book = GuideBook("A deck", keyTagline = custom)
        val roundTrip = assertNotNull(GuideBook.read(GuideBook.write(book)))
        assertEquals(custom, GuideBook.forExport(roundTrip).keyTagline)
        val line = assertNotNull(custom.resolve(GuideFacts.of(emptyList(), null)))
        assertEquals("62.3%", line.value)
        assertFalse(line.computed)
        assertEquals("", custom.copy(value = "").resolve(facts)?.value)
        assertNotNull(custom.copy(text = "").problem())
        assertNull(custom.copy(template = "future_type").resolve(facts))
    }
}
