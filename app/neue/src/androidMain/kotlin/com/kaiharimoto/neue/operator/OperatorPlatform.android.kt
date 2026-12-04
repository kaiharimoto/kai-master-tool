package com.kaiharimoto.neue.operator

/** A phone or tablet is never an operator's desk (`K.md` §5): no server, no section in Settings. */
actual object OperatorPlatform {
    actual val available: Boolean = false
    actual fun start(desk: OperatorDesk, port: Int): Result<OperatorHandle> = Result.failure(IllegalStateException("Claude at your desk runs on a computer"))
    actual fun secrets(): Collection<String> = emptyList()
    actual fun secret(key: String): Result<String?> = Result.success(null)
    actual fun keep(key: String, value: String): Result<Unit> = Result.failure(IllegalStateException("Not on this device"))
    actual suspend fun screenshot(maxWidth: Int): Result<ByteArray> = Result.failure(IllegalStateException("Not on this device"))
}
