package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.OperatorDeliveries
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** An inbox that is there and does not read is not an empty one: what acts waits, and nothing is written over it. */
class OperatorUnreadInboxTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val folder get() = File(Platform.dataDir, OperatorLog.FOLDER)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    @BeforeTest
    @AfterTest
    fun clean() {
        folder.listFiles().orEmpty().forEach { it.deleteRecursively() }
    }

    @Test
    fun whatActsWaitsUntilItReads() = runBlocking {
        for (name in listOf(OperatorInbox.AI_FILE, OperatorInbox.FILE)) {
            clean()
            folder.mkdirs()
            val now = System.currentTimeMillis()
            val said = InboxMessage(7, now, OperatorInbox.AI_DONE, "It is done, and here is why.", listOf("crew:s-1"), from = "ai:s-1/root")
            File(folder, OperatorInbox.AI_FILE).writeText(OperatorInbox.encodeAi(listOf(said)))
            File(folder, OperatorInbox.FILE).writeText(OperatorInbox.line(InboxMessage(8, now, OperatorInbox.NOTICE, "The app's own.")) + "\n")
            val read = File(folder, OperatorDeliveries.FILE).apply { writeText("""{"kept":1}""") }
            // A folder in its place: there, and no file to read.
            val at = File(folder, name)
            val aside = File(folder, "aside")
            assertTrue(at.renameTo(aside) && at.mkdir())
            val h = TestHolders.make(scope)
            val op = OperatorOperate(h)
            suspend fun ink() = op.run(OperatorTools.SET_PREFS, obj("""{"patch":{"theme":"INK"}}"""), "here")
            val theme = withContext(Dispatchers.Main) { h.neue.prefs.theme }
            repeat(2) {
                val r = ink()
                assertTrue(r.error && r.text.startsWith("[refused_lock]") && "could not be read" in r.text, "$name: ${r.text}")
            }
            assertEquals(theme, withContext(Dispatchers.Main) { h.neue.prefs.theme })
            // What only says or reads goes on; the inbox itself says why it cannot.
            assertFalse(op.run(OperatorTools.NOTE, obj("""{"text":"a word"}"""), "here").error)
            val asked = OperatorHost(h.operator).call(Part.ToolUse("a", OperatorTools.INBOX, obj("{}")))
            assertTrue(asked.isError && "could not be read" in asked.content, "$name: ${asked.content}")
            // Nothing is written over it, and no read of its messages is let go of.
            assertNull(h.operator.inbox.post(OperatorInbox.CRASH, "made up"))
            h.operator.delivered(listOf(said))
            assertTrue(at.isDirectory && at.list().orEmpty().isEmpty(), name)
            assertEquals("""{"kept":1}""", read.readText())
            // It reads again: the message is there and holds as it did, and the ids go on after the last.
            assertTrue(at.delete() && aside.renameTo(at))
            val held = ink()
            assertTrue(held.error && "It is done, and here is why." in held.text, "$name: ${held.text}")
            assertFalse(ink().error)
            assertEquals(9, h.operator.inbox.post(OperatorInbox.CRASH, "made up again")?.id, name)
        }
    }
}
