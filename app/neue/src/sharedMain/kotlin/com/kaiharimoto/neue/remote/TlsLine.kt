package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import java.net.Socket
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket

/**
 * A TLS socket and the plain one it was laid over, kept in hand so the line can be ended at once (B621). Java's TLS socket says
 * goodbye as it closes: it waits for the lock a write holds, and an end that went quiet, its phone asleep or out of range, holds
 * that write for ever. The plain socket shut first, the write fails, the lock is let go and there is nobody left to wait for.
 */
internal class TlsLine(val tls: SSLSocket, private val plain: Socket) {
    /** Ended now, with no goodbye. Waits for nobody: right for any thread, the window's own among them. */
    fun cut() {
        runCatching { plain.close() }
        runCatching { tls.close() }
    }

    /** Ended with a goodbye, so the other end reads an end and not a failure; cut where that takes over [GOODBYE_MS]. */
    fun leave() {
        val goodbye = runCatching { Background.thread("a remote line's goodbye") { runCatching { tls.close() } } }.getOrNull()
        runCatching { goodbye?.join(GOODBYE_MS) }
        cut()
    }

    companion object {
        /** A goodbye is two small records, written as soon as there is room for them. */
        const val GOODBYE_MS = 1_000L

        /** [context]'s TLS over [plain], which is connected. The host is only told apart by its pin, so [host] is its address. */
        fun over(plain: Socket, context: SSLContext, host: String): TlsLine =
            TlsLine(context.socketFactory.createSocket(plain, host, plain.port, true) as SSLSocket, plain)
    }
}
