package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.SightNode

/** The desk's operator: [OperatorServer] on 127.0.0.1, [WindowGrab] for its picture. */
actual object OperatorPlatform {
    actual val available: Boolean = true

    actual fun start(desk: OperatorDesk, port: Int): Result<OperatorHandle> = runCatching {
        val server = OperatorServer(desk, OperatorHost(desk))
        server.start(port)
        object : OperatorHandle {
            override val port: Int = server.port
            override fun stop() = server.stop()
        }
    }

    actual fun secrets(): Collection<String> = runCatching { SecretStore.values() }.getOrDefault(emptyList())

    actual fun secret(key: String): Result<String?> = SecretStore.lookup(key)

    actual fun keep(key: String, value: String): Result<Unit> = SecretStore.putChecked(key, value)

    actual suspend fun screenshot(maxWidth: Int): Result<ByteArray> = WindowGrab.grab(maxWidth)

    actual suspend fun shot(maxWidth: Int, crop: ShotBox?): Result<Shot> = WindowGrab.shot(maxWidth, crop)

    actual suspend fun tree(): Result<SightNode> = WindowSight.tree()
}
