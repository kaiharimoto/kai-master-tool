package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.Approval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.BufferedReader
import java.io.Closeable
import java.io.Writer
import java.net.InetSocketAddress
import java.util.Base64
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket

/**
 * The phone's side of the remote's line (O.3e; `O.md` §10.2): a TLS socket from [tls] (the phone's Keystore identity, pinned
 * to the desk), one JSON line a message. It keeps the nonce the desk issued last, and a message that grants something is
 * signed by [sign] — the approval key, after the owner's unlock — over exactly what it approves. Blocking: run it off the
 * frame thread. The same code the APK runs, tested on the desk against the real server.
 */
class PhoneLink private constructor(private val socket: SSLSocket) : Closeable {
    private val reader: BufferedReader = socket.inputStream.bufferedReader()
    private val writer: Writer = socket.outputStream.bufferedWriter()
    private var nonce: String? = null

    /** The desk's answer to one message: what it said it did, or why it refused. */
    data class Reply(val ok: String?, val refused: String?)

    /** Sends [m], signed when it grants something; the desk's reply. [sign] gets the bytes and returns the signature. */
    fun send(m: RemoteMessage, now: Long, sign: (ByteArray) -> ByteArray): Reply {
        val toSend = RemoteMessages.approves(m)?.let { (kind, id) ->
            val n = nonce ?: next()
            val a = Approval(n, now, Base64.getEncoder().encodeToString(sign(RemoteApproval.signed(kind, id, n, now))))
            when (m) {
                is RemoteMessage.Answer -> m.copy(approval = a)
                is RemoteMessage.Start -> m.copy(approval = a)
                is RemoteMessage.Review -> m.copy(approval = a)
                is RemoteMessage.Schedule -> m.copy(approval = a)
                is RemoteMessage.Stop -> m
            }
        } ?: m
        nonce = null
        line(RemoteMessages.encode(toSend))
        val reply = read() ?: error("The desk closed the connection.")
        // The desk issues the next nonce after each answer.
        nonce = read()?.get("nonce")?.jsonPrimitive?.content
        return Reply(reply["ok"]?.jsonPrimitive?.content, reply["refused"]?.jsonPrimitive?.content)
    }

    /** The nonce the desk issued as the phone connected, read before the first message. */
    private fun next(): String = read()?.get("nonce")?.jsonPrimitive?.content?.also { nonce = it } ?: error("The desk issued no nonce.")

    private fun line(text: String) {
        writer.write(text)
        writer.write("\n")
        writer.flush()
    }

    private fun read(): JsonObject? = reader.readLine()?.let { runCatching { Json.parseToJsonElement(it) as JsonObject }.getOrNull() }

    override fun close() = runCatching { socket.close() }.let { }

    companion object {
        /** Connects to the desk at [code]'s address, pinned to its certificate; waits for the first nonce. */
        fun open(code: RemotePairing.Code, tls: SSLContext): PhoneLink {
            val s = tls.socketFactory.createSocket() as SSLSocket
            s.connect(InetSocketAddress(code.address, code.port), TIMEOUT_MS)
            s.soTimeout = TIMEOUT_MS
            s.startHandshake()
            return PhoneLink(s).also { it.next() }
        }

        /**
         * Pairs with the desk [code] names: proves the QR was read, over this phone's own [certFingerprint], and gives the
         * approval key's public half; the desk's answer — null when paired, else why not.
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
