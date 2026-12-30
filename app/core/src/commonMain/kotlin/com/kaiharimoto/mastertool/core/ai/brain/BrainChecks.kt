package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlin.math.roundToInt

/**
 * What a check of the brain found (Phase W, W.2a): a reach measured, a contradiction, an item that cannot be checked yet, a
 * card's facts or a matchup's rate — the app's readings, never the model's words. Kept apart from wave 1's `Play.check`,
 * which means "a run verified it" and is read at the table: a refutation never sits there (the review of the W.2 plan, 2).
 *
 * Each record is about one item as its words stood ([print], the entry's `LinePrint`) on one deck ([deck], `Ledger`'s
 * print): an edit or a new deck version lets it go, as wave 1's checks do. On this device only
 * (`<data>/ai/brain/<deck>.checks.json`): every check is the same from its seed, so another device runs it again rather
 * than trusting a copy.
 */
@Serializable
data class BrainCheck(
    /** The brain item's id: `p:<id>` or `g:<hash>`. */
    val item: String,
    /** "line", "card", "matchup". */
    val kind: String,
    val print: String,
    val deck: String = "",
    /** The state it reads as: a [BrainState] word ("measured", "contradicted", "uncheckable", "checked"). */
    val state: String,
    val why: String,
    val at: Long,
    val seed: Long? = null,
    /** A line's reach: followed in [followed] of [decided] hands. */
    val followed: Int? = null,
    val decided: Int? = null,
    /** The effects library it ran on (`FxTrust.library`): written effects that changed since are a re-check. */
    val library: String = "",
    /**
     * The cards its run played, by code (the review of 46658159): a ruling's position played through a script a crew asked for
     * and the person has not played is shown, never checked — as a line's check is, by its own cards.
     */
    val cards: List<Int> = emptyList(),
)

object BrainChecks {
    const val FOLDER = "brain"

    fun path(deckId: String): String = "$FOLDER/${AiMemory.safeId(deckId)}.checks.json"

    private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    /** A bare array, for good; a record that cannot be read is passed over. */
    fun read(text: String?): List<BrainCheck> = readOrNull(text).orEmpty()

    /** [read], telling a file that does not read (null) from an empty one: for whoever writes it back. */
    fun readOrNull(text: String?): List<BrainCheck>? =
        if (text.isNullOrBlank()) emptyList() else runCatching { JSON.decodeFromString(ListSerializer(BrainCheck.serializer()), text) }.getOrNull()

    fun write(list: List<BrainCheck>): String = JSON.encodeToString(ListSerializer(BrainCheck.serializer()), list)

    /** [list] with [c] as its item's latest of its kind: one record an item and kind, so the file never grows by re-checking. */
    fun put(list: List<BrainCheck>, c: BrainCheck): List<BrainCheck> = list.filterNot { it.item == c.item && it.kind == c.kind } + c

    /** [item]'s latest record that still stands: its words unchanged ([print]) and, when [prints] are known, on this deck. */
    fun standing(list: List<BrainCheck>, item: String, print: String, prints: Set<String>): BrainCheck? =
        list.filter { it.item == item && it.print == print && (prints.isEmpty() || it.deck.isBlank() || it.deck in prints) }.maxByOrNull { it.at }

    /**
     * [book] as Ai plays from it: without the entries a check contradicts on the deck as it is ([prints]; none: on any). A
     * check on another version of the deck, or of other words, says nothing of the entry as it stands.
     */
    fun unrefuted(book: Playbook, list: List<BrainCheck>, prints: Set<String>): Playbook {
        val left = book.entries.filterNot { standing(list, "p:${it.id}", LinePrint.of(it), prints)?.state == BrainState.CONTRADICTED.word }
        return if (left.size == book.entries.size) book else book.copy(entries = left)
    }

    /**
     * The lines' measured rates as sources a guide write is judged against (the review of 2aeebc15): each line record on
     * the deck as it stands ([deck], `Ledger`'s print) with hands that decided, said as the run said it — "followed in k
     * of n hands: P %", with the effects library it ran on. A guide entry that writes that rate passes `Evidence.judge`
     * from it, its proof stamped with the print and the library, and goes stale with either like any other.
     */
    fun sources(list: List<BrainCheck>, deck: String): List<Evidence.Source> =
        if (deck.isEmpty()) emptyList()
        else list.filter { it.kind == "line" && it.deck == deck && (it.decided ?: 0) > 0 && it.followed != null }.map { c ->
            val n = c.decided!!
            val k = c.followed!!
            val pct = (k * 1000.0 / n).roundToInt() / 10.0
            Evidence.Source(
                Evidence.LINE_REACH,
                """{"item":"${c.item}","hands":$n,"seed":${c.seed ?: 0}}""",
                "${c.item} followed in $k of $n hands: ${if (pct % 1.0 == 0.0) pct.toInt().toString() else pct.toString()} %" +
                    if (c.library.isNotEmpty()) "\nlibrary ${c.library}" else "",
            )
        }
}
