package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.CALLER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.FROG
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.NET
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.SAGE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.STONE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.WALL
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/**
 * W.3b, Sleep's re-check: a stale item run again by the app's own check, its record proposed as a restate; no state rises
 * without a run; and a line whose card's effect is no longer written goes from checked to uncheckable, never contradicted.
 */
class SleepRecheckTest {
    private val pool = GoldfishFixtures.cards + FxRef.cards
    private val byName: (String) -> Int? = { n -> pool.firstOrNull { it.name.equals(n.trim(), ignoreCase = true) }?.id?.value }
    private val pond = GoldfishDeck(GoldfishFixtures.deck(CALLER to 3, NET to 3, SAGE to 3, FROG to 3, WALL to 3, STONE to 25), id = "pond")
    private val bare = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts.filter { it.card != CALLER }))

    private val line = Play(
        "line-1", Play.Kind.LINE, "Net into Sage", needs = listOf("Pond Net"),
        steps = listOf(Step("Pond Net", "activate: add Pond Caller from the Deck"), Step("Pond Caller", "activate: Special Summon Pond Sage from the Deck")),
        endBoard = "Pond Sage on the field", sources = listOf(Source("chapter 1")), updatedAt = 1,
    ).let { it.copy(check = Check(Check.ENGINE, 10, entry = LinePrint.of(it), deck = "print-1")) }
    private val said = Play("principle-2", Play.Kind.PRINCIPLE, "Keep a Net", sources = listOf(Source("chapter 2")), confidence = Play.Confidence.INFERRED, updatedAt = 1)

    private fun read(prints: Set<String>, inert: (String) -> Boolean): (BrainView) -> Pair<BrainView, List<BrainItem>> = { v ->
        val items = BrainItems.of(v.book, prints = prints, inert = inert, checks = v.checks)
        v.copy(states = items.associate { it.id to it.state }, sources = v.book.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) }) to items
    }

    @Test
    fun aCheckedLineWhoseCardIsNoLongerWrittenReChecksToUncheckableNeverContradicted() {
        // The deck changed (print-2) and Pond Caller's effect is no longer written.
        val inert: (String) -> Boolean = { it.equals("Pond Caller", ignoreCase = true) }
        val r = read(setOf("print-2"), inert)
        val (v, items) = r(BrainView(Playbook("pond", listOf(line, said), 3)))
        assertTrue(v.states["p:line-1"] in setOf(BrainState.STALE, BrainState.UNCHECKABLE), "${v.states}")
        assertTrue(v.states["p:line-1"] != BrainState.CONTRADICTED)
        // The app's own run, on the effects as they are: uncheckable, the card named.
        val ran = assertIs<LineReach.Reading.Uncheckable>(LineReach.run(line, pond, bare, byName, LineReach.seed("print-2", "p:line-1")))
        val record = BrainCheck("p:line-1", "line", LinePrint.of(line), "print-2", BrainState.UNCHECKABLE.word, ran.why, 20)
        val ops = SleepRecheck.ops(v, listOf(record), 1)
        assertEquals(SleepOp.RESTATE, ops.single().kind)
        val (after, afterItems) = r(SleepOps.apply(v, ops.single(), 1).getOrThrow())
        assertEquals(BrainState.UNCHECKABLE, after.states["p:line-1"])
        assertTrue("Pond Caller" in afterItems.single { it.id == "p:line-1" }.why)
        assertEquals(emptyList(), SleepGate.hold(v, after, SleepProbes.draw(v, items), afterItems).map { it.toString() })
        // And through a whole light sleep: the restate passes the gate; undone, the records are as they were.
        val rec = Sleeper.light(1, "pond", v, items, 100, rechecked = listOf(record), read = r)
        val restate = rec.ops.single { it.kind == SleepOp.RESTATE }
        assertEquals(SleepOp.PROPOSED, restate.status, restate.refused)
        assertEquals(listOf("p:line-1"), rec.rechecked)
        assertEquals(v.checks, SleepOps.undo(SleepOps.apply(v, restate, 1).getOrThrow(), restate).getOrThrow().checks)
    }

    @Test
    fun theStaleAreRunCheapestFirstWithinTheBudget() {
        val lines = List(SleepRecheck.LINES + 3) { i -> line.copy(id = "line-${i + 10}") }
        val card = Play("card-1", Play.Kind.CARD, "Pond Net", cards = listOf("Pond Net"), updatedAt = 1)
        val v = BrainView(Playbook("pond", lines + card, 40), states = (lines + card).associate { "p:${it.id}" to BrainState.STALE })
        val (planned, left) = SleepRecheck.plan(v)
        assertEquals("card-1", planned.first().id)
        assertEquals(SleepRecheck.LINES + 1, planned.size)
        assertEquals(3, left)
    }

    /** No state rises without a run: not by taking a record away, nor an older record, nor words typed. */
    @Test
    fun noStateRisesWithoutARun() {
        val r = read(setOf("print-1"), { false })
        val contradicted = BrainCheck("p:line-1", "line", LinePrint.of(line), "print-1", BrainState.CONTRADICTED.word, "followed in 3 of 40", 50)
        val (v, _) = r(BrainView(Playbook("pond", listOf(line, said), 3), checks = listOf(contradicted)))
        assertEquals(BrainState.CONTRADICTED, v.states["p:line-1"])
        fun rules(change: (BrainView) -> BrainView) = SleepGate.hold(v, r(change(v)).first).map { it.rule }.toSet()
        assertTrue("runs" in rules { it.copy(checks = emptyList()) }, "a refutation taken away")
        assertTrue("runs" in rules { it.copy(checks = listOf(contradicted.copy(state = BrainState.MEASURED.word, at = 40))) }, "replaced by an older record")
        assertTrue("runs" in rules { it.copy(book = it.book.with(said.copy(confidence = Play.Confidence.SHOWN))) }, "said made shown by a word")
        // A newer run that measured it is a run: no breach of the rule of runs.
        val measured = contradicted.copy(state = BrainState.MEASURED.word, why = "followed in 31 of 40", at = 60)
        assertTrue("runs" !in rules { it.copy(checks = listOf(measured)) })
    }
}
