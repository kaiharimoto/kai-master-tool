package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` G2 and A3: the decision log read off the stores that keep each decision, every row with its file
 * and id; and the 30-day law, which reads kai's decisions only from records with a person's provenance or none — never one
 * Claude or Ai wrote — and refuses the operator a reversal of one within 30 days.
 */
class DecisionLogTest {
    private val day = 24 * 3_600_000L
    private val now = 100 * day

    private fun entry(n: Int, draft: String, outcome: JournalOutcome, by: DecidedBy, at: Long = now - 3 * day) =
        JournalEntry(n, at, "camp1", draft, title = "Line: Arianna into Big Welcome", outcome = outcome, by = by, deck = "d1")

    private fun journal(vararg e: JournalEntry) = DecisionLog.swarm(e.toList(), "ai/swarm/camp1/journal.jsonl")

    @Test
    fun everyRowNamesWhoItsRecordSaysDecidedItsFileAndItsId() {
        val swarm = journal(
            entry(1, "a", JournalOutcome.HELD, DecidedBy(person = DecidedBy.DESK)),
            entry(2, "b", JournalOutcome.KEPT, DecidedBy(person = DecidedBy.OPERATOR)),
            entry(3, "c", JournalOutcome.KEPT, DecidedBy(keepers = listOf(Who("anthropic", "a-model")))),
            entry(4, "d", JournalOutcome.REFUSED, DecidedBy(gate = "G3")),
            entry(5, "e", JournalOutcome.UNDONE, DecidedBy()),
        )
        assertEquals(listOf(DecidedWho.PERSON, DecidedWho.CLAUDE, DecidedWho.CODE, DecidedWho.CODE, DecidedWho.UNKNOWN), swarm.map { it.who })
        assertEquals(listOf(true, false, false, false, true), swarm.map { it.who.kais }, "no provenance is read as kai's")
        assertEquals("#1", swarm.first().id)
        assertEquals("ai/swarm/camp1/journal.jsonl", swarm.first().source)
        // Agreements and waiting lines decide nothing.
        assertTrue(journal(entry(6, "f", JournalOutcome.WAITING, DecidedBy(person = DecidedBy.DESK))).isEmpty())

        val writes = listOf(
            CrewWrite(1, "t1", "worker", "memory", "guide:d1", "Added an entry", 10, "guides/d1.md", CrewWrite.MEMORY, state = CrewWrite.KEPT),
            CrewWrite(2, "t1", "worker", "memory", "guide:d1", "Added another", 20, "guides/d1.md", CrewWrite.MEMORY, state = CrewWrite.KEPT, why = "Claude, for you at the desk — proofs: hand_odds"),
            CrewWrite(3, "t1", "worker", "memory", "guide:d1", "Waiting", 30, "guides/d1.md", CrewWrite.MEMORY),
        )
        val crew = DecisionLog.crew("c1", writes, "ai/crews/c1/wrote.json")
        assertEquals(listOf(DecidedWho.UNKNOWN, DecidedWho.CLAUDE), crew.map { it.who }, "a pending write is no decision")
        assertEquals("d1", crew.first().deck)

        val proposals = DecisionLog.proposals(
            listOf(Proposal("p1", "d1", "Ash in", state = Proposal.DECLINED, decidedAt = 5), Proposal("p2", "d1", "open one")),
            "ai/proposals/d1.json",
        )
        assertEquals(listOf("p1"), proposals.map { it.id })
        assertEquals(DecidedWho.UNKNOWN, proposals.single().who, "the record says no one: read as kai's")

        val text = DecisionLog.lines(swarm + crew + proposals, now) { "day ${it / day}" }
        assertTrue("ai/swarm/camp1/journal.jsonl #1" in text && "ai/crews/c1/wrote.json #2" in text && "ai/proposals/d1.json p1" in text, text)
        assertTrue("kai's until day 127" in text, text)
    }

    @Test
    fun claudeNeverReversesASwarmDecisionOfKaisWithinThirtyDays() {
        val held = journal(entry(1, "a", JournalOutcome.HELD, DecidedBy(person = DecidedBy.DESK)))
        val refused = DecisionLaw.swarm("a", JournalOutcome.KEPT.word, held, now)
        assertNotNull(refused)
        assertEquals(OperatorCodes.LAW, refused.code)
        assertTrue("ai/swarm/camp1/journal.jsonl #1" in refused.words && "ask kai" in refused.words, refused.words)
        // The same decision again changes nothing; thirty days on, it is open.
        assertNull(DecisionLaw.swarm("a", JournalOutcome.HELD.word, held, now))
        assertNull(DecisionLaw.swarm("a", JournalOutcome.KEPT.word, journal(entry(1, "a", JournalOutcome.HELD, DecidedBy(person = DecidedBy.DESK), at = now - 31 * day)), now))
        // Kai's phone counts as kai; a record naming no one is read as kai's.
        assertNotNull(DecisionLaw.swarm("a", JournalOutcome.KEPT.word, journal(entry(1, "a", JournalOutcome.HELD, DecidedBy(person = "phone-1"))), now))
        assertNotNull(DecisionLaw.swarm("a", JournalOutcome.KEPT.word, journal(entry(1, "a", JournalOutcome.UNDONE, DecidedBy())), now))
        // Claude's own decision, the advisor's or a gate's are not kai's: the operator may reverse them, as kai could.
        assertNull(DecisionLaw.swarm("a", JournalOutcome.UNDONE.word, journal(entry(1, "a", JournalOutcome.KEPT, DecidedBy(person = DecidedBy.OPERATOR))), now))
        assertNull(DecisionLaw.swarm("a", JournalOutcome.KEPT.word, journal(entry(1, "a", JournalOutcome.HELD, DecidedBy(keepers = listOf(Who("openai", "m"))))), now))
        // What stands is the draft's latest decision: kai's reversal of the advisor's Keep holds.
        val reversed = journal(
            entry(1, "a", JournalOutcome.KEPT, DecidedBy(keepers = listOf(Who("anthropic", "m")))),
            entry(2, "a", JournalOutcome.UNDONE, DecidedBy(person = DecidedBy.DESK)),
        )
        assertNotNull(DecisionLaw.swarm("a", JournalOutcome.KEPT.word, reversed, now))
        assertNull(DecisionLaw.swarm("b", JournalOutcome.KEPT.word, reversed, now), "another draft")
    }

    private fun proposal(state: String, vararg ops: ProposalOp, at: Long = now - 2 * day, deck: String = "d1", print: String? = null) =
        DecisionLog.proposals(listOf(Proposal("p-$state", deck, "a change", ops.toList(), state = state, decidedAt = at, toPrint = print)), "ai/proposals/$deck.json")

    @Test
    fun anEditThatRedoesWhatKaiDeclinedOrTakesBackWhatKaiAppliedIsKais() {
        val declined = proposal(Proposal.DECLINED, ProposalOp("add", "Ash Blossom & Joyous Spring", 1))
        assertNotNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("add", "ash blossom & joyous spring", 3)), declined, now))
        assertNotNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("set", "Ash Blossom & Joyous Spring", 2)), declined, now))
        assertNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("remove", "Ash Blossom & Joyous Spring")), declined, now))
        assertNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("add", "Droll & Lock Bird")), declined, now))
        assertNull(DecisionLaw.deckEdit("d2", listOf(ProposalOp("add", "Ash Blossom & Joyous Spring")), declined, now), "another deck")
        assertNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("add", "Ash Blossom & Joyous Spring")), proposal(Proposal.DECLINED, ProposalOp("add", "Ash Blossom & Joyous Spring"), at = now - 31 * day), now))

        val applied = proposal(Proposal.APPLIED, ProposalOp("add", "Ash Blossom & Joyous Spring", 1), ProposalOp("remove", "Droll & Lock Bird", 1))
        val back = DecisionLaw.deckEdit("d1", listOf(ProposalOp("remove", "Ash Blossom & Joyous Spring")), applied, now)
        assertNotNull(back)
        assertTrue("ai/proposals/d1.json p-applied" in back.words, back.words)
        assertNotNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("set", "Ash Blossom & Joyous Spring", 0)), applied, now))
        assertNotNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("add", "Droll & Lock Bird")), applied, now))
        assertNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("add", "Ash Blossom & Joyous Spring")), applied, now), "more of what kai added")
        // A move kai applied is taken back by moving it back.
        val moved = proposal(Proposal.APPLIED, ProposalOp("move", "Nibiru, the Primal Being", 1, "main", "side"))
        assertNotNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("move", "Nibiru, the Primal Being", 1, "side", "main")), moved, now))
        assertNull(DecisionLaw.deckEdit("d1", listOf(ProposalOp("move", "Nibiru, the Primal Being", 1, "side", "extra")), moved, now))
    }

    @Test
    fun anUndoWhileTheDeckIsAsKaisApplyLeftItIsKais() {
        val applied = proposal(Proposal.APPLIED, ProposalOp("add", "Ash Blossom & Joyous Spring"), print = "P2")
        assertNotNull(DecisionLaw.undo("d1", "P2", applied, now))
        assertNull(DecisionLaw.undo("d1", "P3", applied, now), "the deck moved on since: the undo takes back something else")
        assertNull(DecisionLaw.undo("d1", null, applied, now))
        assertNull(DecisionLaw.undo("d1", "P2", proposal(Proposal.APPLIED, ProposalOp("add", "Ash"), print = "P2", at = now - 40 * day), now))
    }

    @Test
    fun aSettingClaudeSetThatSomeoneChangedSinceIsKaisToSetAgain() {
        fun o(t: String) = Json.parseToJsonElement(t).jsonObject
        val calls = listOf(
            OperatorCall(now - 2 * day, "here", "127.0.0.1", OperatorTools.SET_PREFS, "patch: " + """{"duel":{"aiStrength":"max"},"zoom":1}"""),
            OperatorCall(now - day, "here", "127.0.0.1", OperatorTools.SET_PREFS, "patch: " + """{"duel":{"facing":true}}""", ok = false),
            OperatorCall(now - day, "here", "127.0.0.1", OperatorTools.SET_PREFS, "patch: {\"cut short"),
        )
        val mine = DecisionLog.settings(calls, "operator/log.jsonl")
        assertEquals(setOf("pref:duel.aiStrength", "pref:zoom"), mine.map { it.subject }.toSet(), "only what went through, and only what reads")
        assertTrue(mine.all { it.who == DecidedWho.CLAUDE && it.id.startsWith("@") })
        val patch = o("""{"duel":{"aiStrength":"max"}}""")
        // Moved since by a hand no record names: kai's.
        val moved = DecisionLaw.settings(patch, o("""{"duel":{"aiStrength":"strong"},"zoom":1.0}"""), mine, now)
        assertNotNull(moved)
        assertTrue("duel.aiStrength" in moved.words && "operator/log.jsonl" in moved.words && "ask kai" in moved.words, moved.words)
        // As Claude left it: Claude refining its own change; a number read as a number.
        assertNull(DecisionLaw.settings(o("""{"duel":{"aiStrength":"strong"},"zoom":2}"""), o("""{"duel":{"aiStrength":"max"},"zoom":1.0}"""), mine, now))
        // Turning the operator off is never held; thirty days on, it is open.
        assertNull(DecisionLaw.settings(o("""{"operator":{"on":false}}"""), o("""{"operator":{"on":true}}"""), mine, now))
        assertNull(DecisionLaw.settings(patch, o("""{"duel":{"aiStrength":"strong"}}"""), mine, now + 31 * day))
        assertEquals(mapOf("a.b" to "1", "a.c" to "[1,2]", "d" to "\"x\""), DecisionLog.leaves(o("""{"a":{"b":1,"c":[1,2]},"d":"x"}""")))
    }
}
