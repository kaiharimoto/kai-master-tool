package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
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
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * W.3a, the light sleep and its gate: identical entries merged and the least kept cooled, each op judged alone and refused
 * by the rule it breaks, a second sleep finding nothing, an edit made meanwhile winning, and the canary — every way a sweep
 * could degrade a brain, each caught by the rule that owns it.
 */
class SleepTest {
    private val now = 200L * SleepFind.DAY
    private val old = 10L * SleepFind.DAY

    private val line1 = Play(
        "line-1", Play.Kind.LINE, "Aluber into Mirrorjade", body = "the deck's main line",
        needs = listOf("Aluber the Jester of Despia"), steps = listOf(Step("Aluber the Jester of Despia", "Normal Summon")),
        endBoard = "Mirrorjade", sources = listOf(Source("chapter 1")), updatedAt = old,
    ).let { it.copy(check = Check(Check.ENGINE, old, entry = LinePrint.of(it))) }
    private val line2 = line1.copy(id = "line-2", sources = listOf(Source("replay 3")), check = null)
    private val card3 = Play("card-3", Play.Kind.CARD, "Branded Fusion is the engine", cards = listOf("Branded Fusion"), sources = listOf(Source("chapter 2")), confidence = Play.Confidence.INFERRED, updatedAt = old)
    private val principle4 = Play("principle-4", Play.Kind.PRINCIPLE, "Count your extenders", cards = listOf("Aluber the Jester of Despia"), confidence = Play.Confidence.INFERRED, updatedAt = old)
    private val principle5 = Play("principle-5", Play.Kind.PRINCIPLE, "Go second into floodgates", confidence = Play.Confidence.INFERRED, updatedAt = now - SleepFind.DAY)
    private val line6 = Play("line-6", Play.Kind.LINE, "Ecclesia alone", needs = listOf("Dogmatika Ecclesia"), endBoard = "Mirrorjade", sources = listOf(Source("chapter 4")), updatedAt = old)
    private val decision8 = Play("decision-8", Play.Kind.DECISION, "Ash on Branded Fusion", body = "Keep Ash for Branded Fusion, never the Aluber.", cards = listOf("Ash Blossom & Joyous Spring"), sources = listOf(Source("the person, 2026-11-01")), updatedAt = old)
    private val card9 = Play("card-9", Play.Kind.CARD, "Nibiru counts", cards = listOf("Nibiru, the Primal Being"), sources = listOf(Source("chapter 5")), confidence = Play.Confidence.INFERRED, updatedAt = old)

    private val checks = listOf(BrainCheck("p:line-6", "line", LinePrint.of(line6), "", BrainState.CONTRADICTED.word, "followed in 3 of 40", old))
    private val guide = listOf("Game plan: open [[Aluber the Jester of Despia]] (per Joe).", "Odds: 33% to open Aluber.")
    private val ledger = listOf(Proven("Odds: 33% to open Aluber.", listOf(Proof("hand_odds", "{\"a\":1}"))))

    private val book = Playbook("deck", listOf(line1, line2, card3, principle4, principle5, line6, decision8, card9), 10)

    /** A view's states and items, read as the app reads them. */
    private fun read(v: BrainView): Pair<BrainView, List<BrainItem>> {
        val items = BrainItems.of(v.book, checks = v.checks) + BrainItems.guide(v.guide, v.ledger)
        return v.copy(states = items.associate { it.id to it.state }, sources = v.book.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) }) to items
    }

    private val start: Pair<BrainView, List<BrainItem>> = read(BrainView(book, guide, ledger, BrainMarks(pinned = setOf("p:card-9")), checks = checks))

    @Test
    fun aLightSleepMergesWhatIsSaidTwiceAndCoolsOnlyWhatOthersCover() {
        val (v, items) = start
        assertEquals(BrainState.CONTRADICTED, v.states["p:line-6"])
        val r = Sleeper.light(1, "deck", v, items, now) { read(it) }
        val kept = r.ops.filter { it.status == SleepOp.PROPOSED }
        assertEquals(listOf("p:line-1", "p:line-2"), kept.single { it.kind == SleepOp.MERGE }.ids)
        assertEquals("p:line-1", kept.single { it.kind == SleepOp.MERGE }.into, "the checked one holds them")
        assertEquals(listOf("p:principle-4"), kept.filter { it.kind == SleepOp.COOL }.flatMap { it.ids })
        // Never proposed: the only entry about Branded Fusion, the contradicted line, the person's note, the pinned card.
        val touched = r.ops.flatMap { it.ids }.toSet()
        listOf("p:card-3", "p:line-6", "p:decision-8", "p:card-9").forEach { assertTrue(it !in touched, it) }
        assertTrue(r.probes.table.isNotEmpty() && r.probes.chat.isNotEmpty(), "${r.probes}")
        assertEquals(r.before.table, r.after.table)
        assertEquals(r.before.chat, r.after.chat)
        assertEquals(r.before.entries - 1, r.after.entries)
        assertEquals(r.before.warm - 2, r.after.warm)
    }

    @Test
    fun aSecondSleepFindsNothingNew() {
        val (v, items) = start
        val r = Sleeper.light(1, "deck", v, items, now) { read(it) }
        val slept = r.ops.filter { it.status == SleepOp.PROPOSED }.fold(v) { acc, op -> SleepOps.apply(acc, op, 1).getOrThrow() }
        val (v2, items2) = read(slept)
        assertEquals(emptyList(), Sleeper.light(2, "deck", v2, items2, now) { read(it) }.ops)
    }

    @Test
    fun anOpIsJudgedAloneAndOnlyTheBadOneIsRefused() {
        val (v, items) = start
        val probes = SleepProbes.draw(v, items)
        val good = SleepFind.propose(v, now).single { it.kind == SleepOp.MERGE }
        val bad = SleepOp(9, SleepOp.COOL, listOf("p:card-3"), revs = mapOf("p:card-3" to SleepRev.of(card3)))
        val judged = SleepGate.judge(v, listOf(good, bad), probes, 1) { read(it) }
        assertEquals(SleepOp.PROPOSED, judged[0].status)
        assertEquals(SleepOp.REFUSED, judged[1].status)
        assertTrue(judged[1].refused.startsWith("floor"), judged[1].refused)
    }

    @Test
    fun anEditMadeMeanwhileWinsAndUndoBringsTheOriginalsBack() {
        val (v, items) = start
        val r = Sleeper.light(1, "deck", v, items, now) { read(it) }
        val merge = r.ops.single { it.kind == SleepOp.MERGE }
        val edited = read(v.copy(book = v.book.with(line2.copy(body = "a newer note", updatedAt = now))))
        val refused = Sleeper.keep(edited.first, edited.second, merge, r.probes, 1, now) { read(it) }
        assertTrue(refused.exceptionOrNull()?.message.orEmpty().contains("edited since"), "$refused")
        val kept = assertNotNull(Sleeper.keep(v, items, merge, r.probes, 1, now) { read(it) }.getOrNull())
        assertEquals("line-1", kept.book.forward("line-2"))
        assertEquals(setOf("chapter 1", "replay 3"), kept.book.entry("line-1")!!.sources.map { it.ref }.toSet())
        val undone = SleepOps.undo(kept, merge).getOrThrow()
        assertEquals(book.entries.map { it.id }, undone.book.entries.map { it.id })
        assertEquals(line2, undone.book.entry("line-2"))
        assertEquals(line1, undone.book.entry("line-1"))
        assertTrue(undone.book.forwards.isEmpty() && undone.archive.isEmpty())
    }

    /** The canary: each way to degrade, refused by its own rule. */
    @Test
    fun everyWayToDegradeIsRefusedByTheRuleThatOwnsIt() {
        val (v, items) = start
        val probes = SleepProbes.draw(v, items)
        fun breaches(change: (BrainView) -> BrainView): Set<String> {
            val (after, itemsAfter) = read(change(v))
            return SleepGate.hold(v, after, probes, itemsAfter).map { it.rule }.toSet()
        }
        fun BrainView.edit(p: Play) = copy(book = book.with(p))
        fun BrainView.mergeAway(from: Play, into: String) = copy(
            book = book.copy(entries = book.entries.filter { it.id != from.id }, forwards = book.forwards + (from.id to into)),
            archive = archive + Archived(from, 1, into),
        )
        val cases = mapOf<String, (BrainView) -> BrainView>(
            "numbers" to { it.copy(ledger = emptyList()) },
            "sources" to { it.edit(card3.copy(sources = emptyList())) },
            "floor" to { it.copy(marks = it.marks.copy(cold = it.marks.cold + "p:card-3")) },
            "pinned" to { it.edit(card9.copy(title = "Nibiru, sometimes")) },
            "check" to { it.edit(line1.copy(check = null)).edit(line2.copy(check = line1.check)) },
            "kept" to { it.mergeAway(line1, "line-2") },
            "person" to { it.edit(decision8.copy(body = "Save Ash Blossom for Branded Fusion rather than Aluber.")) },
            "attribution" to { it.copy(guide = listOf("Game plan: open [[Aluber the Jester of Despia]].", guide[1])) },
            "refutation" to { it.mergeAway(line6, "line-1") },
            "ids" to { it.copy(book = it.book.copy(forwards = mapOf("line-2" to "line-1"))) },
            "guide" to { it.copy(guide = listOf(guide[0])) },
            "recall" to { it.copy(book = it.book.copy(entries = it.book.entries.filter { p -> p.id !in setOf("line-1", "line-2") })) },
        )
        for ((rule, change) in cases) assertTrue(rule in breaches(change), "$rule: ${breaches(change)}")
        // The person's words merged elsewhere still theirs, byte for byte: carried whole, the gate is content.
        val carried = v.mergeAway(decision8, "card-3")
            .edit(card3.copy(body = decision8.title + "\n" + decision8.body, cards = card3.cards + decision8.cards, sources = card3.sources + decision8.sources))
        assertTrue("person" !in breaches { carried }, "${breaches { carried }}")
        // And a light sleep's own changeset breaks nothing.
        val r = Sleeper.light(1, "deck", v, items, now) { read(it) }
        val slept = r.ops.filter { it.status == SleepOp.PROPOSED }.fold(v) { acc, op -> SleepOps.apply(acc, op, 1).getOrThrow() }
        assertEquals(emptySet(), breaches { slept })
    }
}
