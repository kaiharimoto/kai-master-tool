package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.platform.DiagnosticLog
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface

/** The desk's door: [RemoteServer] on this computer's private LAN address, while the person keeps it open. */
actual object RemoteDoor {
    actual val available: Boolean = true
    actual val open: Boolean get() = server != null
    private var server: RemoteServer? = null
    private var address: InetAddress? = null

    actual fun addresses(): List<Pair<String, String>> = runCatching {
        NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback && !it.isVirtual }.flatMap { ni ->
            ni.inetAddresses.toList().filter { it is Inet4Address && RemoteServer.lan(it) }.map { a -> "${ni.displayName} · ${a.hostAddress}" to a.hostAddress }
        }
    }.getOrDefault(emptyList())

    actual fun chosen(ai: AiState): String? = ai.files.read(CHOSEN)?.trim()?.takeIf { it.isNotEmpty() }

    actual fun choose(ai: AiState, address: String) = ai.files.write(CHOSEN, address, whole = true)

    actual fun open(ai: AiState): String? {
        close()
        if (!ai.h.neue.prefs.ai.enabled) return RemoteDesk.AI_OFF
        val all = addresses()
        if (all.isEmpty()) return "This computer has no private network address (Wi-Fi or a cable at home) to listen on."
        // One address: that one. Several: the person's choice, never a guess at which one the phone shares.
        val pick = if (all.size == 1) all.single().second else chosen(ai)?.takeIf { c -> all.any { it.second == c } }
            ?: return "This computer is on several networks: choose the one your phone is on, then open the door."
        val lan = InetAddress.getByName(pick)
        val desk = RemoteDesk(ai)
        val identity = RemoteServer.identity(SecretStore::get, SecretStore::put, "Neue Master Tool")
        val s = RemoteServer(
            identity,
            loadDevices = { RemoteDevices.read(ai.files.read(RemoteDevices.PATH)) },
            saveDevices = { ai.files.write(RemoteDevices.PATH, RemoteDevices.write(it)) },
            profiles = { desk.profiles },
            apply = { d, m -> desk.apply(d, m) },
            log = { DiagnosticLog.event(it) },
            feed = { RemoteFeed.encode(desk.feed()) },
            // Whoever saw the code may have been first with it: said wherever the person is in the app by then.
            paired = { d -> ai.h.neue.note = Note(RemoteDevices.paired(d.name), "Unpair", lastsMs = 60_000) { revoke(ai, d.fingerprint) } },
        )
        return runCatching {
            s.start(lan)
            server = s
            address = lan
            if (throughDoor(ai)) s.startDoorEnd()
            null
        }.getOrElse { "The door could not open: ${it.message}" }
    }

    actual fun throughDoor(ai: AiState): Boolean = ai.files.read(THROUGH_DOOR)?.trim() == "on"

    actual fun setThroughDoor(ai: AiState, on: Boolean): String? {
        ai.files.write(THROUGH_DOOR, if (on) "on" else "off", whole = true)
        val s = server ?: return null
        // Off takes effect at once: the door end closes with the next opening of the door; on opens it now.
        if (on) return runCatching { s.startDoorEnd(); null }.getOrElse { "The door end could not open: ${it.message}" }
        return open(ai)
    }

    actual val doorEnd: Int? get() = server?.doorPort?.takeIf { it > 0 }

    actual fun close() {
        server?.close()
        server = null
    }

    actual fun pairingCode(): Result<String> = runCatching {
        val s = server ?: error("Open the door first.")
        s.openWindow(address!!)
    }

    actual fun windowLeft(): Long = server?.windowLeft() ?: 0

    actual fun devices(ai: AiState): List<RemoteDevice> = RemoteDevices.read(ai.files.read(RemoteDevices.PATH))

    actual fun revoke(ai: AiState, fingerprint: String) {
        // Open: the server removes the pin and closes the phone's sockets. Closed: the pin alone, from the list.
        server?.revoke(fingerprint) ?: ai.files.write(RemoteDevices.PATH, RemoteDevices.write(RemoteDevices.revoke(devices(ai), fingerprint)))
    }

    /** Under `ai/remote/`: this desk's alone. */
    private const val CHOSEN = "remote/interface"

    /** Under `ai/remote/`: whether phones may come through kai's door too ("on"), this desk's alone. */
    private const val THROUGH_DOOR = "remote/through-door"
}
