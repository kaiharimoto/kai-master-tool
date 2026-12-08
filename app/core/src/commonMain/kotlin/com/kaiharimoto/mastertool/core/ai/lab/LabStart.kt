package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook

/**
 * Where a trial's runs start (kai, 2026-12-08: the trials' output must be used, or usable for the guide): from a copy of the
 * deck's own book ([BOOK], read once into the trial's snapshot, read-only), so each run writes the chapters the book lacks and
 * each pair is two candidates for a real chapter; or from an empty book ([EMPTY]). What a run is measured, judged and picked on
 * is what it wrote ([own]): the chapters it added or changed, never the ones it was handed.
 */
object LabStart {
    const val BOOK = "book"
    const val EMPTY = "empty"
    val ALL = listOf(BOOK, EMPTY)

    /** [end] cut to what a run wrote over [start]: its front, and the chapters it added or changed. */
    fun own(start: GuideBook?, end: GuideBook): GuideBook {
        if (start == null || start.chapters.isEmpty()) return end
        return end.copy(chapters = end.chapters.filter { c -> before(start, c)?.let { it != c } ?: true })
    }

    /** The chapters a run wrote that [start] did not have written as they are: what kai may add to the guide. */
    fun added(start: GuideBook?, end: GuideBook): List<GuideBook.Chapter> = own(start, end).chapters.filter { it.written }

    /** [c]'s chapter in [start], by id, else by title. */
    fun before(start: GuideBook, c: GuideBook.Chapter): GuideBook.Chapter? =
        start.chapters.firstOrNull { it.id.isNotBlank() && it.id == c.id } ?: start.chapters.firstOrNull { it.title.equals(c.title, ignoreCase = true) }
}
