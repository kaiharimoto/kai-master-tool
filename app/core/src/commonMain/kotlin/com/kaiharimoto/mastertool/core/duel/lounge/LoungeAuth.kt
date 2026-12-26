package com.kaiharimoto.mastertool.core.duel.lounge

import com.kaiharimoto.mastertool.core.sync.Sha256

/**
 * The Lounge's passcode (`docs/LOUNGE.md`): kai sets one and shares it; a friend's browser gives it once and is
 * given a session. What kai's computer keeps is never the passcode but PBKDF2-HMAC-SHA256 of it, salted
 * ([hash]), kept with the app's other secrets; and an address that keeps guessing is made to wait ([Lockout]).
 */
object LoungeAuth {
    const val ITERATIONS = 60_000
    private const val PREFIX = "pbkdf2-sha256"

    /** The shortest passcode the Lounge takes: it stands between the internet and kai's computer. */
    const val MIN_LENGTH = 8

    /** The code a socket is closed with when its browser is not let in (RFC 6455's policy violation). */
    const val NOT_LET_IN = 1008

    /** What a page says as it asks for a passcode that was given before. */
    const val ASKED_AGAIN = "kai's computer asks for the passcode again. If it does not fit, ask kai for the new one."

    /** What a page adds to its socket's address when it asks for the passcode again by itself ([asksAgain]). */
    const val ASKS = "asks"

    /** What a page that does not, which is one of before, is told as it is turned away: all it can do is be fetched anew. */
    const val RELOAD = "kai's computer does not know this page any more. Reload it, and type the passcode again."

    /**
     * Whether a page whose socket closed with [close] gives the passcode again: kai changed it, or the app was opened anew. The
     * door says so itself, by [status] of `/api/me`; anything else is a line that dropped, and is tried again.
     */
    fun asksAgain(close: Int, status: Int): Boolean = close == NOT_LET_IN && status == 401

    /** The bytes of a hash as [hash] keeps it: a shorter one is damaged, and one of none would let every passcode in (B100). */
    private const val HASH_BYTES = 32

    /** [passcode] kept as `pbkdf2-sha256$<iterations>$<salt hex>$<hash hex>`. */
    fun hash(passcode: String, salt: ByteArray, iterations: Int = ITERATIONS): String =
        "$PREFIX\$$iterations\$${hex(salt)}\$${hex(pbkdf2(passcode.encodeToByteArray(), salt, iterations, HASH_BYTES))}"

    /**
     * Whether [passcode] is the one [stored] was made from; every byte compared, whatever the first wrong one. Nothing is the one
     * for a [stored] that is not as [hash] writes it, whole and in plain digits.
     */
    fun verify(passcode: String, stored: String): Boolean {
        val parts = stored.split('$')
        if (parts.size != 4 || parts[0] != PREFIX) return false
        val iterations = parts[1].takeIf { n -> n.all { it in '0'..'9' } }?.toIntOrNull()?.takeIf { it in 1..10_000_000 } ?: return false
        val salt = unhex(parts[2]) ?: return false
        val want = unhex(parts[3])?.takeIf { it.size == HASH_BYTES } ?: return false
        val got = pbkdf2(passcode.encodeToByteArray(), salt, iterations, want.size)
        var diff = 0
        for (i in want.indices) diff = diff or (want[i].toInt() xor got[i].toInt())
        return diff == 0
    }

    fun hmacSha256(key: ByteArray, message: ByteArray): ByteArray {
        val block = 64
        val k = (if (key.size > block) Sha256.digest(key) else key).copyOf(block)
        val inner = ByteArray(block) { (k[it].toInt() xor 0x36).toByte() }
        val outer = ByteArray(block) { (k[it].toInt() xor 0x5c).toByte() }
        return Sha256.digest(outer + Sha256.digest(inner + message))
    }

    /** RFC 8018's PBKDF2 with HMAC-SHA256: [length] bytes from [password] and [salt]. */
    fun pbkdf2(password: ByteArray, salt: ByteArray, iterations: Int, length: Int): ByteArray {
        val out = ByteArray(length)
        var block = 1
        var at = 0
        while (at < length) {
            val index = byteArrayOf((block ushr 24).toByte(), (block ushr 16).toByte(), (block ushr 8).toByte(), block.toByte())
            var u = hmacSha256(password, salt + index)
            val t = u.copyOf()
            repeat(iterations - 1) {
                u = hmacSha256(password, u)
                for (i in t.indices) t[i] = (t[i].toInt() xor u[i].toInt()).toByte()
            }
            val n = minOf(t.size, length - at)
            t.copyInto(out, at, 0, n)
            at += n
            block++
        }
        return out
    }

    private fun hex(b: ByteArray): String = b.joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }

    private fun unhex(s: String): ByteArray? {
        if (s.length % 2 != 0 || !s.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
        val out = ByteArray(s.length / 2)
        for (i in out.indices) out[i] = s.substring(i * 2, i * 2 + 2).toIntOrNull(16)?.toByte() ?: return null
        return out
    }
}

/**
 * Wrong passcodes from one address: [FREE] tries, then a wait that doubles with each further wrong one, up to an
 * hour. A right one clears it. Pure; the server keeps one per address ([Lockouts]).
 */
data class Lockout(val failures: Int = 0, val until: Long = 0L) {
    fun waiting(now: Long): Boolean = now < until

    /** One more wrong try at [now]: [free] cost nothing, the next waits [firstWaitMs], doubling up to [maxWaitMs]. */
    fun failed(now: Long, free: Int = FREE, firstWaitMs: Long = FIRST_WAIT_MS, maxWaitMs: Long = MAX_WAIT_MS): Lockout {
        val n = failures + 1
        val wait = if (n <= free) 0L else minOf(maxWaitMs, firstWaitMs shl (n - free - 1).coerceAtMost(12))
        return Lockout(n, if (wait > 0) now + wait else 0L)
    }

    companion object {
        const val FREE = 5
        const val FIRST_WAIT_MS = 30_000L
        const val MAX_WAIT_MS = 60 * 60_000L
    }
}

/**
 * A [Lockout] for each address, kept to [cap] addresses (the red team, 2026-10): past it, the addresses no longer made
 * to wait are let go first, then those whose wait ends soonest — so a crowd of addresses never grows it without end.
 * Not thread-safe: its keeper asks it under one lock.
 */
class Lockouts(
    private val free: Int = Lockout.FREE,
    private val firstWaitMs: Long = Lockout.FIRST_WAIT_MS,
    private val maxWaitMs: Long = Lockout.MAX_WAIT_MS,
    private val cap: Int = CAP,
) {
    private val by = HashMap<String, Lockout>()

    val size: Int get() = by.size

    /** How long [address] still waits at [now]; 0 when it may try. */
    fun waitMs(address: String, now: Long): Long = by[address]?.let { (it.until - now).coerceAtLeast(0L) } ?: 0L

    /** A wrong try from [address] at [now], and the lockout it leaves. */
    fun failed(address: String, now: Long): Lockout {
        val next = (by[address] ?: Lockout()).failed(now, free, firstWaitMs, maxWaitMs)
        by[address] = next
        if (by.size > cap) trim(now)
        return next
    }

    /** A right one: [address] starts afresh. */
    fun passed(address: String) {
        by.remove(address)
    }

    private fun trim(now: Long) {
        by.entries.removeAll { !it.value.waiting(now) }
        if (by.size <= cap) return
        by.entries.sortedBy { it.value.until }.take(by.size - cap).map { it.key }.forEach { by.remove(it) }
    }

    companion object {
        /** The addresses kept at once, as the address check keeps its counts (`LoungeServer.pings`). */
        const val CAP = 4096
    }
}
