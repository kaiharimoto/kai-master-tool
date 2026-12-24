package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.files.KeyScrub
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashFingerprint
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.crash.ReleaseNotesBook
import com.kaiharimoto.mastertool.core.update.NeueReleaseTrack
import com.kaiharimoto.mastertool.core.update.Release
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

/**
 * What the app was in the middle of, for a crash's entry (`K.md` §3½): set by the app's lifetime (`NeueEffects`) to a
 * reader of the page in view, crews, studies and the duel. A crash's handler asks it on a thread of its own and waits at
 * most [WAIT_MS]: a reader that hangs or throws costs the entry its scene, never the entry.
 */
object CrashScene {
    @Volatile var page: () -> String = { "" }
    @Volatile var running: () -> List<String> = { emptyList() }

    const val WAIT_MS = 500L

    /** The page and what ran, read with a bound; empty where they could not be. */
    fun read(): Pair<String, List<String>> {
        var out: Pair<String, List<String>> = "" to emptyList()
        val t = runCatching {
            Background.thread("the crash's scene") {
                val p = runCatching { page() }.getOrDefault("")
                val r = runCatching { running() }.getOrDefault(emptyList())
                out = p to r
            }
        }.getOrNull() ?: return out
        runCatching { t.join(WAIT_MS) }
        return out
    }
}

/**
 * The crash journal written (`K.md` §3½): `<data>/crashes/<yyyyMMdd-HHmmss>.json`, the newest [CrashJournal.KEEP]. Every
 * function here is safe from a crash's handler: it never throws, and it waits on nothing but the bounded [CrashScene].
 */
object CrashJournalWriter {
    private val stamp = DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss")

    fun folder(data: File): File = File(data, CrashJournal.FOLDER)

    /** A crash the app caught ([error]) kept, beside `crash.txt`. */
    fun caught(data: File, error: Throwable, version: String, system: String, session: String, log: List<String>) {
        runCatching {
            val trace = KeyScrub.scrub(error.stackTraceToString())
            val print = CrashFingerprint.ofTrace(trace)
            val (page, running) = CrashScene.read()
            write(
                data,
                CrashEntry(
                    kind = CrashEntry.CAUGHT, at = System.currentTimeMillis(), version = version, system = system, session = session,
                    thread = Thread.currentThread().name, headline = KeyScrub.scrub("${error::class.qualifiedName}: ${error.message.orEmpty()}").take(500),
                    trace = trace, fingerprint = print.key, id = print.id, page = page, running = running,
                    log = log.takeLast(CrashJournal.LOG_LINES),
                ),
            )
        }
    }

    /**
     * At launch, before this launch's log begins (desk): an [CrashEntry.UNCLEAN] entry for a last run that never said
     * "closed" and that no entry covers; native reports the runtime left in [places] adopted (environment taken out); the
     * journal cut to its newest.
     */
    fun atLaunch(data: File, last: CrashJournal.LastRun?, version: String, system: String, places: List<File>) {
        runCatching {
            val dir = folder(data)
            val sessions = crashes(data).map { it.session }.toSet()
            if (CrashJournal.owesUnclean(last, sessions)) {
                val print = CrashFingerprint.UNCLEAN
                write(
                    data,
                    CrashEntry(
                        kind = CrashEntry.UNCLEAN, at = System.currentTimeMillis(), version = versionOf(last!!.lines) ?: version, system = system,
                        session = last.session, headline = "The launch of ${last.session} ended without \"closed\": the system ended it, or it crashed in native code.",
                        fingerprint = print.key, id = print.id, log = last.lines,
                    ),
                )
            }
            adoptReports(data, places, last?.session.orEmpty(), version, system)
            prune(dir)
        }
    }

    /** `hs_err_pid*.log` in [places] newer than the folder's newest adopted report, moved into the journal with an entry. */
    private fun adoptReports(data: File, places: List<File>, session: String, version: String, system: String) {
        val dir = folder(data)
        val known = dir.listFiles().orEmpty().filter { it.name.startsWith("hs_err") }.map { it.name }.toSet()
        places.distinct().flatMap { it.listFiles().orEmpty().filter { f -> f.isFile && f.name.startsWith("hs_err_pid") && f.name.endsWith(".log") } }
            .filter { "hs_err_${it.name.removePrefix("hs_err_")}" !in known && it.name !in known }
            .forEach { f ->
                val text = runCatching { f.readText() }.getOrNull() ?: return@forEach
                if (!text.contains(APP_MARK)) return@forEach
                val clean = HsErr.scrub(text)
                val name = f.name
                dir.mkdirs()
                File(dir, name).writeText(clean)
                runCatching { f.delete() }
                val print = CrashFingerprint.ofNative(clean)
                write(
                    data,
                    CrashEntry(
                        kind = CrashEntry.NATIVE, at = f.lastModified(), version = version, system = system, session = session,
                        headline = "The Java runtime crashed in native code: its report is crashes/$name", trace = clean.take(TRACE_CAP),
                        fingerprint = print.key, id = print.id, report = name,
                    ),
                )
            }
    }

    /** The entries that are crashes ([CrashJournal.crashes]): what counts crashes reads this, never [entries]. */
    fun crashes(data: File): List<CrashEntry> = CrashJournal.crashes(entries(data))

    fun entries(data: File): List<CrashEntry> =
        folder(data).listFiles().orEmpty().filter { CrashJournal.isEntry(it.name) }
            .mapNotNull { f -> runCatching { CrashJournal.decode(f.readText()) }.getOrNull() }

    fun write(data: File, e: CrashEntry) {
        val dir = folder(data)
        dir.mkdirs()
        val name = CrashJournal.name(LocalDateTime.now().format(stamp)) { File(dir, it).exists() }
        File(dir, name).writeText(CrashJournal.encode(e))
        prune(dir)
    }

    private fun prune(dir: File) {
        val names = dir.list()?.toList().orEmpty()
        CrashJournal.overflow(names).forEach { runCatching { File(dir, it).delete() } }
    }

    /** The version a run's log names in its "started" line (`Neue Master Tool 1.2.16 · …`). */
    private fun versionOf(lines: List<String>): String? =
        lines.firstOrNull()?.let { Regex("Neue Master Tool (\\S+)").find(it)?.groupValues?.get(1) }

    /** Only reports of this app: the runtime's report names the command it ran. */
    private const val APP_MARK = "kaiharimoto"
    private const val TRACE_CAP = 60_000
}

/** A native crash's report with what it must never carry taken out: the environment (keys live there). Pure. */
object HsErr {
    fun scrub(report: String): String {
        val out = StringBuilder()
        var skipping = false
        for (line in report.lines()) {
            if (line.startsWith("Environment Variables:")) {
                skipping = true
                out.append("Environment Variables: [taken out]\n")
                continue
            }
            if (skipping) {
                if (line.isBlank() || (!line.startsWith(" ") && line.contains(":") && !line.contains("="))) skipping = false else continue
            }
            out.append(line).append('\n')
        }
        return out.toString()
    }
}

/** `<data>/updates/notes.json`: the notes of every `neue-v*` release the updater has read, for the journal's status. */
object ReleaseNotesFile {
    fun file(data: File): File = File(data, ReleaseNotesBook.PATH)

    fun keep(data: File, releases: List<Release>) {
        runCatching {
            val fresh = releases.mapNotNull { r -> NeueReleaseTrack.versionOf(r.tagName)?.let { it to r.notes } }.toMap()
            if (fresh.isEmpty()) return
            val f = file(data)
            val old = ReleaseNotesBook.decode(f.takeIf { it.isFile }?.readText())
            f.parentFile.mkdirs()
            f.writeText(ReleaseNotesBook.encode(ReleaseNotesBook.merge(old, fresh)))
        }
    }

    fun read(data: File): Map<String, String> = ReleaseNotesBook.decode(file(data).takeIf { it.isFile }?.readText())
}
