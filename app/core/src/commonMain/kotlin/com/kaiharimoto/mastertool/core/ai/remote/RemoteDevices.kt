package com.kaiharimoto.mastertool.core.ai.remote

import com.kaiharimoto.mastertool.core.ai.web.OneLine
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * A phone paired with this desk (O.3e; `O.md` §10.2): its name, its TLS certificate's SHA-256 (the only certificate the
 * desk accepts from it) and its approval key's public half (base64), pinned at pairing. Public halves only — a private key
 * never leaves the phone's Keystore — yet the list stays on this desk: never synced, never backed up, never in the
 * diagnostics.
 */
@Serializable
data class RemoteDevice(
    val name: String,
    val fingerprint: String,
    val approvalKey: String,
    val pairedAt: Long,
    val lastSeen: Long = 0,
)

object RemoteDevices {
    /** Under `<data>/ai/`: this desk's alone. */
    const val PATH = "remote/devices.json"

    const val MOST = 10

    private val JSON = Json { ignoreUnknownKeys = true }

    /** A bare array, for good; unreadable is none. */
    fun read(text: String?): List<RemoteDevice> =
        text?.let { runCatching { JSON.decodeFromString(ListSerializer(RemoteDevice.serializer()), it) }.getOrNull() }.orEmpty()

    fun write(list: List<RemoteDevice>): String = JSON.encodeToString(ListSerializer(RemoteDevice.serializer()), list)

    /** [list] with [d] pinned, replacing one of its certificate; refused past [MOST] phones. */
    fun pin(list: List<RemoteDevice>, d: RemoteDevice): List<RemoteDevice>? {
        val others = list.filter { it.fingerprint != d.fingerprint }
        return if (others.size >= MOST) null else others + d.copy(name = d.name.trim().take(40).ifBlank { "A phone" })
    }

    /** [list] without the phone of [fingerprint]: its pin is gone, and the server closes its socket. */
    fun revoke(list: List<RemoteDevice>, fingerprint: String): List<RemoteDevice> = list.filter { it.fingerprint != fingerprint.lowercase() }

    /** The pinned phone a TLS peer's certificate [fingerprint] is, or null: an unknown or revoked one gets nothing. */
    fun of(list: List<RemoteDevice>, fingerprint: String): RemoteDevice? = list.firstOrNull { it.fingerprint == fingerprint.lowercase() }

    /** The name a phone gave itself as it is shown: one plain line, so that it can never pose as a row of its own. */
    fun shown(name: String): String = OneLine.flat(name, 40).ifBlank { "A phone" }

    /** Said at the desk as a phone is paired: whoever saw the code may have been first with it, and gives its own name. */
    fun paired(name: String): String = "A phone was paired just now: ${OneLine.quoted(shown(name))}. If it is not yours, unpair it."

    /** What the connection log says of a connection, never a key nor the name its owner gave the phone (B1040): "a paired phone: accepted", "an unknown phone: refused (why)". */
    fun logLine(device: RemoteDevice?, accepted: Boolean, why: String = ""): String =
        "Remote: ${if (device != null) "a paired phone" else "an unknown phone"}: " + (if (accepted) "accepted" else "refused") + (if (why.isNotBlank()) " ($why)" else "")
}
