package com.kaiharimoto.neue.ai.course

import com.kaiharimoto.mastertool.core.ai.course.BrowseGuard
import com.kaiharimoto.mastertool.core.ai.course.Chapters
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.PageElement
import com.kaiharimoto.mastertool.core.ai.course.StudyRetry
import com.kaiharimoto.neue.browser.WebSurface

/** Why the study did not do, or came back from, what was asked of its browser: said to the step as it stands. */
internal class OffCourse(message: String) : Exception(message)

/** A load or a press at a person's pace ([CourseStudies]). */
internal interface Paces {
    suspend fun <T> paced(action: suspend () -> T): T
}

/**
 * The page open in the study's browser, as the study may use it: where it is, is asked of the browser before anything is read
 * or pressed and again after, since a page may leave by itself and the person may leave it in its window; and what is pressed
 * is judged as it stands at the press. [heldOut]: whether an address is a replay held out for an exam.
 */
internal class StudyPage(
    private val s: WebSurface,
    private val course: Course,
    private val heldOut: (String) -> Boolean,
    private val pace: Paces,
) {
    /** An address the study chose, opened; where it ended up. */
    suspend fun open(url: String): WebSurface.Loaded {
        BrowseGuard.openRefusal(url, course)?.let { throw OffCourse(it) }
        if (heldOut(url)) throw OffCourse(CourseStudies.HELD_OUT)
        return stays(pace.paced { s.open(url) }, DbReplays.isReplay(url))
    }

    /** Where the page is now, judged as where a load ended is. */
    suspend fun now(): WebSurface.Loaded = s.here().let { stays(it, DbReplays.isReplay(it.url)) }

    /** [read] of the page open now, which is one the study may read before and after, and the same one. */
    suspend fun <T> reading(read: suspend (WebSurface.Loaded) -> T): T {
        val page = now()
        val was = read(page)
        if (!same(now().url, page.url)) throw OffCourse(CHANGED)
        return was
    }

    /** Why [e] is never pressed, or null when it may be; [heard], why nothing that stands in it is. */
    fun never(e: PageElement, heard: Boolean = false): String? =
        BrowseGuard.clickRefusal(e, course, heard) ?: CourseStudies.HELD_OUT.takeIf { e.href.isNotBlank() && heldOut(e.href) }

    /** [e] pressed, or opened by its address where it is a link, when it and everything the press would reach may be, on a page the study may be on; where that came to. */
    suspend fun press(e: PageElement): WebSurface.Loaded {
        now()
        never(e)?.let { throw OffCourse(it) }
        if (BrowseGuard.isLink(e)) return open(Chapters.absolute(e.href, course.start) ?: e.href)
        pace.paced {
            s.press(e.ref) { all ->
                val here = s.here().url
                all.withIndex().firstNotNullOfOrNull { (at, one) -> never(one, heard = at > 0) } ?: CourseStudies.HELD_OUT.takeIf { heldOut(here) } ?: BrowseGuard.landedRefusal(here, course, DbReplays.isReplay(here))
            }
        }?.let { throw OffCourse(it) }
        return now()
    }

    /**
     * Where a load the study made by itself ended, [landed], checked (1.1.52): a page asking to log in stops the study until
     * the person has ([StudyRetry.LOGGED_OUT]); one off the course — another site, the browser's own error page — is an
     * error, never kept as a chapter. [replay]: a DuelingBook replay page is where it was meant to end.
     */
    suspend fun arrived(landed: WebSurface.Loaded, replay: Boolean = false): WebSurface.Loaded {
        // DuelingBook's own "Log in" is not the course's: a replay page is read logged out of DuelingBook.
        if (!replay && BrowseGuard.loginPage(landed.url, s.asksLogin())) throw StepFailed(StudyRetry.LOGGED_OUT, auth = true)
        BrowseGuard.landedRefusal(landed.url, course, replay)?.let { error(it) }
        return landed
    }

    /** An error when the page open now is no longer the one [page] was, or no page of the course's: what was read is not kept. */
    suspend fun still(page: WebSurface.Loaded) {
        if (!same(arrived(s.here()).url, page.url)) error(CHANGED)
    }

    /** Where a load or a press ended, come back from when the study may not be there. */
    private suspend fun stays(page: WebSurface.Loaded, replay: Boolean): WebSurface.Loaded {
        if (heldOut(page.url)) back("${CourseStudies.HELD_OUT} Went back to the course's start.")
        BrowseGuard.landedRefusal(page.url, course, replay)?.let { back("That led off the course ($it); went back to its start.") }
        if (!DbReplays.isReplay(page.url) && BrowseGuard.loginPage(page.url, s.asksLogin())) throw StepFailed(StudyRetry.LOGGED_OUT, auth = true)
        return page
    }

    private suspend fun back(why: String): Nothing {
        pace.paced { s.open(course.start) }
        throw OffCourse(why)
    }

    companion object {
        const val CHANGED = "The page changed while it was read: read it again."

        /** Where a player writes how far it is, in the address of its own page. */
        private val MOVES = setOf("t", "time", "position", "progress")

        /**
         * Whether [a] and [b], two looks at one page, are the same: lessons may differ after the "?" alone, and what comes
         * after the "#" moves as a page is scrolled.
         */
        fun same(a: String, b: String): Boolean {
            fun of(url: String) = url.substringBefore('#').let { u ->
                u.substringBefore('?') to u.substringAfter('?', "").split('&').filter { it.isNotEmpty() && it.substringBefore('=').lowercase() !in MOVES }
            }
            return of(a) == of(b)
        }

        /** Whether a video's player is [at] the site it was opened on, [host], over https. */
        fun playerAt(at: WebSurface.Loaded, host: String): Boolean =
            at.url.startsWith("https://", ignoreCase = true) && BrowseGuard.host(at.url).removePrefix("www.") == host

        /** Whether [address] is where DuelingBook sends a replay page its record from. */
        fun sendsReplay(address: String): Boolean =
            address.startsWith("https://", ignoreCase = true) && BrowseGuard.host(address).removePrefix("www.") == DbReplays.HOST && DbReplays.DATA in address
    }
}
