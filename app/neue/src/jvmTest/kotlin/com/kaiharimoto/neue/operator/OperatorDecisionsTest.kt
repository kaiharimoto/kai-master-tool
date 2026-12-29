package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.opened
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalBook
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.WaitFor
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.SettingChange
import com.kaiharimoto.mastertool.core.operator.ClaudeSettings
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` G2 on the app's real holders: desk_decisions reads every decision off the store that keeps it,
 * each row with its file and id; and the operator is refused, with the record named, what would reverse a decision of kai's
 * within 30 days — a Heavy Swarm draft kai held, an edit kai declined, a setting changed since Claude set it.
 */
class OperatorDecisionsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject
    private val now = System.currentTimeMillis()
    private val tag = System.nanoTime().toString()

    private fun write(path: String, text: String) = File(Platform.dataDir, path).also { it.parentFile.mkdirs() }.writeText(text)

    private fun fresh(): NeueHolders {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
        return TestHolders.make(scope)
    }

    /**
     * kai's word on a draft that no journal line says yet, or that is said while Claude's call waits behind another decision,
     * is kai's all the same (B1368): Claude's undo is refused, and never takes kai's Keep away.
     */
    @Test
    fun aDecisionOfKaisThatWaitsOrComesMeanwhileIsNotReversed() = runBlocking {
        val h = fresh()
        val campaign = "camp-waits-$tag"
        val path = "ai/swarm/$campaign/journal.jsonl"
        val undone = JournalEntry(1, now - 40 * DAY, campaign, "draft-a", title = "Line: made up", outcome = JournalOutcome.UNDONE, by = DecidedBy(person = DecidedBy.DESK), deck = "d-$tag")
        write(path, KeepJournal.line(undone) + "\n")
        val keeps = KeepJournal.reversal(listOf(undone), undone, JournalOutcome.KEPT, DecidedBy.DESK, "", now)
        val draft = Draft("draft-a", campaign = campaign, unit = "u1", resource = "playbook:d-$tag", deck = "d-$tag", state = DraftState.WAITING, waitFor = WaitFor.SITTING, decided = keeps)
        h.swarm.saveDraft(draft)
        val op = OperatorOperate(h)
        suspend fun crew(does: String) = op.run(OperatorTools.CREW, obj("""{"op":"$does","campaign":"$campaign","n":1}"""), "here 127.0.0.1")
        fun law(r: Operated) = assertTrue(r.error && r.text.startsWith("[${OperatorCodes.LAW}]") && "$path #" in r.text, r.text)
        law(crew("undo"))
        assertEquals(keeps, h.swarm.draft(campaign, "draft-a")!!.decided, "kai's Keep still waits")

        // Another decision has its turn; Claude's undo waits for it, and kai's Keep lands before it.
        h.swarm.saveDraft(draft.copy(state = DraftState.UNDONE, waitFor = "", decided = null))
        val (began, ends) = CompletableDeferred<Unit>() to CompletableDeferred<Unit>()
        val other = launch(Dispatchers.Default) { h.swarm.reverse(campaign, 9, JournalOutcome.UNDONE, DecidedBy.DESK, "", law = { began.complete(Unit); ends.await(); "Not now." }) }
        withTimeout(20_000) { began.await() }
        val claude = async(Dispatchers.Default) { crew("hold") }
        delay(500)
        assertFalse(claude.isCompleted, "it waits its turn")
        File(Platform.dataDir, path).appendText(KeepJournal.line(keeps) + "\n")
        h.swarm.saveDraft(draft.copy(state = DraftState.KEPT, waitFor = "", decided = null))
        ends.complete(Unit)
        other.join()
        law(withTimeout(20_000) { claude.await() })
        assertEquals(2, h.swarm.journal(campaign).size)
    }

    @Test
    fun theLogReadsEveryStoreAndTheLawRefusesAReversalOfKais() = runBlocking {
        val h = fresh()
        val deck = "d-law-$tag"
        val campaign = "camp-law-$tag"
        val crew = "c-law-$tag"
        // kai held a draft three days ago, declined a proposal yesterday; a crew's write was kept by kai's hand.
        write(
            "ai/swarm/$campaign/journal.jsonl",
            KeepJournal.line(JournalEntry(1, now - 3 * DAY, campaign, "draft-a", title = "Line: Arianna", outcome = JournalOutcome.HELD, by = DecidedBy(person = DecidedBy.DESK), deck = deck)),
        )
        write(
            "ai/proposals/$deck.json",
            ProposalCodec.encode(ProposalBook(deck, listOf(Proposal("p1", deck, "Ash in", listOf(ProposalOp("add", "Ash Blossom & Joyous Spring", 1)), state = Proposal.DECLINED, decidedAt = now - DAY)))),
        )
        write(
            "ai/crews/$crew/wrote.json",
            CrewReview.write(listOf(CrewWrite(1, "t1", "worker", "memory", "guide:$deck", "Added an entry", now - DAY, "guides/$deck.md", CrewWrite.MEMORY, state = CrewWrite.KEPT))),
        )
        // Claude set the duel's strength two days ago; it has been changed since (it is the default again).
        File(Platform.dataDir, "${OperatorLog.FOLDER}/${OperatorLog.FILE}").also { it.parentFile.mkdirs() }.appendText(
            OperatorLog.line(OperatorCall(now - 2 * DAY, "here", "127.0.0.1", OperatorTools.SET_PREFS, "patch: " + """{"duel":{"aiStrength":"max-of-$tag"}}""")) + "\n",
        )

        val view = OperatorHost(h.operator).call(Part.ToolUse("v1", OperatorTools.DECISIONS, obj("""{"deck":"$deck"}""")))
        assertFalse(view.isError, view.content)
        listOf("ai/swarm/$campaign/journal.jsonl #1", "ai/proposals/$deck.json p1", "ai/crews/$crew/wrote.json #1").forEach {
            assertTrue(it in view.content, "$it in:\n${view.content}")
        }
        assertTrue("kai's until" in view.content)
        val settings = OperatorHost(h.operator).call(Part.ToolUse("v2", OperatorTools.DECISIONS, obj("""{"kind":"setting"}""")))
        assertTrue("duel.aiStrength" in settings.content && "by Claude, for kai" in settings.content, settings.content)

        val op = OperatorOperate(h)
        suspend fun call(name: String, input: String) = op.run(name, obj(input), "here 127.0.0.1")
        fun law(r: Operated, names: String) = assertTrue(r.error && r.text.startsWith("[${OperatorCodes.LAW}]") && names in r.text, r.text)

        // Keeping the draft kai held.
        law(call(OperatorTools.CREW, """{"op":"keep","campaign":"$campaign","n":1}"""), "ai/swarm/$campaign/journal.jsonl #1")
        // Setting again what someone changed since Claude set it.
        law(call(OperatorTools.SET_PREFS, """{"patch":{"duel":{"aiStrength":"max"}}}"""), "duel.aiStrength")
        // Adding the card kai declined, on the deck open in the builder.
        h.deps.deckRepository.save(deck, "Deck L", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.opened(deck)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) } }
        withTimeout(10_000) { while (withContext(Dispatchers.Main) { h.builder.index.size } == 0) delay(20) }
        law(call(OperatorTools.AI_TOOL, """{"tool":"edit_deck","input":{"ops":[{"op":"add","card":"Ash Blossom & Joyous Spring"}]}}"""), "ai/proposals/$deck.json p1")
        // The review of G2, A2: by the other artwork's passcode it is the same card.
        law(call(OperatorTools.AI_TOOL, """{"tool":"edit_deck","input":{"ops":[{"op":"add","card":"14558128"}]}}"""), "ai/proposals/$deck.json p1")

        // The review of G2, A1: kai applied Nibiru in; every way back is kai's — Ai's undo, run_action, desk_action, a delete.
        write(
            "ai/proposals/$deck.json",
            ProposalCodec.encode(
                ProposalBook(
                    deck,
                    listOf(
                        Proposal("p1", deck, "Ash in", listOf(ProposalOp("add", "Ash Blossom & Joyous Spring", 1)), state = Proposal.DECLINED, decidedAt = now - DAY),
                        Proposal("p2", deck, "Nibiru in", listOf(ProposalOp("add", "Nibiru, the Primal Being", 1)), state = Proposal.APPLIED, decidedAt = now - DAY / 2),
                    ),
                ),
            ),
        )
        withContext(Dispatchers.Main) { h.builder.setCards(Deck(listOf(CardId(27204311)), emptyList(), emptyList()), "kai's Apply") }
        law(call(OperatorTools.AI_TOOL, """{"tool":"undo","input":{}}"""), "ai/proposals/$deck.json p2")
        law(call(OperatorTools.AI_TOOL, """{"tool":"run_action","input":{"action":"UNDO"}}"""), "ai/proposals/$deck.json p2")
        law(call(OperatorTools.ACTION, """{"action":"UNDO"}"""), "ai/proposals/$deck.json p2")
        law(call(OperatorTools.AI_TOOL, """{"tool":"delete_deck","input":{"deck_id":"$deck"}}"""), "ai/proposals/$deck.json p2")
        assertEquals(listOf(CardId(27204311)), withContext(Dispatchers.Main) { h.builder.deck.main }, "nothing was undone")
        assertTrue(h.deps.deckRepository.byId(deck) != null, "nothing was deleted")
        // More of what kai added is no reversal.
        val more = call(OperatorTools.AI_TOOL, """{"tool":"edit_deck","input":{"ops":[{"op":"add","card":"Nibiru, the Primal Being"}]}}""")
        assertFalse(more.error, more.text)

        // The review of G2, A3: set_setting under the operator is held as desk_set_prefs is, from the store kept at apply time.
        write(
            "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}",
            ClaudeSettings.write(emptyList(), listOf(SettingChange(now - 2 * DAY, "format", "\"TCG\"", "\"OCG\"")), now),
        )
        law(call(OperatorTools.AI_TOOL, """{"tool":"set_setting","input":{"key":"format","value":"OCG"}}"""), "format")
        // A change desk_set_prefs applies is kept there, whatever the log keeps.
        val applied = call(OperatorTools.SET_PREFS, """{"patch":{"duel":{"facing":true}}}""")
        assertFalse(applied.error, applied.text)
        val kept = ClaudeSettings.read(File(Platform.dataDir, "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}").readText())
        assertTrue(kept.any { it.path == "duel.facing" && it.after == "true" }, kept.toString())
    }

    /** Every read of [path] under `ai/` fails while [does] runs, as one does while another program holds the file. */
    private suspend fun <T> NeueHolders.holding(path: String, does: suspend () -> T): T {
        val held = ai.files.file(path)
        ai.files.words = { f -> if (f == held) throw IOException("held") else f.readText() }
        try {
            return does()
        } finally {
            ai.files.words = { it.readText() }
        }
    }

    @Test
    fun aRecordThatIsThereAndDoesNotReadHoldsWhatItWouldJudge() = runBlocking {
        val h = fresh()
        val op = OperatorOperate(h)
        suspend fun call(name: String, input: String) = op.run(name, obj(input), "here 127.0.0.1")
        fun held(r: Operated, file: String) =
            assertTrue(r.error && r.text.startsWith("[${OperatorCodes.LAW}]") && file in r.text && "is not known" in r.text, r.text)
        val deck = "d-unread-$tag"
        val book = "proposals/$deck.json"
        write("ai/$book", ProposalCodec.encode(ProposalBook(deck)))
        h.deps.deckRepository.save(deck, "Deck U", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.opened(deck)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) } }
        withContext(Dispatchers.Main) { h.builder.setCards(Deck(listOf(CardId(27204311)), emptyList(), emptyList()), "kai's own") }

        // A deck's proposals: held by a read that fails, and by words that say nothing.
        val ways = listOf(
            OperatorTools.AI_TOOL to """{"tool":"undo","input":{}}""",
            OperatorTools.ACTION to """{"action":"UNDO"}""",
            OperatorTools.AI_TOOL to """{"tool":"delete_deck","input":{"deck_id":"$deck"}}""",
        )
        for ((name, input) in ways) h.holding(book) { held(call(name, input), "ai/$book") }
        write("ai/$book", "{\"deckId\": cut short")
        for ((name, input) in ways) held(call(name, input), "ai/$book")
        assertEquals(listOf(CardId(27204311)), withContext(Dispatchers.Main) { h.builder.deck.main }, "nothing was undone")
        assertTrue(h.deps.deckRepository.byId(deck) != null, "nothing was deleted")
        // One that reads, and one that is not there, hold nothing.
        write("ai/$book", ProposalCodec.encode(ProposalBook(deck)))
        assertFalse(call(OperatorTools.ACTION, """{"action":"UNDO"}""").error)
        assertTrue(File(Platform.dataDir, "ai/$book").delete())
        assertFalse(call(OperatorTools.ACTION, """{"action":"REDO"}""").error)

        // Heavy Swarm's journal.
        val campaign = "camp-unread-$tag"
        val journal = "swarm/$campaign/journal.jsonl"
        val row = JournalEntry(1, now - 3 * DAY, campaign, "draft-a", title = "Line: made up", outcome = JournalOutcome.HELD, by = DecidedBy(person = DecidedBy.DESK), deck = deck)
        write("ai/$journal", KeepJournal.line(row))
        for (way in listOf("keep", "undo", "hold")) {
            h.holding(journal) { held(call(OperatorTools.CREW, """{"op":"$way","campaign":"$campaign","n":1}"""), "ai/$journal") }
        }
        write("ai/$journal", KeepJournal.line(row.copy(by = DecidedBy(gate = "G1"))))
        // Its draft is not there: where it read from is not known, so it is not kept.
        val gone = call(OperatorTools.CREW, """{"op":"keep","campaign":"$campaign","n":1}""")
        assertTrue(gone.error && gone.text.startsWith("Not kept: the draft of entry 1"), gone.text)

        // Claude's settings changes, by both ways to a setting; turning the server off is never held.
        val store = File(Platform.dataDir, "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}")
        write("${OperatorLog.FOLDER}/${ClaudeSettings.FILE}", "{\"changes\":[{")
        held(call(OperatorTools.SET_PREFS, """{"patch":{"duel":{"facing":true}}}"""), ClaudeSettings.FILE)
        held(call(OperatorTools.AI_TOOL, """{"tool":"set_setting","input":{"key":"searchEffects","value":false}}"""), ClaudeSettings.FILE)
        assertEquals("{\"changes\":[{", store.readText(), "left as it is")
        val off = call(OperatorTools.SET_PREFS, """{"patch":{"operator":{"on":false}}}""")
        assertFalse(off.error, off.text)
        assertEquals("{\"changes\":[{", store.readText(), "and not written over with that change alone (B1102)")
        assertTrue(store.delete())
        val applied = call(OperatorTools.SET_PREFS, """{"patch":{"duel":{"facing":true}}}""")
        assertFalse(applied.error, applied.text)
    }

    @Test
    fun aCrewsWriteWhoseRecordDidNotReadIsNeverKeptUnjudged() = runBlocking {
        val h = fresh()
        val crew = "c-unread-$tag"
        val record = CrewReview.path(crew)
        write(
            "ai/$record",
            CrewReview.write(listOf(CrewWrite(1, "t1", "worker", "memory", "guide:made-up", "Added", now, "guides/made-up.md", CrewWrite.MEMORY, outside = listOf("web: made up")))),
        )
        h.ai.crews.reviews.begunHere(crew)
        // The record fails to read as it is judged, and reads again as it would be kept.
        val asked = h.ai.files.file(record)
        var fails = FAILS
        h.ai.files.words = { f -> if (f == asked && fails-- > 0) throw IOException("held") else f.readText() }
        val keep = """{"op":"keep","conversation":"$crew","n":1}"""
        val r = OperatorOperate(h).run(OperatorTools.CREW, obj(keep), "here 127.0.0.1")
        h.ai.files.words = { it.readText() }
        assertTrue(r.error, r.text)
        assertTrue(CrewReview.read(asked.readText()).single().pending, "it waits still")
    }

    /** B1102: held at the moment it is written down, a change is known to the law all the same, and goes with the next. */
    @Test
    fun aChangeThatCouldNotBeWrittenDownIsKnownAndGoesWithTheNext() = runBlocking {
        val h = fresh()
        val at = "${OperatorLog.FOLDER}/${ClaudeSettings.FILE}"
        val store = File(Platform.dataDir, at).also { it.deleteRecursively(); assertTrue(it.mkdirs()) }
        h.operator.keepSettings(listOf(SettingChange(now, "made.first", "1", "2")))
        assertTrue(store.isDirectory && store.delete())
        assertEquals(listOf("made.first"), h.operator.settingDecisions().all.map { it.what }.filter { it.startsWith("made.") })
        h.operator.keepSettings(listOf(SettingChange(now, "made.second", "1", "2")))
        assertEquals(listOf("made.first", "made.second"), ClaudeSettings.known(store.readText())!!.map { it.path })
        assertEquals(2, h.operator.settingDecisions().all.count { it.what.startsWith("made.") }, "each once")
    }

    private companion object {
        /** One read, asked again as often as a file to be changed is. */
        const val FAILS = 3
        const val DAY = 24 * 3_600_000L
    }
}
