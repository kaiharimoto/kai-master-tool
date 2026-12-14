package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReview as Audit
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewStatus
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.nio.file.Files
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.*

@OptIn(ExperimentalTestApi::class)
class ReviewCenterTest {
    private val id = "test-review"
    private val path = GuideBook.path(id)
    private val log = BookNotes.path(id)
    private val book = GuideBook("Guide", deckPrint = "current", chapters = listOf(
        GuideBook.Chapter("ch", "Timing", sections = listOf(GuideBook.Section("s", "Window", listOf(
            Block.Text("I keep a copy.", id = "a"), Block.Text("At 50% of hands.", id = "b"),
        )))),
    ))
    private val notes = BookNotes(reviewScope = "Test format")
    private val rows = Audit.scan(book, notes)
    private fun record(key: String) = ReviewRecord(rows.single { it.key == key }.revision,
        ReviewStatus.TESTING, reason = "Private $key", at = 10)
    private fun fixture(run: AiFiles.() -> Unit) {
        val dir = Files.createTempDirectory("private-review").toFile()
        try {
            val files = AiFiles(dir)
            files.write(path, GuideBook.write(book))
            files.write(log, BookNotes.write(notes))
            files.run()
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test fun readModifyWritePreservesMarksOtherDecisionsAndDisclosure() = fixture {
        saveReviewChanges(this, id, notes, "current", mapOf("a" to record("a")))
        saveGuideMarks(this, id, notes, notes.note("a", "Keep this note", 1))
        saveReviewChanges(this, id, notes, "current", mapOf("b" to record("b")))
        val merged = BookNotes.read(read(log))
        assertEquals("Keep this note", merged.of("a")?.note)
        assertEquals(setOf("a", "b"), merged.reviews.keys)
        assertFails { saveReviewChanges(this, id, notes, "current", mapOf("a" to record("a"))) }
        val base = assertNotNull(book.editAt(GuidePlace(methodology = true)))
        saveGuideText(this, id, base, mapOf("methodology" to "Reviewed by the pilot"))
        val result = assertNotNull(GuideBook.read(read(path)))
        assertTrue(result.updatedAt > 0L)
        assertEquals("Reviewed by the pilot", result.methodology)
        assertFalse(read(path)!!.contains("Private a"))
        assertEquals(merged, BookNotes.read(read(log)))
        assertFails { saveGuideText(this, id, base, mapOf("methodology" to "Old draft")) }
    }

    @Test fun changedTextOrScopeCannotReceiveAnOlderDecision() = fixture {
        val change = mapOf("a" to record("a"))
        write(path, GuideBook.write(book).replace("I keep", "I remove"))
        assertFails { saveReviewChanges(this, id, notes, "current", change) }
        write(path, GuideBook.write(book))
        saveReviewChanges(this, id, notes, "current", scope = "new date")
        assertFails { saveReviewChanges(this, id, notes, "current", change) }
        assertTrue(BookNotes.read(read(log)).reviews.isEmpty())
    }

    @Test fun importingQuestionsIsVersionBoundAndSearchable() = fixture {
        val hash = Sha256.hex(read(path)!!)
        val report = """{"book_sha256":"$hash","notes":{"a":["Test","Look for exception"]}}"""
        assertEquals(1, saveReviewChanges(this, id, notes, "current", findings = report))
        val out = BookNotes.read(read(log))
        val items = Audit.scan(book, out)
        assertEquals("a", reviewQueue(items, out, ReviewFilter.OPEN, "exception").single().key)
        assertEquals("a", reviewQueue(items, out, ReviewFilter.SAVED, "").single().key)
        assertEquals("a", reviewQueue(items, out, ReviewFilter.FINDINGS, "").single().key)
        assertEquals(8, reviewQueue(items, out, ReviewFilter.RELEASE, "").size)
        assertFalse(items.any { it.complete })
        assertFails { saveReviewChanges(this, id, out, "current", findings = report) }
    }

    @Test fun narrowReaderCanFindAPassageAndSaveAnOpenQuestion() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            h.ai.files.write(path, GuideBook.write(book))
            h.ai.files.write(log, BookNotes.write(notes))
            runComposeUiTest {
                setContent {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.size(390.dp, 740.dp)) {
                            val latest = remember(h.ai.bookVersion) { BookNotes.read(h.ai.files.read(log)) }
                            ReviewCenter(h, id, book, latest, "current", null, null, {}, {})
                        }
                    }
                }
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Author").fetchSemanticsNodes().isNotEmpty() }
                onNodeWithText("Release").performClick()
                onNodeWithText("Check the exact edition before publishing", substring = true).assertIsDisplayed()
                onNodeWithText("All").performClick()
                onNode(hasSetTextAction()).performTextReplacement("No such example")
                onNodeWithText("No passages in this view.", substring = true).assertIsDisplayed()
                onNode(hasSetTextAction()).performTextReplacement("I keep")
                onNodeWithText("I keep a copy.").performClick()
                onNodeWithText("Review passage").assertIsDisplayed()
                onNodeWithText("Still testing").performScrollTo().performClick()
                onNodeWithText("Save decision").performClick()
                waitUntil(timeoutMillis = 10_000) { BookNotes.read(h.ai.files.read(log)).reviews["a"]?.status == ReviewStatus.TESTING }
                assertEquals(book, GuideBook.read(h.ai.files.read(path)))
            }
        } finally {
            scope.cancel()
        }
    }
}
