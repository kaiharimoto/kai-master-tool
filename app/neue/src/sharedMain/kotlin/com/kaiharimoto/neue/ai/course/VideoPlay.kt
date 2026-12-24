package com.kaiharimoto.neue.ai.course

import com.kaiharimoto.neue.browser.WebSurface
import kotlinx.coroutines.delay

/**
 * A chapter's video played to its end in the study's browser, and what was heard and seen on the way. A page may go on by
 * itself as its video ends, or before: what a turn heard and saw is kept only when the page is still [here] after it, and what
 * came before it stays.
 */
internal class VideoPlay(
    private val s: WebSurface,
    /** Whether the browser is still on the page, or in the player, the video was found in. */
    private val here: suspend () -> Boolean,
    private val shotEveryMs: Long,
    private val stallMs: Long,
    private val turnMs: Long = 1_000,
) {
    /** How far it came, in seconds; whether it [ended]; and whether the page had gone on by then. */
    class Played(val reached: Double, val ended: Boolean, val left: Boolean)

    /**
     * Plays on for at most [limitMs]. Each turn's picture, with its second, goes to [seen], its sound to [heard], and how far it
     * is to [at].
     */
    suspend fun play(limitMs: Long, scale: Double, seen: suspend (Double, ByteArray) -> Unit, heard: (ByteArray) -> Unit, at: (Double) -> Unit): Played {
        val limit = System.currentTimeMillis() + limitMs
        var lastShot = 0L
        var still = System.currentTimeMillis()
        var reached = 0.0
        var ended = false
        var unanswered = false
        // not ambient: a chapter's video watched in the study's browser, bounded by its length and a stall
        while (System.currentTimeMillis() < limit) {
            // Taken first and looked after: whatever is of the next page is let go of.
            val turn = runCatching {
                val now = s.video()
                val shoot = now != null && !now.ended && System.currentTimeMillis() - lastShot >= shotEveryMs
                Turn(now, if (shoot) s.videoFrame(scale) else null, s.takeSound())
            }
            if (!here()) return Played(reached, ended = false, left = true)
            // One turn a page does not answer, loading something, is asked again: an hour heard is not lost to it. Two are a fault.
            if (turn.isFailure && !unanswered) {
                unanswered = true
                delay(turnMs)
                continue
            }
            val (now, shot, sound) = turn.getOrThrow()
            unanswered = false
            sound.forEach(heard)
            if (now == null) break
            if (now.ended) { ended = true; break }
            // A video that stopped moving (a pause, a stall, "still watching?") for a minute is over as far as it got.
            if (now.time > reached + 0.5) { reached = now.time; still = System.currentTimeMillis() }
            else if (System.currentTimeMillis() - still > stallMs) break
            if (shot != null) {
                lastShot = System.currentTimeMillis()
                seen(now.time, shot)
            }
            at(reached)
            delay(turnMs)
        }
        val last = runCatching { s.stopListening(); s.takeSound() }
        if (!here()) return Played(reached, ended, left = true)
        last.getOrThrow().forEach(heard)
        return Played(reached, ended, left = false)
    }

    private data class Turn(val video: WebSurface.Video?, val shot: ByteArray?, val sound: List<ByteArray>)
}
