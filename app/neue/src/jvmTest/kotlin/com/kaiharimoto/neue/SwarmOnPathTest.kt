package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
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
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.playbookStored
import com.kaiharimoto.neue.ai.swarm.SwarmFiles
import com.kaiharimoto.neue.ai.swarm.Swarms
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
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
}
