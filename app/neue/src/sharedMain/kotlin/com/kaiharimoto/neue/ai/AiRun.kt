package com.kaiharimoto.neue.ai

import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import com.kaiharimoto.mastertool.core.ai.cli.CliWeb
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import kotlinx.coroutines.NonCancellable
import com.kaiharimoto.mastertool.core.ai.crew.StudyClaims
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.advisor.Advisor
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.cli.CliCarry
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.WorkNotice
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.vision.Vision
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.launch
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.course.StudyRetry
import kotlin.coroutines.EmptyCoroutineContext

// Ai's run, from a message sent to the answer's end (H.3, moved out of `AiState.kt` unchanged): the loop started on the
// conversation and its connection, and everything settled once it ends or is stopped. The state stays in `AiState`.

/**
 * Starts the answer; false when it could not (no backend), so a caller never counts a cue that went nowhere. [correction]:
 * the fact-check's correction (1.0.58) — at the duel table a word to the player, offered and answered only
 * [AiTools.DUEL_WORDS] (the red team's R11): it moves, peeks and watches nothing.
 */
internal fun AiState.respond(start: AiSession, connection: AiConnection, correction: Boolean = false): Boolean {
    // A word to Claude only from the run of a conversation Claude opened, carried in its context (the review of S5, finding 4).
    val line = claudeLine(start)
    // On a plan's command-line app, that run reaches the app's tools through an MCP server of its own (the second review,
    // L6): the line is granted by which server a call came in on, never by a global the panel's shared server reads — a CLI
    // process outliving a stopped run, or its own helpers, can never speak as the conversation.
    val lineTools = if (line && runsAsCli(connection)) {
        ownMcp(ToolTiers.offered(tools, prefs, connection)) { call -> withContext(Dispatchers.Main + ClaudeLine(start.id)) { host.run(call) } }
    } else null
    val model = runCatching { if (lineTools != null) newBackend(connection, lineTools) else backendFor(connection) }.getOrElse {
        lineTools?.stop()
        problem = (it.message ?: "Could not connect.") to true
        return false
    }
    running = true
    handed = false
    cutShort = false
    passes = false
    queueMidRun = model.takesQueueMidRun
    runConnection = connection
    consultsInRun = 0
    clearWritten()
    reasoning = ""
    activity = emptyList()
    val provider = Providers.byId(connection.provider)
    val intensity = TuneIntensity.of(prefs.tuneIntensity)
    // A study runs as long and thinks as hard as its intensity says; an interview needs rounds for its questions.
    val studies = start.mode == AiSession.MODE_STUDY || start.mode == AiSession.MODE_PRINCIPLES || start.mode == AiSession.MODE_REFACTOR || start.mode == AiSession.MODE_WRITE || start.mode == AiSession.MODE_SEMINAR
    val effort = when {
        studies -> intensity.effort
        // At the table Ai plays at the table's strength (mastery, 1.1.43; kai: strong by default — it was low, 1.0.85).
        start.mode == AiSession.MODE_DUEL -> DuelPrefs.effort(h.neue.prefs.duel.aiStrength, provider?.efforts.orEmpty(), prefs.effort.ifBlank { provider?.defaultEffort.orEmpty() })
        else -> prefs.effort.ifBlank { provider?.defaultEffort.orEmpty() }
    }
    val steps = when (start.mode) {
        AiSession.MODE_STUDY, AiSession.MODE_PRINCIPLES, AiSession.MODE_REFACTOR -> intensity.steps
        // A book is written a chapter at a time, each read up on first: twice a study's rounds.
        AiSession.MODE_WRITE -> intensity.steps * 2
        // A seminar of an hour is many parts, each read and written up: twice a study's rounds.
        AiSession.MODE_SEMINAR -> intensity.steps * 2
        AiSession.MODE_TUNE, AiSession.MODE_PROFILE -> intensity.questions * 3 + 8
        // An experiment is write, run, read, fix, show — several rounds a question (1.0.97).
        AiSession.MODE_WORLD -> AgentLoop.MAX_STEPS * 2
        // Writing effects (Phase D step 2): read, write, check and repair, a card at a time.
        AiSession.MODE_EFFECTS -> AgentLoop.MAX_STEPS * 3
        // Thinking hard at the table is reading more before moving: the playbook, the course, the cards.
        AiSession.MODE_DUEL -> DuelPrefs.steps(h.neue.prefs.duel.aiStrength, AgentLoop.MAX_STEPS)
        // A crew's root takes its rounds from its profile (G1, IMPROVEMENTS #12): an overnight answer is not 24 rounds long.
        // Only while its run counts them (B1302).
        else -> crews.budgeted(start.id)?.takeIf { it.limited == null }?.let { crews.profileOf(start.id) }?.sanitised()?.rootRounds ?: AgentLoop.MAX_STEPS
    }
    // A matchup learned with the deck (wave 1) is a second study in the same run: half as many rounds again.
    val matchupRounds = if (start.againstId != null && start.mode in AiSession.DECK_MODES) (if (start.mode == AiSession.MODE_TUNE) intensity.questions * 2 else intensity.steps / 2) else 0
    val budget = if (model.runsOwnLoop) 0 else budgetFor(connection)
    // A correction at the table looks and talks; what it was not offered is refused if it is called anyway.
    val wordsOnly = correction && start.mode == AiSession.MODE_DUEL
    val runner = ToolRunner { call ->
        if (wordsOnly && call.name.removePrefix("mcp__neue__") !in AiTools.DUEL_WORDS) {
            Part.ToolResult(call.id, call.name, "A correction is a word to the player: it moves, peeks and watches nothing on the table.", isError = true)
        } else {
            host.run(call)
        }
    }
    // This run's own token and conversation (1.0.98, the red team): a Stop ends it at once, and its coroutine's
    // late end can then touch neither a newer run nor a newer conversation.
    val token = ++runToken
    crews.letsLook(start.id)
    val runSession = start.id
    ranResults = emptyMap()
    runningCall = null
    // A self-study run as a crew (h2c, behind `studyAsCrew`): its conversation's crew holds it to Study's profile for its deck,
    // and each run holds the study's claims on the board, so a sleep, an exam or a worker on the deck never writes beside it.
    // A holder of this run's own (the review of 46658159): Stop and a quick resend overlap, and the old run's cleanup must
    // let go of its claims only, never the new run's.
    val studyHolder = tuneCrew(start)?.let { "$it#$token" }
    job = scope.launch(if (line) ClaudeLine(start.id) else EmptyCoroutineContext) {
        try {
            if (studyHolder != null) {
                crews.jobsAlive += studyHolder
                crews.board.take(studyHolder, StudyClaims.study(start.deckId.orEmpty()), wait = false)?.let { why ->
                    crews.jobsAlive -= studyHolder
                    problem = "The study waits: $why." to false
                    return@launch
                }
            }
            // A crew's root begins its answer: working time on the crew's clock (O.2b).
            crews.rootBusy(start.id)
            // Past most of the model's window, the oldest turns become a summary first (1.0.47).
            val ready = if (budget > 0) summarizedIfLong(start, model, connection, budget) else start
            // What it was told of Ai's knowledge, weighed before it can write: a write of another conversation's may wait there.
            weighGiven(start.id)
            // What the mode closes is never offered (`AiTools.barredIn`): the decks while Ai learns one or the person,
            // and from first principles (1.0.54) the web and the community's lists too.
            // A tier the person turned off is never offered either (H.4, `ToolTiers`).
            // A crew's root is offered what its profile lets it reach (IMPROVEMENTS #74): nothing outward where the outward tier
            // is off, nothing that brings outside words in where it reads inside only. The host refuses the rest besides.
            val profile = if (crews.here) crews.profileOf(start.id) else null
            val offered = ToolTiers.offered(
                when (start.mode) {
                    // At the table, the table's tools only (1.0.85): the rest cost every round thousands of tokens.
                    AiSession.MODE_DUEL -> tools.filter { it.name in (if (wordsOnly) AiTools.DUEL_WORDS else AiTools.DUEL) }
                    else -> AiTools.barredIn(start.mode).let { barred -> tools.filter { it.name !in barred } }
                }.filter { line || it.name !in ClaudeTools.names },
                prefs,
                connection,
            ).filter { spec -> profile == null || profile.offersOutward(spec, prefs, connection) }
            // The pictures' bytes, read from their files just now: they are never kept in the conversation.
            // The provider's own web search and fetch only when the outside is allowed without asking (the red team, 2026-10).
            // Anthropic's advisor (O.3b): the connection's choice on a valid, priced pair — never at the table, where a seat's
            // backend stays as it was — and once sent, the same on every later request of the conversation (set once).
            val advisor = Advisor.offer(connection.provider, connection.model, connection.advisor, start.advisor, mode = start.mode, answered = start.turns.any { it.role == Role.ASSISTANT }) { m -> Prices.of(connection, m) != null }
            if (advisor != null && start.advisor != advisor) session?.takeIf { it.id == start.id }?.let { commit(it.copy(advisor = advisor)) }
            val request = TurnRequest(
                ready.system, files.hydrate(ready.sent), offered, connection.model, effort, ready.resume,
                serverWeb = profile?.serverWeb(prefs, connection) ?: ToolTiers.serverWeb(prefs, connection),
                advisor = advisor,
            )
            // A model that searches by itself says nothing of it: its crew's root is marked from its start, as an agent is.
            if (crews.here && CliWeb.byItself(connection.model)) {
                withContext(Dispatchers.IO) { crews.reviews.taint(start.id, CrewEntry.ROOT, listOf(Taint.PROVIDER_WEB)) }
            }
            AgentLoop(model, runner, maxSteps = steps + matchupRounds, now = System::currentTimeMillis, budget = budget, inbox = { takeQueued(runSession) }).run(request).tracedFor(this@respond, start.mode.ifEmpty { "chat" }, start.id, connection).collect { event ->
                when (event) {
                    is AgentEvent.Text -> appendWritten(event.delta)
                    is AgentEvent.Reasoning -> reasoning += event.delta
                    is AgentEvent.Status -> status = event.text
                    is AgentEvent.Retrying -> reasoning = ""
                    is AgentEvent.Notice -> notice = event.text
                    is AgentEvent.Session -> session?.let { commit(it.copy(resume = event.id)) }
                    // Kept at once: a Stop, or the app's end, a moment later must find it so.
                    is AgentEvent.Taken -> session?.let { commit(it.copy(turns = CliCarry.taken(it.turns, event.left))) }
                    // The host reports its own line as it runs; the call and its result are kept for a Stop between calls.
                    is AgentEvent.ToolRunning -> runningCall = event.call.id
                    is AgentEvent.ToolDone -> {
                        ranResults = ranResults + (event.result.id to event.result)
                        runningCall = null
                    }
                    is AgentEvent.ToolSeen -> {
                        activity = activity + Part.Activity(event.name, event.summary)
                        // The provider's own web or a command-line app's own reach never passes through the app: the root that
                        // ran it is tainted by it (REDTEAM X2, S5), as an agent offered the provider's web is from its start.
                        if (crews.here) withContext(Dispatchers.IO) { crews.reviews.providerRan(start.id, CrewEntry.ROOT, event.name, event.summary) }
                    }
                    is AgentEvent.Appended -> {
                        // What it thought, kept in front of what it said, for the chat alone (1.0.47).
                        val thought = reasoning.trim().takeIf { it.isNotEmpty() && event.turn.role == Role.ASSISTANT }?.let { listOf(Part.Reasoning(it)) }.orEmpty()
                        // Lines of what it did on the provider's side (a CLI's tools, Anthropic's web search).
                        val turn = if (activity.isNotEmpty() && event.turn.role == Role.ASSISTANT) {
                            event.turn.copy(parts = thought + activity + event.turn.parts)
                        } else if (thought.isNotEmpty()) {
                            event.turn.copy(parts = thought + event.turn.parts)
                        } else {
                            event.turn
                        }
                        if (turn.role == Role.ASSISTANT) {
                            clearWritten()
                            reasoning = ""
                        }
                        // A batch the run took from the queue is in the conversation now (2026-12): no longer in flight.
                        if (turn.hasQueued) delivered()
                        // The person's words a CLI read mid-run (2026-12) leave its lines for the answer they lead to.
                        if (turn.role == Role.ASSISTANT || turn.isToolResults) activity = emptyList()
                        session?.let { commit(it.copy(turns = if (turn.role == Role.ASSISTANT) CliCarry.answered(it.turns, turn) else it.turns + turn, updatedAt = System.currentTimeMillis())) }
                    }
                    // What the model read this round is how full the window is now (1.0.56).
                    is AgentEvent.Round -> {
                        // Its provider answers: a wait for it from here on is the first again.
                        crews.waitsInRow.remove(start.id)
                        if (event.served.isNotBlank()) served = Triple(connection.id, connection.model, event.served)
                        // Every round's tokens, all told: what a written effect cost is read off this (Phase D step 2).
                        spent += event.usage
                        // A crew's root spends from the crew's budget (O.2), read before its next tool (inline, never launched).
                        crews.rootSpent(start.id, event.usage, connection)
                        // Counted as it is spent: a run stopped or failed used what it used (B460).
                        session?.let { commit(it.copy(usage = it.usage + event.usage, context = if (event.measured) event.usage.window else it.context)) }
                    }
                    is AgentEvent.Done -> {
                        if (event.served.isNotBlank()) served = Triple(connection.id, connection.model, event.served)
                        cutShort = event.outOfSteps
                    }
                    is AgentEvent.Failed -> {
                        passes = StudyRetry.kind(event.message, event.auth, event.retryable) == StudyRetry.Kind.WAIT
                        // A model that cannot see, sent a picture, says so in its own words; say it plainly.
                        val blind = start.turns.any { t -> t.images.isNotEmpty() } && Vision.refused(event.message)
                        problem = (if (blind) Vision.REFUSED else event.message) to event.auth
                    }
                }
            }
        } finally {
            // The run's own MCP server and backend end with it.
            lineTools?.let { tools -> runCatching { tools.stop() }; closeBackend(model) }
            if (studyHolder != null) withContext(NonCancellable) {
                crews.board.release(studyHolder)
                crews.jobsAlive -= studyHolder
            }
            finish(token, runSession)
        }
    }
    return true
}

/**
 * h2c (`O.md` §14.31): a Fine Tuning self-study — studied or from first principles, with a matchup or without — run as a
 * crew when `AiPrefs.studyAsCrew` is on, on the desk. Its conversation's crew is begun under [StudyClaims.tuneProfile] (the
 * host then holds every call to it, as it does a crew the person started), and the run's claims holder is returned; null
 * on the old path, which is untouched. Teaching (the person's own interview) is never run as a crew.
 */
internal fun AiState.tuneCrew(start: AiSession): String? {
    if (!prefs.studyAsCrew || !crews.here) return null
    if (start.mode != AiSession.MODE_STUDY && start.mode != AiSession.MODE_PRINCIPLES) return null
    val deck = start.deckId?.takeIf { it.isNotBlank() } ?: return null
    if (crews.profileOf(start.id) == null) crews.begin(start.id, StudyClaims.tuneProfile(deck))
    return StudyClaims.tuneHolder(start.id)
}

/** Ai's last words since anybody spoke to it: none where its answer had none, never the answer before that (B473). */
internal fun AiSession.answer(): ChatTurn? =
    turns.takeLastWhile { it.role == Role.ASSISTANT || it.isToolResults }.lastOrNull { it.role == Role.ASSISTANT && it.text.isNotBlank() }

/**
 * After an answer, or Stop: what was written is kept, and no tool call is left without its result — the real one
 * for a call that ran, "interrupted" for the one running, "not run" for the rest (1.0.98). Once per run, for that
 * run's own conversation.
 */
internal fun AiState.finish(token: Int, runSession: String) {
    if (token <= finishedToken) return
    finishedToken = token
    val s = session?.takeIf { it.id == runSession }
    if (s != null) {
        var turns = s.turns
        val partial = streaming.trim()
        if (partial.isNotEmpty()) turns = CliCarry.answered(turns, ChatTurn(Role.ASSISTANT, activity + Part.Text("$partial …"), System.currentTimeMillis()))
        val last = turns.lastOrNull()
        if (last != null && last.role == Role.ASSISTANT && last.toolUses.isNotEmpty()) {
            turns = turns + ChatTurn(Role.USER, last.toolUses.map { AgentLoop.unanswered(it, ranResults[it.id], it.id == runningCall, stopping) })
        }
        if (turns != s.turns) commit(s.copy(turns = turns))
    }
    ranResults = emptyMap()
    runningCall = null
    clearWritten()
    reasoning = ""
    activity = emptyList()
    // Nobody is working in Ai World now (1.0.97): its "Ai is here" comes off.
    if (h.worldStarted) h.world.leave()
    // An effects session's run is over: the cards it never reached stay asked, not started (Phase D step 2).
    if (h.effectsStarted) h.effects.ended(runSession)
    working = null
    tool = null
    running = false
    // A crew's root has answered: the supervisor cues it on while its work and budget remain (G1); else, with no agent
    // working, the crew's run is over (O.2a's review, 3).
    carryOn(runSession)?.let { why -> crews.rootDone(runSession, why) }
    // An answer to Claude's turn goes back to Claude (S6), in the envelope and under the governor.
    replyToClaude(runSession, stopping, problem?.first)
    // The run is over before anything below starts another (completeTuning stops, then begins).
    job = null
    // Finish asked Ai for its report first (1.0.54): now the session ends for real.
    if (wrapping) {
        wrapping = false
        completeTuning()
    }
    // The face: sad at a Stop, happy at an answer; the answer's first line for the bar.
    if (stopping) {
        mood.stopped(clock())
    } else if (problem == null) {
        mood.done(clock())
        // Another reply finished for the person (Chessy, kai): her takeover comes after a few (TakeoverGate).
        if (s?.mode == AiSession.MODE_CHAT) {
            h.neue.update { it.copy(ai = it.ai.copy(uses = it.ai.uses + 1)) }
            // the fifth: she breaks in, a moment after the answer is there to read
            if (com.kaiharimoto.mastertool.core.ai.chessy.TakeoverGate.due(prefs, busy = takeovers.run != null)) {
                scope.launch {
                    kotlinx.coroutines.delay(1500)
                    if (takeovers.run == null && !running) takeovers.start()
                }
            }
        }
        session?.answer()?.let {
            lastReply = host.firstLineOf(it.text)
            repliedAt = System.currentTimeMillis()
        }
    }
    // Answered out of sight, on a phone or a tablet: a notification says so (1.0.61).
    if (!stopping) {
        val said = session?.answer()?.text?.let { host.firstLineOf(it) }
        val (title, line) = WorkNotice.answered(name, said, problem?.first)
        Platform.answered(title, line)
    }
    val wasStopped = stopping
    stopping = false
    confirm?.reply(false)
    confirm = null
    question?.let { keepUnsent(it) }
    question?.reply("(no answer)")
    question = null
    status = null
    job = null
    // Talk mode (1.0.57): the answer said aloud, then the microphone again; a Stop or a problem ends it.
    if (talkMode) {
        if (problem == null && !wasStopped) answerAloud() else cutTalk()
    } else if (problem == null && !wasStopped && pendingCompact == null) {
        // The fact-check pass (1.0.58): the answer's claims checked against the card text.
        checkLastAnswer()
    }
    // A summary asked for while it answered (1.0.56): made now the answer is done.
    pendingCompact?.let { focus ->
        pendingCompact = null
        if (problem == null) compactNow(focus.ifBlank { null })
    }
    // What the person queued while it worked (2026-12): back into the box after a Stop or a problem, as Claude Code does;
    // else sent as the next message now the answer has landed. Last, so nothing above clears the new run's state.
    if (wasStopped || problem != null || s == null) queueToBox() else sendQueuedNext()
}
