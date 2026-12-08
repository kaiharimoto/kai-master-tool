package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftRun
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * K6, kai's word of 2026-12-07: "have claude be the judge on keeping even for outside sources, but they must be verified".
 * Claude keeps a write that read from outside the app only when code finds it verified; else it is kai's own Keep.
 */
class OperatorKeepTest {
    private val outside = listOf("web_fetch https://example.com/guide")
    private val now = setOf("P2")
    private val entry = "Going first you open a starter 74.2% of the time."

    private fun guide(added: List<String>, outside: List<String> = this.outside, removed: List<String> = emptyList()) = CrewWrite(
        1, "t1", "worker", "memory", "guide:d1", "Added an entry", 1_000, "guides/d1.md", CrewWrite.MEMORY,
        added = added, removed = removed, outside = outside,
    )

    private fun checked(deck: String = "P2", status: Proven.Status = Proven.Status.CHECKED, tool: String = "hand_odds") =
        listOf(Proven(entry, listOf(Proof(tool, "{\"cards\":\"Aluber\"}", "74.2%", 1, deck)), status))

    private val line = Play(
        "line-7", Play.Kind.LINE, "Aluber into Mirrorjade", needs = listOf("Aluber"),
        steps = listOf(Step("Aluber", "Normal Summon")), endBoard = "Mirrorjade", confidence = Play.Confidence.VERIFIED,
    )

    private fun ran(p: Play, deck: String = "P2") = p.copy(check = Check(Check.ENGINE, 5, entry = LinePrint.of(p), deck = deck))

    private fun playbook(p: Play?, outside: List<String> = this.outside) = CrewWrite(
        2, "t1", "worker", "playbook_write", "playbook:d1", "Wrote a line", 1_000, "playbooks/d1.json", CrewWrite.PLAYBOOK,
        entries = listOf(CrewWrite.EntryChange(p?.id ?: "line-7", null, p?.let { Json.encodeToString(Play.serializer(), it) })), outside = outside,
    )

    @Test
    fun aTaintedVerifiedWriteKeepsOnItsProofs() {
        val v = OperatorKeep.crewWrite(guide(listOf(entry)), checked(), now)
        assertTrue(v.ok, v.why)
        assertTrue("hand_odds" in v.journal && v.journal.startsWith("Claude, for you at the desk"), v.journal)
        val p = OperatorKeep.crewWrite(playbook(ran(line)), emptyList(), now)
        assertTrue(p.ok, p.why)
        assertTrue("line-7: engine check" in p.journal, p.journal)
    }

    /**
     * The review of G2, C, decided as (b): a write with no read from outside, in a conversation this desk did not begin or that
     * arrived from another device, is Claude's to keep only when verified — the unknown is weighed here, beside its real reads.
     */
    @Test
    fun whatTheDeskDoesNotKnowIsWeighedAsTaintForClaudesKeep() {
        val prose = guide(listOf("The deck loves the long game."), outside = emptyList())
        assertTrue(OperatorKeep.crewWrite(prose, emptyList(), now).ok, "known and untainted: Claude's as ever")
        listOf(Unwatched.NOT_BEGUN_HERE, Unwatched.ARRIVED).forEach { u ->
            val v = OperatorKeep.crewWrite(prose, emptyList(), now, setOf(u))
            assertFalse(v.ok, u.name)
            assertTrue(u.words in v.why && "kai's own Keep" in v.why, v.why)
        }
        // Verified, it keeps as a tainted write does.
        assertTrue(OperatorKeep.crewWrite(guide(listOf(entry), outside = emptyList()), checked(), now, setOf(Unwatched.NOT_BEGUN_HERE)).ok)
        // The two values meet in one place, real reads first.
        assertEquals(outside + Unwatched.ARRIVED.words, Unwatched.forClaude(outside, setOf(Unwatched.ARRIVED)))
        assertEquals(Unwatched.NOT_BEGUN_HERE, Unwatched.named("NOT_BEGUN_HERE"))
        assertNull(Unwatched.named("A_NEWER_BUILDS_WORD"))
    }

    @Test
    fun aTaintedUnverifiedWriteIsKaisOwnKeep() {
        fun refused(v: OperatorKeep.Verdict, says: String) {
            assertFalse(v.ok)
            assertTrue(v.said.startsWith("[${OperatorCodes.LAW}]"), v.said)
            assertTrue("kai's own Keep" in v.why && says in v.why, v.why)
        }
        // Prose from outside: nothing a check attaches to.
        refused(OperatorKeep.crewWrite(guide(listOf("The deck loves the long game.")), emptyList(), now), "nothing a check attaches to")
        // A number nobody computed, or one read in someone's words.
        refused(OperatorKeep.crewWrite(guide(listOf(entry)), emptyList(), now), "no proof")
        refused(OperatorKeep.crewWrite(guide(listOf(entry)), checked(status = Proven.Status.QUOTED, tool = "web_fetch"), now), "quoted")
        refused(OperatorKeep.crewWrite(guide(listOf(entry)), checked(status = Proven.Status.ESTIMATE), now), "estimate")
        // A World script's or Ai's own code's number is never the app's check.
        refused(OperatorKeep.crewWrite(guide(listOf(entry)), checked(tool = "world_run"), now), "World script")
        // A removal, notes, a code file: nothing to verify.
        refused(OperatorKeep.crewWrite(guide(emptyList(), removed = listOf(entry)), checked(), now), "removal")
        refused(OperatorKeep.crewWrite(guide(listOf(entry)).copy(resource = "notes:d1"), checked(), now), "not judged")
        refused(OperatorKeep.crewWrite(guide(listOf(entry)).copy(kind = CrewWrite.FILE), checked(), now), "whole")
        // A line nobody ran, or one the model called verified with no run behind it.
        refused(OperatorKeep.crewWrite(playbook(line), emptyList(), now), "no check")
        refused(OperatorKeep.crewWrite(playbook(null), emptyList(), now), "removal")
    }

    @Test
    fun anUntaintedWriteIsUnchanged() {
        val clean = OperatorKeep.crewWrite(guide(listOf("The deck loves the long game."), outside = emptyList()), emptyList(), now)
        assertTrue(clean.ok)
        assertTrue(OperatorKeep.crewWrite(playbook(line, outside = emptyList()), emptyList(), emptySet()).ok)
    }

    @Test
    fun aStaleCheckRefuses() {
        // The guide's number was computed on the deck before it changed; the line was run on another version of it.
        assertFalse(OperatorKeep.crewWrite(guide(listOf(entry)), checked(deck = "P1"), now).ok)
        assertFalse(OperatorKeep.crewWrite(guide(listOf(entry)), checked(status = Proven.Status.STALE), now).ok)
        val old = OperatorKeep.crewWrite(playbook(ran(line, deck = "P1")), emptyList(), now)
        assertFalse(old.ok)
        assertTrue("run it again" in old.why, old.why)
        // An entry edited since its run is not the entry that ran.
        assertFalse(OperatorKeep.crewWrite(playbook(ran(line).copy(endBoard = "Mirrorjade and Albion")), emptyList(), now).ok)
        // A deck that could not be read: nothing is current.
        assertFalse(OperatorKeep.crewWrite(playbook(ran(line)), emptyList(), emptySet()).ok)
    }

    @Test
    fun aSwarmDraftKeepsOnARunOnThisVersionOfTheDeck() {
        val op = DraftOp(DraftOp.ADD, "line-7", after = Json.encodeToString(Play.serializer(), line))
        val draft = Draft("d", "camp1", resource = "playbook:d1", ops = listOf(op), deck = "d1", outside = outside)
        assertFalse(OperatorKeep.draft(draft, now).ok, "no run, no check")
        val passed = DraftRun(1, "engine", "line-7", LinePrint.of(line), ok = true, check = Check(Check.ENGINE, 5, entry = LinePrint.of(line), deck = "P2"))
        val v = OperatorKeep.draft(draft.copy(runs = listOf(passed)), now)
        assertTrue(v.ok, v.why)
        assertTrue("engine run 1 passed" in v.journal, v.journal)
        assertFalse(OperatorKeep.draft(draft.copy(runs = listOf(passed.copy(ok = false))), now).ok, "a run that failed")
        assertFalse(OperatorKeep.draft(draft.copy(runs = listOf(passed)), setOf("P3")).ok, "a run on another version of the deck")
        assertTrue(OperatorKeep.draft(draft.copy(outside = emptyList()), now).ok, "untainted: as K.2 has it")
    }

    @Test
    fun claudeReadsWhatItKeepsFirst() {
        val read = OperatorCall(2_000, "here", "127.0.0.1", OperatorTools.RUNS, reads = OperatorLock.readTargets(OperatorTools.RUNS, "c1", null))
        assertNull(OperatorKeep.readFirst(setOf("crew:c1"), 1_000, listOf(read)))
        assertNotNull(OperatorKeep.readFirst(setOf("crew:c1"), 3_000, listOf(read)), "a read before the write is no read of it")
        assertNotNull(OperatorKeep.readFirst(setOf("crew:c2"), 1_000, listOf(read)), "another crew")
        assertEquals(null, OperatorKeep.readFirst(setOf("campaign:camp1"), 1_000, listOf(read.copy(tool = OperatorTools.READ, reads = listOf("campaign:camp1")))))
    }
}
