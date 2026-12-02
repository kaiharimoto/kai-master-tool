package com.kaiharimoto.mastertool.core.ai.remote

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The paired phone's notifications (2026-12, `O.md` §10.1): a new question and a run just finished, each said once. */
class RemoteNoticesTest {
    private val running = RemoteFeed.Crew("c1", "Study the deck", listOf(RemoteFeed.Task("t1", "scout", "working")))
    private val q = RemoteFeed.Question("c1", "q1", "scout", "May I write the guide?", "")

    @Test
    fun theFirstFeedIsNotNewsAndANewQuestionIs() {
        val first = RemoteFeed(crews = listOf(running), questions = listOf(q))
        assertTrue(RemoteNotices.between(null, first).isEmpty())
        val q2 = q.copy(id = "q2", title = "Assume the side deck?")
        val next = first.copy(questions = listOf(q, q2))
        assertEquals(listOf(RemoteNotices.Notice("q:q2", "Your desk asks (scout)", "Assume the side deck?")), RemoteNotices.between(first, next))
        assertTrue(RemoteNotices.between(next, next).isEmpty(), "said once")
    }

    @Test
    fun aRunThatFinishesIsSaidOnceWithItsLastReport() {
        val before = RemoteFeed(crews = listOf(running))
        val done = running.copy(over = true, tasks = listOf(RemoteFeed.Task("t1", "scout", "done", report = "Three lines checked.")))
        val after = RemoteFeed(crews = listOf(done))
        assertEquals(listOf(RemoteNotices.Notice("run:c1", "A run finished: Study the deck", "Three lines checked.")), RemoteNotices.between(before, after))
        assertTrue(RemoteNotices.between(after, after).isEmpty())
        assertTrue(RemoteNotices.going(before))
        assertFalse(RemoteNotices.going(after))
        assertTrue(RemoteNotices.going(after.copy(questions = listOf(q))), "a question waiting keeps it followed")
        assertFalse(RemoteNotices.going(null))
    }
}
