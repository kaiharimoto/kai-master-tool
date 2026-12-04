package com.kaiharimoto.neue.operator

import java.io.File
import kotlin.test.Test

/**
 * The real server for a real client (`K.md` §6): with `NEUE_OPERATOR_SERVE=<port>` set, serves [FakeDesk]'s data folder on
 * 127.0.0.1:<port> for `NEUE_OPERATOR_SECONDS` (default 300) and writes the token to `NEUE_OPERATOR_TOKEN_FILE`, so
 * `claude mcp add --transport http …` and `claude mcp list` can be pointed at it. Skipped otherwise.
 */
class OperatorServeProbe {
    @Test
    fun serveForARealClient() {
        val port = System.getenv("NEUE_OPERATOR_SERVE")?.toIntOrNull() ?: return
        val desk = FakeDesk()
        // A crash in the journal, as the overnight run might have left one.
        val trace = runCatching { error("The deck has no main section") }.exceptionOrNull()!!.stackTraceToString()
        val print = com.kaiharimoto.mastertool.core.crash.CrashFingerprint.ofTrace(trace)
        com.kaiharimoto.neue.platform.CrashJournalWriter.write(
            desk.data,
            com.kaiharimoto.mastertool.core.crash.CrashEntry("caught", System.currentTimeMillis(), "1.2.16", trace = trace, fingerprint = print.key, id = print.id, headline = "The deck has no main section", page = "Builder"),
        )
        System.getenv("NEUE_OPERATOR_TOKEN_FILE")?.let { File(it).writeText(desk.token!!) }
        val server = OperatorServer(desk, OperatorHost(desk))
        server.start(port)
        println("Serving the operator on http://127.0.0.1:$port/mcp")
        Thread.sleep((System.getenv("NEUE_OPERATOR_SECONDS")?.toLongOrNull() ?: 300L) * 1000)
        server.stop()
        desk.calls.forEach { println("CALL ${it.door} ${it.address} ${it.tool} ${it.input} ok=${it.ok} ${it.why}") }
    }
}
