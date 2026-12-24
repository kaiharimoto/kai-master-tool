package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Learning on two devices is kept from both (1.0.98, the red team). */
class SyncMergesTest {
    private fun md(vararg e: String) = MemoryDoc(listOf("# Guide"), e.toList()).render().encodeToByteArray()
    private fun entries(b: ByteArray?) = AiMemory.parse(b!!.decodeToString()).entries

    @Test
    fun whatEachDeviceLearnedIsKept() {
        val base = md("opens with Aluber")
        val phone = md("opens with Aluber", "goes second into Snake-Eye")
        val desk = md("opens with Aluber", "sides Droll against Tenpai")
        assertEquals(listOf("opens with Aluber", "goes second into Snake-Eye", "sides Droll against Tenpai"), entries(SyncMerges.entries(base, phone, desk, mineNewer = true)))
    }

    @Test
    fun anEntryRemovedOnOneDeviceStaysRemoved() {
        val base = md("old line", "keep")
        val phone = md("keep")
        val desk = md("old line", "keep", "new on desk")
        assertEquals(listOf("keep", "new on desk"), entries(SyncMerges.entries(base, phone, desk, mineNewer = false)))
    }

    @Test
    fun aMemoryFileIsMergedAndASkillIsNot() {
        assertEquals(ConflictRule.ENTRIES, Sync.rule("ai/guides/d1.md"))
        assertEquals(ConflictRule.ENTRIES, Sync.rule("ai/MEMORY.md"))
        assertEquals(ConflictRule.NEWER, Sync.rule("ai/skills/x/SKILL.md"))
        assertEquals(ConflictRule.NEWER, Sync.rule("ai/SOUL.md"))
        assertEquals(ConflictRule.REPORTS, Sync.rule("ai/reports/d1.json"))
    }

    @Test
    fun bothDevicesReportsAreKept() {
        fun r(at: Long) = SessionReport(deckId = "d", deckName = "D", at = at, mode = "tune")
        val a = ReportLog.write(listOf(r(1), r(2))).encodeToByteArray()
        val b = ReportLog.write(listOf(r(1), r(3))).encodeToByteArray()
        assertEquals(listOf(1L, 2L, 3L), ReportLog.read(SyncMerges.reports(a, b).decodeToString()).map { it.at })
    }

    // ---- the playbook and the ledger, by entry (Phase W, W.1a) --------------------------------------------------------

    private fun play(id: String, title: String, at: Long, body: String = "b") = Play(id, Play.Kind.PRINCIPLE, title, body = body, updatedAt = at)
    private fun book(next: Int, vararg p: Play) = PlaybookCodec.write(Playbook("deck", p.toList(), next)).encodeToByteArray()
    private fun read(b: ByteArray?) = PlaybookCodec.read(assertNotNull(b).decodeToString(), "deck")!!

    private fun sent(to: Map<String, String>, vararg p: Play) = PlaybookCodec.write(Playbook("deck", p.toList(), 9, to)).encodeToByteArray()

    @Test
    fun aMergeUndoneOnOneDeviceStaysUndone() {
        val (one, two, new) = listOf(play("p-1", "One", 1), play("p-2", "Two", 1), play("p-3", "New", 5))
        val base = sent(mapOf("p-2" to "p-1"), one)
        val undone = sent(emptyMap(), one, two)
        val other = sent(mapOf("p-2" to "p-1"), one, new)
        for ((a, b) in listOf(undone to other, other to undone)) read(SyncMerges.playbook(base, a, b)).let {
            assertEquals(setOf("p-1", "p-2", "p-3"), it.entries.map { e -> e.id }.toSet())
            assertEquals(emptyMap(), it.forwards)
        }
    }

    @Test
    fun twoEntriesMergedEachIntoTheOtherLeaveOne() {
        val (one, two) = listOf(play("p-1", "One", 1), play("p-2", "Two", 1))
        val into = sent(mapOf("p-2" to "p-1"), one)
        val other = sent(mapOf("p-1" to "p-2"), two)
        for ((a, b) in listOf(into to other, other to into)) read(SyncMerges.playbook(book(3, one, two), a, b)).let {
            assertEquals(listOf("p-1"), it.entries.map { e -> e.id })
            assertEquals(mapOf("p-2" to "p-1"), it.forwards)
        }
    }

    @Test
    fun aPlaybookKeepsWhatEachDeviceWroteAndDropsWhatEitherRemoved() {
        val base = book(3, play("p-1", "Old", 1), play("p-2", "Keep", 1))
        val desk = book(4, play("p-2", "Keep", 1), play("p-3", "Studied on the desk", 5)) // p-1 removed here
        val phone = book(5, play("p-1", "Old", 1), play("p-2", "Keep", 1), play("p-4", "Noted on the phone", 6))
        val merged = read(SyncMerges.playbook(base, desk, phone))
        assertEquals(listOf("p-2", "p-3", "p-4"), merged.entries.map { it.id })
        assertEquals(5, merged.next, "ids never reused")
    }

    @Test
    fun anEntryBothChangedGoesToTheNewerAndATieLandsTheSameEverywhere() {
        val base = book(2, play("p-1", "A", 1))
        val a = book(2, play("p-1", "A", 5, body = "desk's words"))
        val b = book(2, play("p-1", "A", 7, body = "phone's words"))
        assertEquals("phone's words", read(SyncMerges.playbook(base, a, b)).entries.single().body)
        assertEquals("phone's words", read(SyncMerges.playbook(base, b, a)).entries.single().body)
        val c = book(2, play("p-1", "A", 9, body = "one"))
        val d = book(2, play("p-1", "A", 9, body = "two"))
        assertEquals(read(SyncMerges.playbook(base, c, d)), read(SyncMerges.playbook(base, d, c)), "a tie is decided the same on both devices")
    }

    @Test
    fun aRefutationLaterBeatsAProofEarlier() {
        val line = play("p-1", "A line", 5)
        val proven = line.copy(check = Check(Check.ENGINE, at = 6, entry = LinePrint.of(line)), updatedAt = 6)
        // The other device checked it again and it no longer follows: its check was taken away, stamped later.
        val refuted = line.copy(updatedAt = 9)
        assertNull(read(SyncMerges.playbook(book(2, line), book(2, proven), book(2, refuted))).entries.single().check)
        assertNull(read(SyncMerges.playbook(book(2, line), book(2, refuted), book(2, proven))).entries.single().check)
    }

    @Test
    fun aCheckStrippedWithoutAStampLosesToTheProof() {
        // A device of 1.2.5–1.2.7 swept a check away without stamping the time: a tie, and the proof stands.
        val line = play("p-1", "A line", 6)
        val proven = line.copy(check = Check(Check.ENGINE, at = 6, entry = LinePrint.of(line)))
        val merged = read(SyncMerges.playbook(book(2, line), book(2, line), book(2, proven))).entries.single()
        assertNotNull(merged.check)
        assertTrue(merged.checked)
        // A check of other words than the entry holds proves nothing: the larger encoding decides the tie, the same everywhere.
        val stale = line.copy(check = Check(Check.ENGINE, at = 6, entry = "another print"))
        assertEquals(
            read(SyncMerges.playbook(book(2, line), book(2, line), book(2, stale))),
            read(SyncMerges.playbook(book(2, line), book(2, stale), book(2, line))),
        )
    }

    @Test
    fun anUnreadablePlaybookIsNeverMergedInto() {
        assertNull(SyncMerges.playbook(null, "{not a playbook".encodeToByteArray(), book(1)))
        assertNull(SyncMerges.playbook(null, book(1), "{".encodeToByteArray()))
    }

    @Test
    fun theLedgerKeepsEveryProofOfAnEntryAndStaysABareArray() {
        val p1 = Proof("hand_odds", "{\"a\":1}", at = 1)
        val p2 = Proof("goldfish", "{\"b\":2}", at = 2)
        val base = Ledger.write(listOf(Proven("gone entry", listOf(p1)), Proven("kept 41%", listOf(p1)))).encodeToByteArray()
        val desk = Ledger.write(listOf(Proven("kept 41%", listOf(p1), checkedAt = 3))).encodeToByteArray()
        val phone = Ledger.write(
            listOf(
                Proven("gone entry", listOf(p1)),
                Proven("kept 41%", listOf(p1, p2), Proven.Status.STALE, checkedAt = 4, note = "deck changed"),
                Proven("new 12%", listOf(p2)),
            ),
        ).encodeToByteArray()
        val merged = SyncMerges.ledger(base, desk, phone)!!
        assertTrue(merged.decodeToString().trimStart().startsWith("["), "a bare array, as every build reads it")
        val l = Ledger.read(merged.decodeToString())
        assertEquals(listOf("kept 41%", "new 12%"), l.map { it.entry }, "removed on the desk, gone")
        val kept = l.first()
        assertEquals(listOf(p1, p2), kept.proofs, "every proof, once")
        assertEquals(Proven.Status.STALE, kept.status, "the side checked last says stale: stale is the newer truth")
        assertNull(SyncMerges.ledger(null, "[{".encodeToByteArray(), desk), "an unreadable side is never merged")
    }

    @Test
    fun thePlaybookAndLedgerFilesMergeByEntry() {
        assertEquals(ConflictRule.PLAYBOOK, Sync.rule("ai/playbooks/deck-1.json"))
        assertEquals(ConflictRule.LEDGER, Sync.rule("ai/evidence/deck-1.json"))
    }

    /** O.2c: two desks' schedules merge schedule by schedule — none lost, a run's time kept, a deletion and a pause held. */
    @Test
    fun schedulesMergeByIdAndNoneIsLost() {
        assertEquals(ConflictRule.SCHEDULES, Sync.rule("ai/" + Schedules.PATH))
        val p = RunProfile.preset(RunProfile.LOOK_ONLY)
        fun s(id: String, desk: String, last: Long = 0, paused: Boolean = false) =
            Schedule(id = id, brief = "b $id", profile = p, everyMinutes = 60, desk = desk, lastRun = last, lastConversation = if (last > 0) "sched-$id-$last" else "", paused = paused)
        val base = listOf(s("a", "A"), s("gone", "A"))
        val mine = listOf(s("a", "A", last = 100), s("gone", "A"), s("mineNew", "A"))
        val theirs = listOf(s("a", "A", paused = true), s("theirsNew", "B"))
        val out = Schedules.read(SyncMerges.schedules(Schedules.write(base).encodeToByteArray(), Schedules.write(mine).encodeToByteArray(), Schedules.write(theirs).encodeToByteArray())!!.decodeToString())
        assertEquals(setOf("a", "mineNew", "theirsNew"), out.map { it.id }.toSet(), "each desk's new one kept, the deleted one gone")
        val a = out.first { it.id == "a" }
        assertEquals(100L, a.lastRun, "the run's time")
        assertEquals("sched-a-100", a.lastConversation)
        assertTrue(a.paused, "the pause made on the other side")
        // The same merge either way round.
        val back = Schedules.read(SyncMerges.schedules(Schedules.write(base).encodeToByteArray(), Schedules.write(theirs).encodeToByteArray(), Schedules.write(mine).encodeToByteArray())!!.decodeToString())
        assertEquals(out.sortedBy { it.id }, back.sortedBy { it.id })
        assertNull(SyncMerges.schedules(null, "not json".encodeToByteArray(), Schedules.write(theirs).encodeToByteArray()))
    }

    @Test
    fun anEditToAnIdSleepMergedAwayFollowsItsForwardEitherWayRound() {
        // Both devices had line-1 and line-2 saying the same; the desk slept and merged line-2 into line-1.
        val one = play("line-1", "Aluber in", 10)
        val two = play("line-2", "Aluber in", 10)
        val base = book(3, one, two)
        val slept = PlaybookCodec.write(Playbook("deck", listOf(one.copy(sources = listOf(Source("a")), updatedAt = 11)), 3, mapOf("line-2" to "line-1"))).encodeToByteArray()
        // The phone, not yet seeing the sleep, edited line-2.
        val edited = book(3, one, two.copy(body = "Aluber, then Mirrorjade", updatedAt = 20, sources = listOf(Source("the person, 2026-12-01"))))
        for ((a, b) in listOf(slept to edited, edited to slept)) {
            val m = read(SyncMerges.playbook(base, a, b))
            assertEquals(listOf("line-1"), m.entries.map { it.id }, "line-2 is never an entry again")
            assertEquals("Aluber, then Mirrorjade", m.entries.single().body, "the edit landed on the successor")
            assertEquals(setOf("a", "the person, 2026-12-01"), m.entries.single().sources.map { it.ref }.toSet())
            assertEquals("line-1", m.forward("line-2"))
        }
        // An edit older than the successor does not overwrite it, and still never resurrects line-2.
        val stale = book(3, one, two.copy(body = "older words", updatedAt = 5))
        val m = read(SyncMerges.playbook(base, slept, stale))
        assertEquals(listOf("line-1"), m.entries.map { it.id })
        assertEquals("b", m.entries.single().body)
    }
}
