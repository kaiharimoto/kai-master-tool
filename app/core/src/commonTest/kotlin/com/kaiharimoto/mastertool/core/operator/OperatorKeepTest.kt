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
 * Claude keeps a write that read from outside the app when code finds it verified; since kai's word of 2026-12-08 a crew's
 * unverified one too, after reading it, journalled "read, not verified". A swarm draft and the unknown stay verified-only.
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

    /**
     * kai, 2026-12-08 ("change both"): a crew's write that read from outside and that no check stands behind is Claude's to keep
     * once Claude has read it (the caller's [OperatorKeep.readFirst]). It is kept as read, never as verified: the verdict names
     * what it read and the journal says so, and it rests on no proof.
     */
    @Test
    fun aTaintedUnverifiedWriteKeepsAsReadNotVerified() {
        fun read(v: OperatorKeep.Verdict) {
            assertTrue(v.ok, v.why)
            assertEquals(outside, v.unverified)
            assertTrue(v.journal.startsWith("Claude, for you at the desk; read, not verified"), v.journal)
            assertTrue(outside.single() in v.journal, v.journal)
            assertTrue(v.proofs.isEmpty(), "an unverified Keep rests on no proof")
        }
        // Prose from outside: nothing a check attaches to.
        read(OperatorKeep.crewWrite(guide(listOf("The deck loves the long game.")), emptyList(), now))
        // A number nobody computed, or one read in someone's words.
        read(OperatorKeep.crewWrite(guide(listOf(entry)), emptyList(), now))
        read(OperatorKeep.crewWrite(guide(listOf(entry)), checked(status = Proven.Status.QUOTED, tool = "web_fetch"), now))
        read(OperatorKeep.crewWrite(guide(listOf(entry)), checked(status = Proven.Status.ESTIMATE), now))
        read(OperatorKeep.crewWrite(guide(listOf(entry)), checked(tool = "world_run"), now))
        // A removal, notes, a code file, a line nobody ran.
        read(OperatorKeep.crewWrite(guide(emptyList(), removed = listOf(entry)), checked(), now))
        read(OperatorKeep.crewWrite(guide(listOf(entry)).copy(resource = "notes:d1"), checked(), now))
        read(OperatorKeep.crewWrite(playbook(line), emptyList(), now))
        read(OperatorKeep.crewWrite(playbook(null), emptyList(), now))
        // Ai's code that read from outside (the code library's manifest) is never Claude's on a read alone: kai's own Keep.
        val code = OperatorKeep.crewWrite(guide(listOf(entry)).copy(kind = CrewWrite.FILE), checked(), now)
        assertFalse(code.ok)
        assertTrue("kai's own Keep" in code.why, code.why)
        // Kept as read, a line the model called verified is still unverified to every reader: no run stands behind it.
        assertEquals(Play.Confidence.VERIFIED, line.confidence)
        assertTrue(line.check == null && line.trust != Play.Confidence.VERIFIED, "trust is read off the check, never the word")
        // A verified one still says its proofs, and is not marked unverified.
        val v = OperatorKeep.crewWrite(guide(listOf(entry)), checked(), now)
        assertTrue(v.unverified.isEmpty() && "read, not verified" !in v.journal, v.journal)
    }

    /** What the desk does not know stays verified-only, and so does a Heavy Swarm draft: kai's word reached crews' writes alone. */
    @Test
    fun theUnknownAndADraftStayVerifiedOnly() {
        listOf(Unwatched.NOT_BEGUN_HERE, Unwatched.ARRIVED).forEach { u ->
            val v = OperatorKeep.crewWrite(guide(listOf(entry)), emptyList(), now, setOf(u))
            assertFalse(v.ok, u.name)
            assertTrue(v.said.startsWith("[${OperatorCodes.LAW}]") && "kai's own Keep" in v.why, v.said)
        }
        val op = DraftOp(DraftOp.ADD, "line-7", after = Json.encodeToString(Play.serializer(), line))
        val draft = Draft("d", "camp1", resource = "playbook:d1", ops = listOf(op), deck = "d1", outside = outside)
        val d = OperatorKeep.draft(draft, now)
        assertFalse(d.ok)
        assertTrue(d.unverified.isEmpty())
    }

    @Test
    fun anUntaintedWriteIsUnchanged() {
        val clean = OperatorKeep.crewWrite(guide(listOf("The deck loves the long game."), outside = emptyList()), emptyList(), now)
        assertTrue(clean.ok)
        assertTrue(OperatorKeep.crewWrite(playbook(line, outside = emptyList()), emptyList(), emptySet()).ok)
    }

    @Test
    fun aStaleCheckIsNoProof() {
        // The guide's number was computed on the deck before it changed; the line was run on another version of it.
        // A stale check is no proof: the write keeps as read, never as verified (and in an unknown conversation, not at all).
        fun stale(v: OperatorKeep.Verdict) = assertTrue(v.ok && v.unverified.isNotEmpty() && v.proofs.isEmpty(), v.journal)
        stale(OperatorKeep.crewWrite(guide(listOf(entry)), checked(deck = "P1"), now))
        stale(OperatorKeep.crewWrite(guide(listOf(entry)), checked(status = Proven.Status.STALE), now))
        stale(OperatorKeep.crewWrite(playbook(ran(line, deck = "P1")), emptyList(), now))
        // An entry edited since its run is not the entry that ran.
        stale(OperatorKeep.crewWrite(playbook(ran(line).copy(endBoard = "Mirrorjade and Albion")), emptyList(), now))
        // A deck that could not be read: nothing is current.
        stale(OperatorKeep.crewWrite(playbook(ran(line)), emptyList(), emptySet()))
        val old = OperatorKeep.crewWrite(playbook(ran(line, deck = "P1")), emptyList(), now, setOf(Unwatched.ARRIVED))
        assertFalse(old.ok)
        assertTrue("run it again" in old.why, old.why)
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
