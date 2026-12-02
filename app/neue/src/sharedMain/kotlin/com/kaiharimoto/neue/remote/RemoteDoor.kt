package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.neue.ai.AiState

/**
 * The remote's door (O.3e; `O.md` §10.2): the desk's, and only while the person keeps it open from Settings › Ai › Remote.
 * A phone or a tablet opens none — it is the remote.
 */
expect object RemoteDoor {
    val available: Boolean

    /** Listening now. */
    val open: Boolean

    /**
     * This computer's private LAN addresses, each with its interface's name ("Wi-Fi · 192.168.1.20"): with several (Wi-Fi
     * and a cable, a VPN's private range), the person picks the one the phone shares.
     */
    fun addresses(): List<Pair<String, String>>

    /** The address the person picked, kept on this desk; null for the only one there is. */
    fun chosen(ai: AiState): String?

    fun choose(ai: AiState, address: String)

    /** Opens the door on the chosen (or only) LAN address for [ai]'s crews; the problem in words, or null. */
    fun open(ai: AiState): String?

    fun close()

    /** A pairing window for one phone: the QR's words, or the problem. */
    fun pairingCode(): Result<String>

    /** Seconds the window has left; 0 when none is open. */
    fun windowLeft(): Long

    fun devices(ai: AiState): List<RemoteDevice>

    /** Unpairs [fingerprint]'s phone, closing its connections at once. */
    fun revoke(ai: AiState, fingerprint: String)

    /**
     * Whether paired phones may also reach the desk through kai's door (2026-12, the Lounge's tunnel): the person's switch,
     * this desk's alone, off by default.
     */
    fun throughDoor(ai: AiState): Boolean

    /** Turns [throughDoor] on or off; the problem in words, or null. */
    fun setThroughDoor(ai: AiState, on: Boolean): String?

    /** The door end's port the Lounge's door relays to, while the door and [throughDoor] are open; else null. */
    val doorEnd: Int?
}
