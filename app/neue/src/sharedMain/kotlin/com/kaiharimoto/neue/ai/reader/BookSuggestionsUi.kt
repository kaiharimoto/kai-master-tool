package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Editor
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Target
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlin.math.round
import kotlin.random.Random

/**
 * Editor Suggestions in the reader (kai, 2026-12-08; `docs/formats/SUGGESTIONS.md`): the person, as the guide's editor,
 * marks the guide up — a title changed in place, a comment, chapters and sections rearranged, a part struck out, a change to
 * a block or a run of its words — in named passes saved as they work, and talks with the writer under each suggestion.
 * **Never an edit**: nothing here changes the book, and **nothing here notifies or cues anyone**: the writer reads a pass only
 * when the person asks it to. This file is the only place that writes the person's side (`SuggestionsLawTest`): every
 * control is the person's own, a word in the guide's type (no box, no line), with its cursor caption and a finger's tap; the
 * keys (Alt ↑ ↓ to move, Enter to rename, Delete, C to comment, Ctrl S to save) are the reader's own, never an action another
 * hand could run.
 */
@Stable
internal class SuggestionsState(
    /** The file as it is now; null when it could not be read just now. */
    private val load: () -> BookSuggestions?,
    private val save: (BookSuggestions) -> Unit,
    initial: BookSuggestions,
    /** The guide as the reader shows it (ids given): what a suggestion's basis is read off. */
    private val book: () -> GuideBook?,
    private val locked: (() -> Unit) -> Unit = { it() },
    private val refused: () -> Unit = {},
    /** Told when the file could not be read just now: the change is not made. */
    private val busy: () -> Unit = {},
    /** Told why when the file could not be written: the change is not made. */
    private val failed: (String) -> Unit = {},
    /** Told why when the suggestion became something meanwhile that will not take the words. */
    private val moved: (String) -> Unit = {},
    /** The words half written for suggestions, which are the app's: the reader and its rows come and go. */
    internal val drafts: SuggestionDrafts = SuggestionDrafts(),
) {
    var doc by mutableStateOf(initial)
        private set

    /** The pass the person works in: the latest, until they open another or start a new one. */
    private val opened = mutableStateOf(
        // Words half written go on in the pass they were begun in.
        drafts.pass.takeIf { drafts.written.isNotEmpty() && initial.pass(it) != null } ?: initial.latest?.id.orEmpty(),
    )
    var pass: String
        get() = opened.value
        private set(id) {
            opened.value = id
            drafts.pass = id
        }

    init {
        drafts.pass = pass
    }

    /** Whether the name of the pass is being written, which is done in the strip. */
    val namesPass: Boolean get() = drafts.asked("pass|$pass").on

    /** When the person last pressed Save, said in words beside it. */
    var saved by mutableLongStateOf(0L)
        private set

    /** The pass's record of cleared and withdrawn suggestions, folded until opened. */
    var showRecord by mutableStateOf(false)

    /** A suggestion to bring into view once, by id: its entry scrolls itself there and clears this. */
    var reveal by mutableStateOf<String?>(null)

    /** A remote reply or a change to the book must not switch the pass being worked on. */
    fun refresh() {
        locked {
            val disk = load() ?: return@locked
            if (disk != doc) {
                doc = disk
                if (disk.pass(pass) == null) pass = disk.latest?.id.orEmpty()
            }
        }
    }

    /**
     * The person's change, merged with the file as it is now, under the deck's lock: a writer's answer or comment that
     * arrived while the reader was open (or a sync) is kept, never written over by the copy the reader held — the same
     * three-way merge sync uses, by entry. A file this build cannot read is never written over. Whether the file holds the
     * change now: the words it was made of are let go only then. [holds] asks what is to be kept whether it has the words for
     * the suggestion [id], which may have been answered or taken back meanwhile.
     */
    private fun keep(s: BookSuggestions, id: String = "", holds: (BookSuggestions.Suggestion) -> Boolean = { true }): Boolean {
        fun held(all: BookSuggestions): Boolean {
            val one = all.of(id)
            if (id.isEmpty() || one != null && holds(one)) return true
            moved(if (one == null) "This suggestion was taken back meanwhile, so nothing was added to it."
            else "This suggestion was ${one.state.lowercase()} meanwhile: reply to it or reopen it to say more.")
            return false
        }
        if (s == doc) return held(s)
        var kept = false
        locked {
            val disk = load() ?: return@locked busy()
            if (disk.whole || doc.whole) {
                refused()
                return@locked
            }
            val out = if (disk == doc) s
            else BookSuggestions.merge(BookSuggestions.write(doc), BookSuggestions.write(s), BookSuggestions.write(disk))?.let { BookSuggestions.read(it) } ?: s
            if (!held(out)) return@locked
            runCatching { save(out) }.onFailure { return@locked failed(it.message ?: "it could not be written") }
            doc = out
            kept = true
        }
        return kept
    }

    /** The suggestion [asked] makes in the pass worked in, or in a new one, which is worked in once the file has it. */
    private fun suggest(asked: (BookSuggestions, String) -> BookSuggestions): Boolean {
        val (s, p) = working()
        return keep(asked(s, p)).also { if (it) pass = p }
    }

    private fun now() = System.currentTimeMillis()
    private fun id(prefix: String) = prefix + now().toString(36) + "-" + Random.nextInt(46_656).toString(36)

    /** The pass to put a new suggestion in: the one open, else a new "Pass N" made for it. */
    private fun working(): Pair<BookSuggestions, String> {
        if (doc.pass(pass) != null) return doc to pass
        val id = id("p-")
        return Editor.newPass(doc, id, at = now()) to id
    }

    /** A new pass, opened. */
    fun newPass() {
        val id = id("p-")
        if (!keep(Editor.newPass(doc, id, at = now()))) return
        pass = id
        showRecord = false
    }

    /** An earlier pass opened again, to continue it. */
    fun open(id: String) {
        if (doc.pass(id) != null) pass = id
        showRecord = false
    }

    fun rename(name: String) = keep(Editor.rename(doc, pass, name, now()))
    fun markDone(done: Boolean) = keep(Editor.markDone(doc, pass, done, now()))

    /** Save: every change is already written; this stamps the pass and says so. */
    fun saveNow() {
        val at = now()
        if (doc.pass(pass) == null || keep(Editor.save(doc, pass, at))) saved = at
    }

    /** The open suggestion of [kind] on [target] in the pass, to change rather than add another. */
    fun pending(kind: String, target: Target): BookSuggestions.Suggestion? =
        doc.items.firstOrNull { it.pass == pass && it.kind == kind && it.target == target && it.state == BookSuggestions.OPEN }

    /** The suggestions on [id] (a chapter, section or block) the page shows: every open one, from any pass. */
    fun on(id: String): List<BookSuggestions.Suggestion> =
        doc.items.filter { it.target.id == id && it.kind != BookSuggestions.MOVE && it.state == BookSuggestions.OPEN }

    /** The open moves of [target]'s parts (the book's chapters, or a chapter's sections), from any pass: shown by the outline. */
    fun moves(target: Target): List<BookSuggestions.Suggestion> =
        doc.items.filter { it.kind == BookSuggestions.MOVE && it.target == target && it.state == BookSuggestions.OPEN }

    /** A title wanted in place of [was]: one open retitle a part a pass, taken back when the title is put back. */
    fun retitle(target: Target, was: String, title: String): Boolean {
        val b = book() ?: return false
        val t = title.trim()
        val d = pending(BookSuggestions.RETITLE, target)
        return when {
            t.isEmpty() || t == was -> d == null || keep(Editor.remove(doc, d.id).let { if (it == doc) Editor.withdraw(doc, d.id, at = now()) else it })
            d != null -> keep(Editor.edit(doc, d.id, title = t, at = now()), d.id)
            else -> suggest { s, p -> Editor.suggest(s, b, id("s-"), p, BookSuggestions.RETITLE, target, title = t, was = was, at = now()) }
        }
    }

    /** A comment, a part struck out with its reason, or a change wanted (with the quoted run of words it is about). */
    fun add(kind: String, target: Target, text: String, quote: String = ""): Boolean {
        val b = book() ?: return false
        if (text.isBlank() && kind != BookSuggestions.DELETE) return false
        return suggest { s, p -> Editor.suggest(s, b, id("s-"), p, kind, target, text = text, was = quote, at = now()) }
    }

    /** The order wanted for the book's chapters ([target] blank) or a chapter's sections; the present order takes it back. */
    fun order(target: Target, present: List<String>, wanted: List<String>, why: String = "") {
        val b = book() ?: return
        val d = pending(BookSuggestions.MOVE, target)
        when {
            wanted == present -> if (d != null) keep(Editor.remove(doc, d.id).let { if (it == doc) Editor.withdraw(doc, d.id, at = now()) else it })
            d != null -> keep(Editor.edit(doc, d.id, order = wanted, at = now()))
            else -> suggest { s, p -> Editor.suggest(s, b, id("s-"), p, BookSuggestions.MOVE, target, text = why, order = wanted, at = now()) }
        }
    }

    fun edit(id: String, text: String) = text.trim().take(BookSuggestions.TEXT_MAX).let { t ->
        keep(Editor.edit(doc, id, text = t, at = now()), id) { it.text == t }
    }
    fun remove(id: String) = keep(Editor.remove(doc, id))
    fun comment(id: String, text: String) = keep(Editor.comment(doc, id, text, now()), id)

    /** Opened again with [words]; on one that is open already, meanwhile, they are a reply. */
    fun reopen(id: String, words: String): Boolean {
        val b = book() ?: return false
        val open = doc.of(id)?.let { it.state == BookSuggestions.OPEN && !it.declined } == true
        return keep(if (open) Editor.comment(doc, id, words, now()) else Editor.reopen(doc, b, id, words, now()), id)
    }
    fun withdraw(id: String, why: String) = keep(Editor.withdraw(doc, id, why, now()))
}

/** Words begun for a suggestion and neither kept nor cancelled: what they began as, and the run of [words] they are about. */
internal data class SuggestionDraft(val text: String, val base: String, val words: String = "", val from: Int = 0, val to: Int = 0)

/** The words half written for one guide's suggestions, by what they are for: they outlive the rows and the reader (B895's way). */
internal class SuggestionDrafts {
    val written = mutableStateMapOf<String, SuggestionDraft>()
    private val fields = mutableMapOf<String, Asked>()
    var pass = ""

    fun asked(key: String): Asked = fields.getOrPut(key) { Asked(key) }

    /** One field: whether it is open, and what is written in it. Opened and with nothing written, it goes with its row. */
    inner class Asked(private val key: String) {
        private var opened by mutableStateOf(false)
        val draft: SuggestionDraft? get() = written[key]
        var on: Boolean
            get() = opened || key in written
            set(open) {
                opened = open
                if (!open) written.remove(key)
            }

        fun write(to: SuggestionDraft) {
            opened = true
            if (to.text == to.base && to.from == to.to) written.remove(key) else written[key] = to
        }

        /** Its row has gone. */
        fun left() {
            opened = false
        }
    }
}

/** The field for [key], let go of with its row unless something is written in it. */
@Composable
private fun SuggestionsState.asked(key: String): SuggestionDrafts.Asked {
    val asked = remember(drafts, key) { drafts.asked(key) }
    DisposableEffect(asked) { onDispose { asked.left() } }
    return asked
}

private fun Target.key(what: String) = "$what|$chapter|$section|$block"

/** The deck's suggestions, read again whenever the writer's answers change the file (the book's version moves with them). */
@Composable
internal fun rememberSuggestions(h: NeueHolders, deckId: String, book: GuideBook?): SuggestionsState {
    val ai = h.ai
    val version = ai.bookVersion
    val current by rememberUpdatedState(book)
    val state = remember(deckId) {
        val path = BookSuggestions.path(deckId)
        SuggestionsState(
            load = { runCatching { BookSuggestions.read(ai.files.readToChange(path)) }.getOrNull() },
            save = { s ->
                ai.files.write(path, BookSuggestions.write(s))
                ai.bookChanged()
            },
            initial = BookSuggestions.read(ai.files.read(path)),
            book = { current },
            locked = { block -> BookLocks.with(deckId, block) },
            refused = { h.neue.note = Note("This guide's suggestions cannot be read by this version of Neue, so nothing is written over them. Update Neue on this device.") },
            busy = { h.neue.note = Note("This guide's suggestions could not be read just now, so nothing is written over them. Try again.") },
            failed = { h.neue.note = Note("Your suggestion could not be saved: $it") },
            moved = { h.neue.note = Note(it) },
            drafts = h.neue.suggestionDrafts.getOrPut(deckId) { SuggestionDrafts() },
        )
    }
    LaunchedEffect(state, version) { state.refresh() }
    return state
}

private val CLOCK: DateTimeFormatter = DateTimeFormatter.ofPattern("d MMM, HH:mm")

/** A time as the person reads it: "8 Dec, 22:41". */
private fun clock(at: Long): String = CLOCK.format(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()))

/**
 * A title in the outline, in the kit's Text (NEUE-UI §4): struck through and quiet when the person would strike it out or
 * rename it, its new title then beside it.
 */
@Composable
private fun Title(text: String, struck: Boolean, modifier: Modifier = Modifier) {
    val c = Nu.colors
    val style = NuType.text(LocalNuFonts.current)
    NuText(text, modifier, if (struck) style.copy(textDecoration = TextDecoration.LineThrough) else style, if (struck) c.quiet else c.ink)
}

/**
 * The mode's strip under the reader's bar: the pass worked in, how many are open, Save with when it saved, the other passes
 * to continue, New pass, and the person's own Done mark — and the plain words that nothing here tells anyone.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SuggestionsStrip(s: SuggestionsState, writer: String, close: () -> Unit) {
    val doc = s.doc
    val pass = doc.pass(s.pass)
    val renaming = s.asked("pass|${s.pass}")
    val was = pass?.name.orEmpty()
    val name = renaming.draft?.text ?: was
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label("Editor Suggestions")
            if (pass != null && !renaming.on) {
                Label(pass.name + if (pass.done) " · done" else "")
                Label("${doc.open(pass.id).size} of ${doc.inPass(pass.id).size} open", quiet = true)
            }
            if (pass != null) Word("Save") { s.saveNow() }
            Word("Close") { close() }
        }
        if (renaming.on) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Field(name, { renaming.write(SuggestionDraft(it.take(BookSuggestions.TITLE_MAX), was)) }, Modifier.weight(1f), placeholder = "The pass's name", onSubmit = { if (s.rename(name)) renaming.on = false })
                Word("Keep") { if (s.rename(name)) renaming.on = false }
                Word("Cancel") { renaming.on = false }
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (pass != null) {
                Word("Rename") { renaming.on = true }
                Word(if (pass.done) "Not done" else "Mark done") { s.markDone(!pass.done) }
            }
            Word("New pass") { s.newPass() }
            doc.passes.filter { it.id != s.pass }.sortedByDescending { it.at }.forEach { p -> Word("Open ${p.name}") { s.open(p.id) } }
        }
        val line = when {
            s.saved > 0L -> "Saved ${clock(s.saved)}. Nothing here changes the guide or tells anyone: ask $writer, or Claude, to read the pass when you are ready."
            pass == null -> "Rename a title in the outline, comment, move or strike out a part, or suggest a change under a block. Each is saved as you go, in a pass."
            doc.finished(pass.id) -> "Nothing open in ${pass.name}: every suggestion is cleared or withdrawn. Saved as you go."
            else -> "Saved as you go. Nothing here changes the guide or tells anyone: ask $writer, or Claude, to read the pass when you are ready."
        }
        Words(line)
    }
}

/** Ctrl S (⌘ S) saves the pass, from anywhere in the reader while suggesting: the reader's own key, never an action. */
internal fun Modifier.savesPass(s: SuggestionsState, on: Boolean): Modifier = if (!on) this else onPreviewKeyEvent { e ->
    if (e.type == KeyEventType.KeyDown && e.key == Key.S && (e.isCtrlPressed || e.isMetaPressed)) {
        s.saveNow()
        true
    } else false
}

/**
 * The outline in the contents' place while suggesting: each chapter and its sections, a title renamed in place, a comment, a
 * part struck out with its reason, and the order changed by dragging a row by its number or with Alt ↑ ↓ on it. The order
 * suggested stands beside the present one; under it, the pass's record of what cleared, folded.
 */
@Composable
internal fun SuggestOutline(book: GuideBook, s: SuggestionsState, wide: Boolean) {
    val chapters = book.chapters
    val present = chapters.map { it.id }
    val wanted = s.pending(BookSuggestions.MOVE, Target())?.order?.takeIf { it.toSet() == present.toSet() } ?: present
    val byId = chapters.associateBy { it.id }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("The outline")
        Words("Drag a row by its number, or Alt ↑ ↓ on it, to suggest a new order. Enter renames; C comments; Delete strikes it out.", quiet = true)
        OrderedRows(wanted, onMove = { s.order(Target(), present, it) }) { id, i, handle ->
            val ch = byId[id]
            val number = (i + 1).toString().padStart(2, '0')
            if (ch != null) OutlinePart(s, Target(ch.id), number, ch.title, moved = present.indexOf(id) != i, handle) {
                val sections = ch.sections.map { it.id }
                val sectionWanted = s.pending(BookSuggestions.MOVE, Target(ch.id))?.order?.takeIf { it.toSet() == sections.toSet() } ?: sections
                val sById = ch.sections.associateBy { it.id }
                OrderedRows(sectionWanted, indent = 24, onMove = { s.order(Target(ch.id), sections, it) }) { sid, k, sectionHandle ->
                    val sec = sById[sid]
                    if (sec != null) OutlinePart(s, Target(ch.id, sec.id), "$number.${k + 1}", sec.title, moved = sections.indexOf(sid) != k, sectionHandle) {}
                }
                // The chapter's open moves of its sections, from any pass, each with the order it asks for and its thread.
                s.moves(Target(ch.id)).forEach { m -> Entry(m, s, where = true, detail = orderWords(m.order) { sById[it]?.title }) }
            }
        }
        if (wanted != present) {
            Box(Modifier.height(8.dp))
            Label("The order now", quiet = true)
            present.forEachIndexed { i, id -> Label("${(i + 1).toString().padStart(2, '0')}  ${byId[id]?.title.orEmpty()}", quiet = true) }
        }
        // Every open move of the chapters, from any pass, with its thread: a declined one waits here with its reason.
        s.moves(Target()).forEach { m -> Entry(m, s, where = true, detail = orderWords(m.order) { byId[it]?.title }) }
        PassRecord(s)
        if (!wide) Box(Modifier.height(8.dp))
    }
}

/** The pass's record, folded: "Cleared · 5", "Withdrawn · 1", opened to read and reopen each. */
@Composable
private fun PassRecord(s: SuggestionsState) {
    val pass = s.doc.pass(s.pass) ?: return
    val record = s.doc.inPass(pass.id).filter { it.state != BookSuggestions.OPEN }.sortedByDescending { it.stateAt }
    if (record.isEmpty()) return
    val cleared = record.count { it.state == BookSuggestions.CLEARED }
    val withdrawn = record.size - cleared
    Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        val words = listOfNotNull("Cleared · $cleared".takeIf { cleared > 0 }, "Withdrawn · $withdrawn".takeIf { withdrawn > 0 }).joinToString("   ")
        Word(if (s.showRecord) "$words  (fold)" else words) { s.showRecord = !s.showRecord }
        if (s.showRecord) record.forEach { Entry(it, s, where = true) }
        else Words("Cleared when the writer's change is in the guide. Open it to read one again or reopen it.", quiet = true)
    }
}

/**
 * Rows in [order] that move: dragged by the handle each row is given (its number, so a drag anywhere else still scrolls the
 * outline, as a finger expects) a row's height at a time, or Alt ↑ ↓ while one has focus; [onMove] gets the order wanted.
 */
@Composable
private fun OrderedRows(order: List<String>, indent: Int = 0, onMove: (List<String>) -> Unit, row: @Composable (String, Int, Modifier) -> Unit) {
    val rowPx = with(LocalDensity.current) { 32.dp.toPx() }
    Column(Modifier.padding(start = indent.dp)) {
        order.forEachIndexed { i, id ->
            var drag by remember(id) { mutableFloatStateOf(0f) }
            fun moved(to: Int) {
                val t = to.coerceIn(0, order.lastIndex)
                if (t != i) onMove(order.toMutableList().apply { add(t, removeAt(i)) })
            }
            val handle = Modifier
                .cursor(CursorMode.DRAG, caption = "Drag to move", holdOnPress = true)
                .pointerInput(id, order) {
                    detectVerticalDragGestures(
                        onDragEnd = { moved(i + round(drag / rowPx).toInt()); drag = 0f },
                        onDragCancel = { drag = 0f },
                    ) { change, dy ->
                        change.consume()
                        drag += dy
                    }
                }
            Box(
                Modifier.fillMaxWidth()
                    .onPreviewKeyEvent { e ->
                        if (e.type == KeyEventType.KeyDown && e.isAltPressed && (e.key == Key.DirectionUp || e.key == Key.DirectionDown)) {
                            moved(if (e.key == Key.DirectionUp) i - 1 else i + 1)
                            true
                        } else false
                    },
            ) { row(id, i, handle) }
        }
    }
}

/**
 * One chapter or section in the outline: its title (struck through when the person would delete it, the new one beside it when
 * renamed), its suggestions, and the words to rename, comment and strike it out — shown as the pointer passes, always on touch,
 * and to the keys once it has focus.
 */
@Composable
private fun OutlinePart(s: SuggestionsState, target: Target, number: String, title: String, moved: Boolean, handle: Modifier, under: @Composable () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val hot by source.collectIsHotAsState()
    val touch = LocalTouchFirst.current
    val renaming = s.asked(target.key("rename"))
    val comment = s.asked(target.key(BookSuggestions.COMMENT))
    val strike = s.asked(target.key(BookSuggestions.DELETE))
    val asking = comment.on || strike.on
    val retitle = s.doc.items.lastOrNull { it.kind == BookSuggestions.RETITLE && it.target == target && it.state == BookSuggestions.OPEN }
    val struck = s.doc.items.any { it.kind == BookSuggestions.DELETE && it.target == target && it.state == BookSuggestions.OPEN }
    val was = retitle?.title ?: title
    val draft = renaming.draft?.text ?: was
    Column(
        Modifier.fillMaxWidth().hoverable(source).focusable(interactionSource = source)
            .onPreviewKeyEvent { e ->
                if (e.type != KeyEventType.KeyDown || renaming.on || asking) false
                else when (e.key) {
                    Key.Enter -> { renaming.on = true; true }
                    Key.Delete, Key.Backspace -> { strike.on = true; true }
                    Key.C -> { comment.on = true; true }
                    else -> false
                }
            },
    ) {
        Row(Modifier.heightIn(min = 32.dp).padding(vertical = 4.dp), verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(number + if (moved) " ·" else "", handle.padding(top = 4.dp, bottom = 8.dp))
            if (renaming.on) {
                Field(draft, { renaming.write(SuggestionDraft(it.take(BookSuggestions.TITLE_MAX), was)) }, Modifier.weight(1f), placeholder = title, onSubmit = { if (s.retitle(target, title, draft)) renaming.on = false })
            } else {
                Title(title, struck = retitle != null || struck, Modifier.weight(1f, fill = false))
                if (retitle != null) Words("→ ${retitle.title}")
            }
        }
        if (renaming.on) {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Word("Keep") { if (s.retitle(target, title, draft)) renaming.on = false }
                Word("Cancel") { renaming.on = false }
            }
        } else {
            if (comment.on) Ask(comment, "Your comment") { s.add(BookSuggestions.COMMENT, target, it) }
            else if (strike.on) Ask(strike, "Why strike it out", empty = true) { s.add(BookSuggestions.DELETE, target, it) }
            Box(Modifier.height(24.dp)) {
                if ((hot || touch) && !asking) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Word("Rename") { renaming.on = true }
                    Word("Comment") { comment.on = true }
                    if (!struck) Word("Strike out") { strike.on = true }
                }
            }
        }
        // A retitle shows as its new title beside the old; its entry comes too once anyone has spoken on it (a decline, a question).
        s.on(target.id).filter { it.kind != BookSuggestions.RETITLE || it.thread.isNotEmpty() }.forEach { Entry(it, s) }
        under()
    }
}

/** A field for the person's words, with Cancel, which ends it, and Keep, which does once [onKeep] has them in the file. */
@Composable
private fun Ask(asked: SuggestionDrafts.Asked, placeholder: String, initial: String = "", empty: Boolean = false, onKeep: (String) -> Boolean) {
    var began by remember(asked) { mutableStateOf(initial) }
    val base = asked.draft?.base ?: began
    val text = asked.draft?.text ?: base
    val write = { words: String, from: String ->
        began = from
        asked.write(SuggestionDraft(words, from))
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Field(text, { write(it.take(BookSuggestions.TEXT_MAX), base) }, Modifier.fillMaxWidth(), placeholder = placeholder, imeAction = ImeAction.Default)
        if (base != initial) {
            Label("Saved elsewhere")
            Words(initial)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            if (base != initial) {
                Word("Use saved") { write(initial, initial) }
                Word("Keep draft") { write(text, initial) }
            } else Word("Keep", enabled = empty || text.isNotBlank()) { if (onKeep(text)) asked.on = false }
            Word("Cancel") { asked.on = false }
        }
    }
}

/**
 * Under a block, or beside it in the wide desk's margin: its open suggestions, then — as the pointer passes, always on touch —
 * Suggest a change (with a run of its words chosen, kept as the quote), Comment and Strike out.
 */
@Composable
internal fun BlockSuggestions(s: SuggestionsState, target: Target, block: Block, indent: Float) {
    val source = remember { MutableInteractionSource() }
    val hot by source.collectIsHotAsState()
    val touch = LocalTouchFirst.current
    val change = s.asked(target.key(BookSuggestions.CHANGE))
    val comment = s.asked(target.key(BookSuggestions.COMMENT))
    val strike = s.asked(target.key(BookSuggestions.DELETE))
    val mine = s.on(target.id)
    Column(Modifier.fillMaxWidth().hoverable(source).padding(start = indent.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        mine.forEach { Entry(it, s) }
        when {
            change.on -> Change(change, wordsOf(block)) { quote, text -> s.add(BookSuggestions.CHANGE, target, text, quote) }
            comment.on -> Ask(comment, "Your comment") { s.add(BookSuggestions.COMMENT, target, it) }
            strike.on -> Ask(strike, "Why strike it out", empty = true) { s.add(BookSuggestions.DELETE, target, it) }
            else -> Box(Modifier.height(24.dp)) {
                if (hot || touch || mine.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Word("Suggest a change") { change.on = true }
                    Word("Comment") { comment.on = true }
                    Word("Strike out") { strike.on = true }
                }
            }
        }
    }
}

/** Suggest a change: the block's words to choose a run of (the quote, kept with the block's id), and what should change. */
@Composable
private fun Change(asked: SuggestionDrafts.Asked, words: String, onKeep: (String, String) -> Boolean) {
    val c = Nu.colors
    var picked by remember(asked, words) {
        // The run chosen before, while the block still says what it did.
        val run = asked.draft?.takeIf { it.words == words }?.let { TextRange(it.from, it.to) }
        mutableStateOf(TextFieldValue(words, run ?: TextRange.Zero))
    }
    val text = asked.draft?.text.orEmpty()
    fun write(said: String, run: TextRange) = asked.write(SuggestionDraft(said, "", words, run.min, run.max))
    val quote = picked.selection.let { r -> if (r.collapsed) "" else words.substring(r.min.coerceAtMost(words.length), r.max.coerceAtMost(words.length)) }
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (words.isNotBlank()) {
            Label("Choose the words it is about (or none, for the whole block)", quiet = true)
            BasicTextField(
                picked, { v -> picked = v.copy(text = words); write(text, v.selection) }, Modifier.fillMaxWidth(), readOnly = true,
                textStyle = NuType.text(LocalNuFonts.current).copy(color = c.ink),
                cursorBrush = SolidColor(c.ink),
            )
            if (quote.isNotBlank()) Label("“${quote.take(140)}${if (quote.length > 140) "…" else ""}”")
        }
        Field(text, { write(it.take(BookSuggestions.TEXT_MAX), picked.selection) }, Modifier.fillMaxWidth(), placeholder = "What should change", imeAction = ImeAction.Default)
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Word("Keep", enabled = text.isNotBlank()) { if (onKeep(quote, text)) asked.on = false }
            Word("Cancel") { asked.on = false }
        }
    }
}

/**
 * One suggestion as it stands: its kind, its pass when not the one worked in, its state, how many comments and whose was last;
 * the person's words (a quote in quotation marks); its thread, the person's lines as "You" and the writer's signed with who
 * wrote them and the model; then Reply, Reopen, Withdraw, Edit or Take back, as its state allows.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Entry(sg: BookSuggestions.Suggestion, s: SuggestionsState, where: Boolean = false, detail: String = "") {
    val replying = s.asked("reply|${sg.id}")
    val reopening = s.asked("reopen|${sg.id}")
    val editing = s.asked("edit|${sg.id}")
    val seen = remember(sg.id) { BringIntoViewRequester() }
    LaunchedEffect(s.reveal, sg.id) {
        if (s.reveal == sg.id) {
            // Once it is laid out: the outline's scroll (the rail's, or the phone's drawer) brings it into view.
            withFrameNanos { }
            seen.bringIntoView()
            s.reveal = null
        }
    }
    Column(Modifier.fillMaxWidth().bringIntoViewRequester(seen).padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        val kind = when (sg.kind) {
            BookSuggestions.DELETE -> "Strike out"
            BookSuggestions.CHANGE -> "Change"
            BookSuggestions.COMMENT -> "Comment"
            BookSuggestions.RETITLE -> "Rename to “${sg.title}”"
            else -> "Move"
        }
        val state = when {
            sg.state == BookSuggestions.CLEARED -> "cleared"
            sg.state == BookSuggestions.WITHDRAWN -> "withdrawn"
            sg.declined -> "declined"
            else -> "open"
        }
        val talk = sg.thread.count { it.text.isNotBlank() }.takeIf { it > 0 }?.let { n ->
            val last = sg.last?.let { l -> if (l.writer) l.name.ifBlank { "the writer" } else "you" }
            " · $n comment${if (n == 1) "" else "s"}, last $last"
        }.orEmpty()
        val passName = s.doc.pass(sg.pass)?.name?.takeIf { sg.pass != s.pass || where }?.let { " · $it" }.orEmpty()
        Label("$kind$passName · $state$talk", quiet = true)
        if (detail.isNotBlank()) Words(detail)
        if (sg.was.isNotBlank() && sg.kind == BookSuggestions.CHANGE) Words("“${sg.was}”")
        if (editing.on) {
            Ask(editing, "Your words", sg.text) { s.edit(sg.id, it) }
        } else if (sg.text.isNotBlank()) Words(sg.text)
        sg.thread.forEach { e -> ThreadLine(e) }
        when {
            replying.on -> Ask(replying, "Your reply") { s.comment(sg.id, it) }
            reopening.on -> Ask(reopening, "What still needs doing (or nothing)", empty = true) { s.reopen(sg.id, it) }
            else -> Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Word("Reply") { replying.on = true }
                if (sg.state != BookSuggestions.OPEN || sg.declined) Word("Reopen") { reopening.on = true }
                if (sg.state == BookSuggestions.OPEN) {
                    if (sg.kind != BookSuggestions.MOVE && sg.kind != BookSuggestions.RETITLE && !sg.declined) Word("Edit") { editing.on = true }
                    if (sg.thread.none { it.writer }) Word("Take back") { s.remove(sg.id) } else Word("Withdraw") { s.withdraw(sg.id, "") }
                }
            }
        }
    }
}

/** One line of a thread: "You · time", or the writer as the code signed it — name, model, connection — and what it did. */
@Composable
private fun ThreadLine(e: BookSuggestions.Comment) {
    val who = if (e.writer) e.signed?.words.orEmpty().ifBlank { "The writer" } else "You"
    val what = when (e.kind) {
        BookSuggestions.DONE -> "done, the change is in the guide" + (e.changed.takeIf { it.isNotBlank() }?.let { " ($it)" } ?: "")
        BookSuggestions.DECLINED -> "declined"
        BookSuggestions.REOPENED -> "reopened it"
        BookSuggestions.WITHDREW -> "withdrew it"
        else -> null
    }
    Column(Modifier.padding(top = 4.dp)) {
        Label(listOfNotNull(who, clock(e.at), what).joinToString(" · "), quiet = true)
        if (e.text.isNotBlank()) Words(e.text)
    }
}

/** A move's wanted order in words: "Order wanted: 01 Lessons, 02 The deck on one page…", by the parts' titles now. */
private fun orderWords(order: List<String>, title: (String) -> String?): String =
    "Order wanted: " + order.mapIndexedNotNull { i, id -> title(id)?.let { "${(i + 1).toString().padStart(2, '0')} $it" } }.joinToString(", ")

/** Suggestions on parts a rewrite took out: they wait, never dropped, until answered or withdrawn. */
@Composable
internal fun OrphanSuggestions(book: GuideBook, s: SuggestionsState) {
    val lost = remember(book, s.doc) { s.doc.orphans(book).filter { it.state == BookSuggestions.OPEN } }
    if (lost.isEmpty()) return
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("Suggestions on parts rewritten")
        Words("The guide was rewritten and these parts are gone. Your suggestions stay until the writer answers them or you withdraw them.")
        lost.forEach { Entry(it, s, where = true) }
    }
}

/** A block's words to quote from: what the person reads in it, for the kinds that are words. */
internal fun wordsOf(b: Block): String = when (b) {
    is Block.Text -> b.text
    is Block.Lesson -> b.maxim
    is Block.Callout -> b.text
    is Block.Abstract -> b.text
    is Block.Claim -> listOf(b.claim, b.mechanism, b.evidence, b.consequence).filter { it.isNotBlank() }.joinToString("\n")
    is Block.Choice -> listOf(b.why, b.count).filter { it.isNotBlank() }.joinToString("\n")
    is Block.Term -> b.definition
    is Block.Caption -> b.text
    is Block.Note -> b.text
    is Block.Formula -> b.words
    else -> ""
}.replace("[[", "").replace("]]", "").replace("**", "")
