package com.kaiharimoto.neue.ai.crew

import kotlinx.serialization.json.Json
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.ListSerializer
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.KnowledgeReach
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import java.util.concurrent.ConcurrentHashMap
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.ReviewTargets
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.files.WholeBatch
import com.kaiharimoto.neue.ai.AiCodeTools
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.UnreadableFile
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.sync.SyncStores
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext

/**
 * What one call of `reader_guide` wrote, for the crew's review: the book as it read it and as it left it. In the call's own
 * context, with the deck the call was judged on, so a deck opened meanwhile never becomes the one written.
 */
class BookWrite(val deck: String) : AbstractCoroutineContextElement(BookWrite) {
    @Volatile var before: String? = null
    @Volatile var after: String? = null

    companion object Key : CoroutineContext.Key<BookWrite>
}

/**
 * The crew-wide review in the app (O.4c): each write an agent made to what it claimed, recorded with its undo as it was
 * made (`<data>/ai/crews/<conversation>/wrote.json`, this device's), offered for Keep or Undo by task, kept as it stands
 * when the conversation's next crew begins.
 */
class CrewReviews(private val ai: AiState) {
    /** One lock for the review's files: their reads and writes are short, and settle takes it from a plain call. */
    private val lock = Any()

    /** Bumped on every change: the review's dialog and the tray read it. */
    var revision by mutableIntStateOf(0)
        private set

    /** What a write by [tool] on [resource] changes, as the review keeps it: the file and its kind, or null (not reviewed). */
    fun target(tool: String, resource: String): Pair<String, String>? = ReviewTargets.target(tool, resource)

    /** The texts of [resources]' files now: taken before a write, to compare after. */
    fun snapshot(tool: String, resources: List<String>): Map<String, String?> =
        resources.mapNotNull { r -> target(tool, r)?.first?.let { r to ai.files.readToChange(it) } }.toMap()

    /** After [tool] by [agent] wrote: each of [before]'s files compared, and what changed kept for the review. */
    fun wrote(agent: CrewRun, tool: String, words: String, before: Map<String, String?>, book: BookWrite? = null) =
        wrote(agent.crew, agent.task, agent.role.name, tool, words, before, book)

    /**
     * After [tool] by the root of [crew] wrote (kai, 2026-12-08: "I want it all to be autonomous"): kept for the review as the
     * task [CrewEntry.ROOT], as an agent's write is — a Keep or Undo row, and a write after the root read outside waits for a
     * Keep ([CrewReview.settle] never keeps it).
     */
    fun wroteRoot(crew: String, tool: String, words: String, before: Map<String, String?>, book: BookWrite? = null) =
        wrote(crew, CrewEntry.ROOT, CrewEntry.ROOT, tool, words, before, book)

    /** [book] is what `reader_guide` itself read and wrote, under the book's lock: another's chapter written beside it is never put down to it. */
    private fun wrote(crew: String, task: String, role: String, tool: String, words: String, before: Map<String, String?>, book: BookWrite?) = synchronized(lock) {
        val path = CrewReview.path(crew)
        var all = ai.files.readToChange(path, CrewReview::readable)
        before.forEach { (resource, was) ->
            val (file, kind) = target(tool, resource) ?: return@forEach
            val now = if (kind == CrewWrite.BOOK) book?.after ?: return@forEach else ai.files.readToChange(file)
            val base = CrewWrite(
                (all.maxOfOrNull { it.n } ?: 0) + 1, task, role, tool, resource, words.take(300), System.currentTimeMillis(), file, kind,
                outside = outsideOf(crew, task),
            )
            val w = when (kind) {
                CrewWrite.MEMORY -> CrewReview.memory(base, was, now)
                CrewWrite.BOOK -> CrewReview.book(base, book?.before, now)
                CrewWrite.PLAYBOOK -> {
                    val deck = resource.substringAfter(':')
                    CrewReview.playbook(base, PlaybookCodec.read(was, deck), PlaybookCodec.read(now, deck))
                }
                else -> CrewReview.file(base, was, now)
            }
            if (w != null) all = all + w
        }
        put(crew, all)
    }

    // ---- O.4d: what each task read from outside -------------------------------------------------------------------

    private val taintJson = Json { ignoreUnknownKeys = true }

    /** The record's key that says this desk watched the conversation from its start ([begunHere]). */
    private val DESK = "@desk"
    /** The record's key for what this desk does not know of the conversation ([Unwatched] names): kept apart from any task's. */
    private val UNKNOWN = "@unknown"
    /** The record's key for what every task of it is to be read as having read: its record did not read as it was deleted. */
    private val ALL = "@all"
    /**
     * Conversations begun here in this run of the app, marked the moment they are made (the review of G2, C): before anything
     * can spawn, while the record's `@desk` is still being written off the frame thread.
     */
    private val here: MutableSet<String> = ConcurrentHashMap.newKeySet()
    /**
     * What is not in its conversation's record yet, as the record would have it: the disk refused it, or the record did not read
     * just then. Read with the record, and written as soon as it can be. Touched under [lock] alone.
     */
    private val unwritten = HashMap<String, Map<String, List<String>>>()
    /**
     * Conversations deleted here in this run of the app. Their records went with them, and an agent of theirs may be in the
     * middle of a step: what each had read stays in [unwritten]. Touched under [lock] alone.
     */
    private val ended = HashSet<String>()
    private val taintSer = MapSerializer(String.serializer(), ListSerializer(String.serializer()))

    private fun taintPath(conversation: String) = "${CrewLog.FOLDER}/${AiMemory.safeId(conversation)}/outside.json"

    /**
     * The file's reading: its map (none when there is no file), or null when it is there and cannot be read — unknown, so
     * read as tainted (the review of G2, C(c)), never as nothing read.
     */
    private fun read(conversation: String): Map<String, List<String>>? {
        val text = runCatching { ai.files.readToChange(taintPath(conversation)) }.getOrElse { return null } ?: return emptyMap()
        return runCatching { taintJson.decodeFromString(taintSer, text) }.getOrNull()
    }

    /**
     * What [task] read from outside the app so far, or nothing: its real reads, as on 1.2.20, which crew review and Heavy Swarm
     * read. A record that cannot be read is tainted for every task (the review of G2, C(c)), with what it read since. Where the
     * conversation began is not here: that is [unknownOf], Claude's alone.
     */
    fun outsideOf(conversation: String, task: String): List<String> {
        val (all, more) = known(conversation)
        val read = if (all == null) listOf(Taint.UNREADABLE) else all[task].orEmpty()
        return listOfNotNull(all?.get(ALL), more[ALL], more[task]).fold(read, Taint::add)
    }

    /**
     * What this desk does not know of [conversation] (the review of G2, C, scope (b)): not begun here, or arrived from another
     * device (carried on by Start fresh). Read only where Claude at the desk reads or decides — [forClaude] and the operator's
     * Keep — never by crew review or Heavy Swarm.
     */
    fun unknownOf(conversation: String): Set<Unwatched> {
        val (all, more) = known(conversation)
        val begun = conversation in here || (all != null && DESK in all)
        val marked = (all?.get(UNKNOWN).orEmpty() + more[UNKNOWN].orEmpty()).mapNotNull { Unwatched.named(it) }
        return buildSet {
            if (!begun) add(Unwatched.NOT_BEGUN_HERE)
            addAll(marked)
        }
    }

    /** What Claude at the desk reads as [conversation]'s taint: its root's real reads, then what this desk does not know. */
    fun forClaude(conversation: String): List<String> = Unwatched.forClaude(outsideOf(conversation, CrewEntry.ROOT), unknownOf(conversation))

    /**
     * [conversation] was begun on this desk, said the moment it is made (the review of G2, C): in memory at once, so a spawn
     * that follows already sees it; [begunHere] writes the record's mark, off the frame thread.
     */
    fun markHere(conversation: String) {
        here += conversation
    }

    /** [conversation] was begun on this desk: marked at once ([markHere]) and in its record, which every later run reads. */
    fun begunHere(conversation: String) {
        synchronized(lock) {
            // One that is gone by now, its mark still on its way, is not begun again.
            if (conversation in ended && !kept(conversation)) return
            here += conversation
            val all = read(conversation) ?: return
            if (DESK in all) return
            ai.files.write(taintPath(conversation), taintJson.encodeToString(taintSer, all + (DESK to emptyList())))
        }
    }

    /**
     * [to] carries a summary of [from] (Start fresh, `carriedFrom`): what [from]'s root had read from outside is [to]'s root's
     * too, and what this desk does not know of [from] is not known of [to] either (the review of G2, C(b)), each its own value.
     */
    fun carry(from: String, to: String) {
        taint(to, CrewEntry.ROOT, outsideOf(from, CrewEntry.ROOT))
        unknown(to, unknownOf(from))
    }

    /** [conversation]'s file arrived from another device: what was read there is not known here (the review of G2, C(a)). */
    fun arrived(conversation: String) {
        unknown(conversation, setOf(Unwatched.ARRIVED))
    }

    /** The same of several, each in a record of its own, their files waited for together. Which of them are marked. */
    suspend fun arrived(conversations: List<String>): List<String> = WholeBatch().use { batch ->
        val mark = mapOf(UNKNOWN to listOf(Unwatched.ARRIVED.name))
        batch.ahead(
            conversations.mapNotNull { c ->
                val text = synchronized(lock) { read(c)?.let { was -> joined(was, unwritten[c].orEmpty() + mark).takeIf { it != was } } }
                text?.let { ai.files.file(taintPath(c)) to taintJson.encodeToString(taintSer, it).encodeToByteArray() }
            }.toMap(),
        )
        conversations.filter { c -> runCatching { add(c, UNKNOWN, mark.getValue(UNKNOWN), batch) }.isSuccess }
    }

    private fun unknown(conversation: String, more: Set<Unwatched>) {
        if (more.isNotEmpty()) add(conversation, UNKNOWN, more.map { it.name })
    }

    /** [task] read [sources] from outside: every write it makes from now waits for the person's Keep. */
    fun taint(conversation: String, task: String, sources: List<String>) = synchronized(lock) {
        if (sources.isEmpty()) return@synchronized
        try {
            add(conversation, task, sources)
        } finally {
            runCatching { onTaint?.invoke(conversation, sources) }
        }
    }

    /**
     * [task]'s provider ran [name] on its own side, or a command-line app a tool of its own (`ToolSeen`): what it read there never
     * passes through the app, so where it may have read outside ([Taint.providerReads]) the task is marked by it.
     */
    fun providerRan(conversation: String, task: String, name: String, summary: String) {
        if (Taint.providerReads(name)) taint(conversation, task, listOf(OneLine.of("${Taint.PROVIDER_WEB}: $name $summary")))
    }

    /** [more] put under [key]: in the record, or kept until it can be. What refuses to be written is thrown, and kept. */
    private fun add(conversation: String, key: String, more: List<String>, batch: WholeBatch? = null) = synchronized(lock) {
        val waiting = unwritten[conversation].orEmpty()
        unwritten[conversation] = waiting + (key to Taint.add(waiting[key].orEmpty(), more))
        put(conversation, batch)
    }

    /**
     * What waits to be written put into its record, where that reads. One that does not is left as it is: everything in it reads
     * as tainted ([outsideOf]), and a fresh one in its place would forget it.
     */
    private fun put(conversation: String, batch: WholeBatch? = null) {
        val more = unwritten[conversation] ?: return
        // A deleted one's record is not begun again.
        if (conversation in ended && !kept(conversation)) return
        val was = read(conversation) ?: return
        val all = joined(was, more)
        if (all != was) ai.files.write(taintPath(conversation), taintJson.encodeToString(taintSer, all), batch = batch)
        unwritten.remove(conversation)
    }

    private fun joined(was: Map<String, List<String>>, more: Map<String, List<String>>) =
        more.entries.fold(was) { to, (key, sources) -> to + (key to Taint.add(to[key].orEmpty(), sources)) }

    /** The record, or null where it does not read, and what is still to be written into it. */
    private fun known(conversation: String): Pair<Map<String, List<String>>?, Map<String, List<String>>> = synchronized(lock) {
        // Refused still, it goes on waiting, and is read from here.
        runCatching { put(conversation) }
        read(conversation) to unwritten[conversation].orEmpty()
    }

    /**
     * Told of every outside read as it is recorded (the on-path review): Heavy Swarm puts it on the unit's draft at once, so
     * a unit the app stopped mid-run carries its taint on — never only at its end.
     */
    @Volatile var onTaint: ((conversation: String, sources: List<String>) -> Unit)? = null

    /** [task] read the reports of [read] (its own agents): their outside sources are its too, an unreadable record's included. */
    fun inherit(conversation: String, task: String, read: List<String>) {
        taint(conversation, task, read.flatMap { outsideOf(conversation, it) })
    }

    /**
     * [task] was given what is in [reach] of Ai's knowledge: the sources of every tainted write still waiting there are its too,
     * whichever conversation wrote it, and so are those of every one waiting in its own. A record that does not read is a source
     * of its own. What the reader is told of it, or nothing ([KnowledgeReach.words]).
     */
    fun launder(conversation: String, task: String, reach: KnowledgeReach): String {
        val mine = AiMemory.safeId(conversation)
        val records = waitingWrites()
        val others = records.flatMap { (of, all) -> all.orEmpty().filter { of != mine || it.task != task }.map { (of == mine) to it } }
        val given = others.filter { (own, w) -> own || reach.holds(w) }.map { it.second }
        val unreadable = records.filter { (of, all) -> all == null && (of == mine || !reach.isEmpty) }.keys.toList()
        taint(conversation, task, given.flatMap { it.outside } + unreadable.map(Taint::unreadableWaiting))
        return KnowledgeReach.words(given.filter(reach::holds), unreadable)
    }

    /** A conversation's record as it was last read: when it was written and how long it is, and its tainted writes that wait. */
    private class Held(val at: Long, val size: Long, val waiting: List<CrewWrite>?)

    private val held = HashMap<String, Held>()

    /**
     * Every conversation's tainted writes that wait, by its folder's name; null for a record that does not read. One that has
     * not changed since it was last asked for is not read again.
     */
    private fun waitingWrites(): Map<String, List<CrewWrite>?> = synchronized(lock) {
        val names = ai.files.file(CrewLog.FOLDER).list().orEmpty().sorted()
        held.keys.retainAll(names.toSet())
        names.mapNotNull { name ->
            val path = CrewReview.path(name)
            val file = ai.files.file(path)
            if (!file.isFile) {
                held.remove(name)
                return@mapNotNull null
            }
            val (at, size) = file.lastModified() to file.length()
            val now = held[name]?.takeIf { it.at == at && it.size == size && it.waiting != null } ?: Held(
                at, size,
                runCatching { ai.files.readToChange(path) }.getOrNull()?.let(CrewReview::readable)?.filter { it.pending && it.tainted },
            ).also { held[name] = it }
            name to now.waiting
        }.toMap()
    }

    /** [conversation]'s record written, and read again when it is next asked for. */
    private fun put(conversation: String, all: List<CrewWrite>) {
        held.remove(AiMemory.safeId(conversation))
        val text = CrewReview.write(all)
        val mark = CrewReview.deleted(conversation)
        // A deleted conversation's stays for as long as one write of it waits ([AiFiles.deleteSession]), and goes with the last.
        if (!kept(conversation) && (conversation in ended || ai.files.file(mark).isFile)) {
            val left = CrewReview.left(text)
            if (left == null) {
                ai.files.file(mark).parentFile.deleteRecursively()
            } else {
                ai.files.write(mark, "{}")
                ai.files.write(CrewReview.path(conversation), left)
            }
        } else {
            ai.files.write(CrewReview.path(conversation), text)
        }
        revision++
    }

    /** Whether [conversation] is there to be opened. One that was deleted is again, when it comes from another device or a backup. */
    private fun kept(conversation: String): Boolean = ai.files.file("sessions/${AiMemory.safeId(conversation)}.json").isFile

    /** Whether [conversation] is kept nowhere any more, by the person's Delete here or on another device. */
    private fun deleted(conversation: String): Boolean = conversation !in here && ai.session?.id != conversation && !kept(conversation)

    /** The deleted conversations of which a write still waits for the person, who finds them behind the panel's More. */
    fun leftBehind(): List<String> = waitingWrites().filter { (of, all) -> !all.isNullOrEmpty() && deleted(of) }.keys.toList()

    /**
     * [conversation] deleted here, with its crew's files but for the writes that wait. What its tasks read from outside is
     * remembered while the app runs: one still in the middle of a step writes as the reader it is.
     */
    fun delete(conversation: String) = synchronized(lock) {
        ends(conversation)
        ai.files.deleteSession(conversation)
        here -= conversation
        revision++
    }

    /**
     * Everything is forgotten, [crews] being those open in the app: every conversation there was is ended, so that an agent still
     * in the middle of a step, or one begun a moment ago, puts no record of itself back (B1361). What each had read is remembered
     * while the app runs, as [delete]'s is. The conversations' own files go here too, before anybody else can write: while one is
     * still there its conversation counts as kept, and its record would be written after all. The caller empties the rest.
     */
    fun forget(crews: Collection<String>) = synchronized(lock) {
        val sessions = ai.files.file("sessions")
        val all = crews + here + unwritten.keys + ai.files.file(CrewLog.FOLDER).list().orEmpty() +
            sessions.list().orEmpty().filter { it.endsWith(".json") }.map { it.removeSuffix(".json") }
        all.toSet().forEach(::ends)
        SyncStores.empty(sessions)
        held.clear()
        here.clear()
        revision++
    }

    private fun ends(conversation: String) {
        val was = read(conversation) ?: mapOf(ALL to listOf(Taint.UNREADABLE))
        val waiting = unwritten[conversation].orEmpty()
        unwritten[conversation] = waiting.entries.fold(was) { to, (key, sources) -> to + (key to Taint.add(to[key].orEmpty(), sources)) }
        ended += conversation
        held.remove(AiMemory.safeId(conversation))
    }

    fun of(conversation: String): List<CrewWrite> = CrewReview.read(ai.files.read(CrewReview.path(conversation)))

    /** Write [n], to judge a Keep of it: null when there is none; [UnreadableFile] when the record is there and does not read. */
    fun toJudge(conversation: String, n: Int): CrewWrite? =
        ai.files.readToChange(CrewReview.path(conversation), CrewReview::readable).firstOrNull { it.n == n }

    fun waiting(conversation: String): Int = of(conversation).count { it.pending }

    /**
     * Write [n] kept, or why not; [why] is who kept it and on what, when it was not the person's own hand (K6: Claude's, with
     * its proofs).
     */
    fun keep(conversation: String, n: Int, why: String = ""): String? = decide(conversation, n, CrewWrite.KEPT, why)

    /** Undoes write [n]: its own change taken back, or why not (what changed since is never written over). */
    fun undo(conversation: String, n: Int): String? = synchronized(lock) {
        val all = CrewReview.read(ai.files.read(CrewReview.path(conversation)))
        val w = all.firstOrNull { it.n == n && it.pending } ?: return@synchronized "That write is decided already."
        // Later writes to the same file go first: an undo takes back one write, as it was made.
        if (all.any { CrewReview.after(w, it) }) return@synchronized "A later write to the same place waits: decide it first."
        val now = try { ai.files.readToChange(w.path) } catch (e: UnreadableFile) { return@synchronized e.message }
        val refused: String? = when (w.kind) {
            CrewWrite.MEMORY -> {
                val next = CrewReview.undoMemory(w, now)
                ai.files.putBack(w.path, next)
                null
            }
            CrewWrite.PLAYBOOK -> {
                val deck = w.resource.substringAfter(':')
                val book = PlaybookCodec.read(now, deck) ?: return@synchronized "The playbook could not be read; nothing was undone."
                CrewReview.undoPlaybook(w, book).fold({ AiLearn(ai.h, ai).save(it); null }, { it.message })
            }
            // The book is read again under its own lock: a chapter anyone wrote meanwhile stays. The reader's marks and the
            // person's suggestions are kept by block id beside it, and are not touched.
            CrewWrite.BOOK -> BookLocks.with(w.resource.substringAfter(':')) {
                // One that could not be read is said and left as it is (B523).
                runCatching { ai.files.readToChange(w.path) }.mapCatching { CrewReview.undoBook(w, it, System.currentTimeMillis()).getOrThrow() }.fold({ t ->
                    ai.files.putBack(w.path, t)
                    null
                }, { it.message })
            }.also { if (it == null) ai.bookChanged() }
            else -> CrewReview.undoFile(w, now).fold({ t ->
                ai.files.putBack(w.path, t)
                // The code library's manifest put back: numbers of a package no longer in use go stale (W.4d; the red team).
                if (w.resource.startsWith("brain:")) AiCodeTools.restale(ai, w.resource.substringAfter(':'))
                null
            }, { it.message })
        }
        if (refused == null) {
            put(conversation, CrewReview.decide(all, n, CrewWrite.UNDONE))
        }
        refused
    }

    private fun decide(conversation: String, n: Int, state: String, why: String): String? = synchronized(lock) {
        val path = CrewReview.path(conversation)
        val all = ai.files.readToChange(path, CrewReview::readable)
        val w = all.firstOrNull { it.n == n } ?: return@synchronized "This crew has no write $n."
        if (!w.pending) return@synchronized "That write is decided already."
        put(conversation, CrewReview.decide(all, n, state, why))
        null
    }

    /** The conversation's next crew begins: what still waits is kept as it stands, and said so. */
    fun settle(conversation: String) = synchronized(lock) {
        val path = CrewReview.path(conversation)
        val all = CrewReview.read(ai.files.read(path))
        if (all.any { it.pending }) {
            put(conversation, CrewReview.settle(all))
        }
    }
}
