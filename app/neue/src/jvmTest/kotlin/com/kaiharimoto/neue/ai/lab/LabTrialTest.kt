package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.lab.LabBudget
import com.kaiharimoto.mastertool.core.ai.lab.LabJudge
import com.kaiharimoto.mastertool.core.ai.lab.LabKept
import com.kaiharimoto.mastertool.core.ai.lab.LabPaths
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import com.kaiharimoto.mastertool.core.ai.lab.LabPrompt
import com.kaiharimoto.mastertool.core.ai.lab.LabTools
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.ai.lab.VariantDecision
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.nothingLeftIn
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.operator.Operated
import com.kaiharimoto.neue.operator.OperatorLab
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.nio.file.Files
import java.security.MessageDigest
import java.util.Collections
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The lab end to end on a scripted model (`docs/harness/LAB.md`): a trial of two arms made, run and read, and **every real
 * store of the deck byte for byte as it was** — its guide notes, its book (kai's real book is live on his site), the reader's
 * marks, its playbook, its evidence ledger, the site's folder — while the runs wrote only under the lab's own folder.
 */
class LabTrialTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val ash = CardId(14558127)
    private val pot = CardId(55144522)
    private val raigeki = CardId(12580477)
    private val conn = AiConnection("c-lab-" + UUID.randomUUID().toString().take(6), "anthropic", model = "scripted")

    private fun obj(s: String): JsonObject = Json.parseToJsonElement(s).jsonObject

    /**
     * A writer by script: reads the skill, sets the front and the outline, writes a chapter (its number from the facts the app
     * worked out), keeps a note, calls a tool a lab run does not answer, reads the odds, and ends. Every request it is sent is kept.
     */
    private class Writer : ModelBackend {
        override val runsOwnLoop = false
        val sent: MutableList<TurnRequest> = Collections.synchronizedList(mutableListOf())
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            sent += request
            val step = request.history.count { it.role == Role.ASSISTANT }
            val usage = Usage(input = 1_000, output = 200, cacheRead = 3_000)
            fun call(name: String, input: String) = ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c$step", name, Json.parseToJsonElement(input).jsonObject)))
            val turn = when (step) {
                0 -> call("skill_view", """{"name":"write-guide"}""")
                1 -> call("reader_guide", """{"action":"set_front","title":"Test deck","big_idea":"Draw and clear.","roles":[{"name":"Starters","cards":[{"card":"Pot of Greed","copies":3}]},{"name":"Payoffs","cards":[{"card":"Raigeki","copies":3},{"card":"Ash Blossom & Joyous Spring","copies":34}]}]}""")
                2 -> call("reader_guide", """{"action":"set_outline","chapters":[{"title":"The deck on one page"},{"title":"Lines"}]}""")
                3 -> call("reader_guide", """{"action":"write_chapter","chapter":{"title":"Lines","sections":[{"title":"Pot first","blocks":[{"type":"text","text":"Open [[Pot of Greed]]."},{"type":"line","line":{"name":"Pot","steps":[{"card":"Pot of Greed","action":"Activate: draw 2.","stoppedBy":["Ash Blossom & Joyous Spring"]}]}}]}]}}""")
                4 -> call("memory", """{"action":"add","scope":"guide","text":"Pot opens the deck."}""")
                5 -> call("web_search", """{"query":"pot of greed"}""")
                6 -> call("card_info", """{"cards":["Pot of Greed"]}""")
                else -> ChatTurn.assistant("Written: Lines. Left: the deck on one page.")
            }
            emit(BackendEvent.Finished(if (turn.toolUses.isEmpty()) StopReason.END else StopReason.TOOL_USE, turn, usage, served = "scripted-1"))
        }
    }

    private suspend fun seeded(h: NeueHolders, deckId: String): Map<String, String?> {
        val deck = Deck(List(3) { pot } + List(3) { raigeki } + List(34) { ash }, emptyList(), List(3) { ash })
        h.deps.deckRepository.save(deckId, "Lab deck", deck)
        val ai = h.ai.files
        // The deck's real stores, as a person's would be: notes, a book, the reader's marks, a playbook, a ledger, the site.
        ai.write(AiMemory.path(MemoryKind.GUIDE, deckId), "# Guide\n\n- Real note: Pot first.\n")
        ai.write(GuideBook.path(deckId), GuideBook.write(GuideBook("The real book", bigIdea = "kai's own, live on the site")))
        ai.write(BookNotes.path(deckId), """{"marks":[]}""")
        ai.write(PlaybookPaths.of(deckId), """{"entries":[]}""")
        ai.write(Ledger.path(deckId), "[]")
        val site = File(Platform.dataDir, "site").apply { mkdirs() }
        File(site, "lab-test-$deckId.html").writeText("<html>kai's site</html>")
        return stores(h, deckId)
    }

    /** Each real store of [deckId], as its bytes' hash (null when absent), and the site's folder. */
    private fun stores(h: NeueHolders, deckId: String): Map<String, String?> {
        val root = h.ai.files.root
        fun hash(f: File) = if (f.isFile) MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) } else null
        val paths = listOf(AiMemory.path(MemoryKind.GUIDE, deckId), GuideBook.path(deckId), BookNotes.path(deckId), PlaybookPaths.of(deckId), Ledger.path(deckId))
        return paths.associateWith { hash(File(root, it)) } +
            (File(Platform.dataDir, "site").listFiles()?.filter { it.isFile }?.associate { "site/${it.name}" to hash(it) }.orEmpty())
    }

    private fun labs(h: NeueHolders, writer: Writer): Labs =
        Labs(h, Files.createTempDirectory("lab").toFile(), make = { _, _ -> writer }, close = {})

    @Test
    fun aTrialRunsOnCopiesAndLeavesEveryRealStoreAsItWas() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
        val before = seeded(h, deckId)
        assertTrue(before.values.all { it != null }, before.toString())
        val writer = Writer()
        val labs = labs(h, writer)
        val same = labs.saveVariant("""{"id":"same","note":"The baseline again under another name: the noise every reading is read against."}""")
        assertTrue(same.isSuccess, same.exceptionOrNull()?.message)
        val plan = withContext(Dispatchers.Main) {
            labs.make(TrialPlan("aa-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A"))
        }.getOrThrow()
        assertEquals(Ledger.fingerprint(Deck(List(3) { pot } + List(3) { raigeki } + List(34) { ash }, emptyList(), List(3) { ash }), h.builder.index::byId), plan.deckPrint)
        assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
        withTimeout(60_000) { while (labs.busyRunning) delay(50) }

        // Every real store byte for byte, kai's book on the site among them; a store that moved is named.
        val after = stores(h, deckId)
        assertEquals(before, after, "moved: " + (before.keys + after.keys).filter { before[it] != after[it] })
        // The panel's plan is the panel's: the run's todo_write never touched it (and it never called it here).
        assertTrue(h.ai.todos.isEmpty())

        val runs = labs.runs(plan.id)
        assertEquals(2, runs.size, runs.toString())
        runs.forEach { (r, m) ->
            assertEquals(RunRecord.DONE, r.end, r.why)
            assertEquals("scripted-1", r.served)
            assertEquals(8, r.rounds)
            assertEquals(1, r.calls.count { it.notHere }, "web_search is not answered in a lab run")
            assertTrue(r.calls.first { it.name == "card_info" }.let { !it.error }, "a read passes through to the app's own handler")
            assertNotNull(m)
            assertEquals(1, m.chaptersWritten)
            assertEquals(2, m.chaptersPlanned)
            assertEquals(1, m.lines)
            // Its book and notes are its own, under the lab's folder.
            val book = labs.book(plan.id, r.seq, r.arm)
            assertEquals("Test deck", book?.title)
            assertTrue("Pot opens the deck." in File(labs.root, "${LabPaths.run(plan.id, r.seq, r.arm)}/notes.md").readText())
            assertTrue(File(labs.root, "${LabPaths.run(plan.id, r.seq, r.arm)}/transcript.json").isFile)
        }
        // The day's spend counted: two runs of eight rounds.
        assertEquals(2 * 8 * 4_200L, labs.day().tokens)
        // A reading with both arms.
        val reading = labs.reading(plan.id)
        assertNotNull(reading)
        assertEquals(1, reading.pairs)
        assertTrue(File(labs.root, LabPaths.reading(plan.id)).isFile)
        assertTrue(labs.events().any { it.kind == "finished" && it.trial == plan.id })
        // Nothing of the lab under Ai's folder.
        assertFalse(File(h.ai.files.root, "lab").exists())
        // No variant is adopted without kai's own pick (A3): none is given yet, so the decision is refused and not written.
        val refused = labs.decide(VariantDecision(0, "same", VariantDecision.ADOPT, plan.id, "the numbers alone", "claude for kai"))
        assertNotNull(refused)
        assertTrue("kai's own pick" in refused, refused)
        assertTrue(labs.decisions().isEmpty())
        // kai picks the "same" arm's book: now it may be written down, with kai's pick counted, never typed.
        val pick = labs.toPick(plan.id).single()
        labs.pick(plan.id, pick.copy(chosen = if (pick.left.endsWith("-same")) pick.left else pick.right))
        assertNull(labs.decide(VariantDecision(0, "same", VariantDecision.ADOPT, plan.id, "kai chose it, 1 of 1", "claude for kai")))
        assertTrue(labs.decisions().single().kaiPicked)

        // The first chapter was kept in round 4 (the script writes it in its fourth turn).
        runs.forEach { (r, m) -> assertEquals(4, r.firstChapterRound); assertEquals(4, m!!.firstChapterRound) }

        // Claude at the desk as a judge: a pair handed over as Left and Right, no arm named, then the sides swapped.
        val first = labs.operatorNext(plan.id)!!
        assertEquals(1, first.ask)
        assertFalse("baseline" in first.left + first.right)
        assertNull(labs.operatorVerdict(plan.id, first.pair, 1, "left", "tie", "clearer"))
        assertNotNull(labs.operatorVerdict(plan.id, first.pair, 1, "right", "tie", "changed my mind"), "a kept verdict never changes")
        val second = labs.operatorNext(plan.id)!!
        assertEquals(2, second.ask)
        assertNull(labs.operatorVerdict(plan.id, second.pair, 2, "right", "tie", ""))
        assertNull(labs.operatorNext(plan.id))
        assertTrue(labs.reading(plan.id)!!.judges.any { it.judge == LabJudge.OPERATOR })
    }

    /** A model asked, which lets go of a stopped run only when it is told to. */
    private class Holding : ModelBackend {
        override val runsOwnLoop = false
        val asked = AtomicInteger()
        val letGo = CompletableDeferred<Unit>()
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            asked.incrementAndGet()
            withContext(NonCancellable) { letGo.await() }
        }
    }

    /** B1142: a trial started again right after Stop began a second run in the folder the stopped one was still writing. */
    @Test
    fun aStoppedTrialIsNotStartedAgainBeforeItsRunIsWritten() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
        seeded(h, deckId)
        val model = Holding()
        val labs = Labs(h, Files.createTempDirectory("lab").toFile(), make = { _, _ -> model }, close = {})
        labs.saveVariant("""{"id":"same","note":"The baseline again."}""").getOrThrow()
        withContext(Dispatchers.Main) { labs.make(TrialPlan("st-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A")) }.getOrThrow()
        assertNull(withContext(Dispatchers.Main) { labs.start("st-1") })
        withTimeout(60_000) { while (model.asked.get() == 0) delay(10) }
        val again = withContext(Dispatchers.Main) {
            labs.stop()
            labs.start("st-1")
        }
        delay(300)
        assertEquals(1, model.asked.get(), "one run at a time")
        assertTrue("still being written" in again.orEmpty(), again)
        assertTrue(labs.busyRunning)
        model.letGo.complete(Unit)
        withTimeout(60_000) { while (labs.busyRunning) delay(10) }
        val (run, measures) = labs.runs("st-1").single()
        assertEquals(RunRecord.STOPPED, run.end)
        assertNotNull(measures, "written whole by the time another may start")
        assertNull(withContext(Dispatchers.Main) { labs.start("st-1") })
        withTimeout(60_000) { while (labs.busyRunning) delay(10) }
    }

    /** Two starts at once, while the first still asks what else is at work: one of them begins. */
    @Test
    fun oneOfTwoStartsAtOnceBegins() = runBlocking {
        nothingLeftIn("ai/swarm")
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, heavySwarm = true), lab = it.lab.copy(allowed = true)) }
            h.swarm
        }
        seeded(h, deckId)
        val labs = labs(h, Writer())
        labs.saveVariant("""{"id":"same","note":"The baseline again."}""").getOrThrow()
        withContext(Dispatchers.Main) { labs.make(TrialPlan("st-2", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A")) }.getOrThrow()
        val said = withContext(Dispatchers.Main) { listOf(async { labs.start("st-2") }, async { labs.start("st-2") }).awaitAll() }
        assertEquals(1, said.count { it == null }, said.toString())
        withTimeout(60_000) { while (labs.busyRunning) delay(50) }
        assertEquals(2, labs.runs("st-2").size)
    }

    @Test
    fun theBaselineArmIsSentExactlyWhatAShippedWriteRunIsSent() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
        seeded(h, deckId)
        val writer = Writer()
        val labs = labs(h, writer)
        labs.saveVariant(
            """{"id":"book-tools-only","note":"Only the tools a book needs, the skill in the prompt (H1, H2).","gap":"H1",
               "skillsInPrompt":["write-guide"],"tools":{"only":["reader_guide","memory_read","memory","get_deck","card_info","hand_odds","calculate"]}}""",
        ).getOrThrow()
        val plan = withContext(Dispatchers.Main) {
            labs.make(TrialPlan("ab-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "book-tools-only"), repeats = 1))
        }.getOrThrow()
        assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
        withTimeout(60_000) { while (labs.busyRunning) delay(50) }
        val snap = labs.snapshot(plan.id)!!
        val shippedSystem = snap.shippedPrompt(Skills.index(snap.skills.map { it.skill() }))
        // The lab's rebuilt prompt is the app's own for a write run on this connection, byte for byte.
        assertEquals(withContext(Dispatchers.Main) { h.ai.systemPrompt(conn, AiSession.MODE_WRITE) }, shippedSystem)
        val shippedTools = ToolTiers.offered(h.ai.tools.filter { it.name !in AiTools.barredIn(AiSession.MODE_WRITE) }, h.ai.prefs, conn)
        val firsts = writer.sent.filter { it.history.size == 1 }
        // Run 0 is the baseline (A first in pair 0): the shipped prompt and every shipped tool, in order.
        val baseline = firsts[0]
        assertEquals(shippedSystem, baseline.system)
        assertEquals(shippedTools.map { it.name }, baseline.tools.map { it.name })
        assertTrue("Write the player's guide for “Lab deck”" in baseline.history.single().text)
        // The variant's: the skill written in, seven tools, nothing else of the prompt moved.
        val scoped = firsts[1]
        assertEquals(listOf("reader_guide", "memory_read", "memory", "get_deck", "card_info", "hand_odds", "calculate").sorted(), scoped.tools.map { it.name }.sorted())
        assertTrue(scoped.system.startsWith(shippedSystem.trimEnd()))
        assertTrue("## The skill write-guide, written in" in scoped.system)
        assertEquals(LabPrompt.sections(shippedSystem) + "The skill write-guide, written in (no need to read it with skill_view)", LabPrompt.sections(scoped.system))
        // A lab run is told nothing of the lab: its words, the trial's and the arm's names are in no prompt, tool or first message.
        firsts.forEach { r ->
            val all = (r.system + r.tools.joinToString { it.description } + r.history.joinToString { it.text + it.parts.filterIsInstance<Part.Context>().joinToString { c -> c.text } }).lowercase()
            listOf("harness lab", "lab run", "ab-1", "book-tools-only", "a/b").forEach { w -> assertFalse(w in all, "a run must not know it is measured: \"$w\"") }
        }
    }

    @Test
    fun aTrialWaitsForAnythingElseOfAisAndForKaisBudget() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) } }
        seeded(h, deckId)
        val labs = labs(h, Writer())
        // Two arms of one variant read nothing: an A/A runs the baseline under a second id.
        assertTrue(withContext(Dispatchers.Main) { labs.make(TrialPlan("twice", deckId = deckId, connection = conn.id, arms = listOf("baseline", "baseline"), repeats = 1)) }.isFailure)
        labs.saveVariant("""{"id":"same","note":"The baseline again."}""").getOrThrow()
        val plan = withContext(Dispatchers.Main) { labs.make(TrialPlan("wait-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1)) }
        assertTrue(plan.isSuccess, plan.exceptionOrNull()?.message)
        withContext(Dispatchers.Main) { h.ai.running = true }
        assertTrue(withContext(Dispatchers.Main) { labs.start("wait-1") }!!.contains("Ai is answering"))
        withContext(Dispatchers.Main) { h.ai.running = false }
        // Nothing runs before kai's yes in Settings, whoever asks.
        assertEquals(LabBudget.NOT_ALLOWED, withContext(Dispatchers.Main) { labs.start("wait-1") })
        // kai's day spent: refused before a run starts, never during one.
        withContext(Dispatchers.Main) { h.neue.update { it.copy(lab = LabPrefs(runTokens = 1_000, dayTokens = 1_500, allowed = true)) } }
        File(labs.root, LabPaths.SPEND).apply { parentFile.mkdirs(); writeText("""{"date":"${java.time.LocalDate.now()}","tokens":1000,"cents":0}""") }
        assertTrue(withContext(Dispatchers.Main) { labs.start("wait-1") }!!.contains("lab's day"))
        assertNotNull(LabBudget.startRefusal(h.neue.prefs.lab, labs.day()))
        // A command-line connection never runs a lab run: it would answer its tools through the app's own server.
        assertNotNull(labs.connectionRefusal(AiConnection("cli", "claude-code"), "A lab run"))
        assertNotNull(labs.connectionRefusal(AiConnection("codex", "codex"), "A lab run"))
        assertNull(labs.connectionRefusal(conn, "A lab run"))
        // A variant may not name a tool the lab does not answer, and "baseline" is never written.
        assertTrue(labs.saveVariant("""{"id":"wide","note":"x","tools":{"add":["web_search"]}}""").isFailure)
        assertTrue(labs.saveVariant("""{"id":"baseline"}""").isFailure)
        assertEquals(LabTools.NOT_HERE, "This tool is not available in this conversation.")
    }

    @Test
    fun claudeAtTheDeskRunsTheLabThroughDeskLabAndJudgesBlind() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) } }
        seeded(h, deckId)
        val labs = labs(h, Writer())
        val desk = OperatorLab(h, { labs }) { it() }
        suspend fun call(json: String): Operated = desk.run(Json.parseToJsonElement(json).jsonObject)

        assertEquals("Kept variant same.", call("""{"op":"write_variant","text":"{\"id\":\"same\",\"note\":\"The baseline again.\"}"}""").text)
        val made = call("""{"op":"make","trial":"op-1","deck":"$deckId","connection":"${conn.id}","arms":["baseline","same"],"repeats":1,"why":"A/A"}""")
        assertFalse(made.error, made.text)
        assertTrue("once kai allows trials" in made.text, made.text)
        // Nothing runs before kai's yes, and Claude cannot give it.
        val early = call("""{"op":"start","trial":"op-1"}""")
        assertTrue(early.error && early.text == LabBudget.NOT_ALLOWED, early.text)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(lab = it.lab.copy(allowed = true)) } }
        assertFalse(call("""{"op":"start","trial":"op-1"}""").error)
        withTimeout(60_000) { while (labs.busyRunning) delay(50) }

        // The measures wait while Claude's blind readings are owed.
        assertTrue(call("""{"op":"results","trial":"op-1"}""").let { it.error && "still owed" in it.text })
        // A pair by sides alone: no arm named until the verdict is kept.
        val first = call("""{"op":"judge_next","trial":"op-1"}""")
        assertFalse(first.error, first.text)
        assertTrue("===== LEFT =====" in first.text && "===== RIGHT =====" in first.text && "reading 1 of 2" in first.text)
        listOf("baseline", "-same", "00-", "01-").forEach { assertFalse(it in first.text, "an arm named before the verdict: $it") }
        val kept = call("""{"op":"judge","trial":"op-1","pair":0,"ask":1,"teaches":"left","reads":"tie","why":"clearer"}""")
        assertTrue(!kept.error && "Kept" in kept.text && "baseline" in kept.text && "same" in kept.text, kept.text)
        assertTrue(call("""{"op":"judge","trial":"op-1","pair":0,"ask":1,"teaches":"right","reads":"tie"}""").error, "a kept verdict never changes")
        assertTrue("reading 2 of 2" in call("""{"op":"judge_next","trial":"op-1"}""").text)
        assertFalse(call("""{"op":"judge","trial":"op-1","pair":0,"ask":2,"teaches":"right","reads":"right"}""").error)

        // Nothing owed: the measures, and from then on no blind judging of this trial.
        val results = call("""{"op":"results","trial":"op-1"}""")
        assertFalse(results.error, results.text)
        assertTrue("Runs:" in results.text && "first chapter in round 4" in results.text, results.text)
        assertTrue(call("""{"op":"judge_next","trial":"op-1"}""").let { it.error && "not be blind" in it.text })
        // No adoption without kai's own pick, whoever writes it down.
        assertTrue(call("""{"op":"decide","trial":"op-1","variant":"same","decision":"adopt","evidence":"numbers alone"}""").error)
        assertTrue("kai allows trials" in call("""{"op":"status"}""").text)
        assertTrue("op-1" in call("""{"op":"trials"}""").text)
        assertTrue(call("""{"op":"pick"}""").error)
    }

    @Test
    fun kaiAddsARunsChapterToTheGuideThroughTheGuidesOwnChecks() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
        seeded(h, deckId)
        val labs = labs(h, Writer())
        labs.saveVariant("""{"id":"same","note":"The baseline again."}""").getOrThrow()
        val plan = withContext(Dispatchers.Main) {
            labs.make(TrialPlan("add-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A"))
        }.getOrThrow()
        // It started from the deck's own book, read once, read-only.
        assertTrue(labs.snapshot(plan.id)!!.book!!.contains("The real book"))
        assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
        withTimeout(60_000) { while (labs.busyRunning) delay(50) }

        val run = labs.runs(plan.id).first().first.let { "${it.seq.toString().padStart(2, '0')}-${it.arm}" }
        val offered = labs.adoptable(plan.id, run)
        assertEquals(listOf("Lines"), offered.map { it.title })
        // kai's tap: the chapter in the real guide, checked as the guide checks every chapter.
        assertNull(labs.keepDraft(plan.id, run, offered.single().id))
        val real = GuideBook.read(h.ai.files.read(GuideBook.path(deckId)))!!
        assertTrue(real.chapters.any { it.title == "Lines" && it.written }, real.chapters.toString())
        assertEquals("The real book", real.title, "the rest of kai's book as it was")
        assertTrue(labs.adopted(plan.id, run, "Lines"))
        // Never twice.
        assertTrue(labs.keepDraft(plan.id, run, offered.single().id)!!.contains("in your guide already"))
        // Undo puts back what was there (here: nothing), only while the chapter is as kept.
        assertNull(labs.undoDraft(plan.id, run, "Lines"))
        assertTrue(GuideBook.read(h.ai.files.read(GuideBook.path(deckId)))!!.chapters.none { it.title == "Lines" })
        assertFalse(labs.adopted(plan.id, run, "Lines"))
        assertNotNull(labs.undoDraft(plan.id, run, "Lines"), "nothing left to undo")
        // Kept again, then changed by kai: Undo refuses to lose kai's words.
        assertNull(labs.keepDraft(plan.id, run, offered.single().id))
        val mine = GuideBook.read(h.ai.files.read(GuideBook.path(deckId)))!!
        h.ai.files.write(GuideBook.path(deckId), GuideBook.write(mine.copy(chapters = mine.chapters.map { if (it.title == "Lines") it.copy(summary = "kai's own words") else it })))
        assertTrue(labs.undoDraft(plan.id, run, "Lines")!!.contains("You changed"))
        // The other draft of the same chapter is never written over kai's edited one.
        val second = labs.runs(plan.id).last().first.let { "${it.seq.toString().padStart(2, '0')}-${it.arm}" }
        assertTrue(labs.keepDraft(plan.id, second, labs.adoptable(plan.id, second).single().id)!!.contains("changed since this trial"))
        // B731: what the guide said before is written down before the guide is changed. Where it cannot be, nothing is.
        val guide = GuideBook.path(deckId)
        val before = h.ai.files.read(guide)
        val takenOut = GuideBook.write(mine.copy(chapters = mine.chapters.filterNot { it.title == "Lines" }))
        h.ai.files.write(guide, takenOut)
        val lines = labs.file(LabPaths.KEPT)
        val aside = File(lines.parentFile, "kept.aside")
        assertTrue(lines.renameTo(aside) && lines.mkdirs())
        assertTrue(labs.keepDraft(plan.id, second, labs.adoptable(plan.id, second).single().id)!!.contains("could not be written"))
        assertEquals(takenOut, h.ai.files.read(guide), "the guide as it was")
        assertTrue(lines.delete() && aside.renameTo(lines))
        assertFalse(labs.adopted(plan.id, second, "Lines"))
        // A guide that cannot be written is not said to hold the chapter: a folder stands where it is first put.
        val temp = File(h.ai.files.file(guide).parentFile, "." + File(guide).name + ".tmp").apply { assertTrue(mkdirs()) }
        assertTrue(labs.keepDraft(plan.id, second, labs.adoptable(plan.id, second).single().id)!!.contains("could not be written"))
        assertFalse(labs.adopted(plan.id, second, "Lines"))
        assertTrue(temp.delete())
        assertNull(labs.keepDraft(plan.id, second, labs.adoptable(plan.id, second).single().id))
        assertNull(labs.undoDraft(plan.id, second, "Lines"))
        assertTrue(GuideBook.read(h.ai.files.read(guide))!!.chapters.none { it.title == "Lines" })
        // Said to be kept while the guide stands as it did before (the Undo's own line lost): one Undo clears it, and Keep goes on.
        lines.writeText(lines.readLines().dropLast(1).joinToString("") { it + "\n" })
        assertTrue(labs.adopted(plan.id, second, "Lines"))
        val stood = h.ai.files.read(guide)
        assertNull(labs.undoDraft(plan.id, second, "Lines"))
        assertFalse(labs.adopted(plan.id, second, "Lines"))
        assertEquals(stood, h.ai.files.read(guide), "the guide is not written")
        // The same of a chapter the guide had: it is there as it was before, and not as it was kept.
        assertNull(labs.keepDraft(plan.id, second, labs.adoptable(plan.id, second).single().id))
        val keptBook = GuideBook.read(h.ai.files.read(guide))!!
        val had = keptBook.chapters.single { it.title == "Lines" }.copy(summary = "What it said before")
        val last = LabKept.read(lines.readText()).last()
        lines.appendText(LabKept.line(last.copy(before = GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), had))) + "\n")
        val asBefore = GuideBook.write(keptBook.copy(chapters = keptBook.chapters.map { if (it.title == "Lines") had else it }))
        h.ai.files.write(guide, asBefore)
        assertNull(labs.undoDraft(plan.id, second, "Lines"))
        assertFalse(labs.adopted(plan.id, second, "Lines"))
        assertEquals(asBefore, h.ai.files.read(guide))
        h.ai.files.write(guide, before!!)
        // Never on a deck changed since the trial.
        h.deps.deckRepository.save(deckId, "Lab deck", Deck(List(3) { pot } + List(3) { raigeki } + List(33) { ash } + listOf(pot), emptyList(), List(3) { ash }))
        assertTrue(labs.keepDraft(plan.id, second, labs.adoptable(plan.id, second).single().id)!!.contains("deck changed"))
    }

    /** B1085: what a run cost was written last, so a file refused before it left the money out of the day. */
    /** What kai lowers in Settings while a run is under way holds for that run, and so does his no to trials (B1336). */
    @Test
    fun aBudgetLoweredWhileARunIsUnderWayHolds() = runBlocking {
        for ((n, lowered) in listOf<(LabPrefs) -> LabPrefs>({ it.copy(runTokens = 5_000, dayTokens = 5_000) }, { it.copy(allowed = false) }).withIndex()) {
            val h = TestHolders.make(scope)
            val deckId = "deck-" + UUID.randomUUID().toString().take(8)
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
            seeded(h, deckId)
            val writer = Writer()
            val lowering = object : ModelBackend by writer {
                override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                    if (writer.sent.size == 1) withContext(Dispatchers.Main) { h.neue.update { it.copy(lab = lowered(it.lab)) } }
                    writer.turn(request).collect { emit(it) }
                }
            }
            val labs = Labs(h, Files.createTempDirectory("lab").toFile(), make = { _, _ -> lowering }, close = {})
            labs.saveVariant("""{"id":"same","note":"The baseline again."}""")
            val plan = withContext(Dispatchers.Main) {
                labs.make(TrialPlan("low-$n", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A"))
            }.getOrThrow()
            assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
            withTimeout(60_000) { while (!labs.atRest) delay(50) }
            assertEquals(2, writer.sent.size, "the round under way is its last")
        }
    }

    @Test
    fun whatARunCostIsCountedWhateverElseIsRefused() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
        seeded(h, deckId)
        val labs = labs(h, Writer())
        labs.saveVariant("""{"id":"same","note":"The baseline again."}""")
        val plan = withContext(Dispatchers.Main) {
            labs.make(TrialPlan("cost-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A"))
        }.getOrThrow()
        val (place, pause) = WholeFiles.place to WholeFiles.pause
        var tries = 0
        WholeFiles.pause = {}
        WholeFiles.place = { from, to -> if (to.name == "transcript.json") { tries++; throw java.io.IOException("held") } else place(from, to) }
        try {
            assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
            withTimeout(60_000) { while (!labs.atRest) delay(50) }
        } finally {
            WholeFiles.place = place
            WholeFiles.pause = pause
        }
        assertEquals(30, tries, "it is tried again, and then the trial ends")
        assertTrue(labs.day().tokens > 0, "${labs.day()}")
    }

    /** A book saved while its run goes on was written once: held for a moment, its last chapter was in no file, and paid for. */
    @Test
    fun aBookHeldForAMomentIsWrittenAllTheSame() = runBlocking {
        val h = TestHolders.make(scope)
        val deckId = "deck-" + UUID.randomUUID().toString().take(8)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id), lab = it.lab.copy(allowed = true)) } }
        seeded(h, deckId)
        val labs = labs(h, Writer())
        labs.saveVariant("""{"id":"same","note":"The baseline again."}""")
        val plan = withContext(Dispatchers.Main) {
            labs.make(TrialPlan("held-1", deckId = deckId, connection = conn.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A"))
        }.getOrThrow()
        val (place, pause) = WholeFiles.place to WholeFiles.pause
        val held = HashMap<String, Int>()
        WholeFiles.pause = {}
        // The book with its chapter in it is refused twice: at the chapter, and at the note after it.
        WholeFiles.place = { from, to ->
            if (to.name == "book.json" && "Pot first" in from.readText() && held.merge(to.path, 1, Int::plus)!! <= 2) throw java.io.IOException("held")
            place(from, to)
        }
        try {
            assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
            withTimeout(60_000) { while (!labs.atRest) delay(50) }
        } finally {
            WholeFiles.place = place
            WholeFiles.pause = pause
        }
        val books = labs.root.walkTopDown().filter { it.name == "book.json" && plan.id in it.path }.toList()
        assertEquals(2, books.size)
        books.forEach { assertTrue("Pot first" in it.readText(), "the chapter is in it: ${it.path}") }
    }
}
