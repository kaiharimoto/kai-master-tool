package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.duel.ai.ComboCodec

/**
 * What Ai learned about one deck, as files: one list (Phase W, W.1a; `docs/phases/W.md` §10), read by everything that
 * deletes a deck, copies its learning, shows it in the Library or forgets everything. Each store's own path function is
 * the source; this only gathers them, and `DeckLearningTest` holds every per-deck store to it — so a new store joins here,
 * or the test fails. Before this the two deletions each kept a copy of the list, and exams were left behind.
 *
 * Courses are not here: a course is the person's study of someone's guide, costly to make again, and stays (orphaned) when
 * its deck is deleted.
 */
object DeckLearning {
    /** The playbook's words beside its data (`<deck>.md`). */
    fun playbookWords(deckId: String): String = PlaybookPaths.of(deckId).removeSuffix(".json") + ".md"

    /**
     * Every file under `<data>/ai/` that is [deckId]'s alone, deleted with it. An exam's unfinished sittings (the course's,
     * the control's, the old one-a-deck file) are found among [examFiles], the names in the exams folder.
     */
    fun paths(deckId: String, examFiles: List<String> = emptyList()): List<String> = listOf(
        AiMemory.path(MemoryKind.DECK, deckId),
        AiMemory.path(MemoryKind.GUIDE, deckId),
        GuideBook.path(deckId),
        BookNotes.path(deckId),
        BookSuggestions.path(deckId),
        ReportLog.path(deckId),
        ProposalPaths.of(deckId),
        Ledger.path(deckId),
        PlaybookPaths.of(deckId),
        playbookWords(deckId),
        ExamLog.path(deckId),
        BrainChecks.path(deckId),
    ) + examFiles.map { "${ExamLog.DIR}/" + it.substringAfterLast('/') }.filter { sitting(deckId, it) }

    /**
     * [deckId]'s folders under `<data>/ai/`, deleted whole with it: Sleep's (W.3) marks, archive and sleep records,
     * `brain/<deck>/` (with this device's admissions of its code), its code library (W.4), `code/<deck>/`, and (2026-12) the
     * person's seminars of it, `seminars/<deck>/` — their sound, in `seminar-audio/`, goes with them by their own holder.
     */
    fun folders(deckId: String): List<String> = listOf(SleepPaths.dir(deckId), CodePaths.dir(deckId), SeminarPaths.dir(deckId))

    /** Whether [path] is one of [deckId]'s unfinished exam sittings (`exams/<deck>[.<course>][.control].sitting.json`). */
    fun sitting(deckId: String, path: String): Boolean {
        val name = path.removePrefix("${ExamLog.DIR}/")
        if ('/' in name || !name.endsWith(".sitting.json")) return false
        // Ids are made safe without dots, so "<deck>." is this deck's and never a longer id's.
        return name.startsWith(AiMemory.safeId(deckId) + ".")
    }

    /**
     * What a copy of a deck takes with it (`from` path to `to` path): its guide, reader's guide, marks and Editor
     * Suggestions, reports, proofs
     * and playbook. Not its notes (they fold into a web), its proposals or its exams, which measured the deck itself.
     */
    fun carried(from: String, to: String): List<Pair<String, String>> = listOf(
        AiMemory.path(MemoryKind.GUIDE, from) to AiMemory.path(MemoryKind.GUIDE, to),
        GuideBook.path(from) to GuideBook.path(to),
        BookNotes.path(from) to BookNotes.path(to),
        BookSuggestions.path(from) to BookSuggestions.path(to),
        ReportLog.path(from) to ReportLog.path(to),
        Ledger.path(from) to Ledger.path(to),
        PlaybookPaths.of(from) to PlaybookPaths.of(to),
        playbookWords(from) to playbookWords(to),
    )

    /** The folders under `<data>/ai/` that Forget everything empties, beside the memory files themselves. */
    val FORGOTTEN: List<String> = listOf(
        "decks", "guides", "reports", "webs", "skills", "sessions", "images", "run", "cache", "playbooks", "evidence",
        ExamLog.DIR, "crews", CrewHistory.FOLDER, ProposalPaths.FOLDER, BrainChecks.FOLDER, CodePaths.FOLDER,
    )

    /**
     * A deck's files outside `<data>/ai/` that Ai's learning reads: Ai's combos (the table's guide block reads them), under
     * `<data>/`. The Mapper's, the goldfish's, Shootout's and the deck's versions are forgotten by their own holders.
     */
    fun outside(deckId: String): List<String> = listOf("duel/" + ComboCodec.path(deckId))
}
