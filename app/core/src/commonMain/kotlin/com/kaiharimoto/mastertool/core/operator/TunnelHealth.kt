package com.kaiharimoto.mastertool.core.operator

/**
 * The tunnel's health read off `cloudflared`'s own lines (`docs/operator/REDTEAM.md` R13). It keeps a few connections to
 * Cloudflare, each said as it registers ("Registered tunnel connection connIndex=0 …") and as it drops ("Unregistered tunnel
 * connection connIndex=0", "Connection terminated … connIndex=0"). Connected means at least one is up — never only "it said
 * Connected once". A drop that names no connection changes nothing (the review of G2, G14): it said nothing of which one,
 * and counting it as all of them left a tunnel with connections up showing lost until the next registration. A whole
 * process that ends is said by its end. Pure.
 */
object TunnelHealth {
    const val REGISTERED = "Registered tunnel connection"
    val LOST = listOf("Unregistered tunnel connection", "Connection terminated")

    private val INDEX = Regex("""connIndex=(\d+)""")

    /** The connections up after [line], given [up]; null when the line says nothing about them. */
    fun next(up: Set<Int>, line: String): Set<Int>? {
        val index = INDEX.find(line)?.groupValues?.get(1)?.toIntOrNull()
        return when {
            LOST.any { it in line } -> if (index == null) null else up - index
            REGISTERED in line -> up + (index ?: 0)
            else -> null
        }
    }
}
