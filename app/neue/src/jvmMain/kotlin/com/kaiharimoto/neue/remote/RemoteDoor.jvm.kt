package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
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

    actual fun open(ai: AiState): String? {
        close()
        val lan = lanAddress() ?: return "This computer has no private network address (Wi-Fi or a cable at home) to listen on."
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
        )
        return runCatching { s.start(lan); server = s; address = lan; null }.getOrElse { "The door could not open: ${it.message}" }
    }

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

    /** This computer's first private IPv4 address on an interface that is up: the LAN, never a public one. */
    private fun lanAddress(): InetAddress? = runCatching {
        NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback && !it.isVirtual }
            .flatMap { it.inetAddresses.toList() }.firstOrNull { it is Inet4Address && RemoteServer.lan(it) }
    }.getOrNull()
}
