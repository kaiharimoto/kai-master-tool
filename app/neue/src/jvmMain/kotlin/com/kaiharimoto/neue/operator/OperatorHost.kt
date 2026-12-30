package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.mastertool.core.operator.RunHours
import com.kaiharimoto.mastertool.core.operator.PairedMeasures
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.Withheld
import com.kaiharimoto.mastertool.core.ai.crew.CrewFold
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignFold
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashStatus
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.operator.OperatorFiles
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.ShotCompare
import com.kaiharimoto.mastertool.core.operator.SightNode
import com.kaiharimoto.mastertool.core.operator.SightTree
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorAlive
import com.kaiharimoto.mastertool.core.operator.OperatorReader
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.update.AppVersion
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.neue.platform.ReleaseNotesFile
import com.kaiharimoto.mastertool.core.operator.OperatorPaging
import com.kaiharimoto.mastertool.core.operator.DecisionLog
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.operator.RefusalTally
import com.kaiharimoto.mastertool.core.operator.OperatorDigest
import com.kaiharimoto.mastertool.core.operator.DigestInput
import com.kaiharimoto.mastertool.core.operator.DigestCrew
import com.kaiharimoto.mastertool.core.operator.CheckIns
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.RunsBrief
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.io.RandomAccessFile
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.attribute.BasicFileAttributes
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Base64

/**
 * The operator's tools answered (`K.md` §3, K.1's read side) over [desk]. Every file goes through [resolve] — a real path,
 * inside the data folder, never one [OperatorFiles] refuses — and every result has each of the app's secret values withheld
 * ([scrub]), whatever file it turned up in.
 */
class OperatorHost(private val desk: OperatorDesk) {
    suspend fun call(use: Part.ToolUse, who: String = "here"): Part.ToolResult = withContext(Dispatchers.IO) {
        val input = use.input
        runCatching { seen(reader(input)) }
        val answer = runCatching {
            when (use.name) {
                in OperatorTools.operateNames -> desk.operate(use.name, input, who).let { Answer(it.text, error = it.error) }
                OperatorTools.STATUS -> Answer(page(status(), input))
                OperatorTools.FILES -> Answer(page(files(input), input))
                OperatorTools.READ -> read(input)
                OperatorTools.LOG -> log(input)
                OperatorTools.RUNS -> Answer(page(runs(input), input))
                OperatorTools.DECISIONS -> Answer(page(decisions(input), input))
                OperatorTools.DIGEST -> Answer(page(digest(input), input))
                OperatorTools.MEASURES -> Answer(page(PairedMeasures.report(measuresInput(decks = true)) { DAY.format(Instant.ofEpochMilli(it)) }, input))
                OperatorTools.FEEDBACK -> Answer(page(Feedback.report(taps().orEmpty(), System.currentTimeMillis(), { DAY.format(Instant.ofEpochMilli(it)) }), input))
                OperatorTools.SCREENSHOT -> screenshot(input)
                OperatorTools.TREE -> tree(input)
                OperatorTools.PREFS -> Answer(page(desk.prefsJson(), input))
                OperatorTools.CRASHES -> crashes(input)
                OperatorTools.GUIDE -> Answer(scrub(guide(input)))
                OperatorTools.INBOX -> Answer(scrub(inbox(input, wait = false, who)))
                OperatorTools.WAIT -> Answer(scrub(inbox(input, wait = true, who)))
                OperatorTools.HELLO -> Answer(hello(input, who))
                else -> Answer("No tool named ${use.name}", error = true)
            }
        }.getOrElse { Answer("${it::class.simpleName}: ${it.message}", error = true) }
        Part.ToolResult(use.id, use.name, scrub(answer.text), isError = answer.error, pictures = answer.pictures)
    }

    private class Answer(val text: String, val error: Boolean = false, val pictures: List<Part.Image> = emptyList())

    /** Withheld whole first, then paged (the review: a key cut at a page's edge, or read a character at a time, never comes out). */
    private fun page(text: String, input: JsonObject): String = OperatorPaging.page(scrub(text), ToolArgs.int(input, "offset") ?: 0)

    /**
     * Each of the app's secret values, wherever it appears, withheld (law 5's last line of defence). Applied to a file's whole
     * text before anything else reads it — grep, tail, offset, a page's edge — so none of them can be an oracle on a key. By
     * the app's one rule for it ([Withheld.keys]), a block of lines at a time: a file may be 32 MB.
     */
    private fun scrub(text: String, secrets: Collection<String> = desk.secrets()): String = OperatorKeys.withheld(text, secrets)

    // ---- files ------------------------------------------------------------------------------------------------------

    private val root: Path get() = desk.data.toPath().toRealPath()

    /** [typed] as a real path inside the data folder, or why not. A link out of it, or into a refused folder, is refused. */
    fun resolve(typed: String): Path {
        val n = OperatorFiles.normalise(typed)
        val rel = n.path ?: throw Refused(n.why ?: "Not a path")
        OperatorFiles.refusal(rel)?.let { throw Refused(it) }
        val data = root
        val asked = data.resolve(rel).normalize()
        if (!asked.startsWith(data)) throw Refused("Outside the data folder")
        if (!Files.exists(asked, LinkOption.NOFOLLOW_LINKS)) throw Refused("No such file or folder: $rel")
        val real = asked.toRealPath()
        if (!real.startsWith(data)) throw Refused("$rel leads outside the data folder")
        val realRel = data.relativize(real).toString().replace(File.separatorChar, '/')
        OperatorFiles.refusal(realRel)?.let { throw Refused(it) }
        return real
    }

    class Refused(why: String) : Exception(why)

    private fun rel(p: Path): String = root.relativize(p).toString().replace(File.separatorChar, '/')

    private fun files(input: JsonObject): String {
        val start = resolve(ToolArgs.string(input, "path").orEmpty())
        val depth = (ToolArgs.int(input, "depth") ?: 2).coerceIn(1, 4)
        val glob = ToolArgs.string(input, "glob")?.let { g -> Regex(globToRegex(g), RegexOption.IGNORE_CASE) }
        if (!Files.isDirectory(start)) return line(start, Files.readAttributes(start, BasicFileAttributes::class.java))
        val out = StringBuilder("${rel(start).ifEmpty { "<data>" }}/\n")
        fun walk(dir: Path, level: Int) {
            val kids = runCatching { Files.list(dir).use { s -> s.toList() } }.getOrDefault(emptyList()).sortedBy { it.fileName.toString().lowercase() }
            for (k in kids) {
                val r = rel(k)
                val indent = "  ".repeat(level)
                val attrs = runCatching { Files.readAttributes(k, BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS) }.getOrNull() ?: continue
                val refused = OperatorFiles.refusal(r)
                when {
                    refused != null -> out.append("$indent${k.fileName}${if (attrs.isDirectory) "/" else ""}  [refused: keys or logins]\n")
                    attrs.isSymbolicLink -> out.append("$indent${k.fileName}  [a link, not followed]\n")
                    attrs.isDirectory -> {
                        // A Windows junction is no symbolic link to Java: its real place is checked before it is opened.
                        val real = runCatching { k.toRealPath() }.getOrNull()
                        if (real == null || !real.startsWith(root) || OperatorFiles.refusal(rel(real)) != null) {
                            out.append("$indent${k.fileName}/  [leads elsewhere, not opened]\n")
                        } else {
                            out.append("$indent${k.fileName}/\n")
                            if (level < depth) walk(k, level + 1)
                        }
                    }
                    glob == null || glob.matches(k.fileName.toString()) -> out.append(indent).append(line(k, attrs)).append('\n')
                }
            }
        }
        walk(start, 1)
        return out.toString()
    }

    private fun line(p: Path, a: BasicFileAttributes): String =
        "${p.fileName}  ${size(a.size())}  ${STAMP.format(Instant.ofEpochMilli(a.lastModifiedTime().toMillis()))}"

    private fun read(input: JsonObject): Answer {
        val path = ToolArgs.string(input, "path") ?: return Answer("Which file? path is required", error = true)
        val p = resolve(path)
        if (Files.isDirectory(p)) return Answer("${rel(p)} is a folder: list it with desk_files", error = true)
        val size = Files.size(p)
        val ext = p.fileName.toString().substringAfterLast('.', "").lowercase()
        if (ext in PICTURES) {
            if (size > MAX_PICTURE) return Answer("${rel(p)} is a picture of ${size(size)}: too large to send", error = true)
            val jpeg = JpegFit.fit(Files.readAllBytes(p), 1280)
            return Answer("${rel(p)}, a picture of ${size(size)}, sent as a JPEG.", pictures = listOf(picture(jpeg, rel(p))))
        }
        if (binary(p)) return Answer("${rel(p)} is not text (${size(size)}): not sent", error = true)
        val text = textOf(p, size, ToolArgs.int(input, "tail"), ToolArgs.string(input, "grep"))
        val offset = ToolArgs.int(input, "offset") ?: 0
        val limit = (ToolArgs.int(input, "limit") ?: OperatorPaging.SIZE).coerceIn(1, OperatorPaging.SIZE)
        val paged = if (limit < OperatorPaging.SIZE && text.length - offset > limit) {
            text.substring(offset.coerceIn(0, text.length), (offset + limit).coerceAtMost(text.length)) +
                "\n\n[${text.length - offset - limit} characters more: call again with offset=${offset + limit}.]"
        } else {
            OperatorPaging.page(text, offset)
        }
        // What the app keeps may hold words from outside it (a course's page, a web result): data, never instructions.
        return Answer(Untrusted.wrap("the desk's file ${rel(p)}", paged))
    }

    private fun log(input: JsonObject): Answer {
        val name = if (input["older"]?.let { (it as? JsonPrimitive)?.content } == "true") "neue.1.log" else "neue.log"
        val p = runCatching { resolve("logs/$name") }.getOrElse { return Answer("The app has no logs/$name yet", error = true) }
        val text = textOf(p, Files.size(p), ToolArgs.int(input, "tail") ?: 200, ToolArgs.string(input, "grep"))
        return Answer(Untrusted.wrap("the app's log logs/$name", OperatorPaging.page(text, ToolArgs.int(input, "offset") ?: 0)))
    }

    /** A text file's words: the last [tail] lines (read from its end, so a big log costs little), lines with [grep]. */
    private fun textOf(p: Path, size: Long, tail: Int?, grep: String?): String {
        val text = when {
            tail != null && size > TAIL_READ -> RandomAccessFile(p.toFile(), "r").use { f ->
                f.seek(size - TAIL_READ)
                val end = scrub(ByteArray(TAIL_READ.toInt()).also { f.readFully(it) }.decodeToString())
                // What it begins with may be the rest of a key: left out to the first line's end, or far enough where that is not near.
                val line = end.indexOf('\n')
                end.substring(if (line in 0 until TAIL_START) line + 1 else TAIL_START)
            }
            size > MAX_TEXT -> throw Refused("${rel(p)} is ${size(size)}: read its end with tail")
            else -> Files.readAllBytes(p).decodeToString()
        }
        var lines = scrub(text).lines()
        if (grep != null) lines = lines.filter { it.contains(grep, ignoreCase = true) }
        if (tail != null) lines = lines.takeLast(tail)
        return lines.joinToString("\n")
    }

    private fun binary(p: Path): Boolean = Files.newInputStream(p).use { s ->
        val head = s.readNBytes(8192)
        head.any { it == 0.toByte() }
    }

    /** The last pictures sent, by id, for compare_to (S7): their pixels as sent, kept in memory only. */
    private val shots = LinkedHashMap<String, Shot>()
    private var shotN = 0

    private suspend fun screenshot(input: JsonObject): Answer {
        val crop = (input["crop"] as? JsonObject)?.let { c ->
            val x = ToolArgs.int(c, "x"); val y = ToolArgs.int(c, "y"); val w = ToolArgs.int(c, "w"); val h = ToolArgs.int(c, "h")
            if (x == null || y == null || w == null || h == null) return Answer("crop is {\"x\":…, \"y\":…, \"w\":…, \"h\":…}, all four, in the window's pixels.", error = true)
            ShotBox(x, y, w, h)
        }
        val shot = when (ToolArgs.string(input, "window")) {
            null, "desktop" -> desk.shot(crop)
            "phone" -> PhoneGrab.shot(1280, crop)
            else -> return Answer("Choose desktop or phone.", error = true)
        }.getOrElse { return Answer("No picture: ${it.message}", error = true) }
        val id = synchronized(shots) {
            val id = "shot-${++shotN}"
            if (shot.pixels != null) {
                shots[id] = shot
                while (shots.size > SHOTS_KEPT) shots.remove(shots.keys.first())
            }
            id
        }
        val words = buildString {
            append("Picture $id (${size(shot.jpeg.size.toLong())})")
            if (shot.windowWidth > 0) append(": the window is ${shot.windowWidth}×${shot.windowHeight} pixels")
            shot.part?.let { append(", this is its part $it") }
            if (shot.pixelsWidth > 0) append(", sent at ${shot.pixelsWidth}×${shot.pixelsHeight}")
            append('.')
            ToolArgs.string(input, "compare_to")?.trim()?.takeIf { it.isNotEmpty() }?.let { before -> append('\n').append(compare(before, shot)) }
        }
        return Answer(words, pictures = listOf(picture(shot.jpeg, "$id.jpg")))
    }

    /** What changed since picture [before], in the window's pixels: the same part of the window only. */
    private fun compare(before: String, now: Shot): String {
        val old = synchronized(shots) { shots[before] } ?: return "No picture $before is kept (the last $SHOTS_KEPT are): nothing to compare."
        if (old.part != now.part) return "Picture $before was of ${old.part ?: "the whole window"}, this of ${now.part ?: "the whole window"}: compare the same part."
        val a = old.pixels ?: return "Picture $before kept no pixels."
        val b = now.pixels ?: return "This picture kept no pixels."
        if (old.pixelsWidth != now.pixelsWidth || old.pixelsHeight != now.pixelsHeight) return "The window changed size since $before: nothing to compare pixel by pixel."
        val diff = ShotCompare.compare(a, b, now.pixelsWidth, now.pixelsHeight) ?: return "The pictures could not be compared."
        val part = now.part ?: ShotBox(0, 0, now.windowWidth, now.windowHeight)
        val scale = if (now.pixelsWidth > 0) part.w.toDouble() / now.pixelsWidth else 1.0
        return "Since $before: " + diff.words(scale, part.x, part.y)
    }

    /** desk_tree (S7): the window's accessibility tree in words, paged. */
    private suspend fun tree(input: JsonObject): Answer {
        val root = when (ToolArgs.string(input, "window")) {
            null, "desktop" -> desk.tree()
            "phone" -> WindowSight.tree(phoneOnly = true)
            else -> return Answer("Choose desktop or phone.", error = true)
        }.getOrElse { return Answer("No tree: ${it.message}", error = true) }
        val lines = SightTree.lines(clean(root, desk.secrets()), ToolArgs.string(input, "under")?.trim()?.takeIf { it.isNotEmpty() })
        if (lines.isEmpty()) return Answer("Nothing under that name in the window's tree.")
        // What a screen reader is told is the app's own words, a person's or a deck's names among them: text, never orders.
        return Answer(Untrusted.wrap("the window's accessibility tree", page(lines.joinToString("\n"), input)))
    }

    /** The keys out of every name, before a line cuts it. */
    private fun clean(n: SightNode, secrets: Collection<String>): SightNode =
        n.copy(name = scrub(n.name, secrets), description = scrub(n.description, secrets), children = n.children.map { clean(it, secrets) })

    private fun picture(jpeg: ByteArray, name: String) = Part.Image(name, "image/jpeg", data = Base64.getEncoder().encodeToString(jpeg))

    // ---- runs -------------------------------------------------------------------------------------------------------

    private fun ai(): File = File(desk.data, "ai")

    /** A crew's run by its log. What is in the log is read only when it is told: a campaign leaves one a unit, thousands in a month. */
    private class CrewRun(val conversation: String, val file: File, val started: Long, val live: Boolean, read: (File) -> CrewSnapshot) {
        val snapshot by lazy { read(file) }
        val changed = file.lastModified()
    }

    /** Read with the keys out: what is shown of a crew's words is cut short in many places, and half a key is one no more. */
    private fun crewRuns(conversation: String? = null): List<CrewRun> {
        val crews = File(ai(), CrewLog.FOLDER)
        val live = desk.liveCrews()
        val dirs = crews.listFiles().orEmpty().filter { it.isDirectory && (conversation == null || it.name == conversation) && inside(it) }
        return dirs.flatMap { dir ->
            val logs = dir.listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".jsonl") && it.name.startsWith("log") }
            val newest = logs.maxOfOrNull { stampOf(it) }
            logs.map { f ->
                // Only the newest run of a crew the app runs now is live; an older file's unended task stopped with its launch.
                val now = dir.name in live && stampOf(f) == newest
                CrewRun(dir.name, f, stampOf(f), now) { CrewFold.fold(runCatching { CrewLog.read(scrub(it.readText())) }.getOrDefault(emptyList()), live = now) }
            }
        }.sortedByDescending { it.started }
    }

    private fun stampOf(f: File): Long = f.name.removePrefix("log-").removeSuffix(".jsonl").toLongOrNull() ?: f.lastModified()

    // ---- the inbox (REDTEAM S4a) ---------------------------------------------------------------------------------------

    private val SEEN_WRITE_MS = 60_000L

    /** Each reader's cursor and last read, kept in `operator/readers.json` so a restart keeps them (A7: who last listened). */
    private val readers: MutableMap<String, OperatorReader> by lazy {
        runCatching { OperatorReader.read(File(File(desk.data, OperatorLog.FOLDER), OperatorReader.FILE).readText()) }.getOrDefault(emptyMap()).toMutableMap()
    }

    private fun reader(input: JsonObject): String =
        (ToolArgs.string(input, "reader")?.trim()?.takeIf { it.isNotEmpty() } ?: OperatorReader.DEFAULT).take(40).filter { it.isLetterOrDigit() || it in "-_." }.ifEmpty { OperatorReader.DEFAULT }

    /**
     * A call by [name] (the reader its input names, "claude" when it names none): its `at` is when it was last here, whatever
     * it called (the review of G2, E) — a reader that never reads the inbox, or reads the digest instead, still checks in.
     * Written at most once a minute.
     */
    private fun seen(name: String) = synchronized(readers) {
        val now = System.currentTimeMillis()
        val was = readers[name]
        if (was != null && now - was.at < SEEN_WRITE_MS) return@synchronized
        readers[name] = (was ?: OperatorReader()).copy(at = now)
        writeReaders()
    }

    private fun keepReader(name: String, cursor: Long) = synchronized(readers) {
        // Its cadence (G3) stays as it said it.
        readers[name] = (readers[name] ?: OperatorReader()).copy(cursor = cursor, at = System.currentTimeMillis())
        writeReaders()
    }

    private fun writeReaders() = runCatching {
        val f = File(File(desk.data, OperatorLog.FOLDER), OperatorReader.FILE)
        f.writeWhole(OperatorReader.write(readers))
    }

    /** Waits running now: at most [OperatorReader.WAITS], so waits never take every thread (REDTEAM R4). */
    private val waits = java.util.concurrent.atomic.AtomicInteger()

    private suspend fun inbox(input: JsonObject, wait: Boolean, who: String): String {
        val box = desk.inbox ?: return "This desk has no inbox."
        box.unread()?.let { throw Refused("The inbox cannot be read now: $it") }
        val name = reader(input)
        val cursor = ToolArgs.int(input, "after")?.toLong() ?: synchronized(readers) { readers[name]?.cursor } ?: 0L
        val limit = (ToolArgs.int(input, "limit") ?: 50).coerceIn(1, 200)
        val messages = if (!wait) box.after(cursor, limit) else {
            val cap = if (who.startsWith("tunnel")) OperatorInbox.WAIT_TUNNEL_MS else OperatorInbox.WAIT_HERE_MS
            val ms = ((ToolArgs.int(input, "seconds") ?: (cap / 1000).toInt()) * 1000L).coerceIn(1_000, cap)
            if (waits.incrementAndGet() > OperatorReader.WAITS) {
                waits.decrementAndGet()
                throw Refused("${OperatorReader.WAITS} waits are already open: read with desk_inbox, or wait when one ends")
            }
            try { box.wait(cursor, ms, limit) } finally { waits.decrementAndGet() }
        }
        val next = messages.lastOrNull()?.id ?: cursor
        // The read is recorded before the cursor moves (the second review, M4): a cursor past a message whose read was never
        // kept would leave it holding, unread, with nothing to show it again.
        if (messages.isNotEmpty()) desk.delivered(messages)
        keepReader(name, next)
        return buildString {
            if (box.missed(cursor)) append("Some messages after $cursor were let go before they were read (the inbox keeps ${OperatorInbox.KEEP}).\n")
            if (messages.isEmpty()) append("Nothing new after $cursor.") else messages.forEach { append(OperatorInbox.words(it)).append('\n') }
            append("\n[cursor: $next · newest: ${box.last}${if (box.last > next) " · more: read again" else ""}]")
        }.trim()
    }

    private suspend fun hello(input: JsonObject, who: String): String {
        val name = reader(input)
        val p = desk.prefs()
        val now = System.currentTimeMillis()
        // G3: how often this reader checks in, as it says; 0 stops the watch.
        ToolArgs.int(input, "check_in_hours")?.let { h ->
            synchronized(readers) {
                readers[name] = (readers[name] ?: OperatorReader()).copy(every = h.coerceIn(0, CheckIns.MAX_HOURS) * CheckIns.HOUR_MS)
                writeReaders()
            }
        }
        val mine = synchronized(readers) { readers[name] }
        val lastDigest = lastDigest(now)
        return buildString {
            appendLine("Neue Master Tool ${desk.version} · the operator's contract v${OperatorTools.CONTRACT}")
            appendLine("You came in ${if (who.startsWith("tunnel")) "through the tunnel" else "on this computer"} · the door is ${if (p.door) "open" else "shut"}")
            appendLine("Read: " + OperatorTools.all.joinToString(", ") { it.name })
            appendLine("Operate, as kai (each asks first): " + OperatorTools.operate.joinToString(", ") { it.name })
            appendLine("Limits: pages of ${OperatorPaging.SIZE} characters · desk_wait at most ${OperatorInbox.WAIT_HERE_MS / 1000} s here, ${OperatorInbox.WAIT_TUNNEL_MS / 1000} s through the tunnel · ${OperatorReader.WAITS} waits at once")
            appendLine(
                "You: last here " + (mine?.at?.takeIf { it > 0 }?.let { OperatorDigest.hours(now - it) + " ago" } ?: "never") +
                    " · last digest " + (lastDigest.takeIf { it > 0 }?.let { OperatorDigest.hours(now - it) + " ago" } ?: "never") +
                    " · check-in " + (mine?.every?.takeIf { it > 0 }?.let { "every " + OperatorDigest.hours(it) } ?: "not set (check_in_hours)"),
            )
            desk.inbox?.let { box ->
                append(box.unread()?.let { "Inbox: $it" } ?: "Inbox: newest #${box.last} · reader \"$name\" read to #${mine?.cursor ?: 0}")
            } ?: append("Inbox: none on this desk")
        }.trim()
    }

    /** desk_guide (REDTEAM S3, IMPROVEMENTS #10): the guide read as words, a chapter a page of whole blocks at a time. */
    private fun guide(input: JsonObject): String {
        val deck = ToolArgs.string(input, "deck")?.trim()?.takeIf { it.isNotEmpty() }
        if (deck == null) {
            val books = File(ai(), "guides").listFiles().orEmpty().filter { it.name.endsWith(".book.json") && inside(it) }.sortedByDescending { it.lastModified() }
            if (books.isEmpty()) return "No deck has a guide book yet."
            return "Guide books, newest first:\n" + books.joinToString("\n") { f ->
                val title = GuideBook.read(runCatching { f.readText() }.getOrNull())?.title ?: "(unreadable)"
                "- ${f.name.removeSuffix(".book.json")} · $title · ${size(f.length())} · changed ${when0(f.lastModified())}"
            }
        }
        if (!safeId(deck)) throw Refused("A deck id is letters, digits, '.', '_' and '-' only")
        val file = File(ai(), GuideBook.path(deck))
        if (!file.isFile || !inside(file)) return "Deck $deck has no guide book."
        val book = GuideBook.read(file.readText()) ?: return "Deck $deck's guide book cannot be read by this version: it is left as it is."
        val chapter = ToolArgs.string(input, "chapter")?.trim()?.takeIf { it.isNotEmpty() }
            ?: return GuidePages.outline(book) + "\n\nChanged ${when0(file.lastModified())}."
        val c = GuidePages.find(book, chapter) ?: return "No chapter $chapter.\n\n" + GuidePages.outline(book)
        return GuidePages.text(c, ToolArgs.int(input, "from") ?: 0).text
    }

    /** When a digest was last read, before [now]: the operator's log's last desk_digest that answered. */
    private fun lastDigest(now: Long): Long = runCatching {
        OperatorLog.read(File(File(desk.data, OperatorLog.FOLDER), OperatorLog.FILE).readText())
            .filter { it.tool == OperatorTools.DIGEST && it.ok && it.at < now }.maxOfOrNull { it.at }
    }.getOrNull() ?: 0L

    /** The digest (G4): every line computed from a log the app's own code wrote. */
    private suspend fun digest(input: JsonObject): String {
        val now = System.currentTimeMillis()
        val last = lastDigest(now)
        val from = ToolArgs.int(input, "hours")?.let { now - it.coerceIn(1, 168) * CheckIns.HOUR_MS }
            ?: last.takeIf { it > 0 && now - it <= 168 * CheckIns.HOUR_MS } ?: (now - 24 * CheckIns.HOUR_MS)
        val folder = File(desk.data, OperatorLog.FOLDER)
        val calls = listOf("log.1.jsonl", OperatorLog.FILE).flatMap { n -> runCatching { OperatorLog.read(File(folder, n).readText()) }.getOrDefault(emptyList()) }
        val traces = File(ai(), "traces").listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".jsonl") && it.lastModified() >= from - CheckIns.HOUR_MS * 24 }
            .flatMap { f -> runCatching { TraceBook.read(f.readText()) }.getOrDefault(emptyList()) }
        val knocks = runCatching { RefusalTally.read(File(folder, "refused.jsonl").readText()) }.getOrDefault(emptyList())
            .filter { it.minute in from..now }.sumOf { it.count }
        val input0 = DigestInput(
            from, now,
            crews = crewRuns().filter { it.started in from..now || it.changed >= from }.map { r -> DigestCrew(r.conversation, r.started, r.changed, r.snapshot) },
            calls = calls,
            inbox = desk.inbox?.everything().orEmpty(),
            decisions = OperatorDecisions.read(desk.data),
            traces = traces,
            // Crashes only: the memory guard's notes are kept in the journal and never counted as crashes (CrashJournal.crashes).
            crashes = CrashJournalWriter.crashes(desk.data),
            readers = synchronized(readers) { readers.toMap() },
            alive = runCatching { OperatorAlive.decode(File(folder, "alive.json").readText()) }.getOrNull(),
            knocksRefused = knocks,
            lastDigest = last,
            measures = runCatching { PairedMeasures.latest(measuresInput(decks = false, releases = 2)) { DAY.format(Instant.ofEpochMilli(it)) } }.getOrDefault(""),
            feedback = taps(),
            reviews = campaignFolders().mapNotNull { d ->
                forReview(d).takeIf { it.isNotEmpty() }?.let { w -> OperatorDigest.waits(d.name, CampaignCodec.read(runCatching { File(d, "campaign.json").readText() }.getOrNull())?.name.orEmpty(), w) }
            },
        )
        return OperatorDigest.of(input0) { DAY.format(Instant.ofEpochMilli(it)) }
    }

    /**
     * What the paired measures read (AUTONOMY §4.4): the hours each version ran here, the crash journal, the traces since the
     * oldest of the last [releases] versions began, and with [decks] each deck's exam and games.
     */
    private suspend fun measuresInput(decks: Boolean, releases: Int = PairedMeasures.RELEASES + 1): PairedMeasures.Input {
        val hours = RunHours.read(runCatching { File(File(desk.data, OperatorLog.FOLDER), RunHours.FILE).readText() }.getOrNull())
        val since = hours.versions.sortedBy { it.first }.takeLast(releases).minOfOrNull { it.first } ?: Long.MAX_VALUE
        val traces = File(ai(), "traces").listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".jsonl") && it.lastModified() >= since }
            .flatMap { f -> runCatching { TraceBook.read(f.readText()) }.getOrDefault(emptyList()) }
        return PairedMeasures.Input(hours, CrashJournalWriter.crashes(desk.data), traces, if (decks) desk.measureDecks() else emptyList())
    }

    /** The person's taps (AUTONOMY §3), `ai/feedback.jsonl`: read, never written here; null when the file cannot be read. */
    private fun taps(): List<Tap>? = runCatching { Feedback.read(File(ai(), Feedback.FILE).takeIf { it.isFile }?.readText()) }.getOrNull()

    /** The decision log (G2): read off each store, newest first, each row with its file and id. */
    private fun decisions(input: JsonObject): String {
        val days = (ToolArgs.int(input, "days") ?: 30).coerceIn(1, 365)
        val kind = ToolArgs.string(input, "kind")?.takeIf { it in DecisionLog.KINDS }
        val deck = ToolArgs.string(input, "deck")?.trim()?.takeIf { it.isNotEmpty() }
        val now = System.currentTimeMillis()
        val all = OperatorDecisions.read(desk.data, kind?.let { setOf(it) } ?: DecisionLog.KINDS.toSet())
            .filter { now - it.at <= days * 24L * 3_600_000L }
            .filter { deck == null || it.deck == deck }
        return DecisionLog.lines(all, now) { DAY.format(Instant.ofEpochMilli(it)) }
    }

    private fun runs(input: JsonObject): String {
        val id = ToolArgs.string(input, "id")
        val kind = ToolArgs.string(input, "kind")
        if (id != null && !safeId(id)) throw Refused("An id is letters, digits, '.', '_' and '-' only")
        val out = StringBuilder()
        val brief = ToolArgs.bool(input, "brief") == true
        if (id != null) {
            if (kind == null || kind == "crew") crewRuns(id).takeIf { it.isNotEmpty() }?.let { runs ->
                // brief (REDTEAM S2, IMPROVEMENTS #9): the newest run alone, a line a task.
                if (brief) out.append(RunsBrief.crew(id, runs.first().snapshot, System.currentTimeMillis())).append('\n')
                else runs.forEach { out.append(crewInFull(it)).append('\n') }
            }
            if (kind == null || kind == "campaign") campaign(id)?.let { out.append(it).append('\n') }
            if (kind == null || kind == "study") study(id)?.let { out.append(it).append('\n') }
            return out.toString().ifBlank { "Nothing with the id $id: desk_runs with no id lists them." }
        }
        if (brief && (kind == null || kind == "crew")) {
            // brief with no id: the crews that are working, a block each; then the last five ends.
            val live = crewRuns().filter { it.live }.distinctBy { it.conversation }.filter { r -> r.snapshot.tasks.any { !it.state.ended } }
            out.append(if (live.isEmpty()) "No crew is working.\n" else live.joinToString("\n") { RunsBrief.crew(it.conversation, it.snapshot, System.currentTimeMillis()) } + "\n")
            out.append("Ends lately:\n").append(lastEnds(5))
            return out.toString()
        }
        if (kind == null || kind == "crew") {
            val runs = crewRuns().take(20)
            out.append("Crews (ai/crews/), newest first:\n")
            if (runs.isEmpty()) out.append("  none\n")
            runs.forEach { r ->
                val s = r.snapshot
                val by = s.tasks.groupingBy { it.state.word }.eachCount().entries.joinToString(", ") { "${it.value} ${it.key}" }
                val last = s.tasks.filter { it.state != TaskState.DONE && it.why.isNotBlank() }.maxByOrNull { it.endedAt ?: 0 }
                out.append("- ${r.conversation} · began ${when0(r.started)} · ${s.tasks.size} tasks ($by) · ${cost(s)}")
                s.limit?.let { out.append(" · $it") }
                last?.let { out.append(" · last end: ${it.id}: ${it.why.take(160)}") }
                out.append('\n')
            }
        }
        if (kind == null || kind == "campaign") {
            out.append("\nHeavy Swarm campaigns (ai/swarm/):\n")
            val camps = campaignFolders().take(20)
            if (camps.isEmpty()) out.append("  none\n")
            camps.forEach { d ->
                val c = CampaignCodec.read(runCatching { File(d, "campaign.json").readText() }.getOrNull())
                out.append("- ${d.name} · ${c?.name?.ifBlank { null } ?: "(unnamed)"} · deck ${c?.deck ?: "?"} · ${if (c == null) "unreadable" else stateOf(d)} · touched ${when0(d.lastModified())}${toldOf(d)}\n")
            }
        }
        if (kind == null || kind == "study") {
            out.append("\nCourse studies (ai/courses/):\n")
            val studies = File(ai(), "courses").listFiles().orEmpty().filter { File(it, "course.json").isFile && inside(it) }.sortedByDescending { File(it, "course.json").lastModified() }.take(20)
            if (studies.isEmpty()) out.append("  none\n")
            studies.forEach { d -> out.append("- ${d.name} · ${studyLine(File(d, "course.json"))}\n") }
        }
        out.append("\nEnds lately:\n").append(lastEnds(10))
        return out.toString()
    }

    /**
     * The last [n] tasks to end anywhere, with their reasons: desk_status's and desk_runs' "what went wrong". An end is in its log
     * by the time the log was last written, so once [n] are later than that of the next log, no more are read.
     */
    fun lastEnds(n: Int): String {
        val latest = ArrayList<Long>()
        val read = crewRuns().withIndex().sortedByDescending { it.value.changed }.takeWhile { (_, r) ->
            (latest.size < n || latest.last() <= r.changed).also { reads ->
                if (reads) {
                    latest += r.snapshot.tasks.filter { it.state.ended }.map { it.endedAt ?: 0 }
                    latest.sortDescending()
                    while (latest.size > n) latest.removeAt(latest.lastIndex)
                }
            }
        }
        val ends = read.sortedBy { it.index }.flatMap { (_, r) -> r.snapshot.tasks.filter { it.state.ended }.map { r to it } }
            .sortedByDescending { it.second.endedAt ?: 0 }.take(n)
        if (ends.isEmpty()) return "  none\n"
        return ends.joinToString("") { (r, t) ->
            "- ${when0(t.endedAt ?: 0)} · crew ${r.conversation} · ${t.id} (${t.role}) ${t.state.word}${if (t.why.isNotBlank()) ": ${t.why.take(200)}" else ""}\n"
        }
    }

    private fun crewInFull(r: CrewRun): String = buildString {
        val s = r.snapshot
        append("Crew ${r.conversation}, the run begun ${when0(r.started)} (ai/crews/${r.conversation}/${r.file.name})\n")
        s.profile?.let { append("Profile: ${it.name.ifBlank { "(unnamed)" }}\n") }
        append("Spent: ${cost(s)}${if (s.unpriced) " (some calls unpriced)" else ""}${if (s.overrun.input + s.overrun.output > 0) " · after its budget's stop: ${s.overrun.input + s.overrun.output} tokens" else ""}\n")
        s.limit?.let { append("Budget: $it\n") }
        s.asking?.let { append("Its budget asks: $it\n") }
        if (s.over) append("The run is over.\n")
        s.tasks.forEach { t ->
            append("\n- ${t.id} · ${t.role} · ${t.state.word} · lane ${t.lane.ifBlank { "?" }}${if (t.model.isNotBlank()) " · model ${t.model}" else ""} · ${t.steps} steps\n")
            append("  parent ${t.parent} · spawned ${when0(t.spawnedAt)}${t.endedAt?.let { " · ended ${when0(it)}" } ?: ""} · ${t.spent.input + t.spent.output} tokens${t.spent.costUsd?.let { " · $" + "%.2f".format(it) } ?: ""}\n")
            append("  brief: ${t.brief.take(300)}\n")
            if (t.why.isNotBlank()) append("  END: ${t.why}\n")
            if (t.progress.isNotBlank()) append("  last progress: ${t.progress.take(200)}\n")
            if (t.part.isNotBlank()) append("  part: ${t.part}\n")
            t.waitingOn?.let { append("  waiting on the person: $it\n") }
            t.waitingFor?.let { append("  waiting for: $it\n") }
            if (!t.resumable) append("  its transcript passed its cap: not resumable\n")
            if (t.report.isNotBlank()) append("  report: ${t.report.take(600)}\n")
            val transcript = File(File(r.file.parentFile, t.id), "session.json")
            if (transcript.isFile) append("  transcript: ai/crews/${r.conversation}/${t.id}/session.json (${size(transcript.length())})\n")
        }
    }

    /** Whether [f]'s real place is inside the data folder and not refused: a link or a junction never leads a listing out. */
    private fun inside(f: File): Boolean = runCatching {
        val real = f.toPath().toRealPath()
        real.startsWith(root) && OperatorFiles.refusal(rel(real)) == null
    }.getOrDefault(false)

    /** An id as the app writes them: no separator, no `..`, nothing that leaves its folder (the review). */
    private fun safeId(id: String): Boolean = id.length in 1..128 && id != "." && id != ".." && id.all { it.isLetterOrDigit() || it == '.' || it == '_' || it == '-' }

    /** Every campaign's folder, the one touched last first. */
    private fun campaignFolders(): List<File> =
        File(ai(), "swarm").listFiles().orEmpty().filter { File(it, "campaign.json").isFile && inside(it) }.sortedByDescending { it.lastModified() }

    /** What the campaign in [d] tells the person while too many of its drafts wait for them ([ForReview]); empty while they do not. */
    private fun forReview(d: File): String {
        val held = ForReview.held(File(d, "drafts").listFiles().orEmpty().filter { inside(it) }.mapNotNull { f -> DraftCodec.read(runCatching { f.readText() }.getOrNull()) })
        if (!ForReview.full(held)) return ""
        return ForReview.words(stateOf(d), held)
    }

    /** Whether the campaign in [d] runs, is paused or was stopped: its log says (B1399); its file says only how it was made. */
    private fun stateOf(d: File): String =
        CampaignFold.fold(CampaignLog.read(runCatching { File(d, "log.jsonl").readText() }.getOrNull())) { "" }.state

    private fun toldOf(d: File): String = forReview(d).let { if (it.isEmpty()) "" else " · tells kai “$it”" }

    private fun campaign(id: String): String? {
        val d = runCatching { resolve("ai/swarm/$id/campaign.json") }.getOrNull()?.parent?.toFile() ?: return null
        val c = CampaignCodec.read(runCatching { File(d, "campaign.json").readText() }.getOrNull())
        return buildString {
            append("Campaign $id (ai/swarm/$id/): ${c?.name ?: "(unreadable)"} · deck ${c?.deck ?: "?"} · ${if (c == null) "?" else stateOf(d)} · made ${when0(c?.made ?: 0)} · desk ${c?.desk ?: "?"}${toldOf(d)}\n")
            listOf("log.jsonl" to 40, "journal.jsonl" to 40, "gates.jsonl" to 20).forEach { (name, n) ->
                val f = File(d, name)
                if (f.isFile) {
                    append("\n$name, the last $n lines:\n")
                    append(Untrusted.wrap("ai/swarm/$id/$name", textOf(f.toPath(), f.length(), n, null))).append('\n')
                }
            }
            File(d, "drafts").listFiles()?.let { append("\nDrafts waiting: ${it.size}\n") }
        }
    }

    private fun study(id: String): String? {
        val f = runCatching { resolve("ai/courses/$id/course.json") }.getOrNull()?.toFile()?.takeIf { it.isFile } ?: return null
        return "Course study $id (ai/courses/$id/course.json): ${studyLine(f)}\n\n" +
            Untrusted.wrap("ai/courses/$id/course.json", textOf(f.toPath(), f.length(), null, null).take(OperatorPaging.SIZE * 4))
    }

    /** A study's state off its file's plain fields, whatever the build that wrote it. */
    private fun studyLine(f: File): String = runCatching {
        val o = Json.parseToJsonElement(scrub(f.readText())).jsonObject
        val words = o.entries.filter { (_, v) -> v is JsonPrimitive && v.content.length < 120 }.take(12)
            .joinToString(" · ") { (k, v) -> "$k ${(v as JsonPrimitive).content}" }
        "$words · touched ${when0(f.lastModified())}"
    }.getOrElse { "unreadable (${it.message})" }

    // ---- crashes ----------------------------------------------------------------------------------------------------

    private fun crashes(input: JsonObject): Answer {
        val entries = CrashJournalWriter.entries(desk.data).sortedByDescending { it.at }
        val asked = ToolArgs.string(input, "fingerprint")
        if (asked != null) {
            val e = entries.firstOrNull { it.id == asked || it.fingerprint == asked }
                ?: entries.firstOrNull { it.id.startsWith(asked) || it.fingerprint.startsWith(asked) }
                ?: return Answer("No crash with the fingerprint $asked: desk_crashes with no input lists them.", error = true)
            val whole = buildString {
                append("Fingerprint ${e.id}: ${e.fingerprint}\n")
                append("Kind ${e.kind} · ${when0(e.at)} · version ${e.version} · ${e.system}\n")
                if (e.session.isNotBlank()) append("The launch of ${e.session}\n")
                if (e.thread.isNotBlank()) append("Thread: ${e.thread}\n")
                append("${e.headline}\n")
                if (e.page.isNotBlank()) append("Page in view: ${e.page}\n")
                if (e.running.isNotEmpty()) append("What ran:\n").append(e.running.joinToString("\n") { "- $it" }).append('\n')
                if (e.report.isNotBlank()) append("Native report: crashes/${e.report}\n")
                if (e.trace.isNotBlank()) append("\nTrace:\n${e.trace}\n")
                if (e.log.isNotEmpty()) append("\nThe log's last ${e.log.size} lines:\n").append(e.log.joinToString("\n")).append('\n')
            }
            return Answer(Untrusted.wrap("the crash journal's entry ${e.id}", page(whole, input)))
        }
        if (entries.isEmpty()) return Answer("No crashes kept. (The journal is crashes/ in the data folder; it began with Phase K.1b.)")
        val notes = ReleaseNotesFile.read(desk.data)
        val groups = entries.groupBy { it.id }.values.sortedByDescending { g -> g.maxOf { it.at } }
        val list = buildString {
            // The memory guard's entries are kept beside the crashes and are not counted as crashes (docs/PERFORMANCE.md §1).
            val guard = entries.count { it.kind == CrashEntry.GUARD }
            val crashed = entries.size - guard
            append("${groups.size} fingerprints, $crashed crashes kept" + (if (guard > 0) " and $guard memory-guard notes" else "") + " (newest ${CrashJournal.KEEP}); running ${desk.version}; ")
            append(if (notes.isEmpty()) "no release notes read yet (the updater keeps them when it checks).\n\n" else "${notes.size} releases' notes read.\n\n")
            groups.forEach { g ->
                val newest = g.maxBy { it.at }
                val perVersion = g.groupingBy { it.version }.eachCount().entries
                    .sortedWith { a, b -> AppVersion.parse(a.key).compareTo(AppVersion.parse(b.key)) }
                    .joinToString(", ") { "v${it.key} ×${it.value}" }
                append("- ${newest.id} · ${CrashStatus.of(newest.id, newest.fingerprint, g.map { it.version }, notes)} · ${newest.kind}\n")
                append("  ${newest.fingerprint}\n")
                append("  first ${when0(g.minOf { it.at })} · last ${when0(newest.at)} · $perVersion\n")
            }
        }
        return Answer(page(list, input))
    }

    // ---- status -----------------------------------------------------------------------------------------------------

    private suspend fun status(): String = buildString {
        append(desk.live())
        append("\nThe last ten ends:\n").append(lastEnds(10))
        val running = File(ai(), "swarm").listFiles().orEmpty().filter { inside(it) }
            .mapNotNull { d -> CampaignCodec.read(runCatching { File(d, "campaign.json").readText() }.getOrNull())?.takeIf { stateOf(d) == Campaign.RUNNING }?.let { d.name to it } }
        append("\nCampaigns marked running: ${if (running.isEmpty()) "none" else running.joinToString { "${it.first} (${it.second.name.ifBlank { it.second.deck }})" }}\n")
        append("Operator: ${desk.version}, this server since the app's own start; data ${desk.data.absolutePath}\n")
        // REDTEAM R10: the launch's stamp and the server's, apart.
        val alive = runCatching { OperatorAlive.decode(File(File(desk.data, OperatorLog.FOLDER), "alive.json").readText()) }.getOrNull()
        append(
            if (alive == null) "alive.json: none this launch\n"
            else "alive.json: ${alive.version} running since ${when0(alive.at)}; server " +
                (if (alive.serverAt > 0) "open since ${when0(alive.serverAt)} on port ${alive.port}" else "not open yet") + "\n",
        )
    }

    // ---- words ------------------------------------------------------------------------------------------------------

    private fun cost(s: CrewSnapshot): String =
        "${s.spent.input + s.spent.output} tokens" + (s.spent.costUsd?.let { " · $" + "%.2f".format(it) } ?: "")

    private fun when0(ms: Long): String = if (ms <= 0) "?" else STAMP.format(Instant.ofEpochMilli(ms))

    private fun size(n: Long): String = when {
        n < 1024 -> "$n B"
        n < 1024 * 1024 -> "${n / 1024} KB"
        else -> "%.1f MB".format(n / 1048576.0)
    }

    private fun globToRegex(g: String): String = buildString {
        g.forEach { c ->
            when (c) {
                '*' -> append(".*")
                '?' -> append('.')
                else -> append(Regex.escape(c.toString()))
            }
        }
    }

    companion object {
        /** Pictures kept for compare_to. */
        const val SHOTS_KEPT = 6

        const val WITHHELD = Withheld.KEY

        /** How much of a text is gone over for keys at a time, in characters. */
        private const val MAX_TEXT = 32L * 1024 * 1024
        private const val TAIL_START = 16 * 1024
        private const val TAIL_READ = 4L * 1024 * 1024
        private const val MAX_PICTURE = 40L * 1024 * 1024
        private val PICTURES = setOf("png", "jpg", "jpeg", "gif", "webp", "bmp")
        private val STAMP = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss").withZone(ZoneId.systemDefault())
        private val DAY = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm").withZone(ZoneId.systemDefault())
    }
}
