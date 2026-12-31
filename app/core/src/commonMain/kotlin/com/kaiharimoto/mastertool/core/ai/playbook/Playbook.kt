package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What Ai knows about how a deck is played, as data (kai, 2026-10: "the notes need to be thorough in order to attain
 * mastery"). The guide is prose, read whole or by budget; the playbook is the same knowledge taken apart into the
 * pieces a player reaches for — a line, card by card, with the board it ends on and what it plays through; a decision,
 * with its situation, choice and why; a card's role; a matchup; a principle; a ruling — each with where it was learned.
 * The same thing learned twice is one entry with two sources, so a line seen in a chapter and in three replays carries
 * four pieces of evidence.
 *
 * Kept as `ai/playbooks/<deck>.json`, beside the guide; synced and backed up like it, deleted with the deck. Unknown
 * keys are ignored, so an older build reads a newer playbook.
 */
@Serializable
data class Playbook(
    val deckId: String,
    val entries: List<Play> = emptyList(),
    /** The next entry's number: ids are never reused, so a source naming `line-7` always means the same line ([PlaybookIds]). */
    val next: Int = 1,
    /**
     * Where an entry Sleep merged away lives now (Phase W, W.3): its id to its successor's. An old link, a duel log's note,
     * a review or another device's edit follows it ([forward]), so an id never lands nowhere and is never used again.
     */
    val forwards: Map<String, String> = emptyMap(),
) {
    fun entry(id: String): Play? = entries.firstOrNull { it.id.equals(id.trim(), ignoreCase = true) }

    /** The id that holds [id] now: itself, or its successor's, followed to the end (a loop is stopped, never followed). */
    fun forward(id: String): String {
        var at = id
        val seen = HashSet<String>()
        while (true) {
            val next = forwards[at] ?: return at
            if (!seen.add(at)) return at
            at = next
        }
    }

    /** [play] put in place of the entry with its id. */
    fun with(play: Play): Playbook = copy(entries = entries.map { if (it.id == play.id) play else it })

    val size: Int get() = entries.size
}

@Serializable
data class Play(
    val id: String,
    val kind: Kind,
    /** What a player calls it: "Aluber into Mirrorjade", "Ash on Branded Fusion going second". */
    val title: String,
    /** The whole of it, in Ai's words: as long as it needs to be. */
    val body: String = "",
    /** Every card it is about, by exact name: what finds it when those cards are in hand or on the table. */
    val cards: List<String> = emptyList(),
    /** A line: the cards the hand must hold to start it. */
    val needs: List<String> = emptyList(),
    /** A line: its steps, in order. */
    val steps: List<Step> = emptyList(),
    /** A line: the board it ends on. */
    val endBoard: String = "",
    /** A line: the interruptions it plays through, and how. */
    val through: List<String> = emptyList(),
    /** A line, a decision: what stops it, and what to do then. */
    val weakTo: List<String> = emptyList(),
    /** A decision: when it comes up. */
    val situation: String = "",
    /** A decision: what to do. */
    val choice: String = "",
    /** A decision, and anything else: why. */
    val why: String = "",
    /** A matchup: the deck it is against. */
    val against: String = "",
    val going: Going = Going.EITHER,
    val sources: List<Source> = emptyList(),
    val confidence: Confidence = Confidence.STATED,
    val updatedAt: Long = 0,
    /**
     * The library deck [against] means, by id (wave 1, 2026-11): what the table matches when the other seat's deck is
     * known, so "Snake-Eye", "SE" and "Snake-Eyes" are one matchup. Empty when the entry is about no deck, or one not kept.
     */
    val againstId: String = "",
    /**
     * The run that proved it (wave 1, 2026-11, the red team: "verified" was whatever the model typed): only a tool sets it,
     * and [trust] reads [Confidence.VERIFIED] as verified only with one.
     */
    val check: Check? = null,
) {
    /**
     * How sure an entry really is: its [confidence], except that a "verified" nothing checked is read as inferred — the
     * model said so, and no run did (entries written before wave 1 keep their word; only how it is read changes).
     */
    val trust: Confidence get() = if (confidence == Confidence.VERIFIED && !checked) Confidence.INFERRED else confidence

    /**
     * Whether [check] proves the entry as it stands (wave 1, step 0): a run proves the words it ran — the needs, steps, end
     * board and going ([LinePrint]) — so an entry changed since, or given another entry's run in a merge, is not proven.
     */
    // A decision's check needs its print (W.2b's review): a decision's print holds its situation and choice since c1, and no
    // decision was ever checked before, so one with no print proves nothing.
    val checked: Boolean get() = check != null && ((check.entry.isBlank() && kind != Kind.DECISION) || check.entry == LinePrint.of(this))

    /** Whether the entry claims verified without the run behind it. */
    val unchecked: Boolean get() = confidence == Confidence.VERIFIED && !checked

    @Serializable
    enum class Kind(val word: String) {
        LINE("line"), DECISION("decision"), CARD("card"), MATCHUP("matchup"), PRINCIPLE("principle"), RULING("ruling");

        companion object {
            fun of(word: String?): Kind? = entries.firstOrNull { it.word.equals(word?.trim(), ignoreCase = true) || it.name.equals(word?.trim(), ignoreCase = true) }
        }
    }

    @Serializable
    enum class Going(val word: String) {
        FIRST("first"), SECOND("second"), EITHER("either");

        companion object {
            fun of(word: String?): Going = entries.firstOrNull { it.word.equals(word?.trim(), ignoreCase = true) } ?: EITHER
        }
    }

    /** How Ai knows it: the author said so, a replay showed it, Ai worked it out, or the engine or a tool proved it. */
    @Serializable
    enum class Confidence(val word: String) {
        STATED("stated"), SHOWN("shown"), INFERRED("inferred"), VERIFIED("verified");

        companion object {
            /** The confidence [word] says; a word that is none of them claims nothing, so it is Ai's own inference (B1398). */
            fun of(word: String?): Confidence = entries.firstOrNull { it.word.equals(word?.trim(), ignoreCase = true) } ?: INFERRED
        }
    }

    /** Every card the entry touches: what it is about, what it needs, what its steps use. */
    val allCards: Set<String> get() = (cards + needs + steps.map { it.card }).filter { it.isNotBlank() }.map { it.trim() }.toSet()
}

@Serializable
data class Step(
    /** The card that acts. */
    val card: String,
    /** What is done with it: "Normal Summon", "activate its first effect, sending Albaz from Deck to GY". */
    val action: String,
    /** What the step leaves: "Mirrorjade on the field; Aluber in GY". */
    val result: String = "",
)

/**
 * A run that proved an entry: the tool that ran it (the engine, the goldfish), when, its seed when it had one, and what it
 * found, in words. Set by the app, never by the model (wave 1).
 */
@Serializable
data class Check(
    val tool: String,
    val at: Long,
    val seed: Long? = null,
    val note: String = "",
    /** The entry's print when it ran ([LinePrint.of]): a later edit to what it ran leaves it unproven. */
    val entry: String = "",
    /** The deck's print when it ran (`Ledger.fingerprint`), and the effects' (`FxTrust.library`): a change to either is a re-check. */
    val deck: String = "",
    val library: String = "",
    /** Whether it ran going first; null when it did not matter. */
    val first: Boolean? = null,
    /** O.4e: the cards whose scripts the run used, so a check through Ai's unasked script is said as one. Empty: before. */
    val cards: List<Int> = emptyList(),
) {
    companion object {
        /** The tools that may prove an entry. */
        const val ENGINE = "engine"
        const val MAPPER = "mapper"
        const val GOLDFISH = "goldfish"
    }
}

/**
 * What a run proves of an entry, as one short print (wave 1, step 0): its needs, steps (card and action), end board and
 * going, case and spacing aside. An entry whose print changed is not the entry that was run.
 */
object LinePrint {
    fun of(p: Play): String {
        fun n(s: String) = s.lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
        val canon = buildString {
            append(p.kind.word).append('|')
            p.needs.map(::n).sorted().forEach { append(it).append(';') }
            append('|')
            p.steps.forEach { append(n(it.card)).append('>').append(n(it.action)).append(';') }
            append('|').append(n(p.endBoard)).append('|').append(p.going.word)
            // A decision is its situation and its choice too (W.2b): an edited one is not the decision that was judged.
            // Only decisions: every other kind's print is as it was.
            if (p.kind == Play.Kind.DECISION) append('|').append(n(p.situation)).append('|').append(n(p.choice))
        }
        // FNV-1a, 64 bits: the same on every device, nothing to import.
        var h = -0x340d631b7bdddcdbL
        canon.forEach { c -> h = (h xor c.code.toLong()) * 0x100000001b3L }
        return h.toULong().toString(16).padStart(16, '0')
    }
}

/** Where an entry was learned: a chapter's section, a replay's game and turn, the person, Ai's own study. */
@Serializable
data class Source(val ref: String, val note: String = "")

object PlaybookPaths {
    const val DIR = "playbooks"
    fun of(deckId: String): String = "$DIR/${AiMemory.safeId(deckId)}.json"
}

object PlaybookCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; isLenient = true; coerceInputValues = true; prettyPrint = true }

    /** The playbook [text] holds; an empty one when there is none yet, null when it cannot be read (never written over). */
    fun read(text: String?, deckId: String): Playbook? =
        if (text.isNullOrBlank()) Playbook(deckId) else runCatching { json.decodeFromString(Playbook.serializer(), text) }.getOrNull()

    fun write(book: Playbook): String = json.encodeToString(Playbook.serializer(), book)
}
