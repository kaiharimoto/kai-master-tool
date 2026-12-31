package com.kaiharimoto.neue.ai

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.Unanswered
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarPlay
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyLine
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.Proposals
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.text.Block
import com.kaiharimoto.mastertool.core.ai.text.CardLine
import com.kaiharimoto.mastertool.core.ai.text.ChatFollow
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.ai.text.Inline
import com.kaiharimoto.mastertool.core.ai.text.MarkdownMemo
import com.kaiharimoto.mastertool.core.duel.ai.AiCue
import com.kaiharimoto.mastertool.core.duel.effects.FxOffer
import com.kaiharimoto.mastertool.core.duel.effects.FxOffers
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.ai.avatar.AiAvatar
import com.kaiharimoto.neue.ai.avatar.AiName
import com.kaiharimoto.neue.ai.avatar.AvatarSizes
import com.kaiharimoto.neue.ai.chessy.chessySpot
import com.kaiharimoto.neue.ai.chessy.holdFace
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.reportsTextFocus
import com.kaiharimoto.neue.pages.EndsOrLines
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.sync.lastSynced
import java.io.File
import com.kaiharimoto.neue.theme.GroundRest
import com.kaiharimoto.neue.theme.HoldGroundWhile
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** One thing drawn in the transcript. */
private sealed interface Entry {
    /** [queued]: written while Ai worked and read where it stands (2026-12). */
    data class Person(val text: String, val images: List<Part.Image> = emptyList(), val queued: Boolean = false, val claude: Boolean = false) : Entry
    data class Reply(val text: String, val check: FactCheck.Check? = null) : Entry
    data class Line(val summary: String, val isError: Boolean) : Entry
    data class Thought(val text: String) : Entry

    /** Ai's `fx_request` (Phase D step 2): a request card with the cards, the cost, Write and Not now. */
    data class Request(val offer: FxOffer) : Entry

    /** Ai's `deck_propose` (Phase G, G.9): a change with its cards, why, its numbers, Apply and Not now. */
    data class Proposed(val proposal: Proposal) : Entry

    /** Where the summary begins (1.0.56): the turns above it are sent as the summary, not as themselves. */
    data class Summarized(val summary: String, val carried: Boolean) : Entry
}

/** The conversation as rows: the person's words, Ai's words, and a line for each thing Ai did. */
private fun rows(
    turns: List<ChatTurn>,
    summarized: Int = 0,
    summary: String = "",
    carried: Boolean = false,
    checks: List<FactCheck.Check> = emptyList(),
): List<Entry> = buildList {
    if (carried && summary.isNotBlank()) add(Entry.Summarized(summary, carried = true))
    turns.forEachIndexed { i, turn ->
        if (i == summarized && summarized > 0 && summary.isNotBlank()) add(Entry.Summarized(summary, carried = false))
        when {
            turn.role == Role.USER && turn.isToolResults -> turn.toolResults.forEach { r ->
                // (the person's queued words, read with these results, are added after them below)
                val offer = if (r.name == "fx_request" && !r.isError) FxOffers.read(r.content) else null
                val proposal = if (r.name.removePrefix("mcp__neue__") == "deck_propose" && !r.isError) Proposals.read(r.content) else null
                add(
                    when {
                        offer != null -> Entry.Request(offer)
                        proposal != null -> Entry.Proposed(proposal)
                        else -> Entry.Line(r.summary.ifBlank { r.name }, r.isError)
                    },
                )
            }
            turn.role == Role.USER && turn.hasQueued -> Unit
            // The crew's supervisor's cue (G1): the app's line, never the person's words.
            turn.role == Role.USER && turn.by == CrewCarryOn.BY -> add(Entry.Line(turn.text.removePrefix(CrewCarryOn.LEAD).let { "The app: $it" }, false))
            // A cue at the duel table (B62): a button's words or a watch's, the app's line too.
            turn.role == Role.USER && turn.by == AiCue.BY -> add(Entry.Line("The app: ${turn.text}", false))
            // A scheduled run's brief: put in by the app's clock, never the person's words.
            turn.role == Role.USER && turn.by == Schedules.BY -> add(Entry.Line("Scheduled: ${turn.text}", false))
            // Claude's turns (S6) on the person's side of the page, under Claude's name and without the lead the model reads.
            turn.role == Role.USER && turn.by == OperatorWords.BY -> if (turn.text.isNotBlank()) add(Entry.Person(turn.text.removePrefix(OperatorWords.LEAD), claude = true))
            turn.role == Role.USER -> if (turn.text.isNotBlank() || turn.images.isNotEmpty()) add(Entry.Person(turn.text, turn.images))
            else -> {
                turn.parts.filterIsInstance<Part.Reasoning>().forEach { add(Entry.Thought(it.text)) }
                turn.parts.filterIsInstance<Part.Activity>().forEach { add(Entry.Line(if (it.summary.isNotBlank()) it.summary else it.name, it.isError)) }
                turn.text.takeIf { it.isNotBlank() }?.let { add(Entry.Reply(it, checks.lastOrNull { c -> c.turn == i })) }
            }
        }
        // Words the person queued while Ai worked (2026-12), where the run read them (`ChatTurn.personWords`).
        if (turn.role == Role.USER && turn.hasQueued) turn.personWords.forEach { add(Entry.Person(it, queued = true)) }
    }
}.joinSteps()

/** Steps that went well, one after another, on one line joined by ` · `; a failed one stands alone, in ink. */
private fun List<Entry>.joinSteps(): List<Entry> = buildList {
    for (e in this@joinSteps) {
        val last = lastOrNull()
        if (e is Entry.Line && !e.isError && last is Entry.Line && !last.isError) {
            set(size - 1, Entry.Line(last.summary + " · " + e.summary, false))
        } else {
            add(e)
        }
    }
}

/**
 * The conversation (Ai, 1.0.43): the person's words under `You`, Ai's under its name in its
 * own markdown, and a quiet line for each thing it did — "Added 3 Ash Blossom", "Could not:
 * add Maxx "C"". Below the last reply, whatever Ai is waiting on: a confirm, a question with
 * its answers, or what went wrong.
 */
@Composable
fun Transcript(ai: AiState, modifier: Modifier = Modifier) {
    val session = ai.session
    val checks = remember(session, ai.running, ai.prefs.factCheck, ai.prefs.connections) { session?.let(ai::checksShown).orEmpty() }
    val rows = remember(session?.turns, session?.summarized, session?.summary, checks) {
        rows(session?.turns.orEmpty(), session?.summarized ?: 0, session?.summary.orEmpty(), session?.carriedFrom != null, checks)
    }
    val broke = unansweredHere(ai)
    val list = rememberLazyListState()
    // Material's ground holds still while the conversation scrolls (MATERIAL.md §6).
    HoldGroundWhile(GroundRest.Why.SCROLL) { list.isScrollInProgress }
    val tail = rows.size + (if (ai.streaming.isNotEmpty()) 1 else 0) + (if (ai.reasoning.isNotEmpty()) 1 else 0) + ai.todos.size + (if (crewShown(ai) != null) 1 else 0) + (if (ai.confirm != null) 1 else 0) + (if (ai.question != null) 1 else 0) + (if (ai.problem != null) 1 else 0) + ai.activity.size
    // It keeps up with Ai only while the reader is at the end (1.0.61, `ChatFollow`): a scroll the
    // reader lets go of elsewhere is left alone, and the end is the end, not the newest item's top.
    val follow = remember(session?.id) { ChatFollow() }
    // Which thoughts are open, by their start: one watched open as it streamed stays open when it is
    // filed after the step, or the conversation shrinks under whoever is reading it (1.0.61).
    val opened = remember(session?.id) { androidx.compose.runtime.mutableStateMapOf<String, Boolean>() }
    val ours = remember { booleanArrayOf(false) }
    LaunchedEffect(list) {
        androidx.compose.runtime.snapshotFlow { list.isScrollInProgress }.collect { moving ->
            if (!moving && !ours[0]) follow.readerScrolled(atEnd = !list.canScrollForward)
        }
    }
    LaunchedEffect(ai.running) { if (ai.running) follow.sent() }
    // The soft keyboard coming up shrinks the list from below and hides its end: a reader who was at the end is taken
    // back there (the red team, 2026-10).
    LaunchedEffect(list, follow) {
        var was = 0
        androidx.compose.runtime.snapshotFlow { list.layoutInfo.viewportSize.height }.collect { tall ->
            val shrank = tall in 1 until was
            was = tall
            val last = list.layoutInfo.totalItemsCount - 1
            if (shrank && last >= 0 && follow.shouldFollow(readerScrolling = list.isScrollInProgress)) {
                ours[0] = true
                try {
                    list.scrollToItem(last, 1_000_000)
                } finally {
                    ours[0] = false
                }
            }
        }
    }
    LaunchedEffect(tail, ai.streaming.length / 80, ai.reasoning.length / 200) {
        val last = list.layoutInfo.totalItemsCount - 1
        if (last < 0 || !follow.shouldFollow(readerScrolling = list.isScrollInProgress)) return@LaunchedEffect
        ours[0] = true
        try {
            // A large offset past the last item's top: the list stops at its true end.
            list.scrollToItem(last, 1_000_000)
        } finally {
            ours[0] = false
        }
    }
    if (rows.isEmpty() && !ai.running) {
        Greeting(ai, modifier)
        return
    }
    run {
        LazyColumn(
            modifier.fillMaxSize(),
            state = list,
            contentPadding = androidx.compose.foundation.layout.PaddingValues(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(rows) { row ->
                when (row) {
                    is Entry.Person -> PersonSays(ai, row.text, row.images, row.queued, row.claude)
                    is Entry.Reply -> {
                        ReplyView(ai, row.text)
                        row.check?.let { CheckLine(it) }
                    }
                    is Entry.Line -> ActivityLine(row.summary, row.isError)
                    is Entry.Thought -> ReasoningView(ai, row.text, live = false, opened)
                    is Entry.Request -> FxRequestCard(ai, row.offer)
                    is Entry.Proposed -> ProposalCard(ai, row.proposal)
                    is Entry.Summarized -> SummaryMark(row.summary, row.carried)
                }
            }
            broke?.let { words -> item { Words(words, quiet = true) } }
            if (ai.reasoning.isNotBlank()) item { ReasoningView(ai, ai.reasoning, live = true, opened) }
            if (ai.todos.isNotEmpty()) item { TodoView(ai.todos) }
            crewShown(ai)?.let { crew -> item { CrewBlock(ai, crew) } }
            // Finished crews of this conversation from the person's other devices (O.5d): history, read-only.
            ai.session?.id?.let { conversation -> item(key = "crew-elsewhere") { CrewElsewhere(ai, conversation) } }
            items(ai.activity) { ActivityLine(it.summary.ifBlank { it.name }, it.isError) }
            if (ai.streaming.isNotEmpty()) item { ReplyView(ai, ai.streaming, live = true) }
            ai.confirm?.let { c -> item { ConfirmCard(c) } }
            ai.question?.let { q -> item { QuestionCard(ai, q) } }
            ai.problem?.let { (message, connection) -> item { ProblemCard(message, connection) { ai.openWizard() } } }
            ai.notice?.takeIf { !ai.running }?.let { n -> item { ActivityLine(n, isError = false) } }
            if (ai.videoKeyAsked && !ai.running) item { VideoKeyCard(ai) }
        }
    }
}

@Composable
private fun Greeting(ai: AiState, modifier: Modifier) {
    val c = Nu.colors
    // The first time the conversation opens empty, Ai winks hello (1.0.52).
    LaunchedEffect(Unit) {
        if (!ai.greeted) {
            ai.greeted = true
            ai.express(Expression.WINK, 3)
        }
    }
    val chessy = com.kaiharimoto.neue.ai.chessy.LocalChessy.current != null
    // Over a soft keyboard it is taller than its room: it scrolls, rather than its face squeezed and its last rows cut (B793).
    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        val face: @Composable () -> Unit = {
            AiAvatar(
                ai.face,
                if (chessy) com.kaiharimoto.neue.ai.chessy.ChessySizes.greeting else AvatarSizes.greeting,
                pointer = { ai.h.cursor.position },
                name = ai.name,
            )
        }
        // her name glitches here, where a new chat meets her (kai: here and nowhere else): `chessy`, lower case, in
        // JetBrains Mono at Title's size, her ears mark gone from chrome (NEUE-UI §15)
        val chessyTitle = NuType.code(LocalNuFonts.current, 20.sp, leading = 28f / 20f)
        val name: @Composable () -> Unit = {
            if (chessy) com.kaiharimoto.neue.ai.chessy.ChessyGlitchName(ChessyLine.NAME, c.ink, style = chessyTitle)
            else Title(ai.name)
        }
        // on Android her name stands at her side, not under her (kai, 1.1.31: "for better use of space")
        if (chessy && Platform.os == DesktopOs.ANDROID) {
            // her ears over her name, and the name made smaller only if the room beside her is too narrow for it (kai: "it
            // says chess instead of Chessy")
            val h1 = chessyTitle
            val measurer = androidx.compose.ui.text.rememberTextMeasurer()
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                face()
                androidx.compose.foundation.layout.BoxWithConstraints(Modifier.weight(1f)) {
                    val room = constraints.maxWidth.toFloat() * .96f
                    val wide = measurer.measure(ChessyLine.NAME, h1).size.width.toFloat()
                    val fitted = if (wide > room && wide > 0f) h1.copy(fontSize = h1.fontSize * (room / wide)) else h1
                    com.kaiharimoto.neue.ai.chessy.ChessyGlitchName(ChessyLine.NAME, c.ink, style = fitted, stacked = true)
                }
            }
        } else {
            face()
            name()
        }
        // What the last conversation's end had to say, a lesson's that its room was used up: nothing else here draws it (B729).
        ai.notice?.let { ActivityLine(it, isError = false) }
        Words(
            "Ask me anything about the game, or have me do it: build a deck, tune the one that is open, sort it into groups, " +
                "write a siding plan, read the latest tournament results, change a setting. I remember what you tell me.",
        )
        Suggestions(ai)
        Action("What can you do?", { ai.demoOpen = true }, Modifier.flushStart(), goes = true)
    }
}

/** What to ask Ai now: the Greeting's suggestions, and the bar's marquee when it is idle. */
internal fun ideas(ai: AiState): List<String> {
    val deck = ai.h.builder.deck
    return buildList {
        if (deck.totalCards > 0) {
            add("Assess this deck")
            add("Sort this deck into groups")
        }
        add("Build me a deck")
        if (deck.totalCards > 0) add("Which cards here are limited?") else add("Explain going first versus second")
        if (ai.h.webs.library.webs.isNotEmpty()) add("Write siding plans for my web")
        if (AiState.PHASE >= 2) add("What is topping in the TCG right now?")
        if (AiState.PHASE >= 2 && ai.h.webs.library.webs.isEmpty()) add("Build a web of the current field")
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Suggestions(ai: AiState) {
    val ideas = ideas(ai)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ideas.forEach { idea -> Tag(idea, selected = false, onClick = { ai.draft = idea; ai.focusTick++ }, caption = "Ask") }
    }
}

@Composable
private fun PersonSays(ai: AiState, text: String, images: List<Part.Image>, queued: Boolean = false, claude: Boolean = false) {
    // Board `06-ai`: `You` over the words, in the column like Ai's — no grey box, no right edge (Neue UI).
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
        // Sent while Ai worked, and read here (2026-12): said, so the order on the page is the order it was read in.
        // Claude at the desk said this, for the person (S6): never their words, so it is never headed `You`.
        Label(listOfNotNull(if (claude) "Claude, for you" else "You", if (queued) "read while it worked" else null).joinToString(" · "))
        // What they showed (1.0.55), above what they said, as they sent it.
        if (images.isNotEmpty()) SentPictures(ai, images)
        if (text.isNotBlank()) SelectionContainer { Words(text) }
    }
}

/**
 * An answer's check (1.0.58): one line under it — how many claims were checked against the card
 * text, how many could not be confirmed, or that one was wrong and is corrected below — which
 * opens to every claim, its verdict and where it was checked.
 */
@Composable
internal fun CheckLine(check: FactCheck.Check, against: String = "the card text") {
    // Nothing to open: no claim was looked at.
    if (check.notRun) return Label(FactCheck.summary(check), Modifier.padding(top = 4.dp), quiet = true, maxLines = Int.MAX_VALUE)
    var open by remember { mutableStateOf(false) }
    val source = remember { MutableInteractionSource() }
    val wrong = check.wrong.isNotEmpty()
    val touch = LocalTouchFirst.current
    Column(Modifier.fillMaxWidth().padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            Modifier
                // a finger's line to open (the red team, 2026-10): a mono line alone is too thin to hit
                .let { if (touch) it.heightIn(min = TouchMetrics.LINK.dp) else it }
                .cursorPointer(caption = if (open) "Hide" else "Show")
                .muClickable(interactionSource = source) { open = !open },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            // Quiet unless a claim was wrong; the pointer changes nothing on the words (NEUE-UI §6.3).
            Label(FactCheck.summary(check, against) + if (open) "" else "…", quiet = !wrong, maxLines = Int.MAX_VALUE)
        }
        if (open) {
            Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                check.claims.forEach { claim ->
                    // Each claim under its verdict in words (the family has no tick or cross); a wrong one in Medium.
                    Column(Modifier.fillMaxWidth()) {
                        val wrongOne = !claim.opinion && claim.verdict == FactCheck.Verdict.WRONG
                        Label(
                            when {
                                // An opinion (F.2): advice nothing could check — said so, never a verdict.
                                claim.opinion -> "Opinion, unchecked"
                                claim.verdict == FactCheck.Verdict.OK -> "Right"
                                wrongOne -> "Wrong"
                                else -> "Could not be confirmed"
                            },
                            quiet = !wrongOne,
                        )
                        Words(claim.claim)
                        if (claim.correction.isNotBlank()) Words("In fact: ${claim.correction}", medium = wrongOne)
                        if (claim.source.isNotBlank()) Words(claim.source, quiet = true)
                    }
                }
            }
        }
    }
}

/**
 * Where the summary begins (1.0.56): a rule and a line saying what is above it is sent as a
 * summary now; a click shows the summary itself.
 */
@Composable
private fun SummaryMark(summary: String, carried: Boolean) {
    var open by remember { mutableStateOf(false) }
    val source = remember { MutableInteractionSource() }
    val touch = LocalTouchFirst.current
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            Modifier
                .fillMaxWidth()
                .let { if (touch) it.heightIn(min = TouchMetrics.LINK.dp) else it }
                .cursorPointer(caption = if (open) "Hide" else "Show")
                .muClickable(interactionSource = source) { open = !open },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Where the summary begins: a line of its own between space, no rule (NEUE-UI §6.13).
            Label(
                (if (carried) "Carried on from an earlier conversation" else "Above: summarised to fit") + if (open) " · Hide the summary" else " · Show the summary",
                quiet = true,
                maxLines = Int.MAX_VALUE,
            )
        }
        if (open) {
            Box(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2)) {
                SelectionContainer { Words(summary) }
            }
        }
    }
}

@Composable
internal fun ActivityLine(summary: String, isError: Boolean) {
    // Board `06-ai`: what it did, in Label quiet; what failed, in ink and said so.
    Label(if (isError) "Could not: $summary" else summary, quiet = !isError, maxLines = Int.MAX_VALUE)
}

/** Ai's words: its markdown in the app's type, and a chip for each card it named. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ReplyView(ai: AiState, text: String, live: Boolean = false) {
    val c = Nu.colors
    // While it streams only the end changes: the blocks before it are kept, the same objects (1.0.92).
    val memo = remember { MarkdownMemo() }
    val blocks = remember(text, live) { if (live) memo.parse(text, streaming = true) else ChatMarkdown.parse(text) }
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        AiName(ai.name, c.ink)
        SelectionContainer {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { blocks.forEach { MarkdownBlock(ai, it) } }
        }
        if (!live) {
            val names = remember(text) { ChatMarkdown.cards(text) }
            val cards = names.mapNotNull { ai.h.builder.index.byName(it) }
            if (cards.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    cards.take(12).forEach { CardChip(ai, it) }
                }
            }
        }
    }
}

/** A card Ai named: hover reads it in the inspector, a click opens it large. */
@Composable
private fun CardChip(ai: AiState, card: com.kaiharimoto.mastertool.core.model.Card) {
    val neue = ai.h.neue
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    LaunchedEffect(hovered) {
        if (hovered) neue.hovered = card else if (neue.hovered == card) neue.hovered = null
    }
    Box(
        Modifier
            .hoverable(source)
            .cursorPointer(caption = "Open")
            .muClickable(interactionSource = source) { neue.viewing = Viewing(card, null, 0) },
    ) {
        Words(card.name, medium = hovered, maxLines = 1)
    }
}

/**
 * What a card named in a reply's words does when it is clicked (1.0.55): opens it large. Given by
 * [MarkdownBlock], so every block's words — paragraphs, lists, tables, a combo's steps — link alike.
 */
internal val LocalCardLink = androidx.compose.runtime.compositionLocalOf<((String) -> Unit)?> { null }

/**
 * Cards named in words drawn with their art too, a small card set in the line before the name (kai, for Ai World:
 * "integrate card images where possible/needed for maximum visual pickup"). Ai World provides it — Thoughts, the
 * Library, a page — and the Ai panel keeps its words. Only a name the pool knows gets a picture.
 */
val LocalCardChips = androidx.compose.runtime.compositionLocalOf { false }

/** Who a card's name is, for [styled]'s inline art: given by [MarkdownBlock]. */
private val LocalCardKnown = androidx.compose.runtime.compositionLocalOf<((String) -> Boolean)?> { null }

/** The inline id of a card's art before its name. */
private fun chipId(name: String) = "card:$name"

/**
 * Words with their cards' art in the line, where [LocalCardChips] is on: the art [ChatCard] draws (the person's chosen
 * artwork, the small render at the size drawn), as tall as a capital and a half, a click on it opening the card large.
 */
@Composable
internal fun InlineWords(ai: AiState, inlines: List<Inline>, modifier: Modifier = Modifier, style: androidx.compose.ui.text.TextStyle, color: androidx.compose.ui.graphics.Color) {
    val text = styled(inlines)
    if (!LocalCardChips.current) {
        NuText(text, modifier, style = style, color = color)
        return
    }
    val names = remember(inlines) { inlines.filterIsInstance<Inline.Card>().map { it.name }.distinct() }
    val density = androidx.compose.ui.platform.LocalDensity.current
    val tall = style.fontSize.value * 1.4f
    val wide = tall * com.kaiharimoto.neue.cards.CARD_RATIO
    val map = remember(names, tall, density) {
        names.associate { name ->
            chipId(name) to androidx.compose.foundation.text.InlineTextContent(
                androidx.compose.ui.text.Placeholder((wide + 4f).sp, tall.sp, androidx.compose.ui.text.PlaceholderVerticalAlign.TextCenter),
            ) { ChatCard(ai, name, with(density) { wide.sp.toDp() }) }
        }
    }
    NuText(text, modifier, style = style, color = color, inlineContent = map)
}

@Composable
internal fun MarkdownBlock(ai: AiState, block: Block) {
    val open: (String) -> Unit = remember(ai) { { name -> cardNamed(ai, name)?.let { ai.h.neue.viewing = Viewing(it, null, 0) } } }
    val known: (String) -> Boolean = remember(ai, ai.h.builder.index.size) { { name -> cardNamed(ai, name) != null } }
    androidx.compose.runtime.CompositionLocalProvider(LocalCardLink provides open, LocalCardKnown provides known) { BlockBody(ai, block) }
}

@Composable
private fun BlockBody(ai: AiState, block: Block) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    when (block) {
        is Block.Heading -> InlineWords(ai, block.inlines, style = NuType.textMedium(f), color = c.ink)
        is Block.Paragraph -> InlineWords(ai, block.inlines, style = NuType.text(f), color = c.ink)
        is Block.Bullets -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            block.items.forEach { item ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Words("–", quiet = true)
                    InlineWords(ai, item, style = NuType.text(f), color = c.ink)
                }
            }
        }
        is Block.Numbered -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            block.items.forEachIndexed { n, item ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Words((block.start + n).toString().padStart(2, '0'), quiet = true)
                    InlineWords(ai, item, style = NuType.text(f), color = c.ink)
                }
            }
        }
        // Code is content (NEUE-UI §3.2): its own face, set apart by space.
        is Block.Code -> Box(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2)) { NuText(block.text, style = NuType.code(f), color = c.ink) }
        is Block.Chart -> ChartBlock(block.chart)
        is Block.Cards -> CardsBlock(ai, block)
        is Block.Deck -> DeckBlock(ai, block)
        is Block.Compare -> CompareBlock(ai, block)
        is Block.Line -> LineBlock(ai, block)
        is Block.Board -> BoardBlock(ai, block)
        is Block.Pending -> PendingBlock(block)
        // A quote stands in by a gutter, with no rule down its side (NEUE-UI §6.13).
        is Block.Quote -> Row(Modifier.padding(start = NuGrid.gutter)) { InlineWords(ai, block.inlines, style = NuType.text(f), color = c.ink) }
        is Block.Table -> TableBlock(block) { styled(it) }
        // A rule is space (§6.13): half a line, where the line was.
        Block.Rule -> Space(height = NuGrid.line / 2)
    }
}

@Composable
internal fun styled(inlines: List<Inline>): AnnotatedString {
    val f = LocalNuFonts.current
    val code = NuType.code(f).fontFamily
    val link = LocalCardLink.current
    val known = if (LocalCardChips.current) LocalCardKnown.current else null
    val card = SpanStyle(fontWeight = FontWeight.Medium, textDecoration = TextDecoration.Underline)
    return buildAnnotatedString {
        inlines.forEach { i ->
            when (i) {
                is Inline.Text -> append(i.text)
                is Inline.Bold -> withStyle(SpanStyle(fontWeight = FontWeight.Medium)) { append(i.text) }
                is Inline.Italic -> withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(i.text) }
                is Inline.Code -> withStyle(SpanStyle(fontFamily = code)) { append(i.text) }
                is Inline.Card -> if (known?.invoke(i.name) == true) {
                    appendInlineContent(chipId(i.name), "•")
                    withLink(
                        androidx.compose.ui.text.LinkAnnotation.Clickable(
                            "card:${i.name}",
                            androidx.compose.ui.text.TextLinkStyles(style = card, hoveredStyle = card),
                        ) { link?.invoke(i.name) },
                    ) { append(i.name) }
                } else if (link != null) {
                    // A card in the words opens large on a click (1.0.55); it was only underlined.
                    withLink(
                        androidx.compose.ui.text.LinkAnnotation.Clickable(
                            "card:${i.name}",
                            androidx.compose.ui.text.TextLinkStyles(style = card, hoveredStyle = card),
                        ) { link(i.name) },
                    ) { append(i.name) }
                } else {
                    withStyle(card) { append(i.name) }
                }
            }
        }
    }
}

@Composable
private fun ConfirmCard(c: Confirm) {
    // An ask, set apart by space (no box): its words in Medium, the one to press last on its line.
    Column(
        Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        Words(c.title, medium = true)
        Words(c.detail)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Action("Don't", { c.reply(false) }, Modifier.flushStart())
            Action("Do it", { c.reply(true) }, primary = true)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun QuestionCard(ai: AiState, q: Question, numbered: Boolean = false) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    // [numbered]: the duel's log, where the digit keys pick its first six options (1.0.86) — shown with a keyboard only.
    val keys = numbered && LocalHardwareKeyboard.current
    // Kept on the question itself (1.0.63), so the row can be rebuilt without losing a word.
    var picked by q::picked
    var own by q::typed
    // An ask, set apart by space (no box), its question in Medium.
    Column(
        Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        // What it heard, before it asks whether it heard right (1.0.65): under its label, no tint.
        if (q.heard.isNotEmpty()) {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Label("What I heard")
                q.heard.forEach { point ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Words("–", quiet = true)
                        NuText(styled(ChatMarkdown.inline(point)), style = NuType.text(f), color = c.ink)
                    }
                }
            }
        }
        // The cards it asks about, as their art (1.0.48): a question about a card shows the card.
        if (q.cards.isNotEmpty()) {
            CardsBlock(ai, com.kaiharimoto.mastertool.core.ai.text.Block.Cards(q.cards.map { CardLine(1, it.name) }))
        }
        NuText(styled(ChatMarkdown.inline(q.question)), style = NuType.textMedium(f), color = c.ink)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            q.options.forEachIndexed { k, option ->
                val digit = if (keys && k < 6) "${k + 1}" else null
                Tag(option, selected = option in picked, onClick = {
                    if (q.multiple) picked = if (option in picked) picked - option else picked + option else q.reply(option)
                }, count = digit, caption = (if (q.multiple) "Choose" else "Answer") + (digit?.let { " · $it" } ?: ""))
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Field(own, { own = it }, Modifier.weight(1f), placeholder = "Or say it your way", dense = true, onSubmit = {
                val answer = (picked + listOfNotNull(own.trim().takeIf { it.isNotEmpty() })).joinToString("; ")
                if (answer.isNotBlank()) q.reply(answer)
            })
            if (q.multiple || own.isNotBlank()) {
                Action("Answer", {
                    val answer = (picked + listOfNotNull(own.trim().takeIf { it.isNotEmpty() })).joinToString("; ")
                    if (answer.isNotBlank()) q.reply(answer)
                }, primary = true, enabled = picked.isNotEmpty() || own.isNotBlank(), reason = "Choose or type an answer")
            }
        }
    }
}

@Composable
private fun ProblemCard(message: String, connection: Boolean, onFix: () -> Unit) {
    // What went wrong, in Medium and in words (no box, no cross).
    Column(
        Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        Words(message, medium = true)
        if (connection) Action("Fix the connection", onFix, Modifier.flushStart(), goes = true)
    }
}

/**
 * Where the person writes: Enter sends, Shift Enter breaks the line; Stop while Ai is
 * answering. The draft is [AiState.draft], so it survives the panel being closed.
 */
@Composable
fun Composer(ai: AiState, modifier: Modifier = Modifier, phone: Boolean = false, compact: Boolean = false) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val focus = remember { FocusRequester() }
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val style = NuType.text(f).copy(color = c.ink)
    // a tick asks once: a composer drawn again later (the chat put away for the takeover and brought back) does not take
    // focus again, or the keyboard comes up by itself (kai)
    LaunchedEffect(ai.focusTick) {
        if (ai.focusTick > ai.focusTaken) {
            ai.focusTaken = ai.focusTick
            runCatching { focus.requestFocus() }
        }
    }
    val pasteScope = androidx.compose.runtime.rememberCoroutineScope()
    Column(
        modifier
            .fillMaxWidth()
            .padding(NuGrid.gutter),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        FaceStrip(ai, phone, compact)
        // Messages sent while it works (2026-12): each read at its next step, or sent when it finishes.
        QueuedRows(ai)
        AttachedRow(ai)
        Box(
            Modifier
                .fillMaxWidth()
                .heightIn(min = NuGrid.line, max = 160.dp)
                .cursor(CursorMode.TEXT, fontSize = style.fontSize, singleLine = false, focused = focused),
        ) {
            if (ai.draft.isEmpty()) Words("Ask ${ai.name}…", quiet = true)
            BasicTextField(
                value = ai.composerField,
                onValueChange = { ai.composerField = it },
                textStyle = style,
                cursorBrush = SolidColor(c.ink),
                interactionSource = source,
                modifier = Modifier
                    .fillMaxWidth()
                    .focusRequester(focus)
                    .reportsTextFocus()
                    .onPreviewKeyEvent { e ->
                        val enter = e.key == Key.Enter || e.key == Key.NumPadEnter
                        val paste = e.key == Key.V && (e.isCtrlPressed || e.isMetaPressed) && e.type == KeyEventType.KeyDown
                        when {
                            enter && e.type == KeyEventType.KeyDown && !e.isShiftPressed -> {
                                // While Ai works, queued: never dropped, never an interruption (2026-12).
                                ai.submit(ai.draft)
                                true
                            }
                            // Esc in the box while it works stops it, the queue back in the box (2026-12, as Claude Code).
                            e.key == Key.Escape && e.type == KeyEventType.KeyDown && ai.running -> {
                                ai.stop()
                                true
                            }
                            // A copied picture goes with the message (1.0.55); copied words paste as ever.
                            paste && com.kaiharimoto.neue.platform.clipboardHasPicture() -> {
                                pasteScope.launch { com.kaiharimoto.neue.platform.pastedPicture()?.let(ai::attach) }
                                true
                            }
                            else -> false
                        }
                    },
            )
        }
        // In a small panel the last of these had no width while Ai worked, and it is Stop (B957).
        EndsOrLines(NuGrid.unit * 3, start = {
            // A picture: chosen here, pasted, or dropped anywhere on the panel (1.0.55).
            Tip("Attach a picture — or paste one, or drop it on the panel", above = true) {
                Action("Picture", { pasteScope.launch { choosePicture(ai) } }, caption = "Attach a picture")
            }
            // Speak instead of typing (1.0.57): the words go into the box to read over; talk mode sends them and answers aloud.
            Tip(
                if (ai.hearing) "Stop listening" else "Speak to ${ai.name}",
                kbd = DeskShortcuts.chordFor(DeskAction.AI_VOICE)?.let(DeskShortcuts::kbd),
                above = true,
            ) {
                Action(
                    if (ai.hearing) "Stop" else "Speak",
                    { ai.toggleVoice() },
                    toggled = (ai.hearing || ai.transcribing).takeIf { it },
                    enabled = !ai.talkMode && ai.voiceDownload == null,
                    reason = if (ai.talkMode) "Talk mode is listening" else "The speech model is downloading",
                )
            }
            Tip(if (ai.talkMode) "End talk mode" else "Talk mode: a conversation out loud — speak, hear the answer, speak again", above = true) {
                Action(if (ai.talkMode) "End talk" else "Talk", { ai.toggleTalk() }, toggled = ai.talkMode.takeIf { it })
            }
            // A phone's or a tablet's camera: a photo of a paper decklist or a board, straight to Ai.
            if (Platform.canTakePhoto) {
                Tip("Take a photo for ${ai.name} to see", above = true) {
                    Action("Photo", { pasteScope.launch { Platform.takePhoto()?.let(ai::attach) } }, opens = true)
                }
            }
        }, middle = {
            // A soft keyboard's Enter breaks the line, so on a finger with no keyboard the way to send is the button
            // (the red team, 2026-10): "Enter sends" was not true there.
            val enterSends = !LocalTouchFirst.current || LocalHardwareKeyboard.current
            when {
                ai.hearing -> VoiceMeter(ai)
                ai.voiceDownload != null -> Label("Downloading the speech model · ${((ai.voiceDownload ?: 0f) * 100).toInt()}%", quiet = true)
                ai.talkMode -> Label(if (ai.aloud) "Talk mode · speaking · End talk ends it" else "Talk mode · End talk ends it", quiet = true)
                // A hint is shown whole or not at all: at 344 dp "Enter sends" was cut to "Enter…" (slice 4c).
                else -> WholeOrNothing {
                    Label(
                        when {
                            ai.running && enterSends -> "Enter queues it · Esc stops"
                            ai.running -> "${ai.name} is answering · Queue to add"
                            !enterSends && phone -> "Tap Send to send"
                            !enterSends -> "Tap Send to send · Enter for a new line"
                            phone -> "Enter sends"
                            else -> "Enter sends"
                        },
                        quiet = true,
                    )
                }
            }
        }) {
            if (ai.running) {
                // Something typed while it works queues (2026-12); Stop gives the queue back to the box.
                if (ai.draft.isNotBlank() || ai.attached.isNotEmpty()) Action("Queue", { ai.submit(ai.draft) }, primary = true)
                Action("Stop", ai::stop)
            } else {
                Action("Send", { ai.send(ai.draft) }, primary = true, enabled = ai.draft.isNotBlank() || ai.attached.isNotEmpty(), reason = "Write something first")
            }
        }
    }
}

/** How loud the microphone is, as it listens (1.0.57): words and a figure that follows the voice (NEUE-UI §6.15). */
@Composable
private fun VoiceMeter(ai: AiState) {
    Working(
        if (ai.talkMode) "Talk mode · listening" else "Listening · pause to finish",
        "${((ai.voiceLevel * 6f).coerceIn(0f, 1f) * 100).toInt()}%",
    )
}

/**
 * Ai at the chat box (1.0.52, kai: "closer to the chat box like Claude and Grok Bot when
 * it thinks and displays its status"): its face on the composer's top edge, and beside it
 * its name and what it is doing — the tool's line while it works, Thinking, Writing,
 * Waiting on you — or, at rest, the kaomoji of the face it is wearing.
 */
@Composable
private fun FaceStrip(ai: AiState, phone: Boolean, compact: Boolean = false) {
    val face = ai.face
    val status = when {
        ai.checking && !ai.running -> "Checking its answer against the card text"
        ai.hearing -> "Listening"
        ai.transcribing -> "Writing down what you said"
        ai.aloud -> "Speaking"
        ai.confirm != null || ai.question != null -> "Waiting on you"
        ai.running -> ai.working ?: ai.status ?: when {
            ai.streaming.isNotEmpty() -> "Writing"
            ai.studying -> "Studying the deck"
            ai.refactoring -> "Refactoring the guide"
            ai.writing -> "Writing the guide"
            else -> "Thinking"
        }
        ai.handLine != null -> ai.handLine
        ai.problem != null -> "Could not finish"
        face == Expression.DONE -> "Done"
        face == Expression.SAD -> "Stopped"
        face == Expression.SLEEPING -> "Asleep"
        else -> null
    }
    // Chessy lives here (kai, 2026-10): more room than Ai's row, big enough to read her face; her copies stand clear of it
    val chessy = com.kaiharimoto.neue.ai.chessy.LocalChessy.current != null
    Row(
        if (chessy) Modifier.chessySpot(com.kaiharimoto.neue.ai.chessy.ChessyCrew.CHAT) else Modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (chessy) 14.dp else 10.dp),
    ) {
        AiAvatar(
            face,
            when {
                // the soft keyboard up on a phone: the glyph, or her ears — never her face under its least size
                compact -> AvatarSizes.bar
                chessy && phone -> com.kaiharimoto.neue.ai.chessy.ChessySizes.chatPhone
                chessy -> com.kaiharimoto.neue.ai.chessy.ChessySizes.chat
                phone -> AvatarSizes.composerPhone
                else -> AvatarSizes.composer
            },
            modifier = Modifier.avatarHand(ai),
            pointer = { ai.h.cursor.position },
            name = ai.name,
        )
        // Board `06-ai`: the name in Label, then the face it wears and what it is doing on one quiet line — changed at once,
        // as chrome is (§5): `( ·_· ) waiting for you`.
        Column(Modifier.weight(1f)) {
            Label(ai.name)
            Words(face.kaomoji + (status?.let { "  " + it.replaceFirstChar(Char::lowercaseChar) } ?: ""), quiet = true, maxLines = 1)
        }
    }
}

/**
 * What Ai thought on its way to an answer (1.0.47, kai: "the AI should think out loud at
 * least partially so the user can also learn with it"): a faint block with a rule down its
 * side, folded to its first lines unless the person opens it (Settings → Assistant →
 * Reasoning), open while it streams so it can be followed as it goes.
 */
@Composable
internal fun ReasoningView(ai: AiState, text: String, live: Boolean, opened: MutableMap<String, Boolean>) {
    val how = ai.prefs.showReasoning
    if (how == AiPrefs.REASONING_HIDDEN) return
    val startsOpen = live || how == AiPrefs.REASONING_OPEN || ai.tuning
    val key = text.trim().take(200)
    if (live) androidx.compose.runtime.SideEffect { if (key !in opened) opened[key] = true }
    val open = opened[key] ?: startsOpen
    val source = remember { MutableInteractionSource() }
    // Quiet words a gutter in, no rule down their side (NEUE-UI §6.13).
    Column(
        Modifier
            .fillMaxWidth()
            .padding(start = NuGrid.gutter),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(
            Modifier
                .let { if (LocalTouchFirst.current) it.heightIn(min = TouchMetrics.LINK.dp) else it }
                .cursorPointer(caption = if (open) "Fold" else "Read")
                .muClickable(interactionSource = source) { opened[key] = !open },
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Label(if (live) "Thinking" else "How it thought", quiet = true)
            Label(if (open) "−" else "+", quiet = true)
        }
        // Folded, its first lines whole and cut with … where they run out of room — never stopped mid-word with no mark.
        val shown = if (open) text.trim() else text.trim().lineSequence().filter { it.isNotBlank() }.take(2).joinToString("\n")
        Words(shown, quiet = true, maxLines = if (open) Int.MAX_VALUE else 2)
    }
}

/**
 * What is said under a question the app ended before it was answered (LATER 36), or null: never while Ai works, with a card of its
 * own waiting or what went wrong on show, nor where the conversation's swarm carries its root on by itself.
 */
internal fun unanswered(ai: AiState): String? {
    val s = ai.session ?: return null
    if (ai.running || ai.confirm != null || ai.question != null || ai.problem != null || ai.queued.isNotEmpty()) return null
    if (ai.crews.here) {
        // The crew's own word is there before what is shown of it.
        val resumes = ai.crews.budgeted(s.id)?.let { ai.crews.profileOf(s.id) } ?: ai.crews.shown[s.id]?.takeIf { !it.over }?.profile
        if (resumes?.sanitised()?.resume == true) return null
    }
    return Unanswered.words(s.turns, s.mode, ai.openedAt)
}

/** [unanswered], where no other device may still be at work on the answer: the disk is asked, off the frame, only where there is something to say. */
@Composable
private fun unansweredHere(ai: AiState): String? {
    val words = unanswered(ai)
    val s = ai.session
    val syncing = words != null && ai.h.sync.running
    var here by remember(words, s?.id, s?.updatedAt, syncing) { mutableStateOf(false) }
    LaunchedEffect(words, s?.id, s?.updatedAt, syncing) {
        if (words != null && s != null) here = withContext(Dispatchers.IO) { !elsewhere(s, syncing) }
    }
    return words?.takeIf { here }
}

/** Whether another device wrote [s] last, or while a sync is on its way may have. */
internal fun elsewhere(s: AiSession, syncing: Boolean): Boolean {
    val path = "ai/sessions/${AiMemory.safeId(s.id)}.json"
    val agreed = lastSynced(File(Platform.dataDir, "sync"))
    return if (agreed?.items?.get(path) == null) syncing else Unanswered.elsewhere(agreed, path, s.updatedAt)
}

private val AT: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm")

/** The conversation's crew, when it has started agents (Phase O, O.1), or waits for its provider. */
private fun crewShown(ai: AiState): CrewSnapshot? =
    ai.session?.id?.let { id -> if (ai.crews.here) ai.crews.shown[id] else null }?.takeIf { it.tasks.isNotEmpty() || ai.session?.id in ai.crews.waits }

/** "on Claude Code · Fable 5.2": a task's connection (from its lane) and the model that answered, or null for a lane of the app's own. */
private fun taskOn(ai: AiState, t: TaskView): String? {
    val id = t.lane.substringAfter(':', "").takeIf { it.isNotEmpty() } ?: return null
    val cn = ai.prefs.connections.firstOrNull { it.id == id } ?: return null
    val named = cn.label.ifBlank { Providers.byId(cn.provider)?.label ?: cn.provider }
    val model = t.served.ifBlank { t.model.ifBlank { cn.model } }
    return "on $named" + if (model.isBlank()) "" else " · " + ModelNames.shortLabel(model, cn.provider)
}

/**
 * The agents Ai started for this conversation (Phase O, O.1): each one's role, how it stands and its latest line, with Stop
 * for one or all of them. Words, never colour.
 */
@Composable
private fun CrewBlock(ai: AiState, crew: CrewSnapshot) {
    val conversation = ai.session?.id
    Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Agents · ${crew.active.size} working of ${crew.tasks.size}", Modifier.weight(1f))
            if (crew.active.isNotEmpty() || conversation in ai.crews.waits) Action("Stop all", { ai.crews.stop(conversation) })
        }
        ai.crews.waits[conversation]?.let { Words(CrewCarryOn.waits(AT.format(Instant.ofEpochMilli(it).atZone(ZoneId.systemDefault()))), quiet = true) }
        crew.tasks.forEach { t ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Label(t.id, quiet = true)
                val line = buildString {
                    append(t.role).append(" · ").append(t.state.word)
                    // Where it runs and on what (2026-12): its connection, and the model the provider says answered, else
                    // the one its route resolved to.
                    taskOn(ai, t)?.let { append(" · ").append(it) }
                    if (!t.state.ended && t.progress.isNotBlank()) append(" · ").append(t.progress)
                    if (t.state.ended && t.why.isNotBlank()) append(" · ").append(t.why)
                }
                val takesUp = t.state == TaskState.STOPPED && t.resumable && conversation != null
                val left = if (takesUp) ai.crews.leftBehind(ai.session) else null
                Words(line + left?.let { " · $it" }.orEmpty(), Modifier.weight(1f), quiet = t.state.ended, maxLines = if (left == null) 2 else 4)
                if (!t.state.ended) Action("Stop", { ai.crews.cancel(conversation, t.id) })
                // Stopped by the app closing (O.2b): taken up again from its transcript, on the connection it began on.
                if (takesUp && left == null && conversation != null) {
                    Action("Go on", { ai.scope.launch { ai.crews.resume(conversation, t.id)?.let { ai.notice = it } } })
                }
            }
        }
        val used = crew.spent.read + crew.spent.output
        if (used > 0) Words("%,d tokens".format(used), quiet = true)
        // A crew the person started (O.2): its profile and budget, the question when asked, the stop and what the reports took.
        crew.profile?.let { p ->
            Words("'${p.name}' · " + AiUsageTools.budgetLine(p.budget, conversation?.let { ai.crews.budgeted(it)?.shownUsed() }))
        }
        crew.asking?.let { Words(it, medium = true) }
        // The Questions tray (O.2b): an agent's call waiting for the person's yes, its own rows, never the panel's card.
        ai.crews.tray.filter { it.conversation == conversation }.forEach { row ->
            Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Words("${row.who} asks: ${row.title}", medium = true)
                if (row.detail.isNotBlank()) Words(row.detail, maxLines = 4)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Action("Yes", { row.reply(true) }, Modifier.flushStart())
                    Action("No", { row.reply(false) })
                }
            }
        }
        // The crew-wide review (O.4c): what the agents wrote, by task, each with Keep and Undo.
        if (conversation != null) CrewReviewRows(ai, conversation)
        crew.limit?.let { limit ->
            val after = crew.overrun.read + crew.overrun.output
            Words(limit + if (after > 0) " The reports took %,d tokens more.".format(after) else "")
        }
    }
}

/**
 * What a crew's agents wrote (O.4c), waiting for the person: grouped by task, each write with its own Keep and Undo. An
 * undo takes back only that write, and never what changed since. Left undecided, it is kept when the next crew begins.
 */
@Composable
internal fun CrewReviewRows(ai: AiState, conversation: String) {
    val rev = ai.crews.reviews.revision
    val all = remember(rev, conversation) { ai.crews.reviews.of(conversation) }
    val waiting = all.filter { it.pending }
    val rates = remember(all) { CrewReview.keepRate(all) }
    if (waiting.isEmpty() && rates.isEmpty()) return
    Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label("What the agents wrote · ${waiting.size} to review")
        CrewReview.byTask(waiting).forEach { (task, writes) ->
            Label(task + " · " + writes.first().role, quiet = true)
            writes.forEach { w ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    val what = when (w.kind) {
                        CrewWrite.MEMORY -> "${w.added.size} added, ${w.removed.size} removed"
                        CrewWrite.PLAYBOOK -> "${w.entries.size} entr${if (w.entries.size == 1) "y" else "ies"}: " + w.entries.joinToString { it.id }
                        CrewWrite.BOOK -> CrewReview.chapters(w).joinToString().ifEmpty { "the guide's front" }
                        else -> "changed"
                    }
                    val mark = if (w.tainted) " " + Taint.words(w.outside).replaceFirstChar(Char::titlecase) + " — it waits for your Keep." else ""
                    Words("${w.resource} — $what. ${w.words}$mark", Modifier.weight(1f), maxLines = 4)
                    Action("Keep", { ai.scope.launch(Dispatchers.IO) { ai.crews.reviews.keep(conversation, w.n) } })
                    Action("Undo", { ai.scope.launch(Dispatchers.IO) { ai.crews.reviews.undo(conversation, w.n)?.let { withContext(Dispatchers.Main) { ai.notice = it } } } })
                    // One-tap feedback (AUTONOMY §3): the person's word on the write, the loop's ground truth; never a decision.
                    Action("Good", { tapFeedback(ai, Feedback.crew(conversation, w.n), Feedback.GOOD) })
                    Action("Not good", { tapFeedback(ai, Feedback.crew(conversation, w.n), Feedback.NOT_GOOD) })
                }
            }
        }
        if (rates.isNotEmpty()) {
            Words("Kept: " + rates.entries.joinToString { (role, r) -> "${role}s ${r.first} of ${r.second}" }, quiet = true)
        }
    }
}

/** The person's tap on [target] (AUTONOMY §3): kept off the frame thread, said in a notice. */
private fun tapFeedback(ai: AiState, target: String, kind: String) {
    ai.scope.launch(Dispatchers.IO) {
        val kept = ai.feedback.tap(target, kind) != null
        withContext(Dispatchers.Main) { ai.notice = if (kept) "Marked ${if (kind == Feedback.GOOD) "good" else "not good"}: the loop is graded by it." else "That could not be marked." }
    }
}

/**
 * A conversation's finished crews from another device (O.5d): what its agents were asked and reported, shown as history —
 * nothing here is resumed, reviewed, or read by Ai.
 */
@Composable
private fun CrewElsewhere(ai: AiState, conversation: String) {
    val histories by produceState(emptyList<CrewHistory>(), conversation, ai.crews.reviews.revision) {
        value = withContext(Dispatchers.IO) { ai.crews.elsewhere(conversation) }
    }
    if (histories.isEmpty()) return
    Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label("Agents on another device · history, read-only")
        histories.forEach { hst ->
            hst.tasks.forEach { t ->
                Words("${t.id} · ${t.role} · ${t.state}" + (if (t.why.isNotBlank()) " · ${t.why}" else ""))
                if (t.report.isNotBlank()) Words(t.report, maxLines = 4)
            }
        }
    }
}

/** Ai's plan for the job in hand, as it works through it (`todo_write`, 1.0.47). */
@Composable
private fun TodoView(items: List<String>) {
    val steps = items.map { raw ->
        val t = raw.trim()
        when {
            t.startsWith("[x]", ignoreCase = true) -> Step.DONE to t.drop(3).trim()
            t.startsWith("[>]") -> Step.NOW to t.drop(3).trim()
            t.startsWith("[ ]") -> Step.LATER to t.drop(3).trim()
            else -> Step.LATER to t
        }
    }
    Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        // How far it is, in words (the family has no tick): the head counts what is done, the step in hand stands in Medium.
        Label("Plan · ${steps.count { it.first == Step.DONE }} of ${steps.size} done")
        steps.forEach { (step, words) ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Words(if (step == Step.NOW) "→" else "·", quiet = step != Step.NOW)
                Words(words, medium = step == Step.NOW, quiet = step == Step.DONE)
            }
        }
    }
}

/** A step of Ai's plan: done (quiet), the one in hand (Medium), or still to come. */
private enum class Step { DONE, NOW, LATER }

/**
 * The face answers a hand (1.0.54, kai: "let the user interact with the Ai avatar in various ways
 * to make it feel like it's really living and there"): a tap, a double tap, poking, a press held,
 * the pointer or a finger stroked back and forth (petting), and the pointer left resting on it —
 * each read by `AvatarPlay` (core) into a face and a line. Nothing moves but the face itself.
 */
private fun Modifier.avatarHand(ai: AiState): Modifier = composed {
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    var hovering by remember { mutableStateOf(false) }
    var pressed by remember { mutableStateOf(false) }
    var dwellAnswered by remember { mutableStateOf(false) }
    // Resting on it a while: shy of being looked at, once a visit.
    androidx.compose.runtime.LaunchedEffect(hovering) {
        if (!hovering) {
            dwellAnswered = false
            return@LaunchedEffect
        }
        kotlinx.coroutines.delay((AvatarPlay.DWELL * 1000).toLong())
        if (hovering && !pressed && !dwellAnswered) {
            dwellAnswered = true
            ai.touched(ai.play.dwell(AvatarPlay.DWELL))
        }
    }
    this
        .cursorPointer(caption = "Pet")
        .pointerInput(ai) {
            // Every move over the face, hovering or dragged: back and forth is petting.
            awaitPointerEventScope {
                while (true) {
                    val e = awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                    when (e.type) {
                        androidx.compose.ui.input.pointer.PointerEventType.Enter -> hovering = true
                        androidx.compose.ui.input.pointer.PointerEventType.Exit -> hovering = false
                        androidx.compose.ui.input.pointer.PointerEventType.Move -> e.changes.firstOrNull()?.let { ch ->
                            val dx = ch.position.x - ch.previousPosition.x
                            if (dx != 0f) ai.touched(ai.play.stroke(dx / density, ai.clock(), ai.mood.sleeping))
                        }
                        else -> Unit
                    }
                }
            }
        }
        .pointerInput(ai) {
            detectTapGestures(
                onPress = {
                    pressed = true
                    tryAwaitRelease()
                    pressed = false
                },
                onTap = { ai.touched(ai.play.tap(ai.clock(), ai.mood.sleeping)) },
                onDoubleTap = { ai.touched(ai.play.doubleTap(ai.clock())) },
                onLongPress = {
                    // held on Chessy, she comes out to play (kai's Easter egg); held on Ai, Ai is surprised, then shy
                    ai.touched(ai.holdFace(longer = false))
                    if (ai.amie == null) scope.launch {
                        kotlinx.coroutines.delay(((AvatarPlay.HOLD_LONGER - AvatarPlay.HOLD) * 1000).toLong())
                        if (pressed) ai.touched(ai.play.hold(longer = true))
                    }
                },
            )
        }
}

/** [content] at the end of the width it is given, whole, or nothing at all where it does not fit: never cut with an ellipsis. */
@Composable
private fun WholeOrNothing(content: @Composable () -> Unit) {
    androidx.compose.ui.layout.Layout(content, Modifier.fillMaxWidth()) { measurables, c ->
        val p = measurables.firstOrNull()?.measure(c.copy(minWidth = 0, maxWidth = androidx.compose.ui.unit.Constraints.Infinity))
        val w = if (c.hasBoundedWidth) c.maxWidth else (p?.width ?: 0)
        if (p == null || p.width > w) layout(w, 0) {} else layout(w, p.height) { p.place(w - p.width, 0) }
    }
}
