package com.kaiharimoto.mastertool.core.ai.remote

import kotlinx.serialization.Serializable
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.math.abs

/**
 * A yes from the phone, signed by its approval key (O.3e; `O.md` §10.2). The key lives in the phone's Keystore and can sign
 * only after its owner unlocked it, so a signature is the unlock as a fact. The desk checks it with the key's public half,
 * pinned at pairing, over exactly what the yes is for: the message's kind, the task or profile id, a nonce the desk issued,
 * and the time — within [SKEW_MS] of the desk's clock, the nonce single-use and alive only for [Nonces.TTL_MS].
 */
@Serializable
data class Approval(
    val nonce: String,
    val time: Long,
    /** The signature, base64. */
    val signature: String,
)

/** The platform's signature check (ECDSA P-256 with SHA-256): the desk's `java.security`, given the pinned public key. */
fun interface SignatureCheck {
    fun verify(publicKey: ByteArray, data: ByteArray, signature: ByteArray): Boolean
}

/**
 * The nonces the desk issued to each paired device: single-use, expiring, dropped when its connection ends. Not shared
 * between threads: the desk's server holds it behind its own lock.
 */
class Nonces(private val ttlMs: Long = TTL_MS) {
    private val issued = HashMap<String, MutableMap<String, Long>>()

    /** A fresh nonce for [device] at [now], from [random] (the platform's secure random). */
    @OptIn(ExperimentalEncodingApi::class)
    fun issue(device: String, now: Long, random: (Int) -> ByteArray): String {
        val n = Base64.UrlSafe.encode(random(16)).trimEnd('=')
        val mine = issued.getOrPut(device) { LinkedHashMap() }
        // Pruned on issue too, and at most [MOST] alive a connection (the review of 7e31419e): the oldest goes first.
        mine.entries.removeAll { it.value <= now }
        while (mine.size >= MOST) mine.remove(mine.keys.first())
        mine[n] = now + ttlMs
        return n
    }

    /** Whether [nonce] was issued to [device], is alive at [now], and was never used; it is used up either way. */
    fun consume(device: String, nonce: String, now: Long): Boolean {
        val mine = issued[device] ?: return false
        val until = mine.remove(nonce) ?: return false
        mine.entries.removeAll { it.value <= now }
        return now < until
    }

    /** Every nonce of [device] gone: its connection ended. */
    fun drop(device: String) {
        issued.remove(device)
    }

    /**
     * Every nonce of a phone gone, on every one of its connections ([connection]'s keys): it was revoked. A connection's own
     * end drops only its own ([drop]) — one socket closing never spends another's nonce (found by the emulator walk).
     */
    fun dropAll(phone: String) {
        issued.keys.removeAll { it == phone || it.startsWith("$phone#") }
    }

    companion object {
        /** The key a connection's nonces are kept under: the phone's fingerprint and the connection's number. */
        fun connection(phone: String, n: Long): String = "$phone#$n"

        const val TTL_MS = 5 * 60_000L

        /** The most nonces alive on one connection: one is issued after each message, so a few is plenty. */
        const val MOST = 8
    }

}

object RemoteApproval {
    /** How far the phone's clock may be from the desk's. */
    const val SKEW_MS = 2 * 60_000L

    /**
     * The bytes the approval key signs: the kind, the id, the nonce and the time, one a line. Unambiguous because no field
     * may hold a line break ([plain]): the phone refuses to sign one and the desk refuses to verify one (the review of
     * 4275cced, 3).
     */
    fun signed(kind: String, id: String, nonce: String, time: Long): ByteArray {
        require(plain(kind) && plain(id) && plain(nonce)) { "a signed field holds a line break" }
        return "NMTR1-approve\n$kind\n$id\n$nonce\n$time".encodeToByteArray()
    }

    /** No line break in [field]: what may go into a signed line. */
    fun plain(field: String): Boolean = '\n' !in field && '\r' !in field

    /**
     * Why [a] does not approve a [kind] for [id] from [device] whose approval key is [publicKey], at [now]; null when it
     * does. The nonce is used up by the check, whatever its outcome after the nonce: a replay is refused.
     */
    @OptIn(ExperimentalEncodingApi::class)
    fun refusal(a: Approval?, kind: String, id: String, device: String, publicKey: ByteArray, nonces: Nonces, now: Long, check: SignatureCheck): String? {
        if (a == null) return "a yes from the phone needs its owner's unlock: none was signed"
        if (!plain(kind) || !plain(id) || !plain(a.nonce)) return "a signed field holds a line break"
        if (abs(now - a.time) > SKEW_MS) return "its time is more than two minutes from the desk's"
        if (!nonces.consume(device, a.nonce, now)) return "its nonce was not issued for this, has been used, or has expired"
        val sig = runCatching { Base64.decode(a.signature) }.getOrNull() ?: return "its signature cannot be read"
        return if (check.verify(publicKey, signed(kind, id, a.nonce, a.time), sig)) null else "its signature is not this phone's approval of this"
    }
}
