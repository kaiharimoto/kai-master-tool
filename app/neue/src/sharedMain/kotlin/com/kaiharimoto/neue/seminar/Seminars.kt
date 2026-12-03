package com.kaiharimoto.neue.seminar

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarAudio
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarDuelWatch
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarListening
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecorder
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecovery
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.present.record.WavReader
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.voiceModel
import com.kaiharimoto.neue.platform.Capture
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.LiveMic
import com.kaiharimoto.neue.platform.Mic
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.SeminarSpeech
import com.kaiharimoto.neue.platform.Voice
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.time.Instant
import java.time.ZoneId

/**
 * Seminars (kai, 2026-12: "record a seminar within the program that would log every action and what I say as text"): the one
 * being recorded on this computer. It owns the microphone while it records ([Mic.SEMINAR]: Ai's voice and the duel's
 * push-to-talk step aside), writes the sound raw at the microphone's own rate beside the seminar (`seminar-audio/`, this device
 * only) and keeps it at 16 kHz once it stops, and stamps what the person does — pages, deck edits, cards opened and selected,
 * groups, the duel's deals, hands, moves and notes — on the seminar's own clock, which a pause stops. While it records the timeline
 * is written every [SAVE_MS] to a working copy beside the sound (this device only), and to the synced file
 * (`ai/seminars/<deck>/<id>.json`, synced and backed up) only on pause, stop and close, so sync stays quiet; a working copy left
 * behind is a seminar the app closed on, recovered whole the next time ([recover]).
 *
 * The desk alone records (kai's first decision): on a phone or tablet [canRecord] is false and nothing here opens a microphone.
 */
class Seminars(private val h: NeueHolders) {
    private val scope = Background.scope("seminars", Dispatchers.Main)
    private val files = AiFiles(File(Platform.dataDir, "ai"))
    private val dataDir: File get() = Platform.dataDir

    init {
        // A seminar the app closed on is recovered: its timeline kept whole, its sound kept at 16 kHz.
        if (canRecord) scope.launch { withContext(Dispatchers.IO) { recover() } }
    }

    /** The seminar being recorded, or null. */
    var recorder by mutableStateOf<SeminarRecorder?>(null)
        private set

    /** Paused now (the clock stopped); read by the bar. */
    var paused by mutableStateOf(false)
        private set

    /** The microphone's trouble, in words, once there is some: the seminar goes on without its sound and says so. */
    var soundTrouble by mutableStateOf<String?>(null)
        private set

    /** The start dialog, open. */
    var asking by mutableStateOf(false)

    private var mic: LiveMic? = null
    private var micHold: Job? = null
    private var hooks: Job? = null
    private var deck = ""

    /** The duel the seminar is watching, as last seen: kept when another is dealt and when it stops. */
    private var watched: DuelGame? = null

    val recording: Boolean get() = recorder != null

    /** The seminar's clock, for the bar. */
    val elapsed: Long get() = recorder?.elapsed ?: 0L

    /** Whether this device records seminars: the desk alone. */
    val canRecord: Boolean get() = Platform.os != DesktopOs.ANDROID

    /** Begin: the deck in the builder is the seminar's; the microphone is taken; every hook starts listening. */
    fun start() {
        if (!canRecord || recording) return
        asking = false
        val b = h.builder
        val now = System.currentTimeMillis()
        deck = b.deckId.orEmpty()
        var id = SeminarPaths.id(now)
        var salt = 0
        while (files.file(SeminarPaths.path(deck, id)).exists()) id = SeminarPaths.id(now, ++salt)
        val print = runCatching { Ledger.fingerprint(b.deck, b.index::byId) }.getOrDefault("")
        val r = SeminarRecorder(id, deck, b.deckName, print, { System.currentTimeMillis() })
        r.start()
        recorder = r
        paused = false
        soundTrouble = null
        // The microphone is the seminar's until it stops: whoever listened is stopped and told.
        micHold = Mic.listen(scope, Mic.SEMINAR) { awaitCancellation() }
        scope.launch {
            val raw = SeminarAudio.rawOf(File(dataDir, SeminarPaths.audio(deck, id)))
            val m = withContext(Dispatchers.IO) {
                raw.parentFile?.mkdirs()
                Capture.openMic(h.neue.prefs.record.microphone)
            }
            if (recorder !== r) { m?.close(); return@launch }
            if (m == null) {
                soundTrouble = "No microphone could be opened: the seminar records what you do without your voice."
                return@launch
            }
            mic = m
            val from = r.elapsed
            if (!withContext(Dispatchers.IO) { m.startRecording(raw) { r.paused } }) {
                soundTrouble = "The sound's file could not be written: the seminar goes on without your voice."
            } else {
                r.soundFrom = from
            }
        }
        hooks = scope.launch { listen(r) }
        scope.launch {
            while (recorder === r) {
                delay(SAVE_MS)
                if (recorder === r) saveWorking(r.finish())
            }
        }
        DiagnosticLog.event("A seminar began ($id)")
    }

    fun pause() {
        val r = recorder ?: return
        r.pause()
        paused = r.paused
        save(r.finish())
    }

    fun resume() {
        val r = recorder ?: return
        r.resume()
        paused = r.paused
    }

    /** A moment the person marked: "this matters". */
    fun mark() {
        val r = recorder ?: return
        if (r.paused) return
        r.mark()
        h.neue.note = Note("Marked at ${clock(r.elapsed)}")
    }

    /** Stop: the hooks let go, the microphone too; the timeline written whole and the sound kept at 16 kHz. */
    fun stop() {
        val r = recorder ?: return
        val seminar = r.finish()
        recorder = null
        paused = false
        hooks?.cancel()
        hooks = null
        watched?.let { keepDuel(r, it) }
        watched = null
        val m = mic
        mic = null
        micHold?.cancel()
        micHold = null
        save(seminar)
        val deckNow = deck
        runCatching { File(dataDir, SeminarPaths.working(deckNow, seminar.id)).delete() }
        scope.launch {
            withContext(Dispatchers.IO) {
                m?.stopRecording()
                m?.close()
                val kept = File(dataDir, SeminarPaths.audio(deckNow, seminar.id))
                val raw = SeminarAudio.rawOf(kept)
                if (raw.isFile && !SeminarAudio.to16k(raw, kept)) DiagnosticLog.event("A seminar's sound could not be converted (${seminar.id})")
            }
            h.neue.note = Note("Seminar kept: ${clock(seminar.durationMs)}")
            // Written out at once when the speech model is here; else when the person asks (the list's Transcribe).
            if (SeminarSpeech.canTranscribe && !Voice.needsModel(h.ai.voiceModel)) transcribe(seminar.deck, seminar.id)
        }
        DiagnosticLog.event("A seminar ended (${seminar.id}, ${seminar.events.size} events)")
    }

    /** A seminar being written out: which, and how far into its sound. */
    data class Listening(val deck: String, val id: String, val doneMs: Long, val totalMs: Long)

    /** The transcription running now, or null. */
    var listening by mutableStateOf<Listening?>(null)
        private set

    private var listenJob: Job? = null

    /**
     * [id]'s sound written out by Whisper on this computer, each segment on the seminar's clock (slice 3): window by window,
     * cut between words ([SeminarListening.cut]), saved after each, so a stop — the person's, or the app closing — goes on from
     * where it was ([Transcription.upToMs]). Off the frame thread; one at a time.
     */
    fun transcribe(deck: String, id: String, again: Boolean = false) {
        if (!SeminarSpeech.canTranscribe || listenJob?.isActive == true) return
        val model = h.ai.voiceModel
        if (Voice.needsModel(model)) {
            h.neue.note = Note("To write a seminar out, download the voice model first (Settings › Voice)")
            return
        }
        listenJob = scope.launch {
            try {
                    listen(deck, id, model, again)
            } finally {
                listening = null
                refreshSoon()
            }
        }
    }

    /** The transcription stopped; what it read is kept, and it goes on from there next time. */
    fun stopTranscribing() {
        listenJob?.cancel()
    }

    private suspend fun listen(deck: String, id: String, model: VoiceModel, again: Boolean) = withContext(Dispatchers.Default) {
        val path = SeminarPaths.path(deck, id)
        var s = SeminarCodec.read(files.read(path)) ?: return@withContext
        // Again, from the start (another model, another language): what was written out goes only as the new is written.
        if (again) s = s.copy(speech = emptyList(), transcription = Transcription())
        val kept = File(dataDir, SeminarPaths.audio(deck, id))
        val raw = SeminarAudio.rawOf(kept)
        // A raw recording a crash left behind is kept at 16 kHz first.
        if (raw.isFile && recorder?.id != id) SeminarAudio.to16k(raw, kept)
        val reader = (if (kept.isFile) WavReader.open(kept) else null)?.takeIf { it.rate == SeminarListening.RATE && it.channels == 1 }
        if (reader == null) {
            h.neue.note = Note("No sound is kept for this seminar")
            return@withContext
        }
        val language = h.neue.prefs.ai.seminar.language
        val hints = hints(s, deckOf(s.deck))
        reader.use { rd ->
            val rate = SeminarListening.RATE.toLong()
            val total = rd.framesLeft * 1000 / rate
            var at = s.transcription.upToMs.coerceIn(0L, total)
            // Skip what was read before, a second at a time.
            var given = 0L
            val skipTo = at * rate / 1000
            while (given < skipTo) { given = minOf(skipTo, given + rate); rd.take(given) }
            val buf = FloatArray(((SeminarListening.MAX_MS + 4_000) * rate / 1000).toInt())
            var size = 0
            var speech = s.speech
            var unsaved = 0
            listening = Listening(deck, id, at, total)
            try {
            while (true) {
                ensureActive()
                // The microphone in use (the duel's push-to-talk, Ai's voice) shares Whisper: it goes first.
                while (Mic.owner != null && Mic.owner != Mic.SEMINAR) delay(YIELD_MS)
                val n = minOf((buf.size - size).toLong(), rd.framesLeft)
                if (n > 0) {
                    given += n
                    val got = rd.take(given)
                    for (k in got.indices) buf[size + k] = got[k] / 32768f
                    size += got.size
                }
                if (size == 0) break
                val levels = SeminarListening.levels(buf, size)
                val frames = SeminarListening.cut(levels, ended = rd.framesLeft == 0L)
                val cut = minOf(frames.toLong() * rate * SeminarListening.FRAME_MS / 1000, size.toLong()).toInt()
                val end = at + cut * 1000L / rate
                if (SeminarListening.heard(levels.copyOfRange(0, minOf(frames, levels.size)))) {
                    val segs = SeminarSpeech.segments(model, buf.copyOf(cut), hints, language)
                    speech = SeminarListening.merge(speech, s.soundFrom + at, SeminarListening.place(s.soundFrom + at, s.soundFrom + end, segs))
                }
                buf.copyInto(buf, 0, cut, size)
                size -= cut
                at = end
                val state = if (size == 0 && rd.framesLeft == 0L) Transcription.DONE else Transcription.PARTIAL
                s = s.copy(speech = speech, transcription = Transcription(state, at, model.id, language, System.currentTimeMillis()))
                // The synced file every few windows and at the end, not every window: each write is a whole file to sync.
                if (++unsaved >= SAVE_WINDOWS || state == Transcription.DONE) {
                    // Deleted while it was being written out (the seminar, or its deck): it is not written back.
                    if (!saveIfKept(s)) return@withContext
                    unsaved = 0
                }
                listening = Listening(deck, id, at, total)
            }
            } finally {
                // Stopped (the person, or the app closing): what was read is kept, and it goes on from there.
                if (unsaved > 0) saveIfKept(s)
            }
        }
        if (s.transcription.state == Transcription.DONE && !h.neue.prefs.ai.seminar.keepAudio) {
            // Settings › Assistant › Seminars: the sound goes once it is written out.
            kept.delete()
            raw.delete()
        }
        h.neue.note = Note("Seminar written out: ${s.speech.size} lines")
        refreshSoon()
    }

    /** The seminar's own deck: the builder's while it is open there, else the library's (the review: never another deck's). */
    private suspend fun deckOf(deck: String): Deck? =
        if (deck.isNotBlank() && deck == h.builder.deckId) h.builder.deck else if (deck.isBlank()) null else h.deps.deckRepository.byId(deck)?.entry?.deck

    /** What Whisper is told to expect: the seminar's deck's card names, so they are heard as cards. */
    private fun hints(s: Seminar, d: Deck?): String {
        val names = d?.let { (it.main + it.extra + it.side).distinct().mapNotNull { id -> h.builder.index.byId(id)?.name } }.orEmpty()
        val lead = "A Yu-Gi-Oh! deck seminar" + (if (s.deckName.isNotBlank()) " about ${s.deckName}" else "") + "."
        return (lead + " " + names.joinToString(", ")).take(HINTS)
    }

    // ---- the list ---------------------------------------------------------------

    /** A kept seminar as the list shows it: the seminar, its sound's size on this device (0 none), its duels kept here. */
    data class Entry(val seminar: Seminar, val soundBytes: Long, val duels: List<String>)

    /** The list, open. */
    var listOpen by mutableStateOf(false)

    /** The seminar open in the viewer, or null. */
    var reading by mutableStateOf<Seminar?>(null)

    /** Every kept seminar, newest first; read off the frame thread by [refresh]. */
    var entries by mutableStateOf<List<Entry>>(emptyList())
        private set

    /** The list read again from disk. */
    fun refresh() {
        scope.launch {
            entries = withContext(Dispatchers.IO) { readAll() }
            reading = reading?.let { r -> entries.firstOrNull { it.seminar.id == r.id && it.seminar.deck == r.deck }?.seminar ?: r }
        }
    }

    private fun refreshSoon() {
        if (listOpen) refresh()
    }

    internal fun readAll(): List<Entry> {
        val root = files.file(SeminarPaths.FOLDER)
        return root.listFiles().orEmpty().filter { it.isDirectory }.flatMap { dir ->
            dir.listFiles().orEmpty().filter { it.name.endsWith(".json") && !it.name.startsWith(".") }.mapNotNull { f ->
                val s = runCatching { SeminarCodec.read(f.readText()) }.getOrNull() ?: return@mapNotNull null
                val sound = File(dataDir, SeminarPaths.audio(s.deck, s.id))
                val raw = SeminarAudio.rawOf(sound)
                val duels = File(dataDir, SeminarPaths.duelsDir(s.deck, s.id)).list()?.filter { it.endsWith(".json") }?.map { it.removeSuffix(".json") }.orEmpty()
                Entry(s, (if (sound.isFile) sound.length() else 0L) + (if (raw.isFile) raw.length() else 0L), duels)
            }
        }.sortedByDescending { it.seminar.startedAt }
    }

    /**
     * [s] deleted: its sound, its working copy and its duels on this device, and — unless [soundOnly] — its text too (which
     * every device then lets go of through sync). Never the one recording.
     */
    fun delete(s: Seminar, soundOnly: Boolean) {
        if (recorder?.id == s.id) return
        if (!soundOnly) forget(s.deck, s.id)
        val running = listenJob?.takeIf { listening?.id == s.id }
        running?.cancel()
        scope.launch {
            running?.join()
            withContext(Dispatchers.IO) { deleteFiles(s, soundOnly) }
            if (!soundOnly && reading?.id == s.id) reading = null
            h.neue.note = Note(if (soundOnly) "The seminar's sound is deleted; its text is kept" else "Seminar deleted")
            refresh()
        }
    }

    /** Seminars deleted this run ("deck/id"), and decks ("deck/"): a transcription never writes one back. */
    private val gone = HashSet<String>()

    /** [id] of [deck] (every seminar of it, when [id] is null) is deleted: nothing writes it again. */
    internal fun forget(deck: String, id: String? = null) {
        synchronized(gone) { gone += if (id == null) "$deck/" else "$deck/$id" }
    }

    /** A deck deleted (`AiState.forgetDeckLearning`): its seminars forgotten and a transcription of one stopped. */
    fun forgetDeck(deck: String) {
        forget(deck)
        if (listening?.deck == deck) listenJob?.cancel()
    }

    /** [s] written to the synced file, unless it (or its deck) was deleted meanwhile; false then. */
    internal fun saveIfKept(s: Seminar): Boolean = synchronized(gone) {
        if ("${s.deck}/" in gone || "${s.deck}/${s.id}" in gone || !files.file(SeminarPaths.path(s.deck, s.id)).exists()) return false
        save(s)
        true
    }

    /** What [delete] removes, at once: the sound and its raw copy, the working copy; and the duels and the text unless [soundOnly]. */
    internal fun deleteFiles(s: Seminar, soundOnly: Boolean) {
        val sound = File(dataDir, SeminarPaths.audio(s.deck, s.id))
        sound.delete()
        SeminarAudio.rawOf(sound).delete()
        File(dataDir, SeminarPaths.working(s.deck, s.id)).delete()
        if (!soundOnly) {
            File(dataDir, SeminarPaths.duelsDir(s.deck, s.id)).deleteRecursively()
            files.delete(SeminarPaths.path(s.deck, s.id))
        }
    }

    /** A duel [s] played, opened on the Duel page as a replay that is not saved (Keep puts it in the library). */
    fun openDuel(s: Seminar, duelId: String) {
        scope.launch {
            val record = withContext(Dispatchers.IO) {
                File(dataDir, SeminarPaths.duel(s.deck, s.id, duelId)).takeIf { it.isFile }?.readText()?.let(DuelCodec::decode)
            }
            if (record == null) {
                h.neue.note = Note("That duel is not kept on this computer")
                return@launch
            }
            h.duel.openGame("Seminar · ${s.deckName.ifBlank { "a deck" }}", DuelGame.of(record))
            listOpen = false
            reading = null
            h.neue.go(Page.DUEL)
        }
    }

    /** The duel [g] kept beside [r]'s sound: its whole log, this device's only (it holds the seed and every hidden card). */
    private fun keepDuel(r: SeminarRecorder, g: DuelGame, now: Boolean = false) {
        if (g.played.size <= g.floor) return
        val f = File(dataDir, SeminarPaths.duel(r.deckId, r.id, g.header.id.ifBlank { "duel" }))
        val text = DuelCodec.encode(g.record(name = "Seminar", saved = System.currentTimeMillis()))
        // The app closing writes it here and now: the scope is going away (the review of slice 4).
        if (now) writeWhole(f, text) else scope.launch(Dispatchers.IO) { writeWhole(f, text) }
    }

    /** [text] put in [f] whole or not at all — a temporary file renamed over it — so a crash never leaves half a log. */
    internal fun writeWhole(f: File, text: String) {
        runCatching {
            f.parentFile?.mkdirs()
            val temp = File(f.parentFile, "." + f.name + ".tmp")
            temp.writeText(text)
            if (!temp.renameTo(f)) { f.delete(); temp.renameTo(f) }
        }.onFailure { DiagnosticLog.event("A seminar's file could not be written (${f.name}): ${it.message}") }
    }

    /** The app closing: what is recorded written now; the raw sound is converted when the seminar is next opened. */
    fun flushNow() {
        val r = recorder ?: return
        runCatching { mic?.stopRecording() }
        val s = r.finish()
        // The duel on the table kept too, here and now.
        watched?.let { keepDuel(r, it, now = true) }
        // Both: the synced file as it stands, and the working copy that says, next time, that the app closed on it.
        saveWorking(s)
        save(s)
    }

    /** The working copy, device-only, beside the sound. */
    private fun saveWorking(s: Seminar) = writeWhole(File(dataDir, SeminarPaths.working(s.deck, s.id)), SeminarCodec.write(s))

    /**
     * Seminars the app closed on: each working copy left under `seminar-audio/` set against its synced file
     * ([SeminarRecovery.promote]), written, its raw sound kept at 16 kHz, the working copy gone. Never the one recording now.
     */
    internal fun recover() {
        val root = File(dataDir, SeminarPaths.AUDIO)
        root.listFiles().orEmpty().filter { it.isDirectory }.forEach { dir ->
            dir.listFiles().orEmpty().filter { it.name.endsWith(SeminarPaths.WORKING) }.forEach { f ->
                runCatching {
                    val working = SeminarCodec.read(f.readText())
                    if (working == null) { f.delete(); return@runCatching }
                    if (recorder?.id == working.id) return@runCatching
                    val synced = SeminarCodec.read(files.read(SeminarPaths.path(working.deck, working.id)))
                    save(SeminarRecovery.promote(working, synced))
                    val kept = File(dataDir, SeminarPaths.audio(working.deck, working.id))
                    val raw = SeminarAudio.rawOf(kept)
                    if (raw.isFile) SeminarAudio.to16k(raw, kept)
                    f.delete()
                    DiagnosticLog.event("A seminar the app closed on was kept (${working.id}, ${working.durationMs} ms)")
                }.onFailure { DiagnosticLog.event("A seminar could not be recovered (${f.name}): ${it.message}") }
            }
        }
    }

    private fun save(s: Seminar) {
        runCatching { files.write(SeminarPaths.path(s.deck, s.id), SeminarCodec.write(s)) }
            .onFailure { DiagnosticLog.event("A seminar could not be written: ${it.message}") }
    }

    /** Every hook, on the frame thread, as the person's state changes. */
    private suspend fun listen(r: SeminarRecorder) = coroutineScope {
        val neue = h.neue
        val b = h.builder
        fun name(id: CardId): String? = b.index.byId(id)?.name
        launch {
            snapshotFlow { neue.page }.distinctUntilChanged().drop(1).collect { r.page(it.title) }
        }
        launch {
            var last: Pair<String?, Deck> = b.deckId to b.deck
            snapshotFlow { b.deckId to b.deck }.distinctUntilChanged().collect { now ->
                val before = last
                last = now
                when {
                    now.first != before.first -> r.add(SeminarEvent.DECK_OPENED, "Opened the deck ${b.deckName}", mapOf(SeminarEvent.WHERE to (now.first ?: "")))
                    now.second != before.second -> r.deck(before.second, now.second, ::name)
                }
            }
        }
        launch {
            snapshotFlow { neue.viewing?.card }.distinctUntilChanged { a, b2 -> a?.id == b2?.id }.drop(1).collect { c ->
                if (c != null) r.add(SeminarEvent.CARD_OPENED, "Opened ${c.name}", mapOf(SeminarEvent.CARD to c.id.value.toString()))
            }
        }
        launch {
            snapshotFlow { neue.selection?.card }.distinctUntilChanged { a, b2 -> a?.id == b2?.id }.drop(1).collect { c ->
                if (c != null) r.add(SeminarEvent.CARD_SELECTED, "Selected ${c.name}", mapOf(SeminarEvent.CARD to c.id.value.toString()))
            }
        }
        launch {
            var last = b.groups
            snapshotFlow { b.groups }.distinctUntilChanged().collect { now ->
                val before = last
                last = now
                if (now != before && b.deckId == deck) groupWords(before, now)?.let { r.add(SeminarEvent.GROUPS, it) }
            }
        }
        launch {
            val watch = SeminarDuelWatch { h.duel.bottom }
            var adopted = false
            snapshotFlow { if (neue.page == Page.DUEL || h.duelStarted) h.duel.game else null }.collect { g ->
                if (g == null) return@collect
                // A new deal: the duel before it is kept beside the seminar's sound, so it opens again as a replay.
                watched?.takeIf { it.header.id != g.header.id }?.let { keepDuel(r, it) }
                watched = g
                val said = if (!adopted) watch.adopt(g, h.duel.catalog) else watch.read(g, h.duel.catalog)
                adopted = true
                said.forEach { r.add(it.kind, it.words, it.refs) }
            }
        }
    }

    companion object {
        /** What Whisper is told to expect, at most (its prompt is a few hundred tokens). */
        const val HINTS = 600

        /** How long a transcription waits between windows while someone else holds the microphone. */
        const val YIELD_MS = 500L

        /** A transcription writes the synced file after this many windows (a few minutes of sound), and at its end. */
        const val SAVE_WINDOWS = 8

        /** How often the timeline is written while it records. */
        const val SAVE_MS = 20_000L

        /** The day a seminar began, as the list says it. */
        fun day(at: Long): String = if (at <= 0L) "" else
            Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate().toString()

        /** Where a seminar stands, in words: written out or not, its sound here or not, cut short by the app closing. */
        fun state(s: Seminar, sound: Boolean): String {
            val t = s.transcription
            val written = when (t.state) {
                Transcription.DONE -> "written out, ${s.speech.size} lines"
                Transcription.PARTIAL -> "written out to ${clock(t.upToMs)}"
                else -> "not written out"
            }
            val soundWords = if (sound) "its sound on this computer" else "no sound here"
            val cut = if (SeminarRecovery.interrupted(s)) " · the app closed during it" else ""
            return "${s.events.size} things done · ${written.replaceFirstChar { it.uppercase() }} · $soundWords$cut"
        }

        fun clock(ms: Long): String {
            val s = ms / 1000
            return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
        }

        /** What changed in the groups, in a line; null when nothing a person would name did. */
        fun groupWords(before: DeckGroups, after: DeckGroups): String? {
            val b = before.groups.associateBy { it.id }
            val a = after.groups.associateBy { it.id }
            val added = a.keys - b.keys
            val gone = b.keys - a.keys
            val renamed = a.keys.intersect(b.keys).filter { a[it]!!.name != b[it]!!.name }
            val parts = ArrayList<String>()
            added.forEach { parts += "added the group ${a[it]!!.name}" }
            gone.forEach { parts += "removed the group ${b[it]!!.name}" }
            renamed.forEach { parts += "renamed ${b[it]!!.name} to ${a[it]!!.name}" }
            val moved = (before.assignments.keys + after.assignments.keys).count { before.assignments[it] != after.assignments[it] }
            if (moved > 0) parts += if (moved == 1) "regrouped a card" else "regrouped $moved cards"
            return parts.takeIf { it.isNotEmpty() }?.joinToString("; ")?.replaceFirstChar { it.uppercase() }
        }
    }
}
