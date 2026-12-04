package com.kaiharimoto.mastertool.core.operator

import kotlinx.serialization.Serializable

/**
 * Claude at your desk (Phase K, `docs/phases/K.md` §2 law 1): the operator's switches, this device's alone
 * (`SyncedPrefs.DEVICE`) and the person's alone (`AiSettings.INTERNAL`). Only Settings › Claude at your desk sets them; no
 * action, Ai tool, palette command or slash command does. Absent (every build before K.1), it reads as off.
 */
@Serializable
data class OperatorPrefs(
    /** The operator's server runs on this computer. */
    val on: Boolean = false,
    /** Requests through kai's Cloudflare tunnel are let in (still with the token). Off, every one is refused. */
    val door: Boolean = false,
    /** Through the door, only Anthropic's published range for connectors ([OperatorDoor.CLAUDE_RANGE]). */
    val onlyClaude: Boolean = true,
    /** The port on 127.0.0.1. */
    val port: Int = DEFAULT_PORT,
    /** The public hostname the tunnel carries to this port, typed once: `desk.labrynth.info`. */
    val hostname: String = "",
    /**
     * Keep Neue running (K.2b, `K.md` §3½): a per-user scheduled task on Windows (no administrator) or a LaunchAgent on a Mac
     * starts the app at sign-in and again within ten minutes when it is not running. Off by default; turning it off removes
     * the registration. The person's alone, like every switch here.
     */
    val keepRunning: Boolean = false,
) {
    fun sanitised(): OperatorPrefs = copy(
        port = port.takeIf { it in MIN_PORT..65535 } ?: DEFAULT_PORT,
        hostname = OperatorDoor.host(hostname).orEmpty(),
    )

    companion object {
        const val DEFAULT_PORT = 47617
        const val MIN_PORT = 1024
    }
}
