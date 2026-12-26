package com.kaiharimoto.mastertool.core.sync

import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Archived
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainMarks
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * How two devices' copies of what Ai learned become one (1.0.98, the red team: newest-file-wins erased one device's
 * learning with the other's). Memory files are lists of entries, reports a list of filings: both merge naturally.
 */
object SyncMerges {
    /**
     * Whose copy of one entry stands, by the version both started from ([base]): true for [theirs], false for [mine], null where
     * both changed it or there is no such version. Only then does a time decide: an entry one device alone changed is that
     * device's, whatever either clock said, or an entry written by a clock that ran ahead could never be edited again (B808).
     */
    internal fun <T : Any> takesTheirs(base: T?, mine: T, theirs: T): Boolean? = when (base) {
        null -> null
        theirs -> false
        mine -> true
        else -> null
    }

    /** Unlike a settings merge, competing edits to a guide field keep the original files for recovery. */
    internal fun guide(rule: ConflictRule, base: ByteArray?, mine: ByteArray, theirs: ByteArray, mineNewer: Boolean) =
        GuideMerge.merge(rule, base, mine, theirs, mineNewer)

    /**
     * Sleep's marks of a deck, both sides' (2026-12, `W.md` §12.9): pins and cold marks each a set's three-way merge since
     * [base], **biased to keep** — a mark either side added stays, and one taken away on one side goes only where the other
     * side left it as it was (the review of slice 9: a plain union of pins put back every unpin from the other device, for
     * good). With no base (the first sync) the union. Nothing pinned is cold. The guide's forwards merge by key three ways
     * too (the review of the brain's finish: an undo removes a forward, and a union brought it back): a key one side changed or
     * removed and the other left as it was takes that side's; a key both changed differently goes to the greater of the two
     * texts in plain string order (a removal losing to a change), so both devices agree. Null when a side is not marks.
     */
    fun brainMarks(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? {
        val m = SleepCodec.marksOrNull(mine.decodeToString()) ?: return null
        val t = SleepCodec.marksOrNull(theirs.decodeToString()) ?: return null
        val b = base?.let { SleepCodec.marksOrNull(it.decodeToString()) } ?: BrainMarks()
        val pinned = threeWay(b.pinned, m.pinned, t.pinned)
        val cold = threeWay(b.cold, m.cold, t.cold) - pinned
        val forwards = (b.guideForwards.keys + m.guideForwards.keys + t.guideForwards.keys).mapNotNull { k ->
            val bv = b.guideForwards[k]
            val mv = m.guideForwards[k]
            val tv = t.guideForwards[k]
            val v = when {
                mv == tv -> mv
                mv == bv -> tv
                tv == bv -> mv
                else -> listOfNotNull(mv, tv).maxOrNull()
            }
            v?.let { k to it }
        }.toMap()
        // Sorted so both devices write the same bytes; common code has no sorted collections (wasm), so a sorted list kept in order.
        return SleepCodec.write(BrainMarks(cold.sorted().toSet(), pinned.sorted().toSet(), forwards.entries.sortedBy { it.key }.associate { it.key to it.value })).encodeToByteArray()
    }

    /**
     * A set three ways, biased to keep: what both sides still hold of [base], and what either side added since. A removal on
     * one side goes through where the other side left it untouched; with an empty base, the union.
     */
    private fun <T> threeWay(base: Set<T>, mine: Set<T>, theirs: Set<T>): Set<T> =
        (base intersect mine intersect theirs) + (mine - base) + (theirs - base)

    /**
     * Sleep's archive of a deck, both sides' (2026-12), by entry (its id and the sleep that archived it) three ways since
     * [base]: an entry archived on either device stays, once; one an undo took out of the archive on one device
     * ([com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOps.undo] does) stays out where the other device left it as it was
     * (the review of slice 9: a plain union brought every undone entry back). With no base, the union. In the order they were
     * archived. Null when a side is not an archive.
     */
    fun brainArchive(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? {
        val m = SleepCodec.archiveOrNull(mine.decodeToString()) ?: return null
        val t = SleepCodec.archiveOrNull(theirs.decodeToString()) ?: return null
        val b = base?.let { SleepCodec.archiveOrNull(it.decodeToString()) }.orEmpty()
        fun key(a: Archived) = a.play.id to a.sleep
        val keep = threeWay(b.map(::key).toSet(), m.map(::key).toSet(), t.map(::key).toSet())
        val all = (m + t).filter { key(it) in keep }.groupBy(::key).values.map { same -> same.maxBy { it.at } }
        return SleepCodec.writeArchive(all.sortedWith(compareBy<Archived>({ it.at }, { it.play.id }, { it.sleep }))).encodeToByteArray()
    }

    /**
     * A memory file three ways: [mine]'s entries in their order, then [theirs]' new ones; an entry either side removed
     * since [base] is gone. The newer side's preamble (its heading and words above the entries). Null when a side is
     * not text.
     */
    fun entries(base: ByteArray?, mine: ByteArray, theirs: ByteArray, mineNewer: Boolean): ByteArray? {
        val b = base?.decodeToString()?.let(AiMemory::parse)?.entries.orEmpty().toHashSet()
        val m = AiMemory.parse(mine.decodeToString())
        val t = AiMemory.parse(theirs.decodeToString())
        // Sets throughout (1.1.11): a memory file has no cap now, and a guide of a megabyte merges in one pass, never
        // entries × entries.
        val mineSet = m.entries.toHashSet()
        val removedThere = if (base == null) emptySet() else b - t.entries.toHashSet()
        val removedHere = if (base == null) emptySet() else b - mineSet
        val kept = m.entries.filter { it !in removedThere }
        val seen = kept.toHashSet()
        val added = t.entries.filter { it !in mineSet && it !in removedHere && seen.add(it) }
        val preamble = (if (mineNewer) m else t).preamble
        return m.copy(preamble = preamble, entries = kept + added).render().encodeToByteArray()
    }

    /** A deck's reports: every filing on either side, once each (by when it was filed), oldest first. */
    fun reports(mine: ByteArray, theirs: ByteArray): ByteArray {
        val all = (ReportLog.read(mine.decodeToString()) + ReportLog.read(theirs.decodeToString())).distinctBy { it.at to it.startedAt }
        return ReportLog.write(all).encodeToByteArray()
    }

    /**
     * A deck's judged hands three ways, hand by hand (B681; it was newest-file-wins, so of two devices that judged hands of one
     * deck one lost its own). Null when a side is not a log.
     */
    fun shootout(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? {
        val m = ShootoutCodec.decode(mine.decodeToString()) ?: return null
        val t = ShootoutCodec.decode(theirs.decodeToString()) ?: return null
        return ShootoutCodec.encode(m.joined(base?.let { ShootoutCodec.decode(it.decodeToString()) }, t)).encodeToByteArray()
    }

    /** A guide's Editor Suggestions three ways, by suggestion; null when a side will not read ([BookSuggestions.merge]). */
    fun suggestions(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? =
        BookSuggestions.merge(base?.decodeToString(), mine.decodeToString(), theirs.decodeToString())?.encodeToByteArray()

    /** The person's feedback (AUTONOMY §3): every tap either side was given, once each by id, oldest first. */
    fun feedback(mine: ByteArray, theirs: ByteArray): ByteArray {
        val (m, t) = mine.decodeToString() to theirs.decodeToString()
        // What this app does not read of it stays as it is, after what it does.
        val passed = (Feedback.passedBy(m) + Feedback.passedBy(t)).distinct().sorted().joinToString("") { it + "\n" }
        return (Feedback.write(Feedback.merge(Feedback.read(m), Feedback.read(t))) + passed).encodeToByteArray()
    }

    /**
     * Whether [bytes] read as what [rule] merges. One that does not, on either side, is never merged, written over or sent: it
     * waits as it is, and everything else syncs (B145, B146). Nor does a document of the app's own that is not merged and is not
     * whole, a presentation cut off in the middle: the newer would stand over the good one. What a person or a script wrote under
     * that ending (a world's files, a skill's) is theirs, and a guide's original is kept because it does not read.
     */
    fun reads(path: String, rule: ConflictRule, bytes: ByteArray): Boolean {
        val own = path.endsWith(".json") && !path.startsWith("world/") && !path.startsWith("ai/skills/") && !path.startsWith("${Sync.GUIDE_RECOVERY}/")
        if (rule == ConflictRule.KEEP_BOTH || rule == ConflictRule.NEWER && !own) return true
        val text = runCatching { bytes.decodeToString(throwOnInvalidSequence = true) }.getOrNull() ?: return false
        return when (rule) {
            ConflictRule.REPORTS -> ReportLog.readOrNull(text) != null
            ConflictRule.PREDICTIONS -> Predictions.readOrNull(text) != null
            ConflictRule.PLAYBOOK -> PlaybookCodec.read(text, "") != null
            ConflictRule.LEDGER -> ledger(null, bytes, bytes) != null
            ConflictRule.SCHEDULES -> schedules(null, bytes, bytes) != null
            ConflictRule.BRAIN_MARKS -> brainMarks(null, bytes, bytes) != null
            ConflictRule.BRAIN_ARCHIVE -> brainArchive(null, bytes, bytes) != null
            ConflictRule.SUGGESTIONS -> suggestions(null, bytes, bytes) != null
            ConflictRule.GUIDE_BOOK, ConflictRule.GUIDE_NOTES -> GuideMerge.read(rule, bytes) != null
            ConflictRule.MERGE -> runCatching { Sync.json.parseToJsonElement(text) as? JsonObject }.getOrNull() != null
            ConflictRule.SHOOTOUT -> ShootoutCodec.decode(text) != null
            ConflictRule.NEWER -> runCatching { Sync.json.parseToJsonElement(text) }.isSuccess
            else -> true
        }
    }

    /**
     * Ai's predictions (Phase I, I.6): every one either side said, once each by its id — a copy one side settled over the
     * other's still open — in the order they were said. Never lost to the newer file, as two devices both add.
     */
    fun predictions(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray {
        val b = base?.let { Predictions.read(it.decodeToString()) }.orEmpty().associateBy { it.id }
        val m = Predictions.read(mine.decodeToString())
        val t = Predictions.read(theirs.decodeToString())
        val all = (m + t).groupBy { it.id }.values
            .map { copies ->
                val first = copies.firstOrNull { !it.open } ?: copies.first()
                // Both settled, or both open: the one that was changed since [base].
                val two = copies.takeIf { it.size == 2 && it[0].open == it[1].open && m.any { p -> p.id == first.id } && t.any { p -> p.id == first.id } }
                if (two != null && takesTheirs(b[first.id], two[0], two[1]) == true) two[1] else first
            }
            .sortedBy { it.at }
        return Predictions.write(all).encodeToByteArray()
    }

    /**
     * A deck's playbook three ways, entry by entry (Phase W, W.1a; it was newest-file-wins, so a study on one device and a
     * note on another lost one side's entries). An entry either side added stays; one either side removed since [base] goes;
     * one only one side changed is that side's, and one both changed goes to the newer `updatedAt` (a check set or removed
     * stamps it, so a refutation beats the proof it refuted), a tie to the side whose check proves what it holds, then to the larger encoding — so every device lands on
     * the same result. Two different entries under one id both stay ([PlaybookTwins]). Ids are never reused: `next` is the
     * largest. Null when a side cannot be read: never merged into.
     */
    fun playbook(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? {
        val read = PlaybookCodec.read(mine.decodeToString(), "") ?: return null
        val other = PlaybookCodec.read(theirs.decodeToString(), read.deckId) ?: return null
        val (b, m, t) = PlaybookTwins.apart(base?.let { PlaybookCodec.read(it.decodeToString(), read.deckId) }, read, other)
        val baseIds = b?.entries?.map { it.id }?.toHashSet().orEmpty()
        val mineById = m.entries.associateBy { it.id }
        val theirsById = t.entries.associateBy { it.id }
        // Sleep's forwards (W.3), each three ways, as the guide's are ([brainMarks]): a merge undone on one device stays undone.
        val forwards = (t.forwards.keys + m.forwards.keys).mapNotNull { k ->
            val (bv, mv, tv) = Triple(b?.forwards?.get(k), m.forwards[k], t.forwards[k])
            (if (mv == tv || tv == bv) mv else if (mv == bv) tv else listOfNotNull(mv, tv).max())?.let { k to it }
        }.toMap(LinkedHashMap())
        // Two devices that merged the same entries, each into another of them: the first by its id is the one that stays.
        val stays = HashSet<String>()
        while (true) {
            val first = forwards.keys.mapNotNull { round(forwards, it) }.minOrNull() ?: break
            forwards.remove(first)
            stays += first
        }
        val withForwards = Playbook(m.deckId, forwards = forwards)
        val baseById = b?.entries?.associateBy { it.id }.orEmpty()
        val gone = baseIds.filter { (it !in mineById || it !in theirsById) && it !in stays }.toHashSet()
        // An entry the other side merged away, edited here since: the edit follows the forward to its successor.
        val followed = (m.entries + t.entries).filter { it.id in forwards && baseById[it.id] != it }
        val out = ArrayList<Play>()
        for (e in m.entries) {
            if (e.id in gone || e.id in forwards) continue
            val other = theirsById[e.id]
            out += if (other == null || other == e) e else {
                val was = baseById[e.id]
                val stands = takesTheirs(was, e, other)?.let { if (it) other else e }
                // No time moved is no edit: which copy stands is [pick]'s.
                val swept = stands != null && was != null && stands.updatedAt == was.updatedAt
                if (stands == null || swept) pick(e, other, was) else stands
            }
        }
        t.entries.filter { it.id !in mineById && it.id !in gone && it.id !in forwards }.forEach { out += it }
        for (e in followed.sortedBy { it.updatedAt }) {
            val at = out.indexOfFirst { it.id == withForwards.forward(e.id) }
            if (at < 0) continue
            val s = out[at]
            // Only an edit newer than the successor lands; its sources join the successor's, and its id stays forwarded.
            if (e.updatedAt <= s.updatedAt) continue
            out[at] = e.copy(id = s.id, sources = (s.sources + e.sources).distinctBy { it.ref.trim().lowercase() }, check = e.check ?: s.check)
        }
        val merged = Playbook(m.deckId.ifBlank { t.deckId }, out, maxOf(m.next, t.next, b?.next ?: 0), forwards)
        return PlaybookCodec.write(merged).encodeToByteArray()
    }

    /** Where [forwards] followed from [id] come round to it again: the first by id of that circle; null when they end, or it is not on one. */
    private fun round(forwards: Map<String, String>, id: String): String? {
        val seen = LinkedHashSet<String>()
        var at = id
        while (seen.add(at)) at = forwards[at] ?: return null
        return if (at == id) seen.min() else null
    }

    /**
     * Ai's standing schedules (O.2c), schedule by schedule against the version both started from. One deleted on either side
     * is gone. What one side alone changed of one is that side's. Within one: the later run wins its time and conversation (only its own desk runs it); a pause changed on
     * either side wins, and when both set it with no base, paused wins; anything else ties to the larger encoding, so
     * every device lands on the same file. A side that cannot be read is never merged into.
     */
    fun schedules(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? {
        fun parse(b: ByteArray) = runCatching { scheduleJson.decodeFromString(ListSerializer(Schedule.serializer()), b.decodeToString()) }.getOrNull()
        val m = parse(mine) ?: return null
        val t = parse(theirs) ?: return null
        val b = base?.let(::parse).orEmpty().associateBy { it.id }
        val mById = m.associateBy { it.id }
        val tById = t.associateBy { it.id }
        val gone = b.keys.filter { it !in mById || it !in tById }.toHashSet()
        val out = ArrayList<Schedule>()
        for (x in m) {
            if (x.id in gone) continue
            val y = tById[x.id]
            out += if (y == null || y == x) x else oneSchedule(b[x.id], x, y)
        }
        t.filter { it.id !in mById && it.id !in gone }.forEach { out += it }
        return Schedules.write(out).encodeToByteArray()
    }

    private fun oneSchedule(base: Schedule?, a: Schedule, b: Schedule): Schedule {
        val ea = scheduleJson.encodeToString(Schedule.serializer(), a.copy(lastRun = 0, lastConversation = "", paused = false))
        val eb = scheduleJson.encodeToString(Schedule.serializer(), b.copy(lastRun = 0, lastConversation = "", paused = false))
        fun Schedule.words() = copy(lastRun = 0, lastConversation = "", paused = false)
        val body = if (!(takesTheirs(base?.words(), a.words(), b.words()) ?: (ea < eb))) a else b
        // One side's alone moved: that is the run, even back from a clock that stood ahead (B418).
        val ran = when {
            base != null && a.lastRun == base.lastRun -> b
            base != null && b.lastRun == base.lastRun -> a
            else -> if (a.lastRun >= b.lastRun) a else b
        }
        val paused = when {
            base == null -> a.paused || b.paused
            a.paused != base.paused -> a.paused
            b.paused != base.paused -> b.paused
            else -> base.paused
        }
        return body.copy(createdAt = minOf(a.createdAt, b.createdAt), lastRun = ran.lastRun, lastConversation = ran.lastConversation, paused = paused)
    }

    private val scheduleJson = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    private fun pick(a: Play, b: Play, was: Play?): Play {
        // Only one of them changed its words since: that is the change, whatever the stamps say (an undo puts the old one back). But no
        // time moved is no edit: an older app that writes the file drops every field it does not know from every entry, and one of
        // 1.2.5–1.2.7 swept checks away. Then the fuller copy stands.
        val changed = if (was == null || PlaybookIds.same(a, was) == PlaybookIds.same(b, was)) null else if (PlaybookIds.same(a, was)) b else a
        val one = changed?.takeIf { it.updatedAt != was?.updatedAt } ?: newer(a, b)
        if (was == null && !PlaybookIds.same(a, b)) return one
        // Both sides' sources, but for one a side took away: a source added here outlives new words there.
        fun ref(s: Source) = s.ref.trim().lowercase()
        val taken = was?.sources.orEmpty().map(::ref).filter { r -> a.sources.none { ref(it) == r } || b.sources.none { ref(it) == r } }
        return one.copy(sources = (one.sources + a.sources + b.sources).filter { ref(it) !in taken }.distinctBy(::ref))
    }

    private fun newer(a: Play, b: Play): Play {
        // The newer edit wins: setting and removing a check both stamp the time (wave 1), so a check taken away because the
        // line no longer follows beats the older proof it refuted.
        if (a.updatedAt != b.updatedAt) return if (a.updatedAt > b.updatedAt) a else b
        // A tie: the side whose check proves what it holds (a device of 1.2.5–1.2.7 stripped checks without stamping).
        if (a.checked != b.checked) return if (a.checked) a else b
        return if (written(a) >= written(b)) a else b
    }

    /** [p] whole, as two are put in one order on every device. */
    internal fun written(p: Play): String = entryJson.encodeToString(Play.serializer(), p)

    private val entryJson = Json { encodeDefaults = true }
    private val ledgerJson = Json { ignoreUnknownKeys = true; encodeDefaults = true; isLenient = true; coerceInputValues = true }

    /**
     * A deck's evidence ledger three ways, by entry (W.1a): either side's proofs of an entry kept together (one copy of each
     * by tool, input and time), its status and note from the side checked last, where both changed it, and one side's whole where it alone did; an entry either side dropped since [base]
     * goes. It stays a bare array, as every build reads it. Null when a side cannot be read.
     */
    fun ledger(base: ByteArray?, mine: ByteArray, theirs: ByteArray): ByteArray? {
        fun parse(b: ByteArray): List<Proven>? {
            val text = b.decodeToString()
            if (text.isBlank()) return emptyList()
            return runCatching { ledgerJson.decodeFromString(ListSerializer(Proven.serializer()), text) }.getOrNull()
        }
        val m = parse(mine) ?: return null
        val t = parse(theirs) ?: return null
        val baseBy = base?.let { parse(it) }.orEmpty().associateBy { it.entry }
        val mineBy = m.associateBy { it.entry }
        val theirsBy = t.associateBy { it.entry }
        val gone = baseBy.keys.filter { it !in mineBy || it !in theirsBy }.toHashSet()
        val out = ArrayList<Proven>()
        for (e in m) {
            if (e.entry in gone) continue
            val o = theirsBy[e.entry]
            out += if (o == null || o == e) e else {
                val stands = takesTheirs(baseBy[e.entry], e, o)
                if (stands != null) (if (stands) o else e) else {
                    val newer = if (o.checkedAt > e.checkedAt) o else e
                    newer.copy(proofs = (e.proofs + o.proofs).distinctBy { Triple(it.tool, it.input, it.at) })
                }
            }
        }
        t.filter { it.entry !in mineBy && it.entry !in gone }.forEach { out += it }
        return Ledger.write(out).encodeToByteArray()
    }
}
