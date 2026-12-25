package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.json.Json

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

    /**
     * What to do with the book's [text] as stored, [put] placing the chapter into the book read from it. [exists]: whether
     * the file is there — a file that is there and gave no text could not be read (the X.1–X.3 review: a store's read says
     * null for both), and is never written over. A book holding keys this build does not know (a newer build's fields) is
     * left as it is too: reading it here and writing it back would drop them.
     */
    fun place(text: String?, title: String, exists: Boolean = text != null, put: (GuideBook?) -> GuideBook): Step {
        if (exists && text == null) return Step.Unreadable(UNREADABLE)
        val book = GuideBook.read(text)
        if (book == null && !text.isNullOrBlank()) return Step.Unreadable(UNREADABLE)
        // Blocks are read one at a time and one that will not read is kept whole: read strictly, one holding a key this build
        // does not know is such a block, and the two readings differ (B99).
        if (book != null && !text.isNullOrBlank() && runCatching { STRICT.decodeFromString(GuideBook.serializer(), text) }.getOrNull() != book) {
            return Step.Unreadable(NEWER)
        }
        val next = put(book ?: GuideBook(title = title))
        if (book != null && next == book) return Step.Same
        return Step.Write(GuideBook.write(next))
    }

    /** [place] through a store's [read] and [write]: what was decided. [write] is called only on [Step.Write]. */
    fun update(read: () -> String?, write: (String) -> Unit, title: String, exists: (() -> Boolean)? = null, put: (GuideBook?) -> GuideBook): Step {
        val text = read()
        return place(text, title, exists?.invoke() ?: (text != null), put).also { if (it is Step.Write) write(it.text) }
    }

    /** The book's own format, refusing any key it does not know. */
    private val STRICT = Json(GuideBook.json) { ignoreUnknownKeys = false }

    const val NEWER = "the deck's guide book holds things a newer version wrote, so this version leaves it as it is"

    /**
     * The book as it leaves the desk in an export (a PDF, a page, its JSON): Heavy Swarm's two views — the regional view and
     * the progress chapter, by their exact ids ([VIEWS]) — are the desk's working notes and stay home. Never by the prefix
     * alone: a person's own chapter titled "Swarm of …" has an id that starts with it too (the off-path review).
     */
    fun shared(book: GuideBook): GuideBook = GuideBook.forExport(book) { it.id !in VIEWS }

    /** Heavy Swarm's chapter ids, exactly. */
    val VIEWS: Set<String> = setOf(RegionalView.ID, ProgressChapter.ID)

    /** The prefix both of Heavy Swarm's chapter ids keep; never renamed. Exports filter [VIEWS], the ids themselves. */
    const val VIEW_PREFIX = "swarm-"

    const val UNREADABLE = "the deck's guide book could not be read by this version, so it was left as it is"
}
