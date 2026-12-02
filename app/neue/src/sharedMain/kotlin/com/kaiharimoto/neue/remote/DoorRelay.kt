package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString
import java.io.Closeable
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The phone's end of the remote through kai's door (2026-12, `O.md` §10.2 point 5): a WebSocket to the door's
 * `/remote` path, offered to this phone's own TLS as an ordinary socket on its loopback — one connection, taken once — so the
 * mutual TLS pinned both ways runs over a real socket on every Android version, and the door and the tunnel carry only its
 * ciphertext. Nothing here decides anything: the pins and the desk do.
 */
internal class DoorRelay(url: String, client: OkHttpClient = OkHttpClient()) : Closeable {
    private val server = ServerSocket(0, 1, InetAddress.getLoopbackAddress())
    private val opened = CountDownLatch(1)
    @Volatile private var failure: Throwable? = null
    @Volatile private var local: Socket? = null
    @Volatile private var closed = false

    private val ws: WebSocket = client.newWebSocket(
        Request.Builder().url(url).build(),
        object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) = opened.countDown()

            override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                val s = local ?: return close()
                runCatching { s.getOutputStream().apply { write(bytes.toByteArray()); flush() } }.onFailure { close() }
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) = close()

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                failure = t
                opened.countDown()
                close()
            }
        },
    )

    /** The loopback port this phone's TLS connects to. */
    val port: Int = server.localPort

    init {
        if (!opened.await(PhoneLink.TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)) {
            close()
            throw IOException("The door did not answer.")
        }
        failure?.let { close(); throw IOException("The door refused the remote: ${it.message}", it) }
        Background.thread("the remote's door relay") {
            try {
                server.soTimeout = PhoneLink.TIMEOUT_MS
                val s = server.accept()
                server.close()
                local = s
                val buf = ByteArray(CHUNK)
                val input = s.getInputStream()
                while (!closed) {
                    val n = input.read(buf)
                    if (n < 0) break
                    if (!ws.send(buf.toByteString(0, n))) break
                }
            } catch (_: Exception) {
                // Closed, or the door's end went: the TLS above hears the socket close.
            } finally {
                close()
            }
        }
    }

    override fun close() {
        if (closed) return
        closed = true
        runCatching { ws.close(1000, null) }
        runCatching { local?.close() }
        runCatching { server.close() }
    }

    private companion object {
        /** At most this much ciphertext a frame: under the door's own limit with room to spare. */
        const val CHUNK = 16 * 1024
    }
}
