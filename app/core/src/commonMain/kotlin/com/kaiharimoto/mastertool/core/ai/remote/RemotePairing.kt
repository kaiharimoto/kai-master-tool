package com.kaiharimoto.mastertool.core.ai.remote

import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Pairing a phone with the desk (Phase O, O.3e; `docs/phases/O.md` §10.2). The person opens a window from Settings › Ai ›
 * Remote; it holds a one-time 128-bit secret for ten minutes. The phone, on mutual TLS pinned to the desk's certificate,
 * proves it read the QR by sending HMAC-SHA256(secret, its own certificate's fingerprint); the desk pins that certificate
 * only then. One phone a window; five failures — a wrong proof or a wrong certificate — close it.
 *
 * The TLS itself is the platform's (the JDK's, Android's): nothing here is a record layer or a handshake.
 */
class PairingWindow internal constructor(val secret: ByteArray, val openedAt: Long, val until: Long) {
    var failures: Int = 0
        internal set
    var used: Boolean = false
        internal set
    var closed: Boolean = false
        internal set

    /** Open now: not used, not closed by failures, not past its time. */
    fun open(now: Long): Boolean = !used && !closed && now < until

    /** Seconds left, for the countdown the person sees. */
    fun secondsLeft(now: Long): Long = if (open(now)) ((until - now + 999) / 1000) else 0
}

object RemotePairing {
    const val NO_WINDOW = "no pairing window is open"

    /** Said on the phone the desk did not pair, though it was reached: whoever saw the code may have been first with it. */
    const val NOT_TAKEN = "The desk did not take this code. Its time may be up, or another phone may have used it. On your computer, look at the " +
        "phones listed in Settings › Assistant › Runs & usage › Remote, unpair any that is not yours, then choose Pair a phone again."

    const val WINDOW_MS = 10 * 60_000L
    const val SECRET_BYTES = 16
    const val MOST_FAILURES = 5

    /** A window opened by the person at [now], its secret from [random] (the platform's secure random). */
    fun open(now: Long, random: (Int) -> ByteArray): PairingWindow {
        val secret = random(SECRET_BYTES)
        require(secret.size == SECRET_BYTES) { "the pairing secret is $SECRET_BYTES bytes" }
        return PairingWindow(secret, now, now + WINDOW_MS)
    }

    /** What the phone sends to prove it read the QR: HMAC-SHA256(secret, its certificate's fingerprint). */
    fun proof(secret: ByteArray, certFingerprint: String): ByteArray = LoungeAuth.hmacSha256(secret, certFingerprint.lowercase().encodeToByteArray())

    sealed interface Outcome {
        /** Pin [fingerprint]: the window is spent. */
        data class Paired(val fingerprint: String) : Outcome

        /** Refused, said in words for the log; [closed] when this failure closed the window. */
        data class Refused(val why: String, val closed: Boolean = false) : Outcome
    }

    /**
     * A phone's attempt in [window] at [now]: its client certificate's [certFingerprint] and its [proof]. A certificate the
     * desk already pins ([known]) never pairs again. Every failure counts; the fifth closes the window.
     */
    fun attempt(window: PairingWindow?, now: Long, certFingerprint: String, proof: ByteArray, known: Set<String> = emptySet()): Outcome {
        if (window == null || !window.open(now)) return Outcome.Refused(NO_WINDOW)
        val fp = certFingerprint.lowercase()
        val why = when {
            fp.length != 64 || !fp.all { it in '0'..'9' || it in 'a'..'f' } -> "the certificate's fingerprint is not a SHA-256"
            fp in known -> "that certificate is already paired"
            !same(proof, proof(window.secret, fp)) -> "the proof does not match the code shown on the desk"
            else -> null
        }
        if (why != null) {
            window.failures++
            if (window.failures >= MOST_FAILURES) window.closed = true
            return Outcome.Refused(why, closed = window.closed)
        }
        window.used = true
        return Outcome.Paired(fp)
    }

    /**
     * The QR's words: the desk's LAN address and port, the secret and the desk certificate's fingerprint, behind `NMTR1:`.
     * Read back by [read]; null when it is not one.
     */
    fun qr(address: String, port: Int, secret: ByteArray, deskFingerprint: String): String =
        "NMTR1:$address:$port:${hex(secret)}:${deskFingerprint.lowercase()}"

    data class Code(val address: String, val port: Int, val secret: ByteArray, val deskFingerprint: String)

    fun read(text: String): Code? {
        val p = text.trim().removePrefix("NMTR1:").takeIf { text.trim().startsWith("NMTR1:") }?.split(':') ?: return null
        if (p.size != 4) return null
        val port = p[1].toIntOrNull()?.takeIf { it in 1..65535 } ?: return null
        val secret = unhex(p[2])?.takeIf { it.size == SECRET_BYTES } ?: return null
        val fp = p[3].lowercase().takeIf { it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } } ?: return null
        return Code(p[0], port, secret, fp)
    }

    /**
     * What an unpinned phone sends in the window, and nothing else: its name, its proof (base64) and its approval key's
     * public half (base64). The certificate it is about is never in it — the desk reads that from the TLS session.
     */
    @Serializable
    data class Request(val name: String, val proof: String, val approvalKey: String)

    private val JSON = Json { ignoreUnknownKeys = true }

    fun encode(r: Request): String = JSON.encodeToString(Request.serializer(), r)

    /** A pairing request, or null: anything else an unpinned connection sends is a failure. */
    /** The longest pairing request read, in characters: past it the connection is closed. */
    const val MOST = 2_000

    fun request(text: String): Request? = if (text.length > MOST) null else runCatching { JSON.decodeFromString(Request.serializer(), text) }.getOrNull()
        ?.takeIf { it.proof.isNotBlank() && it.approvalKey.isNotBlank() }

    /** A failure that is no attempt at all (another kind of message in the window): counted, the fifth closes it. */
    fun fail(window: PairingWindow?) {
        if (window == null) return
        window.failures++
        if (window.failures >= MOST_FAILURES) window.closed = true
    }

    /** Equal in a time that does not depend on where they differ. */
    internal fun same(a: ByteArray, b: ByteArray): Boolean {
        if (a.size != b.size) return false
        var d = 0
        for (i in a.indices) d = d or (a[i].toInt() xor b[i].toInt())
        return d == 0
    }

    internal fun hex(b: ByteArray): String = b.joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }

    internal fun unhex(s: String): ByteArray? {
        if (s.length % 2 != 0 || !s.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
        return ByteArray(s.length / 2) { i -> s.substring(i * 2, i * 2 + 2).toInt(16).toByte() }
    }
}
