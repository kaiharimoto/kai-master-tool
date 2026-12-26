package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.Approval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.TimeoutCancellationException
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
import java.io.IOException
import java.io.Writer
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.util.Base64
import javax.net.ssl.SSLContext

/**
 * The phone's side of the remote's line (O.3e; `O.md` §10.2): a TLS socket from [tls] (the phone's Keystore identity, pinned
 * to the desk), one JSON line a message. Its reader runs on a coroutine of its own: the desk's feed goes to [onFeed] as it
 * comes, replies and nonces to the message waiting for them. A message that grants something is signed by `sign` — the
 * approval key, after its owner's own prompt — over the nonce the desk issued last. The same code the APK runs, tested on
 * the desk against the real door.
 */
class PhoneLink private constructor(
    private val line: TlsLine,
    private val onFeed: (RemoteFeed) -> Unit,
    /** What carries the socket when it is not a plain one (the door's relay): closed with it. */
    private val carrier: Closeable? = null,
) : Closeable {
    private val reader: BufferedReader = line.tls.inputStream.bufferedReader()
    private val writer: Writer = line.tls.outputStream.bufferedWriter()
    private val scope = Background.scope("the remote's line", Dispatchers.IO)
    private val inbox = Channel<JsonObject>(Channel.UNLIMITED)
    private var nonce: String? = null

    /** The last message was sent and not answered: whether the desk did it is not known. */
    var unanswered = false
        private set

    /** How long each of the desk's answers is waited for. */
    internal var patience = TIMEOUT_MS.toLong()

    /** Told once when the line is over, and at once where it is already (B538): the desk ended it, or the network did. */
    private val over = CompletableDeferred<Unit>()

    fun whenOver(does: () -> Unit) {
        over.invokeOnCompletion { does() }
    }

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
                over.complete(Unit)
            }
        }
    }

    /** Sends [m], signed by [sign] when it grants something; the desk's reply. */
    suspend fun send(m: RemoteMessage, now: Long, sign: suspend (ByteArray) -> ByteArray): Reply {
        unanswered = false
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
        unanswered = true
        withContext(Dispatchers.IO) {
            synchronized(writer) {
                writer.write(RemoteMessages.encode(toSend))
                writer.write("\n")
                writer.flush()
            }
        }
        val reply = receive()
        // The desk issues the next nonce after each answer; what it answered stands though none comes.
        nonce = runCatching { receive() }.onFailure { if (it is CancellationException && it !is TimeoutCancellationException) throw it }
            .getOrNull()?.get("nonce")?.jsonPrimitive?.content
        unanswered = false
        return Reply(reply["ok"]?.jsonPrimitive?.content, reply["refused"]?.jsonPrimitive?.content)
    }

    private suspend fun next(): String = receive()["nonce"]?.jsonPrimitive?.content?.also { nonce = it } ?: error("The desk issued no nonce.")

    private suspend fun receive(): JsonObject = withTimeout(patience) { inbox.receiveCatching().getOrNull() } ?: error("The desk closed the connection.")

    override fun close() {
        scope.cancel()
        // The desk is told goodbye from a thread of its own, and cut where it does not hear it (B621): whoever asks, the
        // window's own thread among them, waits for nobody.
        runCatching {
            Background.thread("the remote's line closing") {
                line.leave()
                runCatching { carrier?.close() }
            }
        }.onFailure {
            line.cut()
            runCatching { carrier?.close() }
        }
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
                PhoneLink(connect(InetAddress.getLoopbackAddress().hostAddress.orEmpty(), relay.port, tls), onFeed, relay)
            } catch (e: Exception) {
                relay.close()
                throw e
            }
        }

        /** Connects to the paired desk at [address]:[port]; [tls] pins its certificate. Blocking. */
        fun open(address: String, port: Int, tls: SSLContext, onFeed: (RemoteFeed) -> Unit = {}): PhoneLink = PhoneLink(connect(address, port, tls), onFeed)

        /** A line to [address], its handshake done; one that fails is cut, never left open. */
        private fun connect(address: String, port: Int, tls: SSLContext): TlsLine = shaken(reached(address, port), address, tls)

        /** Somebody listening at [address]; nobody there is an [IOException]. */
        private fun reached(address: String, port: Int): Socket {
            val plain = Socket()
            try {
                plain.connect(InetSocketAddress(address, port), TIMEOUT_MS)
                return plain
            } catch (e: Exception) {
                runCatching { plain.close() }
                throw e
            }
        }

        private fun shaken(plain: Socket, address: String, tls: SSLContext): TlsLine {
            try {
                val line = TlsLine.over(plain, tls, address)
                // A desk that never answers the handshake is given up on; after it, silence is what a quiet desk sounds like.
                line.tls.soTimeout = TIMEOUT_MS
                line.tls.startHandshake()
                line.tls.soTimeout = 0
                return line
            } catch (e: Exception) {
                runCatching { plain.close() }
                throw e
            }
        }

        /**
         * Pairs with the desk [code] names: proves the QR was read, over this phone's own [certFingerprint], and gives the
         * approval key's public half; null when paired, else the desk's words why not, or [RemotePairing.NOT_TAKEN] where it
         * hung up, in the handshake or after it: it does that to a phone it does not know once a code is used or its time is
         * up. Nobody listening there is an [IOException]. Blocking.
         */
        fun pair(code: RemotePairing.Code, tls: SSLContext, name: String, certFingerprint: String, approvalPublic: String): String? {
            val there = reached(code.address, code.port)
            val line = try {
                shaken(there, code.address, tls)
            } catch (e: IOException) {
                return RemotePairing.NOT_TAKEN
            }
            return try {
                val it = line.tls
                it.soTimeout = TIMEOUT_MS
                val w = it.outputStream.bufferedWriter()
                val proof = Base64.getEncoder().encodeToString(RemotePairing.proof(code.secret, certFingerprint))
                w.write(RemotePairing.encode(RemotePairing.Request(name, proof, approvalPublic)))
                w.write("\n")
                w.flush()
                val reply = it.inputStream.bufferedReader().readLine()?.let { l -> Json.parseToJsonElement(l) as JsonObject }
                if (reply?.get("paired") != null) return null
                reply?.get("refused")?.jsonPrimitive?.content?.takeIf { why -> why != RemotePairing.NO_WINDOW } ?: RemotePairing.NOT_TAKEN
            } catch (e: IOException) {
                RemotePairing.NOT_TAKEN
            } finally {
                line.leave()
            }
        }

        const val TIMEOUT_MS = 10_000
    }
}
