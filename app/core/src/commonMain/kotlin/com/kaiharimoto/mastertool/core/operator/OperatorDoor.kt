package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAddress

/**
 * Who may knock at the operator's door (`K.md` §2 law 4), decided whole before a byte of the body is read. Pure.
 *
 * - From a peer that is not this computer: refused (the server binds 127.0.0.1; this holds even if it did not).
 * - From this computer with no `CF-Connecting-IP`: **here** — the token, and [McpServerCore.originAllowed].
 * - From this computer with `CF-Connecting-IP`: **through the door** (Cloudflare's tunnel dials `localhost`). Refused while
 *   [OperatorPrefs.door] is off, refused when the header is not an address, and with [OperatorPrefs.onlyClaude] refused
 *   outside [CLAUDE_RANGE]; counted under the visitor's address, as [LoungeAddress] counts the Lounge's.
 * - Then the token, compared in constant time. **The right token is never refused by a lockout** (the review: a page's
 *   `<img>` or a stranger's wrong connector must not lock kai out); the address's lockout ([TokenLockout]) only answers a
 *   wrong one, with 429 while it waits.
 */
object OperatorDoor {
    /** Anthropic's published range for Claude's connectors (claude.com's docs). */
    const val CLAUDE_RANGE = "160.79.104.0/21"
    private val CLAUDE_BASE = byteArrayOf(160.toByte(), 79, 104.toByte(), 0)
    private const val CLAUDE_BITS = 21

    enum class Way(val word: String) { HERE("here"), TUNNEL("tunnel") }

    /** What came of a knock: [status] 0 when it may go on, else the HTTP status to answer with, and [why]. */
    data class Verdict(val status: Int, val way: Way, val address: String, val why: String? = null) {
        val open: Boolean get() = status == 0
        /** A wrong or missing token: the one refusal that counts toward the address's lockout. */
        val badToken: Boolean get() = status == 401
    }

    fun knock(
        peer: String,
        forwarded: String?,
        origin: String?,
        authorization: String?,
        token: String?,
        prefs: OperatorPrefs,
        lockedMs: (String) -> Long,
    ): Verdict {
        val own = LoungeAddress.parse(peer)
        if (own == null || !LoungeAddress.loopback(own)) {
            return Verdict(403, Way.HERE, own?.let { LoungeAddress.key(it, block = false) } ?: peer, "Only this computer and its tunnel")
        }
        val header = forwarded?.trim()?.takeIf { it.isNotEmpty() }
        val verdict = if (header != null) {
            val visitor = LoungeAddress.parse(header)
                ?: return Verdict(403, Way.TUNNEL, "?", "Not an address in CF-Connecting-IP")
            val address = LoungeAddress.key(visitor, block = true)
            when {
                !prefs.door -> return Verdict(403, Way.TUNNEL, address, "The door is closed: Settings › Claude at your desk")
                prefs.onlyClaude && !claude(visitor) -> return Verdict(403, Way.TUNNEL, address, "Only Claude's servers ($CLAUDE_RANGE)")
                // Counted by the visitor's /64 on IPv6, the block one household is given (as the Lounge counts).
                else -> Verdict(0, Way.TUNNEL, address)
            }
        } else {
            val address = LoungeAddress.key(own, block = false)
            if (!McpServerCore.originAllowed(origin)) return Verdict(403, Way.HERE, address, "A web page's Origin")
            Verdict(0, Way.HERE, address)
        }
        if (!token.isNullOrEmpty() && bearer(authorization, token)) return verdict
        val wait = lockedMs(verdict.address)
        if (wait > 0) return verdict.copy(status = 429, why = "Too many wrong tokens: wait ${(wait + 59_999) / 60_000} min")
        return verdict.copy(status = 401, why = "No token, or not this one")
    }

    /** Whether [ip] (4 bytes, or IPv4 written as IPv6) is in [CLAUDE_RANGE]. */
    fun claude(ip: ByteArray): Boolean {
        val v4 = when (ip.size) {
            4 -> ip
            16 -> if ((0 until 10).all { ip[it] == 0.toByte() } && ip[10] == 0xff.toByte() && ip[11] == 0xff.toByte()) ip.copyOfRange(12, 16) else return false
            else -> return false
        }
        return inRange(v4, CLAUDE_BASE, CLAUDE_BITS)
    }

    fun inRange(ip: ByteArray, base: ByteArray, bits: Int): Boolean {
        if (ip.size != base.size) return false
        var left = bits
        for (i in ip.indices) {
            if (left <= 0) return true
            val mask = if (left >= 8) 0xff else (0xff shl (8 - left)) and 0xff
            if ((ip[i].toInt() and mask) != (base[i].toInt() and mask)) return false
            left -= 8
        }
        return true
    }

    /** Whether [authorization] is `Bearer <token>`, compared in time that does not depend on where they differ. */
    fun bearer(authorization: String?, token: String): Boolean {
        val given = authorization?.trim()?.takeIf { it.startsWith("Bearer ", ignoreCase = true) }?.substring(7)?.trim() ?: return false
        return same(given, token)
    }

    fun same(a: String, b: String): Boolean {
        val x = a.encodeToByteArray()
        val y = b.encodeToByteArray()
        var diff = x.size xor y.size
        for (i in 0 until maxOf(x.size, y.size)) diff = diff or ((x.getOrElse(i) { 0 }.toInt()) xor (y.getOrElse(i) { 0 }.toInt()))
        return diff == 0
    }

    /** A hostname as typed ("https://desk.labrynth.info/mcp" → "desk.labrynth.info"), or null when it is not one. */
    fun host(typed: String): String? {
        val h = typed.trim().removePrefix("https://").removePrefix("http://").substringBefore('/').lowercase()
        if (h.isEmpty() || h.length > 253 || h.any { !(it.isLetterOrDigit() || it == '.' || it == '-') }) return null
        return h
    }

    /** The connector's address on claude.ai for [hostname]. */
    fun connectorUrl(hostname: String): String? = host(hostname)?.let { "https://$it/mcp" }

    fun localUrl(port: Int): String = "http://127.0.0.1:$port/mcp"

    /** The line Claude Code on this computer adds the operator with (`K.md` §1). */
    fun addCommand(port: Int, token: String): String =
        "claude mcp add --transport http neue-desk ${localUrl(port)} --header \"Authorization: Bearer $token\""
}

/**
 * Wrong tokens per address (`K.md` §2 law 4): [limit] wrong in [windowMs] and the address waits [waitMs]. Pure, not
 * thread-safe: its caller holds a lock. Bounded: past [MAX] addresses the oldest is forgotten.
 */
class TokenLockout(val limit: Int = 5, val windowMs: Long = 10 * 60_000L, val waitMs: Long = 10 * 60_000L) {
    private val wrong = LinkedHashMap<String, ArrayDeque<Long>>()
    private val until = HashMap<String, Long>()

    fun waitMs(address: String, now: Long): Long {
        val u = until[address] ?: return 0
        if (now >= u) { until.remove(address); return 0 }
        return u - now
    }

    fun failed(address: String, now: Long) {
        val q = wrong.getOrPut(address) { ArrayDeque() }
        q.addLast(now)
        while (q.isNotEmpty() && now - q.first() >= windowMs) q.removeFirst()
        if (q.size >= limit) {
            until[address] = now + waitMs
            q.clear()
        }
        while (wrong.size > MAX) wrong.remove(wrong.keys.first())
        if (until.size > MAX) until.entries.removeAll { it.value <= now }
    }

    companion object {
        const val MAX = 4096
    }
}
