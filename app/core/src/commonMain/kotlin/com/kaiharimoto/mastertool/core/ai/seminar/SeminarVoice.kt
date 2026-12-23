package com.kaiharimoto.mastertool.core.ai.seminar

/**
 * Whether a seminar being recorded hears a voice (2026-12, IMPROVEMENTS 4 and 21: twice a seminar kept an hour of silence, and
 * what kai said about their own card choices was lost). Fed the microphone's level as it goes, it says when no voice has come
 * for a while, so the person can mend the microphone while there is still something to say. Pure.
 *
 * A voice is told from the room by its shape, never by one fixed loudness: it rises over the room's own hum and stays up for a
 * syllable at a time, and there is most of a second of it. A hiss or a fan never rises over itself; a knock is over too
 * soon; a cough is one syllable; and a microphone that turns its own gain up over a hiss rises once and stays, where a voice
 * comes down again. Typing next to the microphone can pass for a voice, which only means the microphone works.
 * Measured on made sounds: `docs/improve/a-seminar-that-heard-nothing.md`.
 */
class SeminarVoice {
    private val levels = FloatArray(WINDOW)
    private val voiced = BooleanArray(WINDOW)
    private var fed = 0
    private var floor = 0f
    private var run = 0
    private var voicedNow = 0
    private var last = 0L

    /** Whether a voice has been heard at all. */
    var heard = false
        private set

    /** Whether no voice has come for [FIRST_MS], or for [LATER_MS] once one was heard: a pause for thought is no trouble. */
    var silent = false
        private set

    /** One [level] of the microphone, about every [EVERY_MS], [at] ms after it opened, pauses left out: nothing is fed then. */
    fun feed(level: Float, at: Long): Boolean {
        val i = fed % WINDOW
        if (voiced[i]) voicedNow--
        voiced[i] = false
        levels[i] = level
        if (fed % FLOOR_EVERY == 0) floor = quietest(minOf(fed + 1, WINDOW))
        fed++
        if (level > maxOf(LEAST, floor * OVER)) {
            run++
        } else {
            // Judged once it is over: too short is a knock, too long is the room or the microphone's own gain.
            if (run in SYLLABLE..STRETCH) for (k in 1..run) voice((fed - 1 - k).mod(WINDOW))
            run = 0
        }
        if (voicedNow >= ENOUGH) {
            heard = true
            last = at
        }
        silent = at - last >= if (heard) LATER_MS else FIRST_MS
        return silent
    }

    private fun voice(i: Int) {
        if (!voiced[i]) voicedNow++
        voiced[i] = true
    }

    /** The level a tenth of the last [n] are under: the room itself, since even a quick speaker pauses that much. */
    private fun quietest(n: Int): Float = levels.copyOf(n).apply { sort() }[n / 10]

    companion object {
        /** How often the microphone's level is read. */
        const val EVERY_MS = 40L

        /** With no voice from the start, said after this long. */
        const val FIRST_MS = 20_000L

        /** Once a voice was heard, said after this long: people stop to think. */
        const val LATER_MS = 60_000L

        /** The levels looked back on: 20 s. */
        private const val WINDOW = 500

        /** The room's hum is worked out again each second. */
        private const val FLOOR_EVERY = 25

        /** How far over the room's hum a voice stands. */
        private const val OVER = 1.6f

        /** Under this nothing is a voice, however still the room. The meter's scale: four times the sound's loudness. */
        private const val LEAST = 0.006f

        /** The most levels in a row that are a voice (3 s): the longest a drawn-out one was measured with no dip is 1.8 s. */
        private const val STRETCH = 75

        /** Levels in a row that make a syllable (160 ms), and how many in the window make a voice (0.8 s: more than two coughs). */
        private const val SYLLABLE = 4
        private const val ENOUGH = 20
    }
}
