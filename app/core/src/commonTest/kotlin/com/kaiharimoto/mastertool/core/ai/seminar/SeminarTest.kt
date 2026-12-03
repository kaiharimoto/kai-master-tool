package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.Sync
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A seminar's model (kai, 2026-12): the log coalesces and is bounded, the timeline merges in time order, the file is forgiving. */
class SeminarTest {
    @Test
    fun aBurstOfOneEditIsOneEntry() {
        val log = SeminarLog()
        log.deckEdit(1_000, 14558127, "Ash Blossom & Joyous Spring", "Main", 0, 1)
        log.deckEdit(1_800, 14558127, "Ash Blossom & Joyous Spring", "Main", 1, 2)
        log.deckEdit(2_400, 14558127, "Ash Blossom & Joyous Spring", "Main", 2, 3)
        assertEquals(1, log.size)
        val e = log.events.single()
        assertEquals("+3 Ash Blossom & Joyous Spring to Main (now 3)", e.words)
        assertEquals(1_000, e.at, "the burst is dated by its start")
        assertEquals("0", e.refs[SeminarEvent.BEFORE])
        assertEquals("3", e.refs[SeminarEvent.AFTER])
        // Another card, or the same card later, is a new entry.
        log.deckEdit(3_000, 27204311, "Nibiru, the Primal Being", "Side", 2, 1)
        log.deckEdit(20_000, 14558127, "Ash Blossom & Joyous Spring", "Main", 3, 2)
        assertEquals(listOf("+3 Ash Blossom & Joyous Spring to Main (now 3)", "−1 Nibiru, the Primal Being from Side (now 1)", "−1 Ash Blossom & Joyous Spring from Main (now 2)"), log.events.map { it.words })
        // Added and taken out in a breath: kept as a trace, since that is often the lesson.
        log.deckEdit(21_000, 1, "Raigeki", "Main", 0, 1)
        log.deckEdit(21_500, 1, "Raigeki", "Main", 1, 0)
        assertEquals(4, log.size)
        assertEquals("Raigeki tried in Main, taken back (now 0)", log.events.last().words)
        log.deckEdit(40_000, 2, "Droll & Lock Bird", "Main", 2, 3)
        log.deckEdit(40_500, 2, "Droll & Lock Bird", "Main", 3, 4)
        log.deckEdit(41_000, 2, "Droll & Lock Bird", "Main", 4, 2)
        assertEquals("2 Droll & Lock Bird tried in Main, taken back (now 2)", log.events.last().words)
        // And on again past the trace: an ordinary edit once more.
        log.deckEdit(41_500, 2, "Droll & Lock Bird", "Main", 2, 3)
        assertEquals("+1 Droll & Lock Bird to Main (now 3)", log.events.last().words)
        assertEquals(6, log.size, "the trace stays: what comes after it is an entry of its own")
    }

    @Test
    fun theSameCardOpenedAgainAtOnceIsNotNews() {
        val log = SeminarLog()
        fun opened(at: Long, card: Int) = log.add(SeminarEvent(at, SeminarEvent.CARD_OPENED, "Opened $card", mapOf(SeminarEvent.CARD to card.toString())))
        opened(0, 1); opened(500, 1); opened(900, 2); opened(10_000, 2)
        assertEquals(listOf(0L, 900L, 10_000L), log.events.map { it.at })
        log.add(SeminarEvent(11_000, SeminarEvent.PAGE, "Duel")); log.add(SeminarEvent(11_200, SeminarEvent.PAGE, "Duel"))
        assertEquals(4, log.size)
    }

    @Test
    fun theLogIsBoundedAndSaysWhatItLeftOut() {
        val log = SeminarLog()
        repeat(SeminarLog.MOST + 5) { log.add(SeminarEvent(it * 10_000L, SeminarEvent.MARK, "Mark $it")) }
        assertEquals(SeminarLog.MOST, log.size)
        assertEquals(5, log.dropped)
    }

    private val seminar = Seminar(
        id = "s1", deck = "d1", deckName = "Labrynth",
        events = listOf(
            SeminarEvent(5_000, SeminarEvent.DECK_EDIT, "+1 Ash Blossom & Joyous Spring to Main (now 3)"),
            SeminarEvent(65_000, SeminarEvent.DUEL_MOVE, "Normal Summoned Lady Labrynth from hand 2 to monster zone 3"),
            SeminarEvent(70_000, SeminarEvent.MARK, "This matters"),
            SeminarEvent(3_725_000, SeminarEvent.DUEL_NOTE, "Kept the trap for their turn"),
        ),
        speech = listOf(SpeechSegment(5_000, 9_000, " The third Ash, because going second it is the out. "), SpeechSegment(60_000, 64_000, "Now a test hand.")),
    )

    @Test
    fun theTimelineMergesSpeechAndActionsInTimeOrder() {
        val text = SeminarTimeline.render(seminar)
        assertEquals(
            listOf(
                "[00:05–00:09] You: \"The third Ash, because going second it is the out.\"",
                "[00:05] Builder · +1 Ash Blossom & Joyous Spring to Main (now 3)",
                "[01:00–01:04] You: \"Now a test hand.\"",
                "[01:05] Duel · Normal Summoned Lady Labrynth from hand 2 to monster zone 3",
                "[01:10] Mark · This matters",
                "[1:02:05] Duel · Kept the trap for their turn",
            ),
            text.lines(),
        )
        // A window of it: only what began within.
        assertEquals(2, SeminarTimeline.lines(seminar, 60_000, 66_000).size)
        assertEquals("1:02:05", SeminarTimeline.moment(3_725_000))
    }

    @Test
    fun aLongSeminarIsReadInPartsOfWholeLines() {
        val long = seminar.copy(events = List(400) { SeminarEvent(it * 1_000L, SeminarEvent.DUEL_MOVE, "Move $it ".repeat(5)) }, speech = emptyList())
        val parts = SeminarTimeline.chunks(long, most = 2_000)
        assertTrue(parts.size > 5)
        assertTrue(parts.all { it.text.length <= 2_000 })
        assertEquals(SeminarTimeline.lines(long).size, parts.sumOf { it.text.lines().size }, "every line once")
        parts.zipWithNext().forEach { (a, b) -> assertEquals(a.to, b.from, "the parts meet") }
    }

    @Test
    fun theFileIsForgiving() {
        assertEquals(seminar, SeminarCodec.read(SeminarCodec.write(seminar)))
        // A newer build's file: unknown keys and an event of a kind this build does not know.
        val newer = """{"id":"s2","version":3,"deck":"d1","future":{"x":1},"events":[{"at":1,"kind":"hologram","words":"Something new","glow":true}]}"""
        val read = assertNotNull(SeminarCodec.read(newer))
        assertEquals("Something new", read.events.single().words)
        assertTrue("Note · Something new" in SeminarTimeline.render(read))
        assertNull(SeminarCodec.read("""{"deck":"d1"}"""), "no id, no seminar")
        assertNull(SeminarCodec.read("not json"))
        assertEquals(Transcription.NONE, read.transcription.state)
    }

    @Test
    fun theTextTravelsAndTheSoundStaysOnItsDevice() {
        val text = "ai/" + SeminarPaths.path("d1", "s1")
        assertNotNull(InboundPath.safe(text), "a seminar's text arrives by sync and restores from a backup")
        assertEquals(ConflictRule.NEWER, Sync.rule(text), "one device writes each seminar")
        val sound = SeminarPaths.audio("d1", "s1")
        assertTrue(sound.startsWith(SeminarPaths.AUDIO + "/"))
        assertTrue(SeminarPaths.AUDIO in InboundPath.DEVICE_FOLDERS)
        assertNull(InboundPath.safe(sound), "its sound never arrives from elsewhere")
        assertTrue(SeminarPaths.dir("d1") in DeckLearning.folders("d1"), "deleted with its deck")
        assertTrue(SeminarPaths.path("d1", "s1").startsWith(SeminarPaths.dir("d1") + "/"))
        assertFalse(SeminarPaths.path("../x", "s/../1").contains(".."), "an id is made safe")
    }
}
