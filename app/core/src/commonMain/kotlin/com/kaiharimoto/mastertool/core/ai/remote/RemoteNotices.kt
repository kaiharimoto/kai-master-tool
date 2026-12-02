package com.kaiharimoto.mastertool.core.ai.remote

/**
 * What a paired phone is told while the remote is out of sight (`O.md` §10.1, "Notifications", 2026-12): a question the desk
 * now asks, and a run that has just finished — read off two feeds, the one before and the one now, so a notice is said once.
 * The first feed after connecting says nothing: what was already there was not news. Words only, a glance long, as the feed.
 */
object RemoteNotices {
    /** One notification: [key] keeps one per question or run, so a later one of the same replaces it. */
    data class Notice(val key: String, val title: String, val line: String)

    fun between(before: RemoteFeed?, after: RemoteFeed): List<Notice> {
        before ?: return emptyList()
        val asked = before.questions.map { it.id }.toSet()
        val questions = after.questions.filter { it.id !in asked }.map { q ->
            Notice("q:${q.id}", "Your desk asks" + (q.who.takeIf { it.isNotBlank() }?.let { " (${it.take(40)})" } ?: ""), q.title.take(160))
        }
        val running = before.crews.filter { !it.over }.map { it.conversation }.toSet()
        val finished = after.crews.filter { it.over && it.conversation in running }.map { c ->
            val said = c.tasks.lastOrNull { it.report.isNotBlank() }?.report?.take(200)
            Notice("run:${c.conversation}", "A run finished: " + c.title.take(80), said ?: (c.limit.takeIf { it.isNotBlank() } ?: "Open the remote for its review."))
        }
        return questions + finished
    }

    /** Whether the desk has something going the phone should keep following: a run not over, or a question waiting. */
    fun going(feed: RemoteFeed?): Boolean = feed != null && (feed.crews.any { !it.over } || feed.questions.isNotEmpty())
}
