package com.kaiharimoto.mastertool.core.ai.swarm.measure

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GateLedgerTest {
    private fun declared(all: List<GateEntry>, armB: String, week: String = "2026-W49") =
        GateLedger.declare(all, 10, "playbook as order", "search alone", armB, "print-1", listOf(1L, 2L), 40, "sign test", week)

    @Test
    fun aQuestionWithAVerdictIsNeverDeclaredAgain() {
        val d = declared(emptyList(), "search with the playbook").getOrThrow()
        val v = GateLedger.verdict(listOf(d), d.key, 20, pass = true, p = 0.01, words = "passed").getOrThrow()
        val again = declared(listOf(d, v), "search with the playbook")
        assertTrue(again.isFailure)
        assertTrue("never run again" in again.exceptionOrNull()!!.message!!)
        // Nor twice before its verdict, nor a second verdict.
        assertTrue(declared(listOf(d), "search with the playbook").isFailure)
        assertTrue(GateLedger.verdict(listOf(d, v), d.key, 30, false, null, "").isFailure)
        // The text round-trips line by line.
        assertEquals(listOf(d, v), GateLedger.read(GateLedger.line(d) + GateLedger.line(v)))
    }

    @Test
    fun atMostThreeAWeek() {
        var all = emptyList<GateEntry>()
        repeat(3) { i -> all = all + declared(all, "arm $i").getOrThrow() }
        assertTrue(declared(all, "arm 4").isFailure)
        assertTrue(declared(all, "arm 4", week = "2026-W50").isSuccess)
    }

    @Test
    fun holmOverTheWeek() {
        var all = emptyList<GateEntry>()
        val ps = listOf(0.01, 0.02, 0.04)
        ps.forEachIndexed { i, p ->
            val d = declared(all, "arm $i").getOrThrow()
            all = all + d
            all = all + GateLedger.verdict(all, d.key, 20L + i, pass = true, p = p, words = "").getOrThrow()
        }
        val called = GateLedger.called(all, "2026-W49")
        // 0.01 ≤ 0.05/3, 0.02 ≤ 0.05/2, 0.04 ≤ 0.05/1: all three are called.
        assertEquals(3, called.values.count { it })
        // Make the first 0.03: 0.03 > 0.05/3 stops the step-down at once.
        val stopped = all.map { if (it.kind == GateEntry.VERDICT && it.p == 0.01) it.copy(p = 0.03) else it }
        assertEquals(0, GateLedger.called(stopped, "2026-W49").values.count { it })
    }
}

class SealedExamTest {
    @Test
    fun theScoreChoosesNoWork() {
        // The exam is not a reading: nothing of rating or allocation takes a sitting (SwarmLawTest reads the sources); its only
        // effect is a hold after two falls in a row.
        val s = listOf(SealedExam.Sitting(1, listOf(true, true, true)), SealedExam.Sitting(2, listOf(true, true, false)), SealedExam.Sitting(3, listOf(true, false, false)))
        assertTrue(SealedExam.twoFalls(s))
        assertFalse(SealedExam.twoFalls(s.take(2)))
    }

    @Test
    fun neverOnCodexAndNeverBesideAStudy() {
        assertNotNull(SealedExam.refusal("codex", 0))
        assertNotNull(SealedExam.refusal("anthropic", 2))
        assertNull(SealedExam.refusal("anthropic", 0))
    }

    @Test
    fun weeklyAndMcNemar() {
        assertTrue(SealedExam.due(null, 5))
        assertFalse(SealedExam.due(0, SealedExam.WEEK_MS - 1))
        val a = SealedExam.Sitting(1, List(20) { it < 5 })
        val b = SealedExam.Sitting(2, List(20) { it < 15 })
        assertTrue(SealedExam.mcnemar(a, b) < 0.01)
        assertEquals(1.0, SealedExam.mcnemar(a, a))
    }
}

class ThreeWayTest {
    private fun d(id: String, read: List<String> = emptyList()) = Draft(id, unit = "u-$id", resource = "playbook:d", ops = listOf(DraftCodec.add(Play("line-$id", Play.Kind.LINE, "Line $id"))), read = read)

    @Test
    fun writersNeverSeeEachOther() {
        assertTrue(ThreeWay.apart(listOf(d("1"), d("2"), d("3"))))
        assertFalse(ThreeWay.apart(listOf(d("1", read = listOf("p:line-2")), d("2"), d("3"))))
    }

    @Test
    fun labelsAreShuffledAndWritersWithheld() {
        val ds = listOf(d("1"), d("2"), d("3")).map { it.copy(writer = Who("c", "openai", "secret-model")) }
        val orders = (1L..20L).map { seed -> ThreeWay.labelled(ds, seed).map { it.second.id } }.toSet()
        assertTrue(orders.size > 1, "the order depends on the seed")
        val brief = ThreeWay.brief(ThreeWay.labelled(ds, 7), "a matchup study")
        assertFalse("secret-model" in brief)
        assertTrue("Draft A" in brief && "Draft C" in brief)
    }

    @Test
    fun aPickIsALabelOrNone() {
        val l = ThreeWay.labelled(listOf(d("1"), d("2"), d("3")), 3)
        assertEquals("B", ThreeWay.pick(Json.parseToJsonElement("""{"pick":"b"}""").jsonObject, l))
        assertEquals("NONE", ThreeWay.pick(Json.parseToJsonElement("""{"pick":"none"}""").jsonObject, l))
        assertNull(ThreeWay.pick(Json.parseToJsonElement("""{"pick":"D"}""").jsonObject, l))
        assertNull(ThreeWay.pick(null, l))
        assertTrue(ThreeWay.wanted("DEEPER", null, false))
        assertTrue(ThreeWay.wanted(null, 0.2, false))
        assertFalse(ThreeWay.wanted(null, 0.05, false))
    }
}
