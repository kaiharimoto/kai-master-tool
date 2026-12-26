package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration

/**
 * The progress chapter (Phase X, `X.md` §10.1): a chapter of the deck's book with a reserved id, written **whole by code**
 * at each cycle's end and when a hold is raised — no model writes a word of it. Its numbers come from the journal, the
 * campaign's log and the calibration, and every one sits in a table row whose last column says where it came from.
 * The desk is the book's only writer while a campaign runs; the phone never edits it.
 */
object ProgressChapter {
    const val ID = "swarm-progress"
    const val SOURCE = "Source"

    /** How a unit that failed says so, first in its line. */
    private const val FAILED = "failed"
    private const val REASON_CHARS = 160

    data class Input(
        val campaign: Campaign,
        val view: CampaignView,
        val journal: List<JournalEntry>,
        /** Entries after this one are "since the last cycle". */
        val since: Int,
        val calibration: List<KeeperCalibration.Reading>,
        val spend: WarnLine.Reading,
        /** Each connection's state in words: "claude-opus on c1: answering", "gpt on c2: out until 14:20". */
        val providers: List<String> = emptyList(),
        /** Sleep's own suggestion, when the brain passes its thresholds (§12): the swarm never starts one. */
        val sleepSuggestion: String = "",
        /** The campaign's log as it stands before this cycle's end is in it: which units failed is read from it. */
        val log: List<CampaignEntry> = emptyList(),
        /** When it is written, as this desk says a time: "26 Dec 2026, 07:14". */
        val written: String = "",
    )

    /** Why each unit that failed since the last cycle did, in the provider's or the app's words, one line each. */
    fun failures(log: List<CampaignEntry>): List<String> = log.drop(log.indexOfLast { it.kind == CampaignKinds.CYCLE_BEGAN } + 1)
        .filter { it.kind == CampaignKinds.UNIT_ENDED && it.why.startsWith(FAILED) }
        .map { it.why.removePrefix(FAILED).removePrefix(":").trim().take(REASON_CHARS).ifBlank { "no reason was given" } }

    fun build(i: Input): GuideBook.Chapter {
        val standing = KeepJournal.standing(i.journal)
        val recent = KeepJournal.decisions(i.journal).filter { it.n > i.since }
        val from = recent.minOfOrNull { it.n }
        val to = recent.maxOfOrNull { it.n }
        val range = if (from == null) "the journal (nothing new)" else "the journal, entries $from–$to"
        val counts = JournalOutcome.entries.filter { it != JournalOutcome.WAITING }.map { o -> listOf(o.word.replaceFirstChar { it.uppercase() }, recent.count { it.outcome == o }.toString(), range) }
        val kinds = recent.groupBy { it.kind.ifBlank { "other" } }.map { (k, es) ->
            listOf(k, es.count { it.outcome == JournalOutcome.KEPT }.toString(), es.count { it.outcome == JournalOutcome.UNDONE }.toString(),
                es.count { it.outcome == JournalOutcome.HELD }.toString(), es.count { it.outcome == JournalOutcome.REFUSED }.toString(), range)
        }
        val refusedBy = recent.filter { it.outcome == JournalOutcome.REFUSED }.groupBy { it.by.gate.ifBlank { "a gate" } }
            .map { (g, es) -> listOf(g, es.size.toString(), range) }
        val waiting = standing.values.filter { it.outcome == JournalOutcome.HELD }
        val outsideKept = standing.values.count { it.outcome == JournalOutcome.KEPT && it.outsideSourced }
        val sameModel = standing.values.count { it.sameModel }
        val queue = i.view.queued.take(10).map { u -> listOf(u.unit, u.kind, u.part.ifBlank { "—" }, "the campaign's log") }
        val failed = failures(i.log)
        val commonest = failed.groupingBy { it }.eachCount().maxByOrNull { it.value }?.key
        val failing = if (commonest == null) emptyList() else listOf(Block.Table(listOf("Units that failed", "The commonest reason", SOURCE), listOf(listOf(failed.size.toString(), commonest, "the campaign's log")), "$ID/since/failed"))
        val sections = buildList {
            add(GuideBook.Section(
                "$ID/since", "Since the last cycle",
                listOf(Block.Table(listOf("Outcome", "Drafts", SOURCE), counts, "$ID/since/counts")) +
                    (if (kinds.isNotEmpty()) listOf(Block.Table(listOf("Kind", "Kept", "Undone", "Held", "Refused", SOURCE), kinds, "$ID/since/kinds")) else emptyList()) + failing,
            ))
            if (refusedBy.isNotEmpty()) add(GuideBook.Section("$ID/refused", "What the gates refused", listOf(Block.Table(listOf("Gate", "Drafts", SOURCE), refusedBy, "$ID/refused/t"))))
            add(GuideBook.Section(
                "$ID/waiting", "What waits for you",
                listOf(
                    Block.Table(listOf("What", "Count", SOURCE), listOf(
                        listOf("Held for you", waiting.size.toString(), "the journal's standing decisions"),
                        listOf("Kept from outside the app", outsideKept.toString(), "the journal's standing decisions"),
                        listOf("Judged by the model that wrote it", sameModel.toString(), "the journal's standing decisions"),
                    ), "$ID/waiting/t"),
                ) + if (waiting.isEmpty()) emptyList() else listOf(
                    Block.Table(listOf("Held", "Why", SOURCE), waiting.take(10).map { listOf(it.title, it.reasons.firstOrNull() ?: "held", "journal entry ${it.n}") }, "$ID/waiting/held"),
                ),
            ))
            add(GuideBook.Section(
                "$ID/advisor", "The advisor, as you checked it",
                listOf(Block.Table(listOf("Class", "Agreed", "Checked", "Paused", SOURCE), i.calibration.map { r ->
                    listOf(r.cls.words, r.agreed.toString(), r.sampled.toString(), if (r.paused) "yes: ${r.why}" else "no", "your spot checks")
                }, "$ID/advisor/t")),
            ))
            add(GuideBook.Section(
                "$ID/spend", "Spending",
                listOf(Block.Text(WarnLine.words(i.spend) + " $SPEND_SOURCE", id = "$ID/spend/today")) +
                    if (i.providers.isEmpty()) emptyList() else listOf(Block.Table(listOf("Connection", SOURCE), i.providers.map { listOf(it, "this desk's connections") }, "$ID/spend/providers")),
            ))
            if (queue.isNotEmpty()) add(GuideBook.Section("$ID/queue", "Next in the queue", listOf(Block.Table(listOf("Unit", "Kind", "Part", SOURCE), queue, "$ID/queue/t"))))
            if (i.sleepSuggestion.isNotBlank()) add(GuideBook.Section("$ID/sleep", "A sleep, suggested", listOf(Block.Text(i.sleepSuggestion + " $SLEEP_SOURCE", id = "$ID/sleep/t"))))
        }
        return GuideBook.Chapter(ID, "Progress: ${i.campaign.name.ifBlank { "the campaign" }}", "What the swarm did, written by the app from its journal and log${if (i.written.isBlank()) "" else " on ${i.written}"}.", sections)
    }

    /**
     * [book] with [chapter] in its place: replaced whole where it was, else added after the regional view (or first). A book
     * that does not exist yet starts as this chapter alone.
     */
    fun into(book: GuideBook?, chapter: GuideBook.Chapter, title: String): GuideBook {
        val b = book ?: GuideBook(title = title)
        val at = b.chapters.indexOfFirst { it.id == chapter.id }
        val chapters = if (at >= 0) b.chapters.toMutableList().also { it[at] = chapter } else {
            val after = b.chapters.indexOfFirst { it.id == RESERVED_FIRST }
            b.chapters.toMutableList().also { it.add(after + 1, chapter) }
        }
        return b.copy(chapters = chapters)
    }

    private const val SPEND_SOURCE = "(the campaign's log, priced at list)."
    private const val SLEEP_SOURCE = "(Sleep's own thresholds)."
    private val SOURCED = listOf(SPEND_SOURCE, SLEEP_SOURCE)

    /** The regional view's reserved id (X.4): always the book's first chapter. */
    const val RESERVED_FIRST = "swarm-regional"

    /** Whether every number in [chapter] is in a table row that names its source (`ProgressChapterTest`). */
    fun everyNumberHasASource(chapter: GuideBook.Chapter): Boolean = chapter.sections.all { s ->
        s.blocks.all { b ->
            when (b) {
                is Block.Table -> b.header.lastOrNull() == SOURCE && b.rows.all { it.lastOrNull()?.isNotBlank() == true }
                is Block.Text -> !Regex("\\d").containsMatchIn(b.text) || SOURCED.any { b.text.endsWith(it) }
                else -> true
            }
        }
    }
}
