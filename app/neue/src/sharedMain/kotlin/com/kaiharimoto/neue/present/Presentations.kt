package com.kaiharimoto.neue.present

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.PresentIds
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.edit.EditHistory
import com.kaiharimoto.mastertool.core.present.edit.EditorEdits
import com.kaiharimoto.mastertool.core.present.edit.SlidePicks
import com.kaiharimoto.mastertool.core.present.edit.SlideZoom
import com.kaiharimoto.mastertool.core.present.stage.SlideCamera
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.play.Cursor
import com.kaiharimoto.neue.platform.FileToChange
import com.kaiharimoto.neue.platform.UnreadableFile
import com.kaiharimoto.neue.platform.decodePicture
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit

/** A presentation playing: where it is, and what the presenter has over the slides. */
class Playing(val show: CompiledShow, start: Cursor, val forObs: Boolean = false) {
    var cursor by mutableStateOf(start)

    /** The cursor before the last move, and when the move came, for the transition and the builds. */
    var from by mutableStateOf<Cursor?>(null)
    var since by mutableStateOf(0L)

    /** The whole deck over the slide, on demand (D). */
    var overview by mutableStateOf(false)
    var overviewSince by mutableStateOf(0L)

    /** Black or white over everything (B, W), or neither. */
    var blank by mutableStateOf<String?>(null)
    var laser by mutableStateOf(false)
    var pen by mutableStateOf(false)
    var notes by mutableStateOf(false)

    /** The pen's strokes on this slide, in canvas units. */
    var ink by mutableStateOf<List<List<Pair<Float, Float>>>>(emptyList())

    /**
     * Where the laser points, in canvas units, while the pointer is over the slide (1.1.13: on the presenter, so a
     * take records it; it was the stage's own).
     */
    var laserAt by mutableStateOf<androidx.compose.ui.geometry.Offset?>(null)

    /** What the audience sees, as a take records it. */
    fun view(): com.kaiharimoto.mastertool.core.present.record.PresenterView =
        com.kaiharimoto.mastertool.core.present.record.PresenterView(
            cursor = cursor,
            overview = overview,
            blank = blank,
            laser = if (laser) laserAt?.let { it.x to it.y } else null,
            ink = ink,
        )

    /** When the show began, for the presenter's clock; and each slide's time, for rehearsing. */
    val startedAt = System.nanoTime()
    var slideStartedAt = System.nanoTime()
    val timings = HashMap<String, Long>()

    /** Rehearsing: each slide's time is kept as the show goes, and offered back at the end. */
    var rehearse = false

    /** The last move went back: what arrives arrives with its builds done. */
    var backward by mutableStateOf(false)

    /** The frame clock, in the presenter's frame nanoseconds, set every frame while anything moves. */
    var now by mutableStateOf(0L)

    /** A move: the transition and the builds run from here. */
    fun moveTo(next: Cursor, back: Boolean = false) {
        if (next == cursor) return
        if (next.slide != cursor.slide) {
            show.slides.getOrNull(cursor.slide)?.let { s ->
                timings[s.id] = (timings[s.id] ?: 0L) + (System.nanoTime() - slideStartedAt) / 1_000_000
            }
            slideStartedAt = System.nanoTime()
            ink = emptyList()
        }
        from = cursor
        backward = back
        cursor = next
        since = now
    }

    /** How long since the last move, in ms, on the frame clock. */
    val ms: Long get() = ((now - since) / 1_000_000).coerceAtLeast(0)
}

/**
 * Present for the app's lifetime (1.0.70, `NEUE.md` §4o): the presentations in
 * `<data>/present/<id>.json`, their pictures in `<data>/present/media/`, the one open in
 * the editor with its undo, its selection and the slide in view, and a presentation
 * playing. One place, so the page, the presenter and (phase 2) Ai change the same thing.
 */
class Presentations(
    val dir: File,
    private val onSaved: () -> Unit = {},
    private val onFailure: (String) -> Unit = {},
    /** Where the folder is read. */
    private val reading: CoroutineDispatcher = Dispatchers.Default,
) {
    private val scope = Background.scope("Present", Dispatchers.Main)
    private val io = Mutex()

    val mediaDir: File get() = File(dir, "media")

    /** Work for the editor that waits on something (a picture pasted, a file read), on the holder's own scope. */
    fun launch(block: suspend () -> Unit) {
        scope.launch { block() }
    }

    internal fun launchTask(block: suspend () -> Unit): Job =
        scope.launch(start = kotlinx.coroutines.CoroutineStart.LAZY) { block() }

    internal var transfer: Job? = null
    internal var progress by mutableStateOf<String?>(null)
    internal var transferError by mutableStateOf<String?>(null)
    internal var cropping by mutableStateOf<String?>(null)
    internal var reviewing by mutableStateOf(false)
    internal var composingProfile by mutableStateOf(false)

    /** Every presentation, newest first. */
    var library by mutableStateOf<List<Presentation>>(emptyList())
        private set

    var loaded by mutableStateOf(false)
        private set

    /** The presentation in the editor, if one is open. */
    var open by mutableStateOf<Presentation?>(null)
        private set

    val history = EditHistory<Presentation>()

    /** Bumped on every edit, so Undo and Redo's state is read afresh. */
    var revision by mutableStateOf(0)
        private set

    private var slideIdState by mutableStateOf<String?>(null)

    /** The slide in view, by id. Another slide lets go of the camera picked on this one. */
    var slideId: String?
        get() = slideIdState
        set(value) {
            if (value != slideIdState) cameraPicked = false
            slideIdState = value
        }

    /** The elements selected on it. */
    var selection by mutableStateOf<Set<String>>(emptySet())

    /** Slides picked in the sorter alongside the one in view (Shift or Ctrl click). */
    var slidesPicked by mutableStateOf<Set<String>>(emptySet())

    /** The text element whose words are being edited in place. */
    var editingText by mutableStateOf<String?>(null)

    /** The editor's right panel tab. */
    var tab by mutableStateOf(PropsTab.SLIDE)

    /** A presentation playing, over everything. */
    var playing by mutableStateOf<Playing?>(null)

    /** The card picker, open, and what its cards are for. */
    var pickingCards by mutableStateOf<PickTarget?>(null)

    /** The words selected in the element being edited, so Bold and the rest act on them. */
    var textSelection by mutableStateOf(androidx.compose.ui.text.TextRange.Zero)

    /** What Copy last took: elements, or whole slides. In the app, and on the system clipboard as text. */
    var clipboard by mutableStateOf<List<Element>>(emptyList())
    var clipboardSlides by mutableStateOf<List<Slide>>(emptyList())

    /**
     * The slides on the other screen and the presenter view on this one (the desktop with two
     * screens): set by the presenter's menu, kept for the app's lifetime.
     */
    var audience by mutableStateOf(false)

    /** Whether the desktop found a second screen to show the slides on. Set by the window. */
    var screens by mutableStateOf(1)

    /** The takes recorded (1.1.13, `record/TakeLibrary`): this device's own, under `<data>/present/<id>/takes/`. */
    val takes = com.kaiharimoto.neue.present.record.TakeLibrary(dir)

    /** The slides in a window of their own, and slides drawn as pictures for Ai (1.1.x, `play/PresentOutput`). */
    val output = com.kaiharimoto.neue.present.play.PresentOutput()

    /** An export running: the slides drawn one by one and caught as pictures. */
    var exporting by mutableStateOf<ExportJob?>(null)

    /** The module dialog, open on a module's type. */
    var addingModule by mutableStateOf<String?>(null)

    /** Build with Ai's launcher, open (1.0.71). */
    var briefing by mutableStateOf(false)

    /** Restyle's dialog, open (1.0.72). */
    var restyling by mutableStateOf(false)

    /** The presentation as it was before a restyle began, for Undo restyle; null when there is none. */
    var restyleBefore by mutableStateOf<Presentation?>(null)

    /** The look set by hand from Style: one step of Undo. */
    fun applyTheme(id: String) {
        val o = open ?: return
        commit(o.copy(theme = id, themeOverride = null), "Style: ${com.kaiharimoto.mastertool.core.present.Themes.of(id).name}")
        seal()
    }

    /**
     * The look put back as it was before the restyle, as one step of Undo — only the look
     * ([EditorEdits.restoreLook]): slides added, words typed and notes written since all stay. Before
     * this it put back the whole slide list, and the work done after a restyle went with it.
     */
    fun undoRestyle() {
        val before = restyleBefore ?: return
        val o = open
        restyleBefore = null
        if (o == null || o.id != before.id) return
        commit(EditorEdits.restoreLook(o, before), "Undo restyle")
        seal()
    }

    // ---- the editor's view and modes (the editor's audit, track B) ---------------------

    /** How large the slide being made is drawn, and where (Ctrl wheel, a pinch, Ctrl Alt = and -). */
    var zoom by mutableStateOf(SlideZoom.FIT)

    /** The canvas's size in pixels, as it last laid out: the keys zoom round its middle. */
    var viewWidth = 0f
    var viewHeight = 0f

    /** Zoomed by [factor] round the middle of the canvas (the keys), or fitted again with [factor] null. */
    fun zoomBy(factor: Float?) {
        zoom = if (factor == null || viewWidth <= 0f) SlideZoom.FIT else zoom.zoomAround(factor, viewWidth / 2f, viewHeight / 2f, viewWidth, viewHeight)
    }

    /** The camera on the slide in view is selected: dragged, sized, or hidden with Delete. */
    var cameraPicked by mutableStateOf(false)

    /** The snapping guides while something is moved on the canvas, in slide units; none at rest. Held here so the studio can draw them. */
    var guides by mutableStateOf<List<com.kaiharimoto.mastertool.core.present.edit.Guide>>(emptyList())

    /** The box being dragged on the canvas to pick what it touches, in slide units; null at rest. */
    var marquee by mutableStateOf<com.kaiharimoto.mastertool.core.present.stage.Box?>(null)

    /** The sorter was the last thing pressed: Delete takes slides then, never otherwise. */
    var sorterFocused by mutableStateOf(false)

    /** A finger's switches over the canvas: a tap adds to the selection; a corner keeps the shape. */
    var selectSeveral by mutableStateOf(false)
    var keepShape by mutableStateOf(false)

    /** The selection was just duplicated from a menu: the next drag carries the copy (a finger's Alt drag). */
    var justDuplicated by mutableStateOf(false)

    /** The slide whose section heading is being named in the sorter. */
    var namingSection by mutableStateOf<String?>(null)

    /** The bar's ⋯ menu asked open from outside it (the studio's `--present-more`). */
    var moreTools by mutableStateOf(false)

    /** "Slides from groups" waiting on its confirmation: it replaces every deck slide. */
    var confirmFromGroups by mutableStateOf(false)

    /** The slides picked in the sorter, the one in view included, in the show's order. */
    val pickedSlides: List<String>
        get() {
            val p = open ?: return emptyList()
            val current = slide?.id ?: return emptyList()
            return SlidePicks(current, slidesPicked).all(p.slides.map { it.id })
        }

    /** The New dialog, open. */
    /** Only set when starting from the reader. Never substitute another open or unsaved deck. */
    var guideStart: String? = null
    var creating by mutableStateOf(false)

    /** A presentation waiting on the delete confirmation. */
    var confirmDelete by mutableStateOf<Presentation?>(null)

    /** The pictures decoded, by media file name. */
    private val bitmaps = SlidePictures()

    val slide: Slide? get() = open?.slide(slideId) ?: open?.slides?.firstOrNull()

    val slideIndex: Int get() = open?.let { p -> p.indexOf(slide?.id).coerceAtLeast(0) } ?: 0

    fun load() {
        scope.launch {
            readNow()?.let { library = it }
            loaded = true
        }
    }

    /** The folder read, with what became of it while it was being read, which the reading may not have seen (B649): [mine]. None where one begun later is here already. */
    private suspend fun readNow(): List<Presentation>? {
        val number = synchronized(deleted) {
            busy++
            ++readings
        }
        try {
            val all = withContext(reading) { readAll() }
            return synchronized(deleted) {
                if (number < taken) return null
                taken = number
                mine(all.filterNot { it.id in deleted }, number)
            }
        } finally {
            settled()
        }
    }

    /** Those deleted while the folder is read or one of them is being taken out of it: how many of both go on. */
    private val deleted = HashSet<String>()
    private var busy = 0

    /** The readings begun, each by its number, and the last of them that was taken. */
    private var readings = 0L
    private var taken = 0L

    /** Those written meanwhile, as they were written, by id, each with the last reading that may not have seen it. */
    private val since = HashMap<String, Pair<Long, Presentation>>()

    private fun settled() = synchronized(deleted) {
        if (--busy == 0) {
            deleted.clear()
            since.clear()
        }
    }

    /**
     * [read] with what this editor has not written yet in place of what the files say, and what it wrote while they were read: an
     * older copy left in the list would be opened from there, and its next edit written over the newer.
     */
    private fun mine(read: List<Presentation>, number: Long): List<Presentation> {
        val unwritten = listOfNotNull(pending) + owed.values.map { it.first }
        val just = since.values.filter { it.first >= number }.map { it.second }.filter { w -> unwritten.none { it.id == w.id } && read.none { it.id == w.id && it.updatedAt > w.updatedAt } }
        val own = unwritten + just
        return own + read.filterNot { r -> own.any { it.id == r.id } }
    }

    /** [p] is in its file, whose reading may have begun before. */
    private fun isWritten(p: Presentation) = synchronized(deleted) { if (busy > 0) since[p.id] = readings to p }

    /** The library read, if it has not been yet: Ai can ask before the page was ever opened. */
    suspend fun ensureLoaded() {
        if (loaded) return
        readNow()?.let { library = it }
        loaded = true
    }

    /** Read the folder again: after a sync or a restore brought presentations in. */
    fun reload() {
        scope.launch {
            val all = readNow() ?: return@launch
            // The JSON and its media can arrive on different syncs. Negative cache entries expire here.
            retryPictures()
            library = all
            val o = open
            if (o != null) {
                val fresh = all.firstOrNull { it.id == o.id }
                if (fresh != null && fresh.updatedAt > o.updatedAt && pending?.id != o.id && o.id !in owed) shows(fresh)
            }
            loaded = true
        }
    }

    /** [fresh], from another device, in the editor in place of the one there, whose steps of Undo are of what is no more. */
    private fun shows(fresh: Presentation) {
        history.clear()
        open = fresh
        revision++
        if (fresh.slide(slideId) == null) slideId = fresh.slides.firstOrNull()?.id
        selection = emptySet()
        editingText = null
    }

    /**
     * The file of [id] is about to hold [text], from another device: the list and the editor have it from now on, or an edit made before
     * the sync has ended would be written over it. False where an edit here is not written yet, and where
     * it is open and what came cannot be read.
     */
    internal fun cameElsewhere(id: String, text: String): Boolean {
        if (pending?.id == id || id in owed) return false
        val fresh = read(text, id) ?: return open?.id != id
        library = library.map { if (it.id == id) fresh else it }
        if (open?.id == id && open != fresh) shows(fresh)
        return true
    }

    /** [bytes], a backup's entry [name], as the presentation it is, where a restore put just them in its file; null where it is none of these. */
    internal fun isBack(name: String, bytes: ByteArray): Presentation? {
        val id = name.removePrefix("present/").removeSuffix(".json")
        if (name != "present/$id.json" || !PresentFiles.validId(id)) return null
        val there = runCatching { File(dir, "$id.json").readBytes() }.getOrNull() ?: return null
        return if (there.contentEquals(bytes)) read(bytes.decodeToString(), id) else null
    }

    /**
     * A restore put [back] in their files, and that is what they are from now on, whatever their time. An edit of the person's that the
     * disk had refused is let go of, or the next write would put it over what came back (B1337): it is the step Undo goes back to where
     * the presentation is open, and a copy beside it where it is not. What is said of that.
     */
    internal fun putBack(back: List<Presentation>): String = takenBack(back.filter(::isStill))

    /**
     * Whether [p] is still what its file holds. The file has a new turn then, so that an older write already on its way is passed over
     * and does not land on what came back (B1337). One that came first is an edit made since, and stays.
     */
    private fun isStill(p: Presentation): Boolean {
        val turn = ++seq
        return synchronized(fileLock) {
            val there = runCatching { File(dir, "${p.id}.json").readText() }.getOrNull()
            (there != null && read(there, p.id) == p).also { if (it) written[p.id] = turn }
        }
    }

    private fun takenBack(back: List<Presentation>): String {
        // All of them first: a copy that is saved writes whatever else still waits.
        val refused = back.associate { p ->
            val waiting = pending?.takeIf { it.id == p.id }
            if (waiting != null) {
                saveJob?.cancel()
                pending = null
            }
            p.id to (waiting ?: owed[p.id]?.first).also { owed.remove(p.id) }
        }
        unsaid()
        return back.joinToString("") { p -> putBack(p, refused[p.id]) }
    }

    private fun putBack(p: Presentation, refused: Presentation?): String {
        library = library.map { if (it.id == p.id) p else it }
        val o = open?.takeIf { it.id == p.id }
        if (o != null && o != p) {
            history.push(o, "Restore a backup")
            history.seal()
            open = p
            revision++
            if (p.slide(slideId) == null) slideId = p.slides.firstOrNull()?.id
            selection = emptySet()
            editingText = null
        }
        return when {
            refused == null -> ""
            o != null -> ". Your last change to “${refused.name}” had not been saved: Undo in Present brings it back"
            else -> ". Your last change to “${refused.name}” had not been saved, and is kept as “${duplicate(refused).name}”"
        }
    }

    private fun readAll(): List<Presentation> {
        val files = dir.listFiles { f -> f.isFile && f.extension == "json" }.orEmpty()
        val read = files.associateWith { f -> read(runCatching { f.readText() }.getOrNull(), f.nameWithoutExtension) }
        val not = read.filterValues { it == null }.keys.map { it.name }.sorted()
        synchronized(fileLock) { known += read.values.mapNotNull { it?.id } }
        if (not != unread) {
            unread = not
            if (not.isNotEmpty()) scope.launch { onFailure(unreadWords(not)) }
        }
        return read.values.filterNotNull().sortedByDescending { it.updatedAt }
    }

    /** The files of the folder that are no presentation to this version, as they were last said. */
    @Volatile private var unread = emptyList<String>()

    private fun unreadWords(files: List<String>) =
        (if (files.size == 1) "A presentation could not be read and is not in the list" else "${files.size} presentations could not be read and are not in the list") +
            ": ${files.joinToString(", ")} in ${dir.path}. Nothing is written over ${if (files.size == 1) "it" else "them"}. A newer version may have written ${if (files.size == 1) "it" else "them"}: " +
            "update Neue. If ${if (files.size == 1) "it is" else "they are"} damaged, put ${if (files.size == 1) "it" else "them"} back from a backup."

    private fun read(text: String?, id: String): Presentation? = PresentCodec.decode(text)?.takeIf { it.id == id }

    fun newId(): String = PresentIds.next("p")

    /** [p] added to the library and opened. */
    fun create(p: Presentation) {
        library = listOf(p) + library.filterNot { it.id == p.id }
        openIt(p)
        save(p, now = false)
    }

    fun openIt(p: Presentation) {
        composingProfile = false
        reviewing = false
        cropping = null
        open = p
        history.clear()
        slideId = p.slides.firstOrNull()?.id
        selection = emptySet()
        slidesPicked = emptySet()
        editingText = null
        cameraPicked = false
        sorterFocused = false
        namingSection = null
        zoom = SlideZoom.FIT
        revision++
    }

    fun close() {
        cropping = null
        flushNow()
        open = null
        selection = emptySet()
        editingText = null
        cameraPicked = false
    }

    /**
     * [next] made the open presentation, the one before it kept for Undo as [label]. Edits
     * sharing a [coalesce] key — one drag, one stretch of typing — are one step of Undo.
     */
    fun commit(next: Presentation, label: String, coalesce: String? = null) {
        val before = open ?: return
        if (next == before) return
        history.push(before, label, coalesce)
        put(next)
    }

    /** Ends a coalescing run: the drag let go. */
    fun seal() = history.seal()

    private fun put(next: Presentation) {
        // A Camera element (an older build's paste, Ai's add_element) becomes the slide's own camera.
        // Later than what it is made of, though that came from a device whose clock is ahead: the newer of the two is the one kept.
        val stamped = SlideCamera.fold(next).copy(updatedAt = maxOf(System.currentTimeMillis(), (open?.updatedAt ?: 0L) + 1))
        open = stamped
        library = listOf(stamped) + library.filterNot { it.id == stamped.id }
        if (slideId != null && stamped.slide(slideId) == null) slideId = stamped.slides.firstOrNull()?.id
        selection = selection.filter { id -> stamped.slide(slideId)?.element(id) != null }.toSet()
        revision++
        save(stamped)
    }

    fun undo() {
        val o = open ?: return
        history.undo(o)?.let(::put)
    }

    fun redo() {
        val o = open ?: return
        history.redo(o)?.let(::put)
    }

    val canUndo: Boolean get() = revision >= 0 && history.canUndo
    val canRedo: Boolean get() = revision >= 0 && history.canRedo

    // ---- the files ---------------------------------------------------------------

    private var saveJob: Job? = null
    private var pending by mutableStateOf<Presentation?>(null)
    private var pendingSeq = 0L

    /** The last edits of presentations left since whose save failed, each with its turn: tried again with every save that goes well. */
    private val owed = mutableStateMapOf<String, Pair<Presentation, Long>>()

    /** Each save's turn: a write never puts back an older one than the file already holds. */
    private var seq = 0L
    private val written = HashMap<String, Long>()

    /** Written a moment after the last edit, a drag's hundred moves one write. */
    private fun save(p: Presentation, now: Boolean = false) {
        val n = ++seq
        // Another presentation's write still waiting (a duplicate made from the library) goes now, not never.
        val other = pending?.takeIf { it.id != p.id }
        if (other != null) {
            val turn = pendingSeq
            flushNow()
            // It could not be written: kept beside this one, and tried again with it (B649).
            if (pending === other) owed[other.id] = other to turn
        }
        owed.remove(p.id)
        pending = p
        pendingSeq = n
        saveJob?.cancel()
        saveJob = scope.launch {
            if (!now) delay(400)
            write(p, n)
        }
    }

    /** The last edit written soon: the show starting. */
    fun flush() {
        val p = pending ?: return
        val n = pendingSeq
        saveJob?.cancel()
        scope.launch { write(p, n) }
    }

    var saveProblem by mutableStateOf<String?>(null)
        private set

    val saving: Boolean get() = pending != null || owed.isNotEmpty()

    /**
     * The last edit written now, on this thread, before this returns: the window closing, Ctrl Q, the
     * tablet put away (the editor's audit, B12). [flush] only launched a write the closing scope might
     * never run, and a note typed half a second before quitting was lost. A few kilobytes of JSON; the
     * write in flight, if any, finishes first under the same lock. Whether nothing is left to write.
     */
    fun flushNow(): Boolean {
        val p = pending ?: return payOwed().let { !saving }
        val n = pendingSeq
        saveJob?.cancel()
        try {
            writeFile(p, n)
            saved(p, n)
            payOwed()
        } catch (error: Exception) {
            failed(error)
        }
        return !saving
    }

    private fun saved(p: Presentation, n: Long) {
        if (pending === p && pendingSeq == n) {
            pending = null
            isWritten(p)
            unsaid()
            onSaved()
        }
    }

    /** The word of a save that failed goes with the last one there is: it stops every sync (B994). */
    private fun unsaid() {
        if (!saving) saveProblem = null
    }

    /** What failed before tried again, on this thread; one that fails again stays, and is not said twice. */
    private fun payOwed() {
        for ((id, last) in owed.toMap()) {
            val error = runCatching { writeFile(last.first, last.second) }.exceptionOrNull()
            if (error != null) {
                // The word may have been another's, since saved or deleted.
                if (pending == null) saveProblem = notSaved(error)
                continue
            }
            owed.remove(id)
            isWritten(last.first)
            unsaid()
            onSaved()
        }
    }

    private fun notSaved(error: Throwable) = "Presentation could not be saved. " + (error.message ?: "Check available space and try again.")

    private fun failed(error: Exception) {
        val message = notSaved(error)
        saveProblem = message
        onFailure(message)
    }

    private suspend fun write(p: Presentation, n: Long) = io.withLock {
        try {
            withContext(Dispatchers.IO) { writeFile(p, n) }
            saved(p, n)
            payOwed()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            if (pending === p && pendingSeq == n) failed(error)
        }
    }

    private val fileLock = Any()

    /** Those read or written since the app was opened: one of them another program holds for a moment is still this app's to write. */
    private val known = HashSet<String>()

    /** [UnreadableFile] where [file] is there and is no presentation to this version, which is never written over (B648). */
    private fun leaveUnread(file: File, id: String) {
        try {
            FileToChange.read(file, "present/${file.name}", { read(it, id) }, tries = 1)
        } catch (e: UnreadableFile) {
            if (!e.again || id !in known) throw e
        }
    }

    /** Only mark this revision written after replacement succeeds. A failed write leaves the old file intact. */
    private fun writeFile(p: Presentation, n: Long) {
        synchronized(fileLock) {
            if ((written[p.id] ?: -1L) < n) {
                require(PresentFiles.validId(p.id)) { "Invalid presentation identifier." }
                val file = File(dir, "${p.id}.json")
                leaveUnread(file, p.id)
                PresentFiles.replace(file, PresentCodec.encode(p).encodeToByteArray())
                written[p.id] = n
                known += p.id
            }
        }
    }

    fun delete(p: Presentation) {
        // A write still waiting for it would bring the file back.
        if (pending?.id == p.id) {
            saveJob?.cancel()
            pending = null
        }
        owed.remove(p.id)
        unsaid()
        library = library.filterNot { it.id == p.id }
        if (open?.id == p.id) open = null
        synchronized(deleted) {
            deleted += p.id
            since.remove(p.id)
            busy++
        }
        scope.launch {
            val removed = try {
                io.withLock {
                    withContext(Dispatchers.IO) {
                        val file = File(dir, "${p.id}.json")
                        PresentFiles.validId(p.id) && (!file.exists() || file.delete())
                    }
                }.also { if (!it) synchronized(deleted) { deleted -= p.id } }
            } finally {
                settled()
            }
            if (removed) onSaved() else {
                onFailure("Presentation could not be deleted. Check file permissions.")
                reload()
            }
        }
        // Its takes go with it: they are this device's, and nothing else reads them.
        takes.deleteAll(p.id)
    }

    /** A copy of [p] under a new id and name, put in the library. */
    fun duplicate(p: Presentation): Presentation {
        val copy = p.copy(id = newId(), name = "${p.name} (copy)", createdAt = System.currentTimeMillis(), updatedAt = System.currentTimeMillis())
        library = listOf(copy) + library
        save(copy, now = true)
        return copy
    }

    fun rename(name: String) {
        val o = open ?: return
        commit(o.copy(name = name.ifBlank { o.name }), "Rename", coalesce = "rename")
    }

    // ---- pictures ----------------------------------------------------------------

    /**
     * [bytes] kept as a picture of the presentation's: named by its content, so the same
     * picture added twice is one file, and a file once written never changes — which is what
     * lets sync carry it as it is.
     */
    suspend fun putMedia(bytes: ByteArray, extension: String): String = withContext(Dispatchers.IO) {
        val name = PresentFiles.mediaName(bytes, extension)
        val f = File(mediaDir, name)
        if (!PresentFiles.intact(mediaDir, name)) PresentFiles.replace(f, bytes)
        name
    }

    private val decoding = HashSet<String>()
    private val unavailable = HashSet<String>()
    private val decodingSlots = Semaphore(3)
    private var mediaRevision by mutableStateOf(0L)

    internal fun retryPictures() {
        unavailable.clear()
        mediaRevision++
    }

    /** The picture [name], decoded once and kept. A sync can retry files that arrived after the slides. */
    fun bitmap(name: String?): ImageBitmap? {
        if (name == null || !PresentFiles.validMedia(name)) return null
        bitmaps[name]?.let { return it }
        val version = mediaRevision
        if (name !in unavailable && decoding.add(name)) {
            scope.launch {
                try {
                    val image = withContext(Dispatchers.IO) {
                        decodingSlots.withPermit {
                            runCatching { decodePicture(File(mediaDir, name).readBytes()) }.getOrNull()
                        }
                    }
                    if (image != null) bitmaps[name] = image
                    else if (mediaRevision == version) unavailable += name
                    else mediaRevision++
                } finally {
                    decoding.remove(name)
                }
            }
        }
        return null
    }

    // ---- presenting ----------------------------------------------------------------

    /** A one-off OBS launch leaves the selected output for future shows untouched. */
    val inSlidesWindow: Boolean get() = playing?.forObs == true || output.slidesWindow

    /** Starts the open presentation from slide [from] (its index), or the first. */
    fun present(from: Int? = null, rehearse: Boolean = false, forObs: Boolean = false) {
        val p = open ?: return
        flush()
        val show = CompiledShow(p)
        val start = from?.let { show.at(it) }?.takeIf { p.slides.getOrNull(it.slide)?.hidden == false } ?: show.first ?: return
        playing = Playing(show, start, forObs).also { it.rehearse = rehearse }
    }

    fun next() {
        val pl = playing ?: return
        if (pl.blank != null) { pl.blank = null; return }
        if (pl.overview) { toggleOverview(); return }
        pl.show.next(pl.cursor)?.let { pl.moveTo(it) }
    }

    fun previous() {
        val pl = playing ?: return
        if (pl.blank != null) { pl.blank = null; return }
        if (pl.overview) { toggleOverview(); return }
        pl.show.previous(pl.cursor)?.let { pl.moveTo(it, back = true) }
    }

    fun first() { playing?.let { pl -> pl.show.first?.let { pl.moveTo(it, back = true) } } }

    fun last() { playing?.let { pl -> pl.show.last?.let { pl.moveTo(it) } } }

    fun goToSlide(index: Int) {
        val pl = playing ?: return
        val next = pl.show.at(index) ?: return
        if (pl.overview) toggleOverview()
        pl.moveTo(next, back = index < pl.cursor.slide)
    }

    fun toggleOverview() {
        val pl = playing ?: return
        if (pl.show.presentation.deck == null) return
        pl.overview = !pl.overview
        pl.overviewSince = pl.now
    }

    fun blank(kind: String) { playing?.let { it.blank = if (it.blank == kind) null else kind } }

    fun toggleLaser() { playing?.let { it.laser = !it.laser; if (it.laser) it.pen = false } }

    fun togglePen() { playing?.let { it.pen = !it.pen; if (it.pen) it.laser = false } }

    fun clearInk() { playing?.let { it.ink = emptyList() } }

    fun toggleNotes() { playing?.let { it.notes = !it.notes } }

    /** The show ended: a rehearsal's times written onto its slides, the slide it ended on put in view. */
    fun stop() {
        val pl = playing ?: return
        playing = null
        val p = open ?: return
        slideId = p.slides.getOrNull(pl.cursor.slide)?.id ?: slideId
        if (pl.rehearse) {
            pl.show.slides.getOrNull(pl.cursor.slide)?.let { s ->
                pl.timings[s.id] = (pl.timings[s.id] ?: 0L) + (System.nanoTime() - pl.slideStartedAt) / 1_000_000
            }
            if (pl.timings.isNotEmpty()) {
                commit(p.copy(slides = p.slides.map { s -> pl.timings[s.id]?.let { s.copy(durationMs = it) } ?: s }), "Rehearsed timings")
            }
        }
    }

    /** The element ids of the slide in view that a click on [id] selects: its whole group. */
    fun groupOf(id: String): Set<String> {
        val s = slide ?: return setOf(id)
        val g = s.element(id)?.group ?: return setOf(id)
        return s.elements.filter { it.group == g }.map(Element::id).toSet()
    }
}

/** What the card picker's cards go into. */
enum class PickTarget { NEW, NEW_ROW, REPLACE, FOCUS }

/** The editor's right panel. */
enum class PropsTab(val title: String) {
    SLIDE("Slide"),
    ELEMENT("Item"),
    ANIMATE("Builds"),
    DECK("Deck"),
    THEME("Theme"),
}
