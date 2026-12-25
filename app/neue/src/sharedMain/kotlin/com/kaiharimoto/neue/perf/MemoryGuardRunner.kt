package com.kaiharimoto.neue.perf

import com.kaiharimoto.neue.theme.GroundRest
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashFingerprint
import com.kaiharimoto.mastertool.core.perf.MemoryGuard
import com.kaiharimoto.mastertool.core.perf.MemoryGuard.Act
import com.kaiharimoto.mastertool.core.perf.MemoryRise
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.operator.DeskLaunch
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.neue.platform.CrashScene
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.DiagnosticSystem
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

/**
 * The memory guard on the desk (`docs/PERFORMANCE.md` §1; its decisions are core's [MemoryGuard]). Once a minute it reads
 * the process's memory and:
 * - over the warning, writes it down once (the log and the crash journal);
 * - over the restart line, restarts the app cleanly if nobody has used it for ten minutes and nothing runs that a
 *   restart would cut ([restartBlockers], the list `desk_restart` and `desk_update` ask too), else says so with a Restart
 *   button, at most hourly;
 * - past the ceiling (or over the restart line with the computer nearly out of commit), restarts even in use;
 * - and whichever restart it is, keeps a recovery copy of a deck with unsaved changes first (B646);
 * - and once a run, writes "rising" when memory outside the heap has grown steadily for ten minutes.
 * At most two of its restarts in six hours; past that it only says so. Nothing here asks for a frame.
 */
suspend fun NeueHolders.guardMemory() {
    val data = Platform.dataDir
    var memory = MemoryGuard.Memory(restarts = earlierRestarts(data))
    val rise = MemoryRise()
    var roseSaid = false
    restartedNote(data)?.let { withContext(Dispatchers.Main) { neue.note = it } }
    // not ambient: off the frame thread: the memory guard's reading each EVERY_MS, writing only a note
    while (true) {
        delay(EVERY_MS)
        val r = withContext(Dispatchers.IO) { DiagnosticSystem.guardReading() } ?: continue
        val limits = MemoryGuard.limits(r.physicalMb, r.commitLimitMb)
        if (rise.add(r.processMb, r.heapMb) && !roseSaid) {
            roseSaid = true
            journal(data, "memory-guard: rising", "Memory outside the heap rose ${rise.perMinute()} MB a minute for ${MemoryRise.MINUTES} minutes: now ${r.processMb} MB, heap ${r.heapMb} MB")
        }
        val now = System.currentTimeMillis()
        val busy = withContext(Dispatchers.Main) { restartBlockers() }
        val scene = MemoryGuard.Scene(idle = Ambient.sinceInputMs() >= MemoryGuard.IDLE_MS, busy = busy.isNotEmpty())
        val act = MemoryGuard.decide(r.processMb, limits, scene, memory, now, r.commitFreeMb)
        // Past the warning, Material's ground holds still until the memory is back under it (MATERIAL.md §6).
        val past = r.processMb >= limits.warnMb
        if (past != GroundRest.holding(GroundRest.Why.MEMORY)) withContext(Dispatchers.Main) { GroundRest.set(GroundRest.Why.MEMORY, past) }
        memory = MemoryGuard.after(memory, act, now)
        val gb = "%.1f GB".format(java.util.Locale.ROOT, r.processMb / 1024.0)
        when (act) {
            Act.NONE -> Unit
            Act.WARN -> journal(data, "memory-guard: high", "The app's memory is $gb (warning at ${limits.warnMb} MB, restart at ${limits.restartMb} MB)")
            Act.NOTE -> {
                DiagnosticLog.event("memory-guard: $gb, over ${limits.restartMb} MB; not restarted: ${busy.ifEmpty { listOf("in use") }.joinToString(", ")}")
                withContext(Dispatchers.Main) {
                    neue.note = Note(
                        "Neue's memory has grown to $gb. Restart it when convenient: it opens again on the deck you saved last, in the same place on the screen. The page you are on is not kept.",
                        action = "Restart",
                        lastsMs = 60_000,
                        onAction = { restartForMemory(data, gb) },
                    )
                }
            }
            Act.RESTART -> withContext(Dispatchers.Main) { restartForMemory(data, gb) }
        }
    }
}

/** Saves everything ([keepForRestart]) and starts the app again. Main thread. */
private fun NeueHolders.restartForMemory(data: File, gb: String) {
    if (DeskLaunch.launcher == null) {
        DiagnosticLog.event("memory-guard: would restart at $gb, but this run cannot start itself again")
        return
    }
    keepForRestart(data, gb)
    DeskLaunch.restart().onFailure { DiagnosticLog.event("memory-guard: the restart failed: ${DiagnosticLog.fault(it)}") }
}

/**
 * Everything saved, a copy of the deck kept where its changes are not (Auto save may have failed to write them), and what
 * happened written down. The log and the crash journal go into a file somebody may send: they never say what the deck is
 * called (B625), which is for the note alone.
 */
internal fun NeueHolders.keepForRestart(data: File, gb: String) {
    val copy = if (builder.unkept()) recoveryCopy(data) else null
    neue.flush()
    webs.flush()
    prep.flush()
    flushDuel()
    flushWorld()
    flushPresent()
    flushSeminar()
    val at = LocalDateTime.now().format(DateTimeFormatter.ofPattern("HH:mm"))
    val said = "Neue restarted itself at $at because its memory had grown to $gb, and opened again on the deck you saved last. " +
        "It is written in the crash journal." +
        (copy?.let { " " + keptAs(it.name) } ?: "")
    leaveWord(data, said)
    journal(data, "memory-guard: restarted", "Restarted at $gb" + (copy?.let { ", unsaved deck kept in the recovered folder" } ?: ""))
}

/**
 * The builder's deck as it stands, to be a `.ydkx` under `<data>/recovered/` where it cannot wait for a save: before a restart,
 * and as the app closes. Taken on the window's thread, and written on any.
 */
internal class Recovery(private val called: String, private val text: String) {
    /** The copy's file, once it is written. */
    @Volatile
    var file: File? = null
        private set

    /** Whether [last] is this very deck, copied. */
    fun isCopied(last: Recovery?) = last?.file != null && last.called == called && last.text == text

    fun write(data: File): File? = runCatching {
        val name = called.replace(Regex("[^A-Za-z0-9 _.-]"), "").ifBlank { "deck" }
        val stamp = LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss"))
        File(File(data, "recovered").apply { mkdirs() }, "$name $stamp.ydkx").apply { writeText(text) }
    }.getOrNull()?.also { file = it }
}

internal fun NeueHolders.recovery() =
    Recovery(builder.deckName, YdkCodec.write(builder.deck, createdBy = "kai's master tool", extended = builder.extendedNow()))

private fun NeueHolders.recoveryCopy(data: File): File? {
    val now = recovery()
    copied?.takeIf { now.isCopied(it) }?.let { return it.file }
    return now.write(data)?.also { copied = now }
}

/** The words the next start says, and reads the copy's name out of again to offer it. The Rust app's are the same. */
private const val KEPT_AS = "Your unsaved deck was kept as "
private const val KEPT_IN = " in the recovered folder."

internal fun keptAs(name: String) = "$KEPT_AS$name$KEPT_IN"

/** The copy [words] name: a file of the recovered folder's own, and nothing elsewhere. */
private fun copyNamed(words: String): String? =
    words.substringAfter(KEPT_AS, "").substringBefore(KEPT_IN, "").takeIf { it.endsWith(".ydkx") && '/' !in it && '\\' !in it }

/** [words] left for the next start. */
internal fun leaveWord(data: File, words: String) {
    runCatching { File(data, MARKER).apply { parentFile.mkdirs() }.writeText(words) }
}

private fun journal(data: File, key: String, words: String) {
    DiagnosticLog.event(words)
    runCatching {
        val print = CrashFingerprint.of(key)
        val (page, running) = CrashScene.read()
        CrashJournalWriter.write(
            data,
            CrashEntry(
                kind = CrashEntry.GUARD, at = System.currentTimeMillis(), version = Platform.version, system = Platform.systemLine(),
                session = DiagnosticLog.session, headline = words.take(500), fingerprint = print.key, id = print.id,
                page = page, running = running, log = DiagnosticLog.lastLines(200),
            ),
        )
    }
}

/** When the guard restarted the app in the last six hours, from the journal: the loop's count survives its own restarts. */
private fun earlierRestarts(data: File): List<Long> = runCatching {
    val id = CrashFingerprint.of("memory-guard: restarted").id
    val since = System.currentTimeMillis() - MemoryGuard.LOOP_WINDOW_MS
    CrashJournalWriter.entries(data).filter { it.kind == CrashEntry.GUARD && it.id == id && it.at >= since }.map { it.at }.sorted()
}.getOrDefault(emptyList())

/** The note the last run left for this one, taken once, with the deck it kept a copy of offered beside it. */
internal fun NeueHolders.restartedNote(data: File): Note? = runCatching {
    val f = File(data, MARKER)
    if (!f.isFile) return null
    val text = f.readText()
    f.delete()
    val copy = copyNamed(text) ?: return Note(text, lastsMs = 20_000)
    Note(text, action = "Open", lastsMs = 60_000, onAction = { openCopy(File(File(data, "recovered"), copy)) })
}.getOrNull()

/** The copy put on the builder as a deck of its own, under the name it had, with the one there kept first as for any import. */
private fun NeueHolders.openCopy(file: File) {
    val text = runCatching { file.readText() }.getOrNull()
    if (text == null) {
        neue.note = Note("${file.name} could not be read in the recovered folder.")
        return
    }
    builder.importCopy(file.nameWithoutExtension.substringBeforeLast(' ').trim(), text)
    neue.go(Page.BUILDER)
}

private const val EVERY_MS = 60_000L
private const val MARKER = "operator/guard-restart.txt"
