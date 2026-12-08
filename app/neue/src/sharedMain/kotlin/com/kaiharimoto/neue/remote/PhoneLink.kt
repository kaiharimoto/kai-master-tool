package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.Approval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import com.kaiharimoto.mastertool.core.async.Background
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.BufferedReader
import java.io.Closeable
import java.io.Writer
import java.net.InetAddress
import java.net.InetSocketAddress
import java.util.Base64
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket

/**
 * The phone's side of the remote's line (O.3e; `O.md` §10.2): a TLS socket from [tls] (the phone's Keystore identity, pinned
 * to the desk), one JSON line a message. Its reader runs on a coroutine of its own: the desk's feed goes to [onFeed] as it
 * comes, replies and nonces to the message waiting for them. A message that grants something is signed by `sign` — the
 * approval key, after its owner's own prompt — over the nonce the desk issued last. The same code the APK runs, tested on
 * the desk against the real door.
 */
class PhoneLink private constructor(
    private val socket: SSLSocket,
    private val onFeed: (RemoteFeed) -> Unit,
    /** What carries the socket when it is not a plain one (the door's relay): closed with it. */
    private val carrier: Closeable? = null,
) : Closeable {
    private val reader: BufferedReader = socket.inputStream.bufferedReader()
    private val writer: Writer = socket.outputStream.bufferedWriter()
    private val scope = Background.scope("the remote's line", Dispatchers.IO)
    private val inbox = Channel<JsonObject>(Channel.UNLIMITED)
    private var nonce: String? = null

    /** The desk's answer to one message: what it said it did, or why it refused. */
    data class Reply(val ok: String?, val refused: String?)

    init {
        scope.launch {
            try {
                while (true) {
                    // Bounded (the re-check of f3caf14a): a line past the feed's limit ends the connection, never the memory.
                    val line = runCatching { RemoteServer.lineOf(reader, RemoteFeed.BYTES_MOST + 1_024) }.getOrNull() ?: break
                    val o = runCatching { Json.parseToJsonElement(line) as JsonObject }.getOrNull() ?: continue
                    val feed = o["feed"]
                    if (feed != null) RemoteFeed.decode(feed.toString())?.let(onFeed) else inbox.send(o)
                }
            } finally {
                inbox.close()
            }
        }
    }

    /** Sends [m], signed by [sign] when it grants something; the desk's reply. */
    suspend fun send(m: RemoteMessage, now: Long, sign: suspend (ByteArray) -> ByteArray): Reply {
        // Never signed when the desk could read it two ways: refused here, as the desk would.
        RemoteMessages.ambiguity(m)?.let { return Reply(null, it) }
        val n = nonce ?: next()
        val toSend = RemoteMessages.approves(m)?.let { (kind, id) ->
            val a = Approval(n, now, Base64.getEncoder().encodeToString(sign(RemoteApproval.signed(kind, id, n, now))))
            when (m) {
                is RemoteMessage.Answer -> m.copy(approval = a)
                is RemoteMessage.Start -> m.copy(approval = a)
                is RemoteMessage.Review -> m.copy(approval = a)
                is RemoteMessage.Feedback -> m.copy(approval = a)
                is RemoteMessage.Schedule -> m.copy(approval = a)
                is RemoteMessage.Stop -> m
                is RemoteMessage.SwarmReverse -> m.copy(approval = a)
                is RemoteMessage.SwarmReverseBatch -> m.copy(approval = a)
                is RemoteMessage.SwarmSteer -> m.copy(approval = a)
                is RemoteMessage.SwarmRoute -> m.copy(approval = a)
                is RemoteMessage.SwarmClass -> m.copy(approval = a)
                is RemoteMessage.SwarmStart -> m.copy(approval = a)
            }
        } ?: m
        nonce = null
        withContext(Dispatchers.IO) {
            synchronized(writer) {
                writer.write(RemoteMessages.encode(toSend))
                writer.write("\n")
                writer.flush()
            }
        }
        val reply = receive()
        // The desk issues the next nonce after each answer.
        nonce = receive()["nonce"]?.jsonPrimitive?.content
        return Reply(reply["ok"]?.jsonPrimitive?.content, reply["refused"]?.jsonPrimitive?.content)
    }

    private suspend fun next(): String = receive()["nonce"]?.jsonPrimitive?.content?.also { nonce = it } ?: error("The desk issued no nonce.")

    private suspend fun receive(): JsonObject = withTimeout(TIMEOUT_MS.toLong()) { inbox.receiveCatching().getOrNull() } ?: error("The desk closed the connection.")

    override fun close() {
        runCatching { socket.close() }
        runCatching { carrier?.close() }
        scope.cancel()
    }

    companion object {
        /** Connects to the desk at [code]'s address, pinned to its certificate; the feed goes to [onFeed]. Blocking. */
        fun open(code: RemotePairing.Code, tls: SSLContext, onFeed: (RemoteFeed) -> Unit = {}): PhoneLink = open(code.address, code.port, tls, onFeed)

        /**
         * Connects to the paired desk through kai's door at [url] (2026-12): the door's relay on this phone's loopback, and the
         * same mutual TLS pinned both ways inside it. Blocking.
         */
        fun openThroughDoor(url: String, tls: SSLContext, onFeed: (RemoteFeed) -> Unit = {}): PhoneLink {
            val relay = DoorRelay(url)
            return try {
                val s = tls.socketFactory.createSocket() as SSLSocket
                s.connect(InetSocketAddress(InetAddress.getLoopbackAddress(), relay.port), TIMEOUT_MS)
                s.startHandshake()
                PhoneLink(s, onFeed, relay)
            } catch (e: Exception) {
                relay.close()
                throw e
            }
        }

        /** Connects to the paired desk at [address]:[port]; [tls] pins its certificate. Blocking. */
        fun open(address: String, port: Int, tls: SSLContext, onFeed: (RemoteFeed) -> Unit = {}): PhoneLink {
            val s = tls.socketFactory.createSocket() as SSLSocket
            s.connect(InetSocketAddress(address, port), TIMEOUT_MS)
            s.startHandshake()
            return PhoneLink(s, onFeed)
        }

        /**
         * Pairs with the desk [code] names: proves the QR was read, over this phone's own [certFingerprint], and gives the
         * approval key's public half; null when paired, else the desk's words why not. Blocking.
         */
        fun pair(code: RemotePairing.Code, tls: SSLContext, name: String, certFingerprint: String, approvalPublic: String): String? {
            val s = tls.socketFactory.createSocket() as SSLSocket
            return s.use {
                it.connect(InetSocketAddress(code.address, code.port), TIMEOUT_MS)
                it.soTimeout = TIMEOUT_MS
                it.startHandshake()
                val w = it.outputStream.bufferedWriter()
                val proof = Base64.getEncoder().encodeToString(RemotePairing.proof(code.secret, certFingerprint))
                w.write(RemotePairing.encode(RemotePairing.Request(name, proof, approvalPublic)))
                w.write("\n")
                w.flush()
                val reply = it.inputStream.bufferedReader().readLine()?.let { l -> Json.parseToJsonElement(l) as JsonObject }
                if (reply?.get("paired") != null) null else reply?.get("refused")?.jsonPrimitive?.content ?: "The desk did not answer."
            }
        }

        const val TIMEOUT_MS = 10_000
    }
}
