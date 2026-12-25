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
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarVoice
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
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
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
        // Then sound and duels whose seminar is gone (deleted here or on another device) are swept: they hold a voice and a seed.
        if (canRecord) scope.launch { withContext(Dispatchers.IO) { recover(); sweep() } }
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

    /** The microphone that has given no voice for a while, by name, until one comes ([SeminarVoice]); read by the bar. */
    var noVoice by mutableStateOf<String?>(null)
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
        val b = h.builder
        // A seminar belongs to a saved deck (the review): one under no deck could never be learned from or go with its deck.
        val deckId = b.deckId ?: run {
            h.neue.note = Note("Save the deck first: a seminar belongs to a saved deck")
            return
        }
        asking = false
        val now = System.currentTimeMillis()
        deck = deckId
        var id = SeminarPaths.id(now)
        var salt = 0
        comesBack(deck)
        // Never the id of one deleted this run, whose sound may still be let go of.
        while (files.file(SeminarPaths.path(deck, id)).exists() || synchronized(gone) { "$deck/$id" in silenced }) id = SeminarPaths.id(now, ++salt)
        val print = runCatching { Ledger.fingerprint(b.deck, b.index::byId) }.getOrDefault("")
        val r = SeminarRecorder(id, deck, b.deckName, print, { System.currentTimeMillis() })
        r.start()
        recorder = r
        paused = false
        soundTrouble = null
        noVoice = null
        // A working copy at once, so a crash in the first seconds leaves a seminar to recover, not a sound with no seminar.
        saveWorking(r.finish())
        // The microphone is the seminar's until it stops: whoever listened is stopped and told, and it is opened only once they
        // have let go (the review: talk mode still holding the device made the open fail); a failed open is tried once more.
        micHold = Mic.listen(scope, Mic.SEMINAR) {
            openMic(r, id)
            awaitCancellation()
        }
        hooks = scope.launch { listen(r) }
        scope.launch {
            // not ambient: off the frame thread: the working copy saved each SAVE_MS while a seminar records
            while (recorder === r) {
                delay(SAVE_MS)
                if (recorder === r) saveWorking(r.finish())
            }
        }
        DiagnosticLog.event("A seminar began ($id)")
    }

    /**
     * The microphone opened and writing [r]'s sound; said at once, in a note and on the bar, when it cannot be. Once it is, this
     * returns only when the seminar stops: [watchVoice] listens until then.
     */
    private suspend fun openMic(r: SeminarRecorder, id: String) {
        val raw = SeminarAudio.rawOf(File(dataDir, SeminarPaths.audio(deck, id)))
        var m: LiveMic? = null
        // not ambient: the microphone tried again MIC_TRIES times as a seminar begins
        for (attempt in 0 until MIC_TRIES) {
            if (attempt > 0) delay(MIC_RETRY_MS)
            m = withContext(Dispatchers.IO) {
                raw.parentFile?.mkdirs()
                Capture.openMic(h.neue.prefs.record.microphone)
            }
            if (m != null || recorder !== r) break
        }
        if (recorder !== r) { m?.close(); return }
        if (m == null) {
            soundTrouble = "No microphone could be opened: the seminar records what you do without your voice."
            h.neue.note = Note("No microphone could be opened: the seminar is recording without your voice")
            return
        }
        mic = m
        val from = r.elapsed
        if (!withContext(Dispatchers.IO) { m.startRecording(raw) { r.paused } }) {
            soundTrouble = "The sound's file could not be written: the seminar goes on without your voice."
            h.neue.note = Note("The seminar's sound could not be written: it is recording without your voice")
        } else {
            r.soundFrom = from
            watchVoice(r, m, from)
        }
    }

    /**
     * Says so while [r] records and [m] gives no voice (IMPROVEMENTS 4, 21): on the bar until one comes, and once in a note when
     * none has come since it opened, [from] on the seminar's clock: the wrong microphone, or a muted one. What is kept is the same.
     */
    private suspend fun watchVoice(r: SeminarRecorder, m: LiveMic, from: Long) = withContext(Dispatchers.Default) {
        val voice = SeminarVoice()
        // not ambient: off the frame thread: the microphone's level read while a seminar records; the bar is told only of a change
        while (recorder === r) {
            delay(SeminarVoice.EVERY_MS)
            if (r.paused) continue
            val was = voice.silent
            val silent = voice.feed(m.level.value, r.elapsed - from)
            if (silent == was) continue
            withContext(Dispatchers.Main) {
                if (recorder !== r) return@withContext
                noVoice = if (silent) m.name else null
                if (silent && !voice.heard) h.neue.note = Note("No voice heard yet: check that “${m.name}” is your microphone and is not muted")
            }
        }
    }

    fun pause() {
        val r = recorder ?: return
        r.pause()
        paused = r.paused
        if (!saveIfKept(r.finish(), mustExist = false)) h.neue.note = Note("The seminar could not be written now; it is kept on this computer")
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
        val deckNow = deck
        // The working copy goes only once the seminar is written (the review): a failed write keeps it to recover at the next start.
        val saved = saveIfKept(seminar, mustExist = false)
        if (saved) runCatching { File(dataDir, SeminarPaths.working(deckNow, seminar.id)).delete() }
        scope.launch {
            withContext(Dispatchers.IO) {
                m?.stopRecording()
                m?.close()
                convert(deckNow, seminar.id)
            }
            if (!saved) {
                h.neue.note = Note("The seminar could not be written: it is kept on this computer and recovered when the app next opens")
                return@launch
            }
            // Deleted since, or its deck: it is not kept, and nobody is told that it is.
            if (!files.file(SeminarPaths.path(seminar.deck, seminar.id)).exists()) return@launch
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
        if (!SeminarSpeech.canTranscribe || listenJob?.isActive == true || "$deck/$id" in converting) return
        // Being deleted: its file may still stand for a moment.
        if (synchronized(gone) { "$deck/$id" in leaving }) return
        // Kept again since it was deleted.
        if (files.file(SeminarPaths.path(deck, id)).exists()) comesBack(deck, id)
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
        // Again, from the start (another model, another language): what was written out before stays past the point the new
        // reading has reached, so a rerun stopped early loses nothing and every citation still finds its words (the review).
        val before = if (again) s.speech else emptyList()
        if (again) s = s.copy(speech = emptyList(), transcription = Transcription())
        val kept = File(dataDir, SeminarPaths.audio(deck, id))
        val raw = SeminarAudio.rawOf(kept)
        // A raw recording a crash left behind is kept at 16 kHz first, never two conversions at once.
        if (recorder?.id != id) convert(deck, id)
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
            // How long each window holds Whisper (the review's finding 12: push-to-talk waits for the window in hand), logged.
            var windows = 0
            var longest = 0L
            var spent = 0L
            listening = Listening(deck, id, at, total)
            try {
            // not ambient: off the frame thread: a seminar's sound transcribed, giving Whisper to another microphone first
            while (true) {
                ensureActive()
                // The microphone in use (the duel's push-to-talk, Ai's voice) shares Whisper: it goes first.
                // not ambient: off the frame thread, waiting for another microphone to give Whisper back; it draws nothing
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
                    val began = System.currentTimeMillis()
                    val segs = SeminarSpeech.segments(model, buf.copyOf(cut), hints, language)
                    val took = System.currentTimeMillis() - began
                    windows++
                    spent += took
                    longest = maxOf(longest, took)
                    speech = SeminarListening.merge(speech, s.soundFrom + at, SeminarListening.place(s.soundFrom + at, s.soundFrom + end, segs))
                }
                buf.copyInto(buf, 0, cut, size)
                size -= cut
                at = end
                val state = if (size == 0 && rd.framesLeft == 0L) Transcription.DONE else Transcription.PARTIAL
                s = s.copy(speech = SeminarListening.withTail(speech, before, s.soundFrom + at), transcription = Transcription(state, at, model.id, language, System.currentTimeMillis()))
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
                if (windows > 0) DiagnosticLog.event("A seminar written out ($id, ${model.id}): $windows windows, ${spent / windows} ms each, the longest $longest ms")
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

    /** Seminars whose sound is being brought to 16 kHz now ("deck/id"): Write out waits for it. */
    var converting by mutableStateOf<Set<String>>(emptySet())
        private set

    private val soundLocks = HashMap<String, Any>()

    private fun soundLock(key: String): Any = synchronized(soundLocks) { soundLocks.getOrPut(key) { Any() } }

    /**
     * [id]'s raw sound brought to 16 kHz, if there is one: one at a time a seminar (the review: Stop's conversion and a
     * transcription's both wrote one `.part`, and one deleted the raw file under the other). Blocking; off the frame thread.
     * One deleted as it is made small stays deleted.
     */
    internal fun convert(deck: String, id: String) {
        val key = "$deck/$id"
        synchronized(soundLock(key)) {
            val kept = File(dataDir, SeminarPaths.audio(deck, id))
            val raw = SeminarAudio.rawOf(kept)
            if (!raw.isFile) return
            converting = converting + key
            try {
                if (!SeminarAudio.to16k(raw, kept)) DiagnosticLog.event("A seminar's sound could not be converted ($id)")
            } finally {
                // Deleted meanwhile, its sound alone or with its deck: what was still being read or written then is not put back (B345).
                if (synchronized(gone) { key in silenced || key in gone || "$deck/" in gone }) {
                    kept.delete()
                    raw.delete()
                }
                converting = converting - key
            }
        }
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
            entries = withContext(Dispatchers.IO) { sweep(); readAll() }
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
     * Sound, duel logs and raw recordings under `seminar-audio/` whose seminar is gone — deleted here, or on another device and
     * then by sync — deleted too (the review: they hold the person's voice, a duel's seed and hidden cards, and nothing lists
     * them). A seminar with a working copy, or the one recording, is never swept.
     */
    internal fun sweep() {
        val root = File(dataDir, SeminarPaths.AUDIO)
        root.listFiles().orEmpty().filter { it.isDirectory }.forEach { dir ->
            val names = dir.list().orEmpty()
            val ids = names.mapNotNull { n ->
                when {
                    n.startsWith(".") -> null
                    n.endsWith(SeminarPaths.WORKING) -> n.removeSuffix(SeminarPaths.WORKING)
                    n.endsWith(".raw.wav") -> n.removeSuffix(".raw.wav")
                    n.endsWith(".wav.part") -> n.removeSuffix(".wav.part")
                    n.endsWith(".wav") -> n.removeSuffix(".wav")
                    n.endsWith(".duels") -> n.removeSuffix(".duels")
                    else -> null
                }
            }.toSet()
            ids.forEach { id ->
                if (recorder?.id == id) return@forEach
                if (File(dir, id + SeminarPaths.WORKING).exists() || File(dir, ".$id${SeminarPaths.WORKING}.tmp").exists()) return@forEach
                if (!isGone(listOf(SeminarPaths.FOLDER, dir.name, "$id.json"))) return@forEach
                File(dir, "$id.wav").delete()
                File(dir, "$id.raw.wav").delete()
                File(dir, "$id.wav.part").delete()
                File(dir, "$id.duels").deleteRecursively()
                DiagnosticLog.event("A seminar's sound and duels were swept: its text is gone ($id)")
            }
            if (dir.list().orEmpty().isEmpty()) dir.delete()
        }
    }

    /** Whether what stands at [path] in Ai's folder is gone for certain: a folder that cannot be read now says nothing of what is in it. */
    private fun isGone(path: List<String>): Boolean {
        var folder = files.root
        for (name in path) {
            val names = folder.list() ?: return false
            if (name !in names) return true
            folder = File(folder, name)
        }
        return false
    }

    /**
     * [s] deleted: its sound, its working copy and its duels on this device, and — unless [soundOnly] — its text too (which
     * every device then lets go of through sync). Never the one recording.
     */
    fun delete(s: Seminar, soundOnly: Boolean) {
        if (recorder?.id == s.id) return
        if (!soundOnly) {
            forget(s.deck, s.id)
            synchronized(gone) { leaving += "${s.deck}/${s.id}" }
        }
        val running = listenJob?.takeIf { listening?.id == s.id }
        running?.cancel()
        scope.launch {
            running?.join()
            try {
                withContext(Dispatchers.IO) { deleteFiles(s, soundOnly) }
            } finally {
                synchronized(gone) { leaving -= "${s.deck}/${s.id}" }
            }
            if (!soundOnly && reading?.id == s.id) reading = null
            h.neue.note = Note(if (soundOnly) "The seminar's sound is deleted; its text is kept" else "Seminar deleted")
            refresh()
        }
    }

    /** Seminars deleted this run ("deck/id"), and decks ("deck/"): a transcription never writes one back. */
    private val gone = HashSet<String>()

    /** Seminars whose sound was deleted this run ("deck/id"): one being made small then is not put back. Guarded by [gone]. */
    private val silenced = HashSet<String>()

    /** Seminars whose files are being deleted now ("deck/id"). Guarded by [gone]. */
    private val leaving = HashSet<String>()

    /** [id] of [deck] (every seminar of it, when [id] is null) is deleted: nothing writes it again. */
    internal fun forget(deck: String, id: String? = null) {
        synchronized(gone) { gone += if (id == null) "$deck/" else "$deck/$id" }
    }

    /**
     * [deck] is there again under its own id — by Undo, from a backup or another device (B344): its seminars are written as any
     * other's, and [id] too, where that is kept again.
     */
    internal fun comesBack(deck: String, id: String? = null) = synchronized(gone) {
        gone -= "$deck/"
        if (id != null) gone -= "$deck/$id"
    }

    /** A deck deleted (`AiState.forgetDeckLearning`): its seminars forgotten and a transcription of one stopped. */
    fun forgetDeck(deck: String) {
        forget(deck)
        // Those just stopped, whose sound is still being made small.
        val sounds = File(dataDir, SeminarPaths.audioDir(deck)).list().orEmpty().filter { it.endsWith(RAW) }.map { "$deck/${it.removeSuffix(RAW)}" }
        synchronized(gone) { silenced += sounds }
        if (listening?.deck == deck) listenJob?.cancel()
        // A seminar of it being recorded stops and goes, sound and all (the review): its deck is gone, and nothing brings it back.
        if (recorder?.deckId == deck) discard()
    }

    /** The seminar recording now stopped and thrown away: nothing written, its sound and working copy deleted. */
    private fun discard() {
        val r = recorder ?: return
        recorder = null
        paused = false
        hooks?.cancel()
        hooks = null
        watched = null
        val m = mic
        mic = null
        micHold?.cancel()
        micHold = null
        scope.launch(Dispatchers.IO) {
            runCatching { m?.stopRecording(); m?.close() }
            // This one's alone: the deck may be back by now, and another of it being recorded.
            deleteFiles(r.finish(), soundOnly = false)
        }
        DiagnosticLog.event("A seminar was discarded with its deck (${r.id})")
    }

    /**
     * [s] written to the synced file, unless it (or its deck) was deleted meanwhile, or — when [mustExist], a transcription's
     * write — its file is gone; false then, and false when the write failed. Every write of a seminar goes through here.
     */
    internal fun saveIfKept(s: Seminar, mustExist: Boolean = true): Boolean = synchronized(gone) {
        if ("${s.deck}/" in gone || "${s.deck}/${s.id}" in gone) return false
        if (mustExist && !files.file(SeminarPaths.path(s.deck, s.id)).exists()) return false
        save(s)
    }

    /** What [delete] removes, at once: the sound and its raw copy, the working copy; and the duels and the text unless [soundOnly]. */
    internal fun deleteFiles(s: Seminar, soundOnly: Boolean) {
        synchronized(gone) { silenced += "${s.deck}/${s.id}" }
        val sound = File(dataDir, SeminarPaths.audio(s.deck, s.id))
        sound.delete()
        SeminarAudio.rawOf(sound).delete()
        // One the app closed on as it was made small.
        File(sound.path + ".part").delete()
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
            // Put in place in one step, the old replaced, as AiFiles.write does (never delete, then rename: a crash between left nothing).
            try {
                Files.move(temp.toPath(), f.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
            } catch (e: IOException) {
                Files.move(temp.toPath(), f.toPath(), StandardCopyOption.REPLACE_EXISTING)
            }
        }.onFailure { DiagnosticLog.event("A seminar's file could not be written (${f.name}): ${DiagnosticLog.fault(it)}") }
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
        saveIfKept(s, mustExist = false)
    }

    /** The working copy, device-only, beside the sound. */
    private fun saveWorking(s: Seminar) {
        if (synchronized(gone) { "${s.deck}/" in gone || "${s.deck}/${s.id}" in gone }) return
        writeWhole(File(dataDir, SeminarPaths.working(s.deck, s.id)), SeminarCodec.write(s))
    }

    /**
     * Seminars the app closed on: each working copy left under `seminar-audio/` set against its synced file
     * ([SeminarRecovery.promote]), written, its raw sound kept at 16 kHz, the working copy gone. Never the one recording now.
     */
    internal fun recover() {
        val root = File(dataDir, SeminarPaths.AUDIO)
        root.listFiles().orEmpty().filter { it.isDirectory }.forEach { dir ->
            // A working copy, or one caught as its temporary file was put in place (the review): the newest of each seminar.
            val copies = dir.listFiles().orEmpty().filter { it.name.endsWith(SeminarPaths.WORKING) || it.name.endsWith(SeminarPaths.WORKING + ".tmp") }
            copies.forEach { f ->
                runCatching {
                    if (!f.exists()) return@runCatching
                    val working = SeminarCodec.read(f.readText())
                    if (working == null) { f.delete(); return@runCatching }
                    if (recorder?.id == working.id) return@runCatching
                    val synced = SeminarCodec.read(files.read(SeminarPaths.path(working.deck, working.id)))
                    // Its seminar's other copy (the working one beside its temporary one): the longer of them is the one kept.
                    val twin = copies.firstOrNull { it != f && it.exists() && it.name.removePrefix(".").removeSuffix(".tmp") == f.name.removePrefix(".").removeSuffix(".tmp") }
                    val other = twin?.let { runCatching { SeminarCodec.read(it.readText()) }.getOrNull() }
                    val newest = if (other != null && other.durationMs > working.durationMs) other else working
                    if (!saveIfKept(SeminarRecovery.promote(newest, synced), mustExist = false)) return@runCatching
                    convert(working.deck, working.id)
                    f.delete()
                    twin?.delete()
                    DiagnosticLog.event("A seminar the app closed on was kept (${working.id}, ${working.durationMs} ms)")
                }.onFailure { DiagnosticLog.event("A seminar could not be recovered (${f.name}): ${DiagnosticLog.fault(it)}") }
            }
        }
    }

    /** [s] written to its synced file: true when it was. Only [saveIfKept] calls it. */
    private fun save(s: Seminar): Boolean =
        runCatching { files.write(SeminarPaths.path(s.deck, s.id), SeminarCodec.write(s)) }
            .onFailure { DiagnosticLog.event("A seminar could not be written: ${DiagnosticLog.fault(it)}") }
            .isSuccess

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
                    firstSaved(before, now) -> {}
                    now.first != before.first -> r.add(SeminarEvent.DECK_OPENED, "Opened the deck ${b.deckName}", mapOf(SeminarEvent.WHERE to (now.first ?: "")))
                    // Edits to another deck opened meanwhile are that deck's, not this seminar's (the review).
                    now.second != before.second && now.first == deck -> r.deck(before.second, now.second, ::name)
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
        /**
         * Whether the deck that stood here with no id ([before]) is [now] saved for the first time: the same cards under an id, and no
         * other deck opened. Never told by its name, which a deck never saved shares with many (B924).
         */
        fun firstSaved(before: Pair<String?, Deck>, now: Pair<String?, Deck>): Boolean =
            before.first == null && now.first != null && !before.second.isEmpty && now.second == before.second

        /** How a sound's name ends as it is recorded (`SeminarAudio.rawOf`). */
        private const val RAW = ".raw.wav"

        /** What Whisper is told to expect, at most (its prompt is a few hundred tokens). */
        const val HINTS = 600

        /** How many times the microphone is opened before the seminar goes on without it, and the wait between. */
        const val MIC_TRIES = 2
        const val MIC_RETRY_MS = 600L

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
            return "${s.events.size} things done · $written · $soundWords$cut"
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
            added.forEach { parts += "Added the group ${a[it]!!.name}" }
            gone.forEach { parts += "Removed the group ${b[it]!!.name}" }
            renamed.forEach { parts += "Renamed ${b[it]!!.name} to ${a[it]!!.name}" }
            val moved = (before.assignments.keys + after.assignments.keys).count { before.assignments[it] != after.assignments[it] }
            if (moved > 0) parts += if (moved == 1) "Regrouped a card" else "Regrouped $moved cards"
            // One sentence: the first part keeps its capital, the rest go on in lower case.
            return parts.takeIf { it.isNotEmpty() }?.mapIndexed { i, p -> if (i == 0) p else p.replaceFirstChar { it.lowercase() } }?.joinToString("; ")
        }
    }
}
