package com.kaiharimoto.mastertool.core.ai.web

import io.ktor.client.HttpClient
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.get
import io.ktor.client.statement.HttpResponse
import io.ktor.http.HttpHeaders

/**
 * Which addresses `web_fetch` may read: public https pages, and nothing on the person's own
 * computer or network. A model told by a page to "fetch http://192.168.1.1/admin" would
 * otherwise read the router, and a CLI's `localhost` server, and say what it found.
 *
 * Pure string and number reading, no DNS, so it works the same everywhere and in a test:
 * - https only;
 * - no name or password before the host (`https://evil@127.0.0.1`), no backslash, no
 *   percent-escape and nothing but plain ASCII in the host — parsers disagree on those, and a
 *   full-width `１２７.０.０.１` becomes `127.0.0.1` on its way to the network;
 * - not `localhost` or a name only a home or office network answers (`.local`, `.lan`,
 *   `.internal`, `.home.arpa`, `.localdomain`);
 * - no private, loopback, link-local, shared, multicast or reserved IPv4 address, in any of
 *   the forms a resolver accepts (`2130706433`, `0x7f.1`, `0177.0.0.1`), and no address in numbers but one written plainly;
 * - an IPv6 address only where public pages are given one (`2000::/3`, less the blocks set
 *   aside inside it), and none that carries a refused IPv4 address (`::ffff:127.0.0.1`).
 *
 * What a string cannot see is where a name leads. Whatever opens the connection asks
 * [addressRefused] of the very address it is about to open, however that was written, and opens no refused one.
 */
object UrlGuard {
    /** Why [url] may not be read, in plain words, or null when it may. */
    fun refusal(url: String): String? {
        val u = url.trim()
        if (!u.startsWith("https://", ignoreCase = true)) return "Only https pages: “$u”."
        val rest = u.substring("https://".length)
        val authority = rest.substringBefore('/').substringBefore('?').substringBefore('#')
        if ('\\' in authority) return "A backslash in the address's host is refused: “$u”."
        if ('@' in authority) return "An address with a name or password before its host is refused: “$u”."
        if (authority.any { it.isWhitespace() || it.isISOControl() }) return "That address has spaces in its host: “$u”."
        val host: String
        if (authority.startsWith("[")) {
            val end = authority.indexOf(']')
            if (end < 0) return "That address's host is not readable: “$u”."
            host = authority.substring(1, end)
            val after = authority.substring(end + 1)
            if (after.isNotEmpty() && !(after.startsWith(":") && after.drop(1).all { it in '0'..'9' })) return "That address's port is not readable: “$u”."
            return ipv6Refusal(host, u)
        }
        host = authority.substringBefore(':')
        val port = authority.substringAfter(':', "")
        if (':' in authority && (port.isEmpty() || !port.all { it in '0'..'9' })) return "That address's port is not readable: “$u”."
        if (host.isEmpty()) return "That address has no host: “$u”."
        if (host.any { it.code > 0x7E }) return "Write the address's host in plain letters (its xn-- form): “$u”."
        if ('%' in host) return "A percent-escape in the address's host is refused: “$u”."
        val name = host.lowercase().trimEnd('.')
        if (name.isEmpty()) return "That address has no host: “$u”."
        if (name == "localhost" || LOCAL_SUFFIXES.any { name.endsWith(it) }) return local(u)
        // A label in the xn-- form that ends in a hyphen codes no letter, and no page has one.
        if (name.split('.').any { it.startsWith("xn--") && it.endsWith("-") }) return "That address's host is not a readable name: “$u”."
        // A host whose last label is a number is an IPv4 address to every resolver, in whatever spelling.
        val last = name.substringAfterLast('.')
        if (last.isNotEmpty() && (last.all { it in '0'..'9' } || (last.startsWith("0x") && last.drop(2).all { it in HEX }))) {
            val v4 = ipv4(name) ?: return "That address's host is not a readable number: “$u”."
            if (v4Refused(v4)) return local(u)
            // Programs differ on every other spelling (is 010 eight or ten?): only the one they agree on is read.
            return if (host == plain(v4)) null else "Write the numbers of the address's host plainly, as in 8.8.8.8: “$u”."
        }
        return null
    }

    /**
     * A GET of [url] that follows at most [maxHops] redirects by hand, checking each place it is
     * sent with [refusal] first — so a public page cannot bounce the request onto the network.
     * [client] must not follow redirects itself (`followRedirects = false`).
     */
    suspend fun get(
        client: HttpClient,
        url: String,
        maxHops: Int = 5,
        block: HttpRequestBuilder.() -> Unit = {},
    ): Result<HttpResponse> = runCatching {
        var at = url
        repeat(maxHops + 1) {
            refusal(at)?.let { error(it) }
            val r = client.get(at, block)
            val location = r.headers[HttpHeaders.Location]
            if (r.status.value !in 300..399 || location.isNullOrBlank()) return@runCatching r
            at = resolved(at, location)
        }
        error("Too many redirects from “$url”.")
    }

    /**
     * Where a page at [at] sends its reader with [location], as RFC 3986 (5.2) resolves it: the query and the fragment are
     * the new address's own, or none. Only one that names no path and no query is the same page, its query with it.
     */
    internal fun resolved(at: String, location: String): String {
        val to = location.trim()
        if (SCHEME.containsMatchIn(to)) return to
        val base = at.trim().substringBefore('#')
        val scheme = base.substringBefore("://", "https")
        if (to.startsWith("//")) return "$scheme:$to"
        val rest = base.substringAfter("://")
        val authority = rest.takeWhile { it != '/' && it != '?' }
        val path = rest.drop(authority.length).substringBefore('?')
        val site = "$scheme://$authority"
        if (to.isEmpty() || to.startsWith("#")) return base + to
        if (to.startsWith("?")) return site + path.ifEmpty { "/" } + to
        val own = to.takeWhile { it != '?' && it != '#' }
        val whole = if (own.startsWith("/")) own else path.substringBeforeLast('/', "") + "/" + own
        return site + straight(whole) + to.drop(own.length)
    }

    private val SCHEME = Regex("^[A-Za-z][A-Za-z0-9+.-]*:")

    /** [path], which begins with `/`, with its `.` and `..` taken as the steps they are. */
    private fun straight(path: String): String {
        val steps = path.drop(1).split('/')
        val out = mutableListOf<String>()
        for (s in steps) when (s) { "." -> Unit; ".." -> out.removeLastOrNull(); else -> out += s }
        if (steps.last() == "." || steps.last() == "..") out += ""
        return "/" + out.joinToString("/")
    }

    private fun local(u: String) = "That address is on this computer or its own network, which Ai may not read: “$u”."

    private val LOCAL_SUFFIXES = listOf(".localhost", ".local", ".internal", ".lan", ".home.arpa", ".localdomain")
    private const val HEX = "0123456789abcdef"

    /**
     * [host] as an IPv4 address the way `inet_aton` reads it — one to four parts, each decimal,
     * `0x` hex or `0`-led octal, the last filling the bytes left — or null when it is not one.
     */
    internal fun ipv4(host: String): Long? {
        val parts = host.split('.')
        if (parts.size !in 1..4 || parts.any { it.isEmpty() }) return null
        val values = parts.map { part(it) ?: return null }
        val head = values.dropLast(1)
        if (head.any { it > 255 }) return null
        val tail = values.last()
        if (tail >= 1L shl (8 * (5 - values.size))) return null
        return head.foldIndexed(tail) { i, acc, v -> acc or (v shl (8 * (3 - i))) }
    }

    private fun part(p: String): Long? {
        val (digits, radix) = when {
            p.startsWith("0x") -> p.drop(2) to 16
            p.length > 1 && p.startsWith("0") -> p.drop(1) to 8
            else -> p to 10
        }
        if (digits.isEmpty()) return if (radix == 16) 0 else null
        if (digits.length > 12) return null
        return digits.toLongOrNull(radix)?.takeIf { it <= 0xFFFFFFFFL }
    }

    private val BENCHMARKING = 0xC6120000L to 15

    /** The IPv4 blocks no web page lives in, as (first address, prefix length). */
    private val REFUSED_V4 = listOf(
        0x00000000L to 8, // "this network"
        0x0A000000L to 8, // private
        0x64400000L to 10, // shared (carrier-grade NAT)
        0x7F000000L to 8, // loopback
        0xA9FE0000L to 16, // link-local, and the cloud's metadata service
        0xAC100000L to 12, // private
        0xC0000000L to 24, // IETF protocol assignments
        0xC0000200L to 24, // documentation
        0xC0586300L to 24, // the old 6to4 relays
        0xC0A80000L to 16, // private
        BENCHMARKING,
        0xC6336400L to 24, // documentation
        0xCB007100L to 24, // documentation
        0xE0000000L to 3, // multicast, reserved and broadcast: 224.0.0.0 and up
    )

    private fun within(a: Long, block: Pair<Long, Int>): Boolean = (a ushr (32 - block.second)) == (block.first ushr (32 - block.second))

    private fun v4Refused(a: Long): Boolean = REFUSED_V4.any { within(a, it) }

    /**
     * Whether a name that was looked up to these [bytes] (four or sixteen, first byte first) may not be connected to. The
     * benchmarking block is let through here alone: some VPN and proxy programs answer every name with an address of it
     * and carry the connection themselves, and nothing on a home network has one.
     */
    fun addressRefused(bytes: ByteArray): Boolean {
        val b = bytes.map { it.toInt() and 0xFF }
        return when (b.size) {
            4 -> b.fold(0L) { all, one -> (all shl 8) or one.toLong() }.let { v4Refused(it) && !within(it, BENCHMARKING) }
            16 -> v6Refused(b.chunked(2) { (high, low) -> (high shl 8) or low })
            else -> true
        }
    }

    private fun plain(a: Long): String = listOf(24, 16, 8, 0).joinToString(".") { (a shr it and 0xFF).toString() }

    private fun ipv6Refusal(host: String, u: String): String? {
        if ('%' in host) return "An IPv6 address with a zone is refused: “$u”."
        val g = ipv6(host.lowercase()) ?: return "That address's IPv6 host is not readable: “$u”."
        return if (v6Refused(g)) local(u) else null
    }

    /** Whether the address of these eight groups is one no public page has, or carries a refused IPv4 one. */
    private fun v6Refused(g: List<Int>): Boolean {
        val last = v4Refused((g[6].toLong() shl 16) or g[7].toLong())
        return when {
            // An IPv4 address inside: mapped (::ffff:a.b.c.d), compatible (::a.b.c.d, and :: and ::1 with it), NAT64 (64:ff9b::a.b.c.d).
            g.take(5).all { it == 0 } && (g[5] == 0xFFFF || g[5] == 0) -> last
            g[0] == 0x64 && g[1] == 0xFF9B && g.subList(2, 6).all { it == 0 } -> last
            // Every other public address is in 2000::/3: the rest is a network's own, multicast, or set aside.
            (g[0] and 0xE000) != 0x2000 -> true
            g[0] == 0x2001 && g[1] < 0x200 -> true // 2001::/23, protocols' own: Teredo and its like
            g[0] == 0x2001 && g[1] == 0xDB8 -> true // documentation
            g[0] == 0x3FFF && g[1] < 0x1000 -> true // 3fff::/20, documentation
            // 6to4 (2002:a.b.c.d::/48) carries one in its second and third groups.
            g[0] == 0x2002 -> v4Refused((g[1].toLong() shl 16) or g[2].toLong()) || (tunnelled(g) && last)
            else -> tunnelled(g) && last
        }
    }

    /** ISATAP: an address whose second half is `0:5efe:a.b.c.d`, or `200:5efe:a.b.c.d`. */
    private fun tunnelled(g: List<Int>): Boolean = (g[4] and 0xFDFF) == 0 && g[5] == 0x5EFE

    /** [host] as eight 16-bit groups, with `::` and a dotted IPv4 tail, or null when it is not an IPv6 address. */
    internal fun ipv6(host: String): List<Int>? {
        if (host.isEmpty() || host.count { it == ':' } < 2) return null
        if (host.indexOf("::") != host.lastIndexOf("::") || ":::" in host) return null
        fun groups(s: String): List<Int>? {
            if (s.isEmpty()) return emptyList()
            val pieces = s.split(':')
            val out = mutableListOf<Int>()
            pieces.forEachIndexed { i, p ->
                if (i == pieces.lastIndex && '.' in p) {
                    // A dotted IPv4 tail, strictly four decimal parts: two groups.
                    val bytes = p.split('.')
                    if (bytes.size != 4 || bytes.any { b -> b.isEmpty() || b.length > 3 || !b.all { it in '0'..'9' } || (b.length > 1 && b[0] == '0') || b.toInt() > 255 }) return null
                    val v = bytes.map { it.toInt() }
                    out += (v[0] shl 8) or v[1]
                    out += (v[2] shl 8) or v[3]
                } else {
                    if (p.isEmpty() || p.length > 4 || !p.all { it in HEX }) return null
                    out += p.toInt(16)
                }
            }
            return out
        }
        val double = host.indexOf("::")
        val all = if (double >= 0) {
            val head = groups(host.substring(0, double)) ?: return null
            val tail = groups(host.substring(double + 2)) ?: return null
            if (head.size + tail.size > 7) return null
            head + List(8 - head.size - tail.size) { 0 } + tail
        } else {
            groups(host) ?: return null
        }
        return all.takeIf { it.size == 8 }
    }
}
