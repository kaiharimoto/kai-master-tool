package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.update.DesktopOs
import java.io.File
import com.sun.management.OperatingSystemMXBean
import java.lang.management.ManagementFactory
import java.util.concurrent.TimeUnit

/**
 * The process's own memory as the system counts it, beside the Java heap (`docs/PERFORMANCE.md` §1). Neue 1.2.18 died
 * at 52 GB of private bytes with a heap of 200 MB, and its log showed only the heap. Skia's native objects are not in
 * the heap.
 *
 * - **Windows**: private bytes (the commit charge, `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage`), which `jdk.management`
 *   reports as the committed virtual memory there, and the working set from `tasklist` (no native library needed).
 * - **Linux**: resident (`VmRSS`) and anonymous resident (`RssAnon`) from `/proc/self/status`.
 * - **macOS**: resident from `ps`. The system's committed size counts mappings never touched, so it is left out.
 *
 * Every reading may fail, and then it is left out. A minute line never waits on one more than [WAIT_S] seconds.
 */
object ProcessMemory {
    data class Reading(val privateMb: Long?, val residentMb: Long?)

    fun read(): Reading = when (Platform.os) {
        DesktopOs.WINDOWS -> Reading(committedMb(), tasklistMb())
        DesktopOs.MAC -> Reading(null, psMb())
        else -> procStatus().let { Reading(it["RssAnon"], it["VmRSS"]) }
    }

    /** The reading in words for the minute line: "private 812 MB, working set 640 MB" (empty when nothing could be read). */
    fun words(): String {
        val r = runCatching { read() }.getOrNull() ?: return ""
        val parts = buildList {
            when (Platform.os) {
                DesktopOs.WINDOWS -> {
                    r.privateMb?.let { add("private $it MB") }
                    r.residentMb?.let { add("working set $it MB") }
                }
                DesktopOs.MAC -> r.residentMb?.let { add("resident $it MB") }
                else -> {
                    r.residentMb?.let { add("resident $it MB") }
                    r.privateMb?.let { add("anonymous $it MB") }
                }
            }
        }
        return parts.joinToString(", ")
    }

    private fun committedMb(): Long? = runCatching {
        val os = ManagementFactory.getOperatingSystemMXBean() as OperatingSystemMXBean
        os.committedVirtualMemorySize.takeIf { it > 0 }?.let { it / MB }
    }.getOrNull()

    /** `tasklist`'s "Mem Usage" for this process, the working set, in MB. */
    private fun tasklistMb(): Long? = runCatching {
        val pid = ProcessHandle.current().pid()
        val out = run("tasklist", "/FI", "PID eq $pid", "/FO", "CSV", "/NH") ?: return null
        // "javaw.exe","15180","Console","1","6,383,104 K" — the last field, digits only, in kilobytes
        val field = out.lineSequence().firstOrNull { it.contains("\"$pid\"") }?.split("\",\"")?.lastOrNull() ?: return null
        field.filter { it.isDigit() }.toLongOrNull()?.let { it / 1024 }
    }.getOrNull()

    private fun psMb(): Long? = runCatching {
        run("ps", "-o", "rss=", "-p", ProcessHandle.current().pid().toString())?.trim()?.toLongOrNull()?.let { it / 1024 }
    }.getOrNull()

    private fun procStatus(): Map<String, Long> = runCatching {
        File("/proc/self/status").readLines().mapNotNull { line ->
            val (k, v) = line.split(':', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
            v.trim().removeSuffix("kB").trim().toLongOrNull()?.let { k to it / 1024 }
        }.toMap()
    }.getOrDefault(emptyMap())

    private fun run(vararg command: String): String? {
        // Its answer is a line or two, well inside the pipe's buffer, so it is read once the process has ended.
        val p = ProcessBuilder(*command).redirectErrorStream(true).start()
        if (!p.waitFor(WAIT_S, TimeUnit.SECONDS)) {
            p.destroyForcibly()
            return null
        }
        return p.inputStream.bufferedReader().use { it.readText() }
    }

    private const val MB = 1024L * 1024L
    private const val WAIT_S = 5L
}
