package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.perf.ClassArchive
import com.kaiharimoto.mastertool.core.perf.ClassArchive.State
import com.kaiharimoto.mastertool.core.perf.ClassArchive.Step
import com.sun.management.HotSpotDiagnosticMXBean
import kotlinx.serialization.json.Json
import java.io.File
import java.lang.management.ManagementFactory
import java.nio.file.Files

/**
 * The class archive's care at every start (docs/PERFORMANCE.md §2.5b; [ClassArchive] decides, this does): what the JVM did
 * is read off its own flags, the folder beside the app is tidied — other versions' archives deleted, this version's when
 * the JVM could not use it, the way off put in place or taken away — and the log says "class archive: …" once.
 *
 * Only where the launcher names an archive (`-XX:SharedArchiveFile`, the Windows installer's): elsewhere it does nothing.
 * It runs on a thread of its own, off the start's path, and a failure is said and passed over: the app runs the same with
 * or without the archive. It never touches a file of the app's own: only `neue-*.jsa` and what it set aside itself.
 */
internal object ClassArchiveCare {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    /** Where [ClassArchive.Tried] is kept: a folder sync and backups never read (`InboundPath.DEVICE_FOLDERS`). */
    fun triedFile(dataDir: File) = File(File(dataDir, "updates"), "class-archive.json")

    fun atStart(dataDir: File) {
        val line = runCatching { care(dataDir) }.getOrElse { "class archive: not looked after (${it.javaClass.simpleName}: ${it.message.orEmpty().take(160)})" }
        if (line != null) DiagnosticLog.event(line)
    }

    /** The line to log, or null when no archive is configured. */
    fun care(
        dataDir: File,
        arguments: List<String> = ManagementFactory.getRuntimeMXBean().inputArguments,
        flag: (String) -> String? = ::vmOption,
        info: String = System.getProperty("java.vm.info").orEmpty(),
        offProperty: String? = System.getProperty(ClassArchive.OFF_PROPERTY),
        pid: Long = ProcessHandle.current().pid(),
    ): String? {
        val configured = arguments.lastOrNull { it.startsWith(OPTION) }?.substringAfter(OPTION)?.takeIf { it.isNotBlank() } ?: return null
        val archive = File(configured)
        val dir = archive.absoluteFile.parentFile ?: return null
        val mine = archive.name
        val seen = ClassArchive.Seen(
            configured = configured,
            sharing = info.contains("sharing"),
            autoCreate = flag("AutoCreateSharedArchive")?.toBooleanStrictOrNull(),
            writesAtExit = flag("ArchiveClassesAtExit"),
            file = archive.isFile,
            folder = archive.isDirectory,
        )
        val state = ClassArchive.state(seen)
        val off = when {
            offProperty.equals("off", ignoreCase = true) -> "-D${ClassArchive.OFF_PROPERTY}=off"
            File(dataDir, ClassArchive.OFF_FILE).exists() -> "<data>/${ClassArchive.OFF_FILE}"
            else -> null
        }
        val bytes = if (state == State.LOADED) archive.length() else null
        val did = ArrayList<String>()
        var writable: Boolean? = null
        val names = dir.list()?.toList().orEmpty()
        for (step in ClassArchive.steps(names, mine, state, off != null)) {
            when (step) {
                is Step.Delete -> did += delete(File(dir, step.name))
                is Step.TurnOff -> did += turnOff(File(dir, step.name), pid)
                is Step.TurnOn -> did += runCatching { Files.delete(File(dir, step.name).toPath()); "took the way off away" }
                    .getOrElse { "could not take the way off away (${it.javaClass.simpleName})" }
                Step.CheckWritable -> writable = writable(dir, mine, dataDir, pid)
            }
        }
        return ClassArchive.line(state, mine, bytes, off, did, writable)
    }

    private fun delete(f: File): String = runCatching {
        // a folder of the way off left by another version goes too, when it is empty, as it always is
        Files.deleteIfExists(f.toPath())
        "deleted ${f.name}"
    }.getOrElse { "could not delete ${f.name} (${it.javaClass.simpleName})" }

    /**
     * The way off: this version's archive out of the way, then a folder in its place. While this run maps the archive,
     * Windows will not delete it; it is set aside under another name instead, deleted at the next start.
     */
    private fun turnOff(f: File, pid: Long): String {
        if (f.isFile) {
            val gone = runCatching { Files.delete(f.toPath()); true }.getOrDefault(false) ||
                runCatching { Files.move(f.toPath(), File(f.parentFile, ClassArchive.asideName(f.name, pid)).toPath()); true }.getOrDefault(false)
            if (!gone) return "could not move ${f.name} out of the way while it is in use: tried again at the next start"
        }
        return runCatching { Files.createDirectory(f.toPath()); "put the way off in place" }
            .getOrElse { "could not put the way off in place (${it.javaClass.simpleName})" }
    }

    /**
     * Whether the archive's folder can be written, so the line can say the runtime's write at exit will fail. Checked once
     * an archive ([ClassArchive.Tried]): a folder found unwritable is not written to again for it.
     */
    private fun writable(dir: File, mine: String, dataDir: File, pid: Long): Boolean {
        val keep = triedFile(dataDir)
        val tried = runCatching { json.decodeFromString(ClassArchive.Tried.serializer(), keep.readText()) }.getOrDefault(ClassArchive.Tried())
        if (tried.has(mine)) return false
        val probe = File(dir, "$mine.probe-$pid")
        val ok = runCatching { Files.createFile(probe.toPath()); Files.delete(probe.toPath()); true }.getOrDefault(false)
        if (!ok) runCatching {
            keep.parentFile?.mkdirs()
            keep.writeText(json.encodeToString(ClassArchive.Tried.serializer(), tried.with(mine)))
        }
        return ok
    }

    private fun vmOption(name: String): String? = runCatching {
        ManagementFactory.getPlatformMXBean(HotSpotDiagnosticMXBean::class.java).getVMOption(name).value
    }.getOrNull()

    private const val OPTION = "-XX:SharedArchiveFile="
}
