package com.kaiharimoto.neue.lounge

import java.io.File

/**
 * The tunnel this app began, written down in [file] (this computer's alone, like all of `operator/`), so that one left by a start
 * that was ended by force is ended by the next. Only where it is proved to be that very process, by its number, its program and
 * the moment it began: somebody may run a `cloudflared` of their own.
 * On Linux that moment is reckoned from when the computer started, which moves when its clock is set right: the tunnel is then
 * not known again and is left alone, the safe way to be wrong.
 */
class LeftTunnel(private val file: File) {
    fun write(p: ProcessHandle) {
        runCatching { file.parentFile.mkdirs(); file.writeText(said(p).orEmpty()) }
    }

    /** Ends it if it is still there; whether it was. */
    fun end(): Boolean {
        val was = runCatching { file.readText() }.getOrNull()?.takeIf { it.isNotBlank() } ?: return false
        val p = was.lineSequence().first().toLongOrNull()?.let { ProcessHandle.of(it).orElse(null) } ?: return false
        return said(p) == was && p.destroy()
    }

    /** Its number, when it began and its program; null where the system does not say all three. */
    private fun said(p: ProcessHandle): String? {
        val (began, program) = p.info().let { it.startInstant().orElse(null) to it.command().orElse(null) }
        return if (began == null || program == null) null else "${p.pid()}\n$began\n$program"
    }
}
