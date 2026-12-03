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
    fun transcribe(deck: String, id: String) {
        if (!SeminarSpeech.canTranscribe || listenJob?.isActive == true) return
        val model = h.ai.voiceModel
        if (Voice.needsModel(model)) {
            h.neue.note = Note("To write a seminar out, download the voice model first (Settings › Voice)")
            return
        }
        listenJob = scope.launch {
            try {
                    listen(deck, id, model)
            } finally {
                listening = null
            }
        }
    }

    /** The transcription stopped; what it read is kept, and it goes on from there next time. */
    fun stopTranscribing() {
        listenJob?.cancel()
    }

    private suspend fun listen(deck: String, id: String, model: VoiceModel) = withContext(Dispatchers.Default) {
        val path = SeminarPaths.path(deck, id)
        var s = SeminarCodec.read(files.read(path)) ?: return@withContext
        val kept = File(dataDir, SeminarPaths.audio(deck, id))
        val raw = SeminarAudio.rawOf(kept)
        // A raw recording a crash left behind is kept at 16 kHz first.
        if (raw.isFile && recorder?.id != id) SeminarAudio.to16k(raw, kept)
        val reader = (if (kept.isFile) WavReader.open(kept) else null)?.takeIf { it.rate == SeminarListening.RATE && it.channels == 1 }
        if (reader == null) {
            h.neue.note = Note("No sound is kept for this seminar")
            return@withContext
        }
        val language = ""
        val hints = hints(s)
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
                if (++unsaved >= SAVE_WINDOWS || state == Transcription.DONE) { save(s); unsaved = 0 }
                listening = Listening(deck, id, at, total)
            }
            } finally {
                // Stopped (the person, or the app closing): what was read is kept, and it goes on from there.
                if (unsaved > 0) save(s)
            }
        }
        h.neue.note = Note("Seminar written out: ${s.speech.size} lines")
    }

    /** What Whisper is told to expect: the deck's card names, so they are heard as cards. */
    private fun hints(s: Seminar): String {
        val names = h.builder.deck.let { d -> (d.main + d.extra + d.side).distinct().mapNotNull { h.builder.index.byId(it)?.name } }
        val lead = "A Yu-Gi-Oh! deck seminar" + (if (s.deckName.isNotBlank()) " about ${s.deckName}" else "") + "."
        return (lead + " " + names.joinToString(", ")).take(HINTS)
    }

    /** The app closing: what is recorded written now; the raw sound is converted when the seminar is next opened. */
    fun flushNow() {
        val r = recorder ?: return
        runCatching { mic?.stopRecording() }
        val s = r.finish()
        // Both: the synced file as it stands, and the working copy that says, next time, that the app closed on it.
        saveWorking(s)
        save(s)
    }

    /** The working copy, device-only, beside the sound. */
    private fun saveWorking(s: Seminar) {
        runCatching {
            val f = File(dataDir, SeminarPaths.working(s.deck, s.id))
            f.parentFile?.mkdirs()
            val temp = File(f.parentFile, "." + f.name + ".tmp")
            temp.writeText(SeminarCodec.write(s))
            if (!temp.renameTo(f)) { f.delete(); temp.renameTo(f) }
        }.onFailure { DiagnosticLog.event("A seminar's working copy could not be written: ${it.message}") }
    }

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
                val said = if (!adopted) watch.adopt(g, h.duel.catalog) else watch.read(g, h.duel.catalog)
                adopted = true
                said.forEach { r.add(it.kind, it.words, it.refs) }
            }
        }
    }

    companion object {
        /** What Whisper is told to expect, at most (its prompt is a few hundred tokens). */
        const val HINTS = 600

        /** A transcription writes the synced file after this many windows (a few minutes of sound), and at its end. */
        const val SAVE_WINDOWS = 8

        /** How often the timeline is written while it records. */
        const val SAVE_MS = 20_000L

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
