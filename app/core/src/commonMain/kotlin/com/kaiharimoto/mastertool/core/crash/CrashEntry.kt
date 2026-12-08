package com.kaiharimoto.mastertool.core.crash

import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * One crash kept (Phase K, `K.md` §3½ "Crashes, kept and answered"): `<data>/crashes/<yyyyMMdd-HHmmss>.json`. Written by
 * the handler that writes `crash.txt` (kind [CAUGHT]), by the next launch for an end the app could not catch ([UNCLEAN]:
 * the last log had no "closed"), and for a report the Java runtime left of a crash in native code ([NATIVE]).
 */
@Serializable
data class CrashEntry(
    val kind: String,
    /** When, in milliseconds. */
    val at: Long,
    val version: String,
    /** `Platform.systemLine()`: the app, the OS, the machine. */
    val system: String = "",
    /** The launch it ended: the time its log's "started" line was written (`yyyy-MM-dd HH:mm:ss`), when known. */
    val session: String = "",
    val thread: String = "",
    /** The exception's class and message (a caught crash), or what ended it in words. */
    val headline: String = "",
    /** The whole trace (caught), the hs_err report with its environment taken out (native), or empty. */
    val trace: String = "",
    /** The readable fingerprint ([CrashFingerprint]): the same bug on two versions has the same one. */
    val fingerprint: String = "",
    /** A short hash of [fingerprint], what release notes name (`Fixes crash <id>`). */
    val id: String = "",
    /** The page in view, when it could be read. */
    val page: String = "",
    /** What ran: crews, studies, the duel, the log's notes of the minute. */
    val running: List<String> = emptyList(),
    /** The diagnostic log's last lines. */
    val log: List<String> = emptyList(),
    /** For [NATIVE]: the report's name beside it in `crashes/`. */
    val report: String = "",
) {
    companion object {
        const val CAUGHT = "caught"
        const val UNCLEAN = "unclean"
        const val NATIVE = "native"

        /** The memory guard's word (`docs/PERFORMANCE.md` §1): memory high, rising, or a restart it made. Not a crash. */
        const val GUARD = "guard"
    }
}

/**
 * A crash's fingerprint: the exception's class, its first [FRAMES] frames in our own packages with line numbers and
 * synthetic numbering left out, and the cause chain's root class when it differs — readable, with a short hash beside it.
 * Read off the trace's text, so a journal from any version reads the same. Pure.
 */
object CrashFingerprint {
    const val FRAMES = 3
    const val OURS = "com.kaiharimoto."

    data class Print(val key: String, val id: String)

    fun of(key: String): Print = Print(key, Sha256.hex(key).take(10))

    /** [trace] as `Throwable.stackTraceToString()` writes it. */
    fun ofTrace(trace: String): Print {
        val lines = trace.lines()
        val top = className(lines.firstOrNull().orEmpty())
        val blocks = ArrayList<Pair<String, MutableList<String>>>()
        blocks += top to ArrayList()
        for (l in lines.drop(1)) {
            val t = l.trim()
            when {
                t.startsWith("Caused by: ") -> blocks += className(t.removePrefix("Caused by: ")) to ArrayList()
                t.startsWith("Suppressed: ") -> blocks += "" to ArrayList() // a suppressed trace is not this crash's
                t.startsWith("at ") && blocks.last().first.isNotEmpty() -> blocks.last().second += t.removePrefix("at ")
            }
        }
        val real = blocks.filter { it.first.isNotEmpty() }
        val root = real.last().first
        // Our frames in the thrown exception; if it has none (thrown deep in a library), the root cause's.
        val ours = real.first().second.filter { it.startsWith(OURS) }.ifEmpty { real.last().second.filter { it.startsWith(OURS) } }
        val frames = ours.take(FRAMES).map(::frame)
        val key = buildString {
            append(top.ifEmpty { "unknown" })
            if (frames.isNotEmpty()) append(" @ ").append(frames.joinToString(" > "))
            if (root != top) append(" ← ").append(root)
        }
        return of(key)
    }

    /** An end the app could not catch: one fingerprint for them all, since nothing says more. */
    val UNCLEAN: Print = of("unclean end (no \"closed\" in the log)")

    /** A native crash's report: its problematic frame, offsets left out. */
    fun ofNative(report: String): Print {
        val lines = report.lines()
        val i = lines.indexOfFirst { it.startsWith("# Problematic frame:") }
        val frame = lines.getOrNull(i + 1)?.removePrefix("#")?.trim().orEmpty()
        val clean = frame.replace(Regex("\\+0x[0-9a-fA-F]+"), "").replace(Regex("\\s+"), " ").trim()
        val what = lines.firstOrNull { it.startsWith("#  ") && ("SIGSEGV" in it || "EXCEPTION_" in it || "SIGBUS" in it || "SIGILL" in it) }
            ?.substringBefore(" (")?.removePrefix("#")?.trim().orEmpty()
        return of("native ${what.ifEmpty { "crash" }} @ ${clean.ifEmpty { "unknown frame" }}")
    }

    /** `a.b.C: message` → `a.b.C`. */
    private fun className(header: String): String = header.trim().substringBefore(": ").substringBefore(' ').trim()

    /** `com.x.Y.m(Y.kt:12)` → `com.x.Y.m(Y.kt)`; `Y$1`, `lambda$3`, `$lambda$0` → `$n`. */
    private fun frame(f: String): String =
        f.replace(Regex(":\\d+\\)"), ")").replace(Regex("\\$\\d+"), "\\\$n")
}

/** The journal as files: names, the cap, the launch's checks. Pure. */
object CrashJournal {
    const val FOLDER = "crashes"
    const val KEEP = 200
    /** Native reports kept beside the journal. */
    const val KEEP_REPORTS = 20
    const val LOG_LINES = 200

    val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; explicitNulls = false; prettyPrint = true }

    fun encode(e: CrashEntry): String = json.encodeToString(CrashEntry.serializer(), e)

    fun decode(text: String): CrashEntry? = runCatching { json.decodeFromString(CrashEntry.serializer(), text) }.getOrNull()

    /**
     * The entries that are crashes: every kind but the memory guard's ([CrashEntry.GUARD], `docs/PERFORMANCE.md` §1),
     * which says memory was high or the app restarted itself, never that it crashed. Whatever counts crashes (an unclean
     * end owed, the rollback after an update, a crash loop at start) reads this, never the whole journal.
     */
    fun crashes(entries: List<CrashEntry>): List<CrashEntry> = entries.filter { it.kind != CrashEntry.GUARD }

    /** `20261204-153012.json`; [taken] says a name is already used, and `-2`, `-3`… follow. */
    fun name(stamp: String, taken: (String) -> Boolean): String {
        var n = "$stamp.json"
        var i = 2
        while (taken(n)) n = "$stamp-${i++}.json"
        return n
    }

    fun isEntry(name: String): Boolean = name.endsWith(".json") && name.first().isDigit()

    /** Of [names] in the folder, the entries past the newest [KEEP] and the reports past the newest [KEEP_REPORTS]: to delete. */
    fun overflow(names: List<String>): List<String> {
        val entries = names.filter(::isEntry).sortedDescending()
        val reports = names.filter { it.startsWith("hs_err") }.sortedDescending()
        return entries.drop(KEEP) + reports.drop(KEEP_REPORTS)
    }

    /** The last launch as its log tells it: when it started, whether it said "closed", its last lines. */
    data class LastRun(val session: String, val closed: Boolean, val lines: List<String>)

    /** The last run in [log] (`DiagnosticLog`'s lines: `yyyy-MM-dd HH:mm:ss  text`), or null when it has none. */
    fun lastRun(log: String): LastRun? {
        val lines = log.lines().filter { it.isNotBlank() }
        val start = lines.indexOfLast { it.drop(STAMP).trimStart().startsWith("started ·") }
        if (start < 0) return null
        val run = lines.drop(start)
        val closed = run.drop(1).any { it.drop(STAMP).trimStart().startsWith("closed") }
        return LastRun(lines[start].take(STAMP - 2).trim(), closed, run.takeLast(LOG_LINES))
    }

    /** Whether the launch after [last] owes an [CrashEntry.UNCLEAN] entry: it did not close, and no entry covers it. */
    fun owesUnclean(last: LastRun?, sessions: Set<String>): Boolean = last != null && !last.closed && last.session !in sessions

    /** `yyyy-MM-dd HH:mm:ss` and its two spaces. */
    private const val STAMP = 21
}
