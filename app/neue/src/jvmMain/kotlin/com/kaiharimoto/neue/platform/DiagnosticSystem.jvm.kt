package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.neue.CLOSING_MS
import com.kaiharimoto.neue.operator.DeskLaunch
import com.sun.management.GarbageCollectorMXBean
import com.sun.management.OperatingSystemMXBean
import java.awt.EventQueue
import java.lang.management.BufferPoolMXBean
import java.lang.management.ManagementFactory
import java.lang.management.MemoryType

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
     * stayed flat; these say which part grew. Last on the line, so the words before it read as they always did. The heap in
     * use after the newest collection is a cheap stand-in for the live set (§2.2j): committed heap far above it is heap G1
     * keeps, and it rising from crew to crew is what a leak looks like.
     */
    private fun jvm(): String = runCatching {
        val r = Runtime.getRuntime()
        val nonHeap = ManagementFactory.getMemoryMXBean().nonHeapMemoryUsage.committed / MB
        val direct = ManagementFactory.getPlatformMXBeans(BufferPoolMXBean::class.java).firstOrNull { it.name == "direct" }
        val threads = ManagementFactory.getThreadMXBean().threadCount
        val after = afterLastCollection()?.let { " (after the last collection $it MB)" }.orEmpty()
        " · the JVM: heap committed ${r.totalMemory() / MB} MB$after, non-heap $nonHeap MB, direct buffers ${(direct?.memoryUsed ?: 0L) / MB} MB " +
            "(${direct?.count ?: 0}), $threads threads"
    }.getOrDefault("")

    /** The heap in use right after the newest collection of any collector, in MB; null before the first. */
    private fun afterLastCollection(): Long? = runCatching {
        val heap = ManagementFactory.getMemoryPoolMXBeans().filter { it.type == MemoryType.HEAP }.map { it.name }.toSet()
        ManagementFactory.getGarbageCollectorMXBeans().filterIsInstance<GarbageCollectorMXBean>()
            .mapNotNull { it.lastGcInfo }
            .maxByOrNull { it.endTime }
            ?.let { last -> last.memoryUsageAfterGc.filterKeys { it in heap }.values.sumOf { it.used } / MB }
    }.getOrNull()

    actual fun process(): String = " · process ${ProcessHandle.current().pid()}"

    actual fun onExit(block: () -> Unit) {
        // A hook that threw would reach the crash handler, whose exit blocks for ever while the hooks run.
        Runtime.getRuntime().addShutdownHook(Background.thread("the closing line", start = false) { block() })
    }

    /**
     * Ended by the app itself, its close is over or was not due (a crash, which has an entry of its own). Ended by the system, the
     * window is asked to close as a person's quit has it close, on its own thread, which goes on while the hooks run.
     */
    actual fun ending(): String {
        LastResort.begin()
        LastResort.toldFirst()
        val close = DeskLaunch.beforeExit.takeUnless { endsItself() }
        return LastClose.app.words(CLOSING_MS + MARGIN_MS, close?.let {
            { EventQueue.invokeLater { if (!LastClose.app.isOver) runCatching { it() } } }
        })
    }

    /** Whether a thread of ours asked for the end: the system's signal goes past `Runtime.exit`, and whoever called that is still in it. */
    private fun endsItself() = Thread.getAllStackTraces().values.any { stack ->
        stack.any { it.className == "java.lang.Runtime" && it.methodName == "exit" }
    }

    /** For the thread to come to it, and for what [CLOSING_MS] does not bound. */
    private const val MARGIN_MS = 2_000L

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
