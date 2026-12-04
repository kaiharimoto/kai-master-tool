package com.kaiharimoto.mastertool.core.duel.lounge

/**
 * Cloudflare's tunnel token out of whatever was pasted (Phase K): the bare token, or the install line Cloudflare shows for
 * each OS — `cloudflared.exe service install eyJ…` on Windows, `sudo cloudflared service install eyJ…` on Linux and macOS,
 * `cloudflared tunnel run --token eyJ…`, with a `.\` path, quotes or `--token=`. A token is base64url JSON, so it starts
 * `eyJ`: the last such word wins. Anything else falls back to the paste, trimmed. Pure.
 */
object TunnelToken {
    fun extract(paste: String): String {
        val words = paste.trim().split(Regex("\\s+")).map { w ->
            w.trim('"', '\'', '`').substringAfter("--token=").trim('"', '\'', '`')
        }
        words.lastOrNull { it.startsWith("eyJ") && it.length >= MIN && it.all(::tokenChar) }?.let { return it }
        return paste.trim()
    }

    private fun tokenChar(c: Char): Boolean = c.isLetterOrDigit() || c == '-' || c == '_' || c == '=' || c == '+' || c == '/'

    private const val MIN = 20
}
