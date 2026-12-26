package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReview as Audit
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewItem
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewStatus
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.deliverFile
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.text.SimpleDateFormat
import java.util.Date

internal enum class ReviewFilter(val label: String) {
    OPEN("Open"), FINDINGS("Findings"), AUTHOR("Author"), EXTERNAL("External"),
    SAVED("Decisions"), RELEASE("Release"), ALL("All"),
}

internal fun reviewQueue(items: List<ReviewItem>, notes: BookNotes, filter: ReviewFilter, search: String): List<ReviewItem> {
    val query = search.trim()
    return items.filter { item ->
        val record = notes.reviews[item.key]
        val show = when (filter) {
            ReviewFilter.OPEN -> !item.complete && !item.release
            ReviewFilter.FINDINGS -> !item.complete && !item.release && (record != null || item.blocker.isNotBlank())
            ReviewFilter.AUTHOR -> !item.release && item.status in listOf(ReviewStatus.AUTHOR, ReviewStatus.TESTING, ReviewStatus.REMOVE)
            ReviewFilter.EXTERNAL -> !item.release && !item.complete && (item.status == ReviewStatus.EXTERNAL || item.needsSecond)
            ReviewFilter.SAVED -> record != null
            ReviewFilter.RELEASE -> item.release
            ReviewFilter.ALL -> true
        }
        show && (query.isEmpty() || listOf(item.text, item.location, item.key, item.signals.joinToString(" "),
            record?.reason.orEmpty(), record?.evidence.orEmpty(), item.status.label).any { it.contains(query, ignoreCase = true) })
    }.let { selected ->
        if (filter == ReviewFilter.ALL || filter == ReviewFilter.RELEASE) selected
        else selected.sortedBy {
            when {
                it.stale -> 0
                it.blocker.isNotEmpty() -> 1
                it.key in notes.reviews -> 2
                else -> 3
            }
        }
    }
}

private val ReviewStatus.label: String get() = when (this) {
    ReviewStatus.OPEN -> "Open"
    ReviewStatus.AUTHOR -> "Author decision"
    ReviewStatus.EXTERNAL -> "External review"
    ReviewStatus.TESTING -> "Still testing"
    ReviewStatus.REMOVE -> "Remove"
    ReviewStatus.VERIFIED -> "Verified"
    ReviewStatus.CORRECTED -> "Corrected"
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ReviewCenter(
    h: NeueHolders, deckId: String, book: GuideBook, notes: BookNotes, print: String?,
    deck: com.kaiharimoto.mastertool.core.model.Deck?, teachingHash: String?, visit: (String) -> Unit, close: () -> Unit,
) {
    val items by produceState<List<ReviewItem>?>(null, book, notes, print, deck, teachingHash) {
        value = null
        value = withContext(Dispatchers.Default) { Audit.scan(book, notes, print.orEmpty(), deck, teachingHash) }
    }
    val scope = rememberCoroutineScope()
    var filter by remember { mutableStateOf(ReviewFilter.OPEN) }
    var query by remember { mutableStateOf("") }
    var selected by remember { mutableStateOf<ReviewItem?>(null) }
    var baseline by remember { mutableStateOf(notes) }
    var editing by remember { mutableStateOf<GuideEdit?>(null) }
    var setup by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf("") }
    val state = rememberLazyListState()
    // The dialog can attach while Compose is still measuring its first frame. Only reset on
    // a user change, and let the next measure place the new results instead of forcing layout.
    fun showResults(search: String, view: ReviewFilter) {
        if (search == query && view == filter) return
        query = search
        filter = view
        state.requestScrollToItem(0)
    }
    val current = items
    val chosen = selected
    val editor = editing
    val deckPrint = print.orEmpty()

    fun save(action: () -> Int, result: (Int) -> String) {
        if (busy) return
        busy = true
        scope.launch {
            val saved = withContext(Dispatchers.IO) { runCatching(action) }
            busy = false
            h.ai.bookChanged()
            message = saved.fold(onSuccess = {
                selected = null
                setup = false
                result(it)
            }, onFailure = { it.message ?: "Could not save the review." })
        }
    }

    when {
        editor != null -> GuideTextEditor(h, deckId, book, editor) { editing = null }
        setup -> ReviewSetup(notes, busy, message, onBack = { setup = false; message = "" },
            setScope = { next ->
                save({ saveReviewChanges(h.ai.files, deckId, baseline, deckPrint, scope = next) }) { "Review scope saved" }
            },
            disclosure = {
                setup = false
                editing = book.editAt(GuidePlace(methodology = true))
            },
            export = {
                if (current != null) scope.launch {
                    val bytes = Audit.csv(current, notes).encodeToByteArray()
                    message = deliverFile("Private guide review.csv", "text/csv", bytes).orEmpty()
                }
            },
            loadReport = {
                scope.launch {
                    val picked = Platform.pick("Import review findings", setOf("json")) ?: return@launch
                    save({
                        saveReviewChanges(h.ai.files, deckId, baseline, deckPrint, findings = picked.bytes.decodeToString(), deck = deck)
                    }) {
                        showResults("", ReviewFilter.FINDINGS)
                        if (it == 1) "1 finding added for review" else "$it findings added for review"
                    }
                }
            },
        )
        chosen != null -> key(chosen.key) {
            val editPlace = when {
                chosen.key == "front" -> GuidePlace()
                chosen.key == "methodology" -> GuidePlace(methodology = true)
                chosen.chapterId.isBlank() -> null
                chosen.sectionId.isEmpty() -> GuidePlace(chapter = chosen.chapterId)
                else -> GuidePlace(chosen.chapterId, chosen.sectionId, chosen.blockId)
            }
            val writable = editPlace?.let { book.editAt(it) }
            ReviewDecision(chosen, baseline.reviews[chosen.key], busy, message,
                back = { selected = null; message = "" },
                edit = writable?.let { target -> { selected = null; editing = target; message = "" } },
                visit = if (chosen.chapterId.isNotEmpty()) ({ visit(chosen.blockId.ifBlank { chosen.chapterId }) }) else null,
                save = { record ->
                    save({ saveReviewChanges(h.ai.files, deckId, baseline, deckPrint, mapOf(chosen.key to record), deck = deck) }) {
                        "Decision saved · " + record.status.label
                    }
                },
            )
        }
        else -> NuDialog("Review Center", close, width = 816.dp, scrolls = false, footer = {
            Action("Scope and tools", { baseline = notes; setup = true; message = "" }, opens = true, enabled = current != null)
            Action("Close", close)
        }) {
            if (current == null) {
                Words("Checking passages…", quiet = true)
            } else {
                val shown = remember(current, notes, filter, query) { reviewQueue(current, notes, filter, query) }
                val done = current.count { it.complete }
                val gates = current.count { it.release && !it.complete }
                LazyColumn(state = state, modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    item("overview") {
                        Words("$done of " + current.size + " reviewed   ·   $gates release checks open", medium = true)
                        Words(notes.reviewScope.ifBlank { "Set the region and list date in Scope and tools before reviewing." }, quiet = true)
                        if (!notes.reviewStorageReadable || notes.unreadReviews.isNotEmpty()) {
                            Words("Some saved decisions cannot be read. Check recovered copies before continuing.", medium = true)
                        }
                        if (message.isNotEmpty()) Words(message)
                    }
                    item("filters") {
                        Field(query, { showResults(it, filter) }, Modifier.fillMaxWidth(), placeholder = "Find a passage, card, finding or source")
                        FlowRow(Modifier.fillMaxWidth()) {
                            for (f in ReviewFilter.entries) Action(f.label, { showResults(query, f) }, toggled = filter == f)
                        }
                        val explanation = when (filter) {
                            ReviewFilter.FINDINGS -> "Open decisions, imported questions and blockers"
                            ReviewFilter.EXTERNAL -> "Includes author claims that need a second reviewer"
                            ReviewFilter.RELEASE -> "Check the exact edition before publishing"
                            else -> "Flags suggest what to check"
                        }
                        Label(shown.size.toString() + " shown   ·   " + explanation, quiet = true, maxLines = 3)
                        if (shown.isEmpty()) Words("No passages in this view. Try All or change the search.")
                    }
                    items(shown, key = { "passage/" + it.key }) { item ->
                        val finding = notes.reviews[item.key]?.reason
                        Column(Modifier.fillMaxWidth().muClickable {
                            baseline = notes
                            selected = item
                            message = ""
                        }.padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Label(item.location, maxLines = 3)
                            Words(item.text, maxLines = 3)
                            if (item.blocker.isNotBlank()) Words(item.blocker, medium = true, maxLines = 3)
                            if (!finding.isNullOrBlank()) Words(finding, quiet = true, maxLines = 2)
                            Label(listOf(if (item.stale) "Changed · Check again" else item.status.label,
                                item.signals.joinToString(" · ")).filter(String::isNotBlank).joinToString("   /   "), quiet = true, maxLines = 2)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ReviewSetup(
    notes: BookNotes, busy: Boolean, message: String, onBack: () -> Unit, setScope: (String) -> Unit,
    disclosure: () -> Unit, export: () -> Unit, loadReport: () -> Unit,
) {
    var scope by remember { mutableStateOf(notes.reviewScope) }
    val changed = scope.trim() != notes.reviewScope
    var discard by remember { mutableStateOf(false) }
    fun back() { if (!busy) { if (changed) discard = true else onBack() } }
    NuDialog("Scope and tools", ::back, footer = {
        if (discard) {
            Action("Discard", onBack)
            Action("Keep editing", { discard = false }, primary = true)
        } else {
            Action("Back", ::back, enabled = !busy)
            Action("Save scope", { setScope(scope) }, primary = true, enabled = !busy && changed)
        }
    }) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Field(scope, { scope = it.take(300) }, Modifier.fillMaxWidth(), label = "Region, format and effective list",
                placeholder = "North America · TCG Advanced · YYYY-MM-DD")
            Words("Changing scope reopens every decision. A revised passage reopens its own review and the release checks.", quiet = true)
            if (message.isNotBlank()) Words(message)
            Column {
                Label("Public guide")
                Action("Methodology", disclosure, enabled = !busy && !changed, opens = true)
                Words("Only this disclosure appears on the published page. Put each HTTPS link on its own line.", quiet = true)
            }
            Column {
                Label("Private records")
                Action("Import findings", loadReport, enabled = !busy && !changed, opens = true)
                Words("Choose a matching triage JSON report. This adds open questions and leaves existing decisions alone.", quiet = true)
                Action("Export private CSV", export, enabled = !busy && !changed, opens = true)
                Words("Includes names, sources and private reasons. Keep it out of the public release. Update all synced devices before recording decisions.", quiet = true)
            }
        }
    }
}

@Composable
private fun ReviewWords(label: String, value: String, change: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label(label, maxLines = 2)
        BasicTextField(value, change, Modifier.fillMaxWidth().heightIn(min = 44.dp).semantics { contentDescription = label },
            minLines = 2, maxLines = 7, textStyle = NuType.text(LocalNuFonts.current).copy(color = Nu.colors.ink),
            cursorBrush = SolidColor(Nu.colors.caret))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ReviewDecision(
    item: ReviewItem, original: ReviewRecord?, busy: Boolean, message: String,
    back: () -> Unit, edit: (() -> Unit)?, visit: (() -> Unit)?, save: (ReviewRecord) -> Unit,
) {
    val initial = remember { original?.takeIf { !item.stale } ?: ReviewRecord(item.revision, item.status) }
    var draft by remember { mutableStateOf(initial) }
    var discard by remember { mutableStateOf(false) }
    val dirty = draft != initial
    fun cancel() { if (!busy) { if (dirty) discard = true else back() } }
    val problem = Audit.problem(item, draft.copy(at = 1))
    NuDialog(if (item.release) "Release check" else "Review passage", ::cancel, width = 680.dp, footer = {
        if (discard) {
            Action("Discard", back)
            Action("Keep editing", { discard = false }, primary = true)
        } else {
            Action("Back", ::cancel, enabled = !busy)
            Action(if (busy) "Saving…" else "Save decision", { save(draft.copy(at = System.currentTimeMillis())) },
                enabled = !busy && dirty && problem == null, primary = true, reason = problem)
        }
    }) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Label(item.location, maxLines = 4)
            Words(item.text)
            if (edit != null || visit != null) FlowRow {
                if (edit != null) Action("Edit passage", edit, enabled = !dirty && !busy, opens = true)
                if (visit != null) Action("Read in context", visit, enabled = !dirty && !busy, goes = true)
            }
            if (item.blocker.isNotBlank()) Words(item.blocker, medium = true)
            if (original != null) {
                val date = SimpleDateFormat("d MMM yyyy").format(Date(original.at))
                Words((if (item.stale) "Earlier version · " else "") + original.status.label + " · " + date, quiet = true)
                if (item.stale) Words(listOf(original.reason, original.evidence, original.counterexample).filter(String::isNotBlank)
                    .joinToString("\n").ifBlank { "Recheck the new wording." }, quiet = true)
            }
            if (message.isNotBlank()) Words(message, medium = true)
            Column {
                Label("Decision")
                FlowRow {
                    for (option in ReviewStatus.entries) Action(option.label, { draft = draft.copy(status = option) }, toggled = draft.status == option)
                }
                Words("Still testing and Remove keep the question open. Remove flags the passage for editing and leaves the text intact.", quiet = true)
            }
            ReviewWords("Reason or question", draft.reason) { draft = draft.copy(reason = it) }
            Field(draft.evidence, { draft = draft.copy(evidence = it) }, Modifier.fillMaxWidth(), label = "Source, replay or evidence ID")
            Field(draft.reviewer, { draft = draft.copy(reviewer = it) }, Modifier.fillMaxWidth(), label = "Reviewer")
            if (item.needsSecond) {
                Field(draft.independent, { draft = draft.copy(independent = it) }, Modifier.fillMaxWidth(), label = "Independent reviewer")
                ReviewWords("Counterexample tested and outcome", draft.counterexample) { draft = draft.copy(counterexample = it) }
            }
            if (problem != null) Words(problem, medium = true)
        }
    }
}
