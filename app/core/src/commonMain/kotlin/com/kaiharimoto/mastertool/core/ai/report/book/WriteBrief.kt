package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.TuneIntensity

/**
 * The writing session's first message (1.0.67): the intensity's chapters, and what is written already. One text for the panel's
 * run (`AiTuning`) and the harness lab's, so the lab's baseline arm is told exactly what a shipped run is told.
 */
object WriteBrief {
    fun of(deck: String, intensity: TuneIntensity, book: GuideBook?): String {
        val scope = when (intensity) {
            TuneIntensity.QUICK -> "chapters 1 to 4 and 7, the main lines only"
            TuneIntensity.STANDARD -> "every chapter but 9 to 11, every line you know"
            TuneIntensity.DEEP -> "all eleven chapters, every line, every matchup in the field, every card"
        }
        val sofar = when {
            book == null || book.chapters.isEmpty() -> "Nothing is written yet."
            else -> "Written so far: ${book.chapters.count { it.written }} of ${book.chapters.size} chapters; continue from the outline."
        }
        return "Write the reader's guide for “$deck”: the book a player reads to master it. Intensity: ${intensity.label} — $scope. $sofar"
    }
}
