package com.kaiharimoto.neue.ai.course

import kotlinx.coroutines.NonCancellable
import com.kaiharimoto.mastertool.core.ai.crew.StudyClaims
import com.kaiharimoto.mastertool.core.ai.BlindWork
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.ai.course.DbReplay
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.mastertool.core.ai.course.ReplayStats
import com.kaiharimoto.mastertool.core.ai.course.StudyRetry
import com.kaiharimoto.mastertool.core.ai.exam.AuthorExam
import com.kaiharimoto.mastertool.core.ai.exam.ExamAuthor
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamBrief
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.guideForPrompt
import com.kaiharimoto.neue.ai.playbook
import com.kaiharimoto.neue.duel.tableGuide
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The exam, sat ([AuthorExam]): every held-out replay of a course turned into the author's turns, a few dozen of them asked —
 * the same ones each time — each in a conversation of its own with what Ai learned and nothing of the duel's future, its
 * answer graded by the app against the author's plays. Kept per deck in `ai/exams/<deck>.json`, each sitting with the
 * model, the effort and how much Ai knew, so the next one says what changed. The person watches it on the monitor.
 *
 * Wave 1 (2026-11): each position shows the author's hand as far as the record does ([AuthorExam.points] with the replay's
 * own document), sittings are of a version ([ExamRun.VERSION]) and never mix with another's, and **the control** sits the
 * same positions with nothing learned — no playbook, no guide — so a sitting says what study added, tested ([ExamLog.compare]).
 */
class CourseExams(private val ai: AiState) {
    var running by mutableStateOf(false)
        private set

    /** What the exam is doing, or how the last sitting went. */
    var line by mutableStateOf("")
        private set

    /** The course [line] is about: another course's strip never shows it (1.1.47). */
    var lineCourse by mutableStateOf("")
        private set

    /** The sitting going, or the last one, is the control (wave 1, 2026-11). */
    var control by mutableStateOf(false)
        private set

    private var job: Job? = null
    private val files get() = ai.files
    private val monitor get() = ai.courses.monitor

    fun results(deckId: String): List<ExamRun> = ExamLog.read(files.read(ExamLog.path(deckId)))

    /** The replays of [course] read so far, parsed, each with the document it was read from (the exam's table is read off it). */
    private fun read(course: Course): List<Triple<ReplayRef, DbReplay, String>> = course.replays
        .filter { it.state == Chapter.State.READ || it.state == Chapter.State.NOTED }
        .mapNotNull { r -> files.read(CoursePaths.replayRaw(course.id, r.n))?.let { raw -> DbReplays.parse(raw)?.let { Triple(r, it, raw) } } }

    /** The latest sitting of [course] of the kind asked: the learned exam's, or the control's. */
    fun last(course: Course, control: Boolean): ExamRun? =
        results(course.deckId).lastOrNull { (it.course == course.id || it.course.isBlank()) && it.control == control }

    /** The positions [course]'s exam asks and the author they are asked of; none until a held-out replay has been read. */
    fun positions(course: Course): Pair<String?, List<AuthorExam.Point>> {
        val parsed = read(course)
        val all = parsed.map { (r, d, _) -> ReplayStats.Entry(r.n, r.chapter, d) }
        // The course's author when they play under that name; else the player in the most replays, and only with a lead —
        // a tie is no author, never the alphabet's choice (1.1.47).
        val named = course.author.takeIf { it.isNotBlank() }?.let { a -> parsed.flatMap { it.second.players }.firstOrNull { it.equals(a, ignoreCase = true) } }
        val author = named ?: ExamAuthor.lead(all.filter { r -> parsed.any { it.first.n == r.n && !it.first.exam } }) ?: ExamAuthor.lead(all)
            ?: return null to emptyList()
        // Never a duel the study read through another course of the deck (1.1.52): it would be remembered, not worked out.
        val studied = ai.courses.studiedIds(course)
        val points = parsed.filter { it.first.exam && DbReplays.id(it.first.url) !in studied }.flatMap { (r, d, raw) -> AuthorExam.points(r.n, d, author, raw) }
        return author to AuthorExam.pick(points)
    }

    /** Why [course]'s exam cannot be sat now, or null. */
    fun refusal(course: Course): String? = when {
        ai.courses.running || ai.courses.awaitingLogin -> "The study is going: the exam waits until it is paused or done, so it asks one state of knowledge."
        // Codex's sandbox reads files, and the held-out replays are on this computer (1.1.47): the shared refusal (BlindWork).
        else -> BlindWork.refusal(ai.prefs.connection?.provider, "The exam")
    }

    /** The deck a sitting runs on now, or null: what Heavy Swarm's Keep and units wait on (the X.5 review). */
    @Volatile
    internal var sittingDeck: String? = null

    /** Whether a sitting of [deck]'s exam runs now. */
    fun sitsOn(deck: String): Boolean = sittingDeck == deck

    /** The deck [job] is a sitting of. */
    private var jobDeck = ""

    /** The deck [deckId] was deleted (B342): a sitting of its exam ends. The job to wait for, or null when none is going. */
    internal fun deckGone(deckId: String): Job? = job?.takeIf { jobDeck == deckId && !it.isCompleted }?.also { it.cancel() }

    /** Sits [course]'s exam; [control]: the control, the same positions with nothing learned. */
    fun start(course: Course, control: Boolean = false) {
        if (running) return
        lineCourse = course.id
        this.control = control
        refusal(course)?.let { line = it; return }
        running = true
        line = if (control) "Starting the control…" else "Starting the exam…"
        // On the crews' board (slice h): the exam reads the deck's playbook and guide, so it never sits while a study, a
        // sleep or a crew's worker writes them.
        val holder = "exam/${course.id}"
        jobDeck = course.deckId
        job = ai.scope.launch {
            ai.crews.jobsAlive += holder
            ai.crews.board.take(holder, StudyClaims.exam(course.deckId), wait = false)?.let { why ->
                ai.crews.jobsAlive -= holder
                line = "The exam waits: $why."
                running = false
                return@launch
            }
            sittingDeck = course.deckId
            try {
                withContext(Dispatchers.IO) { sit(course, control) }
            } catch (c: CancellationException) {
                line = "The exam was stopped."
                throw c
            } catch (t: Throwable) {
                line = "The exam stopped: ${t.message ?: t::class.simpleName}"
            } finally {
                withContext(NonCancellable) { ai.crews.board.release(holder) }
                ai.crews.jobsAlive -= holder
                sittingDeck = null
                running = false
            }
        }.also { j ->
            ai.backgroundJobs.removeAll { it.isCompleted }
            ai.backgroundJobs += j
        }
    }

    fun stop() {
        job?.cancel()
    }

    private suspend fun sit(course: Course, control: Boolean) {
        val (author, points) = positions(course)
        if (author == null) {
            line = "No held-out replay has been read yet, or no one player is in most of them: the exam is ready once the study has read more."
            return
        }
        if (points.isEmpty()) {
            line = "The held-out replays read so far have no turn of $author's that plays a card: nothing to ask yet."
            return
        }
        val connection = ai.prefs.connection ?: error("${ai.name} has no connection set up.")
        val provider = Providers.byId(connection.provider)
        val strength = ai.h.neue.prefs.duel.aiStrength
        val effort = DuelPrefs.effort(strength, provider?.efforts.orEmpty(), ai.prefs.effort.ifBlank { provider?.defaultEffort.orEmpty() })
        // The control is told nothing learned and offered no playbook (wave 1, 2026-11): what it plays is the deck's cards and
        // the rules alone, the measure the learned sitting is held against.
        val guide = if (control) "" else tableGuide(ai.guideForPrompt(course.deckId))
        val system = ExamBrief.system(ai.name, files.soul(ai.name), course.deckName, guide, control)
        val allowed = ExamBrief.toolsFor(control)
        val offered = ai.tools.filter { it.name in allowed } + ExamBrief.answer
        val started = System.currentTimeMillis()
        val version = ExamRun.VERSION
        val what = if (control) "Control" else "Exam"
        // One sitting per course (1.1.52: per deck, so two courses of one deck overwrote each other's); the deck's old file is
        // read when the course's own has nothing. The control has its own, and no old one: none was ever kept.
        val sitting = ExamLog.sitting(course.deckId, course.id, control)
        val oldSitting = ExamLog.oldSitting(course.deckId)
        // What it knows as it sits: a sitting goes on only with the same course, model, thought and knowledge (1.1.47). The
        // control knows nothing, so more study since never sets its sitting aside.
        val playbook = if (control) 0 else ai.playbook(course.deckId)?.size ?: 0
        val guideSize = if (control) 0 else ai.guideForPrompt(course.deckId).length
        // A sitting stopped before goes on from the next position (1.1.46), with the same model, thought and exam; one set aside
        // is said so on the monitor, never dropped in silence.
        val kept = files.readToChange(sitting)
        val found = if (control) ExamLog.readSitting(kept) else ExamLog.readSitting(kept, files.read(oldSitting))
        ExamLog.afresh(found, course.deckId, connection.model, effort, course.id, playbook, guideSize, version, control)
            // Only this course's own answers set aside are said: the deck's old file may be another course's.
            ?.takeIf { found != null && found.answers.isNotEmpty() && found.course == course.id }
            ?.let { why -> monitor.note("exam", what.lowercase(), "Begins again", why) }
        val answers = ArrayList(
            ExamLog.resume(found, course.deckId, connection.model, effort, points.map { it.id }, course.id, playbook, guideSize, version, control),
        )
        fun keep() = files.write(
            sitting,
            ExamLog.writeSitting(
                ExamRun(
                    at = started, deckId = course.deckId, course = course.id, model = connection.model, effort = effort, playbook = playbook,
                    guide = guideSize, answers = answers.toList(), version = version, control = control,
                ),
            ),
        )
        var k = 0
        var tries = 0
        // not ambient: an exam sitting, a held-out position at a time, until every one is answered
        while (k < points.size) {
            val p = points[k]
            if (answers.any { it.id == p.id }) {
                k++
                continue
            }
            line = "$what: position ${k + 1} of ${points.size} — replay ${p.replay}, game ${p.game}, turn ${p.turn}"
            monitor.reading("$what · replay ${p.replay}, game ${p.game}, turn ${p.turn} (as $author saw it)", p.context, "exam")
            var given: Pair<List<String>, String>? = null
            // The sitting's connection is pinned as it began (the X.5 review, BlindWork): a change mid-sitting stops it here,
            // its answers so far kept, never the rest run on another model under this one's name.
            BlindWork.pinRefusal(connection.id, connection.model, ai.prefs.connection?.id, ai.prefs.connection?.model, ai.prefs.connection?.provider, "The ${what.lowercase()}")?.let { why ->
                line = why
                return
            }
            try {
                ai.studyStep(
                    course.id, course.deckId, course.deckName, system, ExamBrief.ask(p), offered, effort, DuelPrefs.steps(strength, STEPS),
                    monitor = monitor,
                    local = { call ->
                        if (call.name.removePrefix("mcp__neue__") != ExamBrief.answer.name) null
                        else {
                            val plays = ToolArgs.objects(call.input, "plays").mapNotNull { ToolArgs.string(it, "card")?.trim()?.takeIf { c -> c.isNotEmpty() } }
                            given = plays to ToolArgs.string(call.input, "why").orEmpty()
                            Part.ToolResult(call.id, call.name, "Answer kept. That is all for this position.")
                        }
                    },
                )
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                // Stopped by the model or the network: the same position again after a wait, never counted as missed.
                if (given == null) {
                    val why = t.message ?: t::class.simpleName.orEmpty()
                    val kind = StudyRetry.kind(why, (t as? StepFailed)?.auth == true)
                    tries++
                    if (StudyRetry.givesUp(kind, tries)) {
                        line = "The ${what.lowercase()} stopped at position ${k + 1} of ${points.size}: $why. " +
                            (if (control) "Sit the control again" else "Take the exam again") + " to go on from there."
                        return
                    }
                    val wait = StudyRetry.waitMs(tries)
                    line = "$what, position ${k + 1} of ${points.size}: " + StudyRetry.note(why, wait / 60_000)
                    delay(wait)
                    continue
                }
            }
            tries = 0
            val target = p.cards
            val g = given
            val hand = p.hand?.named
            val a = if (g == null) {
                ExamAnswer(p.id, p.replay, p.game, p.turn, target, missed = true, hand = hand)
            } else {
                // Graded with the hand the position showed and the author's whole turn (wave 1, 2026-11).
                val graded = AuthorExam.grade(target, g.first, hand, p.played)
                ExamAnswer(
                    p.id, p.replay, p.game, p.turn, target, g.first, graded.first, graded.recall, graded.precision, g.second.take(800),
                    order = graded.order, heldBack = graded.heldBack, hand = hand,
                )
            }
            answers += a
            keep()
            k++
            monitor.note(
                "exam", "replay ${p.replay}, game ${p.game}, turn ${p.turn}",
                if (a.missed) "No answer" else if (a.first) "Same first play as the author" else "A different first play",
                "${ai.name}: ${a.answer.joinToString(" → ").ifBlank { "—" }}\n$author: ${target.joinToString(" → ")}" +
                    (p.hand?.let { "\nHand shown: ${it.words()}" } ?: "") + (if (a.why.isNotBlank()) "\nWhy: ${a.why}" else ""),
            )
        }
        // In the positions' order, whichever sitting answered them.
        val order = points.map { it.id }
        val run = ExamRun(
            at = System.currentTimeMillis(), deckId = course.deckId, course = course.id, model = connection.model, effort = effort,
            playbook = playbook, guide = guideSize, answers = answers.sortedBy { order.indexOf(it.id) }, version = version, control = control,
        )
        val before = files.readToChange(ExamLog.path(course.deckId), ExamLog::readOrNull)
        files.write(ExamLog.path(course.deckId), ExamLog.write(before + run))
        files.file(sitting).delete()
        // The old per-deck sitting, when it was this course's, is done with too (it never held a control).
        if (!control && ExamLog.readSitting(files.read(oldSitting))?.course == course.id) files.file(oldSitting).delete()
        // Compared with this course's last sitting of its kind (one from before 1.1.47 named no course) — of this exam when
        // there is one, else the last, which says the two do not compare — and with the latest of the other kind.
        val mine = before.filter { it.course == course.id || it.course.isBlank() }
        val last = mine.lastOrNull { it.control == control && it.version == version } ?: mine.lastOrNull { it.control == control }
        val other = mine.lastOrNull { it.control != control && it.version == version }
        line = ExamLog.compare(run, last, other)
    }

    companion object {
        /** Rounds a position may take at Fast; Strong and Max take more (`DuelPrefs.steps`). */
        const val STEPS = 12
    }
}
