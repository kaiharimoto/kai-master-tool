package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe

/**
 * Settings' **Test** (`K.md` §4): this computer knocks on `https://<hostname>/probe-neue-desk?n=<nonce>` — out through the
 * internet, back in through Cloudflare's tunnel — and the door answers `neue-desk:<nonce>` only to its own pending nonce,
 * only through the tunnel, and only while the door is open. No token, nothing of the desk: a knock that proves the path.
 * Its words say what is wrong. Pure.
 */
object OperatorProbe {
    const val PATH = "/probe-neue-desk"
    const val CLOSED = "door-closed"

    fun url(hostname: String, nonce: String): String? = OperatorDoor.host(hostname)?.let { "https://$it$PATH?n=$nonce" }

    fun answer(nonce: String): String = "neue-desk:$nonce"

    /** [words] of a check for the app's log, which may be sent to somebody (B1040): the person's own [hostname] is not in them. */
    fun unnamed(words: String, hostname: String): String =
        listOfNotNull(OperatorDoor.host(hostname), hostname.trim().ifEmpty { null }).distinct().fold(words) { w, at -> w.replace(at, "your hostname") }

    fun read(status: Int?, body: String?, error: String?, nonce: String, hostname: String, port: Int): LoungeProbe.Probe {
        val at = OperatorDoor.host(hostname) ?: hostname
        val route = "In Cloudflare, Networking › Tunnels › your tunnel › Routes › Add route › Published application: $at, Service URL http://localhost:$port."
        return when {
            status == null -> LoungeProbe.Probe(
                LoungeProbe.Verdict.FAIL,
                "$at did not answer (${error ?: "no answer"}). Check the hostname is in your Cloudflare zone and the tunnel runs. $route",
            )
            status == 200 && body?.trim() == answer(nonce) -> LoungeProbe.Probe(
                LoungeProbe.Verdict.OK,
                "Claude can reach this desk at https://$at/mcp. Add it in claude.ai › Customize › Connectors with the header Authorization: Bearer <token>.",
            )
            status == 403 && body?.trim() == CLOSED -> LoungeProbe.Probe(
                LoungeProbe.Verdict.WARN,
                "The tunnel reaches this desk, but its door is off: turn on Through your door.",
            )
            status == 200 -> LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Something else answered at $at, not this desk. $route")
            status == 404 -> LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Cloudflare answered, but $at points somewhere that has no desk. $route")
            status == 502 || status == 530 || status == 1033 -> LoungeProbe.Probe(
                LoungeProbe.Verdict.FAIL,
                "Cloudflare reached no tunnel for $at ($status): is cloudflared running with the token from Settings › Lounge? $route",
            )
            status in 300..399 -> LoungeProbe.Probe(LoungeProbe.Verdict.WARN, "$at sends visitors elsewhere ($status): is Cloudflare Access in front of it? Claude cannot sign in there.")
            status == 429 -> LoungeProbe.Probe(LoungeProbe.Verdict.WARN, "The desk answered, but asks this check to wait. Try again in a minute.")
            else -> LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "$at answered $status. $route")
        }
    }
}
