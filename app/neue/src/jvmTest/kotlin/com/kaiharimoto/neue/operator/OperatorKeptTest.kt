package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Withheld
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorRequests
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.util.UUID
import java.util.concurrent.CountDownLatch
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What an operate call leaves behind it: its pages, its first answer, what proves a number; and what is said of one that did not end. */
class OperatorKeptTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val folder get() = File(Platform.dataDir, OperatorLog.FOLDER)
    private val requests get() = File(folder, OperatorRequests.FILE)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    @BeforeTest
    fun aKeyIsKept() {
        folder.listFiles().orEmpty().forEach { it.delete() }
        SecretStore.put(NAME, KEY)
        SecretStore.put(ALSO, NUMBER)
    }

    @AfterTest
    fun itIsLetGoOf() {
        SecretStore.remove(NAME)
        SecretStore.remove(ALSO)
        folder.listFiles().orEmpty().forEach { it.delete() }
    }

    private suspend fun ready(): Pair<NeueHolders, String> {
        val h = TestHolders.make(scope)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) } }
        val deck = "deck-kept-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Kept deck", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        return h to deck
    }

    /** Every page of what Ai's [tool] answers Claude, as Claude is given it. */
    private suspend fun pages(h: NeueHolders, input: String): List<String> {
        val host = OperatorHost(h.operator)
        val out = mutableListOf(host.call(Part.ToolUse("a", OperatorTools.AI_TOOL, obj(input))).content)
        while (true) {
            val (id, at) = Regex("""page_of=(\S+) and offset=(\d+)""").find(out.last())?.destructured ?: return out
            out += host.call(Part.ToolUse("a", OperatorTools.AI_TOOL, obj("""{"page_of":"$id","offset":$at}"""))).content
        }
    }

    @Test
    fun aKeyOverAPagesEdgeIsInNeitherPage() = runBlocking {
        val (h, deck) = ready()
        suspend fun with(before: Int, word: String): List<String> {
            // Nothing the app cuts: a deck of a long name, listed.
            h.deps.deckRepository.save(deck, deck + "a".repeat(before) + word + "b".repeat(9_000), Deck(emptyList(), emptyList(), emptyList()))
            return pages(h, """{"tool":"list_decks","input":{"query":"${deck}a"}}""").map { it.substringBefore("\n\n[Characters ") }
        }
        // Where a word stands in the whole answer, and so where the key's middle is over the first page's edge.
        val first = with(9_000, "MARKED").also { assertTrue(it.size > 1, "one page: ${it.first().take(300)}") }
        val (edge, at) = first.first().length to first.joinToString("").indexOf("MARKED")
        assertTrue(at > 0)
        val told = with(9_000 + edge - KEY.length / 2 - at, KEY)
        assertFalse(told.any { KEY.take(4) in it || KEY.takeLast(4) in it }, told.first().takeLast(40) + " | " + told[1].take(40))
        assertTrue(Withheld.KEY in told.joinToString(""))
    }

    @Test
    fun aFirstAnswerIsKeptWithNoKeyInIt() = runBlocking {
        val (h, _) = ready()
        // One an older build kept as it came.
        folder.mkdirs()
        val old = OperatorRequests { System.currentTimeMillis() }.after("old", OperatorTools.NOTE, "It said $KEY.", false)
        requests.writeText(old + "\n")
        val op = OperatorOperate(h)
        val call = obj("""{"text":"The word is $KEY.","request_id":"again $KEY"}""")
        assertFalse(op.run(OperatorTools.NOTE, call, "here").error)
        val kept = requests.readText()
        assertEquals(2, kept.lines().count { it.isNotBlank() }, kept)
        assertFalse(KEY in kept, kept)
        // The same call is still known, over a restart too.
        for (o in listOf(op, OperatorOperate(h))) assertTrue("nothing run again" in o.run(OperatorTools.NOTE, call, "here").text)
        assertTrue("nothing run again" in op.run(OperatorTools.NOTE, obj("""{"text":"x","request_id":"old"}"""), "here").text)
    }

    @Test
    fun whatIsWrittenDownOfACallHoldsNoKey() = runBlocking {
        val (h, _) = ready()
        h.operator.called(OperatorCall(1, "here", "127.0.0.1", KEY, "text: The word is $KEY.", ok = false, client = "agent $KEY", why = "No tool $KEY"))
        val said = h.operator.logFile.readText()
        assertTrue("The word is ${Withheld.KEY}." in said, said)
        assertFalse(KEY in said, said)
        assertFalse(KEY in File(Platform.dataDir, "logs/neue.log").let { if (it.isFile) it.readText() else "" })
    }

    @Test
    fun whatProvesANumberHoldsNoKey() = runBlocking {
        val (h, deck) = ready()
        val op = OperatorOperate(h)
        suspend fun ai(tool: String, input: String) = op.run(OperatorTools.AI_TOOL, obj("""{"tool":"$tool","input":$input}"""), "here").also { assertFalse(it.error, it.text) }
        ai("calculate", """{"expression":"100 * 3 / 8 + 0 * $NUMBER"}""")
        ai("memory", """{"action":"add","scope":"guide","text":"Going first, the odds are 37.5%."}""")
        val ledger = assertNotNull(h.ai.files.read(Ledger.path(deck)), "the number has its proof")
        assertTrue("37.5" in ledger && "3 / 8" in ledger, ledger)
        assertFalse(NUMBER in ledger, ledger)
    }

    @Test
    fun aWriteThatIsNotThereIsNotSaidToBeKept() = runBlocking {
        val (h, _) = ready()
        val r = OperatorOperate(h).run(OperatorTools.CREW, obj("""{"op":"keep","conversation":"s-none","n":7}"""), "here")
        assertTrue(r.error && r.text == "This crew has no write 7.", r.text)
        assertNull(h.ai.files.read(CrewReview.path("s-none")))
    }

    @Test
    fun aCallTheWindowDidNotTakeUpIsNeverMadeAndOneItBeganIsNotSaidToBeUndone() = runBlocking {
        val (h, _) = ready()
        val op = OperatorOperate(h, beginsMs = 300, endsMs = 300)
        val open = CountDownLatch(1)
        scope.launch(Dispatchers.Main) { open.await() }
        val held = scope.async { op.run(OperatorTools.NOTE, obj("""{"text":"never shown"}"""), "here") }
        val said = try {
            withTimeout(5_000) { held.await() }
        } finally {
            open.countDown()
        }
        assertTrue(said.error && "nothing was done" in said.text, said.text)
        withContext(Dispatchers.Main) { }
        assertFalse("never shown" in withContext(Dispatchers.Main) { h.neue.note?.message }.orEmpty())
        // Begun, and slower than the wait: what it does is done.
        val slow = scope.async { op.onMain { Thread.sleep(1_500); Operated("Done.") } }
        val late = withTimeout(5_000) { slow.await() }
        assertTrue(late.error && "whether it was done is not known" in late.text, late.text)
        withContext(Dispatchers.Main) { }
        assertEquals("Done.", OperatorOperate(h, beginsMs = 100, endsMs = 5_000).onMain { Thread.sleep(500); Operated("Done.") }.text)
    }

    private companion object {
        const val NAME = "made-up:kept"
        const val KEY = "zqxj7Kw9vT"
        const val ALSO = "made-up:number"
        const val NUMBER = "7203985146"
    }
}
