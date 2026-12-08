package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.sun.management.OperatingSystemMXBean
import java.lang.management.BufferPoolMXBean
import java.lang.management.ManagementFactory

internal actual object DiagnosticSystem {
    private const val MB = 1024 * 1024

    actual fun memory(): String {
        val r = Runtime.getRuntime()
        val heap = "heap ${(r.totalMemory() - r.freeMemory()) / MB} of ${r.maxMemory() / MB} MB"
        val free = runCatching {
            val os = ManagementFactory.getOperatingSystemMXBean() as OperatingSystemMXBean
            ", the computer ${os.freeMemorySize / MB} MB free of ${os.totalMemorySize / MB}"
        }.getOrDefault("")
        // The process as the system counts it, the frames drawn and what draws them (docs/PERFORMANCE.md §1): a native
        // leak is outside the heap, and a window drawing at rest shows here.
        val process = ProcessMemory.words().takeIf { it.isNotEmpty() }?.let { " · process $it" }.orEmpty()
        val frames = WindowFrames.api()?.let { api -> " · ${WindowFrames.lastMinute()} frames in the last minute, $api" }.orEmpty()
        return heap + free + process + frames + jvm()
    }

    /**
     * What the JVM holds beside the heap in use (docs/PERFORMANCE.md §2.2d): the heap it has committed (what the system
     * counts, and what G1 grows in a burst and keeps), the rest it has committed (classes, compiled code, its own threads'
     * bookkeeping), direct buffers, and its threads. Private bytes rose 70–90 MB with each crew on kai's PC while the heap in use
     * stayed flat; these say which part grew. Last on the line, so the words before it read as they always did.
     */
    private fun jvm(): String = runCatching {
        val r = Runtime.getRuntime()
        val nonHeap = ManagementFactory.getMemoryMXBean().nonHeapMemoryUsage.committed / MB
        val direct = ManagementFactory.getPlatformMXBeans(BufferPoolMXBean::class.java).firstOrNull { it.name == "direct" }
        val threads = ManagementFactory.getThreadMXBean().threadCount
        " · the JVM: heap committed ${r.totalMemory() / MB} MB, non-heap $nonHeap MB, direct buffers ${(direct?.memoryUsed ?: 0L) / MB} MB " +
            "(${direct?.count ?: 0}), $threads threads"
    }.getOrDefault("")

    actual fun process(): String = " · process ${ProcessHandle.current().pid()}"

    actual fun onExit(block: () -> Unit) {
        // A hook that threw would reach the crash handler, whose exit blocks for ever while the hooks run.
        Runtime.getRuntime().addShutdownHook(Background.thread("the closing line", start = false) { block() })
    }

    actual fun guardReading(): GuardReading? = runCatching {
        val process = ProcessMemory.read().let { it.privateMb ?: it.residentMb } ?: return null
        val r = Runtime.getRuntime()
        val os = ManagementFactory.getOperatingSystemMXBean() as OperatingSystemMXBean
        // On Windows the "swap space" of the bean is the commit limit and what is left of it (pagefile and RAM together).
        val windows = Platform.os == com.kaiharimoto.mastertool.core.update.DesktopOs.WINDOWS
        GuardReading(
            processMb = process,
            heapMb = (r.totalMemory() - r.freeMemory()) / MB,
            physicalMb = os.totalMemorySize / MB,
            commitLimitMb = if (windows) os.totalSwapSpaceSize / MB else null,
            commitFreeMb = if (windows) os.freeSwapSpaceSize / MB else null,
        )
    }.getOrNull()
}
