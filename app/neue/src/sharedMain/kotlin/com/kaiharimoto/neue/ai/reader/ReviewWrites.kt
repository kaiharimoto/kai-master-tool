package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReview as Audit
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import kotlinx.serialization.json.JsonPrimitive

/** Merge only the fields touched by this action against the latest file, including unsynced reader marks. */
internal fun saveReviewChanges(
    files: AiFiles, deckId: String, base: BookNotes, deckPrint: String,
    changes: Map<String, ReviewRecord> = emptyMap(), scope: String? = null,
    findings: String? = null, deck: com.kaiharimoto.mastertool.core.model.Deck? = null,
): Int = BookLocks.with(deckId) {
    val path = BookNotes.path(deckId)
    val raw = files.read(path)
    check(raw != null || !files.file(path).exists()) { "Could not read the saved notes." }
    val latest = BookNotes.read(raw)
    check(latest.reviewStorageReadable && latest.unread.none { it is JsonPrimitive }) {
        "Unreadable notes. Check the recovered copies before editing."
    }
    check(latest.reviewScope == base.reviewScope) { "The review scope changed. Reopen the review." }
    val original = checkNotNull(files.read(GuideBook.path(deckId))) { "The guide is unavailable." }
    val book = checkNotNull(GuideBook.read(original)) { "The guide could not be read." }
    val next = if (scope != null) {
        require(changes.isEmpty() && findings == null && scope.length <= 300)
        latest.copy(reviewScope = scope.trim())
    } else {
        val hash = files.read(AiMemory.path(MemoryKind.GUIDE, deckId))?.takeIf { it.isNotBlank() }?.let(ReaderGuide::hashOf)
        val items = Audit.scan(book, latest, deckPrint, deck, hash)
        val updates = if (findings != null) {
            Audit.triage(findings, original, items, latest, System.currentTimeMillis())
        } else changes
        val index = items.associateBy { it.key }
        for ((key, record) in updates) {
            check(key !in latest.unreadReviews && base.reviews[key] == latest.reviews[key]) {
                "This review changed on another device. Check the latest decision."
            }
            val item = checkNotNull(index[key]) { "The passage was removed. Reopen the review." }
            val problem = Audit.problem(item, record)
            check(problem == null) { problem.orEmpty() }
        }
        latest.copy(reviews = latest.reviews + updates)
    }
    val out = BookNotes.write(next)
    check(BookNotes.read(out) == next) { "The saved review could not be verified." }
    files.write(path, out)
    next.reviews.count { (k, v) -> latest.reviews[k] != v }
}
