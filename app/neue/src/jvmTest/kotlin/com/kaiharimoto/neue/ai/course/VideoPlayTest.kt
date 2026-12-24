package com.kaiharimoto.neue.ai.course

import com.kaiharimoto.neue.browser.WebSurface
import kotlinx.coroutines.runBlocking
import java.lang.reflect.Proxy
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** A video on a made-up page that goes on by itself: what was heard before it did stays, and nothing of the next page comes. */
class VideoPlayTest {
    /** A page whose video is [ends] turns long, and which is another from turn [leaves] on. */
    private class Course(val ends: Int, val leaves: Int, val breaks: Boolean = false, val silent: IntRange = 0..0) :
        WebSurface by (Proxy.newProxyInstance(WebSurface::class.java.classLoader, arrayOf(WebSurface::class.java)) { _, m, _ -> error("not asked: ${m.name}") } as WebSurface) {
        var turn = 0
        val gone get() = turn >= leaves
        private val whose get() = if (gone) "next" else "this"

        override suspend fun video(): WebSurface.Video {
            turn++
            if (breaks && turn == leaves) error("The page went as it was asked.")
            if (turn in silent) error("It is loading.")
            return if (gone) WebSurface.Video(duration = 60.0, time = 1.0) else WebSurface.Video(duration = ends.toDouble(), time = turn.toDouble(), ended = turn >= ends)
        }

        override suspend fun videoFrame(scale: Double) = "$whose $turn".toByteArray()
        override suspend fun takeSound() = listOf("$whose $turn;".toByteArray())
        override suspend fun stopListening() = Unit
    }

    private class Kept(val played: VideoPlay.Played, val seen: List<String>, val heard: String)

    private fun play(on: Course): Kept = runBlocking {
        val seen = mutableListOf<String>()
        val heard = StringBuilder()
        val played = VideoPlay(on, { !on.gone }, shotEveryMs = 0, stallMs = 5_000, turnMs = 1)
            .play(20_000, 1.0, { _, picture -> seen += String(picture) }, { heard.append(String(it)) }, { })
        Kept(played, seen, heard.toString())
    }

    @Test
    fun oneThatStaysIsHeardToItsEnd() {
        val k = play(Course(ends = 4, leaves = 99))
        assertTrue(k.played.ended && !k.played.left)
        assertEquals("this 1;this 2;this 3;this 4;this 4;", k.heard)
        assertEquals(listOf("this 1", "this 2", "this 3"), k.seen)
    }

    @Test
    fun oneThatGoesOnKeepsWhatCameBefore() {
        for (breaks in listOf(false, true)) {
            val k = play(Course(ends = 9, leaves = 4, breaks))
            assertTrue(k.played.left && !k.played.ended)
            assertEquals(3.0, k.played.reached)
            assertEquals("this 1;this 2;this 3;", k.heard)
            assertEquals(listOf("this 1", "this 2", "this 3"), k.seen)
        }
    }

    @Test
    fun aFaultOfThePageItselfIsSaid() {
        // One turn unanswered is asked again, and what was heard stays.
        val once = play(Course(ends = 5, leaves = 99, silent = 3..3))
        assertTrue(once.played.ended)
        assertEquals("this 1;this 2;this 4;this 5;this 5;", once.heard)
        val on = Course(ends = 9, leaves = 99, silent = 3..9)
        assertFailsWith<IllegalStateException> { play(on) }
        assertEquals(4, on.turn)
    }
}
