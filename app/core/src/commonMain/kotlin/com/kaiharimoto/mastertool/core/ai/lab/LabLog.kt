package com.kaiharimoto.mastertool.core.ai.lab

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * The lab's log, `lab/log.jsonl` (AUTONOMY A7): one line for every trial made, run started and ended, refusal and budget
 * stop, so a quiet night of the lab can be read the next morning. Append-only; never a word a run wrote.
 */
@Serializable
data class LabEvent(
    val at: Long,
    /** made, started, ended, refused, judged, picked, decided, void. */
    val kind: String,
    val trial: String = "",
    val run: String = "",
    val words: String = "",
) {
    companion object {
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

        fun line(e: LabEvent): String = json.encodeToString(serializer(), e)

        /** Every event [text] holds; a line that does not read (a write cut short) is skipped. */
        fun read(text: String?): List<LabEvent> = text.orEmpty().lineSequence().filter { it.isNotBlank() }
            .mapNotNull { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }.toList()
    }
}

/**
 * Which variant the shipped harness should become (AUTONOMY A3, `docs/harness/LAB.md` §6): `lab/decisions.jsonl`, append-only.
 * A variant is **adopted** only on a named trial whose reading exists and where kai's own pick chose it, shown at 95 % or
 * by kai's word; **reverted** only on a trial newer than the adoption it undoes. A model's word is never a decision's
 * evidence, and the same change decided twice in thirty days goes to kai. Adopting is a decision to change the shipped code
 * with its own tests — never to load a variant file in a normal run.
 */
@Serializable
data class VariantDecision(
    val at: Long,
    val variant: String,
    /** adopt, reject, revert. */
    val decision: String,
    /** The trial whose numbers it rests on. */
    val trial: String,
    /** What it rests on, in a line: the reading's numbers and kai's pick. */
    val evidence: String,
    /** "kai", or "claude for kai": who wrote it down. */
    val by: String,
    /** kai chose this variant's books in the trial (counted from picks, never typed). */
    val kaiPicked: Boolean = false,
) {
    companion object {
        const val ADOPT = "adopt"
        const val REJECT = "reject"
        const val REVERT = "revert"
        private const val THIRTY_DAYS = 30L * 24 * 3600 * 1000
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

        fun line(d: VariantDecision): String = json.encodeToString(serializer(), d)
        fun read(text: String?): List<VariantDecision> = text.orEmpty().lineSequence().filter { it.isNotBlank() }
            .mapNotNull { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }.toList()

        /**
         * Why [d] may not be written after [log], or null. [reading] is the named trial's reading (null when it has none);
         * [trialMade] when that trial was made, for a revert's "new evidence".
         */
        fun refusal(d: VariantDecision, log: List<VariantDecision>, reading: LabReading.Reading?, trialMade: Long?): String? {
            if (d.decision !in setOf(ADOPT, REJECT, REVERT)) return "decision: adopt, reject or revert."
            if (d.evidence.isBlank()) return "evidence: the reading's numbers and kai's pick, in a line."
            val r = reading ?: return "The trial ${d.trial} has no reading yet: a decision rests on a named trial's numbers."
            if (d.variant != r.armA && d.variant != r.armB) return "${d.variant} is not an arm of ${d.trial}."
            if (d.decision == ADOPT) {
                val mine = if (d.variant == r.armB) r.kaiB else r.kaiA
                val theirs = if (d.variant == r.armB) r.kaiA else r.kaiB
                if (!d.kaiPicked || mine <= theirs) return "Adopting needs kai's own pick: kai chose ${d.variant}'s book $mine times and the other's $theirs."
            }
            val last = log.lastOrNull { it.variant == d.variant && it.decision != REJECT }
            if (d.decision == REVERT) {
                val adopted = log.lastOrNull { it.variant == d.variant && it.decision == ADOPT } ?: return "${d.variant} was never adopted."
                if (trialMade == null || trialMade <= adopted.at) return "A revert needs new evidence: a trial made after the adoption it undoes (A3)."
            }
            val twice = log.any { it.variant == d.variant && it.decision == d.decision && d.at - it.at < THIRTY_DAYS }
            if (twice && d.by != "kai") return "The same decision on ${d.variant} within thirty days goes to kai (A3)."
            if (last != null && last.decision == d.decision && d.decision == ADOPT) return "${d.variant} is already adopted."
            return null
        }
    }
}

/**
 * A trial's chapter kai kept in the deck's guide (kai, 2026-12-08: what the trials write is used), a line of `lab/kept.jsonl`:
 * the guide's chapter as it was ([before], none for a new chapter) and as kept ([after]), both as the book's own JSON, so Undo
 * puts back exactly what was there — and only while the chapter is still as kept. An undo is a later line with [undone] set.
 */
@Serializable
data class LabKept(
    val trial: String,
    val run: String,
    val title: String,
    val chapterId: String,
    val before: String? = null,
    val after: String,
    val at: Long,
    val undone: Long = 0,
) {
    companion object {
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

        fun line(k: LabKept): String = json.encodeToString(serializer(), k)

        fun read(text: String?): List<LabKept> = text.orEmpty().lines().filter { it.isNotBlank() }.mapNotNull { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }

        /** The last word on [title] of [run] in [trial]: kept and not undone, or null. */
        fun standing(all: List<LabKept>, trial: String, run: String, title: String): LabKept? =
            all.lastOrNull { it.trial == trial && it.run == run && it.title == title }?.takeIf { it.undone == 0L }
    }
}
