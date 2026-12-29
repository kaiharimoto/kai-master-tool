package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.ai.OperatorDeckLaw
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.operator.OperatorEvidence
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.kaiharimoto.mastertool.core.operator.DecisionLaw
import com.kaiharimoto.neue.ai.answerClaude
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.PhoneViewport
import com.kaiharimoto.mastertool.core.operator.ClaudeSettings
import com.kaiharimoto.mastertool.core.operator.DecisionLog
import com.kaiharimoto.mastertool.core.operator.OperatorPaging
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorKeep
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.operator.ChannelGovernor
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.neue.ai.claudeSays
import com.kaiharimoto.neue.ai.claudeEnvelope
import com.kaiharimoto.mastertool.core.operator.OperatorPatch
import com.kaiharimoto.mastertool.core.operator.OperatorReach
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.world.WorldPaths
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.UnreadableFile
import com.kaiharimoto.neue.run
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.withTimeoutOrNull
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorRequests
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject

/** What an operate call came to: words for Claude, and whether it failed. */
class Operated(val text: String, val error: Boolean = false)

/**
 * Operating as kai (Phase K, K.2a, `K.md` §3 "Operate, as kai"): the operate tools answered on the app's own state, through
 * the functions kai's own keys and buttons call. Every one runs on the main thread, under [OperatorActing], so what the app
 * records says Claude's hand (law 7); every one refuses what law 5 refuses — code with the disk in reach, a run on Codex.
 */
class OperatorOperate(
    private val h: NeueHolders,
    /** How long an operate call waits for the window's thread to take it up, and then to end it (REDTEAM R4). */
    private val beginsMs: Long = MAIN_MS,
    private val endsMs: Long = ENDS_MS,
) {
    private val unattended = OperatorUnattended(h)

    /** The harness lab's door (`desk_lab`): its own file, so the lab is named nowhere else here (`LabLawTest`). */
    private val lab = OperatorLab(h) { onMain(it) }

    /** What the window is asked to do goes on when nobody waits for it any more. */
    private val window = Background.scope("Claude's calls at the window", Dispatchers.Main)

    /** Long answers kept ten minutes for their next pages (REDTEAM R12), by call id: when, and the whole answer, its keys out. */
    private val pages = LinkedHashMap<String, Pair<Long, String>>()

    /** The operator's evidence scopes (REDTEAM S1): kept for the app's lifetime, on the main thread. */
    private val evidence = OperatorEvidence { System.currentTimeMillis() }

    /**
     * [name] run once per request id (REDTEAM R3): a retry after a timeout, or after a restart, gets the first answer back.
     * With no request id it runs as it always has.
     */
    suspend fun run(name: String, input: JsonObject, who: String): Operated {
        // Kept on the disk, so with no key in it, and that before it is cut.
        val rid = ToolArgs.string(input, OperatorTools.REQUEST_ID)?.trim()?.takeIf { it.isNotEmpty() }?.let(::withheld)?.take(OperatorRequests.ID_MAX)
            ?: return once(name, input, who)
        synchronized(requests) { requests.before(rid, name) }?.let { return Operated(it.text, it.error) }
        val out = try {
            once(name, input, who)
        } catch (t: Throwable) {
            synchronized(requests) { requests.after(rid, name, withheld("It failed: ${t.message ?: t::class.simpleName}"), true) }
            throw t
        }
        val line = synchronized(requests) { requests.after(rid, name, withheld(out.text), out.error) }
        runCatching { requestsFile.parentFile.mkdirs(); requestsFile.appendText(line + "\n") }
        return out
    }

    /** The crews a new conversation would stop: a campaign's units are in no view, and go on (B812). */
    private fun inTheWay(): List<String> = h.ai.crews.working.filterNot { it.startsWith(Swarms.PREFIX) }

    /** [text] less every key the app holds: what is kept here, in memory or on the disk, is kept so. */
    private fun withheld(text: String): String = OperatorKeys.withheld(text, h.operator.secrets())

    private val requestsFile get() = File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorRequests.FILE)

    private val requests: OperatorRequests by lazy {
        OperatorRequests { System.currentTimeMillis() }.also { r ->
            runCatching {
                val was = requestsFile.takeIf { it.isFile }?.readLines().orEmpty()
                // An older build kept them as they came.
                val lines = was.map(::withheld)
                r.restore(lines.asSequence())
                // Kept small: the day's answers only, written back once at start.
                if (lines.size > OperatorRequests.MAX || lines != was) requestsFile.writeText(lines.takeLast(OperatorRequests.MAX).joinToString("\n", postfix = "\n"))
            }
        }
    }

    /**
     * [block] on the main thread, or an answer that it did not come (REDTEAM R4): a hung frame thread never holds the
     * operator's threads for ever, and the reads that would show the hang stay open. What was not begun in time never is; what
     * was begun goes on, and is not said to be undone.
     */
    internal suspend fun onMain(block: suspend () -> Operated): Operated {
        val taken = AtomicBoolean(false)
        val told = CompletableDeferred<Operated>()
        window.launch {
            if (taken.compareAndSet(false, true)) runCatching { block() }.fold(told::complete, told::completeExceptionally)
        }
        try {
            return withTimeoutOrNull(beginsMs) { told.await() }
                ?: if (taken.compareAndSet(false, true)) Operated(UNBEGUN, true)
                else withTimeoutOrNull(endsMs) { told.await() } ?: Operated(UNENDED, true)
        } finally {
            taken.set(true)
        }
    }

    private suspend fun once(name: String, input: JsonObject, who: String): Operated = locked(name, input) ?: when (name) {
        OperatorTools.ACTION -> action(input)
        OperatorTools.AI_TOOL -> aiTool(input, who)
        OperatorTools.SET_PREFS -> setPrefs(input)
        OperatorTools.CREW -> crew(input)
        OperatorTools.NOTE -> note(input)
        OperatorTools.UPDATE -> unattended.update(input)
        OperatorTools.RESTART -> unattended.restart(input)
        OperatorTools.AI_SAY -> aiSay(input)
        OperatorTools.LAB -> lab.run(input)
        else -> Operated("No operate tool named $name", error = true)
    }

    /**
     * The target lock (REDTEAM C1.2, S5, and its review): while any message of Ai's holds — unread, or within the window after
     * Claude read it — an exception call (a crew's Start, Keep, answer, resume or open; kai's own moves), a change as kai (Ai's
     * tools of Changes or Deleting, an action that is more than a look, a settings patch but turning this server off) and an
     * update or a restart wait, whatever the message names; a Keep after that needs Claude's own read of what it keeps. What a
     * call is is worked out here from its arguments, never from any message's words.
     */
    private suspend fun locked(name: String, input: JsonObject): Operated? {
        val op = ToolArgs.string(input, "op")?.trim()
        // One reading of what a call is, shared with the log line (`OperatorCall.reach`).
        val reach = OperatorLock.reachOf(name, input)
        if (!OperatorLock.acts(reach)) return null
        h.operator.lockHandingOver(reach)?.let { return Operated(it.said, true) }
        if (name == OperatorTools.CREW && op == "keep") h.operator.keepNeedsRead(targetsOf(op, input))?.let { return Operated(it.said, true) }
        return null
    }

    /** What a crew's or a campaign's call touches: its crew, its campaign and the campaign's deck, a tray row's crew. */
    private suspend fun targetsOf(op: String?, input: JsonObject): Set<String> = buildSet {
        ToolArgs.string(input, "conversation")?.trim()?.takeIf { it.isNotEmpty() }?.let { add("crew:$it") }
        ToolArgs.string(input, "campaign")?.trim()?.takeIf { it.isNotEmpty() }?.let { c ->
            add("campaign:$c")
            withContext(Dispatchers.IO) { runCatching { h.swarm.campaigns.campaign(c)?.deck }.getOrNull() }?.takeIf { it.isNotEmpty() }?.let { add("deck:$it") }
        }
        if (op == "answer") ToolArgs.string(input, "row")?.let { row ->
            withTimeoutOrNull(MAIN_MS) { withContext(Dispatchers.Main) { h.ai.crews.tray.firstOrNull { it.id == row }?.conversation } }?.let { add("crew:$it") }
        }
    }

    /** The providers a run started now would use: the panel's connection, and every connection an agent's route names. */
    private fun providersInPlay(): List<String> {
        val ai = h.neue.prefs.ai
        val byId = ai.connections.associateBy { it.id }
        val ids = listOfNotNull(ai.connection?.id) + ai.routes.roles.values.map { it.connection } + ai.routeConnections.values
        return ids.mapNotNull { byId[it]?.provider }.distinct()
    }

    private suspend fun action(input: JsonObject): Operated {
        val name = ToolArgs.string(input, "action")?.trim() ?: return Operated("Which action? action is required.", true)
        val target = ToolArgs.string(input, "window") ?: "desktop"
        if (target != "desktop" && target != "phone") return Operated("Choose desktop or phone.", true)
        when (name.lowercase()) {
            "phone_open" -> return onMain {
                val view = runCatching {
                    PhoneViewport(ToolArgs.int(input, "width_dp") ?: 390, ToolArgs.int(input, "height_dp") ?: 780)
                }.getOrElse { return@onMain Operated(it.message ?: "Invalid phone size.", true) }
                h.neue.preview = view
                Operated("Opening the phone preview at ${view.width} × ${view.height} dp. Use window=phone. Both windows edit the same data.")
            }
            "phone_close" -> return onMain {
                h.neue.preview = null
                Operated("Closed the phone preview.")
            }
            "phone_rotate" -> return onMain {
                val view = h.neue.preview ?: return@onMain Operated("Open the phone preview first with PHONE_OPEN.", true)
                h.neue.preview = view.rotate()
                Operated("Rotated the phone preview.")
            }
        }
        if (target == "phone" && h.neue.preview == null) return Operated("Open the phone preview first with PHONE_OPEN.", true)
        if (target == "phone") return onMain {
            if (h.neue.preview == null) return@onMain Operated("Phone preview closed.", true)
            runAction(h.phoneView, name)
        }
        return runAction(h, name)
    }

    private suspend fun runAction(target: NeueHolders, name: String): Operated {
        if (name.equals("DUEL_COMPANION", true)) return onMain {
            if (target.desktop?.neue?.companionOpen == true || (target === h && h.neue.preview != null && h.phoneView.neue.companionOpen)) {
                return@onMain Operated("Companion is open in the other window.", true)
            }
            target.neue.openCompanion()
            Operated("Opened Duel Companion.")
        }
        if (name.equals("OPEN_GUIDE", true)) return onMain {
            val deck = target.builder.deckId ?: return@onMain Operated("Open a saved deck first.", true)
            target.neue.reading = deck
            Operated("Opened the saved deck's reader.")
        }
        val action = DeskAction.entries.firstOrNull { it.name.equals(name, ignoreCase = true) }
            ?: return Operated("No action named $name. Names are DeskShortcuts' (SAVE, UNDO, GO_DUEL…).", true)
        if (action in DeskAction.AI) OperatorReach.shellRefusal(providersInPlay(), action.name)?.let { return Operated(it, true) }
        return onMain {
            // The 30-day law (G2; the review's A1): the builder's undo or redo read step by step against kai's decided proposals,
            // and run in the same go, so that nothing comes between (B1313).
            if ((action == DeskAction.UNDO || action == DeskAction.REDO) && target.neue.page != Page.PRESENT && target.neue.page != Page.DUEL) {
                OperatorDeckLaw.steps(target, action == DeskAction.REDO)?.let { return@onMain Operated(it, true) }
            }
            val python = action == DeskAction.WORLD_RUN && target.worldStarted && target.world.editorPath?.let { WorldPaths.lang(it) == WorldPaths.LANG_PY } == true
            OperatorReach.actionRefusal(action, python)?.let { return@onMain Operated(it, true) }
            if (target.neue.companionOpen && action != DeskAction.DISMISS) return@onMain Operated("Dismiss Duel Companion first.", true)
            OperatorActing.asOperator {
                if (target.neue.companionOpen) target.back() else target.run(action)
            }
            Operated("Ran ${action.name}." + (target.neue.note?.message?.let { " The app says: $it" } ?: ""))
        }
    }

    private suspend fun aiTool(input: JsonObject, who: String): Operated {
        // A long answer is paged, never cut in its middle (REDTEAM R12): the rest of an earlier answer, by its id.
        ToolArgs.string(input, "page_of")?.let { id ->
            val text = synchronized(pages) { pages[id]?.second } ?: return Operated("No kept answer $id: it is kept ten minutes. Run the tool again.", true)
            return Operated(OperatorPaging.page(text, ToolArgs.int(input, "offset") ?: 0, more = "page_of=$id and offset"))
        }
        val tool = ToolArgs.string(input, "tool")?.trim() ?: return Operated("Which tool? tool is required.", true)
        val args = (input["input"] as? JsonObject) ?: JsonObject(emptyMap())
        if (!h.neue.prefs.ai.enabled) return Operated("Ai is off in this app: its tools do not run.", true)
        OperatorReach.toolRefusal(tool, args)?.let { return Operated(it, true) }
        OperatorReach.shellRefusal(providersInPlay(), tool)?.let { return Operated(it, true) }
        // The 30-day law (G2) is the deck tools' own under OperatorRun (OperatorDeckLaw): every way a deck's cards change.
        // Ai's own host, as the person: OperatorRun in the context is how it knows (only this package makes one).
        // The id first, so the marker answers for this one call and no call a handler makes inside it (the review).
        val id = "operator-${System.nanoTime()}"
        // The operator's own evidence (REDTEAM S1): what Ai's tools answered Claude under this scope, never the panel's.
        val scope = OperatorEvidence.name(ToolArgs.string(input, "scope"))
        val use = Part.ToolUse(id, tool, args)
        val r: Part.ToolResult = withContext(Dispatchers.Main) {
            val turns = evidence.turns(scope)
            val came = withContext(OperatorRun(who, id) { turns }) { h.ai.host.run(use) }
            // Once, before anything of it is kept, cut into pages or written: a key over a page's edge would be told in two
            // halves, and what proves a number is copied into the deck's own files.
            val (asked, said) = withContext(Dispatchers.IO) { args(withheld(args.toString())) to came.copy(content = withheld(came.content)) }
            evidence.kept(scope, use.copy(input = asked), said)
            said
        }
        if (r.content.length <= OperatorPaging.SIZE) return Operated(r.content, r.isError)
        val now = System.currentTimeMillis()
        synchronized(pages) {
            pages.entries.removeAll { now - it.value.first > PAGES_KEPT_MS }
            while (pages.size >= PAGES_MAX) pages.remove(pages.keys.first())
            pages[id] = now to r.content
        }
        return Operated(OperatorPaging.page(r.content, 0, more = "page_of=$id and offset"), r.isError)
    }

    private fun args(text: String): JsonObject = runCatching { OperatorPatch.json.parseToJsonElement(text).jsonObject }.getOrDefault(JsonObject(emptyMap()))

    private suspend fun setPrefs(input: JsonObject): Operated {
        val patch = (input["patch"] as? JsonObject) ?: return Operated("patch must be an object: a JSON merge-patch.", true)
        // The 30-day law (G2): a value Claude set that someone has changed since is kai's to set again; read off the store of
        // Claude's changes kept at apply time (the review's A3), the log for older ones.
        val mine = h.operator.settingDecisions()
        // Turning this server off is never held, by a record that does not read either.
        if (OperatorLock.prefsChange(patch)) mine.unread?.let { return Operated(DecisionLaw.unread(it, "setting this").said, true) }
        return onMain {
            val current = OperatorPatch.json.encodeToJsonElement(NeuePreferences.serializer(), h.neue.prefs).jsonObject
            DecisionLaw.settings(patch, current, mine.all, System.currentTimeMillis())?.let { return@onMain Operated(it.said, true) }
            val r = OperatorPatch.apply(current, patch)
            r.refusal?.let { return@onMain Operated(it, true) }
            // Decoded whole before anything is applied: a value of the wrong kind fails here, and nothing is written.
            val decoded = runCatching { OperatorPatch.json.decodeFromJsonElement(NeuePreferences.serializer(), r.merged!!) }
                .getOrElse { return@onMain Operated("Not applied: ${it.message?.lineSequence()?.firstOrNull() ?: "the settings could not be read"}", true) }
            val back = OperatorPatch.json.encodeToJsonElement(NeuePreferences.serializer(), decoded).jsonObject
            OperatorPatch.unkept(patch, back)?.let { return@onMain Operated("Not applied: $it.", true) }
            // The loop never widens Ai (REDTEAM X4, AUTONOMY A5): only toward safety, whatever kai's own hand may do.
            OperatorReach.widening(h.neue.prefs.ai, decoded.ai)?.let { return@onMain Operated("Not applied: $it", true) }
            // Of its own switches only the two OperatorPatch.OWN names are copied, whatever the patch decoded to.
            val own = patch["operator"] as? JsonObject
            val off = own?.containsKey("on") == true
            val keep = (own?.get("keepRunning") as? JsonPrimitive)?.booleanOrNull
            OperatorActing.asOperator {
                h.neue.update { decoded.copy(operator = it.operator.let { o -> o.copy(on = if (off) false else o.on, keepRunning = keep ?: o.keepRunning) }).sanitised() }
            }
            h.operator.keepSettings(ClaudeSettings.changes(current, back, System.currentTimeMillis()))
            // Turning itself off is applied a moment later (REDTEAM R14): this answer gets out before the server stops.
            // Keep Neue running goes through the person's own path (apply → the scheduled task or LaunchAgent), said in the app.
            if (keep != null) {
                DiagnosticLog.event("Claude at your desk set Keep Neue running ${if (keep) "on" else "off"}")
                h.neue.note = Note("Claude, for you at the desk: Keep Neue running is now ${if (keep) "on" else "off"}.", lastsMs = 15_000)
            }
            if (off) h.operator.applySoon() else h.operator.apply()
            Operated(
                "Applied." + (if (keep != null && !h.operator.canKeepRunning) " Keep Neue running is saved, but this is not an installed build, so nothing is registered." else "") +
                    if (off) " Claude at your desk is off: this server closes now." else "",
            )
        }
    }

    private suspend fun crew(input: JsonObject): Operated {
        val op = ToolArgs.string(input, "op") ?: return Operated("op is required.", true)
        val ai = h.ai
        // What begins a run waits for kai to turn Ai on, as aiSay and aiTool do; a stop, an answer and a review never do.
        if (op in RUNS && !h.neue.prefs.ai.enabled) return Operated("Ai is off in this app.", true)
        return when (op) {
            "start" -> {
                val brief = ToolArgs.string(input, "brief") ?: return Operated("start needs a brief.", true)
                OperatorReach.shellRefusal(providersInPlay(), "A crew")?.let { return Operated(it, true) }
                val preset = ToolArgs.string(input, "preset") ?: RunProfile.LOOK_ONLY
                if (preset !in RunProfile.PRESETS) return Operated("No preset $preset: ${RunProfile.PRESETS.joinToString()}.", true)
                val minutes = ToolArgs.int(input, "minutes")
                val parts = ToolArgs.strings(input, "parts")
                // Nothing from outside the app (IMPROVEMENTS #74): the dialog's switch, held in code; it only narrows.
                val insideOnly = ToolArgs.bool(input, "inside_only") == true
                onMain {
                    if (!ai.crews.here) return@onMain Operated("Crews run on the desktop app only.", true)
                    // Read as kai's own Start reads its dialog (CrewForm.read, CrewStart): Study's scope is the deck open in the
                    // builder and its web's notes, and Study with none open is refused in the dialog's words — never a Study
                    // that may change nothing (the study crew that wrote nothing, 2026-12-08). Its other gates come along.
                    val deck = h.builder.deckId
                    val read = CrewForm.read(
                        CrewForm.Fields(
                            brief, preset, RunBudget.CLOCK, (minutes ?: RunProfile.preset(preset).budget.minutes).toString(), "",
                            deck, deck?.let { h.webs.library.webOf(it)?.id }, insideOnly = insideOnly,
                        ),
                        priced = false, plan = false,
                    )
                    val profile = read.profile?.copy(parts = parts)?.sanitised()
                        ?: return@onMain Operated("Not started: ${read.refusal}" + if (preset == RunProfile.STUDY) " Open the deck in the builder first." else "", true)
                    if (ai.running) return@onMain Operated("Ai is answering in the panel now: start the crew when it has finished.", true)
                    // A new crew's start opens a new conversation, which stops the one in view (REDTEAM R1): never while a crew works.
                    inTheWay().takeIf { it.isNotEmpty() }?.let { w ->
                        return@onMain Operated("Not started: a crew is working (${w.joinToString()}), and starting another would stop it. Wait for its end (desk_wait), or stop it first.", true)
                    }
                    val id = OperatorActing.asOperator { ai.startCrew(brief, profile, by = ASKER) }
                        ?: return@onMain Operated("Not started: Ai has no connection in the panel, or it began to answer. desk_status says which.", true)
                    DiagnosticLog.event("Claude at your desk started a crew ($preset, ${profile.budget.words})")
                    val may = profile.mayChange { d -> h.builder.deckName.takeIf { d == h.builder.deckId } }
                    val reads = if (profile.insideOnly) " It reads nothing from outside the app." else ""
                    Operated("Started a crew under '$preset' with a budget of ${profile.budget.words}, in conversation $id; it may change $may.$reads desk_wait tells you when it ends.")
                }
            }
            "stop" -> {
                val c = ToolArgs.string(input, "conversation") ?: return Operated("stop needs a conversation.", true)
                onMain {
                    if (!ai.crews.has(c)) return@onMain Operated("No crew $c is open in the app: nothing to stop.", true)
                    ai.crews.stop(c)
                    Operated("Stopping crew $c.")
                }
            }
            "open" -> {
                val c = ToolArgs.string(input, "conversation") ?: return Operated("open needs a conversation.", true)
                OperatorReach.shellRefusal(providersInPlay() + withContext(Dispatchers.IO) { ai.crews.providersBegunOn(c) }, "Taking a crew up again")?.let { return Operated(it, true) }
                onMain {
                    if (!ai.crews.here) return@onMain Operated("Crews run on the desktop app only.", true)
                    if (ai.crews.has(c)) return@onMain Operated("Crew $c is already open in the app.")
                    // Its log read back as the app left it (REDTEAM R2), without changing the panel's conversation.
                    ai.crews.restore(c)
                    Operated("Crew $c taken up again: tasks the app closed under go on when its profile says so, else wait for resume. desk_runs $c brief:true shows them.")
                }
            }
            "resume" -> {
                val c = ToolArgs.string(input, "conversation") ?: return Operated("resume needs a conversation.", true)
                val t = ToolArgs.string(input, "task") ?: return Operated("resume needs a task.", true)
                OperatorReach.shellRefusal(providersInPlay() + withContext(Dispatchers.IO) { ai.crews.providersBegunOn(c, t) }, "Resuming a task")?.let { return Operated(it, true) }
                val why = ai.crews.resume(c, t)
                if (why != null) Operated(why, true) else Operated("Resumed $t in $c.")
            }
            "answer" -> {
                val id = ToolArgs.string(input, "row") ?: return Operated("answer needs a row.", true)
                val yes = (input["yes"] as? JsonPrimitive)?.booleanOrNull ?: return Operated("answer needs yes (true or false).", true)
                onMain {
                    val row = ai.crews.tray.firstOrNull { it.id == id } ?: return@onMain Operated("No question $id in the tray.", true)
                    row.reply(yes)
                    Operated("Answered ${if (yes) "yes" else "no"} to ${row.who}: ${row.title}")
                }
            }
            "keep", "undo", "hold" -> {
                val n = ToolArgs.int(input, "n") ?: return Operated("$op needs n.", true)
                val campaign = ToolArgs.string(input, "campaign")
                val conversation = ToolArgs.string(input, "conversation")
                when {
                    campaign != null -> {
                        var why = ToolArgs.string(input, "why").orEmpty()
                        // The journal first: one that is there and does not read holds a draft, and never lets it through unjudged.
                        val at = SwarmPaths.journal(campaign)
                        val all = try {
                            withContext(Dispatchers.IO) { h.swarm.journalToJudge(campaign) }
                        } catch (e: UnreadableFile) {
                            return Operated(DecisionLaw.unread("ai/$at", "deciding this draft").said, true)
                        }
                        val e = all.firstOrNull { it.n == n } ?: return Operated("No entry $n.", true)
                        val d = withContext(Dispatchers.IO) { runCatching { h.swarm.draft(campaign, e.draft) }.getOrNull() }
                        // K6 (kai, 2026-12-07): a draft that read from outside the app is Claude's to keep only when the app
                        // has verified it, and Claude has read it; else it is kai's own Keep. Its proofs go in the journal.
                        if (op == "keep") {
                            if (d != null && d.outsideSourced) {
                                val verdict = OperatorKeep.draft(d, printsOf(d.deck))
                                if (!verdict.ok) return Operated(verdict.said, true)
                                OperatorKeep.readFirst(setOf("campaign:$campaign"), e.at, h.operator.calls())?.let { return Operated(OperatorCodes.say(OperatorCodes.LAW, it), true) }
                                why = listOf(why, verdict.journal).filter { it.isNotBlank() }.joinToString(" — ")
                            }
                        }
                        val to = when (op) { "keep" -> JournalOutcome.KEPT; "hold" -> JournalOutcome.HELD; else -> JournalOutcome.UNDONE }
                        // The 30-day law (G2): a decision of kai's on this draft is kai's to reverse, read off the journal.
                        swarmLaw(all, e, d, to)?.let { return Operated(it, true) }
                        // Where it read from is not known: never kept as one that read nothing from outside.
                        if (op == "keep" && d == null) return Operated("Not kept: the draft of entry $n is gone, or could not be read just now.", true)
                        // A swarm decision by kai's hand, said as Claude's (law 7): its gates run as they do for kai.
                        // Judged again once it is its turn: another decision may take minutes, and kai may decide meanwhile.
                        var refused = false
                        val said = h.swarm.reverse(campaign, n, to, DecidedBy.OPERATOR, why, law = {
                            withContext(Dispatchers.IO) {
                                try {
                                    swarmLaw(h.swarm.journalToJudge(campaign), e, h.swarm.draft(campaign, e.draft), to)
                                } catch (_: UnreadableFile) {
                                    DecisionLaw.unread("ai/$at", "deciding this draft").said
                                }
                            }.also { refused = it != null }
                        })
                        Operated(said, refused)
                    }
                    op == "hold" -> Operated("hold is for a Heavy Swarm draft: it needs a campaign.", true)
                    conversation != null -> {
                        // K6 (kai, 2026-12-07; widened 2026-12-08): a crew's write that read from outside the app is Claude's to
                        // keep once Claude has read it — on its proofs when the app has verified it, else journalled "read, not
                        // verified". What the desk does not know of its conversation stays verified-only.
                        var why = "Claude, for you at the desk"
                        if (op == "keep") {
                            // One that is not found is refused here: it was not judged, whatever the record says a moment later.
                            val write = try {
                                withContext(Dispatchers.IO) { ai.crews.reviews.toJudge(conversation, n) }
                            } catch (e: UnreadableFile) {
                                return Operated("Not kept: ${e.message}", true)
                            } ?: return Operated("This crew has no write $n.", true)
                            // What this desk does not know of the write's conversation is Claude's to weigh (the review of G2,
                            // C (b)): begun before this build or arrived from another device, the write is verified first.
                            val unknown = withContext(Dispatchers.IO) { ai.crews.reviews.unknownOf(conversation) }
                            if (write.tainted || unknown.isNotEmpty()) {
                                val deck = write.resource.substringAfter(':')
                                val ledger = withContext(Dispatchers.IO) { Ledger.read(ai.files.read(Ledger.path(deck))) }
                                val verdict = OperatorKeep.crewWrite(write, ledger, printsOf(deck), unknown)
                                if (!verdict.ok) return Operated(verdict.said, true)
                                OperatorKeep.readFirst(setOf("crew:$conversation"), write.at, h.operator.calls())?.let { return Operated(OperatorCodes.say(OperatorCodes.LAW, it), true) }
                                why = verdict.journal
                            }
                        }
                        onMain { crewDecide(op, conversation, n, why) }
                    }
                    else -> Operated("$op needs a campaign (Heavy Swarm) or a conversation (a crew's write).", true)
                }
            }
            else -> Operated("No op $op.", true)
        }
    }

    /** A crew's write kept or undone on the window's thread, through the person's own review. */
    private fun crewDecide(op: String, conversation: String, n: Int, why: String): Operated {
        val reviews = h.ai.crews.reviews
        return if (op == "keep") {
            reviews.keep(conversation, n, why)?.let { return Operated(it, true) }
            Operated("Kept write $n of $conversation" + if ("read, not verified" in why) ": read, not verified — no check stands behind it." else ".")
        } else {
            reviews.undo(conversation, n)?.let { Operated(it, true) } ?: Operated("Undid write $n of $conversation.")
        }
    }

    /**
     * The 30-day law on deciding the draft of [e] to [to]: by the campaign's journal [all], and by a Keep of kai's that still
     * waits to land, which is on the draft [d] and in no journal yet (B1368). Why not, in words.
     */
    private fun swarmLaw(all: List<JournalEntry>, e: JournalEntry, d: Draft?, to: JournalOutcome): String? {
        val waits = d?.decided?.takeIf { it.reverses != null }?.copy(n = e.n)
        val decided = DecisionLog.swarm(all + listOfNotNull(waits), "ai/${SwarmPaths.journal(e.campaign)}")
        return DecisionLaw.swarm(e.draft, to.word, decided, System.currentTimeMillis())?.said
    }

    /** The deck's prints as it is saved now (`Ledger.fingerprint`, and the older print): empty when it cannot be read. */
    private suspend fun printsOf(deck: String): Set<String> {
        val d = withContext(Dispatchers.IO) { runCatching { h.deps.deckRepository.byId(deck)?.entry?.deck }.getOrNull() } ?: return emptySet()
        if (d.main.isEmpty()) return emptySet()
        val index = h.builder.index
        return setOf(Ledger.fingerprint(d, index::byId), Ledger.fingerprintV1(d))
    }

    /**
     * Claude's turn in Ai's conversation (REDTEAM §5b, S6): written as Claude's, never the person's, and never under an
     * OperatorRun — what Ai does in answer runs under the person's own tiers and asks. One speaker at a time; a turn is taken
     * only when Ai's answer to it could still be delivered (the governor's hops, rates and no-change stop).
     */
    private suspend fun aiSay(input: JsonObject): Operated {
        val words = ToolArgs.string(input, "words")?.trim()?.takeIf { it.isNotEmpty() } ?: return Operated("words is required.", true)
        if (words.length > SAY_CAP) return Operated("At most $SAY_CAP characters a turn.", true)
        val fresh = ToolArgs.bool(input, "new") == true
        val asked = ToolArgs.string(input, "conversation")?.trim()?.takeIf { it.isNotEmpty() }
        if (!h.neue.prefs.ai.enabled) return Operated("Ai is off in this app.", true)
        OperatorReach.shellRefusal(providersInPlay(), "Talking with Ai")?.let { return Operated(it, true) }
        // Its hold is written before Ai answers: with nowhere to write it, no turn is taken.
        withContext(Dispatchers.IO) { h.operator.inbox.unread() }?.let { return Operated("Not said: $it", true) }
        return onMain {
            val ai = h.ai
            if (ai.running) return@onMain Operated(OperatorCodes.say(OperatorCodes.BUSY, "Ai is answering in the panel now: one speaker at a time. desk_wait for its answer, then speak."), true)
            if (fresh && inTheWay().isNotEmpty()) {
                return@onMain Operated("Not said: a crew is working (${inTheWay().joinToString()}), and a new conversation would stop it.", true)
            }
            val open = ai.session
            if (!fresh) {
                if (open == null) return@onMain Operated("No conversation is open in the panel: send new: true.", true)
                if (asked != null && asked != open.id) return@onMain Operated("Conversation $asked is not the one open in the panel (${open.id}): kai's panel is never switched under them. Send new: true, or speak in ${open.id}.", true)
                // Only when Ai's answer could still reach you: judged as that answer will be (the second review, M2) — on every
                // message kept, with the envelope's own numbers (its thread, its kept changes, today's spend).
                val ask = withContext(Dispatchers.IO) { ai.claudeEnvelope(open, OperatorInbox.AI_REPLY, "").second }
                val v = ChannelGovernor.mayTurn(ask, h.operator.inbox.everything(), System.currentTimeMillis())
                if (!v.ok) return@onMain Operated(v.why, true)
            }
            val turn = ai.claudeSays(words, fresh) ?: return@onMain Operated("Not said: Ai has no connection in the panel, or it began to answer.", true)
            val id = ai.session?.id.orEmpty()
            // The turn's hold first (the review of G2, D), written by code before Ai's answer can stream anywhere you could
            // read it: Keep, a crew's Start and kai's own moves wait until its answer, or the notice that none came, is read.
            val taint = withContext(Dispatchers.IO) { ai.crews.reviews.forClaude(id) }
            h.operator.holdTurn(id, turn.at, taint)
            if (!ai.answerClaude(id)) {
                h.operator.turnEnded(id, turn.at, "the person spoke in the panel before Ai began.")
                return@onMain Operated("Said in conversation $id, but Ai did not begin: the person spoke first. Its hold ends with the notice in your inbox.", true)
            }
            DiagnosticLog.event("Claude at your desk said a turn in conversation $id")
            Operated("Said in conversation $id as turn ${turn.at}. Ai answers under the person's own tiers; its answer comes to your inbox as ai_reply with replyTo ${turn.at} (desk_wait). Until you read it, Keep, a crew's Start and kai's own moves wait.")
        }
    }

    private suspend fun note(input: JsonObject): Operated {
        val text = ToolArgs.string(input, "text")?.trim()?.take(NOTE_CAP) ?: return Operated("text is required.", true)
        onMain { h.neue.note = Note("Claude: $text", lastsMs = 15_000); Operated("") }.takeIf { it.error }?.let { return it }
        return Operated("Shown in the app: Claude: $text")
    }

    companion object {
        /** Who asked, where the app keeps an asker (law 7). */
        const val ASKER = "operator:claude"
        const val NOTE_CAP = 600
        /** The crews' calls that begin a run of Ai's. */
        private val RUNS = setOf("start", "open", "resume")
        /** The most Claude says to Ai in one turn (S6). */
        const val SAY_CAP = 4_000
        const val MAIN_MS = 20_000L
        const val ENDS_MS = 60_000L
        private const val UNBEGUN = "The app's window did not answer in ${MAIN_MS / 1000} s (its frame thread is busy or hung): nothing was done. desk_status and desk_log still answer."
        private const val UNENDED = "The app's window began this and had not ended it more than a minute later: whether it was done is not known. desk_status and desk_log still answer."
        const val PAGES_MAX = 20
        const val PAGES_KEPT_MS = 10 * 60_000L
    }
}
