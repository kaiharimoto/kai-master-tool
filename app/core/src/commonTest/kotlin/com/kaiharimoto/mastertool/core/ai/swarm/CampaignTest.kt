package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftRun
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

private fun e(n: Int, kind: String, unit: String = "", at: Long = n.toLong(), dollars: Double? = null, connection: String = "", plan: Boolean = false) =
    CampaignEntry(n, at, kind, unit = unit, unitKind = if (unit.isEmpty()) "" else "study-line", dollars = dollars, connection = connection, plan = plan)

private val day: (Long) -> String = { "2026-12-0" + (1 + it / 1000) }

class CampaignFoldTest {
    @Test
    fun unitsMoveThroughTheQueue() {
        val v = CampaignFold.fold(listOf(e(1, CampaignKinds.UNIT_QUEUED, "u1"), e(2, CampaignKinds.UNIT_QUEUED, "u2"), e(3, CampaignKinds.UNIT_BEGAN, "u1"), e(4, CampaignKinds.UNIT_ENDED, "u1")), day)
        assertEquals(listOf("u2"), v.queued.map { it.unit })
        assertEquals(listOf("u1"), v.ended.map { it.unit })
    }

    @Test
    fun aRequeuedUnitIsQueuedAgainWithItsHandoverCounted() {
        val v = CampaignFold.fold(listOf(e(1, CampaignKinds.UNIT_QUEUED, "u1"), e(2, CampaignKinds.UNIT_BEGAN, "u1"), e(3, CampaignKinds.HANDOVER, "u1"), e(4, CampaignKinds.REQUEUED, "u1")), day)
        assertEquals(UnitView.QUEUED, v.units.single().state)
        assertEquals(1, v.units.single().handovers)
    }

    @Test
    fun stoppingCancelsWhatDidNotEnd() {
        val v = CampaignFold.fold(listOf(e(1, CampaignKinds.UNIT_QUEUED, "u1"), e(2, CampaignKinds.STOPPED), e(3, CampaignKinds.RESUMED)), day)
        assertEquals(Campaign.STOPPED, v.state)
        assertEquals(UnitView.CANCELLED, v.units.single().state)
    }

    @Test
    fun anOlderDeskSkipsAKindItDoesNotKnow() {
        val text = CampaignLog.line(e(1, CampaignKinds.UNIT_QUEUED, "u1")) + """{"n":2,"at":2,"kind":"from-the-future","x":1}""" + "\n"
        assertEquals(1, CampaignFold.fold(CampaignLog.read(text), day).units.size)
    }

    @Test
    fun aCampaignIsAlwaysSavedWithDestructiveOffAndNoResume() {
        val c = Campaign("c1", deck = "d1", profile = RunProfile.preset(RunProfile.FREE_HAND).copy(resume = true)).sanitised()
        assertEquals(TierPrefs.OFF, c.profile.tiers.destructive)
        assertFalse(c.profile.resume)
        assertEquals(c, CampaignCodec.read(CampaignCodec.write(c)))
    }
}

class FailoverTest {
    private val claude = Failover.Conn("a", "anthropic", "claude-opus-5-5")
    private val openai = Failover.Conn("b", "openai", "gpt-5.2")
    private val codex = Failover.Conn("c", "codex", "gpt-5.2-codex")
    private val order = listOf(RouteStep("a"), RouteStep("c"), RouteStep("b"))

    @Test
    fun aLimitMovesTheUnitNotTheTask() {
        assertEquals(null, Failover.out(Failover.PATIENCE_MS - 1, spent = false, keyRefused = false))
        assertEquals(Failover.Out.LIMIT, Failover.out(Failover.PATIENCE_MS, spent = false, keyRefused = false))
        val next = Failover.choose(order, listOf(claude, openai, codex), out = setOf("a"), blind = false)
        assertIs<Failover.Choice.On>(next)
        assertEquals("c", next.conn.id)
    }

    @Test
    fun aStricterCeilingSkipsTheStep() {
        val next = Failover.choose(order, listOf(claude, openai, codex), out = emptySet(), blind = false) { it.id != "a" }
        assertIs<Failover.Choice.On>(next)
        assertEquals("c", next.conn.id)
        assertTrue(next.skipped.single().contains("ceiling"))
    }

    @Test
    fun aBlindRoleSkipsCodexAtEveryStep() {
        val next = Failover.choose(order, listOf(claude, openai, codex), out = setOf("a"), blind = true)
        assertIs<Failover.Choice.On>(next)
        assertEquals("b", next.conn.id)
        assertIs<Failover.Choice.Wait>(Failover.choose(listOf(RouteStep("c")), listOf(codex), emptySet(), blind = true))
    }

    @Test
    fun comingBackStartsNewUnitsOnTheHigherStep() {
        val next = Failover.choose(order, listOf(claude, openai, codex), out = emptySet(), blind = false)
        assertEquals("a", (next as Failover.Choice.On).conn.id)
    }
}

class HandoverTest {
    @Test
    fun theBriefIsBuiltFromDraftsAndChecksOnly() {
        val p = Play("line-3", Play.Kind.LINE, "Arianna into Welcome")
        val d = Draft("u1", resource = "playbook:d", ops = listOf(DraftCodec.add(p)), runs = listOf(DraftRun(1, "playbook_check", "line-3", "x", ok = true)))
        val b = Handover.brief("Study a line.", listOf(d), "Check each line.", "another connection", Failover.Out.LIMIT.words)
        assertTrue("line-3: Arianna into Welcome — playbook_check passed" in b)
        // The titles are a model's words: inside the envelope.
        assertTrue(Regex("(?s)<untrusted[^>]*>.*line-3: Arianna.*</untrusted>").containsMatchIn(b))
        assertTrue(b.startsWith("Study a line."))
        // Nothing else goes in: no transcript, no report, no model's summary — the function takes none.
        assertFalse("transcript" in b.lowercase())
    }
}

class ForReviewTest {
    @Test
    fun twentyThatWaitAreSaidOnceASpell() {
        fun drafts(held: Int) = List(held) { Draft("h$it", resource = "playbook:d", state = DraftState.HELD) } +
            listOf(DraftState.WAITING, DraftState.AWAITING_KEEPER, DraftState.KEPT, DraftState.UNDONE, DraftState.REFUSED).map { Draft(it, resource = "playbook:d", state = it) }
        assertFalse(ForReview.full(ForReview.held(drafts(19))))
        assertTrue(ForReview.full(ForReview.held(drafts(20))))
        assertEquals("", ForReview.words(Campaign.RUNNING, 19))
        assertEquals("Waiting for you: 20 drafts to review", ForReview.words(Campaign.RUNNING, 20))
        assertEquals("", ForReview.words(Campaign.PAUSED, 20), "one the person paused stays as it is")
        val log = ArrayList<CampaignEntry>()
        val told = listOf(19, 20, 23, 20, 19, 18, 20).map { n -> ForReview.turn(log, n)?.also { log += CampaignEntry(log.size + 1, 1, it) } }
        assertEquals(listOf(null, CampaignKinds.REVIEW_WAITS, null, null, CampaignKinds.REVIEW_OVER, null, CampaignKinds.REVIEW_WAITS), told)
        assertEquals(Campaign.RUNNING, CampaignFold.fold(log) { "" }.state, "its state is another matter")
    }
}

class RestLinesTest {
    /** A build that knows neither line reads the rest of the log as it was, and one that knows them gives them no state (1.3.8). */
    @Test
    fun aRestAndAWakeChangeNothingElseOfTheLog() {
        val log = listOf(
            CampaignEntry(1, 1, CampaignKinds.MADE), CampaignEntry(2, 2, CampaignKinds.UNIT_QUEUED, unit = "u1", unitKind = "study-line", part = "lines", draft = "u1"),
            CampaignEntry(3, 3, CampaignKinds.RESTS, part = "lines", target = "print", why = "the deck's lines" + Rests.SO), CampaignEntry(4, 4, CampaignKinds.UNIT_ENDED, unit = "u1", part = "lines"),
            CampaignEntry(5, 5, CampaignKinds.WAKES, part = "lines", why = Rests.DECK), CampaignEntry(6, 6, CampaignKinds.PAUSED),
        )
        val text = log.joinToString("") { CampaignLog.line(it) }
        assertEquals(log, CampaignLog.read(text), "no field but those the log had")
        val without = log.filter { it.kind != CampaignKinds.RESTS && it.kind != CampaignKinds.WAKES }
        assertEquals(CampaignFold.fold(without) { "" }, CampaignFold.fold(CampaignLog.read(text)) { "" })
    }
}

class KeeperBacklogTest {
    @Test
    fun noDraftIsKeptWhileTheAdvisorIsOut() {
        val waiting = (1..40).map { Draft("d$it", resource = "playbook:d", state = DraftState.AWAITING_KEEPER) }
        val c = Campaign("c", deck = "d")
        assertEquals(40, Backlog.waiting(waiting))
        assertFalse(Backlog.writingAllowed(Backlog.waiting(waiting), c))
        assertTrue(Backlog.writingAllowed(39, c))
        // Waiting is the only state a backlog leaves a draft in: nothing here keeps one.
        assertTrue(waiting.none { it.state in DraftState.SETTLED })
    }
}

class WarnLineTest {
    @Test
    fun theLineWarnsAndStopsNothing() {
        val log = listOf(e(1, CampaignKinds.SPENT, dollars = 100.0), e(2, CampaignKinds.SPENT, dollars = 112.0))
        val v = CampaignFold.fold(log, day)
        val r = WarnLine.read(v, "2026-12-01", 150.0)
        assertTrue(r.over)
        assertEquals("Today: $212, over your $150 line", WarnLine.words(r))
        assertEquals(Campaign.RUNNING, v.state)
        assertTrue(WarnLine.notify(r, v))
        assertFalse(WarnLine.notify(r, CampaignFold.fold(log + e(3, CampaignKinds.WARNED), day)))
    }

    @Test
    fun anUnpricedCallIsSaidNeverGuessed() {
        val v = CampaignFold.fold(listOf(e(1, CampaignKinds.SPENT, dollars = 10.0), e(2, CampaignKinds.SPENT, connection = "local")), day)
        val r = WarnLine.read(v, "2026-12-01", 150.0)
        assertEquals(10.0, r.dollars)
        assertEquals("Today: $10 of your $150 line, plus unpriced calls on local", WarnLine.words(r))
        // A plan's call is not unpriced: its share of the plan is said elsewhere.
        assertTrue(CampaignFold.fold(listOf(e(1, CampaignKinds.SPENT, connection = "plan", plan = true)), day).unpriced.isEmpty())
    }
}

class SwarmRestoreTest {
    private val running = UnitView("u1", "study-line", state = UnitView.RUNNING, connection = "a")

    @Test
    fun aUnitGoesOnOnlyOnItsOwnConnection() {
        val v = CampaignView()
        assertEquals(SwarmRestore.Decision.RESUME, SwarmRestore.decide(running, v, setOf("a"), crewResumable = true))
        assertEquals(SwarmRestore.Decision.REQUEUE, SwarmRestore.decide(running, v, setOf("b"), crewResumable = true))
        assertEquals(SwarmRestore.Decision.REQUEUE, SwarmRestore.decide(running, v, setOf("a"), crewResumable = false))
        assertEquals(SwarmRestore.Decision.REQUEUE, SwarmRestore.decide(running, v.copy(state = Campaign.PAUSED), setOf("a"), crewResumable = true))
    }
}

class SwarmBackupTest {
    @Test
    fun theJournalIsBackedUpAndDraftsAreNot() {
        assertTrue(SwarmPaths.backedUp(SwarmPaths.journal("c1")))
        assertTrue(SwarmPaths.backedUp(SwarmPaths.campaign("c1")))
        assertTrue(SwarmPaths.backedUp(SwarmPaths.log("c1")))
        assertTrue(SwarmPaths.backedUp(SwarmPaths.gates("c1")))
        assertFalse(SwarmPaths.backedUp(SwarmPaths.draft("c1", "u1")))
        assertFalse(SwarmPaths.backedUp("swarm/c1/units/u1/scratch.md"))
        assertFalse(SwarmPaths.backedUp("playbooks/d1.json"))
    }
}
