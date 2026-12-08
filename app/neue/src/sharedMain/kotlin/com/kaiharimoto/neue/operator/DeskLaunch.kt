package com.kaiharimoto.neue.operator

import java.io.File

/**
 * How the desk installs, restarts and keeps itself running (Phase K, K.2b, `K.md` §3½): the scripts are core's
 * (`Unattended`, `MacInstall`), run here once this process has gone. A phone or tablet has none of it.
 */
expect object DeskLaunch {
    /** An installed build that can install over itself with a way back: Windows' MSI, a Mac's bundle. */
    val canInstall: Boolean

    /** What a restart starts again, in words; null when this run cannot be restarted (a development run, a phone). */
    val launcher: String?

    /** Keep Neue running can be registered for this build. */
    val canKeepRunning: Boolean

    /** The installer's extension on this desk (`msi`, `dmg`). */
    val extension: String

    /**
     * Installs [installer] ([version]) over this build ([from]) once it has quit, waiting for the new one to say it is alive
     * and putting [kept] back if it does not. Quits this process a moment after it returns, so the caller's answer goes out.
     */
    fun install(installer: File, kept: File?, version: String, from: String, alive: File, log: File, server: Boolean = false): Result<Unit>

    /** Puts [kept] ([to]) back in place of [installer] ([version]), as a crash rollback; quits this process. */
    fun rollback(installer: File, kept: File, version: String, to: String, log: File, why: String): Result<Unit>

    /** Closes this process and opens the app again. */
    fun restart(): Result<Unit>

    /** Registers ([on]) or removes Keep Neue running. */
    fun keepRunning(on: Boolean): Result<Unit>

    /** Any of Keep Neue running's files is still on disk: a registration the switch no longer knows of. */
    fun keepRunningLeft(): Boolean

    /** The person quit (`<data>/operator/quit`): Keep Neue running starts nothing until the app is opened again. */
    fun quitting()

    /** This start: the quit file, if any, is let go. */
    fun started()
}
