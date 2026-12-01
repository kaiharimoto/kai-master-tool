package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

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
)

object BrainChecks {
    const val FOLDER = "brain"

    fun path(deckId: String): String = "$FOLDER/${AiMemory.safeId(deckId)}.checks.json"

    private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    /** A bare array, for good; a record that cannot be read is passed over. */
    fun read(text: String?): List<BrainCheck> = text?.let { t ->
        runCatching { JSON.decodeFromString(ListSerializer(BrainCheck.serializer()), t) }.getOrNull()
    }.orEmpty()

    fun write(list: List<BrainCheck>): String = JSON.encodeToString(ListSerializer(BrainCheck.serializer()), list)

    /** [list] with [c] as its item's latest of its kind: one record an item and kind, so the file never grows by re-checking. */
    fun put(list: List<BrainCheck>, c: BrainCheck): List<BrainCheck> = list.filterNot { it.item == c.item && it.kind == c.kind } + c

    /** [item]'s latest record that still stands: its words unchanged ([print]) and, when [prints] are known, on this deck. */
    fun standing(list: List<BrainCheck>, item: String, print: String, prints: Set<String>): BrainCheck? =
        list.filter { it.item == item && it.print == print && (prints.isEmpty() || it.deck.isBlank() || it.deck in prints) }.maxByOrNull { it.at }
}
