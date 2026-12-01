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

    /** Opens the door on this computer's LAN address for [ai]'s crews; the problem in words, or null. */
    fun open(ai: AiState): String?

    fun close()

    /** A pairing window for one phone: the QR's words, or the problem. */
    fun pairingCode(): Result<String>

    /** Seconds the window has left; 0 when none is open. */
    fun windowLeft(): Long

    fun devices(ai: AiState): List<RemoteDevice>

    /** Unpairs [fingerprint]'s phone, closing its connections at once. */
    fun revoke(ai: AiState, fingerprint: String)
}
