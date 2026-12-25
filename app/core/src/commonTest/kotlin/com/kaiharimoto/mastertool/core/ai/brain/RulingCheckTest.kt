package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.2b: a ruling is shown with its source, and checked only by an engine position that plays it. */
class RulingCheckTest {
    private val ruling = Play("r1", Play.Kind.RULING, "Ash negates Branded Fusion's send", sources = listOf(Source("https://ygorganization.com/qa/123")))

    @Test
    fun aSourcedRulingIsShownWithItsOcgCaveat() {
        val r = RulingCheck.read(ruling, null)
        assertEquals(BrainState.SHOWN, r.state)
        assertTrue("OCG" in r.why, r.why)
        assertEquals(BrainState.SHOWN, RulingCheck.read(ruling.copy(sources = listOf(Source("Yugipedia: Ash Blossom"))), null).state)
        assertEquals(BrainState.SAID, RulingCheck.read(ruling.copy(sources = listOf(Source("a forum post"))), null).state)
    }

    @Test
    fun onlyAnEnginePositionThatPlaysItChecksItAndOneThatDoesNotNeverContradicts() {
        val played = LineReach.Reading.Ran(40, 40, 0, 0, emptyList(), true)
        assertEquals(BrainState.CHECKED, RulingCheck.read(ruling, played).state)
        val missed = LineReach.Reading.Ran(40, 10, 30, 0, emptyList(), true)
        val r = RulingCheck.read(ruling, missed)
        assertEquals(BrainState.SHOWN, r.state, "the engine may not encode it")
        assertTrue("may not encode" in r.why, r.why)
        assertEquals(BrainState.SHOWN, RulingCheck.read(ruling, LineReach.Reading.Uncheckable("Ash's effect isn't written")).state)
    }

    /** B689: one hand that decided of forty was enough. */
    @Test
    fun aPositionFewHandsDecidedIsNotChecked() {
        fun read(decided: Int, p: Play = ruling) = RulingCheck.read(p, LineReach.Reading.Ran(40, decided, 0, 40 - decided, emptyList(), true))
        for (few in listOf(0, 1, 19)) {
            assertEquals(BrainState.SHOWN, read(few).state)
            assertTrue("too few hands of its position decided to say ($few of 40)" in read(few).why, read(few).why)
        }
        assertEquals(BrainState.SAID, read(1, ruling.copy(sources = emptyList())).state)
        assertEquals(BrainState.CHECKED, read(20).state)
    }

    /** The review of 46658159: a ruling's position played through Ai's own unasked script is shown, never checked. */
    @Test
    fun aRulingCheckedThroughAisOwnScriptIsShown() {
        val book = com.kaiharimoto.mastertool.core.ai.playbook.Playbook("d1", listOf(ruling))
        val record = BrainCheck("p:r1", "ruling", com.kaiharimoto.mastertool.core.ai.playbook.LinePrint.of(ruling), "", BrainState.CHECKED.word, "an engine position plays it", 1, cards = listOf(14558127, 44362883))
        assertEquals(BrainState.CHECKED, BrainItems.of(book, checks = listOf(record)).single().state)
        val item = BrainItems.of(book, checks = listOf(record), aiScripts = { cards -> if (44362883 in cards) listOf("Branded Fusion") else emptyList() }).single()
        assertEquals(BrainState.SHOWN, item.state)
        assertTrue("Ai's script for Branded Fusion" in item.why, item.why)
        assertEquals(emptyList(), BrainChecks.read("""[{"item":"p:r1","kind":"ruling","print":"x","state":"checked","why":"w","at":1}]""").single().cards, "an older record reads")
    }
}
