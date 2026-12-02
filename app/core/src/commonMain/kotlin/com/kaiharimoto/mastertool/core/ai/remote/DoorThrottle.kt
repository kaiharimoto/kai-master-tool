package com.kaiharimoto.mastertool.core.ai.remote

/**
 * The remote through kai's door (`O.md` §10.2 point 5, 2026-12): how many phones' connections the Lounge's door lets through to
 * the desk, throttled as the Lounge's passcode is ([com.kaiharimoto.mastertool.core.duel.lounge.LoungeGate]): at most
 * [perAddress] new connections a minute from one address, [total] a minute from every address together, [open] at once, and
 * [openPerAddress] at once from one address (the red team on 680dbe9c: counted open, not only new, so one address cannot hold
 * every place). [open] is twice the desk's door-end places (the re-check of f3caf14a), so the desk's own giving way — the oldest
 * unproved connection to a newcomer — is what a crowd meets, never a gate already shut. Pure and not thread-safe: its caller
 * holds a lock.
 */
class DoorThrottle(val perAddress: Int = 10, val total: Int = 30, val open: Int = 8, val openPerAddress: Int = 2) {
    private val byAddress = HashMap<String, ArrayDeque<Long>>()
    private val all = ArrayDeque<Long>()
    private val liveBy = HashMap<String, Int>()
    private var live = 0

    /** Why a new connection from [who] at [now] is refused, or null when it is let through (then [release] it when it ends). */
    fun admit(who: String, now: Long): String? {
        prune(now)
        if (live >= open) return "too many connections at once"
        if ((liveBy[who] ?: 0) >= openPerAddress) return "too many connections at once from this address"
        if (all.size >= total) return "too many connections this minute"
        val mine = byAddress.getOrPut(who) { ArrayDeque() }
        if (mine.size >= perAddress) return "too many connections from this address this minute"
        mine.addLast(now)
        all.addLast(now)
        live++
        liveBy[who] = (liveBy[who] ?: 0) + 1
        return null
    }

    /** A connection from [who] let through has ended. */
    fun release(who: String) {
        if (live > 0) live--
        val n = (liveBy[who] ?: 0) - 1
        if (n > 0) liveBy[who] = n else liveBy.remove(who)
    }

    private fun prune(now: Long) {
        while (all.isNotEmpty() && now - all.first() >= MINUTE) all.removeFirst()
        val it = byAddress.entries.iterator()
        while (it.hasNext()) {
            val q = it.next().value
            while (q.isNotEmpty() && now - q.first() >= MINUTE) q.removeFirst()
            if (q.isEmpty()) it.remove()
        }
    }

    companion object {
        const val MINUTE = 60_000L

        /** The path the Lounge's door gives the remote: never the Lounge's own, never behind its passcode. */
        const val PATH = "/remote"

        /** The remote's address through a door at [address] (the Lounge's, as kai set it): "wss://labrynth.info/remote". */
        fun url(address: String): String? {
            val host = address.trim().removePrefix("https://").removePrefix("http://").trimEnd('/')
            if (host.isBlank() || host.any { it.isWhitespace() || it == '/' || it == '@' }) return null
            return "wss://$host$PATH"
        }
    }
}
