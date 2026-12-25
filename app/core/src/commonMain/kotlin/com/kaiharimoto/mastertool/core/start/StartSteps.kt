package com.kaiharimoto.mastertool.core.start

import com.kaiharimoto.mastertool.core.update.AppVersion
import kotlinx.serialization.Serializable

/**
 * The setup offered as the app opens (1.0.69, kai: "for new users, and older versions who are updating
 * to new versions, have features that would be needed for the initial setup be offered on startup").
 *
 * A new person is walked through everything; someone updating sees only the steps that arrived after the
 * version they last opened, and never one already done (sync set up, Ai connected, the art here) or one
 * they skipped. Each step says when it arrived on each track — the desktop's `1.0.x` and the APK's
 * `1.3.x` count separately.
 */
enum class StartStep(
    val id: String,
    /** The desktop release it arrived in. */
    val desk: String,
    /** The APK release it arrived in. */
    val apk: String,
    /** Offered to a new person only: someone updating has already made these choices. */
    val newOnly: Boolean = false,
) {
    LOOK("look", "1.0.0", "1.3.0", newOnly = true),

    /**
     * What do you play (Neue 1.1.8, APK v1.3.86; the 1.1.2 design review, finding 15): TCG, OCG or Genesys with its
     * cap, and a way to the Legality drawer for a past list. Offered to people updating too, so players learn Genesys
     * is there; never once they have chosen Genesys or a day themselves.
     */
    PLAY("play", "1.1.8", "1.3.86"),
    DECKS("decks", "1.0.0", "1.3.0", newOnly = true),
    SYNC("sync", "1.0.68", "1.3.45"),
    AI("ai", "1.0.43", "1.3.20"),
    ART("art", "1.0.10", "1.3.0"),

    /** Command mode (1.0.87): a duel played by keys and voice; on the desk the speech model it needs. */
    VOICE("voice", "1.0.87", "1.3.64"),

    /** Ai World (1.0.97): on the desk, whether Python may run for Ai — the person's call, asked once. */
    WORLD("world", "1.0.97", "1.3.75"),

    /**
     * Recording a take on Present (Neue 1.1.13): choose the camera and microphone, and on a Mac let the system ask for
     * them once. Offered only where a take can be recorded: the APK from v1.4.76 (I.9, CameraX and `MediaCodec`).
     */
    RECORD("record", "1.1.13", "1.4.76"),

    /**
     * The Lounge (Neue 1.1.44; offered from 1.1.45, `docs/LOUNGE.md`): friends duel at this computer's tables from a browser, with a passcode
     * set here. The desk only: a phone or tablet has no door, so the APK's release never offers it.
     */
    LOUNGE("lounge", "1.1.45", "1.4.23"),

    /**
     * Seminars (kai, 2026-12): talk through a deck and play it while the app records what you do and say, for Ai to learn
     * from. The desk only, and it needs the speech model; a phone or tablet is settled at once.
     */
    SEMINAR("seminar", "1.2.14", "1.4.91"),
    ;

    companion object {
        fun of(id: String): StartStep? = entries.firstOrNull { it.id == id }
    }
}

/** What is set up on this device already, so a step that is done is never offered. */
data class StartState(
    val hasDecks: Boolean,
    val syncOn: Boolean,
    val aiEnabled: Boolean,
    val aiConnected: Boolean,
    /** Every card's picture is here, or the person turned the download off. */
    val artSettled: Boolean,
    /**
     * Speaking duel commands needs nothing more here (1.0.87): the speech model is downloaded, or the platform's
     * recogniser is the system's own (a phone or tablet), or there is no microphone to speak into.
     */
    val voiceReady: Boolean = true,
    /** Ai World needs nothing more here (1.0.97): Python was decided on, or this is a phone or tablet, which has none. */
    val worldReady: Boolean = true,
    /** What the deck is checked against was chosen already (Genesys on, or a day set): nothing to tell them. */
    val rulesChosen: Boolean = false,
    /**
     * Recording needs nothing more here (1.1.13): the camera and microphone were chosen, or this platform cannot
     * record a take yet (a phone or tablet).
     */
    val recordReady: Boolean = true,
    /** The Lounge needs nothing more here (1.1.45): a passcode is kept, or this device cannot open a door (Android). */
    val loungeReady: Boolean = true,
    /** Seminars need nothing more here (2026-12): the speech model is here, or this device does not record them (Android). */
    val seminarReady: Boolean = true,
)

/** This device's own record of the setup (a field of `NeuePreferences`, never synced). */
@Serializable
data class StartPrefs(
    /** The version that last opened here; empty before 1.0.69 (or on a new install). */
    val seen: String = "",
    /** Steps finished or skipped: never offered again. */
    val done: List<String> = emptyList(),
)

object StartSteps {
    /**
     * The steps to offer now. [current] is this build's version on its track ([android] says which);
     * [prefs] what this device has seen. A new install — nothing seen, no decks — gets everything that
     * is not done; an update gets what arrived after [StartPrefs.seen] (everything, when it is empty:
     * the version before 1.0.69 is not known, and each step is asked about once). Opening the same
     * version again offers nothing.
     */
    fun pending(current: String, prefs: StartPrefs, state: StartState, android: Boolean): List<StartStep> {
        val now = AppVersion.parse(current)
        val seen = AppVersion.parse(prefs.seen)
        if (prefs.seen.isNotBlank() && seen >= now) return emptyList()
        val isNew = prefs.seen.isBlank() && !state.hasDecks
        return StartStep.entries.filter { step ->
            val arrived = AppVersion.parse(if (android) step.apk else step.desk)
            step.id !in prefs.done &&
                (isNew || (!step.newOnly && (prefs.seen.isBlank() || arrived > seen) && arrived <= now)) &&
                !settled(step, state)
        }
    }

    /**
     * What [StartPrefs.seen] becomes once [current] has opened here: it only rises. An older version opened over newer settings
     * wrote its own number, and the newer one then offered its setup again (B110).
     */
    fun seen(kept: String, current: String): String =
        if (kept.isNotBlank() && AppVersion.parse(kept) > AppVersion.parse(current)) kept else current

    fun isNew(prefs: StartPrefs, state: StartState): Boolean = prefs.seen.isBlank() && !state.hasDecks

    private fun settled(step: StartStep, s: StartState): Boolean = when (step) {
        StartStep.LOOK -> false
        StartStep.PLAY -> s.rulesChosen
        StartStep.DECKS -> s.hasDecks
        StartStep.SYNC -> s.syncOn
        StartStep.AI -> s.aiConnected || !s.aiEnabled
        StartStep.ART -> s.artSettled
        StartStep.VOICE -> s.voiceReady
        StartStep.WORLD -> s.worldReady || !s.aiEnabled
        StartStep.RECORD -> s.recordReady
        StartStep.LOUNGE -> s.loungeReady
        StartStep.SEMINAR -> s.seminarReady
    }
}
