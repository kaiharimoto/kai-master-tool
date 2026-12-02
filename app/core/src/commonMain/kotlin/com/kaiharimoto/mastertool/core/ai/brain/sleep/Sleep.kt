package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * Sleep, the REM sweep (Phase W, W.3; `docs/phases/W.md` §8): a deck's brain made compact without being degraded, where
 * "not degraded" is decided by code ([SleepGate]) against what was frozen before the sweep began ([SleepProbes]), never by
 * any model's word. W.3a is the code-only sleep: Find (cooling, identical entries merged), the gate, and a changeset whose
 * ops apply only on the person's Keep.
 */

/**
 * The person's and Sleep's marks on a deck's items (`brain/<deck>/items.json`): [cold] items are out of the views that
 * show what matters most and still searched and read; [pinned] ones Sleep never touches; [guideForwards] carry a guide
 * entry's id to the one that now holds it. Device-only until W.3e syncs it.
 */
@Serializable
data class BrainMarks(
    val cold: Set<String> = emptySet(),
    val pinned: Set<String> = emptySet(),
    val guideForwards: Map<String, String> = emptyMap(),
)

/** A playbook entry Sleep archived, whole, with the sleep and the entry that holds it now. */
@Serializable
data class Archived(val play: Play, val sleep: Int, val into: String = "", val at: Long = 0)

/**
 * One change of a sleep. [kind] is [COOL] or [MERGE]; [ids] the playbook items it touches (`p:<id>`), [into] a merge's
 * successor, [revs] each touched entry's [SleepRev] when it was proposed, [before] every touched entry as it was (an undo's
 * whole content). [status]: proposed, kept (applied), undone, refused (with [refused] saying which rule).
 */
@Serializable
data class SleepOp(
    val n: Int,
    val kind: String,
    val ids: List<String>,
    val into: String = "",
    val why: String = "",
    val revs: Map<String, String> = emptyMap(),
    val before: List<Play> = emptyList(),
    val status: String = PROPOSED,
    val refused: String = "",
    /** A restate's run (W.3b): the brain's records it made, and the ones they take the place of (an undo's whole content). */
    val records: List<BrainCheck> = emptyList(),
    val recordsBefore: List<BrainCheck> = emptyList(),
    /** Ai's merge or reword (W.3c): the entry as it would stand, its id the successor's. Null for a code merge. */
    val content: Play? = null,
    /** Ai's distil of a label (W.3c): the guide entries it replaces, those it writes, and each old id to the new that carries it. */
    val guideBefore: List<String> = emptyList(),
    val guideAfter: List<String> = emptyList(),
    val guideForwards: Map<String, String> = emptyMap(),
    /** Who proposed it: "code", or "ai" for the sweep's model. */
    val by: String = CODE,
) {
    companion object {
        const val COOL = "cool"
        const val MERGE = "merge"

        /** A state moved by a run of Sleep's part 1 (W.3b): only records a run made, never a state typed. */
        const val RESTATE = "restate"

        /** One entry made new by Ai, its id kept (W.3c). */
        const val REWORD = "reword"

        /** A label's guide entries written as fewer by Ai, each old id forwarded to the entry that carries it (W.3c). */
        const val DISTIL = "distil"

        const val CODE = "code"
        const val AI = "ai"

        const val PROPOSED = "proposed"
        const val KEPT = "kept"
        const val UNDONE = "undone"
        const val REFUSED = "refused"
    }
}

/** The probes, frozen before anything changes ([SleepProbes.draw]). */
@Serializable
data class TableProbe(val id: String, val hand: List<String>, val against: String? = null, val first: Boolean? = null)

@Serializable
data class ChatProbe(val id: String, val query: String)

@Serializable
data class Probes(val table: List<TableProbe> = emptyList(), val chat: List<ChatProbe> = emptyList()) {
    val size: Int get() = table.size + chat.size
}

/** What a brain measures: the probes that pass, and its size — "compact" is this, reported and never gated. */
@Serializable
data class SleepScores(
    val table: Int = 0,
    val chat: Int = 0,
    val entries: Int = 0,
    val warm: Int = 0,
    val playbookChars: Int = 0,
    val guideChars: Int = 0,
)

/** One sleep: its probes, the scores before and after (with every op kept), and its changeset. */
@Serializable
data class SleepRecord(
    val n: Int,
    val deck: String,
    val at: Long,
    /** "light": code only, no model (W.3a; with W.3b's re-check, the app's runs but still no model). */
    val level: String = LIGHT,
    val deckPrint: String = "",
    val probes: Probes = Probes(),
    val before: SleepScores = SleepScores(),
    val after: SleepScores = SleepScores(),
    val ops: List<SleepOp> = emptyList(),
    /** What it spent, in dollars; 0 for a light sleep. */
    val spent: Double = 0.0,
    /** Part 1 (W.3b): the stale items it ran again, and the ones left for the next sleep (its budget of runs). */
    val rechecked: List<String> = emptyList(),
    val recheckLeft: Int = 0,
    /** Ai's part (W.3c): the clusters and labels it was shown, those the budget did not reach, and whether its cost is a plan's. */
    val aiShown: Int = 0,
    val notReached: Int = 0,
    val costUnknown: Boolean = false,
    /** Deep (W.3d): the questions drawn before anything changed, every ask's grade, and the paired reading once both sides are in. */
    val questions: List<SleepAnswers.Question> = emptyList(),
    val asked: List<SleepAnswers.Asked> = emptyList(),
    val answers: SleepAnswers.Reading? = null,
    /** The provider's batch, while its answers are awaited (it may take a day; the sleep resumes by it). */
    val batch: String = "",
    /** What the person was told it would cost before it started, and what it did. */
    val estimate: Double? = null,
    /**
     * The deck's latest exam when the sleep began (W.3e): what it scored and when — the measure across sleeps, never a
     * probe (its replays are held out from every write, Sleep's included). The next exam after it reads against this.
     */
    val examBefore: String = "",
    val examAt: Long = 0,
) {
    companion object {
        const val LIGHT = "light"

        /** With Ai's merge and distil (W.3c). */
        const val STANDARD = "standard"

        /** With the answer probes too (W.3d). */
        const val DEEP = "deep"
    }
}

/**
 * A deck's brain as Sleep reads and changes it: the playbook (with its forwards), the guide's entries, the evidence ledger,
 * the marks, the archive, and each item's state as [com.kaiharimoto.mastertool.core.ai.brain.BrainItems] reads it for this
 * view (computed by the caller, who knows the deck's prints and the effects).
 */
data class BrainView(
    val book: Playbook,
    val guide: List<String> = emptyList(),
    val ledger: List<Proven> = emptyList(),
    val marks: BrainMarks = BrainMarks(),
    val archive: List<Archived> = emptyList(),
    val states: Map<String, BrainState> = emptyMap(),
    /** Whose word each item is (`BrainItems.sourceOf`): person, author or ai. */
    val sources: Map<String, String> = emptyMap(),
    /** The brain's own check records (W.2a): what states are read from, beside `Play.check`. */
    val checks: List<BrainCheck> = emptyList(),
)

/** An entry's revision: a hash of all of it, so an edit made meanwhile (another device, a study) is seen. */
object SleepRev {
    private val json = Json { encodeDefaults = true }

    fun of(p: Play): String {
        var h = -0x340d631b7bdddcdbL
        json.encodeToString(Play.serializer(), p).forEach { c -> h = (h xor c.code.toLong()) * 0x100000001b3L }
        return h.toULong().toString(16).padStart(16, '0')
    }
}

object SleepPaths {
    fun dir(deck: String) = "brain/${AiMemory.safeId(deck)}"
    fun marks(deck: String) = dir(deck) + "/items.json"
    fun archive(deck: String) = dir(deck) + "/archive.json"
    fun record(deck: String, n: Int) = dir(deck) + "/sleep/$n.json"
    fun sleeps(deck: String) = dir(deck) + "/sleep"
}

object SleepCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; prettyPrint = true; coerceInputValues = true }

    fun marks(text: String?): BrainMarks? = if (text.isNullOrBlank()) BrainMarks() else runCatching { json.decodeFromString(BrainMarks.serializer(), text) }.getOrNull()
    fun write(m: BrainMarks): String = json.encodeToString(BrainMarks.serializer(), m)

    /** Marks read strictly, for a merge: null when [text] is not marks (an empty file is none). */
    fun marksOrNull(text: String): BrainMarks? = if (text.isBlank()) BrainMarks() else runCatching { json.decodeFromString(BrainMarks.serializer(), text) }.getOrNull()

    /** An archive read strictly, for a merge: null when [text] is not an archive. */
    fun archiveOrNull(text: String): List<Archived>? = if (text.isBlank()) emptyList() else runCatching { json.decodeFromString(ListSerializer(Archived.serializer()), text) }.getOrNull()

    fun archive(text: String?): List<Archived>? =
        if (text.isNullOrBlank()) emptyList() else runCatching { json.decodeFromString(ListSerializer(Archived.serializer()), text) }.getOrNull()
    fun writeArchive(a: List<Archived>): String = json.encodeToString(ListSerializer(Archived.serializer()), a)

    fun record(text: String?): SleepRecord? = text?.let { runCatching { json.decodeFromString(SleepRecord.serializer(), it) }.getOrNull() }
    fun write(r: SleepRecord): String = json.encodeToString(SleepRecord.serializer(), r)
}
