package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.neue.ai.AiState

/** A phone or a tablet is the remote: it opens no door of its own. */
actual object RemoteDoor {
    actual val available: Boolean = false
    actual val open: Boolean = false
    actual fun addresses(): List<Pair<String, String>> = emptyList()
    actual fun chosen(ai: AiState): String? = null
    actual fun choose(ai: AiState, address: String) = Unit
    actual fun open(ai: AiState): String? = "The remote's door opens on a computer"
    actual fun close() = Unit
    actual fun pairingCode(): Result<String> = Result.failure(IllegalStateException("The remote's door opens on a computer"))
    actual fun windowLeft(): Long = 0
    actual fun devices(ai: AiState): List<RemoteDevice> = emptyList()
    actual fun revoke(ai: AiState, fingerprint: String) = Unit
    actual fun throughDoor(ai: AiState): Boolean = false
    actual fun setThroughDoor(ai: AiState, on: Boolean): String? = "The remote's door opens on a computer"
    actual val doorEnd: Int? = null
}
