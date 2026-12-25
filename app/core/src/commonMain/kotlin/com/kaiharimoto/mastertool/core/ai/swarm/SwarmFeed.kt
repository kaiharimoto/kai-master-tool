package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * What the desk tells a paired phone of Heavy Swarm (Phase X, `X.md` §10.2), beside `RemoteFeed` over the door and sealed
 * into sync's mail folder: the campaigns' state, lanes and spend against the line, the journal's newest rows, and the
 * status of the newest waiting, held and refused drafts. Words and states only — never a transcript, a brief, a key or a
 * draft's whole text. Bounded by [MOST_ROWS] and [BYTES_MOST].
 */
@Serializable
data class SwarmFeed(
    val at: Long = 0,
    val campaigns: List<CampaignCard> = emptyList(),
    val journal: List<Row> = emptyList(),
    val drafts: List<DraftStatus> = emptyList(),
    /** The calibration classes and how each reads (§5.8), for the phone's spot check. */
    val classes: List<ClassCard> = emptyList(),
    /** The failover orders saved on the desk, by name: what a Route may name. */
    val orders: List<String> = emptyList(),
) {
    @Serializable
    data class CampaignCard(
        val id: String,
        val name: String,
        val deck: String,
        val state: String,
        val running: Int = 0,
        val queued: Int = 0,
        /** Today's spot check (§5.8): the decisions code drew for the person to look at first. */
        val spot: List<Int> = emptyList(),
        val waiting: Int = 0,
        val held: Int = 0,
        /** "Today: $212, over your $150 line" — the warning line's words (D8). */
        val spend: String = "",
        val providers: String = "",
        val counts: Map<String, Int> = emptyMap(),
        val print: String = "",
        /** What a steer mark may name (the X.4 review): the campaign's parts, by id and in words. The desk refuses any other. */
        val targets: List<Target> = emptyList(),
        /** "Waiting for you: 20 drafts to review" ([ForReview.words]), or empty. */
        val review: String = "",
    )

    /** A part a steer mark may be put on. */
    @Serializable
    data class Target(val id: String, val words: String)

    /** One journal entry as the phone shows it, with its [print]: what a reversal signs. */
    @Serializable
    data class Row(
        val campaign: String,
        val n: Int,
        val title: String,
        val outcome: String,
        val by: String,
        val kind: String = "",
        val reasons: List<String> = emptyList(),
        val sure: Int = 0,
        val outside: Boolean = false,
        val sameModel: Boolean = false,
        val reversed: Boolean = false,
        val why: String = "",
        val at: Long = 0,
        val cls: String = "",
        val print: String = "",
        /**
         * The draft's standing decision when this row was shown (the X.3 review): its number and outcome. A reversal is signed
         * over them, so a decision that moved since (another reversal, a keep from the desk) is refused, never applied on top.
         */
        val standing: Int = 0,
        val standingOutcome: String = "",
    )

    /** A draft's status by item, for the reader's overlay (§10.2): drawn from the feed, never from a synced file. */
    @Serializable
    data class DraftStatus(val campaign: String, val draft: String, val title: String, val outcome: String, val entry: Int = 0, val chapter: String = "")

    @Serializable
    data class ClassCard(val cls: String, val words: String, val paused: Boolean, val print: String = "", val campaign: String = "")

    companion object {
        const val MOST_ROWS = 60
        const val MOST_DRAFTS = 200
        const val BYTES_MOST = 96_000
        const val REASON_CHARS = 300

        private val JSON = Json { ignoreUnknownKeys = true }

        /** A journal entry as a row, with its print. */
        fun row(e: JournalEntry, cls: String, reversed: Boolean, standing: JournalEntry? = null): Row {
            val r = Row(
                e.campaign, e.n, e.title.take(200), e.outcome.word, e.by.words.take(120), e.kind, e.reasons.take(4).map { it.take(REASON_CHARS) },
                e.sure, e.outsideSourced, e.sameModel, reversed, e.why.take(300), e.at, cls,
                standing = standing?.n ?: 0, standingOutcome = standing?.outcome?.word.orEmpty(),
            )
            return r.copy(print = print(r))
        }

        /** What the phone signs for [r]: worked out on the phone from what it shows, never taken on the desk's word. */
        fun print(r: Row): String = Sha256.hex(
            (listOf(r.campaign, r.n, r.title, r.outcome, r.by, r.reasons.joinToString("\n"), r.outside, r.sameModel) +
                if (r.standing != 0) listOf(r.standing, r.standingOutcome) else emptyList()).joinToString("\n"),
        )

        /** A batch's print: the SHA-256 of its rows' prints joined in order. */
        fun batchPrint(rows: List<Row>): String = Sha256.hex(rows.joinToString("\n") { print(it) })

        fun print(c: CampaignCard): String = Sha256.hex(listOf(c.id, c.name, c.deck, c.state).joinToString("\n"))

        fun print(c: ClassCard): String = Sha256.hex((listOf(c.cls, c.words, c.paused) + if (c.campaign.isNotBlank()) listOf(c.campaign) else emptyList()).joinToString("\n"))

        /** Whether [r] is held for the person still: what the Held tab lists. */
        fun awaits(r: Row): Boolean = r.outcome == JournalOutcome.HELD.word && !r.reversed && (r.standing == 0 || r.standing == r.n)

        /**
         * Of a campaign's [decisions], those a phone is sent: the newest [MOST_ROWS], and the oldest still held for the person,
         * as many as one signature covers, however long ago each was held (B819).
         */
        fun shown(decisions: List<JournalEntry>, standing: Map<String, JournalEntry>, reversed: Set<Int>): List<JournalEntry> {
            val held = decisions.filter { it.outcome == JournalOutcome.HELD && it.n !in reversed && standing[it.draft]?.n == it.n }
            return (held.sortedBy { it.n }.take(RemoteMessages.SWARM_BATCH) + decisions.takeLast(MOST_ROWS)).distinctBy { it.n }.sortedBy { it.n }
        }

        /** [rows] in the order they are left out from the end: what waits for the person first, each campaign's oldest in turn, then the newest. */
        private fun wanted(rows: List<Row>): List<Row> {
            val held = rows.filter(::awaits).groupBy { it.campaign }.values
                .flatMap { its -> its.sortedBy { it.n }.take(RemoteMessages.SWARM_BATCH).withIndex() }
                .sortedBy { it.index }.map { it.value }
            val first = held.toHashSet()
            return held + rows.filter { it !in first }.sortedByDescending { it.n }
        }

        /** [f] bounded: what waits for the person, then the newest rows and drafts, fewer until the whole fits [BYTES_MOST]. */
        fun encode(f: SwarmFeed): String {
            val rows = wanted(f.journal)
            var most = MOST_ROWS
            while (true) {
                val clipped = f.copy(
                    journal = rows.take(most).sortedByDescending { it.n },
                    drafts = f.drafts.takeLast(minOf(MOST_DRAFTS, most * 4)),
                    campaigns = f.campaigns.take(10),
                )
                val text = JSON.encodeToString(serializer(), clipped)
                if (text.length <= BYTES_MOST || most == 0) return text
                most /= 2
            }
        }

        fun decode(text: String?): SwarmFeed? = text?.let { runCatching { JSON.decodeFromString(serializer(), it) }.getOrNull() }

        /** The journal's sealed pages in the desk's mail folder (§5.7): 50 entries a page, the newest 400 kept. */
        const val PAGE = 50
        const val PAGES = 8

        fun pagePath(campaign: String, k: Int) = "mail/desk/swarm/${campaign.filter { it.isLetterOrDigit() || it == '-' }.take(60)}/page-$k.json"

        /** [rows] cut into pages, newest first: page 0 the newest [PAGE]. */
        fun pages(rows: List<Row>): List<List<Row>> = rows.sortedByDescending { it.n }.take(PAGE * PAGES).chunked(PAGE)

        fun encodePage(rows: List<Row>): String = JSON.encodeToString(ListSerializer(Row.serializer()), rows)

        fun decodePage(text: String?): List<Row> = text?.let { runCatching { JSON.decodeFromString(ListSerializer(Row.serializer()), it) }.getOrNull() }.orEmpty()
    }
}
