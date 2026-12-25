package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRev
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What wrote a draft, or judged one (Phase X, `X.md` §5.2): this desk's connection id, its provider and the model it ran.
 * Words only for the journal and [KeeperPick]; never a permission.
 */
@Serializable
data class Who(val connection: String = "", val provider: String = "", val model: String = "")

/**
 * One change a draft would make to a store (`X.md` §5.2): an `add` (no [before]) or an `edit` of a kept entry, whole, with
 * that entry's revision when the unit read it ([rev], `SleepRev`), so a store changed meanwhile is seen (G7). A unit adds
 * and edits; merging and removing are Sleep's and the person's, never a campaign's (§4.8, nothing destructive unattended).
 */
@Serializable
data class DraftOp(
    val op: String,
    /** The entry's id: the kept one an edit changes, or the id the unit's own overlay gave an add (re-based at Keep). */
    val id: String,
    /** The entry as kept before, JSON; null for an add. */
    val before: String? = null,
    /** The entry as the draft would leave it, JSON, whole. */
    val after: String,
    /** [before]'s revision when the unit read it; "" for an add. */
    val rev: String = "",
) {
    companion object {
        const val ADD = "add"
        const val EDIT = "edit"
    }
}

/**
 * An engine run on a draft's entry (`X.md` §5.2): what code ran, on which entry and print, and what it found — written by
 * the host, never said by a model. A passing line's [check] is what the run would put on the entry; at Keep the check runs
 * again on the stored entry (§5.9) and that run, not this one, is what the store keeps.
 */
@Serializable
data class DraftRun(
    val n: Int,
    val kind: String,
    /** The op's entry id it ran. */
    val key: String,
    /** The entry's print when it ran (`LinePrint`): an op edited since is not the op that ran. */
    val entry: String,
    val ok: Boolean,
    val verdict: String = "",
    val excerpt: String = "",
    val seed: Long? = null,
    val at: Long = 0,
    val check: Check? = null,
) {
    /** How a brief and a verdict name it. */
    val ref: String get() = "run-$n"
}

/**
 * A unit's writes, held apart from the stores until the advisor's Keep (Phase X, `X.md` §5.2). Kept at
 * `<data>/ai/swarm/<campaign>/drafts/<id>.json`, this desk's alone, never synced and never backed up, and never deleted
 * while its campaign exists: a reversal needs it whole.
 */
@Serializable
data class Draft(
    val id: String,
    val campaign: String = "",
    val unit: String = "",
    val task: String = "",
    val role: String = "",
    val at: Long = 0,
    /** `playbook:<deck>` in this version; the other stores of §5.2 are refused by G8 until a slice writes them. */
    val resource: String,
    val ops: List<DraftOp> = emptyList(),
    /** [DraftKind]'s word. */
    val kind: String = "",
    val deck: String = "",
    val against: String = "",
    /** Taint's sources for the task (`Taint.source`), as the host recorded them. */
    val outside: List<String> = emptyList(),
    /** Ids of the kept items the task was shown, as the host recorded them, never as the model said. */
    val read: List<String> = emptyList(),
    val runs: List<DraftRun> = emptyList(),
    /** Ledger ids for its numbers. */
    val proofs: List<String> = emptyList(),
    /**
     * What the unit's tools computed that its numbers rest on, kept with the draft as the host saw it (never as the model
     * said): G1 judges the draft against these when it is gated, after the unit's conversation is gone.
     */
    val evidence: List<DraftSource> = emptyList(),
    val writer: Who = Who(),
    /**
     * Every connection that wrote into it (X.1 review): a draft carried over to another connection keeps its first writers, so
     * the advisor is never one of them ([KeeperPick]). Older drafts have only [writer].
     */
    val writers: List<Who> = emptyList(),
    /** The unit's kind (`study-line`, `seminar-read` …): what G11 asks of a seminar's reading. "" for X.1's units. */
    val unitKind: String = "",
    /** Whether the unit's work is blind (its test held on this desk): never written or judged on Codex. */
    val blind: Boolean = false,
    /** [DraftState]'s word. */
    val state: String = DraftState.OPEN,
    /** The journal entry that settled it, 0 while none has. */
    val entry: Int = 0,
    /**
     * What a WAITING draft waits on ([WaitFor]'s word): it is judged again only once that has changed — never every tick
     * (the X.1–X.3 review). "" for a draft not waiting.
     */
    val waitFor: String = "",
    val waitedAt: Long = 0,
    /**
     * The decision already made when a Keep had to wait (the advisor's keep, or the person's): taken up again as it is, so
     * the advisor is never asked twice and a person's Keep never becomes one the advisor could undo.
     */
    val decided: JournalEntry? = null,
) {
    /** The entries the draft would leave, decoded; one that does not decode is dropped (G4 refuses an empty draft). */
    val after: List<Play> get() = ops.mapNotNull { DraftCodec.play(it.after) }

    val outsideSourced: Boolean get() = outside.isNotEmpty()

    /** [writers] and [writer], the ones with a connection, each once. */
    val allWriters: List<Who> get() = (writers + writer).filter { it.connection.isNotBlank() || it.provider.isNotBlank() }.distinct()

    /** The runs that passed on [op] as it stands now. */
    fun passing(op: DraftOp): List<DraftRun> {
        val p = DraftCodec.play(op.after) ?: return emptyList()
        val print = LinePrint.of(p)
        return runs.filter { it.key == op.id && it.ok && it.entry == print }
    }
}

/** One answer of a unit's tool a number may rest on: `Evidence.Source`, kept. */
@Serializable
data class DraftSource(val tool: String, val input: String, val content: String)

/** What a draft is about, as the journal and calibration count it (`X.md` §5.2, §5.8). */
enum class DraftKind(val word: String) {
    LINE("line"), DECISION("decision"), CARD("card"), MATCHUP("matchup"), PRINCIPLE("principle"), RULING("ruling"),
    GUIDE("guide"), CHAPTER("chapter"), INSIGHT("insight");

    companion object {
        fun of(word: String?): DraftKind? = entries.firstOrNull { it.word == word?.trim()?.lowercase() }

        fun of(kind: Play.Kind): DraftKind = when (kind) {
            Play.Kind.LINE -> LINE
            Play.Kind.DECISION -> DECISION
            Play.Kind.CARD -> CARD
            Play.Kind.MATCHUP -> MATCHUP
            Play.Kind.PRINCIPLE -> PRINCIPLE
            Play.Kind.RULING -> RULING
        }

        /** The kinds a check must pass before Keep (G10). */
        val CHECKED = setOf(LINE, DECISION, RULING)
    }
}

/** What a waiting draft waits on: what has to change before it is judged again. */
object WaitFor {
    /** The Mapper or another run holds the engine: the check at Keep cannot run. */
    const val ENGINE = "engine"
    /** Another job holds the playbook's write claim. */
    const val CLAIM = "claim"
    /** The deck's exam is sitting. */
    const val SITTING = "sitting"
    /** The playbook, the deck or its brain could not be read: tried again after [RETRY_MS]. */
    const val READ = "read"
    /** The deck changed while the check ran: tried again after [RETRY_MS]. */
    const val DECK = "deck"
    /** Too many drafts wait for the person ([com.kaiharimoto.mastertool.core.ai.swarm.ForReview]): no advisor is asked. */
    const val REVIEW = "review"

    const val RETRY_MS = 30L * 60_000L

    /** Whether a draft waiting on [waitFor] since [waitedAt] may be judged again now, given what holds now. */
    fun ready(waitFor: String, waitedAt: Long, now: Long, engineBusy: Boolean, claimBusy: Boolean, sitting: Boolean, reviewing: Boolean = false): Boolean = when (waitFor) {
        ENGINE -> !engineBusy
        CLAIM -> !claimBusy
        SITTING -> !sitting
        REVIEW -> !reviewing
        "" -> true
        else -> now - waitedAt >= RETRY_MS
    }
}

/** Where a draft stands: open while its unit writes, then waiting to be judged, then settled by one journal entry. */
object DraftState {
    const val OPEN = "open"
    const val WAITING = "waiting"
    const val AWAITING_KEEPER = "awaiting-keeper"
    const val KEPT = "kept"
    const val UNDONE = "undone"
    const val HELD = "held"
    const val REFUSED = "refused"

    val SETTLED = setOf(KEPT, UNDONE, REFUSED)
}

object DraftCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun read(text: String?): Draft? = text?.let { runCatching { json.decodeFromString(Draft.serializer(), it) }.getOrNull() }

    fun write(d: Draft): String = json.encodeToString(Draft.serializer(), d)

    fun play(text: String?): Play? = text?.let { runCatching { json.decodeFromString(Play.serializer(), it) }.getOrNull() }

    /** An entry as the crew review encodes one, so an undo kept here is `CrewReview.undoPlaybook`'s to compare. */
    fun encode(p: Play): String = json.encodeToString(Play.serializer(), p)

    /** An op adding [p]. */
    fun add(p: Play): DraftOp = DraftOp(DraftOp.ADD, p.id, null, encode(p))

    /** An op editing [was], kept, into [now]. */
    fun edit(was: Play, now: Play): DraftOp = DraftOp(DraftOp.EDIT, was.id, encode(was), encode(now), SleepRev.of(was))
}
