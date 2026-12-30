package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.files.WholeBatch
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.neue.sync.KeptAside
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog

import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.Unsent
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.neue.sync.SyncStores
import com.kaiharimoto.mastertool.core.sync.Sync
import kotlinx.serialization.json.Json
import java.io.File
import java.util.concurrent.ConcurrentHashMap

/**
 * Ai's folder, `<data>/ai`: the memory files, the skills it wrote, the saved
 * conversations — markdown and JSON the person can open, read and edit (Settings →
 * Ai → What it knows opens the folder). Every write is whole-file and atomic, so a
 * crash mid-write leaves the last good copy.
 *
 * ```
 * ai/SOUL.md  USER.md  MEMORY.md
 * ai/decks/<deck id>.md   ai/webs/<web id>.md
 * ai/skills/<name>/SKILL.md
 * ai/sessions/<id>.json
 * ```
 *
 * Not here since 1.0.99: the keys (`<data>/secrets/`, [SecretFiles]) and the CLIs' working folder
 * (`<data>/cli-run/`, [CliRun]), which until 1.0.98 were `ai/credentials.*` and `ai/run/`.
 */
class AiFiles(val root: File) {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }

    /**
     * [path] in Ai's folder. One that begins "../" is beside it, and is found though that folder is not there yet: a Shootout's
     * rubric before Ai has kept anything (B688).
     */
    fun file(path: String): File = if (path.startsWith("../")) File(root.absoluteFile.parentFile, path.removePrefix("../")) else File(root, path)

    /** The files that were there and did not read the last time they were asked for ([write]). */
    private val unread = ConcurrentHashMap.newKeySet<String>()

    /** How a file's words are read: a test's way to make one fail. */
    @Volatile internal var words: (File) -> String = { it.readText() }

    /** What [path] says; null when it is not there, or when it is and cannot be read, which [write] remembers. */
    fun read(path: String): String? {
        val file = file(path)
        if (file.isFile) {
            runCatching { words(file) }.onSuccess {
                unread.remove(path)
                return it
            }
        }
        if (file.isFile) unread.add(path) else unread.remove(path)
        return null
    }

    /**
     * [read], for one who goes on to write [path] from what it says: [UnreadableFile] when it is there and cannot be read, so
     * what is written never starts from nothing, whoever else reads the file meanwhile ([unread] is the path's, not a reader's).
     * Another program may hold a file for a moment (Windows, a cloud's folder), so it is asked for a few times.
     */
    fun readToChange(path: String): String? {
        for (again in 1..TRIES) {
            read(path)?.let { return it }
            if (!file(path).isFile) return null
            if (again < TRIES) Thread.sleep(TRY_AGAIN_MS)
        }
        throw UnreadableFile(path)
    }

    /**
     * [readToChange] as [decode] makes it, [UnreadableFile] too when that makes nothing of it: damaged, or a newer version's,
     * it is not an empty one, and what is written from nothing would take its place (B660).
     */
    fun <T : Any> readToChange(path: String, decode: (String?) -> T?): T = decode(readToChange(path)) ?: throw UnreadableFile(path, again = false)

    /** Whether [path] is there and cannot be read, asked now: never to be taken for one that is not there. */
    fun unreadable(path: String): Boolean = try {
        readToChange(path)
        false
    } catch (e: UnreadableFile) {
        true
    }

    /**
     * [text] put in [path]'s place, whole. A file that is there and did not read when it was last asked for is never written
     * over (B428): whoever writes took it for empty, and what it held would be gone. It throws [UnreadableFile] and leaves
     * the file as it is, until it has been read. [whole] is for a writer that holds all of the file itself, and [batch] for
     * one that wrote it ahead with others.
     */
    @Synchronized
    fun write(path: String, text: String, whole: Boolean = false, batch: WholeBatch? = null) {
        if (!whole && path in unread) {
            // Within reach again, the next try reads it first; this one is refused all the same.
            read(path)
            if (file(path).isFile) throw UnreadableFile(path)
        }
        // In one step, the old file replaced (1.1.52: on Windows a rename onto a file fails, and the delete before the second try
        // left no file at all for a moment — a course read then was gone).
        if (batch != null) batch.put(file(path), text.encodeToByteArray()) else file(path).writeWhole(text)
        unread.remove(path)
    }

    /** [path] put back as [text], or taken away when that is null: refused as [write] is, since what is there is not known. */
    @Synchronized
    fun putBack(path: String, text: String?) {
        if (text != null) return write(path, text)
        if (path in unread && file(path).isFile) throw UnreadableFile(path)
        delete(path)
    }

    /** [text] put in [path]'s place only while it still says [was], what [text] was made from; whether it did. In one step. */
    @Synchronized
    fun writeOver(path: String, was: String?, text: String): Boolean {
        if (readToChange(path) != was) return false
        write(path, text)
        return true
    }

    fun delete(path: String) {
        val target = file(path)
        target.delete()
        // A skill's folder goes with its SKILL.md, so a skill undone leaves nothing behind.
        if (Skills.isPath(path)) target.parentFile?.takeIf { it.list()?.isEmpty() == true }?.delete()
    }

    // ---- memory -------------------------------------------------------------

    fun soul(name: String): String {
        val stored = read(Persona.FILE) ?: return Persona.default(name).also { if (Persona.FILE !in unread) write(Persona.FILE, it) }
        // 1.0.43–1.0.45 wrote the British "duelling"; kai's app speaks American English (1.0.46).
        if ("uelling" !in stored) return stored
        return stored.replace("duelling", "dueling").replace("Duelling", "Dueling").also { write(Persona.FILE, it) }
    }

    fun memory(kind: MemoryKind, id: String? = null, name: String): MemoryDoc =
        read(AiMemory.path(kind, id))?.let(AiMemory::parse) ?: MemoryDoc.blank(AiMemory.title(kind, name))

    /** [memory], or [UnreadableFile] when its file is there and cannot be read: what a change starts from. */
    fun memoryToChange(kind: MemoryKind, id: String? = null, name: String): MemoryDoc {
        return readToChange(AiMemory.path(kind, id))?.let(AiMemory::parse) ?: MemoryDoc.blank(AiMemory.title(kind, name))
    }

    fun save(kind: MemoryKind, id: String?, doc: MemoryDoc) = write(AiMemory.path(kind, id), doc.render())

    /** The entries of a memory file as the prompt shows them, or empty. */
    fun entries(kind: MemoryKind, id: String? = null): String =
        read(AiMemory.path(kind, id))?.let { AiMemory.parse(it).entries.joinToString("\n") { e -> "- $e" } }.orEmpty()

    /** Every memory file, for the person to see what Ai knows. */
    fun memoryFiles(): List<File> = buildList {
        listOf(Persona.FILE, MemoryKind.USER.file, MemoryKind.AGENT.file).map(::file).filter { it.isFile }.forEach(::add)
        listOf("decks", "guides", "webs", PlaybookPaths.DIR).forEach { dir -> file(dir).listFiles { f -> f.extension == "md" }?.sortedBy { it.name }?.forEach(::add) }
    }

    // ---- Fine Tuning's reports (1.0.54) --------------------------------------

    /** Every report filed on [deckId], oldest first. */
    fun reports(deckId: String): List<SessionReport> =
        ReportLog.read(read(ReportLog.path(deckId)))

    fun addReport(report: SessionReport) = write(
        ReportLog.path(report.deckId),
        ReportLog.write(ReportLog.add(readToChange(ReportLog.path(report.deckId), ReportLog::readOrNull), report)),
    )

    fun deleteReports(deckId: String) {
        delete(ReportLog.path(deckId))
        // Ai's proposals for the deck go with it (Phase G, G.9).
        delete(ProposalPaths.of(deckId))
        // The guide's proofs go with its deck (1.0.98).
        delete(Ledger.path(deckId))
        // Its playbook too (1.1.43), the data and its words.
        delete(PlaybookPaths.of(deckId))
        delete(PlaybookPaths.of(deckId).removeSuffix(".json") + ".md")
    }

    /**
     * Everything Ai learned about [deckId] gone with it (W.1a): one list, [DeckLearning.paths], the exam's unfinished
     * sittings found in its folder — the two deletions each kept a copy of the list before, and exams stayed behind.
     */
    fun deleteLearning(deckId: String) {
        DeckLearning.paths(deckId, file(ExamLog.DIR).list()?.toList().orEmpty()).forEach(::delete)
        DeckLearning.folders(deckId).forEach { runCatching { file(it).deleteRecursively() } }
        // Its seminars' sound and working copies, kept on this device beside Ai's folder (kai, 2026-12).
        root.parentFile?.let { data -> runCatching { File(data, SeminarPaths.audioDir(deckId)).deleteRecursively() } }
    }

    /** Everything Ai remembers gone: memory, skills it wrote, conversations. The folder stays. How many files would not go. */
    fun forgetEverything(): Int {
        val own = listOf(Persona.FILE, MemoryKind.USER.file, MemoryKind.AGENT.file)
        val aside = root.absoluteFile.parentFile?.let { File(it, "${KeptAside.FOLDER}/ai") }
        // As they stand now: what a crew's writer still puts there meanwhile it takes away itself. A folder that cannot be read is one.
        val there = (own.map(::file) + DeckLearning.FORGOTTEN.map(::file) + listOfNotNull(aside)).flatMap(::standing)
        own.forEach(::delete)
        // The playbooks and the guides' proofs are what Ai learned too (1.1.52: they stayed); exams and crews too (W.1a).
        // A folder another thread is emptying too (the crews' writer, O.3's forget) can trip one walk: a second goes on.
        DeckLearning.FORGOTTEN.forEach { f -> repeat(2) { runCatching { SyncStores.empty(file(f)) } } }
        // The other versions sync put aside of Ai's own files (B900) hold what they held.
        runCatching { aside?.deleteRecursively() }
        listed.clear()
        // On Windows a virus scanner or the search index holds a file for a blink.
        var left = there.flatMap(::standing)
        repeat(3) {
            if (left.isEmpty()) return 0
            Thread.sleep(50)
            left.forEach { f -> if (f.isDirectory) runCatching { SyncStores.empty(f) } else f.delete() }
            left = left.flatMap(::standing)
        }
        return left.size
    }

    /** What stands at [at] and below, a folder at a time: one that does not list, as while its writer empties it, keeps no other from being seen. */
    private fun standing(at: File): List<File> = when {
        at.isDirectory -> at.listFiles()?.flatMap(::standing) ?: listOf(at)
        at.exists() && at.name != Sync.STORE_MARK -> listOf(at)
        else -> emptyList()
    }

    // ---- skills -------------------------------------------------------------

    fun ownSkills(): List<Skill> = file("skills").listFiles { f -> f.isDirectory }?.mapNotNull { dir ->
        File(dir, "SKILL.md").takeIf { it.isFile }?.let { Skills.parse(it.readText(), dir.name) }
    }.orEmpty()

    fun saveSkill(skill: Skill) = write(Skills.path(skill.name), skill.render())

    /** The paths of the skills Ai wrote, for a review to compare and an Undo to put back. */
    fun skillPaths(): List<String> = file("skills").listFiles { f -> f.isDirectory }
        ?.filter { File(it, "SKILL.md").isFile }
        ?.map { Skills.path(it.name) }
        ?.sorted()
        .orEmpty()

    fun deleteSkill(name: String) {
        file("skills/${Skills.slug(name)}").deleteRecursively()
    }

    // ---- conversations -------------------------------------------------------

    fun saveSession(session: AiSession) {
        val path = "sessions/${AiMemory.safeId(session.id)}.json"
        write(path, json.encodeToString(AiSession.serializer(), session), whole = true)
        // The list's line for it, from the conversation in hand rather than read back.
        val f = file(path)
        listed[f.name] = Listed(f.lastModified(), f.length(), SessionSummary.of(session))
    }

    fun loadSession(id: String): AiSession? =
        read("sessions/${AiMemory.safeId(id)}.json")?.let { runCatching { json.decodeFromString(AiSession.serializer(), it) }.getOrNull() }

    /** A conversation's file, read; null where it does not read. */
    fun sessionOf(text: String): AiSession? = runCatching { json.decodeFromString(AiSession.serializer(), text) }.getOrNull()

    /** Whether [session] is what its file says, and nothing more. */
    fun isAsKept(session: AiSession): Boolean {
        fun said(s: AiSession) = json.encodeToString(AiSession.serializer(), s)
        return loadSession(session.id)?.let { said(it) == said(session) } == true
    }

    /** What was half written to Ai when the app was last left (B790). */
    fun unsent(): Unsent {
        val text = read(Unsent.PATH)
        if (text == null && file(Unsent.PATH).isFile) return Unsent.unreadable()
        return Unsent.read(text) { file("sessions/${AiMemory.safeId(it)}.json").isFile }
    }

    /** [all] of it written, its owner's alone to read; no file where there is none. */
    @Synchronized
    fun keepUnsent(all: Unsent.Kept) {
        val target = file(Unsent.PATH)
        if (all.isEmpty) return delete(Unsent.PATH)
        val temp = File(target.parentFile, "." + target.name + ".tmp")
        OwnerOnly.writeText(temp, Unsent.write(all))
        WholeFiles.place(temp, target)
    }

    fun deleteSession(id: String) {
        delete("sessions/${AiMemory.safeId(id)}.json")
        listed.remove("${AiMemory.safeId(id)}.json")
        file("images/${AiMemory.safeId(id)}").deleteRecursively()
        // Its crew's logs go with it (O.1's review), but for the writes that wait for the person's Keep: what they put in Ai's
        // knowledge stands there still. They go as the last of them is decided ([CrewReviews]).
        val crew = file("${CrewLog.FOLDER}/${AiMemory.safeId(id)}")
        val path = CrewReview.path(id)
        val was = runCatching { readToChange(path) }
        val left = was.map(CrewReview::left)
        if (left.isSuccess && left.getOrNull() == null) {
            crew.deleteRecursively()
        } else {
            val mark = CrewReview.deleted(id)
            write(mark, "{}")
            crew.listFiles().orEmpty().filter { it != file(path) && it != file(mark) }.forEach { it.deleteRecursively() }
            left.getOrNull()?.takeIf { it != was.getOrNull() }?.let { write(path, it) }
        }
    }

    // ---- pictures (1.0.55) ----------------------------------------------------

    /**
     * A picture the person attached, kept for the conversation [sessionId] under
     * `images/<session>/<sha1>.<ext>` and named in the turn by that path; the same picture
     * twice is one file.
     */
    fun putImage(sessionId: String, bytes: ByteArray, mime: String, width: Int, height: Int): Part.Image {
        val sha = java.security.MessageDigest.getInstance("SHA-1").digest(bytes).joinToString("") { "%02x".format(it) }
        val ext = when (mime) {
            "image/png" -> "png"
            "image/webp" -> "webp"
            "image/gif" -> "gif"
            else -> "jpg"
        }
        val path = "images/${AiMemory.safeId(sessionId)}/$sha.$ext"
        val target = file(path)
        if (!target.isFile) {
            target.parentFile?.mkdirs()
            target.writeBytes(bytes)
        }
        return Part.Image(path, mime, width, height)
    }

    private val encoded = object : LinkedHashMap<String, String>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, String>?) = size > 24
    }

    /** [turns] with each picture's bytes put in, as its wire sends them; a picture whose file is gone is left empty. */
    fun hydrate(turns: List<ChatTurn>): List<ChatTurn> = turns.map { turn ->
        if (turn.parts.none { it is Part.Image }) {
            turn
        } else {
            turn.copy(parts = turn.parts.map { p ->
                if (p is Part.Image) p.copy(data = imageData(p.file)) else p
            })
        }
    }

    private fun imageData(path: String): String? = synchronized(encoded) {
        encoded[path] ?: imageBytes(path)?.let { java.util.Base64.getEncoder().encodeToString(it) }?.also { encoded[path] = it }
    }

    /** A picture's bytes, for drawing it in the chat. */
    fun imageBytes(path: String): ByteArray? = PictureFiles.ofConversation(root, path)?.let { f -> runCatching { f.readBytes() }.getOrNull() }

    /**
     * The saved conversations as the history lists them, newest first (1.0.92): each file read once and
     * remembered by its size and time, so opening the list reads only what changed since — the whole of
     * every conversation was decoded on the main thread each time. [warm] reads them ahead, off it.
     */
    fun summaries(): List<SessionSummary> = file("sessions").listFiles { f -> f.extension == "json" }
        ?.mapNotNull { f -> summary(f) }
        ?.sortedByDescending { it.updatedAt }
        .orEmpty()

    private fun summary(f: File): SessionSummary? {
        val modified = f.lastModified()
        val length = f.length()
        val known = listed[f.name]
        if (known != null && known.modified == modified && known.length == length) return known.summary
        val summary = runCatching { SessionSummary.of(json.decodeFromString(AiSession.serializer(), f.readText())) }.getOrNull()
        listed[f.name] = Listed(modified, length, summary)
        return summary
    }

    /** Reads the list ahead (off the main thread), so it opens at once. */
    fun warm() {
        summaries()
    }

    private class Listed(val modified: Long, val length: Long, val summary: SessionSummary?)

    /** By file name; null for a file that did not read. Written from the save thread and read from the main one. */
    private val listed = ConcurrentHashMap<String, Listed>()

    /**
     * The saved conversations Ai may read back (the review of 46658159): every reader of stored conversations on Ai's behalf
     * goes through this one filter, never [sessions] (`SessionReadersLawTest`).
     */
    fun sessionsForAi(): List<AiSession> = sessions().filter { AiSession.readableByAi(it) }

    /** The saved conversations, newest first: id, title, when. Read lazily, turns and all, only when opened. */
    fun sessions(): List<AiSession> = file("sessions").listFiles { f -> f.extension == "json" }
        ?.mapNotNull { f -> runCatching { json.decodeFromString(AiSession.serializer(), f.readText()) }.getOrNull() }
        ?.sortedByDescending { it.updatedAt }
        .orEmpty()
}

/** A file of Ai's that could not be read ([com.kaiharimoto.neue.platform.UnreadableFile]). */
typealias UnreadableFile = com.kaiharimoto.neue.platform.UnreadableFile

/** How often a file that is there is asked for before it counts as one that cannot be read, and how far apart. */
private const val TRIES = 3
private const val TRY_AGAIN_MS = 40L

/** One saved conversation as the history shows it: what its line needs, not its turns. */
class SessionSummary(val id: String, val title: String, val updatedAt: Long, val mode: String, val messages: Int) {
    companion object {
        fun of(s: AiSession) = SessionSummary(s.id, s.title, s.updatedAt, s.mode, s.turns.count { it.role == Role.USER && !it.isToolResults })
    }
}
