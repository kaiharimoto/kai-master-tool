package com.kaiharimoto.neue.operator

import java.io.File

/** A phone or tablet updates through the APK's own track and the system's installer: none of the desk's launching. */
actual object DeskLaunch {
    actual val canInstall: Boolean = false
    actual val launcher: String? = null
    actual val canKeepRunning: Boolean = false
    actual val extension: String = "apk"
    private fun no() = Result.failure<Unit>(IllegalStateException("Not on this device"))
    actual fun install(installer: File, kept: File?, version: String, from: String, alive: File, log: File, server: Boolean): Result<Unit> = no()
    actual fun rollback(installer: File, kept: File, version: String, to: String, log: File, why: String): Result<Unit> = no()
    actual fun restart(): Result<Unit> = no()
    actual fun keepRunning(on: Boolean): Result<Unit> = no()
    actual fun keepRunningLeft(): Boolean = false
    actual fun quitting() = Unit
    actual fun started() = Unit
}
