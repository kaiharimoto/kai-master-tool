package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.QuietHours
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepApply
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.playbookStored
import com.kaiharimoto.neue.ai.swarm.SwarmCampaigns
import com.kaiharimoto.neue.ai.swarm.SwarmFiles
import com.kaiharimoto.neue.ai.swarm.SwarmScheduler
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.swarm.SwarmUnit
import kotlin.test.assertNotEquals
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import kotlinx.serialization.json.JsonObject
import java.io.File
import java.nio.file.Files
import java.time.LocalTime
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** The on-path review of Heavy Swarm, held on the real app: a restart never writes over a settled draft, and the rest. */
class SwarmOnPathTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun on(h: NeueHolders) = h.neue.update { it.copy(ai = it.ai.copy(heavySwarm = true)) }

    private fun campaign(h: NeueHolders, deck: String): Campaign {
        val c = Campaign(id = "c-" + UUID.randomUUID().toString().take(8), name = "Test", deck = deck, made = 1, desk = h.swarm.campaigns.deskId).sanitised()
        h.swarm.campaigns.save(c)
        h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 1, CampaignKinds.MADE) }
        return c
    }

    @Test
    fun aUnitQueuedAgainAfterARestartNeverWritesOverItsSettledDraft() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-restart")
        val line = Play(id = "line-1", kind = Play.Kind.LINE, title = "A line", body = "Its steps.")
        for (state in listOf(DraftState.WAITING, DraftState.KEPT, DraftState.HELD)) {
            val id = "u-$state"
            val settled = Draft(id, campaign = c.id, unit = id, resource = "playbook:deck-restart", deck = "deck-restart", ops = listOf(DraftCodec.add(line)), state = state)
            h.swarm.saveDraft(settled)
            // The restart path: the unit is run again with nothing carried (its draft is not open).
            val r = h.swarm.runUnit(c.id, "deck-restart", id, "brief", AiConnection("c1", "anthropic", model = "scripted"), null)
            assertNull(r.draft)
            assertEquals(Swarms.SETTLED, r.failure)
            // And an open draft saved over it by a call still in flight is refused.
            h.swarm.saveDraft(settled.copy(state = DraftState.OPEN, ops = emptyList()))
            val now = h.swarm.draft(c.id, id)!!
            assertEquals(state, now.state)
            assertEquals(1, now.ops.size)
        }
    }

    @Test
    fun undoingAHoldWhoseEntriesStayedTakesThemOutOrSaysItCouldNot() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-held-" + UUID.randomUUID().toString().take(6)
        val c = campaign(h, deck)
        val learn = AiLearn(h = h, ai = h.ai)
        val empty = Playbook(deck)
        learn.save(empty)
        val draft = Draft("d1", campaign = c.id, unit = "u1", resource = "playbook:$deck", deck = deck, ops = listOf(DraftCodec.add(Play(id = "line-1", kind = Play.Kind.LINE, title = "A line", body = "Its steps."))), state = DraftState.HELD)
        val applied = KeepApply.apply(empty, draft, 5L).getOrThrow()
        learn.save(applied.book)
        h.swarm.saveDraft(draft)
        // A Keep whose undo failed: HELD, its undo kept, its entry still in the playbook.
        val held = JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.HELD, by = DecidedBy(keepers = listOf(Who("a", "openai", "g"))), undo = applied.undo, items = applied.items)
        SwarmFiles.append(File(h.ai.files.root, SwarmPaths.journal(c.id)), KeepJournal.line(held))
        val said = h.swarm.reverse(c.id, 1, JournalOutcome.UNDONE, DecidedBy.DESK, "take it out")
        assertEquals("Undone.", said)
        assertTrue(h.ai.playbookStored(deck)!!.entries.isEmpty(), "its entry is out of the playbook")
        assertEquals(DraftState.UNDONE, h.swarm.draft(c.id, "d1")!!.state)
    }

    @Test
    fun aUnitStartedByHandLogsWhatItSpent() {
        val h = TestHolders.make(scope)
        on(h)
        val hand = h.swarm.handCampaign("deck-hand-" + UUID.randomUUID().toString().take(6))
        h.swarm.campaigns.spentOn(hand, AiConnection("c1", "anthropic", model = "scripted"), Usage(input = 1_000, output = 100), false, "a unit")
        assertTrue(h.swarm.campaigns.log(hand).any { it.kind == CampaignKinds.SPENT })
    }

    private fun principleDraft(c: Campaign, deck: String, state: String = DraftState.WAITING) = Draft(
        "d1", campaign = c.id, unit = "u1", resource = "playbook:$deck", deck = deck, state = state,
        ops = listOf(DraftCodec.add(Play(id = "principle-1", kind = Play.Kind.PRINCIPLE, title = "Hold Ash", body = "Keep Ash for their starter."))),
    )

    private fun line(h: NeueHolders, c: Campaign, e: JournalEntry) = SwarmFiles.append(File(h.ai.files.root, SwarmPaths.journal(c.id)), KeepJournal.line(e))

    @Test
    fun taintIsOnTheDraftAsTheCrewRecordsIt() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-taint")
        val d = Draft("u1", campaign = c.id, unit = "u1", resource = "playbook:deck-taint", deck = "deck-taint")
        h.swarm.saveDraft(d)
        val unit = com.kaiharimoto.neue.ai.swarm.SwarmUnit(c.id, "u1", "deck-taint", "swarm-taint", "brief", d, h.swarm::saveDraft) { x -> h.swarm.draft(x.campaign, x.id) }
        h.swarm.units["swarm-taint"] = unit
        try {
            h.ai.crews.reviews.taint("swarm-taint", "t1", listOf("web_fetch https://example.org/a"))
            assertEquals(listOf("web_fetch https://example.org/a"), h.swarm.draft(c.id, "u1")!!.outside, "on disk at once, before the unit ends")
        } finally {
            h.swarm.units.remove("swarm-taint")
        }
    }

    @Test
    fun aRecoveredKeepLandsOnlyUnderTheClaimAndOnce() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-rec-" + UUID.randomUUID().toString().take(6)
        val c = campaign(h, deck)
        val learn = AiLearn(h = h, ai = h.ai)
        val d = principleDraft(c, deck)
        val applied = KeepApply.apply(Playbook(deck), d, 5L).getOrThrow()
        // The app stopped after the save, before the journal's KEPT: the intent and the entries are there.
        learn.save(applied.book)
        h.swarm.saveDraft(d.copy(decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = DecidedBy(keepers = listOf(Who("a", "openai", "g"))))))
        line(h, c, JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING), by = DecidedBy(keepers = listOf(Who("a", "openai", "g"))), undo = applied.undo, items = applied.items))
        val other = "another-job"
        // A live job's claim: the board lets go of a claim whose holder is not at work.
        h.ai.crews.jobsAlive += other
        assertNull(h.ai.crews.board.take(other, listOf(com.kaiharimoto.mastertool.core.ai.crew.Claim("playbook:$deck", write = true)), wait = false))
        try {
            h.swarm.judge(c.id, "d1")
            assertEquals(DraftState.WAITING, h.swarm.draft(c.id, "d1")!!.state, "the claim is another's: it waits")
            assertTrue(h.swarm.journal(c.id).none { it.outcome == JournalOutcome.KEPT })
        } finally {
            h.ai.crews.board.release(other)
            h.ai.crews.jobsAlive -= other
        }
        h.swarm.judge(c.id, "d1")
        assertEquals(DraftState.KEPT, h.swarm.draft(c.id, "d1")!!.state)
        assertEquals(1, h.ai.playbookStored(deck)!!.entries.size, "never applied twice")
    }

    /**
     * The person changes a kept line as it is checked, and the check does not prove it: their words are never taken out with the
     * Keep (B1366). The draft is held, which says so.
     */
    @Test
    fun anEditMadeWhileAKeepIsCheckedIsNeverTakenBackWithIt() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-edited-" + UUID.randomUUID().toString().take(6)
        val c = campaign(h, deck)
        val learn = AiLearn(h = h, ai = h.ai)
        val line = Play(id = "line-1", kind = Play.Kind.LINE, title = "A line", body = "Its steps.")
        val d = principleDraft(c, deck).copy(ops = listOf(DraftCodec.add(line)))
        val applied = KeepApply.apply(Playbook(deck), d, 5L).getOrThrow()
        learn.save(applied.book)
        val by = DecidedBy(keepers = listOf(Who("a", "openai", "g")))
        h.swarm.saveDraft(d.copy(decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = by)))
        line(h, c, JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING), by = by, undo = applied.undo, items = applied.items))
        val mine = "My own words, written while it was checked."
        val once = AtomicBoolean()
        h.swarm.moment = { at ->
            if (at == Swarms.Moment.KEEP_SAVED && once.compareAndSet(false, true)) h.ai.playbookStored(deck)!!.let { b -> learn.save(b.with(b.entries.single().copy(body = mine))) }
        }
        // No such deck is saved, so the check cannot run.
        h.swarm.judge(c.id, "d1")
        assertTrue(once.get(), "it was checked")
        assertEquals(listOf(mine), h.ai.playbookStored(deck)!!.entries.map { it.body })
        assertEquals(DraftState.HELD, h.swarm.draft(c.id, "d1")!!.state)
    }

    /**
     * The app ended between a Keep's save and its journal line, and its campaign stopped, or paused, before that draft was looked
     * at again (B481): its entries are in the playbook, so the journal says who kept them at the next launch, and nobody is asked.
     */
    @Test
    fun aKeepThatLandedIsWrittenDownThoughItsCampaignWasStopped() = runBlocking {
        for (kind in listOf(CampaignKinds.STOPPED, CampaignKinds.PAUSED)) {
            val h = TestHolders.make(scope)
            on(h)
            val deck = "deck-stopped-" + UUID.randomUUID().toString().take(6)
            val c = campaign(h, deck)
            val d = principleDraft(c, deck)
            val applied = KeepApply.apply(Playbook(deck), d, 5L).getOrThrow()
            AiLearn(h = h, ai = h.ai).save(applied.book)
            val by = DecidedBy(keepers = listOf(Who("a", "openai", "g")))
            h.swarm.saveDraft(d.copy(decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = by)))
            // One that never landed waits as it did: judging it would ask the advisor.
            h.swarm.saveDraft(d.copy(id = "d2"))
            line(h, c, JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING, "Made up."), by = by, undo = applied.undo, items = applied.items))
            h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 5, kind) }
            h.swarm.judgeHandWaiting()
            withTimeout(20_000) { while (h.swarm.draft(c.id, "d1")!!.state != DraftState.KEPT) delay(20) }
            val kept = h.swarm.journal(c.id).single { it.outcome == JournalOutcome.KEPT }
            assertEquals(listOf("Made up."), kept.reasons, kind)
            assertEquals(1, h.ai.playbookStored(deck)!!.entries.size, "never applied twice")
            assertEquals(d.state, h.swarm.draft(c.id, "d2")!!.state, "nobody is asked")
            assertTrue(h.swarm.journal(c.id).none { it.draft == "d2" })
        }
    }

    /**
     * A campaign stopped, or paused, in the very moment the loop that looks at waiting drafts is ending: its last look found none,
     * and it has not ended yet. The Keep that landed is written down all the same (B1159).
     */
    @Test
    fun aStopAsTheWaitingDraftsLoopEndsIsLookedAt() = runBlocking {
        for (kind in listOf(CampaignKinds.STOPPED, CampaignKinds.PAUSED)) {
            val h = TestHolders.make(scope)
            on(h)
            val deck = "deck-ending-" + UUID.randomUUID().toString().take(6)
            val c = campaign(h, deck)
            val d = principleDraft(c, deck)
            val applied = KeepApply.apply(Playbook(deck), d, 5L).getOrThrow()
            AiLearn(h = h, ai = h.ai).save(applied.book)
            val by = DecidedBy(keepers = listOf(Who("a", "openai", "g")))
            h.swarm.saveDraft(d.copy(decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = by)))
            line(h, c, JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING), by = by, undo = applied.undo, items = applied.items))
            val ends = AtomicInteger()
            h.swarm.moment = { at ->
                // It runs, so the look passed it by: a campaign that runs looks at its own.
                if (at == Swarms.Moment.HAND_LOOP_ENDS && ends.getAndIncrement() == 0) h.swarm.campaigns.run { if (kind == CampaignKinds.STOPPED) stop(c.id) else pause(c.id) }
            }
            h.swarm.judgeHandWaiting()
            withTimeout(20_000) { while (h.swarm.draft(c.id, "d1")!!.state != DraftState.KEPT) delay(20) }
            assertEquals(1, h.swarm.journal(c.id).count { it.outcome == JournalOutcome.KEPT }, kind)
            // And it ends then: one look for what was asked, and no more.
            withTimeout(20_000) { while (ends.get() < 2) delay(20) }
            h.swarm.judgeHandWaiting()
            withTimeout(20_000) { while (ends.get() < 3) delay(20) }
        }
    }

    /** A campaign that runs and, in its quiet hours, asks nobody. */
    private fun atRest(h: NeueHolders, deck: String): Campaign {
        val hour = LocalTime.now().hour
        val c = campaign(h, deck).copy(quiet = QuietHours(hour, (hour + 12) % 24))
        h.swarm.campaigns.save(c)
        h.swarm.campaigns.resume(c.id)
        return c
    }

    /** In the next moment [at], which is held open until [then] is done by another hand, or has had long enough and waits. */
    private fun beside(h: NeueHolders, at: Swarms.Moment, then: () -> Unit): () -> Thread? {
        val once = AtomicBoolean()
        var hand: Thread? = null
        h.swarm.moment = { if (it == at && once.compareAndSet(false, true)) hand = thread { then() }.also { t -> t.join(500) } }
        return { hand }
    }

    /**
     * Heavy Swarm switched off and on again before a campaign's loop had ended: its end leaves the list to the loop that began
     * meanwhile, so a later Go on begins no second one beside it, each of them paid for.
     */
    @Test
    fun aLoopThatEndsLateLeavesTheOneAfterItOnTheList() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val c = atRest(h, "deck-late")
        val first = h.swarm.campaigns.loopOf(c.id)!!
        val once = AtomicBoolean()
        val switched = CompletableDeferred<Unit>()
        h.swarm.moment = { at ->
            if (at == Swarms.Moment.LOOP_LEAVES && once.compareAndSet(false, true)) {
                runBlocking { switched.await() }
                h.swarm.campaigns.resume(c.id)
            }
        }
        // Begun, so that its end is its own.
        delay(100)
        h.swarm.campaigns.switchedOff()
        switched.complete(Unit)
        withTimeout(20_000) { first.join() }
        val second = h.swarm.campaigns.loopOf(c.id)
        assertTrue(second != null && second !== first && second.isActive, "the one that began meanwhile")
        h.swarm.campaigns.resume(c.id)
        assertSame(second, h.swarm.campaigns.loopOf(c.id))
        h.swarm.campaigns.stop(c.id)
    }

    /**
     * A deck that is gone is studied no more, whoever deleted it (B1320): its campaign went on for ever, a unit paid for after
     * another, and wrote a playbook and a book of a deck nobody can open.
     */
    @Test
    fun aCampaignEndsWithItsDeck() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        val ways = listOf<suspend (String) -> Unit>({ h.deps.deckRepository.delete(it); h.deckGone(it) }, { assertTrue(sync.apply(SyncedDeck.path(it), null)) })
        ways.forEachIndexed { n, gone ->
            val (deck, other) = listOf("deck-gone-$n-", "deck-stays-$n-").map { it + UUID.randomUUID().toString().take(6) }
            listOf(deck, other).forEach { h.deps.deckRepository.save(it, it, Deck(List(40) { CardId(12580477) }, emptyList(), emptyList())) }
            val (its, beside) = atRest(h, deck) to atRest(h, other)
            val loop = h.swarm.campaigns.loopOf(its.id)!!
            // One started by hand there waits for an advisor, who would be asked again and again.
            val hand = principleDraft(its, deck, DraftState.AWAITING_KEEPER).copy(campaign = h.swarm.handCampaign(deck))
            h.swarm.saveDraft(hand)
            gone(deck)
            assertEquals(Campaign.STOPPED, h.swarm.campaigns.view(its.id).state)
            assertEquals("its deck was deleted", h.swarm.campaigns.log(its.id).last().why)
            withTimeout(5_000) { loop.join() }
            assertEquals(DraftState.UNDONE, h.swarm.draft(hand.campaign, hand.id)!!.state)
            assertEquals(Campaign.RUNNING, h.swarm.campaigns.view(beside.id).state)
            h.swarm.campaigns.stop(beside.id)
        }
    }

    /** A deck deleted after its Keep was decided and before it landed: no playbook is made again for it (B1369). */
    @Test
    fun aKeepNeverLandsForADeckDeletedMeanwhile() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-went-" + UUID.randomUUID().toString().take(6)
        val c = campaign(h, deck)
        val hold = Play(id = "principle-1", kind = Play.Kind.PRINCIPLE, title = "Hold the lantern", body = "Keep the made-up lantern for their starter, and never for their second monster.", sources = listOf(Source("Ai's own study", "")))
        val by = DecidedBy(keepers = listOf(Who("a", "openai", "g")))
        val d = principleDraft(c, deck).copy(ops = listOf(DraftCodec.add(hold)), decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = by))
        h.swarm.saveDraft(d)
        val lands = AtomicBoolean()
        h.swarm.moment = { at -> if (at == Swarms.Moment.KEEP_LANDS) h.swarm.lost(deck).also { lands.set(true) } }
        val said = h.swarm.judge(c.id, "d1")
        assertTrue(lands.get(), said)
        assertFalse(File(h.ai.files.root, PlaybookPaths.of(deck)).exists(), said)
        assertEquals(DraftState.UNDONE, h.swarm.draft(c.id, "d1")!!.state)
        assertTrue(h.swarm.journal(c.id).isEmpty())
    }

    /** A backup put the deck back, and its campaign, which the person goes on with: what that studies is judged, as before. */
    @Test
    fun aCampaignPutBackWithItsDeckIsJudgedAgain() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-back-" + UUID.randomUUID().toString().take(6)
        suspend fun kept() = h.deps.deckRepository.save(deck, deck, Deck(List(40) { CardId(12580477) }, emptyList(), emptyList()))
        kept()
        val c = atRest(h, deck)
        h.deps.deckRepository.delete(deck)
        h.deckGone(deck)
        kept()
        h.swarm.campaigns.resume(c.id)
        val d = principleDraft(c, deck)
        h.swarm.saveDraft(d)
        val said = h.swarm.judge(c.id, d.id)
        h.swarm.campaigns.stop(c.id)
        assertFalse("The deck was deleted" in said, said)
    }

    /** The same with Heavy Swarm switched off and nothing of it built since the app opened: it is not taken up as it is switched on. */
    @Test
    fun aCampaignAtRestEndsWithItsDeckToo() = runBlocking {
        val c = campaign(TestHolders.make(scope), "deck-rest-" + UUID.randomUUID().toString().take(6))
        val h = TestHolders.make(scope)
        assertFalse(h.swarmStarted)
        h.deckGone(c.deck)
        assertEquals(Campaign.STOPPED, h.swarm.campaigns.view(c.id).state)
    }

    /** A phone's Go on and the desk's in the same moment begin one loop. */
    @Test
    fun twoGoOnsAtOnceBeginOneLoop() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-twice")
        val hour = LocalTime.now().hour
        h.swarm.campaigns.save(c.copy(quiet = QuietHours(hour, (hour + 12) % 24)))
        var others: Job? = null
        val hand = beside(h, Swarms.Moment.LOOP_BEGINS) {
            h.swarm.campaigns.resume(c.id)
            others = h.swarm.campaigns.loopOf(c.id)
        }
        h.swarm.campaigns.resume(c.id)
        hand()!!.join()
        assertSame(others, h.swarm.campaigns.loopOf(c.id))
        h.swarm.campaigns.stop(c.id)
    }

    /** A campaign gone on with just as none was seen to run: the computer stays awake for it. */
    @Test
    fun theComputerStaysAwakeForACampaignGoneOnWithAsItWasLetGo() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        h.neue.update { it.copy(ai = it.ai.copy(swarmKeepAwake = true)) }
        val said = CopyOnWriteArrayList<Boolean>()
        h.swarm.campaigns.computer = object : SwarmCampaigns.Computer {
            override val held get() = said.lastOrNull() == true
            override fun hold(): String? = null.also { said += true }
            override fun release() {
                if (held) said += false
            }
        }
        val c = atRest(h, "deck-awake")
        withTimeout(20_000) { while (said.toList() != listOf(true)) delay(20) }
        val hand = beside(h, Swarms.Moment.NONE_RUNS) { h.swarm.campaigns.resume(c.id) }
        h.swarm.campaigns.pause(c.id)
        withTimeout(20_000) { while (said.toList() != listOf(true, false, true)) delay(20) }
        hand()!!.join()
        assertEquals(Campaign.RUNNING, h.swarm.campaigns.view(c.id).state)
        h.swarm.campaigns.stop(c.id)
    }

    /**
     * The app ended before the playbook's save, in a version whose ids were a number alone, and the number the Keep was to use was
     * given to an entry of the person's since: it is theirs, and no advisor's Keep (B481, B482, reviewer B). Under an id of today's,
     * which carries a print of its words, it is the Keep's own that the person has edited since, and it is written down as kept.
     */
    @Test
    fun anEntrySomebodyElseWroteIsNotTakenForAKeepThatNeverLanded() = runBlocking {
        for (old in listOf(true, false)) {
            val h = TestHolders.make(scope)
            on(h)
            val deck = "deck-mine-" + UUID.randomUUID().toString().take(6)
            val c = campaign(h, deck)
            val d = principleDraft(c, deck)
            val applied = KeepApply.apply(Playbook(deck), d, 5L).getOrThrow()
            val was = applied.book.entries.single()
            val id = if (old) PlaybookIds.plain(was.id) else was.id
            val undo = applied.undo.map { it.copy(id = id, after = it.after?.replace(was.id, id)) }
            AiLearn(h = h, ai = h.ai).save(Playbook(deck, entries = listOf(was.copy(id = id, title = "Mine", body = "My own words on it."))))
            val by = DecidedBy(keepers = listOf(Who("a", "openai", "g")))
            h.swarm.saveDraft(d.copy(decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = by)))
            line(h, c, JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING, "Made up."), by = by, undo = undo, items = applied.items))
            h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 5, CampaignKinds.STOPPED) }
            h.swarm.judgeHandWaiting()
            if (old) {
                delay(1_000)
                assertEquals(DraftState.WAITING, h.swarm.draft(c.id, "d1")!!.state, "nobody kept it")
                // Gone on with, days later: held for the person, never said to be the advisor's.
                assertEquals("Held for you: its entry does not read as it was kept.", h.swarm.judge(c.id, "d1"))
                assertEquals(DraftState.HELD, h.swarm.draft(c.id, "d1")!!.state)
                assertTrue(h.swarm.journal(c.id).none { it.outcome == JournalOutcome.KEPT })
            } else {
                withTimeout(20_000) { while (h.swarm.draft(c.id, "d1")!!.state != DraftState.KEPT) delay(20) }
            }
            assertEquals("Mine", h.ai.playbookStored(deck)!!.entries.single().title, "as the person left it")
        }
    }

    /** The app ended between the journal's line and the draft's own (B465): settled by that line, never kept a second time. */
    @Test
    fun aDraftTheJournalHasSettledIsNotJudgedAgain() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        for ((outcome, state) in listOf(JournalOutcome.KEPT to DraftState.KEPT, JournalOutcome.REFUSED to DraftState.REFUSED, JournalOutcome.HELD to DraftState.HELD)) {
            val deck = "deck-settled-" + UUID.randomUUID().toString().take(6)
            val c = campaign(h, deck)
            val d = principleDraft(c, deck)
            val applied = KeepApply.apply(Playbook(deck), d, 5L).getOrThrow()
            AiLearn(h = h, ai = h.ai).save(applied.book)
            val decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT, by = DecidedBy(keepers = listOf(Who("a", "openai", "g"))))
            h.swarm.saveDraft(d.copy(decided = decided))
            line(h, c, decided.copy(n = 1, outcome = outcome, undo = applied.undo, items = applied.items))
            h.swarm.judge(c.id, "d1")
            assertEquals(state, h.swarm.draft(c.id, "d1")!!.state)
            assertEquals(1, h.swarm.draft(c.id, "d1")!!.entry)
            assertEquals(1, h.ai.playbookStored(deck)!!.entries.size, "never applied twice")
            assertEquals(1, h.swarm.journal(c.id).size, "and said once")
        }
        // A journal that does not read decides nothing: the draft waits, and nothing is kept a second time.
        val deck = "deck-torn-" + UUID.randomUUID().toString().take(6)
        val c = campaign(h, deck)
        val d = principleDraft(c, deck)
        AiLearn(h = h, ai = h.ai).save(KeepApply.apply(Playbook(deck), d, 5L).getOrThrow().book)
        h.swarm.saveDraft(d.copy(decided = JournalEntry(0, 0, c.id, "d1", deck = deck, outcome = JournalOutcome.KEPT)))
        File(h.ai.files.root, SwarmPaths.journal(c.id)).writeText("{torn")
        assertTrue("could not be read" in h.swarm.judge(c.id, "d1"))
        assertEquals(DraftState.WAITING, h.swarm.draft(c.id, "d1")!!.state)
        assertEquals(1, h.ai.playbookStored(deck)!!.entries.size)
    }

    @Test
    fun thePersonWithdrawsTheirKeepOnlyBeforeItLands() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-wd-" + UUID.randomUUID().toString().take(6)
        val c = campaign(h, deck)
        val held = JournalEntry(1, 5, c.id, "d1", deck = deck, outcome = JournalOutcome.HELD, by = DecidedBy(keepers = listOf(Who("a", "openai", "g"))))
        line(h, c, held)
        val mine = KeepJournal.reversal(listOf(held), held, JournalOutcome.KEPT, DecidedBy.DESK, "keep it", 6L)
        h.swarm.saveDraft(principleDraft(c, deck).copy(decided = mine, waitFor = com.kaiharimoto.mastertool.core.ai.swarm.keep.WaitFor.SITTING))
        // 2b: while its Keep is landing, never.
        line(h, c, mine.copy(n = 2, outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING)))
        assertTrue("landing now" in h.swarm.reverse(c.id, 1, JournalOutcome.UNDONE, DecidedBy.DESK, "no"))
        assertEquals(DraftState.WAITING, h.swarm.draft(c.id, "d1")!!.state)
        // Before it lands: withdrawn, and the person's Undo goes through.
        File(h.ai.files.root, SwarmPaths.journal(c.id)).delete()
        line(h, c, held)
        assertEquals("Undone.", h.swarm.reverse(c.id, 1, JournalOutcome.UNDONE, DecidedBy.DESK, "no"))
        val after = h.swarm.draft(c.id, "d1")!!
        assertEquals(DraftState.UNDONE, after.state)
        assertNull(after.decided)
    }

    @Test
    fun aPhonesAgreementIsCheckedAgainstTheRowItShowed() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-agree")
        line(h, c, JournalEntry(1, 5, c.id, "d1", deck = "deck-agree", outcome = JournalOutcome.KEPT, by = DecidedBy(keepers = listOf(Who("a", "openai", "g")))))
        val print = h.swarm.rowOf(c.id, 1)!!.print
        assertTrue(h.swarm.agreeSigned(c.id, 1, "phone", false, "not-what-it-showed").isFailure)
        assertEquals("Agreed.", h.swarm.agreeSigned(c.id, 1, "phone", false, print).getOrThrow())
        assertTrue(h.swarm.journal(c.id).any { it.agrees == 1 })
    }

    @Test
    fun aUnitThatCouldNeverRunPausesItsCampaignAtTheDesk() {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-pause")
        assertFalse(h.swarm.campaigns.pauseFor(c.id, "u1", "u1", "c1", "HTTP 429: busy"))
        assertTrue(h.swarm.campaigns.pauseFor(c.id, "u1", "u1", "c1", "HTTP 404: model not found"))
        assertEquals(Campaign.PAUSED, h.swarm.campaigns.view(c.id).state)
        assertTrue(h.swarm.campaigns.log(c.id).any { it.kind == CampaignKinds.PAUSED && "404" in it.why })
    }

    @Test
    fun aDeclaredSeriesEndingAfterTheSwitchWritesNothing() {
        val h = TestHolders.make(scope)
        on(h)
        val c = campaign(h, "deck-series")
        val before = File(h.ai.files.root, SwarmPaths.ROOT).walkTopDown().filter { it.isFile }.associateWith { it.length() }
        h.neue.update { it.copy(ai = it.ai.copy(heavySwarm = false)) }
        h.playbookSeries.stopDeclared()
        val v = com.kaiharimoto.mastertool.core.duel.match.series.PlayerSeries.Verdict(10, 2, 0, 0.01, 0.05, true, "passed")
        h.swarm.campaigns.measures.verdictCame(c, com.kaiharimoto.mastertool.core.ai.swarm.measure.GateEntry(1, 1, "declared", "k"), v, "print")
        val after = File(h.ai.files.root, SwarmPaths.ROOT).walkTopDown().filter { it.isFile }.associateWith { it.length() }
        assertEquals(before, after, "nothing under ai/swarm/ is written once it is off")
    }

    /**
     * A seminar is read once all of it is written out (B445). Read while the person's words were still coming, its parts were
     * taken as they stood, most of them with no words in them, and never read again.
     */
    @Test
    fun aSeminarIsReadOnceItIsWrittenOutWhole() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "deck-sem-" + UUID.randomUUID().toString().take(8)
        val c = Campaign(id = "c-$deck", deck = deck, name = "Study")
        val scheduler = SwarmScheduler(h.swarm, h.ai)
        val words = (0 until 6).map { SpeechSegment(it * 60_000L, it * 60_000L + 50_000L, "Minute $it of what I do with this hand.") }
        val whole = Seminar(id = "s-$deck", deck = deck, deckName = "Study", startedAt = 1, durationMs = 360_000L, speech = words, transcription = Transcription(Transcription.DONE, 360_000L))
        fun keep(s: Seminar) = h.ai.files.write(SeminarPaths.path(deck, s.id), SeminarCodec.write(s))
        // The speech model has reached the second minute: what is kept so far is a part of it.
        keep(whole.copy(speech = words.take(2), transcription = Transcription(Transcription.PARTIAL, 120_000L)))
        assertEquals(null, scheduler.nextSeminarPart(c), "not while its words are still being written out")
        keep(whole)
        val next = scheduler.nextSeminarPart(c)
        assertEquals("${whole.id}#0", next?.first)
        assertTrue("Minute 5" in next!!.second, next.second)
    }

    /** A seminar's part whose unit broke off with nothing drafted was not read, and is given again, a few times (B446). */
    @Test
    fun aSeminarPartWhoseUnitBrokeOffIsGivenAgain() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "deck-again-" + UUID.randomUUID().toString().take(8)
        val c = campaign(h, deck)
        val scheduler = SwarmScheduler(h.swarm, h.ai)
        val s = Seminar(id = "s-$deck", deck = deck, startedAt = 1, durationMs = 60_000L, speech = listOf(SpeechSegment(0, 50_000L, "I lead with this hand.")), transcription = Transcription(Transcription.DONE, 60_000L))
        h.ai.files.write(SeminarPaths.path(deck, s.id), SeminarCodec.write(s))
        val part = "${s.id}#0"
        fun queued(unit: String) = h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 2, CampaignKinds.UNIT_QUEUED, unit = unit, unitKind = SwarmScheduler.SEMINAR_READ, target = part) }
        fun ended(unit: String, why: String) = h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 3, CampaignKinds.UNIT_ENDED, unit = unit, unitKind = SwarmScheduler.SEMINAR_READ, why = why) }
        assertEquals(part, scheduler.nextSeminarPart(c)?.first)
        queued("u1")
        assertNull(scheduler.nextSeminarPart(c), "being read")
        ended("u1", "failed: it broke off")
        assertEquals(part, scheduler.nextSeminarPart(c)?.first, "not read, so given again")
        queued("u2"); ended("u2", "done")
        assertNull(scheduler.nextSeminarPart(c), "read, though it drafted nothing")

        // One that breaks off every time is let go of, never paid for for ever.
        val other = campaign(h, deck)
        repeat(3) { i ->
            assertEquals(part, scheduler.nextSeminarPart(other)?.first, "try ${i + 1}")
            h.swarm.campaigns.append(other.id) { n -> CampaignEntry(n, 2, CampaignKinds.UNIT_QUEUED, unit = "o$i", unitKind = SwarmScheduler.SEMINAR_READ, target = part) }
            h.swarm.campaigns.append(other.id) { n -> CampaignEntry(n, 3, CampaignKinds.UNIT_ENDED, unit = "o$i", unitKind = SwarmScheduler.SEMINAR_READ, why = "failed: it broke off") }
        }
        assertNull(scheduler.nextSeminarPart(other))
    }

    /** A unit's write that names no deck is its campaign's, whatever deck is open in the builder: a unit drafts all night (B811). */
    @Test
    fun aUnitDraftsForItsCampaignsDeckWhateverDeckIsOpen() = runBlocking {
        val h = TestHolders.make(scope)
        on(h)
        val deck = "deck-away-" + UUID.randomUUID().toString().take(8)
        val c = campaign(h, deck)
        val crew = Swarms.PREFIX + deck
        val draft = Draft("u1", campaign = c.id, unit = "u1", resource = "playbook:$deck", deck = deck)
        h.swarm.saveDraft(draft)
        h.ai.crews.begin(crew, h.swarm.unitProfile(deck))
        h.swarm.units[crew] = SwarmUnit(c.id, "u1", deck, crew, "brief", draft, h.swarm::saveDraft) { x -> h.swarm.draft(x.campaign, x.id) }
        try {
            assertNotEquals(deck, h.builder.deckId, "its deck is not the one open")
            val entry = """{"kind":"principle","title":"Hold the lantern","body":"Keep it for their starter, and never for their second monster.","sources":["Ai's own study"]}"""
            for ((n, named) in listOf("", ""","deck_id":"open"""").withIndex()) {
                val input = Json.parseToJsonElement("""{"op":"add","entry":${entry.replace("lantern", "lantern $n")}$named}""").jsonObject
                val said = withContext(CrewRun(crew, "t1", Roles.WORKER, AiSession.MODE_CHAT)) { h.ai.host.run(Part.ToolUse("w$n", "playbook_write", input)) }
                assertFalse(said.isError, said.content)
            }
            assertEquals(2, h.swarm.draft(c.id, "u1")!!.ops.size)
            // What it reads is of its own deck too.
            h.deps.deckRepository.save(deck, "Its deck", Deck(emptyList(), emptyList(), emptyList()))
            val read = withContext(CrewRun(crew, "t1", Roles.WORKER, AiSession.MODE_CHAT)) { h.ai.host.run(Part.ToolUse("r", "get_deck", JsonObject(emptyMap()))) }
            assertTrue("Its deck" in read.content, read.content)
        } finally {
            h.swarm.units.remove(crew)
            h.ai.crews.stop(crew)
        }
    }
}
