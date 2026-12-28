package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.Unsent
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermissions
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull

/** B790: a message half written to Ai was gone when Android had ended the app out of sight, and nothing said so. */
class UnsentKeptTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val files by lazy { open().ai.files }
    private val file by lazy { files.file(Unsent.PATH) }

    /** The app opened, on the folder the last one left. */
    private fun open(): NeueHolders = TestHolders.make(scope)

    @BeforeTest
    fun nothingThere() {
        file.delete()
        for (id in listOf("unsent-lamps", "unsent-boats")) {
            files.saveSession(AiSession(id, title = id, turns = listOf(ChatTurn(Role.USER, listOf(Part.Text("Hello"))))))
        }
    }

    @AfterTest
    fun away() {
        // A conversation still being written would meet the next test's own write of it.
        runBlocking { withTimeoutOrNull(10_000) { scope.coroutineContext.job.cancelAndJoin() } }
        file.delete()
        files.deleteSession("unsent-lamps")
        files.deleteSession("unsent-boats")
    }

    @Test
    fun itIsBackWithItsConversation() {
        val first = open()
        first.ai.open("unsent-lamps")
        first.ai.draft = "Half a question"
        first.keepAll()
        runCatching { Files.getPosixFilePermissions(file.toPath()) }.onSuccess { assertEquals("rw-------", PosixFilePermissions.toString(it)) }

        val second = open()
        assertEquals("", second.ai.draft, "it is not this conversation's")
        second.ai.open("unsent-boats")
        assertEquals("", second.ai.draft)
        second.ai.open("unsent-lamps")
        assertEquals("Half a question", second.ai.draft)
        // Sent or taken out of the box, it is kept nowhere.
        second.ai.draft = ""
        second.keepAll()
        assertFalse(file.exists())
    }

    @Test
    fun whatWasWrittenToNoConversationIsBackAtOnce() {
        open().apply { ai.draft = "To nobody yet" }.closing()
        val again = open()
        assertEquals("To nobody yet", again.ai.draft)
        // Other words in the box are not written over, and those that wait go on waiting.
        again.ai.open("unsent-lamps")
        assertEquals("To nobody yet", again.ai.draft)
    }

    @Test
    fun aConversationDeletedTakesItsWordsWithItAndAFileThatDoesNotReadStays() {
        open().apply { ai.open("unsent-lamps"); ai.draft = "Half a question" }.keepAll()
        open().ai.delete("unsent-lamps")
        assertFalse(file.exists())
        file.writeText("[1, 2")
        open().apply { ai.draft = "Good luck" }.keepAll()
        assertEquals("[1, 2", file.readText())
    }

    /** A plan's command-line app empties `ai/run/` of what the old ones left as it first starts in a launch. */
    @Test
    fun aPlansAppStartingLeavesItThere() {
        open().apply { ai.open("unsent-lamps"); ai.draft = "Half a question" }.keepAll()
        val second = open()
        CliRun.prepare(files.root.absoluteFile.parentFile)
        second.keepAll()
        assertEquals("Half a question", open().ai.apply { open("unsent-lamps") }.draft)
    }

    /** A message queued while Ai works was gone when the app was ended: nothing had written it, and nothing said so (B1273). */
    @Test
    fun whatWaitsWhileAiWorksIsBackInTheBoxOfItsConversation() {
        for ((id, words) in listOf("unsent-lamps" to "And paper ones?", "unsent-boats" to "And sails?")) open().ai.apply {
            open(id)
            pretendWorking("Looking")
            submit(words)
            submit("Thank you")
            assertEquals("", draft)
            // One taken off the queue is not to come back.
            removeQueued(queued.last().id)
        }
        // Each app was ended there. In the first conversation Ai's run had read it, and the conversation was kept so.
        val again = open()
        again.ai.open("unsent-boats")
        assertEquals("And sails?", again.ai.draft)
        again.ai.draft = ""
        again.ai.open("unsent-lamps")
        assertEquals("And paper ones?", again.ai.draft)
        val told = files.loadSession("unsent-lamps")!!
        files.saveSession(told.copy(turns = told.turns + ChatTurn(Role.USER, listOf(Part.Text("And paper ones?")), System.currentTimeMillis())))
        assertEquals("", open().ai.apply { open("unsent-lamps") }.draft, "told, it is not given back as well")
    }

    /** Stop gives it back to the box: kept from there, it is there once. */
    @Test
    fun whatStopGaveBackIsThereOnce() {
        val first = open()
        first.ai.open("unsent-lamps")
        first.ai.pretendWorking("Looking")
        first.ai.submit("And paper ones?")
        first.ai.queueToBox()
        assertEquals("And paper ones?", first.ai.draft)
        assertEquals("And paper ones?", open().ai.apply { open("unsent-lamps") }.draft)
        first.keepAll()
        assertEquals("And paper ones?", open().ai.apply { open("unsent-lamps") }.draft)
    }
}
