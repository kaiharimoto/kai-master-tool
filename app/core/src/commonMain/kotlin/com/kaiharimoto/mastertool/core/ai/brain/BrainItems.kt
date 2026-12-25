package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.report.GuideDoc

/**
 * How Ai knows an item of what it learned about a deck (Phase W, W.1b; `docs/phases/W.md` §4.1), read from the stores as
 * they stand — never a word the model typed, and never stored beside them. Only a run raises an item: wave 1's
 * `Play.check` for a playbook entry, the evidence ledger's check for a guide entry's numbers.
 */
enum class BrainState(val word: String, val means: String) {
    /** Someone said it: the author, the person or Ai. */
    SAID("said", "said, not checked"),

    /** A replay or the author shows it happening: sourced, not checked by the app. */
    SHOWN("shown", "shown by a source, not checked"),

    /** A run of the app's proved it on the deck as it is. */
    CHECKED("checked", "checked by a run"),

    /** A run measured how often it holds, short of every time: "follows in 31 of 40 hands" (W.2a). */
    MEASURED("measured", "measured by a run, short of always"),

    /** A run proved it once, on a deck or words that have changed since. */
    STALE("stale", "checked once; changed since"),

    /** Checked again, and the number no longer holds. */
    CONTRADICTED("contradicted", "a check says otherwise"),

    /** No run can check it yet: it needs cards whose effects are not written. */
    UNCHECKABLE("uncheckable", "needs cards not written yet"),
}

/** One item of a deck's brain: a playbook entry or a guide entry, with its state and why. */
data class BrainItem(
    /** `p:<id>` for a playbook entry, `g:<hash>` for a guide entry. */
    val id: String,
    /** "playbook" or "guide". */
    val layer: String,
    /** The playbook's kind ("line", "decision" …), or the guide's label ("Game plan" …). */
    val kind: String,
    val title: String,
    val cards: List<String>,
    val state: BrainState,
    /** Why it stands so, in a few words: "engine, 2026-11-30", "needs Ash Blossom", "per the author". */
    val why: String = "",
    /** Whose word it is: [BrainItems.PERSON], [BrainItems.AUTHOR] (a course's, a video's) or [BrainItems.AI] (worked out). */
    val source: String = "",
)

/** A deck's brain counted: by layer and state, for the panel and `brain_state`. */
data class BrainCounts(val byLayer: Map<String, Map<BrainState, Int>>) {
    val total: Int get() = byLayer.values.sumOf { it.values.sum() }

    fun of(state: BrainState): Int = byLayer.values.sumOf { it[state] ?: 0 }
}

object BrainItems {
    const val PLAYBOOK = "playbook"
    const val GUIDE = "guide"

    const val PERSON = "person"
    const val AUTHOR = "author"
    const val AI = "ai"

    /**
     * Every playbook entry as an item. [inert] says a card's effects are not written (`FxTrust`), which makes a line that
     * needs it uncheckable — computed by the caller off the frame thread, since it reads the effects library.
     */
    fun of(
        book: Playbook,
        prints: Set<String> = emptySet(),
        /** The brain's own check records (W.2a): a contradiction, a measured reach, a card no run can play yet. */
        checks: List<BrainCheck> = emptyList(),
        /**
         * O.4e: the names of cards among a check's cards whose scripts a crew asked for and the person has not played: a check
         * through one is said, never CHECKED. Empty for none.
         */
        aiScripts: (List<Int>) -> List<String> = { emptyList() },
        // Last, so a call's trailing lambda is still the inert test.
        inert: (String) -> Boolean = { false },
    ): List<BrainItem> = book.entries.map { p ->
        val record = BrainChecks.standing(checks, "p:${p.id}", LinePrint.of(p), prints)
        val stuck = if (p.kind == Play.Kind.LINE) p.allCards.filter(inert) else emptyList()
        // [prints]: the deck's prints as it stands (saved, the builder's), or empty when that cannot be said — then a check on
        // another version is neither stale nor proven by this read, as the playbook's view leaves it.
        val otherDeck = p.check?.deck?.let { it.isNotBlank() && prints.isNotEmpty() && it !in prints } == true
        val (state, why) = when {
            // A run that contradicts it outranks one that verified it on blanks: the real hands are what a game deals.
            record?.state == BrainState.CONTRADICTED.word -> BrainState.CONTRADICTED to here(record.why)
            // A run since its check that could not play it (W.3b: an effect no longer written) leaves it uncheckable — never
            // contradicted, and never still checked on a run no one can make again.
            p.checked && record?.state == BrainState.UNCHECKABLE.word && record.at >= (p.check?.at ?: 0) -> BrainState.UNCHECKABLE to here(record.why)
            p.checked && stuck.isNotEmpty() -> BrainState.UNCHECKABLE to "checked once; " + stuck.take(3).joinToString(", ") + if (stuck.size == 1) "'s effect isn't written now" else "'s effects aren't written now"
            p.check != null && !p.checked -> BrainState.STALE to "its words changed since its check"
            otherDeck -> BrainState.STALE to "checked on another version of the deck"
            // A check through Ai's own unasked script (O.4e) is shown, never checked, until the person plays it.
            p.checked && aiScripts(p.check!!.cards).isNotEmpty() -> BrainState.SHOWN to "checked on Ai's script for " + aiScripts(p.check.cards).take(3).joinToString(", ")
            p.checked -> BrainState.CHECKED to ("${p.check!!.tool}, checked" + (record?.takeIf { it.state == BrainState.MEASURED.word }?.let { "; " + here(it.why) } ?: ""))
            // A card entry about a card this version of the deck no longer holds: out of date, never refuted.
            record?.state == BrainState.STALE.word -> BrainState.STALE to here(record.why)
            record?.state == BrainState.UNCHECKABLE.word -> BrainState.UNCHECKABLE to here(record.why)
            // A ruling an engine position plays (W.2b): checked by the app's own run, never by words — unless the run went
            // through Ai's own unasked script (O.4e, the review of 46658159): then shown, as a line's check would be.
            record?.state == BrainState.CHECKED.word && aiScripts(record.cards).isNotEmpty() ->
                BrainState.SHOWN to "checked on Ai's script for " + aiScripts(record.cards).take(3).joinToString(", ")
            record?.state == BrainState.CHECKED.word -> BrainState.CHECKED to here(record.why)
            record?.state == BrainState.MEASURED.word -> BrainState.MEASURED to here(record.why)
            // Run, and still only said: a matchup with too few games ("4 games played: too few to measure").
            record?.state == BrainState.SAID.word -> BrainState.SAID to here(record.why)
            record?.state == BrainState.SHOWN.word -> BrainState.SHOWN to here(record.why)
            stuck.isNotEmpty() -> BrainState.UNCHECKABLE to "needs " + stuck.take(3).joinToString(", ") + if (stuck.size > 3) " and ${stuck.size - 3} more" else ""
            p.trust == Play.Confidence.SHOWN -> BrainState.SHOWN to (p.sources.firstOrNull()?.ref ?: "shown")
            else -> BrainState.SAID to if (p.unchecked) "said verified; no run behind it" else p.trust.word
        }
        BrainItem("p:${p.id}", PLAYBOOK, p.kind.word, p.title, p.allCards.toList(), state, why, sourceOf(p))
    }

    /** Whose word an entry is: worked out by Ai, the person's own, or an author's (a course, a video, a replay). */
    fun sourceOf(p: Play): String = when {
        p.confidence == Play.Confidence.INFERRED || p.unchecked -> AI
        // The skills write the person's as "the person, <date>" (PLAYBOOK_STEP): a prefix, never a word inside ("YouTube: …").
        p.sources.any { saidByPerson(it.ref) } -> PERSON
        p.sources.isEmpty() -> AI
        else -> AUTHOR
    }

    /** Whether a source's [ref] says the person said it: "the person, 2026-11-01", never "The Personal Guide" (B33). */
    fun saidByPerson(ref: String): Boolean {
        val r = ref.trim()
        return r.startsWith(Evidence.PERSON, ignoreCase = true) && r.getOrNull(Evidence.PERSON.length)?.isLetterOrDigit() != true
    }

    /**
     * Every guide entry as an item, its state from the evidence [ledger] (by the entry's words, as the ledger keys it).
     * An entry the ledger holds nothing of is said; a quoted number is shown, never checked.
     */
    fun guide(entries: List<String>, ledger: List<Proven>): List<BrainItem> {
        val proven = ledger.associateBy { it.entry }
        return entries.map { e ->
            val (label, body) = GuideDoc.split(e)
            val p = proven[e]
            val (state, why) = when (p?.status) {
                null -> BrainState.SAID to "no number checked"
                // Ai's own code never raises an entry to checked (W.4d): shown, said as its code's.
                Proven.Status.CHECKED -> if (Evidence.byCode(p)) BrainState.SHOWN to Evidence.proofWords(p.proofs.first { it.code.isNotEmpty() })
                else BrainState.CHECKED to (p.proofs.firstOrNull()?.tool?.let { "by $it" } ?: "checked")
                Proven.Status.STALE -> BrainState.STALE to "the deck changed since its check"
                Proven.Status.CONTRADICTED -> BrainState.CONTRADICTED to p.note.ifBlank { "a check says otherwise" }
                Proven.Status.QUOTED -> BrainState.SHOWN to "someone else's number, quoted"
                Proven.Status.ESTIMATE -> BrainState.SAID to "an estimate, said as one"
            }
            BrainItem(guideId(e), GUIDE, label, body.take(120), cardsIn(body), state, why)
        }
    }

    /**
     * A guide entry's id: `g:` and a hash of its words with the label taken off, lowercased and its spaces collapsed — so
     * moving an entry between sections keeps its id. A reworded entry is a new id until W.3 carries ids across a rewording.
     */
    fun guideId(entry: String): String {
        val body = GuideDoc.split(entry).second
        val norm = body.lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
        var h = -0x340d631b7bdddcdbL
        for (c in norm) {
            h = h xor c.code.toLong()
            h *= 0x100000001b3L
        }
        return "g:" + (h ushr 1).toString(36)
    }

    /** The `[[Card]]` names in a guide entry's words. */
    private fun cardsIn(text: String): List<String> =
        Regex("\\[\\[([^\\]]+)\\]\\]").findAll(text).map { it.groupValues[1].trim() }.distinct().toList()

    fun count(items: List<BrainItem>): BrainCounts =
        BrainCounts(items.groupBy { it.layer }.mapValues { (_, xs) -> xs.groupingBy { it.state }.eachCount() })

    /**
     * Items matching [query] (words in the title, kind or cards; all when blank), of [layer], [state] and [card] when given,
     * best first: every word found counts, a card named counts double, a checked item breaks ties.
     */
    fun search(items: List<BrainItem>, query: String = "", layer: String? = null, state: BrainState? = null, card: String? = null): List<BrainItem> {
        val words = query.lowercase().split(Regex("\\W+")).filter { it.length > 1 }
        return items.asSequence()
            .filter { layer == null || it.layer == layer }
            .filter { state == null || it.state == state }
            .filter { card == null || it.cards.any { c -> c.equals(card, ignoreCase = true) } }
            .map { item ->
                val hay = (item.title + " " + item.kind).lowercase()
                val cards = item.cards.joinToString(" ").lowercase()
                val score = words.sumOf { w -> (if (w in hay) 1 else 0) + (if (w in cards) 2 else 0) }
                item to score
            }
            .filter { words.isEmpty() || it.second > 0 }
            .sortedWith(compareByDescending<Pair<BrainItem, Int>> { it.second }.thenByDescending { it.first.state == BrainState.CHECKED })
            .map { it.first }
            .toList()
    }

    /**
     * A run's words as the brain shows them (the review of W.2a): the brain's own checks are kept on the device that ran
     * them and never sync — each device runs its own — so a reading says where it was made, and a contradiction on the
     * desk is never taken for one on the tablet.
     */
    const val HERE = "checked on this device"

    fun here(why: String): String = if (why.isBlank()) HERE else "$why ($HERE)"
}
