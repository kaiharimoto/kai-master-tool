package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.mastertool.core.crash.CrashFingerprint
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.files.KeyScrub
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.TreeMap
import java.util.concurrent.ConcurrentHashMap

/**
 * What the app was doing, written down as it goes (1.1.60, kai: "I left the study on and when I came back the program was
 * closed" — no `crash.txt`, no `hs_err`): `<data>/logs/neue.log`, a line a moment. A crash the app catches writes
 * `crash.txt` as before; this is for the end it cannot catch — the system ending the process for memory, a restart for
 * updates, a crash inside native code. Each launch says where such a crash's own log would go, every minute says how
 * much memory is in use and what is going on ([note] — a course study's step, a video being transcribed), and a clean
 * close says so. A log that stops with no "closed" after it was ended from outside; its last minutes say what was
 * running and how much memory it had.
 *
 * Plain text, the app's own words, never a deck, a key or anything a page said: it is written to be sent.
 */
object DiagnosticLog {
    /** The log, beside `crash.txt`; the one before it is kept as `neue.1.log`. */
    val file: File get() = File(Platform.dataDir, "logs/neue.log")

    /** A file past this is put aside for a new one. */
    private const val LIMIT = 2L * 1024 * 1024

    /** How often the memory and what is going on are written down. */
    private const val EVERY_MS = 60_000L

    /** How far an error's causes are followed: a chain can lead back to itself. */
    private const val CAUSES = 12

    private val stamp = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss")
    private val doing = ConcurrentHashMap<String, String>()
    @Volatile private var begun = false

    /** When [started] ran: the first thing the app does (docs/PERFORMANCE.md §2, how long opening takes). */
    @Volatile private var begunNanos = 0L

    /** Milliseconds since the log began this launch ([started]), or -1 before it has. */
    fun sinceStartedMs(): Long = if (begunNanos == 0L) -1L else (System.nanoTime() - begunNanos) / 1_000_000L

    /** The run before this one as its log told it, read before this launch wrote a line (Phase K, the crash journal). */
    @Volatile var previous: CrashJournal.LastRun? = null
        private set

    /** This launch's "started" time, as its line has it: a crash's entry names the launch it ended. */
    @Volatile var session: String = ""
        private set

    /**
     * The app started: where things are, then a line a minute until it ends, and "closed" when it ends as a program
     * should (a window closed, a quit, an update, the system asking it to stop).
     */
    @Synchronized
    fun started() {
        if (begun) return
        begun = true
        begunNanos = System.nanoTime()
        previous = runCatching {
            val text = file.takeIf { it.isFile }?.readText().orEmpty()
            CrashJournal.lastRun(text) ?: File(file.parentFile, "neue.1.log").takeIf { it.isFile }?.let { CrashJournal.lastRun(it.readText()) }
        }.getOrNull()
        // One instant for the session and its "started" line, so a crash's entry names the very line the next launch reads.
        val at = LocalDateTime.now()
        session = at.format(stamp)
        watchBackground()
        val tmp = System.getProperty("java.io.tmpdir").orEmpty()
        val cwd = System.getProperty("user.dir").orEmpty()
        write("started · ${Platform.systemLine()}${DiagnosticSystem.process()} · memory ${DiagnosticSystem.memory()}", at)
        // Where the Java runtime writes its own report of a crash inside native code (an hs_err_pid file).
        write("a native crash's report (hs_err_pid<number>.log) goes to $cwd, else $tmp")
        // The hours this version runs here (AUTONOMY §4.4): what a release's crash and cost rates are read against.
        runCatching { RunHoursKeeper.launched() }
        DiagnosticSystem.onExit {
            write("${DiagnosticSystem.ending()} · memory ${DiagnosticSystem.memory()}")
            runCatching { RunHoursKeeper.closing() }
        }
        Background.thread("the diagnostic log") {
            while (true) {
                Thread.sleep(EVERY_MS)
                // A minute that cannot be written down is passed over; the next is tried.
                runCatching {
                    val now = doingNow().joinToString(" · ")
                    write("memory ${DiagnosticSystem.memory()}" + if (now.isNotBlank()) " · $now" else "")
                }
                runCatching { RunHoursKeeper.minute() }
            }
        }
    }

    /**
     * Work in the background that failed is written here (Phase H, H.1): the scope's name, what it threw and where — the
     * app carries on, since every app-lifetime scope is `Background.scope`. Safe to call more than once.
     */
    fun watchBackground() {
        Background.clock = System::currentTimeMillis
        Background.report = { where, e ->
            event("failed in the background · $where · ${fault(e)}")
        }
    }

    /**
     * [e] as it is written down here (B626): its kind, its root cause's, and where it was thrown in the app's own code, to find it
     * by. Never its words: they can quote what the person typed or a file's, and this file goes into the diagnostics. Read off the
     * trace's frames, not off its text, which holds the words too. Where [e] has no frame of ours, its root cause's are said.
     */
    fun fault(e: Throwable): String {
        val chain = generateSequence(e) { it.cause }.take(CAUSES).toList()
        val root = chain.last()
        fun ours(t: Throwable) = t.stackTrace.filter { it.className.startsWith(CrashFingerprint.OURS) }.take(CrashFingerprint.FRAMES)
        fun kind(t: Throwable) = t::class.java.name.substringAfterLast('.')
        val at = ours(e).ifEmpty { ours(root) }.joinToString(" > ") { "${it.className.removePrefix(CrashFingerprint.OURS)}.${it.methodName}:${it.lineNumber}" }
        return kind(e) + (if (root !== e) " (${kind(root)})" else "") + (if (at.isEmpty()) "" else " at $at")
    }

    /** What [what] is doing now, in the minute's line; null when it is done. */
    fun note(what: String, line: String?) {
        if (line.isNullOrBlank()) doing.remove(what) else doing[what] = KeyScrub.line(line, 200)
    }

    /** What is going on, as the minute's line would say it. */
    fun doingNow(): List<String> = TreeMap(doing).map { (k, v) -> "$k: $v" }

    /** The log's last [n] lines, read without throwing. */
    fun lastLines(n: Int): List<String> = runCatching { file.readLines().takeLast(n) }.getOrDefault(emptyList())

    /** One thing that happened, now. */
    fun event(text: String) = write(KeyScrub.line(text, 600))

    @Synchronized
    private fun write(line: String, at: LocalDateTime = LocalDateTime.now()) {
        runCatching {
            val f = file
            f.parentFile?.mkdirs()
            if (f.length() > LIMIT) {
                val old = File(f.parentFile, "neue.1.log")
                old.delete()
                f.renameTo(old)
            }
            f.appendText("${at.format(stamp)}  $line\n")
        }
    }
}

/** What only the platform can say for [DiagnosticLog]: its memory, the process, and a word when the program ends. */
internal expect object DiagnosticSystem {
    /** The heap in use of its most, and the computer's free memory where the system says. */
    fun memory(): String

    /** " · process N", or nothing. */
    fun process(): String

    /** [block] run as the program ends as a program should. */
    fun onExit(block: () -> Unit)

    /** How the log's last line begins, asked in [onExit]: "closed", or what was cut short ([LastClose]). */
    fun ending(): String

    /**
     * The memory guard's readings (`docs/PERFORMANCE.md` §1), or null where the platform cannot say (Android, which ends
     * an app for memory itself): the process's own memory as the system counts it, the heap, the computer's memory and
     * what it can still commit.
     */
    fun guardReading(): GuardReading?
}

/** One minute's reading for the memory guard, in MB. [commitLimitMb] and [commitFreeMb] are null where unknown. */
internal data class GuardReading(val processMb: Long, val heapMb: Long, val physicalMb: Long, val commitLimitMb: Long?, val commitFreeMb: Long?)
