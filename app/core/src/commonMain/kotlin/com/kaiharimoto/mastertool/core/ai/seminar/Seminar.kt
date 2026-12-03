package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable

/**
 * A seminar (kai, 2026-12): the person recording themselves teaching a deck — the builder, explaining their card choices, and
 * the Duel page, playing test hands out — so Ai learns what the deck is trying to do from the person's own words and the
 * moments they were said in. What is kept is text, never a video: every action as words on the seminar's clock, and what was
 * said, transcribed with when it began and ended, so the two can be matched.
 *
 * Synced and backed up (`<data>/ai/seminars/<deck>/<id>.json`, [SeminarPaths]); its sound is this device's alone, kept beside
 * it to transcribe again and never synced or backed up. Every field has a default, so an older build reads a newer one.
 */
@Serializable
data class Seminar(
    val version: Int = VERSION,
    val id: String = "",
    /** The person's own name for it; "" until they give one. */
    val title: String = "",
    /** The deck it teaches as it stood when the recording began: its id, name and print (`Ledger.fingerprint`). */
    val deck: String = "",
    val deckName: String = "",
    val deckPrint: String = "",
    /** When it began, on the machine's clock (ms). */
    val startedAt: Long = 0L,
    /** How long it ran on its own clock (ms): pauses are not in it. */
    val durationMs: Long = 0L,
    /** Each pause: when on the seminar's clock, and how long it lasted on the machine's. */
    val pauses: List<Pause> = emptyList(),
    /** What the person did, in words, in time order on the seminar's clock. */
    val events: List<SeminarEvent> = emptyList(),
    /** What the person said, transcribed, each with when it began and ended on the seminar's clock. */
    val speech: List<SpeechSegment> = emptyList(),
    val transcription: Transcription = Transcription(),
    /** Events left out once the log was full ([SeminarLog.MOST]); said, never silently. */
    val dropped: Int = 0,
    /**
     * Where on the seminar's clock its sound begins (ms): the microphone opens a moment after the clock starts, and the
     * sound's own time 0 is that moment, so a segment heard at t in the sound was said at [soundFrom] + t.
     */
    val soundFrom: Long = 0L,
) {
    companion object {
        const val VERSION = 1
    }
}

@Serializable
data class Pause(val at: Long = 0L, val forMs: Long = 0L)

/**
 * One thing the person did, at [at] ms on the seminar's clock: its [kind] ([SeminarEvent.PAGE] …), its [words] as the screen
 * would say them, and [refs] — what it points at, by id (a card's passcode, a section, a replay's id), so "this card" can be
 * resolved and a duel opened again.
 */
@Serializable
data class SeminarEvent(
    val at: Long = 0L,
    val kind: String = "",
    val words: String = "",
    val refs: Map<String, String> = emptyMap(),
) {
    companion object {
        const val PAGE = "page"
        /** Another deck opened in the builder while it records: not an edit of the cards. */
        const val DECK_OPENED = "deck-opened"
        const val DECK_EDIT = "deck-edit"
        const val CARD_OPENED = "card-opened"
        const val CARD_SELECTED = "card-selected"
        const val GROUPS = "groups"
        const val DUEL_NEW = "duel-new"
        const val OPENING_HAND = "opening-hand"
        const val DUEL_MOVE = "duel-move"
        const val DUEL_NOTE = "duel-note"
        const val REPLAY = "replay"
        const val MARK = "mark"
        const val PAUSE = "pause"
        const val RESUME = "resume"

        /** Every kind this build writes; a reader passes over one it does not know. */
        val KINDS = listOf(PAGE, DECK_OPENED, DECK_EDIT, CARD_OPENED, CARD_SELECTED, GROUPS, DUEL_NEW, OPENING_HAND, DUEL_MOVE, DUEL_NOTE, REPLAY, MARK, PAUSE, RESUME)

        // Keys of [refs].
        const val CARD = "card"
        const val SECTION = "section"
        const val BEFORE = "before"
        const val AFTER = "after"
        const val WHERE = "where"
        const val REPLAY_ID = "replay"
    }
}

/** What was said from [from] to [to] ms on the seminar's clock. */
@Serializable
data class SpeechSegment(val from: Long = 0L, val to: Long = 0L, val text: String = "")

/**
 * Where its transcription stands: [state] none, partial or done; [upToMs] how far into the sound it has read (so a stopped
 * one goes on from there); the [model] and [language] it was read with.
 */
@Serializable
data class Transcription(
    val state: String = NONE,
    val upToMs: Long = 0L,
    val model: String = "",
    val language: String = "",
    val at: Long = 0L,
) {
    companion object {
        const val NONE = "none"
        const val PARTIAL = "partial"
        const val DONE = "done"
    }
}

/**
 * How seminars are recorded and kept (kai, 2026-12; `AiPrefs.seminar`, synced): the language they are spoken in ("" the speech
 * model's own guess, where it can tell languages apart) and whether the sound is kept once it is written out.
 */
@Serializable
data class SeminarPrefs(
    val language: String = "",
    val keepAudio: Boolean = true,
)

/**
 * Where a seminar lives. Its text under Ai's folder — synced, backed up, deleted with its deck (`DeckLearning.folders`) —
 * and its sound in [AUDIO], a folder of the data folder that is this device's alone (`InboundPath.DEVICE_FOLDERS`): never
 * synced, never backed up, deleted with its seminar.
 */
object SeminarPaths {
    /** Under `<data>/ai/`. */
    const val FOLDER = "seminars"

    /** Under `<data>/`: this device's sound of its seminars. */
    const val AUDIO = "seminar-audio"

    /** A deck's seminars, under `<data>/ai/`. */
    fun dir(deck: String): String = "$FOLDER/${AiMemory.safeId(deck.ifBlank { "no-deck" })}"

    /** A seminar's timeline, under `<data>/ai/`. */
    fun path(deck: String, id: String): String = "${dir(deck)}/${AiMemory.safeId(id)}.json"

    /** A deck's seminars' sound and working copies, under `<data>/`: deleted with the deck. */
    fun audioDir(deck: String): String = "$AUDIO/${AiMemory.safeId(deck.ifBlank { "no-deck" })}"

    /** A seminar's sound, under `<data>/`. */
    fun audio(deck: String, id: String): String = "${audioDir(deck)}/${AiMemory.safeId(id)}.wav"

    /**
     * A seminar's working copy while it records, under `<data>/` beside its sound (this device only): written every few
     * seconds, where the synced file is written only on pause, stop and close, so sync stays quiet. One left behind is a
     * seminar the app closed on ([SeminarRecovery]).
     */
    fun working(deck: String, id: String): String = "${audioDir(deck)}/${AiMemory.safeId(id)}$WORKING"

    /**
     * The duels a seminar played, kept as their logs beside its sound (this device only: a log holds the duel's seed and every
     * hidden card), so each opens again on the Duel page as a replay that is not saved.
     */
    fun duel(deck: String, id: String, duelId: String): String = "${duelsDir(deck, id)}/${AiMemory.safeId(duelId)}.json"

    /** The folder of [duel]. */
    fun duelsDir(deck: String, id: String): String = "${audioDir(deck)}/${AiMemory.safeId(id)}.duels"

    /** The ending of a working copy's name. */
    const val WORKING = ".timeline.json"

    /** A seminar's id: `s` and when it began, so a listing sorts by age. */
    fun id(now: Long, salt: Int = 0): String = "s$now" + if (salt > 0) "-$salt" else ""
}
