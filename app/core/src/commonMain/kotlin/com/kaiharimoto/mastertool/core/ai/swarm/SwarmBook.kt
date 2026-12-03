package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook

/**
 * Heavy Swarm's writes into the deck's guide book (Phase X, `X.md` §10.1; the X.3 review): the regional view and the progress
 * chapter, put in their places by code. **A book this build cannot read is never written over** — a newer build's book, or
 * one being written, is left byte for byte, and the chapter waits for the next cycle. A chapter that has not changed is not
 * written, so the person's other devices see no change that is none.
 */
object SwarmBook {
    sealed interface Step {
        /** Write [text] in the book's place. */
        data class Write(val text: String) : Step

        /** The book already says it: nothing is written. */
        data object Same : Step

        /** The file holds text this build cannot read as a book: nothing is written, and [why] is noted. */
        data class Unreadable(val why: String) : Step
    }

    /** What to do with the book's [text] as stored (null, none yet), [put] placing the chapter into the book read from it. */
    fun place(text: String?, title: String, put: (GuideBook?) -> GuideBook): Step {
        val book = GuideBook.read(text)
        if (book == null && !text.isNullOrBlank()) return Step.Unreadable(UNREADABLE)
        val next = put(book ?: GuideBook(title = title))
        if (book != null && next == book) return Step.Same
        return Step.Write(GuideBook.write(next))
    }

    /** [place] through a store's [read] and [write]: what was decided. [write] is called only on [Step.Write]. */
    fun update(read: () -> String?, write: (String) -> Unit, title: String, put: (GuideBook?) -> GuideBook): Step =
        place(read(), title, put).also { if (it is Step.Write) write(it.text) }

    /**
     * The book as it leaves the desk in an export (a PDF, a page, its JSON): Heavy Swarm's views — every chapter whose id
     * starts with [VIEW_PREFIX], the regional view and the progress chapter — are the desk's working notes and stay home.
     */
    fun shared(book: GuideBook): GuideBook = book.copy(chapters = book.chapters.filter { !it.id.startsWith(VIEW_PREFIX) })

    /** The prefix of every chapter id Heavy Swarm writes; never renamed (the guide format's export filter reads it). */
    const val VIEW_PREFIX = "swarm-"

    const val UNREADABLE = "the deck's guide book could not be read by this version, so it was left as it is"
}
