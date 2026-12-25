package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** What settled a draft (Phase X, `X.md` §5.7). */
enum class JournalOutcome(val word: String) { KEPT("kept"), UNDONE("undone"), HELD("held"), REFUSED("refused"), WAITING("waiting") }

/** Who decided an entry: a gate by name, the advisor (one or two keepers), or the person on a device. */
@Serializable
data class DecidedBy(
    val gate: String = "",
    val keepers: List<Who> = emptyList(),
    /** The person's device id ("desk" at the desk itself). */
    val person: String = "",
) {
    val words: String get() = when {
        person == OPERATOR -> "Claude, for you at the desk"
        person.isNotBlank() -> "you" + if (person == DESK) " at the desk" else " on your phone"
        gate.isNotBlank() -> gate
        keepers.isNotEmpty() -> "the advisor (" + keepers.joinToString(" and ") { it.model.ifBlank { it.provider } } + ")"
        else -> "—"
    }

    companion object {
        const val DESK = "desk"
        /** Claude at your desk deciding as kai (Phase K, K.2, `K.md` §2 law 7): kai's decision, said as Claude's hand. */
        const val OPERATOR = "operator"
    }
}

/**
 * One decision about one draft (Phase X, `X.md` §5.7): append-only, one line an entry in
 * `<data>/ai/swarm/<campaign>/journal.jsonl`, this desk's own, never synced, backed up by name (`SwarmPaths.backedUp`). A
 * reversal is a new entry naming the one it reverses ([reverses]), never an edit.
 */
@Serializable
data class JournalEntry(
    val n: Int,
    val at: Long,
    val campaign: String,
    val draft: String,
    val unit: String = "",
    val kind: String = "",
    val deck: String = "",
    val against: String = "",
    val resource: String = "",
    /** The app's words: "Line: Arianna into Big Welcome through Ash (3 steps)". */
    val title: String = "",
    val summary: String = "",
    val outcome: JournalOutcome,
    val by: DecidedBy = DecidedBy(),
    val reasons: List<String> = emptyList(),
    val relied: List<String> = emptyList(),
    val sure: Int = 0,
    val outside: List<String> = emptyList(),
    val writer: Who = Who(),
    val sameModel: Boolean = false,
    /** A kept draft's undo, in the crew review's shape. */
    val undo: List<CrewWrite.EntryChange> = emptyList(),
    /** The store's items a Keep wrote (`p:<id>`). */
    val items: List<String> = emptyList(),
    /** The kept items the draft's task read: what [KeepJournal.builtOn] follows. */
    val read: List<String> = emptyList(),
    val reverses: Int? = null,
    /** The person's words with a reversal: kept as a precedent for the advisor (§5.8). */
    val why: String = "",
    /** The person opened this entry and pressed Agree (§5.8): it counts toward calibration. */
    val agrees: Int? = null,
    /** This entry was in the day's spot-check sample (§5.8). */
    val sampled: Boolean = false,
) {
    val outsideSourced: Boolean get() = outside.isNotEmpty()
}

object KeepJournal {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    /** Every entry of [text], oldest first; a line that does not read is skipped, never the rest. */
    fun read(text: String?): List<JournalEntry> = text.orEmpty().lineSequence().filter { it.isNotBlank() }
        .mapNotNull { runCatching { json.decodeFromString(JournalEntry.serializer(), it) }.getOrNull() }.toList()

    /** One line to append for [e]. */
    fun line(e: JournalEntry): String = json.encodeToString(JournalEntry.serializer(), e) + "\n"

    /** The number the next entry takes. */
    fun next(all: List<JournalEntry>): Int = (all.maxOfOrNull { it.n } ?: 0) + 1

    /**
     * Each draft's latest decision: a reversal stands in for what it reversed. Agreements (an entry with [JournalEntry.agrees])
     * are not decisions.
     */
    fun standing(all: List<JournalEntry>): Map<String, JournalEntry> =
        decisions(all).groupBy { it.draft }.mapValues { (_, es) -> es.maxBy { it.n } }

    /**
     * The entries that decide something: not an agreement, and not a WAITING line — a draft that waits (its playbook could
     * not be read, its advisor is out) or a Keep under way ([KEEPING]) is said in the journal, and decides nothing.
     */
    fun decisions(all: List<JournalEntry>): List<JournalEntry> = all.filter { it.agrees == null && it.outcome != JournalOutcome.WAITING }

    /** The undo of [draft]'s latest decision that carried one: what its entries in the playbook would be taken back by. */
    fun lastUndo(all: List<JournalEntry>, draft: String): List<CrewWrite.EntryChange> =
        all.lastOrNull { it.draft == draft && it.undo.isNotEmpty() }?.undo.orEmpty()

    /** The first reason of a Keep's intent line, journalled before its save. */
    const val KEEPING = "keeping: the advisor kept it, and it is being written to the playbook"

    /** [draft]'s Keep under way: its intent line, when no decision followed it. */
    fun keeping(all: List<JournalEntry>, draft: String): JournalEntry? {
        val mine = all.filter { it.draft == draft && it.agrees == null }
        val intent = mine.lastOrNull { it.outcome == JournalOutcome.WAITING && it.reasons.firstOrNull() == KEEPING } ?: return null
        return intent.takeIf { mine.none { it.outcome != JournalOutcome.WAITING && it.n > intent.n } }
    }

    /**
     * Whether an id [intent] was to add was given to another draft's since (B462): then its save never came, and what stands
     * under the id is that one's. The playbook counts past an id only once it holds it.
     */
    fun givenAway(all: List<JournalEntry>, intent: JournalEntry): Boolean {
        val adds = intent.undo.filter { it.before == null }.map { it.id }.toSet()
        return all.any { e -> e.n > intent.n && e.draft != intent.draft && e.undo.any { it.before == null && it.id in adds } }
    }

    /**
     * The decision [d] was settled by though its own file never came to say so (B465): the app ended between the journal's line
     * and the draft's. Null for one that is to be judged: nothing decided yet, or the person's word on that line is still to land.
     */
    fun settledBy(all: List<JournalEntry>, d: Draft): JournalEntry? =
        all.lastOrNull { it.draft == d.id && it.agrees == null }?.takeIf { it.outcome != JournalOutcome.WAITING && d.decided?.reverses != it.n }

    /** Whether [draft]'s last journal line already says it waits for [why]: a wait is said once, not every tick. */
    fun saidWaiting(all: List<JournalEntry>, draft: String, why: String): Boolean =
        all.lastOrNull { it.draft == draft && it.agrees == null }?.let { it.outcome == JournalOutcome.WAITING && it.reasons.firstOrNull() == why } == true

    /** The kept entries after [n] whose drafts read what [n] wrote: what a reversal of [n] flags `REBASE`. */
    fun builtOn(all: List<JournalEntry>, n: Int): List<Int> {
        val e = all.firstOrNull { it.n == n } ?: return emptyList()
        if (e.items.isEmpty()) return emptyList()
        val standing = standing(all)
        return all.filter { it.n > n && it.outcome == JournalOutcome.KEPT && standing[it.draft]?.n == it.n && it.read.any { r -> r in e.items } }.map { it.n }
    }

    /** Counts by outcome among the standing decisions, for the journal's head. */
    fun counts(all: List<JournalEntry>): Map<JournalOutcome, Int> =
        standing(all).values.groupingBy { it.outcome }.eachCount()

    /** A reversal of [of] to [to] by the person on [device], with their [why]. */
    fun reversal(all: List<JournalEntry>, of: JournalEntry, to: JournalOutcome, device: String, why: String, now: Long, undo: List<CrewWrite.EntryChange> = emptyList(), items: List<String> = emptyList(), sampled: Boolean = false): JournalEntry =
        of.copy(
            n = next(all), at = now, outcome = to, by = DecidedBy(person = device), reasons = emptyList(), relied = emptyList(),
            sure = 0, undo = undo, items = items, reverses = of.n, why = why.trim().take(600), agrees = null, sampled = sampled,
        )

    /** The person agreed with [of], as a line of its own (never an edit). */
    fun agreement(all: List<JournalEntry>, of: JournalEntry, device: String, now: Long, sampled: Boolean): JournalEntry =
        JournalEntry(next(all), now, of.campaign, of.draft, of.unit, of.kind, of.deck, of.against, of.resource, of.title, of.summary,
            of.outcome, DecidedBy(person = device), agrees = of.n, sampled = sampled)

    /** The title the journal shows for a draft: its kind and its first entry's title, with steps counted for a line. */
    fun title(d: Draft): String {
        val first = d.after.firstOrNull() ?: return d.kind.replaceFirstChar { it.uppercase() }
        val kind = first.kind.word.replaceFirstChar { it.uppercase() }
        val steps = if (first.steps.isNotEmpty()) " (${first.steps.size} step${if (first.steps.size == 1) "" else "s"})" else ""
        val more = if (d.ops.size > 1) " and ${d.ops.size - 1} more" else ""
        return "$kind: ${first.title.take(90)}$steps$more"
    }
}
