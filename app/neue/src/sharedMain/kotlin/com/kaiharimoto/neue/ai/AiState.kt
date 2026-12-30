package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.duel.ai.AiCue
import com.kaiharimoto.neue.ai.feedback.FeedbackStore
import com.kaiharimoto.neue.remote.PhoneRemote
import com.kaiharimoto.neue.remote.remoteKeys
import com.kaiharimoto.neue.remote.RemoteDesk
import com.kaiharimoto.neue.ai.crew.CrewProposal
import com.kaiharimoto.neue.ai.crew.RootCall
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.crew.Assumptions
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.KnowledgeReach
import java.util.concurrent.ConcurrentHashMap
import com.kaiharimoto.mastertool.core.ai.ScheduleTools

import com.kaiharimoto.mastertool.core.ai.chessy.SlashCommand
import com.kaiharimoto.mastertool.core.ai.chessy.CHESSY_NAME
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyVoice
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel
import kotlinx.coroutines.flow.Flow
import com.kaiharimoto.neue.platform.Heard
import com.kaiharimoto.neue.platform.Voice
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.LatestWrites
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.ai.WorkNotice
import com.kaiharimoto.mastertool.core.ai.Unsent
import com.kaiharimoto.mastertool.core.ai.avatar.AiSignals
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarPlay
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.avatar.MoodTracker
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.style.WritingStyle
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import com.kaiharimoto.mastertool.core.ai.skills.BuiltInSkills
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.ai.vision.PictureFit
import com.kaiharimoto.mastertool.core.ai.vision.Vision
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.present.ai.PresentBrief
import com.kaiharimoto.mastertool.core.present.ai.RestyleBrief
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.YgoProDeckDecks
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.platform.PickedFile
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.Mutex
import java.io.File
import java.util.UUID

/** A destructive step waiting on the person: what it will do, and their answer. */
class Confirm(val title: String, val detail: String, val action: String) {
    internal val answer = CompletableDeferred<Boolean>()

    /** The conversation whose own run's call asks it ([RootCall]), empty for one with none; null for whatever else asks beside a run. */
    internal var run: String? = null

    fun reply(yes: Boolean) = answer.complete(yes)
}

/** A question Ai asked (`ask_user`), waiting on a tap or a typed answer. */
class Question(
    val question: String,
    val options: List<String>,
    val multiple: Boolean,
    /** The cards it is about, shown as their art above it (1.0.48). */
    val cards: List<com.kaiharimoto.mastertool.core.model.Card> = emptyList(),
    /**
     * What Ai understood so far, shown above the question as "What I heard" (1.0.65, kai: "it keeps
     * asking me just 'Is that right' without giving me a rundown of what I said").
     */
    val heard: List<String> = emptyList(),
) {
    internal val answer = CompletableDeferred<String>()
    fun reply(text: String) = answer.complete(text)

    /**
     * What the person has typed and picked so far (1.0.63, kai: "i was typing it but it refreshed …
     * and my progress of the answer was gone"): kept here, with the question, not in the chat's row,
     * which the list drops and rebuilds as it scrolls, the keyboard opens and lines arrive above it.
     */
    var typed by mutableStateOf("")
    var picked by mutableStateOf(setOf<String>())
}

/**
 * The assistant, for the whole app (Ai, 1.0.43): the conversation on screen, the
 * model it is held with, the tools it acts through, and what it is waiting on. One
 * per app, not per window — like [NeueHolders]' other app-lifetime state — so a
 * window swapped for immersive mode keeps the conversation mid-sentence.
 */
class AiState(internal val h: NeueHolders) {
    internal val scope = Background.scope("Ai", Dispatchers.Main)

    /** Chessy's takeover, when it plays (kai, 2026-10): its clock, its choice, its sound. */
    val takeovers = com.kaiharimoto.neue.ai.chessy.Takeovers(this)
    val files: AiFiles = h.desktop?.ai?.files ?: AiFiles(File(Platform.dataDir, "ai"))

    /** Every run of Ai, traced (H.8): this launch's for the Context panel, two weeks' on this device's disk. */
    val traces: AiTraces by lazy { AiTraces { File(files.root, TraceBook.FOLDER) } }
    internal val host = AiHost(h, this)

    /** Chessy's copies at work, while she is the assistant (kai, 2026-10). */
    val crew = com.kaiharimoto.neue.ai.chessy.ChessyCrew()

    /** Chessy's petting mode, while it is open: held on in the chat box, she comes out large (kai's Easter egg). */
    var amie by mutableStateOf<com.kaiharimoto.mastertool.core.ai.chessy.ChessyAmie?>(null)
        private set

    /** For the studio's pictures: a hand to play through the petting mode once it opens (pet, tickle, bell, ear, hug, sulk). */
    var amieDemo: String? = null

    /** The chest's drawer of her gifts is open over her room (1.1.31): Esc and Back close it first. */
    var giftDrawer by mutableStateOf(false)

    fun openAmie() {
        if (amie == null) amie = com.kaiharimoto.mastertool.core.ai.chessy.ChessyAmie(seed = (System.nanoTime() % 100_000).toInt())
    }

    /** She goes back to the chat box, waving, and says goodbye there. */
    fun closeAmie() {
        val was = amie ?: return
        giftDrawer = false
        amie = null
        val bye = was.bye()
        touched(AvatarPlay.Reaction(bye.mood, bye.seconds, bye.line))
    }
    internal val http by lazy { HttpClientFactory.create() }

    /** The conversation on screen. */
    var session by mutableStateOf<AiSession?>(null)
        internal set

    /**
     * The answer being written, word by word. Its words gather in [written] and the screen is told by
     * a number (1.0.92): the old `streaming += delta` copied the whole answer at every word; now it is
     * copied once per read that finds it changed — once a frame — and reads the same at every moment.
     */
    val streaming: String
        get() {
            val v = writtenVersion
            if (v != shownVersion) {
                shown = written.toString()
                shownVersion = v
            }
            return shown
        }
    internal val written = StringBuilder()
    private var writtenVersion by mutableIntStateOf(0)
    private var shown = ""
    private var shownVersion = 0

    internal fun appendWritten(delta: String) {
        if (delta.isEmpty()) return
        written.append(delta)
        writtenVersion++
    }

    internal fun clearWritten() {
        if (written.isEmpty()) return
        written.setLength(0)
        writtenVersion++
    }

    /** A tool running now, in words. */
    var working by mutableStateOf<String?>(null)
        internal set

    /** Lines of what a CLI did this turn (its own tools, and ours through MCP). */
    var activity by mutableStateOf<List<Part.Activity>>(emptyList())
        internal set

    /** When this app was opened: a question from before it that has no answer will get none ([unanswered]). */
    internal var openedAt = System.currentTimeMillis()

    var running by mutableStateOf(false)
        internal set

    /**
     * The connection the latest run began on (H.4): its tools are judged by this one's ceiling to its end, even if Ai
     * switched `ai.active` meanwhile.
     */
    internal var runConnection: AiConnection? = null

    /** Consults the panel's run has made, outside any crew (O.3a): its cap, reset as each run begins. */
    internal var consultsInRun = 0

    /** What went wrong last, and whether the connection is the problem (the wizard can fix it). */
    var problem by mutableStateOf<Pair<String, Boolean>?>(null)
        internal set

    var status by mutableStateOf<String?>(null)
        internal set

    var confirm by mutableStateOf<Confirm?>(null)
        internal set

    var question by mutableStateOf<Question?>(null)
        internal set

    /** The model's thinking as it streams (1.0.47), shown above the words it leads to. */
    var reasoning by mutableStateOf("")
        internal set

    /** Ai's plan for the job in hand ([x] done, [>] doing, [ ] to do), from `todo_write` (1.0.47). */
    var todos by mutableStateOf<List<String>>(emptyList())

    /** The panel's last run ended out of rounds with its work unfinished (G1, IMPROVEMENTS #12): the supervisor reads it. */
    internal var cutShort = false

    /** The crew supervisor's cues so far, by conversation (G1): how many, and whether they changed anything. */
    internal val carryMemos = ConcurrentHashMap<String, CrewCarryOn.Memo>()


    /** A line that outlives the answer (a limit reached), until the next message (1.0.46). */
    var notice by mutableStateOf<String?>(null)

    /** A video was linked with no key to watch it: the key's box stands in the chat (1.0.62). */
    var videoKeyAsked by mutableStateOf(false)

    /** "What can you do?" playing in the panel (1.0.46): a scripted show of Ai at work, no model called. */
    var demoOpen by mutableStateOf(false)

    /** The studio's picture of the demo: this scene, written out whole. */
    var demoStill: Int? = null

    /** The setup wizard is open (the panel shows it in place of the chat). */
    var wizardOpen by mutableStateOf(false)

    /** Where the wizard is, kept while the panel closes. */
    var wizard by mutableStateOf(WizardState(AiPrefs.DEFAULT_NAME))

    /** The memory file open in "What it knows", by its path under the folder; null when closed. */
    var memoryOpen by mutableStateOf<String?>(null)

    /** "Forget everything" waiting on its confirmation. */
    var forgetAsked by mutableStateOf(false)

    /** This window’s tools and conversation directory, including its place when Groups covers the dock. */
    internal val directory = AiDirectoryState()
    var historyOpen by mutableStateOf(false)
    var moreBack by mutableStateOf<(() -> Unit)?>(null)
        internal set

    internal fun openDirectory() {
        if (!historyOpen) directory.reset()
        historyOpen = true
    }

    internal fun leaveDirectory() {
        historyOpen = false
        if (!wizardOpen && !demoOpen) focusTick++
    }

    internal fun backFromDirectory() {
        if (directory.previewId != null) directory.previewId = null else leaveDirectory()
    }

    /** Bumped when a conversation is deleted, so the open list reads its files again (the red team, 2026-10). */
    var sessionsRevision by mutableStateOf(0)
        private set

    /** Bumped to ask the composer for the keyboard. */
    var focusTick by mutableStateOf(0)

    /** The last [focusTick] a composer took focus for (plain, read only when one is drawn). */
    var focusTaken = 0

    /** The draft and its selection survive a visit to Groups or More. External inserts place the caret at the end. */
    internal var composerField by mutableStateOf(TextFieldValue())
    var draft: String
        get() = composerField.text
        set(value) {
            if (value != composerField.text) composerField = TextFieldValue(value, TextRange(value.length))
        }

    /** What was half written when the app was last left, until its conversation is opened (B790). */
    internal val unsent = files.unsent()

    /** The words that waited for the conversation [id], which says [turns], back in the box. Where that holds others now, they go on waiting. */
    internal fun givesBack(id: String?, turns: List<ChatTurn> = emptyList()) {
        if (draft.isBlank()) unsent.take(id, turns)?.let { draft = it }
    }

    /** The app is out of sight on a phone, or closing: what is half written is kept until it is back (B790). False where it could not be. */
    fun keepUnsent(): Boolean {
        // The phone's preview on the desk shares these files, and the file is the desk's own.
        if (h.desktop != null) return true
        // One with nothing said in it is kept nowhere, and is not there to be opened again.
        val id = session?.takeIf { it.turns.isNotEmpty() }?.id
        // What waits while Ai works too, and what its run took and has not told yet (B1273).
        val waiting = (inFlight.flatten() + queued).map { Unsent.Waiting(it.at, it.text) }
        val all = unsent.toKeep(id, draft, waiting) ?: return true
        return runCatching { files.keepUnsent(all) }.onSuccess { unsent.kept(all) }
            .onFailure { DiagnosticLog.event("what was half written to Ai was not kept (${it::class.simpleName})") }.isSuccess
    }

    /** Messages sent while Ai worked (2026-12), in order, until the run reads them or the answer lands (`AiQueue.kt`). */
    var queued by mutableStateOf<List<QueuedMessage>>(emptyList())
        internal set
    internal var queuedIds = 0L

    /**
     * What a run took from the queue and has not yet shown as the person's, a batch per take (2026-12): if the run ends
     * before it does — a Stop mid-tool, a closed stdin — these go back, never lost.
     */
    internal val inFlight = ArrayDeque<List<QueuedMessage>>()

    /**
     * The queue's own message is being sent, for which the box is lent (`sendQueuedNext`): nothing is written of what waits. The file
     * still says what is being typed and what waited, and the conversation's own says what was told (B1273).
     */
    internal var sendingQueued = false

    /**
     * Whether the run under way reads queued messages before it ends (an API, Claude Code) or sends them when it finishes
     * (Codex): what the queue's rows say.
     */
    var queueMidRun by mutableStateOf(true)
        internal set

    /**
     * The model the provider last said answered (2026-12), and the connection and setting it answered under: the panel's
     * head shows it while that connection and setting stand, when it differs from the setting. Never stored.
     */
    var served by mutableStateOf<Triple<String, String, String>?>(null)
        internal set

    val prefs: AiPrefs get() = h.neue.prefs.ai
    /** The assistant's name as shown and as the model is told it: Chessy while she is the assistant, else Ai's own. */
    val name: String get() = if (prefs.persona == AiPrefs.PERSONA_CHESSY) CHESSY_NAME else prefs.name

    /** Ai's own name, the one the person can change: renaming and setup read and write this, never [name]. */
    val ownName: String get() = prefs.name
    val enabled: Boolean get() = prefs.enabled
    val configured: Boolean get() = prefs.connection != null

    /** The release phase this build has shipped: which tools it offers (`AiTools.offered`). */
    val tools: List<ToolSpec> get() = AiTools.offered(PHASE).let { all ->
        // Agents run on the desk alone (kai, 2026-11-30): a phone or tablet is never offered the crew's tools.
        if (AiDesk.canRunCli) all else all.filter { it.name !in CrewTools.names && it.name !in ScheduleTools.names }
    }.let { all ->
        // A word to Claude only while Claude at your desk is on, on the desk (S5): with nobody listening, it is never offered.
        if (AiDesk.canRunCli && h.neue.prefs.operator.on) all else all.filter { it.name !in ClaudeTools.names }
    }

    internal var job: Job? = null
    /** The panel's kept backend; read and replaced only under [backendLock] (the review of 482e9eb9). */
    @Volatile
    internal var backend: Pair<String, ModelBackend>? = null

    /** Held while [backend] is looked up or replaced: Shootout's requests make it off the main thread as the panel does on it. */
    internal val backendLock = Any()

    /** What an agent of a crew talks to, in a test: a scripted model in place of [newBackend]'s. Never set in the app. */
    internal var agentBackends: ((AiConnection) -> ModelBackend)? = null

    /** The clock a study's writes are stamped by: the system's, fixed by the proof re-run (h2c) so two paths compare whole. */
    internal var now: () -> Long = System::currentTimeMillis
    internal var mcp: McpHandle? = null

    /** Where the meta tools read tournament lists: null is YGOPRODeck itself; a test sets a fake one here. */
    internal var tournaments: YgoProDeckDecks? = null

    // ---- the face (1.0.52) ------------------------------------------------------

    /** The face Ai wears now, beside the chat and in the bar alike: the mood table's, ticked by [AiFaceClock]. */
    var face by mutableStateOf(Expression.IDLE)
        internal set

    internal val mood = MoodTracker()

    /** How the face answers a hand (1.0.54): taps, petting, poking, holding. */
    internal val play = AvatarPlay()

    /** What the face said to the hand, beside it for as long as the face is worn. */
    var playLine by mutableStateOf<String?>(null)
        private set
    private var playLineUntil = 0.0

    /** The face answered a hand: worn for its moment, its line beside it. */
    fun touched(r: AvatarPlay.Reaction?) {
        r ?: return
        val now = clock()
        mood.moment(r.face, r.seconds, now)
        playLine = r.line
        playLineUntil = now + r.seconds
        face = r.face
    }

    /** The hand's line, while its moment lasts. */
    val handLine: String? get() = playLine?.takeIf { clock() < playLineUntil }

    /** The tool running now, by name, for the face: reading or working. */
    var tool by mutableStateOf<String?>(null)
        internal set

    /** The first line of the last answer, and when it came: the bar's marquee shows it for a while. */
    var lastReply by mutableStateOf<String?>(null)
        internal set
    var repliedAt by mutableStateOf(0L)
        internal set

    /** Whether the empty conversation has winked hello yet, this run. */
    internal var greeted = false

    /** What the last answer ended in passes by itself: the provider busy, limited or out of reach ([StudyRetry], as a study judges it). */
    internal var passes = false

    /** Stop was pressed: the turn's end is a sad face, not a done one. */
    internal var stopping = false

    /** The face's clock: seconds on `System.nanoTime`, the clock [NeueHolders.lastInput] keeps. */
    internal fun clock(): Double = System.nanoTime() / 1e9

    /** For the studio's pictures: a turn at work on [line], with no model behind it. */
    fun pretendWorking(line: String) {
        running = true
        working = line
    }

    /** For the studio's pictures: messages queued while it works ([midRun]: read at its next step), and the model that answered. */
    fun pretendQueued(texts: List<String>, midRun: Boolean, answered: String? = null) {
        queued = texts.map { QueuedMessage(++queuedIds, it) }
        queueMidRun = midRun
        prefs.connection?.let { c -> answered?.let { served = Triple(c.id, c.model, it) } }
    }

    /** For the studio's pictures: a question waiting on the person, with no model behind it. */
    fun pretendAsking(words: String, options: List<String> = emptyList()) {
        question = Question(words, options, multiple = false)
    }

    /** For the studio's pictures: what a run leaves under the conversation while it goes on, or as it ended. */
    fun pretendMidway(words: String, thinking: String, steps: List<Part.Activity>, asks: Confirm?, wrong: Pair<String, Boolean>?) {
        clearWritten()
        appendWritten(words)
        reasoning = thinking
        activity = steps
        confirm = asks
        problem = wrong
    }

    /** A face Ai chose for itself (the `express` tool). */
    fun express(e: Expression, seconds: Int) = mood.express(e, seconds.toDouble(), clock())

    /**
     * The face now, from what Ai is doing. [restNow]: ambient motion has come to rest (`Ambient`), so the face falls asleep
     * now rather than at its own minute: the two minutes agree, and the face clock stops until input (docs/PERFORMANCE.md §1).
     */
    fun tickFace(restNow: Boolean = false) {
        val now = clock()
        face = mood.at(
            AiSignals(
                running = running,
                streaming = written.isNotEmpty(),
                tool = tool,
                waiting = confirm != null || question != null,
                problem = problem?.first,
                drafting = draft.isNotBlank(),
                tuning = tuning,
                studying = studying,
                hearing = hearing,
                aloud = aloud,
            ),
            now,
            if (restNow) now - MoodTracker.SLEEP_AFTER - 1.0 else h.lastInput / 1e9,
        )
    }

    // ---- the panel ------------------------------------------------------------

    fun toggle() = setOpen(!h.neue.aiPanelVisible)

    fun setOpen(open: Boolean) {
        h.neue.update { it.copy(ai = it.ai.copy(panelOpen = open)) }
        if (open) {
            h.neue.showBuilderAiGroups(false)
            if (!configured) openWizard()
            focusTick++
        }
    }

    // ---- talking ---------------------------------------------------------------

    // ---- the fact-check pass (1.0.58) ------------------------------------------

    /** An answer's claims are being checked. */
    var checking by mutableStateOf(false)
        internal set

    /** The next answer is the correction a check asked for, and is not checked itself. */
    internal var correcting = false

    /** The duel answer being written is to the person's own words, not a cue (F.2): coaching, checked when it lands. */
    internal var duelAsked = false

    /** The answer under way was handed the move at the duel table, by a cue or by its seat's turn; not asked in words. */
    internal var handed = false

    // ---- voice (1.0.57) ---------------------------------------------------------

    /** The microphone is open. */
    var hearing by mutableStateOf(false)
        internal set

    /** What was said is being written out. */
    var transcribing by mutableStateOf(false)
        internal set

    /** How loud the microphone is now, 0–1, for the composer's meter. */
    var voiceLevel by mutableStateOf(0f)
        internal set

    /** Talk mode: listen, answer aloud, listen again, until it is ended. */
    var talkMode by mutableStateOf(false)
        internal set

    /** A reply is being spoken aloud. */
    var aloud by mutableStateOf(false)
        internal set

    /** The desk's speech model is missing: the dialog asking to download it is open. */
    var voiceAsk by mutableStateOf(false)

    /** The speech model downloading, 0–1; null when not. */
    var voiceDownload by mutableStateOf<Float?>(null)
        internal set

    internal var voiceJob: Job? = null
    internal var speakJob: Job? = null

    /** What reads an answer aloud, and whether there is a voice to: a test hands its own. */
    internal var says: suspend (String, Float) -> Unit = { words, rate -> Voice.speak(words, rate) }
    internal var speaks: () -> Boolean = { Voice.canSpeak }

    /** What fetches the speech model: a test hands its own. */
    internal var fetches: suspend (VoiceModel, (Long) -> Unit) -> Result<Unit> = { model, told -> Voice.download(model, told) }

    /** A test's own ear, in place of this computer's; null: [Voice], asked first whether it can listen and has its model. */
    internal var ear: ((VoiceModel, String) -> Flow<Heard>)? = null

    /**
     * The model asked for by the duel's push-to-talk (1.0.87): the same dialog, in the duel's words, and once it is
     * here nothing starts listening — the key was let go long ago — it is only read in, ready for the next hold.
     */
    var voiceForDuel by mutableStateOf(false)
        internal set

    /** It was talk mode that asked for the model: a yes goes on with it, and any other way out leaves it off (B348). */
    internal var voiceForTalk = false

    // ---- pictures (1.0.55) -----------------------------------------------------

    /** Pictures waiting in the composer for the next message. */
    var attached by mutableStateOf<List<Attachment>>(emptyList())
        internal set

    /** A picture being read into the composer, so the composer can say so. */
    var attaching by mutableStateOf(false)
        private set

    /** [file] added to the next message, when it is a picture and there is room; a note says why not. */
    fun attach(file: PickedFile) {
        if (attached.size >= PictureFit.MOST) {
            h.neue.note = com.kaiharimoto.neue.Note("${com.kaiharimoto.mastertool.core.ai.vision.PictureFit.MOST} pictures at most in one message")
            return
        }
        attaching = true
        scope.launch {
            val ready = Attachments.prepare(file)
            attaching = false
            if (ready == null) {
                h.neue.note = com.kaiharimoto.neue.Note("That is not a picture ${name} can read")
            } else {
                attached = attached + ready
                focusTick++
            }
        }
    }

    /** A picture of the chat opened large. */
    var pictureOpen by mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null)

    /** The system prompt a conversation on the connection in use would start with, for the studio's pictures. */
    fun previewSystem(): String = prefs.connection?.let { systemPrompt(it) }.orEmpty()

    /** The studio's picture of pictures waiting in the composer. */
    fun previewAttached(list: List<Attachment>) {
        attached = list
    }

    fun detach(a: Attachment) {
        attached = attached - a
    }

    /** Whether the model in use can see a picture: yes, no, or it cannot be told. */
    val sight: Vision.Sight
        get() = prefs.connection?.let { Vision.of(it.provider, it.model) }
            ?: Vision.Sight.MAYBE

    /**
     * A command typed in the message box (Chessy, kai): `/chessy` makes her the assistant, `/ai` brings Ai back,
     * `/catmode` turns her full cat voice on or off. The conversation's next message tells the model who it is now.
     */
    internal fun command(c: SlashCommand) {
        draft = ""
        when (c) {
            // She takes over the chat at once, no cinematic (kai: "have /Chessy just switch to Chessy and /takeover be the
            // dedicated cinematic trigger"); the next message tells the model who it is (ChessyVoice.switched, in send).
            // Her break-in is counted as seen, so it does not play by itself later.
            SlashCommand.CHESSY -> if (prefs.persona == AiPrefs.PERSONA_CHESSY) {
                h.neue.note = com.kaiharimoto.neue.Note("$CHESSY_NAME is already here. Type /takeover to watch her break in")
            } else {
                h.neue.update { it.copy(ai = it.ai.copy(persona = AiPrefs.PERSONA_CHESSY, takeover = AiPrefs.TAKEOVER_SEEN)) }
                h.neue.note = com.kaiharimoto.neue.Note("$CHESSY_NAME is your assistant now. Type /ai for $ownName, /takeover for her break-in")
            }
            SlashCommand.TAKEOVER -> takeovers.start()
            SlashCommand.AI -> {
                h.neue.update { it.copy(ai = it.ai.copy(persona = AiPrefs.PERSONA_AI)) }
                h.neue.note = com.kaiharimoto.neue.Note("$ownName is back. Type /chessy for $CHESSY_NAME")
            }
            SlashCommand.CAT_MODE -> {
                val on = !prefs.catMode
                h.neue.update { it.copy(ai = it.ai.copy(catMode = on)) }
                h.neue.note = com.kaiharimoto.neue.Note(
                    when {
                        prefs.persona != AiPrefs.PERSONA_CHESSY -> if (on) "Cat mode on: it is $CHESSY_NAME's voice, for when she is your assistant (/chessy)" else "Cat mode off"
                        on -> "Cat mode on: nya~ from her next answer"
                        else -> "Cat mode off: her next answer is plain again"
                    },
                )
            }
        }
    }

    /** The person's message, sent; Ai answers, acting through its tools. */
    fun send(text: String, by: String = "") {
        sendTurn(text, by)
    }

    /** Keep guide preferences out of general chat and the cached system prompt. Re-read edits from other devices. */
    internal fun guideWritingStyle(mode: String, deckId: String?): String? {
        if (mode !in WritingStyle.BOOK_MODES || deckId == null) return null
        return GuideBook.read(files.read(GuideBook.path(deckId)))?.let(BookStyle::preference)
    }

    /**
     * [send], returning the turn it put in the conversation, or null when nothing was sent. Words of someone else's ([by]:
     * Claude's, S1/S6) never take the person's box: their draft and the pictures they attached stay where they were.
     */
    /** [start] false writes the turn and starts no answer yet: Claude's turn takes its hold first ([answerClaude]). */
    internal fun sendTurn(text: String, by: String = "", start: Boolean = true): ChatTurn? {
        val words = text.trim()
        val pictures = if (by.isEmpty()) attached else emptyList()
        if ((words.isEmpty() && pictures.isEmpty()) || running) return null
        // A whole message that is a command is the app's, never the model's (/chessy, /catmode, /ai) — and only the person's:
        // words Claude sent are never run as one (REDTEAM S1).
        if (pictures.isEmpty() && by.isEmpty()) SlashCommand.parse(words)?.let { command(it); return null }
        val connection = prefs.connection ?: run {
            if (by.isEmpty()) openWizard()
            return null
        }
        problem = null
        status = null
        notice = null
        if (by.isEmpty()) {
            draft = ""
            attached = emptyList()
            // Sent, it is not to come back as half written should the app be ended before it is next out of sight.
            if (!sendingQueued) keepUnsent()
            if (MoodTracker.isThanks(words)) mood.thanked(clock())
        }
        // A seat's conversation of an Ai vs Ai match is read, never carried on: a message starts a new one.
        val current = session?.takeIf { it.connection == connection.id && it.mode != AiSession.MODE_MATCH } ?: begin(connection, query = words)
        // The person speaking where Claude has been talking closes Claude's thread there (S6): said to Claude by code.
        if (by.isEmpty()) personSpoke(current)
        val images = pictures.map { files.putImage(current.id, it.bytes, it.mime, it.width, it.height) }
        // Words typed in the duel's own conversation: what the builder shows is the person's, and Ai sits across from them (B449).
        val secret = current.mode == AiSession.MODE_DUEL && host.acrossTheTable
        val scope = if (secret) null else host.scope()
        val scopeChanged = scope?.path != current.scopeShown
        val renamed = renamedTo?.let { listOf("The person renamed you: you are $it from now on, whatever the instructions above call you.") }.orEmpty()
        renamedTo = null
        // Chessy, Ai or cat mode changed since the conversation began (its instructions are frozen): say so now.
        val voice = voiceNow
        val revoiced = if (voice != (current.voiceShown ?: ChessyVoice.AI)) listOf(ChessyVoice.switched(voice, ownName)) else emptyList()
        // The open deck's guide (how it plays), once per deck: taught or studied in Fine Tuning (1.0.48).
        // A guide run reads its own deck's voice and notes, whatever the builder shows.
        val pinned = current.takeIf { it.pinsGuide }
        val deckId = pinned?.deckId ?: h.builder.deckId
        val deckName = pinned?.deckName ?: h.builder.deckName
        // Within its room on this model (1.1.11): the entries most relevant to these words, and a line for the rest.
        val guide = if (!secret && deckId != null && deckId != current.guideShown) {
            guideBlock(deckId, deckName, words)?.let { listOf("", it) }.orEmpty()
        } else {
            emptyList()
        }
        val style = listOfNotNull(guideWritingStyle(current.mode, deckId))
        if (guide.isNotEmpty()) gave(current.id, KnowledgeReach.of("guide:$deckId"))
        if (style.isNotEmpty()) gave(current.id, KnowledgeReach.of("deck:$deckId"))
        if (scope != null && scopeChanged) gave(current.id, KnowledgeReach.of(scope.resource))
        val context = PromptBuilder.context(revoiced + renamed + host.situation(duel = secret) + guide + style, scope, scope?.takeIf { scopeChanged }?.let { host.notes(it, words) }, scopeChanged)
        // Words Claude sent from outside the app are Claude's (REDTEAM S1): marked, and led so the model sees who spoke.
        // Claude's are led by Claude's lead; any other speaker's words (the crew's supervisor, G1) come led by their caller.
        val turn = if (by.isEmpty()) ChatTurn.user(words, context, System.currentTimeMillis(), images)
        else ChatTurn.user(if (by == OperatorWords.BY) OperatorWords.led(words) else words, context, System.currentTimeMillis(), images).copy(by = by)
        stood = current.id to Stood(scope, deckId.takeUnless { secret }, deckName)
        val next = current.copy(
            turns = current.turns + turn,
            updatedAt = System.currentTimeMillis(),
            scopeShown = scope?.path ?: current.scopeShown,
            guideShown = deckId.takeUnless { secret } ?: current.guideShown,
            voiceShown = voice,
        ).titled()
        commit(next)
        if (start) respond(next, connection)
        return turn
    }

    /**
     * A word at the duel table (1.0.80, kai: "operate and communicate with the AI using the log chat as
     * the main one"): sent in the duel's own conversation ([AiSession.MODE_DUEL], begun when there is none
     * or another is open), with [context] — what the person did on the table since Ai last read, its seat
     * and knowledge — in front, where the model reads it and the chat does not show it. The person's
     * moves never reach Ai except through a cue like this. Returns the conversation's id, or null when
     * nothing was sent (no connection, or Ai still answering).
     */
    fun sendDuel(
        words: String,
        context: List<String>,
        sessionId: String?,
        fresh: Boolean = false,
        /**
         * Ai's guide at the table (Phase C stage 2): its key — the decks it is for — and the block, made only when the
         * conversation has not been given that key yet, so the guide is read once a conversation, not every cue.
         */
        guide: Pair<String, () -> String>? = null,
        /** The person's own words, not a cue, which is the app's ([AiCue.BY]): the answer is coaching, and is checked (F.2). */
        asked: Boolean = false,
        /** Handed the move, so that its answer is that and no more. */
        handed: Boolean = false,
    ): String? {
        val text = words.trim()
        if (text.isEmpty() || running) return null
        duelAsked = asked
        val connection = prefs.connection ?: run {
            openWizard()
            return null
        }
        problem = null
        status = null
        notice = null
        val current = (if (fresh) null else session?.takeIf { it.connection == connection.id && it.mode == AiSession.MODE_DUEL && (sessionId == null || it.id == sessionId) })
            ?: sessionId?.takeUnless { fresh }?.let { id -> stored(id)?.takeIf { it.connection == connection.id && it.mode == AiSession.MODE_DUEL } }?.also { session = it }
            ?: begin(connection, AiSession.MODE_DUEL)
        val guideBlock = guide?.takeIf { it.first != current.guideShown }?.second?.invoke()?.takeIf { it.isNotBlank() }
        val block = PromptBuilder.context(listOfNotNull(guideBlock) + context + host.situation(duel = true), null, null, false)
        val turn = ChatTurn.user(text, block, System.currentTimeMillis()).copy(by = if (asked) "" else AiCue.BY)
        val next = current.copy(turns = current.turns + turn, updatedAt = System.currentTimeMillis(), guideShown = guide?.first ?: current.guideShown).titled()
        commit(next)
        // An answer that never started is no cue (1.0.85): the turn is asked again once the connection works.
        if (!respond(next, connection)) return null
        this.handed = handed
        return next.id
    }

    /**
     * Passes that run with no one watching — the reflection after a conversation, the fact-check (1.0.98, the red team):
     * Forget everything and turning Ai off cancel them, or they write memory back after it was cleared.
     */
    internal val backgroundJobs = mutableListOf<Job>()

    /** Test scores (1.0.99; Trust in the code): its dialog, the run under way (set, done, of), a word when a run could not start, and a count of runs kept. */
    var trustOpen by mutableStateOf(false)

    /** The person's crew start dialog (Phase O, O.2), and Ai's proposal filling it in (`profile_propose`). */
    var crewStartOpen by mutableStateOf(false)
    var crewProposal by mutableStateOf<CrewProposal?>(null)

    /** The desk as its phones were to be shown it when that was last looked at (`remoteTells`). */
    @Volatile internal var remoteSaid: String? = null

    /**
     * The remote (O.3e): this device's side of it where it can be one (a phone or a tablet; null on the desk, which opens
     * the door), and its view of the desk, open while [remoteOpen].
     */
    val phoneRemote: PhoneRemote? by lazy {
        remoteKeys()?.let { k -> PhoneRemote(k, { files.read(it) }, { p, t -> if (t == null) files.delete(p) else files.write(p, t) }, { name }, size = { p -> files.file(p).takeIf { it.isFile }?.length() }) }
    }
    var remoteOpen by mutableStateOf(false)

    /**
     * Starts a crew the person set up (O.2): a new conversation whose agents run under [profile], held by the engine, and
     * [brief] sent as its first message. Only the start dialog calls it.
     */
    fun startCrew(brief: String, profile: RunProfile, by: String? = null): String? {
        if (!crews.here || running) return null
        newChat()
        val id = session?.id ?: return null
        crews.begin(id, profile)
        // The phone's next default for this preset (O.3e): the minutes the person just chose.
        RemoteDesk.remember(this, profile)
        // Who asked (Phase K, law 7): the person's own Start, or Claude at their desk acting for them ("operator:claude").
        val asker = if (by == null) "the person started" else "Claude started for the person ($by)"
        // Its parts (G1): the root's plan begins with them, and the supervisor holds the run to them.
        val parts = profile.sanitised().parts
        if (parts.isNotEmpty()) todos = CrewCarryOn.seed(parts)
        val plan = if (parts.isEmpty()) "" else " Its parts: " + parts.mapIndexed { i, p -> "${i + 1}. $p" }.joinToString(" ") +
            " Keep your plan with todo_write and mark each part [x], in its own words, once it is done: the run goes on while one is open."
        // What it may change, and that its writes are reviewed (the study crew that wrote nothing, 2026-12-08): words only, the
        // host holds both whatever the brief says.
        val may = profile.mayChange { d -> h.builder.deckName.takeIf { d == h.builder.deckId } }
        // Nothing from outside the app (IMPROVEMENTS #74): said so the root plans for it; the host and the engine hold it.
        val inside = if (profile.sanitised().insideOnly) " It reads nothing from outside the app: no web, rulings, community lists, course pages or provider search; work from the app and the person's words." else ""
        send(
            brief.trim() + "\n\n(A swarm run $asker, under '${profile.name}' with a budget of ${profile.budget.words}. It may change $may; " +
                "your writes and your agents' are kept for the person's review (Keep or Undo), and one made after reading outside the app waits for a Keep.$inside " +
                "Split the work among agents with agent_spawn where parts can go at once, join their reports, and answer.$plan)",
            // Claude's brief is Claude's words, never the person's (REDTEAM X1): never evidence, never learned as theirs.
            by = if (by == null) "" else OperatorWords.BY,
        )
        return id
    }
    /** The sets opened out to their details and misses in the Test scores table (the design review, finding 12); none at first. */
    var trustExpanded by mutableStateOf<Set<String>>(emptySet())
    /** The set whose Run is asking first what it will spend, in tokens and money (finding 4); null when none is. */
    var trustAsking by mutableStateOf<String?>(null)
    var evalProgress by mutableStateOf<Triple<String, Int, Int>?>(null)
    var evalNote by mutableStateOf<String?>(null)
    var evalVersion by mutableStateOf(0)

    /** Bumped when a proposal is kept, applied or put aside (Phase G, G.9), so its card reads its state again. */
    var proposalsRevision by mutableIntStateOf(0)

    /** The proposals applied while the app is open, by id: one whose book could not be written is never offered again (B715). */
    internal val proposalsMade = java.util.concurrent.ConcurrentHashMap<String, Proposal>()
    internal var evalJob: Job? = null

    /** Every connection that was the person's when a model was made for a run ([heldToSettings]), whether it is still kept. */
    internal val everKept: MutableSet<String> = java.util.concurrent.ConcurrentHashMap.newKeySet()

    /** The guide's stale numbers are being computed again (1.0.98). */
    internal var rechecking = false

    internal fun cancelBackground() {
        backgroundJobs.forEach { it.cancel() }
        backgroundJobs.clear()
    }

    /** The run under way's token; 0 when none is (1.0.98). */
    internal var runToken = 0
    internal var finishedToken = 0

    /** What the run's tools answered so far, by call id, and the call running now: kept for a Stop mid-round. */
    internal var ranResults: Map<String, Part.ToolResult> = emptyMap()
    internal var runningCall: String? = null

    /**
     * Stops the answer under way and ends its run now (1.0.98, the red team): what follows a Stop — a new conversation,
     * Fine Tuning's first message — finds Ai idle, instead of racing the cancelled run's end.
     */
    fun stop(keepProfiledCrew: Boolean = false) {
        // The person's Stop stops the conversation's agents too (O.1): nothing works on for an answer no one waits for.
        // A new conversation leaves a crew started under a profile working (REDTEAM R1): an overnight run is never cut by a
        // New chat. Its agents are headless (O.4b), reading the library, never the screen.
        if (!keepProfiledCrew || crews.profileOf(session?.id) == null) crews.stop(session?.id)
        // What was queued, and what a run took and never showed, goes back to the box first (2026-12): whatever the job is —
        // an answer, or a summary whose end would otherwise send it on.
        queueToBox()
        val j = job ?: return
        stopping = true
        j.cancel()
        finish(runToken, session?.id.orEmpty())
    }

    /**
     * [conversation]'s crew stopped from elsewhere than the panel, the phone or Claude at the desk: its agents, and its orchestrator
     * where that is answering in the panel, which would else go on and start others (B1399).
     */
    internal fun stopCrew(conversation: String) {
        if (session?.id == conversation && running) stop() else crews.stop(conversation)
    }

    /**
     * Every model round's tokens since the app started, all conversations together (Phase D step 2): an effects session
     * reads what a card cost as the difference between two of these (`FxMeter`). Never stored.
     */
    internal var spent: Usage = Usage()

    /** A new conversation, with the memory as it stands now. */
    fun newChat(mode: String = AiSession.MODE_CHAT) {
        h.neue.showBuilderAiGroups(false)
        // What the last one said goes with it; what its end says, from here on, stands over the new one (B729).
        notice = null
        stop(keepProfiledCrew = true)
        settleTuning()
        todos = emptyList()
        session?.let(::reflect)
        problem = null
        val connection = prefs.connection
        session = if (connection != null) begin(connection, mode) else null
        givesBack(null)
        historyOpen = false
    }

    /**
     * Build with Ai on Present (1.0.71): a fresh Present conversation, opened with what the
     * launcher learned, so the deck-profile skill begins with the answers it would ask for.
     */
    /**
     * Ai World (1.0.97): a question answered by experiment — a fresh world conversation, opened with the person's words,
     * worked in the World where they watch.
     */
    fun startWorld(question: String) {
        setOpen(true)
        if (prefs.connection == null) return
        newChat(AiSession.MODE_WORLD)
        send(question.trim())
    }

    fun buildPresentation(brief: PresentBrief) {
        setOpen(true)
        if (prefs.connection == null) return
        newChat(AiSession.MODE_PRESENT)
        send(brief.message())
    }

    /**
     * Restyle on Present (1.0.72): a fresh restyle conversation opened with the person's words, and
     * the picture they attached if any — the look changes, the content does not.
     */
    fun restyle(brief: RestyleBrief) {
        setOpen(true)
        if (prefs.connection == null) return
        newChat(AiSession.MODE_RESTYLE)
        send(brief.message())
    }

    // ---- a long conversation (1.0.47) --------------------------------------------

    /** The Context panel is open (1.0.56). */
    var contextOpen by mutableStateOf(false)

    /** A summary asked for (by Ai's `compact`, or while it was answering), made once the answer is done. */
    internal var pendingCompact: String? = null

    // ---- learning (phase 3) ----------------------------------------------------

    /** What Fine Tuning or a reflection changed in memory, waiting on the person's Keep or Undo. */
    var review by mutableStateOf<List<MemoryChange>?>(null)
        internal set
    internal var reviewBefore: Map<String, String?> = emptyMap()

    /** The siding plans written in the run under review, which no Undo of it takes back. */
    var reviewSided by mutableStateOf<List<String>>(emptyList())
        internal set

    /** The reviews a later one came before the person over (B732), the newest last: each is back once the one over it is answered. */
    internal val reviewsUnder = ArrayDeque<ReviewUnder>()

    /** The Fine Tuning launcher is open: which way, and how hard (1.0.48). */
    var tuneAsk by mutableStateOf(false)

    /** The way the launcher opens on, when something asked for one (Refactor, from the guide). */
    var tuneMode by mutableStateOf<String?>(null)

    /** Bumped when the open deck's book is written: the reader reads it again. */
    var bookVersion by h.bookChanges
        internal set

    /** Where the reader was in each deck's book: kept while the app runs (the boxes ticked are the person's marks, H.6). */
    val bookPlaces = HashMap<String, Int>()

    /** A block the reader opens a deck's book on once, found in the reader's own rows (the studio's `--reader-at`). */
    val bookLanding = HashMap<String, String>()

    /** The guide's size at the start of a Fine Tuning run, the run's room and its intensity's name; null outside one. */
    internal var guideStart: Triple<Int, Int, String>? = null

    /** What the person is told when this run ends, once it used all of its room in the guide (1.1.11); null while it has room. */
    internal var guideFilled: String? = null

    /** Learn About You's launcher is open. */
    var profileAsk by mutableStateOf(false)

    /** Finish asked Ai to file its report; the session ends when that answer does. */
    internal var wrapping = false

    /** The report Ai filed in this session, when it did (the host sets it). */
    var lastReport by mutableStateOf<SessionReport?>(null)

    /** The report shown at the session's end, beside what it learned (1.0.54). */
    var endReport by mutableStateOf<SessionReport?>(null)

    /** Library decks by id, for naming their guides and notes in the brain. */
    var deckNames by mutableStateOf<Map<String, String>>(emptyMap())

    /** Quick settings, from the model's name in the panel's head (1.0.54). */
    var quickOpen by mutableStateOf(false)

    /** The living document open over the page: a deck's guide or the person's profile (1.0.54). */
    var docOpen by mutableStateOf<LivingDoc?>(null)

    internal var tuneBefore: Map<String, String?>? = null

    /** What the run wrote in a deck's playbook, write by write (B1396): its review lists it, and Undo all takes it back. */
    internal val tuneWrote = mutableListOf<MemoryChange>()

    /** The siding plans the run wrote, in words: they are the deck's own, so the review says them and Undo all leaves them. */
    internal val tuneSided = linkedSetOf<String>()

    /** Study a course: a guide someone wrote, studied unattended in the person's browser (made when first asked for). */
    val courses by lazy { com.kaiharimoto.neue.ai.course.CourseStudies(this) }

    /** Ai's crews of agents (Phase O, O.1): one a conversation, the desk's alone. */
    val crews by lazy { com.kaiharimoto.neue.ai.crew.Crews(this) }

    /** The person's one-tap feedback (AUTONOMY §3): the desk's own controls and the phone's signed tap write it, nothing else. */
    val feedback by lazy { FeedbackStore(files) }

    /** The exam on a course's held-out replays (mastery's measure): sat on the person's word, its results kept per deck. */
    val exams by lazy { com.kaiharimoto.neue.ai.course.CourseExams(this) }

    /** Every DuelingBook replay kept on this computer, the courses' and the person's own (1.1.51). */
    val replays by lazy { com.kaiharimoto.neue.ai.course.ReplayShelf(this) }

    /** A conversation put on screen as it is, unsaved: the studio's pictures of the panel. */
    fun preview(sample: AiSession) {
        session = sample
    }

    fun open(id: String) {
        if (running) return
        h.neue.showBuilderAiGroups(false)
        // Another conversation opened: the agents of the one left stop (O.1's review: they read the new one's scope).
        // A crew under a profile works on (REDTEAM R1): its agents are headless (O.4b) and its end is said in the tray.
        if (session?.id != id && crews.profileOf(session?.id) == null) crews.stop(session?.id)
        if (session?.id != id) settleTuning()
        session?.takeIf { it.id != id }?.let(::reflect)
        stored(id)?.let {
            session = it
            givesBack(it.id, it.turns)
            problem = null
            // Its crew as the app left it (O.2b): agents the app closed under, stopped, each with Go on.
            crews.restore(it.id)
        }
        historyOpen = false
    }

    fun delete(id: String) {
        saves.drop(id)
        crews.reviews.delete(id)
        // A save already on its way would bring the file back: the deletion goes in after it.
        if (saves.has(id)) saves.put(id, null)
        // Nobody works on for a conversation that is gone, and nobody would see what it spends (B458).
        if (crews.here) crews.stop(id)
        if (session?.id == id) session = null
        unsent.forget(id)
        keepUnsent()
        sessionsRevision++
    }

    /** A new conversation; [query], the person's first words, says which of Ai's own notes are most relevant (1.1.9). */
    internal fun begin(connection: AiConnection, mode: String = AiSession.MODE_CHAT, query: String = ""): AiSession {
        val now = System.currentTimeMillis()
        val s = AiSession(
            id = UUID.randomUUID().toString(),
            createdAt = now,
            updatedAt = now,
            connection = connection.id,
            system = systemPrompt(connection, mode, query),
            mode = mode,
            voiceShown = voiceNow,
        )
        session = s
        // Begun on this desk: its root's outside reads are all written here from now (the review of G2, C).
        // Marked at once, so a spawn that follows sees it; its record's mark is written off the frame thread.
        if (crews.here) {
            crews.reviews.markHere(s.id)
            gave(s.id, KnowledgeReach.BEGINNING)
            scope.launch(Dispatchers.IO) { runCatching { crews.reviews.begunHere(s.id) } }
        }
        return s
    }

    /**
     * What of Ai's knowledge was put in front of a conversation and is not yet weighed for writes that wait there: its answer
     * begins with that ([weighGiven]), before it can write anything itself.
     */
    private val given = ArrayList<Pair<String, KnowledgeReach>>()

    internal fun gave(conversation: String, reach: KnowledgeReach) {
        if (crews.here) synchronized(given) { given += conversation to reach }
    }

    /** What [conversation] was given and rests on a write that waits taints its root ([CrewReviews.launder]). */
    internal suspend fun weighGiven(conversation: String) {
        val now = synchronized(given) { given.filter { it.first == conversation } }
        if (now.isEmpty()) return
        withContext(Dispatchers.IO) { now.map { it.second }.distinct().forEach { crews.reviews.launder(conversation, CrewEntry.ROOT, it) } }
        synchronized(given) { given.removeAll(now) }
    }

    /** The instructions a conversation starts with, frozen for its length. */
    fun systemPrompt(connection: AiConnection?, mode: String = AiSession.MODE_CHAT, query: String = ""): String {
        val wire = connection?.let { Providers.byId(it.provider)?.wire }
        return PromptBuilder.system(
            PromptBuilder.Setup(
                name = name,
                soul = files.soul(name),
                userMemory = files.entries(MemoryKind.USER),
                // Ai's own notes have no cap (1.1.11): the prompt holds what fits their room on this connection's model.
                agentMemory = promptMemory(MemoryKind.AGENT, null, "agent", query, on = connection),
                skillsIndex = Skills.index(skills()),
                device = when {
                    h.neue.phone -> "phone"
                    h.neue.touchFirst -> "tablet"
                    else -> "desktop"
                },
                viaMcp = wire == Wire.CLAUDE_CLI || wire == Wire.CODEX_CLI,
                missing = buildList {
                    if (PHASE < 2) addAll(listOf("reading tournament results from YGOPRODeck", "building a web of decks from the meta by itself"))
                    if (PHASE < 3) add("Fine Tuning, the interview about how the person prepares")
                },
                mode = mode,
                voice = ChessyVoice.section(voiceNow),
            ),
        )
    }

    /** Who answers, and how: Ai, Chessy, or Chessy with cat mode (`/catmode`). */
    internal val voiceNow: String get() = ChessyVoice.key(prefs.persona, prefs.catMode)

    fun skills(): List<Skill> = Skills.merge(BuiltInSkills.upTo(PHASE), files.ownSkills())

    internal fun commit(next: AiSession) {
        session = next
        save(next)
    }

    /**
     * Conversations saved one at a time, each one's newest last (1.0.92): saves launched side by side
     * could land out of order, an older turn written over a newer one. A null is a deletion, in turn.
     */
    private val saves = LatestWrites<String, AiSession?>(scope, Dispatchers.IO, wrote = ::told, lost = ::unkeptInLog) { id, s -> if (s == null) crews.reviews.delete(id) else files.saveSession(s) }

    /** The conversation whose last save failed: that is said once, until one of its saves is kept again (B1097). */
    private var unkept: String? = null

    private fun told(id: String, saved: AiSession?, why: Throwable?) {
        if (why == null) { if (unkept == id) unkept = null; return }
        if (unkept == id) return
        unkept = id
        val words = if (why is kotlinx.serialization.SerializationException) "it holds a number that no file can hold" else why.message ?: "the file could not be written"
        unkeptInLog(why)
        val title = saved?.title.orEmpty()
        h.neue.note = com.kaiharimoto.neue.Note("${if (title.isBlank()) "A conversation" else "The conversation “$title”"} could not be saved: $words")
    }

    /** By its kind alone, as it fails: at a closing it is before the last line, and there is nobody to tell any more. */
    private fun unkeptInLog(why: Throwable) = com.kaiharimoto.neue.platform.DiagnosticLog.event("a conversation could not be saved: ${why::class.simpleName}")

    /** Saves [s] behind whatever is being saved now. */
    internal fun save(s: AiSession) = saves.put(s.id, s)

    /** Done once [flushSaves] has written them all: the app that closes holds the thread the saves are otherwise waited for on. */
    private val flushed = CompletableDeferred<Unit>()

    /** Waits until every conversation saved so far is on the disk; a test may hold it. */
    internal var saved: suspend () -> Unit = {
        val settled = scope.launch(Dispatchers.Main) { saves.settle() }
        select<Unit> {
            settled.onJoin {}
            flushed.onJoin {}
        }
    }

    /** Every conversation saved so far written on [off], for the app that closes on the thread these saves are made on (B478). */
    internal fun flushSaves(off: CoroutineScope): Job = saves.flush(off).also { it.invokeOnCompletion { flushed.complete(Unit) } }

    /** A saved conversation, the newest copy: one still on its way to the disk before the file. */
    internal fun stored(id: String): AiSession? = if (saves.has(id)) saves.pending(id) else files.loadSession(id)

    /**
     * The conversation kept as [file] was gone on with on another device, and has come as [bytes]: put on screen where it is the one
     * there, so that the next message is said after it and not over it. False where it may not take the file's place yet: Ai works in
     * it, or it holds what its file does not.
     */
    internal fun cameElsewhere(file: String, bytes: ByteArray): Boolean {
        val on = session?.takeIf { AiMemory.safeId(it.id) == file } ?: return !saves.has(file)
        if (running || saves.has(on.id) || !files.isAsKept(on)) return false
        session = files.sessionOf(bytes.decodeToString()) ?: return false
        return true
    }

    /** Nothing waiting to be saved is saved after all (everything is being forgotten). */
    internal fun forgetSaves() = saves.dropAll()

    // ---- waiting on the person -------------------------------------------------

    /** Whether the person said yes to [c]. One whose time ends ([stands]) while another stands before it is gone on without all the same. */
    suspend fun ask(c: Confirm): Boolean {
        c.run = currentCoroutineContext()[RootCall]?.run { conversation.orEmpty() }
        synchronized(cards) { cards += c }
        val yes = try {
            stands {
                coroutineScope {
                    // Shown once it is its turn. Answered before that ([noToCards]), it is over at once, and never shown.
                    val shows = launch(start = CoroutineStart.UNDISPATCHED) {
                        confirmQueue.withLock {
                            confirm = c
                            h.neue.update { it.copy(ai = it.ai.copy(panelOpen = true)) }
                            try {
                                c.answer.join()
                            } finally {
                                if (confirm === c) confirm = null
                            }
                        }
                    }
                    try {
                        c.answer.await()
                    } finally {
                        shows.cancel()
                    }
                }
            }
        } finally {
            synchronized(cards) { cards -= c }
        }
        if (yes == null) currentCoroutineContext()[RootCall]?.lapsed = c
        return yes == true
    }

    /**
     * One card at a time, each waiting its turn (O.2a's review, 4): a crew's budget question asked while the conversation's
     * own Ask-first card waits would have taken its one place, and the conversation would have waited for ever.
     */
    private val confirmQueue = Mutex()

    /** Every card asked and not answered yet, the one on the screen and those behind it. */
    private val cards = mutableListOf<Confirm>()

    /**
     * No to the cards that the run of [conversation] asked, which is over, those waiting their turn included; to every card where that
     * is null. What another swarm, a schedule or a study asks beside a run stands: it was answered no as any run ended, and that
     * swarm stopped by itself, as if the person had said so.
     */
    internal fun noToCards(conversation: String?) {
        val over = synchronized(cards) { cards.filter { conversation == null || it.run == conversation } }
        over.forEach { it.reply(false) }
        if (confirm in over) confirm = null
    }

    /**
     * A question that ended before its answer was sent — the turn stopped, a connection dropped —
     * gives what was typed to the message box, so none of it is lost (1.0.63).
     */
    internal fun keepUnsent(q: Question) {
        if (q.answer.isCompleted) return
        val unsent = (q.picked + listOfNotNull(q.typed.trim().takeIf { it.isNotEmpty() })).joinToString("; ")
        if (unsent.isBlank()) return
        draft = listOf(draft.trim(), unsent).filter { it.isNotEmpty() }.joinToString("\n")
        notice = "Your answer was not sent before the question closed: it is in the box below, to send."
        focusTick++
    }

    /** How long a question of an unattended run stands; a test's is shorter. */
    internal var standsMs = Assumptions.STANDS_MS

    /**
     * [answer], waited for: as long as it takes, and for a call of an unattended run's own ([RootCall]) no longer than [standsMs], or one question
     * would hold the whole night. Null where nobody came.
     */
    private suspend fun <T : Any> stands(answer: suspend () -> T): T? {
        val run = currentCoroutineContext()[RootCall]?.conversation?.takeIf { crews.budgeted(it) != null }
        return if (run == null || crews.profileOf(run)?.asksNearEnd != false) answer() else withTimeoutOrNull(standsMs) { answer() }
    }

    /** The person's words; null where nobody answered in the time it had ([stands]). */
    suspend fun ask(q: Question): String? {
        question = q
        // At the duel table the question stands in the log's foot, not the side panel (1.0.80).
        if (session?.mode != AiSession.MODE_DUEL || h.neue.page != com.kaiharimoto.neue.Page.DUEL) h.neue.update { it.copy(ai = it.ai.copy(panelOpen = true)) }
        return try {
            stands { q.answer.await() }
        } finally {
            keepUnsent(q)
            if (question === q) question = null
        }
    }

    /** A tool's line while it runs. */
    internal fun working(line: String?) {
        working = line
    }

    /** A tool that ran through MCP, for the chat (the CLI's own history holds its traffic). */
    internal fun activity(line: Part.Activity) {
        if (backend?.second?.runsOwnLoop == true) activity = activity + line
    }

    /** The conversation last written in, and what it was about then: of this run of the app, as a conversation keeps none of it. */
    internal var stood: Pair<String, Stood>? = null

    /** A rename the conversation on screen has not been told of yet. */
    internal var renamedTo: String? = null

    init {
        // What was written to no conversation yet.
        givesBack(null)
        // While it works, on a phone or a tablet, a foreground service keeps the app's process and
        // its connection alive out of sight (1.0.61): Android freezes a background app within
        // seconds, and some phones cut its network, which ended the answer mid-sentence.
        scope.launch {
            androidx.compose.runtime.snapshotFlow { (running || checking) to (working ?: status) }
                .collect { (on, doing) ->
                    val (title, line) = WorkNotice.working(name, doing)
                    Platform.working(on, title, line)
                }
        }
    }

    companion object {
        /** What a write for a deck that is not in the library is answered (B1303). */
        internal const val DECK_IS_GONE = "That deck is not in the library any more, so nothing is kept for it: nothing was written."

        /** A reply's first line in plain words, for the bar: no markdown, no card brackets. */
        fun firstLine(text: String): String = text.lineSequence()
            .map { it.trim().trimStart('#', '-', '*', '>', ' ').replace("[[", "").replace("]]", "").replace("**", "").replace("`", "").trim() }
            .firstOrNull { it.isNotEmpty() && !it.startsWith("|") }
            .orEmpty()
            .take(160)

        /** The phase this build ships: 1, the harness; 2, the meta; 3, learning. */
        const val PHASE = 3

        /** How many messages a conversation needs before it is reflected on. */
        const val REFLECT_AFTER = 4
    }
}

/** A living document Ai keeps and the person reads (1.0.54): a deck's guide, or the person's profile. */
sealed interface LivingDoc {
    data class Guide(val deckId: String, val deckName: String) : LivingDoc
    data object Profile : LivingDoc
}
