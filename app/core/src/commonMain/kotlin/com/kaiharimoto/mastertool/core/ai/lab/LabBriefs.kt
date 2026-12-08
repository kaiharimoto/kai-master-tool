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

    /**
     * The chapters kai's guide needs (kai and the orchestrator, 2026-12-08), titled as `claude/guide-textbook`'s upgrade plan
     * titles them, and what each teaches (`docs/guide/TEXTBOOK.md` §4), in the app's own words.
     */
    val CHAPTERS: Map<String, String> = linkedMapOf(
        "Start here" to "the deck on one page: its thesis in a sentence, what the book teaches and in what order, the odds of " +
            "opening with a starter, and the list",
        "Strengths and weaknesses" to "why the deck is good and where it is weak: each strength and each weakness a claim, with " +
            "the mechanism that makes it so (the cards and the rules), the evidence (a computed number, a line, a ruling) and what " +
            "the player does about it",
        "The theory of the card choices" to "every Main Deck card: why it is here, why that many, what was considered instead, " +
            "the flex slots, and what one copy more or fewer changes",
        "The math" to "the mathematics from zero: drawing without replacement, at least one, two things at once, exactly k, " +
            "going second and each draw, bricks, and what a copy more or fewer changes, every number worked from the deck's facts " +
            "so a reader can redo it for their own list",
        "Simultaneous Equation Cannons" to "the card taught from zero: its text in plain words, the equations behind it, every " +
            "total this Extra Deck makes, one real board worked a step at a time, how to solve for the pair, the common " +
            "mistakes, and what a reader can now do",
    )

    /**
     * One chapter of the guide (a trial's pair task): added when the book lacks it, written again whole from a read to its end
     * when the book has it (`reader_guide`'s base) — a draft either way, for kai's Keep, never written into the book by the lab.
     */
    fun chapter(title: String, deck: String, book: GuideBook?): String {
        val what = CHAPTERS[title] ?: "the chapter “$title” as the guide's outline plans it"
        val had = book?.chapters?.firstOrNull { it.title.equals(title, ignoreCase = true) && it.written }
        val how = if (had != null) {
            "The book has “${had.title}” written: read it to its end with reader_guide read_chapter (each page gives next_from; the " +
                "last gives base), then write it again whole and better with that base — keep what is right, fix what is not, add what it lacks."
        } else {
            "Add it to the outline with set_outline (the written chapters stay) and write it."
        }
        return "Write one chapter of the reader's guide for “$deck”: “$title” — $what. $how " +
            "Write this chapter alone and leave every other chapter as it is. Long prose is welcome wherever it teaches; padding is " +
            "not. Every number from reader_guide facts, hand_odds or calculate."
    }

    /** The textbook brief, in the app's own words. */
    fun textbook(deck: String, intensity: TuneIntensity, book: GuideBook?, focusCard: String = ""): String {
        val written = book?.chapters?.filter { it.written }.orEmpty()
        // A book with chapters already (a trial started from the deck's own): the textbook's parts are added as new chapters,
        // and what is written stays as it is, so every chapter a run writes is one the guide does not have yet.
        val sofar = when {
            book == null || book.chapters.isEmpty() -> "Nothing is written yet."
            written.isEmpty() -> "The outline is set and nothing is written yet; continue from it."
            else -> "The book already has these chapters, written: ${written.joinToString { "“${it.title}”" }}. Add the parts above as " +
                "chapters it does not have yet (set_outline keeps the written ones), and leave the written chapters as they are."
        }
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
