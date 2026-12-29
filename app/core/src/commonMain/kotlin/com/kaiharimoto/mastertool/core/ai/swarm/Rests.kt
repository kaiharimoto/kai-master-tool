package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Conflicts
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
import com.kaiharimoto.mastertool.core.sync.Sha256

/**
 * What keeps a campaign from going round in circles while nobody looks (kai, 28 December 2026; `X.md` §7.5): a part that had
 * [MOST] writing units, the last [ROUND] of which brought nothing new, **rests**, and its lanes go to the others. It is counted from the campaign's
 * log, its drafts and its journal, never from a model's words, and it stops nothing: the campaign runs on, the engine's own
 * checks go on, and the part is taken up again when something of it has changed. New work held for the person is new work.
 */
object Rests {
    /** How many units a part has before it may rest, and how many of them, the last in a row, brought nothing new. */
    const val MOST = 3
    const val ROUND = 2

    /** The share of their cards two entries have in common when one repeats the other; of their titles' words, for any but a line. */
    const val ALIKE = 0.8
    const val WORDS = 0.5

    /** How long a part rests whose last [MOST] units failed: a network gone for minutes never stands a night. */
    const val FAILED_MS = 60L * 60_000L

    /** How many of a part's drafts a unit is shown. */
    const val SHOWN = 40

    /** Why there is no plan in a cycle in which every part rests. */
    const val NO_PLAN = "no plan this cycle: every part rests"

    /** What follows a part's own words in the line that says it rests. */
    const val SO = ": its last units brought nothing new"
    const val DECK = "the deck or its field changed"

    /** How often a part is looked at again where every part rests, once the first look brought nothing. */
    const val DAY_MS = 24L * 60L * 60_000L
    const val TOUCHED = "something of it is new, or was taken back or marked"

    private val WRITES = Allocation.WRITING.values.flatten().toSet()

    /**
     * [deck], by its own print, and its field, as one word: another when either changed. The guide's chapters are left out, since
     * the campaign writes them itself. Empty where the deck could not be read.
     */
    fun print(deck: String, parts: List<Part>): String =
        if (deck.isEmpty()) "" else Sha256.hex((listOf(deck) + parts.filter { it.kind != Parts.GUIDE }.map { "${it.id} ${(it.weight * 100).toInt()}" }).joinToString("\n")).take(16)

    /** The campaign's records, as one look reads them. [print] is the deck and its field as they are now. */
    class Look(val log: List<CampaignEntry>, val drafts: List<Draft>, val journal: List<JournalEntry>, val print: String, val now: Long) {
        /** What each draft holds, read once a look. */
        internal val after: Map<String, List<Play>> by lazy { drafts.associate { it.id to it.after } }
    }

    private enum class Came { NEW, NOTHING, FAILED, OPEN }

    /** Whether [a] says what [b] says: of its kind, against the same deck, with the same cards. */
    fun repeats(a: Play, b: Play): Boolean {
        if (a.kind != b.kind || a.againstId != b.againstId) return false
        val (x, y) = cards(a) to cards(b)
        if ((x.isNotEmpty() || y.isNotEmpty()) && Conflicts.jaccard(x, y) < ALIKE) return false
        return (a.kind == Play.Kind.LINE && x.isNotEmpty()) || Conflicts.jaccard(words(a), words(b)) >= WORDS
    }

    private fun cards(p: Play) = p.allCards.map { it.lowercase() }.toSet()

    private fun words(p: Play) = p.title.lowercase().split(' ').filter { it.isNotEmpty() }.toSet()

    private fun ended(part: String, log: List<CampaignEntry>) = log.filter { it.kind == CampaignKinds.UNIT_ENDED && it.part == part && it.unitKind in WRITES }

    private fun of(e: CampaignEntry, drafts: List<Draft>) = drafts.filter { it.id in e.drafts || it.id == e.unit }.filter { it.ops.isNotEmpty() }

    private fun came(e: CampaignEntry, l: Look): Came {
        val its = of(e, l.drafts)
        fun new(d: Draft): Boolean {
            // Of two begun in one moment one is the first all the same.
            val before = l.drafts.filter { it.at < d.at || (it.at == d.at && it.id < d.id) }.flatMap { l.after.getValue(it.id) }
            return l.after.getValue(d.id).any { p -> before.none { repeats(p, it) } }
        }
        return when {
            its.any { it.state == DraftState.KEPT || (it.state == DraftState.HELD && new(it)) } -> Came.NEW
            its.any { it.state != DraftState.HELD && it.state !in DraftState.SETTLED } -> Came.OPEN
            // Given up for want of a connection: it was not tried.
            its.isEmpty() && Failover.gaveUp(e.why) -> Came.OPEN
            its.isEmpty() && e.why.startsWith("failed") -> Came.FAILED
            else -> Came.NOTHING
        }
    }

    /** What the last [MOST] units of [part] came to since something of it last changed, the newest first; those [but] left out. */
    private fun last(part: String, l: Look, but: Set<Came>): List<Pair<CampaignEntry, Came>> {
        val all = ended(part, l.log)
        val since = l.log.lastOrNull { (it.kind == CampaignKinds.STEER && it.target == part) || (it.kind == CampaignKinds.WAKES && it.part == part) || it.kind == CampaignKinds.RESUMED }?.n ?: 0
        val its = all.flatMap { e -> of(e, l.drafts).map { it.id } }.toSet()
        val touched = l.journal.filter { it.reverses != null && it.draft in its }.maxOfOrNull { it.at } ?: 0L
        return all.asReversed().asSequence().filter { it.n > since && it.at > touched }.map { it to came(it, l) }.filter { it.second !in but }.take(MOST).toList()
    }

    private fun circles(part: String, l: Look): Boolean =
        last(part, l, setOf(Came.OPEN, Came.FAILED)).let { it.size == MOST && it.take(ROUND).none { (_, c) -> c == Came.NEW } }

    private fun failing(part: String, l: Look): Boolean =
        last(part, l, setOf(Came.OPEN)).let { it.size == MOST && it.all { (_, c) -> c == Came.FAILED } && l.now - it.first().first.at < FAILED_MS }

    private fun said(part: String, log: List<CampaignEntry>) = log.lastOrNull { it.part == part && (it.kind == CampaignKinds.RESTS || it.kind == CampaignKinds.WAKES) }?.takeIf { it.kind == CampaignKinds.RESTS }

    /** The lines the log takes now: each of [parts] that begins to rest, or is taken up again. None that is said already. */
    fun turns(parts: List<Part>, l: Look): List<CampaignEntry> = parts.mapNotNull { p ->
        val rests = said(p.id, l.log)
        val round = circles(p.id, l)
        when {
            rests == null -> CampaignEntry(0, l.now, CampaignKinds.RESTS, part = p.id, target = l.print, why = p.words + SO).takeIf { round }
            l.print.isNotEmpty() && rests.target != l.print -> CampaignEntry(0, l.now, CampaignKinds.WAKES, part = p.id, why = DECK)
            round -> null
            else -> CampaignEntry(0, l.now, CampaignKinds.WAKES, part = p.id, why = TOUCHED)
        }
    }

    /** The parts no unit writes for now: those the log says rest, and those whose last units all failed within the hour. */
    fun now(parts: List<Part>, l: Look): Set<String> = parts.map { it.id }.filter { said(it, l.log) != null || failing(it, l) }.toSet()

    /** Whether every one of [parts] a unit of [runnable] could write for is [resting]. */
    fun all(parts: List<Part>, resting: Set<String>, runnable: Set<String>): Boolean =
        parts.filter { p -> Allocation.WRITING[p.kind].orEmpty().any { it in runnable } }.let { ps -> ps.isNotEmpty() && ps.all { it.id in resting } }

    /** Where every part rests, each of [resting] is looked at again by one unit: as the next cycle begins, then once a day. */
    fun again(resting: Set<String>, log: List<CampaignEntry>, now: Long): Set<String> {
        val cycle = log.lastOrNull { it.kind == CampaignKinds.CYCLE_BEGAN }?.n ?: return emptySet()
        return resting.filter { p ->
            val rests = said(p, log)?.n ?: return@filter false
            val last = log.lastOrNull { it.kind == CampaignKinds.UNIT_QUEUED && it.part == p && it.n > rests }
            if (last == null) cycle > rests else now - last.at >= DAY_MS
        }.toSet()
    }

    /** The drafts of each part that are written and in no playbook: they wait for the advisor or the person. */
    fun waiting(parts: List<Part>, log: List<CampaignEntry>, drafts: List<Draft>): Map<String, Int> {
        val part = log.filter { it.kind == CampaignKinds.UNIT_QUEUED }.associate { it.unit to it.part }
        val counts = drafts.filter { it.state in WAITING }.groupingBy { part[it.unit].orEmpty() }.eachCount()
        return parts.map { it.id }.filter { it in counts }.associateWith { counts.getValue(it) }
    }

    private val WAITING = setOf(DraftState.HELD, DraftState.WAITING, DraftState.AWAITING_KEEPER)

    /** What the planner is told of them: numbers, and which parts rest. */
    fun words(waiting: Map<String, Int>, resting: Set<String>): String =
        (waiting.keys + resting).sorted().joinToString("\n") { p ->
            "- $p: " + listOfNotNull(waiting[p]?.let { "$it draft${if (it == 1) "" else "s"} wait" }, "it rests, and takes no writing unit now".takeIf { p in resting }).joinToString("; ")
        }

    /**
     * What a unit on [part] is shown of the campaign's drafts for it, none of them in the playbook: so that it never writes one
     * again. One that read from outside the app is named by its cards alone, as [known] spells them: no word that was read there
     * goes on to a unit that read nothing. Empty when there is none.
     */
    fun shown(part: String, log: List<CampaignEntry>, drafts: List<Draft>, known: (String) -> String?): String {
        val units = log.filter { it.kind == CampaignKinds.UNIT_QUEUED && it.part == part }.map { it.unit }.toSet()
        val its = drafts.filter { it.unit in units && it.state != DraftState.KEPT && it.state != DraftState.OPEN && it.ops.isNotEmpty() }
        val lines = its.sortedByDescending { it.at }.flatMap { d ->
            d.after.map { p ->
                val named = p.allCards.mapNotNull(known).distinct().take(12).joinToString()
                "- ${d.state}: ${p.kind.word}, " + if (d.outsideSourced) "with ${named.ifEmpty { "no card named" }}" else OneLine.of(p.title, 120)
            }
        }.take(SHOWN)
        if (lines.isEmpty()) return ""
        return "\n\n## Written for this part already, and not in the playbook\n" +
            "They wait for the owner or the advisor, or were refused. Never write one of them again: write what they lack, or nothing.\n" +
            Untrusted.wrap("this campaign's own drafts", lines.joinToString("\n"))
    }

    /** What a campaign in [state] says beside it: the drafts that wait ([ForReview]), and the parts that rest and what wakes one. */
    fun page(state: String, held: Int, log: List<CampaignEntry>): String {
        val rests = if (state == Campaign.RUNNING) log.map { it.part }.distinct().mapNotNull { said(it, log)?.why?.removeSuffix(SO) } else emptyList()
        return listOfNotNull(ForReview.words(state, held).ifEmpty { null }, if (rests.isEmpty()) null else "At rest: ${rests.joinToString()}. $WAKE").joinToString(". ")
    }

    /** What takes a part up again, as the person is told it. */
    const val WAKE = "A mark, a Keep, another version of the deck or Go on takes it up again"

    /** What the person is told as a part begins to rest ([rests], their words), once: [every] when no part is left. */
    fun note(campaign: String, rests: List<String>, every: Boolean): String =
        "$campaign. The study of ${rests.joinToString(" and of ")} ${if (rests.size == 1) "rests" else "rest"}: its last units brought nothing new. " +
            if (every) "Every part rests now, and is looked at once a day. $WAKE."
            else "The rest of the campaign goes on. $WAKE."
}
