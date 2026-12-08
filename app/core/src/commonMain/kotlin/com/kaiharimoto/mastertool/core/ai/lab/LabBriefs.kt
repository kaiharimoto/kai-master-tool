package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.WriteBrief

/**
 * What a trial's writer is asked for (the orchestrator, 2026-12-08): the shipped write brief, or the textbook kai asked for —
 * "why its good, what its strengths and weaknesses are, and the theory behind the card choices … the detailed math and ratios
 * … like a scientific paper or a textbook". Both arms of a trial get the same brief; it is the trial's, never an arm's.
 */
object LabBriefs {
    const val BASELINE = "baseline-brief"
    const val TEXTBOOK = "textbook"
    val ALL = listOf(BASELINE, TEXTBOOK)

    fun of(brief: String, deck: String, intensity: TuneIntensity, book: GuideBook?, focusCard: String = ""): String = when (brief) {
        TEXTBOOK -> textbook(deck, intensity, book, focusCard)
        else -> WriteBrief.of(deck, intensity, book)
    }

    /** The textbook brief, in the app's own words. */
    fun textbook(deck: String, intensity: TuneIntensity, book: GuideBook?, focusCard: String = ""): String {
        val sofar = if (book == null || book.chapters.isEmpty()) "Nothing is written yet." else
            "Written so far: ${book.chapters.count { it.written }} of ${book.chapters.size} chapters; continue from the outline."
        val focus = focusCard.trim().ifEmpty { "the card in this deck that is hardest to use well (choose it, and say why)" }
        return "Write the reader's guide for “$deck” as a textbook a player studies to master the deck. Intensity: ${intensity.label}. It teaches, with the deck's own numbers:\n" +
            "1. The thesis: why the deck is good, in a paragraph, and what it gives up for it.\n" +
            "2. Its strengths and its weaknesses, each as a claim, the mechanism that makes it so (the cards and rules), the evidence " +
            "(a computed number, a line, a ruling) and the consequence (what the player does about it).\n" +
            "3. The theory of the build: every Main Deck card and its count, why that card and why that many, and what one copy more or fewer changes.\n" +
            "4. The mathematics: the opening odds the deck lives by, worked step by step from the deck's facts so a reader can redo them for their own list.\n" +
            "5. A lesson from zero on $focus: what it does in plain words, how it works, one worked example on a real board, the common mistakes, and a practice question with its answer.\n" +
            "Long prose is welcome wherever it teaches; padding is not. Every number from reader_guide facts, hand_odds or calculate. $sofar"
    }
}
