package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.assertNotEquals

/** Phase W, W.1b: what Ai knows of a deck, its state read from the stores — never the model's word. */
class BrainItemsTest {
    private val line = Play(
        "line-1", Play.Kind.LINE, "Aluber into Mirrorjade",
        needs = listOf("Aluber the Jester of Despia"),
        steps = listOf(Step("Aluber the Jester of Despia", "Normal Summon"), Step("Branded Fusion", "activate")),
        endBoard = "Mirrorjade",
    )

    @Test
    fun onlyARunCheckingTheseWordsRaisesAnEntry() {
        val checked = line.copy(check = Check(Check.ENGINE, at = 1, entry = LinePrint.of(line)))
        val said = line.copy(id = "line-2", confidence = Play.Confidence.VERIFIED) // typed "verified", no run
        val stale = line.copy(id = "line-3", check = Check(Check.ENGINE, at = 1, entry = "another print"))
        val shown = Play("dec-1", Play.Kind.DECISION, "Chain Ash", situation = "s", choice = "c", why = "w", confidence = Play.Confidence.SHOWN)
        val items = BrainItems.of(Playbook("d", listOf(checked, said, stale, shown)))
        assertEquals(listOf(BrainState.CHECKED, BrainState.SAID, BrainState.STALE, BrainState.SHOWN), items.map { it.state })
        assertEquals("p:line-1", items[0].id)
        assertEquals("said verified; no run behind it", items[1].why)
    }

    @Test
    fun aCheckOnAnotherVersionOfTheDeckIsStaleWhenTheDeckIsKnown() {
        val checked = line.copy(check = Check(Check.ENGINE, at = 1, entry = LinePrint.of(line), deck = "print-last-week"))
        val book = Playbook("d", listOf(checked))
        assertEquals(BrainState.STALE, BrainItems.of(book, prints = setOf("print-now")).single().state)
        assertEquals("checked on another version of the deck", BrainItems.of(book, prints = setOf("print-now")).single().why)
        assertEquals(BrainState.CHECKED, BrainItems.of(book, prints = setOf("print-last-week")).single().state)
        // The deck as it stands cannot be said (unsaved, or not the builder's): no claim either way.
        assertEquals(BrainState.CHECKED, BrainItems.of(book).single().state)
    }

    @Test
    fun whoseWordItIs() {
        assertEquals(BrainItems.AI, BrainItems.sourceOf(line.copy(confidence = Play.Confidence.INFERRED)))
        assertEquals(BrainItems.AUTHOR, BrainItems.sourceOf(line.copy(sources = listOf(Source("ch. 4 §2")))))
        assertEquals(BrainItems.PERSON, BrainItems.sourceOf(line.copy(sources = listOf(Source("the person, 2026-11-30")))))
        assertEquals(BrainItems.AUTHOR, BrainItems.sourceOf(line.copy(sources = listOf(Source("YouTube: Branded in 2026")))), "a video is its author's word")
    }

    @Test
    fun aLineNeedingAnUnwrittenCardIsUncheckableAndSaysWhich() {
        val items = BrainItems.of(Playbook("d", listOf(line))) { it == "Branded Fusion" }
        assertEquals(BrainState.UNCHECKABLE, items.single().state)
        assertEquals("needs Branded Fusion", items.single().why)
    }

    @Test
    fun aGuideEntrysStateIsTheLedgersAndItsIdSurvivesAMoveBetweenSections() {
        val e1 = "Lines: opens 41% of hands into [[Mirrorjade]]"
        val e2 = "Game plan: grind with [[Albion the Branded Dragon]]"
        val ledger = listOf(Proven(e1, listOf(Proof("goldfish", "{}")), Proven.Status.CHECKED))
        val items = BrainItems.guide(listOf(e1, e2), ledger)
        assertEquals(listOf(BrainState.CHECKED, BrainState.SAID), items.map { it.state })
        assertEquals(listOf("Mirrorjade"), items[0].cards)
        assertEquals("Lines", items[0].kind)
        assertEquals(BrainItems.guideId(e1), BrainItems.guideId("Insights: opens 41%   of hands into [[Mirrorjade]]"), "the label is not the entry")
        assertNotEquals(BrainItems.guideId(e1), BrainItems.guideId(e2))
    }

    @Test
    fun countsAndSearch() {
        val items = BrainItems.of(Playbook("d", listOf(line, line.copy(id = "line-2", title = "Something else", needs = emptyList(), steps = emptyList())))) +
            BrainItems.guide(listOf("Notes: plays [[Aluber the Jester of Despia]] first"), emptyList())
        val c = BrainItems.count(items)
        assertEquals(3, c.total)
        assertEquals(3, c.of(BrainState.SAID))
        assertEquals(listOf("p:line-1", items[2].id), BrainItems.search(items, "aluber").map { it.id })
        assertEquals(1, BrainItems.search(items, layer = BrainItems.GUIDE).size)
        assertEquals(0, BrainItems.search(items, state = BrainState.CHECKED).size)
    }

    /** W.2a: the brain's own records read back — a contradiction outranks a check on blanks, a reach is measured. */
    @Test
    fun checkRecordsReadAsTheirStatesAndLetGoOnAnEdit() {
        val print = com.kaiharimoto.mastertool.core.ai.playbook.LinePrint.of(line)
        fun rec(state: BrainState, why: String, p: String = print, deck: String = "deck-1") = BrainCheck("p:${line.id}", "line", p, deck, state.word, why, 1L)
        val book = Playbook("d", listOf(line))
        assertEquals(BrainState.MEASURED, BrainItems.of(book, checks = listOf(rec(BrainState.MEASURED, "followed in 31 of 40"))).single().state)
        assertEquals(BrainState.CONTRADICTED, BrainItems.of(book, checks = listOf(rec(BrainState.CONTRADICTED, "followed in 6 of 40"))).single().state)
        // The records never sync: a reading says it was made here, never taken for one on another device.
        assertEquals("followed in 6 of 40 (checked on this device)", BrainItems.of(book, checks = listOf(rec(BrainState.CONTRADICTED, "followed in 6 of 40"))).single().why)
        assertEquals("Pond Caller's effect isn't written (checked on this device)", BrainItems.of(book, checks = listOf(rec(BrainState.UNCHECKABLE, "Pond Caller's effect isn't written"))).single().why)
        // A record of the words before an edit, or of another deck version, no longer stands.
        assertTrue(BrainItems.of(book, checks = listOf(rec(BrainState.CONTRADICTED, "x", p = "old"))).single().state != BrainState.CONTRADICTED)
        assertTrue(BrainItems.of(book, prints = setOf("deck-2"), checks = listOf(rec(BrainState.CONTRADICTED, "x"))).single().state != BrainState.CONTRADICTED)
        // The records never touch wave 1's check: a contradicted line is not verified anywhere `trust` is read.
        assertEquals(null, book.entries.single().check)
        // The store keeps one record an item and kind.
        val a = rec(BrainState.MEASURED, "1")
        val b = rec(BrainState.CONTRADICTED, "2").copy(at = 2)
        assertEquals(listOf(b), BrainChecks.put(listOf(a), b))
        assertEquals(listOf(b), BrainChecks.read(BrainChecks.write(listOf(b))))
        assertEquals(emptyList(), BrainChecks.read("{"))
    }
}
