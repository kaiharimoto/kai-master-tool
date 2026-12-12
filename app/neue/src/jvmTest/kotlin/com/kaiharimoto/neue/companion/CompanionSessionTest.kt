package com.kaiharimoto.neue.companion

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

class CompanionSessionTest {
    private fun at(millis: Long) = RoundInstant(60_000L + millis, 1_000_000L + millis)

    @Test
    fun timerStartsOnTapAndCountsPastZeroWithoutTickUpdates() {
        val idle = RoundTimer()
        assertTrue(idle.fresh)
        assertEquals("50:00", roundTime(idle.secondsAt(at(30_000))))
        val timer = idle.toggle(at(30_000))
        assertTrue(timer.running)
        assertEquals("49:59", roundTime(timer.secondsAt(at(31_000))))
        assertEquals("00:01", roundTime(timer.secondsAt(at(3_029_999))))
        assertEquals("00:00", roundTime(timer.secondsAt(at(3_030_000))))
        assertEquals("−00:01", roundTime(timer.secondsAt(at(3_031_000))))
        assertEquals("−03:23", roundTime(timer.secondsAt(at(3_233_000))))
        assertEquals("00:37", roundTime(timer.copy(extension = 4).secondsAt(at(3_233_000))))
        assertEquals(idle, timer.copy(extension = 4).reset())
    }

    @Test
    fun pauseKeepsFractionsAndRecoveringFromRebootUsesTheWallClock() {
        val paused = RoundTimer(60).toggle(at(0)).toggle(at(2_990))
        assertFalse(paused.running)
        assertEquals(2_990L, paused.elapsedAt(at(90_000)))
        val running = paused.toggle(at(90_000))
        assertEquals("59:57", roundTime(running.secondsAt(at(90_010))))
        assertEquals(3_010L, running.elapsedAt(at(90_020).copy(wall = 0)))
        assertEquals(9_990L, running.elapsedAt(at(97_000).copy(elapsed = 100)))
        assertEquals(2_990L, running.elapsedAt(RoundInstant(10, 0)))
        assertFailsWith<IllegalArgumentException> { RoundTimer(0) }
        assertFailsWith<IllegalArgumentException> { RoundTimer(1000) }
    }

    @Test
    fun lifeHistoryBothPlayersAndUndoAcrossGamesLeaveClockAndNotesAlone() {
        val start = CompanionSession(timer = RoundTimer(40).toggle(at(0)), notes = "Round 3", savedDeckId = "a", look = "dark")
        val first = start.change(Player.ME, LifeChange.SUBTRACT, 1250, at(30_000))
        assertEquals(LifeTotals(6750, 8000), first.totals)
        assertEquals(2370L, first.history.single().seconds)
        assertEquals("You  8000  −1250  →  6750", first.description(0))
        val next = first.change(Player.OTHER, LifeChange.ADD, 750, at(50_000))
        assertEquals(LifeTotals(6750, 8750), next.totals)
        val set = next.change(Player.OTHER, LifeChange.SET, 7777, at(60_000))
        val half = set.change(Player.OTHER, LifeChange.HALF, 0, at(65_000))
        assertEquals(LifeTotals(6750, 3888), half.totals)
        val end = half.change(Player.ME, LifeChange.SUBTRACT, 9999, at(70_000))
        assertEquals(LifeTotals(0, 3888), end.totals)
        assertSame(end, end.change(Player.ME, LifeChange.SUBTRACT, 200, at(90_000)))
        val game = end.nextGame(at(120_000))
        assertEquals(LifeTotals(game = 2), game.totals)
        assertEquals(start.timer, game.timer)
        assertEquals(start.notes, game.notes)
        assertEquals(end, game.undo())
        assertEquals(half, game.undo().undo())
        assertEquals(start.copy(timer = RoundTimer(40)), game.newMatch())
    }

    @Test
    fun savedDeckSelectionUsesIdsAndBuilderKeepsUnsavedChangesAndAllSections() {
        val built = Deck(listOf(CardId(1)), listOf(CardId(2)), listOf(CardId(3), CardId(3)))
        val saved = built.copy(side = listOf(CardId(4)))
        val entries = listOf(DeckEntry("a", "Lab", Deck.EMPTY, 0, 1), DeckEntry("b", "Lab", saved, 0, 2))
        assertSame(saved, companionDeck(built, entries, "b"))
        assertSame(built, companionDeck(built, entries, null))
        assertNull(companionDeck(built, entries, "deleted"))
    }

    @Test
    fun localSessionRestoresATimerAndKeepsUnknownVersionsIntact() {
        val directory = Files.createTempDirectory("companion").toFile()
        try {
            val file = File(directory, "match.json")
            val store = CompanionFile(file)
            assertEquals(CompanionSession(), store.read())
            val session = CompanionSession(
                timer = RoundTimer(45, extension = 2).toggle(at(0)),
                notes = "Round 2\nTable 19", savedDeckId = "exact", look = "material",
            ).change(Player.OTHER, LifeChange.SUBTRACT, 2450, at(300))
            store.write(session)
            val loaded = CompanionFile(file).read()
            assertEquals(session, loaded)
            assertEquals("−02:00", roundTime(loaded.timer.secondsAt(at(49 * 60_000L))))
            store.write(loaded.copy(notes = "Revised"))
            assertEquals("Revised", store.read().notes)
            val future = """{"version":2}"""
            file.writeText(future)
            assertFailsWith<IllegalArgumentException> { store.read() }
            assertEquals(future, file.readText())
        } finally {
            directory.deleteRecursively()
        }
    }
}
