package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.duel.effects.FxAsked
import com.kaiharimoto.mastertool.core.duel.effects.FxAsks
import com.kaiharimoto.mastertool.core.duel.effects.FxRequest
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** O.4e: card effects under a crew's profile — within its budget, who asked kept, and a check through Ai's script said. */
class EffectsUnderProfileTest {
    private fun req(id: String, vararg cards: Int) = FxRequest(id, 1L, "chat", "x", "d1", cards.toList())

    @Test
    fun aProfileAsksWithinItsBudgetAndIsKeptAsTheAsker() {
        var doc = FxAsked()
        val (a, words) = FxAsks.goProfile(doc, req("r1", 1, 2), "c1", budget = 3)
        doc = assertNotNull(a, words)
        assertEquals(listOf("profile:c1", "profile:c1"), doc.asks.map { it.asker })
        assertTrue(FxAsks.byProfile(doc.of(1)))
        assertEquals(2, FxAsks.spentBy(doc, "c1"))
        // Past the budget: refused, nothing added.
        val (over, why) = FxAsks.goProfile(doc, req("r2", 3, 4), "c1", budget = 3)
        assertNull(over)
        assertTrue("1 more card" in why, why)
        // A card the person asked for stays the person's, and costs the profile nothing.
        val person = FxAsks.go(doc, req("r3", 5), FxReviews.PERSON)!!
        val (again, _) = FxAsks.goProfile(person, req("r4", 5, 6), "c1", budget = 3)
        assertEquals("", assertNotNull(again).of(5)!!.asker)
        assertEquals("profile:c1", again.of(6)!!.asker)
        // The gate lets Ai write an asked card, whoever asked; never an unasked one.
        assertNull(FxAsks.gate(again, 6, "ai"))
        assertNotNull(FxAsks.gate(again, 9, "ai"))
    }

    @Test
    fun aCheckThroughAisUnaskedScriptIsShownNeverChecked() {
        val line = Play("l1", Play.Kind.LINE, "Into Mirrorjade", needs = listOf("Aluber"), sources = listOf(Source("x")))
        val checked = line.copy(check = Check(Check.ENGINE, 1L, entry = LinePrint.of(line), cards = listOf(11, 12)))
        val book = Playbook("d1", listOf(checked))
        assertEquals(BrainState.CHECKED, BrainItems.of(book).single().state)
        val item = BrainItems.of(book, aiScripts = { cards -> if (12 in cards) listOf("Fallen of Albaz") else emptyList() }).single()
        assertEquals(BrainState.SHOWN, item.state)
        assertTrue("Ai's script for Fallen of Albaz" in item.why, item.why)
    }

    @Test
    fun theFormTakesCardEffectsAsThePersonsChoice() {
        fun f(effects: String, cards: String = "") = CrewForm.Fields("dig", RunProfile.FREE_HAND, RunBudget.CLOCK, "30", "", "d1", writeEffects = effects, effectsCards = cards)
        assertNotNull(CrewForm.read(f(TierPrefs.ALLOW), true, false).refusal, "Allow needs a number of cards")
        val allow = CrewForm.read(f(TierPrefs.ALLOW, "5"), true, false).profile!!
        assertEquals(TierPrefs.ALLOW, allow.writeEffects)
        assertEquals(5, allow.effectsBudget)
        val ask = CrewForm.read(f(TierPrefs.ASK), true, false).profile!!
        assertEquals(TierPrefs.ASK, ask.writeEffects)
        assertEquals(0, ask.effectsBudget)
        assertEquals(TierPrefs.OFF, CrewForm.read(f(TierPrefs.OFF), true, false).profile!!.writeEffects)
        // A profile with fewer cards narrows one with more; never the other way.
        assertTrue(ask.narrows(allow.copy(writeEffects = TierPrefs.ASK)))
        assertFalse(allow.narrows(allow.copy(effectsBudget = 2)))
    }

    /** The review of slice g: a worker may ask under its profile; the ask says the writing is spent when the person opens Effects. */
    @Test
    fun aWorkerAsksAndTheWritingIsSaidToStartWithThePerson() {
        assertTrue("fx_request" in Roles.WORKER.tools)
        assertEquals(emptyList(), ClaimScope.needed("fx_request", kotlinx.serialization.json.JsonObject(emptyMap()), "d1", null, null))
        val (_, words) = FxAsks.goProfile(FxAsked(), req("r9", 7), "c2", budget = 2)
        assertTrue(FxAsks.WRITING_STARTS in words, words)
    }
}
