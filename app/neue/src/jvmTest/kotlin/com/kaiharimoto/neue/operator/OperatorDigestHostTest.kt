package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.operator.CheckIns
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorReader
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** `docs/operator/REDTEAM.md` G3 and G4 on the app's real holders: desk_hello keeps a reader's cadence, desk_digest answers. */
class OperatorDigestHostTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    @Test
    fun theHelloKeepsACadenceAndTheDigestReadsTheLogs() = runBlocking {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
        val h = TestHolders.make(scope)
        val host = OperatorHost(h.operator)
        val name = "reader-" + System.nanoTime().toString().takeLast(6)
        val hello = host.call(Part.ToolUse("h1", OperatorTools.HELLO, obj("""{"reader":"$name","check_in_hours":6}""")))
        assertFalse(hello.isError, hello.content)
        assertTrue("check-in every 6 h" in hello.content && "last digest never" in hello.content, hello.content)
        val kept = OperatorReader.read(File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorReader.FILE).readText())[name]!!
        assertEquals(6 * CheckIns.HOUR_MS, kept.every)

        // A refusal in the log is in the digest, with the file it came from.
        File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorLog.FILE).appendText(
            OperatorLog.line(OperatorCall(System.currentTimeMillis() - 60_000, "here", "127.0.0.1", OperatorTools.CREW, ok = false, code = "refused_lock")) + "\n",
        )
        val digest = host.call(Part.ToolUse("d1", OperatorTools.DIGEST, obj("{}")))
        assertFalse(digest.isError, digest.content)
        assertTrue("no model wrote it" in digest.content && "refused_lock 1" in digest.content && "operator/log.jsonl" in digest.content, digest.content)
        // Reading a cursor keeps the cadence as it was said.
        host.call(Part.ToolUse("i1", OperatorTools.INBOX, obj("""{"reader":"$name"}""")))
        assertEquals(6 * CheckIns.HOUR_MS, OperatorReader.read(File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorReader.FILE).readText())[name]!!.every)
    }
}
