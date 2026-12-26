package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.shootout.bench.Reasons
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutRun
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.bench.TrialDraws
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.shootout.teach.TeachGate
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.byFinger
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.pages.PageHeader
import kotlinx.coroutines.withTimeoutOrNull

/**
 * 09 Shootout (1.1.2, Phase S stage 2; kai: "a data proven rating for each card/card pair in a deck, gathered by
 * comparing hands"): the deck — the builder's unless another is chosen — judged alone or against an opponent of its
 * web. A session shows one hand at a time, each chosen for what it teaches: your hand (and theirs) as large card art,
 * who goes first, game 1 or sided, the one question the hand asks and five answers under keys 1 to 5 (a click, or a
 * swipe on a phone); a comparison is two hands, ← or →. Its progress is the stop rule's line; it stops at any moment
 * with every answer kept. The results stand the situations side by side, and every number opens its hands.
 *
 * While a session runs the page header gives its room to the cards (design review, 1.1.6): the deck, Results, Trust
 * and Stop stand in the window's bar ([ShootoutBarItems]), or a slim row on a phone ([PhoneSessionRow]), as on Duel.
 *
 * Master UI throughout: ink on paper, the cards the only colour, and nothing moves but them.
 */
@Composable
fun ShootoutPage(h: NeueHolders) {
    val s = h.shootout
    // The deck read afresh — the builder's while the page follows it, a chosen one when it has changed.
    LaunchedEffect(h.builder.deckId, h.webs.loaded, h.decksReload, h.builder.index) {
        s.follow()
    }
    val phone = LocalPhone.current
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize()) {
            when {
                !s.running -> PageHeader(numeral = 9, title = "Shootout", subtitle = subtitle(s), barRoom = barRoom(h)) { HeaderActions(h, phone) }
                phone -> PhoneSessionRow(h)
            }
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when (s.view) {
                    Shootouts.View.SETUP -> SetupView(h)
                    Shootouts.View.TRIAL -> TrialView(h, phone)
                    Shootouts.View.RESULTS -> ResultsView(h, phone)
                    Shootouts.View.EXAM -> ExamView(h)
                    Shootouts.View.VERSUS -> VersusView(h, phone)
                }
            }
        }
        if (s.teach.trustOpen) TrustDialog(h)
        if (s.teach.rubricOpen) RubricDialog(h)
        if (s.view == Shootouts.View.VERSUS && s.versus.choosing) SubstituteChooser(h)
        s.behind?.let { TrialsDialog(h, it) }
        s.deckReading.writeUp?.let { WriteUpDialog(h, it) }
    }
}

/** The page's width under which its deck, its opponent, Results and Trust stand on the page and not in the bar. */
private val BAR_ROOM = 1060.dp

/** The same where Trust is there too, and Ai's face after it. */
private val BAR_ROOM_TEACHING = 1200.dp

internal fun barRoom(h: NeueHolders): Dp = if (h.ai.enabled && h.shootout.teachShown) BAR_ROOM_TEACHING else BAR_ROOM

/** The deck, the target and the hands judged: the header's line, and the bar's while a session runs. */
internal fun subtitle(s: Shootouts): String {
    val target = s.bench?.opponentName?.let { "Against $it" } ?: "The deck alone"
    return listOf(s.deckName.ifBlank { "No deck" }, target, "${ShootoutWords.hands(s.handsJudged)} judged").joinToString(" · ")
}

/** A key's chord as the table writes it, else [fallback]. */
internal fun keyOf(action: DeskAction, fallback: String) = DeskShortcuts.chordFor(action)?.let(DeskShortcuts::kbd) ?: fallback

/** A key on the desk only: a phone has no keys to press (design review, 1.1.6), and [Keys] hides it without a keyboard. */
@Composable
internal fun KeyCap(text: String) {
    if (!LocalPhone.current) Keys(text)
}

/**
 * The header's actions on Setup, Results and the exam (design review, 1.1.6: each action once): the deck and opponent,
 * Results and Trust with their keys. Begin is the body's; Stop is the bar's while a session runs.
 */
@Composable
private fun HeaderActions(h: NeueHolders, phone: Boolean) {
    val s = h.shootout
    val chosen = s.deckNamed
    if (s.decks.isNotEmpty()) {
        Choice.menu(chosen, s.decks.map { it.id }, { id -> s.decks.firstOrNull { it.id == id }?.name ?: "Choose a deck" }, { id ->
            s.chooseDeck(if (id == h.builder.deckId) null else id)
        }, Modifier.width(220.dp), name = "deck")
    }
    if (s.bench != null || s.opponents.isNotEmpty()) {
        val options = listOf<String?>(null) + s.opponents.map { it.id }
        Choice.menu(s.opponentId, options, { id -> if (id == null) "The deck alone" else "Against " + (s.opponents.firstOrNull { it.id == id }?.name ?: "?") }, s::chooseOpponent, Modifier.width(240.dp), name = "opponent")
    }
    // Card against card has its own results and stop: the header only leads back to the Shootout.
    if (s.view == Shootouts.View.VERSUS) {
        Action("Shootout", s.versus::leave)
        return
    }
    val onResults = s.view == Shootouts.View.RESULTS
    val none = s.handsJudged == 0
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Action(
            if (onResults) "Setup" else "Results", s::toggleResults,
            enabled = s.bench != null && (onResults || !none),
            reason = s.problem ?: "Judge a few hands first",
        )
        if (!phone) KeyCap(keyOf(DeskAction.SHOOTOUT_RESULTS, "R"))
    }
    // Trust is a teaching control: offered with the steps, not before (kai's choice, 1.1.8); the key still opens it.
    if (h.ai.enabled && s.teachShown) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Action("Trust", s.teach::openTrust, opens = true, enabled = s.bench != null, reason = s.problem)
            if (!phone) KeyCap(keyOf(DeskAction.SHOOTOUT_TRUST, "T"))
        }
    }
}

// ---- before a session -------------------------------------------------------------------------------------------

@Composable
private fun SetupView(h: NeueHolders) {
    val s = h.shootout
    val bench = s.bench
    val problem = s.problem
    val phone = LocalPhone.current
    if (bench == null) {
        if (problem != null) {
            EmptyState("Nothing to deal yet.", problem) {
                if (h.builder.deckId == null) Action("Save the deck", { h.builder.save { h.decksReload++ } }, Modifier.flushStart(), primary = true, goes = true)
            }
        } else {
            Working("Reading the deck", modifier = Modifier.padding(32.dp))
        }
        return
    }
    val scroll = rememberScrollState()
    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = if (phone) 16.dp else 32.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Title(bench.opponentName?.let { "Against $it" } ?: "The deck alone")
            Words(
                if (bench.alone) {
                    "You are shown an opening hand and who goes first, and say how often a hand like it does what the deck wants: from plays through to bricks. Each hand is chosen for what it would teach, so the ratings settle in far fewer hands than a shuffle would take."
                } else {
                    "You are shown your hand and theirs, which game and who goes first, and say how the game goes: from a clear win to a clear loss. Each card is rated per turn and per game, game 1 and after siding, pooled so a few sided hands borrow from many game 1 ones."
                },
            )
        }
        // Lying down a phone shows this much and no more: how to begin is in sight, not two screens under it (B1057).
        val teaching = h.ai.enabled && s.teachShown
        val beginsHere = lyingDown(h) && !teaching
        if (beginsHere) SetupActions(h, false)
        // A first visit sees what it is about to do (Phase G, G.4): a real hand of the deck over the scale it is answered on.
        if (s.log?.trials.isNullOrEmpty()) SetupPreview(h, bench.alone, phone)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Label("Which hands")
            val options = listOf<Stratum?>(null) + bench.strata
            val words: (Stratum?) -> String = { st -> st?.let { ShootoutWords.situation(it, bench.opponentName) } ?: "Mixed (recommended)" }
            // Five choices across a phone do not fit, and the sided ones fell off its edge: there it is a menu.
            if (phone) {
                Choice.menu(s.pinned, options, words, { s.pinned = it }, Modifier.fillMaxWidth(), name = "hands")
            } else {
                Choice.row(s.pinned, options, { it?.let(ShootoutWords::stratum) ?: "Mixed (recommended)" }, { s.pinned = it }, Modifier.flushStart())
            }
        }
        if (bench.waiting.isNotEmpty()) {
            Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Label("Waiting")
                bench.waiting.forEach { (stratum, why) ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Words(ShootoutWords.situation(stratum, bench.opponentName))
                        Words(why, Modifier.weight(1f, fill = false), quiet = true)
                    }
                }
                val deck = s.readDeck
                if (deck != null) Action("Write the plans on Siding", { h.webs.side(deck, s.opponentId) }, Modifier.flushStart(), goes = true)
            }
        }
        // Ai's reading of the deck before the first hand (S4.3): where the ratings start, every line the person's.
        AiReadingBlock(h)
        // Teaching Ai (Phase S stage 3) as numbered steps, offered once the person has judged a session's hands for the deck
        // or has taught Ai before (kai's choice, 1.1.8); a first visit is only for rating hands.
        LaunchedEffect(teaching, s.log?.trials?.size, s.log?.notes?.size, s.log?.trust, bench, h.ai.name) {
            if (teaching) s.teach.readProgress()
        }
        if (teaching) TeachSetup(h)
        if (!beginsHere) SetupActions(h, teaching)
        VersusEntry(h)
        Words("About ten minutes is a session. Stop whenever you like: every answer is kept, and the ratings carry over to the next one. The cards are rated per copy, against the card the deck would have dealt instead.", quiet = true)
        if (h.ai.enabled && !teaching) Words(TeachGate.line(s.deckTally, h.ai.name))
    }
}

/** What a trial looks like, before the first one: a hand dealt from the deck as a shuffle would, and the five answers, still. */
@Composable
private fun SetupPreview(h: NeueHolders, alone: Boolean, phone: Boolean) {
    val s = h.shootout
    val hand = remember(s.bench) { s.sampleHand() }
    if (hand.isEmpty()) return
    Column(Modifier.widthIn(max = 760.dp).padding(vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Label("A hand looks like this")
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Bottom) {
            hand.forEachIndexed { i, id -> key(i, id) { HandCard(h, id, if (phone) 56.dp else 88.dp, role = s.roleOf(id)) } }
        }
        Words(ShootoutWords.question(alone))
        AnswerScale(true, {}, alone, phone)
    }
}

// ---- a trial ----------------------------------------------------------------------------------------------------

@Composable
private fun TrialView(h: NeueHolders, phone: Boolean) {
    val s = h.shootout
    // On a phone where the hands would lose a row, the reasons and the note on the last hand stand behind one word (B1054);
    // looked at again when the window or what is said over the hands is another.
    var folded by remember(LocalWindowInfo.current.containerSize, s.fatigue != null, s.sessionMs >= ShootoutRun.SESSION_MS, s.teach.lastAnswered != null, s.teach.ask != null) { mutableStateOf(false) }
    val p = s.proposal
    val bench = s.bench
    // A phone has no room for a note, or for Ai's question, beside a hand to be judged: one thing at a time.
    if (noteAlone(h, phone)) {
        Column(Modifier.fillMaxSize().padding(horizontal = 12.dp).verticalScroll(rememberScrollState())) { AskCard(h) }
        return
    }
    if (p == null || bench == null) {
        Working(if (s.teach.routing) "${h.ai.name} is judging a hand of a kind it has earned" else "Choosing a hand", modifier = Modifier.padding(32.dp))
        return
    }
    var hint by remember { mutableStateOf<Answer?>(null) }
    if (lyingDown(h)) {
        TrialLying(h, p, bench.alone, bench.opponentName, hint) { hint = it }
        return
    }
    val pad = if (phone) 12.dp else 32.dp
    Column(Modifier.fillMaxSize().padding(horizontal = pad, vertical = if (phone) 10.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(if (phone) 8.dp else 12.dp)) {
        // The situation, and the session's progress.
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Title(ShootoutWords.situation(p.stratum, bench.opponentName), Modifier.weight(1f), maxLines = 2)
            if (!phone) Words(progressWords(s), quiet = true, maxLines = 1)
        }
        if (phone) Words(progressWords(s), quiet = true, maxLines = 2)
        // Two hands to choose from have no reasons to stand behind, so the note has its own way there.
        val short = folded && p is Proposal.Rate
        SessionNotes(h, short)
        val asking = s.asking
        if (asking != null) {
            WhyView(h, asking, bench.alone, phone, Modifier.weight(1f))
        } else {
            TrialBody(h, p, bench.alone, phone, hint, { hint = it }, short) { folded = true }
        }
    }
}

/** What a session says of itself under its progress: teaching's banner, that it is long enough, that it tires. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SessionNotes(h: NeueHolders, folded: Boolean = false) {
    val s = h.shootout
    TeachBanner(h, folded = folded)
    if (s.sessionMs >= ShootoutRun.SESSION_MS) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Words("Ten minutes in: a good place to stop. Every answer is kept.", Modifier.weight(1f, fill = false))
            Action("Stop and see the results", s::stop)
        }
    }
    // Fatigue (S4.1): what the session's answers say of its pace, as a suggestion only.
    s.fatigue?.let { f ->
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Words(f.words)
            Action("Stop here", s::stop)
            Action("Carry on", s::carryOn)
        }
    }
}

/**
 * A trial on a phone lying down (B105): what is asked stood under the hands and took their whole height, and an answer was
 * given to cards nobody saw. The hands stand on the left and what is asked of them on the right ([HandsBeside]).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TrialLying(h: NeueHolders, p: Proposal, alone: Boolean, opponent: String?, hint: Answer?, setHint: (Answer?) -> Unit) {
    val s = h.shootout
    val title = ShootoutWords.situation(p.stratum, opponent)
    val asking = s.asking
    if (asking != null) {
        val t = asking.trial
        HandsBeside(h, title, t.id, oneHand = true, swipes = false, hands = { WhyHands(h, asking, true, lying = true) }) {
            Words(progressWords(s), quiet = true, maxLines = 2)
            SessionNotes(h)
            Title(asking.question, maxLines = 3)
            Words(youSaid(t, alone))
            if (t.kind == StoredTrial.RATE) WhyRow(h, asking.tags, asking.decisive, alone, true, s::toggleTag)
            WhyDone(h, asking, true)
        }
        return
    }
    val theirs = s.theirShown(p)
    HandsBeside(
        h, title, p, oneHand = p is Proposal.Rate && theirs == null, pair = p is Proposal.Compare,
        said = lastSaid(h, alone, folded = false), swipes = p is Proposal.Rate,
        handsModifier = { up -> if (p is Proposal.Rate) Modifier.swipeToAnswer(onHint = setHint, onAnswer = s::answer, up = up) else Modifier },
        hands = {
            when (p) {
                is Proposal.Rate -> HandsLying(
                    h, s.myShown(p), theirs, s::drawMine, s::drawTheirs, roles = true, deciding = s.marks.decisive, onMark = s::markDeciding,
                )
                is Proposal.Compare -> CompareHands(h, p, maxWidth, maxHeight, true, lying = true)
            }
            SwipeHint(hint, alone)
        },
        more = {
            if (p is Proposal.Rate) WhyRow(h, s.marks.tags, s.marks.decisive, alone, true, s::toggleTag)
            Words(progressWords(s), quiet = true, maxLines = 2)
            SessionNotes(h)
        },
    ) {
        VerdictBox(h, alone)
        when (p) {
            is Proposal.Rate -> {
                AnswerList(s.thinking, s::answer, alone, aiSaid = h.shootout.teach.shownVerdict(h.ai.enabled), aiName = h.ai.name)
            }
            is Proposal.Compare -> {
                Words("Which would you rather open with?")
                // One hand stands over the other there, or beside it under theirs.
                val (one, other) = if (theirs != null) "← This one" to "This one →" else "The upper one" to "The lower one"
                FlowRow(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Action(one, { s.prefer(true) }, enabled = !s.thinking, reason = "Thinking")
                    Action(other, { s.prefer(false) }, enabled = !s.thinking, reason = "Thinking")
                }
            }
        }
    }
}

/** Whether a note, or Ai's question, has a phone's page to itself; the hand after it waits, and no key answers it unseen. */
internal fun noteAlone(h: NeueHolders, phone: Boolean): Boolean = phone && h.shootout.teach.ask != null && h.shootout.asking == null

/**
 * What a finger is told where no card is being read: that its note was kept, or the answer it gave, which a swipe says nothing
 * of, and where a note on it is written while that way is [folded] with the reasons. Null at a mouse, and before any answer.
 */
@Composable
private fun lastSaid(h: NeueHolders, alone: Boolean, folded: Boolean): String? {
    val s = h.shootout
    if (!LocalTouchFirst.current) return null
    if (s.teach.noted) return "Your note is kept with that hand."
    val t = s.teach.lastAnswered?.let { id -> s.log?.trials?.lastOrNull { it.id == id } } ?: return null
    return youSaid(t, alone) + if (folded && h.ai.enabled) " Note on the last hand is under Why." else ""
}

/** The answer kept in [t], in words. */
private fun youSaid(t: StoredTrial, alone: Boolean): String =
    if (t.kind == StoredTrial.COMPARE) {
        if (t.prefer == StoredTrial.LEFT) "You chose the first hand." else "You chose the second hand."
    } else {
        Answer.entries.firstOrNull { it.name == t.answer }?.let { "You answered: ${ShootoutWords.label(it, alone)}." } ?: ""
    }

/** The hands being judged, their answers and keys: the trial itself, under the progress and the banners. */
@Composable
private fun ColumnScope.TrialBody(h: NeueHolders, p: Proposal, alone: Boolean, phone: Boolean, hint: Answer?, setHint: (Answer?) -> Unit, folded: Boolean, onShort: () -> Unit) {
    val s = h.shootout
    run {
        BoxWithConstraints(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .let { m -> if (p is Proposal.Rate) m.swipeToAnswer(onHint = setHint, onAnswer = s::answer) else m },
        ) {
            when (p) {
                is Proposal.Rate -> RateHands(h, p, maxWidth, maxHeight, phone, onShort)
                is Proposal.Compare -> CompareHands(h, p, maxWidth, maxHeight, phone)
            }
            SwipeHint(hint, alone)
        }
        AskCard(h)
        if (h.shootout.teach.ask == null) ReadingStrip(s.reading, lastSaid(h, alone, folded), swipes = p is Proposal.Rate)
        VerdictBox(h, alone)
        when (p) {
            is Proposal.Rate -> {
                // The one question every rating asks, over its answers (design review, 1.1.6).
                if (folded) WhyFolded(h, alone) else Words(ShootoutWords.question(alone))
                AnswerScale(s.thinking, s::answer, alone, phone, aiSaid = h.shootout.teach.shownVerdict(h.ai.enabled), aiName = h.ai.name)
                if (!folded) WhyRow(h, s.marks.tags, s.marks.decisive, alone, phone, s::toggleTag)
            }
            is Proposal.Compare -> Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Words("Which would you rather open with?", Modifier.weight(1f))
                Action("← This one", { s.prefer(true) }, enabled = !s.thinking, reason = "Thinking")
                Action("This one →", { s.prefer(false) }, enabled = !s.thinking, reason = "Thinking")
            }
        }
        // Without a keyboard there are no keys to name (B123).
        if (!phone && LocalHardwareKeyboard.current) KeysLine(p is Proposal.Compare, alone)
    }
}

/** The answer a swipe would give, in Medium over the hands on a ground that stands over them (§6.9). */
@Composable
internal fun BoxScope.SwipeHint(hint: Answer?, alone: Boolean) {
    hint?.let { a ->
        Box(Modifier.align(Alignment.TopCenter).holdOver().padding(horizontal = 12.dp, vertical = 6.dp)) {
            Words(ShootoutWords.label(a, alone), medium = true, maxLines = 1)
        }
    }
}

/**
 * Why, optional (S4.1, S.md §1): the reasons the hand went as it did, each a tag to put on or take off, and the card that
 * decided it — a click on it in your hand, or C. They explain a rating and never move one.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun WhyRow(h: NeueHolders, tags: List<String>, decisive: Int?, alone: Boolean, phone: Boolean, toggle: (String) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("Why, if you like", Modifier.align(Alignment.CenterVertically).padding(end = 4.dp))
        // Each reason a word that stays on (§6.5): Medium while it is on the hand, quiet while it is not.
        Reasons.tagsFor(alone).forEach { tag ->
            key(tag) { Action(Reasons.words(tag), { toggle(tag) }, toggled = tag in tags, caption = if (tag in tags) "Take it off" else "Why it went so") }
        }
        val named = decisive?.let { h.shootout.card(it)?.name ?: it.toString() }
        Words(
            if (named != null) "Decided by $named" else if (LocalTouchFirst.current) "Tap the card that decided it" else "Click the card that decided it",
            Modifier.align(Alignment.CenterVertically).padding(start = 6.dp),
            quiet = named == null,
            maxLines = 1,
        )
    }
}

/** The question, and at its end the word that opens the reasons and the note on the last hand (B1054); how many are given after it. */
@Composable
private fun WhyFolded(h: NeueHolders, alone: Boolean) {
    val s = h.shootout
    val given = s.marks.tags.size + if (s.marks.decisive != null) 1 else 0
    var at by remember { mutableStateOf(Offset.Zero) }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Words(ShootoutWords.question(alone), Modifier.weight(1f))
        Action(
            if (given == 0) "Why" else "Why · $given",
            { h.neue.menu = reasonsMenu(h, alone, at) },
            Modifier.onGloballyPositioned { at = it.boundsInWindow().bottomLeft + Offset(0f, 4f) },
            toggled = true.takeIf { given > 0 },
            opens = true,
            caption = "The reasons, and a note on the last hand",
        )
    }
}

private fun reasonsMenu(h: NeueHolders, alone: Boolean, at: Offset): MenuSpec {
    val s = h.shootout
    return MenuSpec(
        at,
        listOf(MenuEntry(s.marks.decisive?.let { "Decided by ${s.card(it)?.name ?: it}" } ?: "Tap the card that decided it")) +
            Reasons.tagsFor(alone).map { tag -> MenuEntry(Reasons.words(tag), chosen = tag in s.marks.tags) { s.toggleTag(tag) } } +
            listOfNotNull(MenuEntry("Note on the last hand…", separatorBefore = true) { s.teach.noteOnLast() }.takeIf { h.ai.enabled && s.teach.lastAnswered != null && s.teach.ask == null }),
        // The card its first line asks for is pressed with the menu open: that press counts.
        beneath = { at -> s.markable.values.lastOrNull { (box, _) -> box.contains(at) }?.let { (_, id) -> s.markDeciding(id) } },
    )
}

/**
 * The surprise question (S4.1): the hand just answered stands again, with the answer given and how little chance the model
 * gave it, and one short "why?" — reasons, the deciding card, a few words. Done keeps them (Enter); Skip (Esc) goes on.
 */
@Composable
private fun WhyView(h: NeueHolders, a: Shootouts.WhyAsk, alone: Boolean, phone: Boolean, modifier: Modifier) {
    val s = h.shootout
    val t = a.trial
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (phone) 8.dp else 12.dp)) {
        Title(a.question, maxLines = 3)
        Words(youSaid(t, alone))
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) { WhyHands(h, a, phone) }
        if (t.kind == StoredTrial.RATE) WhyRow(h, a.tags, a.decisive, alone, phone, s::toggleTag)
        WhyDone(h, a, phone)
    }
}

/** The hand the surprise question is about, or a comparison's two by name. */
@Composable
private fun BoxWithConstraintsScope.WhyHands(h: NeueHolders, a: Shootouts.WhyAsk, phone: Boolean, lying: Boolean = false) {
    val s = h.shootout
    val t = a.trial
    if (t.kind == StoredTrial.RATE) {
        val shown = TrialDraws.Shown(t.hand, emptyList(), null, false)
        Hand(h, shown, maxWidth, maxHeight, if (phone) 6.dp else 12.dp, phone, roles = true, deciding = a.decisive, onMark = s::markDeciding, oneRow = lying)
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Words("First: " + t.left.joinToString(", ") { s.card(it)?.name ?: it.toString() }, maxLines = 2)
            Words("Second: " + t.right.joinToString(", ") { s.card(it)?.name ?: it.toString() }, maxLines = 2)
        }
    }
}

/** The surprise question's few words, and its two ways on. */
@Composable
private fun WhyDone(h: NeueHolders, a: Shootouts.WhyAsk, phone: Boolean) {
    val s = h.shootout
    Field(a.note, s::whyNote, Modifier.widthIn(max = 760.dp).fillMaxWidth(), placeholder = "A few words, if you like: “they had Imperm for my only starter”")
    Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Action("Skip", { s.closeWhy(false) })
        Action("Done", { s.closeWhy(true) }, primary = true)
        if (!phone && LocalHardwareKeyboard.current) {
            KeyCap(keyOf(DeskAction.SHOOTOUT_START, "Enter"))
            Label("done", quiet = true)
            KeyCap("Esc")
            Label("skip", quiet = true)
        }
    }
}

/**
 * The trial's keys in one line under the scale, read from the table (design review, 1.1.6; Duel's KEYS idiom):
 * answer, draw, results, stop.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KeysLine(compare: Boolean, alone: Boolean) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (compare) {
            KeyCap("${keyOf(DeskAction.SHOOTOUT_LEFT, "←")} ${keyOf(DeskAction.SHOOTOUT_RIGHT, "→")}")
            Label("choose", quiet = true)
        } else {
            KeyCap("${keyOf(DeskAction.SHOOTOUT_ANSWER_1, "1")}–${keyOf(DeskAction.SHOOTOUT_ANSWER_5, "5")}")
            Label("answer", quiet = true)
        }
        KeyCap(keyOf(DeskAction.SHOOTOUT_DRAW_MINE, "D"))
        Label(if (alone) "draw" else "draw for you", quiet = true)
        if (!alone) {
            KeyCap(keyOf(DeskAction.SHOOTOUT_DRAW_THEIRS, "Shift D"))
            Label("for them", quiet = true)
        }
        if (!compare) {
            KeyCap("${keyOf(DeskAction.SHOOTOUT_TAG_BRICKED, "B")} ${if (alone) "" else "${keyOf(DeskAction.SHOOTOUT_TAG_INTERRUPTED, "I")} ${keyOf(DeskAction.SHOOTOUT_TAG_OUT_RESOURCED, "O")}"}".trim())
            Label("why", quiet = true)
            KeyCap(keyOf(DeskAction.SHOOTOUT_DECIDING, "C"))
            Label("the card that decided it", quiet = true)
        }
        KeyCap(keyOf(DeskAction.SHOOTOUT_RESULTS, "R"))
        Label("results", quiet = true)
        KeyCap("Esc")
        Label("stop", quiet = true)
    }
}

/** The progress line: the calibration set's while one runs (design review, 1.1.6), else the stop rule's. */
private fun progressWords(s: Shootouts): String {
    val parts = mutableListOf<String>()
    val set = s.teach.set
    if (set != null) {
        parts += "Hand ${(s.teach.setAt + 1).coerceAtMost(set.size)} of ${set.size} · calibration"
    } else {
        s.settled?.let { parts += "${it.known} of ${it.of} cards known within ±${it.halfWidth.toInt()} points" + if (it.enough) " · enough to stop" else "" }
        parts += "${ShootoutWords.hands(s.sessionAnswers)} this session"
    }
    if (s.sessionMs >= 60_000) parts += "${s.sessionMs / 60_000} min"
    return parts.joinToString(" · ")
}

/**
 * A rating's hands: theirs above (smaller), yours below, each as large as the room allows. A hand of six is the player
 * going second's, and its turn's draw stands sixth, marked; cards turned up for draws by effects stand apart after a
 * hairline, marked +1, +2… (1.1.5, kai: "The sixth card should be marked as their top deck"; design review, 1.1.6). The
 * marked sixth is the top of the deck, so an effect's draw takes it and the turn's draw moves to the next card, which
 * stands after the drawn ones (1.1.7, kai).
 */
@Composable
private fun RateHands(h: NeueHolders, p: Proposal.Rate, width: Dp, height: Dp, phone: Boolean, onShort: () -> Unit) {
    val s = h.shootout
    val mine = s.myShown(p)
    val theirs = s.theirShown(p)
    val gap = if (phone) 6.dp else 12.dp
    val label = headHeight()
    if (phone) {
        val short = if (theirs != null) {
            val room = height - label * 2 - gap * 3
            losesARow(theirs, room * 0.38f, gap, roles = false) || losesARow(mine, room * 0.62f, gap, roles = h.shootout.grouped)
        } else {
            losesARow(mine, height - label - gap, gap, roles = h.shootout.grouped)
        }
        LaunchedEffect(short) { if (short) onShort() }
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(gap)) {
        if (theirs != null) {
            val room = height - label * 2 - gap * 3
            HandHead(handWords("Their hand", theirs), "Draw for them", keyOf(DeskAction.SHOOTOUT_DRAW_THEIRS, "Shift D"), phone) { s.drawTheirs() }
            Hand(h, theirs, width, room * 0.38f, gap, phone)
            HandHead(handWords("Your hand", mine), "Draw for you", keyOf(DeskAction.SHOOTOUT_DRAW_MINE, "D"), phone) { s.drawMine() }
            Hand(h, mine, width, room * 0.62f, gap, phone, roles = true, deciding = s.marks.decisive, onMark = s::markDeciding)
        } else {
            HandHead(handWords("Your hand", mine), "Draw a card", keyOf(DeskAction.SHOOTOUT_DRAW_MINE, "D"), phone) { s.drawMine() }
            Hand(h, mine, width, height - label - gap, gap, phone, roles = true, deciding = s.marks.decisive, onMark = s::markDeciding)
        }
    }
}

/**
 * "Their hand · 6 cards · the 6th is their draw": the draw named by its place (design review, 1.1.6). Once an effect has
 * drawn the top card the hand is the five, and the words say the turn's draw comes after: "they drew 2 by effects before
 * their draw" (1.1.7). Cards drawn by effects carry their own words, over them.
 */
internal fun handWords(whose: String, hand: TrialDraws.Shown): String = buildList {
    val yours = whose == "Your hand"
    if (hand.shifted) {
        add("$whose · ${hand.opening.size} cards")
        val k = hand.drawn.size
        val drew = "${if (yours) "you" else "they"} drew $k by effects"
        add(if (hand.draw != null) "$drew before ${if (yours) "your" else "their"} draw" else "$drew; no card is left to draw")
    } else {
        val n = hand.opening.size + (if (hand.draw != null) 1 else 0)
        add("$whose · $n cards")
        if (hand.draw != null) add(if (yours) "the ${ordinal(n)} is your draw" else "the ${ordinal(n)} is their draw")
    }
}.joinToString(" · ")

private fun ordinal(n: Int): String = when (n) {
    1 -> "1st"
    2 -> "2nd"
    3 -> "3rd"
    else -> "${n}th"
}

/** How high a [HandHead] stands: its button is a finger's where there is one, and the cards have what is left (B130). */
@Composable
internal fun headHeight(): Dp = if (LocalTouchFirst.current) 48.dp else 28.dp

/**
 * A hand's label and its draw button: a card turned up off that side's deck for an effect that draws — a look ahead
 * only, the opening hand is still what is rated.
 */
@Composable
internal fun HandHead(words: String, draw: String, key: String, phone: Boolean, onDraw: () -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Label(words, Modifier.weight(1f), maxLines = if (phone) 2 else 1)
        Action(draw, onDraw)
        if (!phone) KeyCap(key)
    }
}

/** A comparison: two of your hands, the same opponent and turn; a press on either chooses it. */
@Composable
private fun CompareHands(h: NeueHolders, p: Proposal.Compare, width: Dp, within: Dp, phone: Boolean, lying: Boolean = false) {
    val s = h.shootout
    val bench = s.bench ?: return
    val gap = if (phone) 6.dp else 12.dp
    val theirs = p.opponent?.let(bench::opponentIds)
    // Their hand's head is taller under a finger, and the hands share what is left; lying down the shares below leave it that room.
    val height = if (theirs != null && !lying) within - (headHeight() - 28.dp) else within
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(gap)) {
        val room = if (theirs != null) height * 0.72f else height
        if (theirs != null) {
            val shown = s.theirShown(p) ?: TrialDraws.Shown(theirs, emptyList(), null, false)
            HandHead(handWords("Their hand", shown), "Draw for them", keyOf(DeskAction.SHOOTOUT_DRAW_THEIRS, "Shift D"), phone) { s.drawTheirs() }
            Hand(h, shown, width, height * 0.22f, gap, phone, oneRow = lying)
        }
        val stacked = phone || width < 900.dp
        val (leftHand, rightHand) = s.myPair(p)
        val pairs = listOf(true to leftHand, false to rightHand)
        if (lying && theirs != null) {
            // Three hands one over another are too many for that height: the two to choose from stand side by side.
            Row(Modifier.fillMaxWidth().weight(1f), horizontalArrangement = Arrangement.spacedBy(gap)) {
                pairs.forEach { (left, hand) ->
                    key(left) { HandChoice(h, left, hand, (width - gap) / 2 - 8.dp, room - gap - 36.dp, 2.dp, phone, Modifier.weight(1f), lying = true) }
                }
            }
        } else if (lying) {
            Column(Modifier.fillMaxWidth().weight(1f), verticalArrangement = Arrangement.spacedBy(gap)) {
                pairs.forEach { (left, hand) ->
                    key(left) { HandChoice(h, left, hand, width - 24.dp, room / 2 - 36.dp, gap, phone, Modifier.fillMaxWidth().weight(1f), lying = true) }
                }
            }
        } else if (stacked) {
            Column(Modifier.fillMaxWidth().weight(1f), verticalArrangement = Arrangement.spacedBy(gap)) {
                pairs.forEach { (left, hand) ->
                    key(left) { HandChoice(h, left, hand, width - 24.dp, room / 2 - 48.dp, gap, phone, Modifier.fillMaxWidth().weight(1f)) }
                }
            }
        } else {
            Row(Modifier.fillMaxWidth().weight(1f), horizontalArrangement = Arrangement.spacedBy(gap * 2)) {
                pairs.forEach { (left, hand) ->
                    key(left) { HandChoice(h, left, hand, width / 2 - gap * 2 - 24.dp, room - 64.dp, gap / 2, phone, Modifier.weight(1f).fillMaxSize()) }
                }
            }
        }
    }
}

/** One of the two hands: a press on it chooses it. No box round it: the space between them parts them, the cursor names it. */
@Composable
private fun HandChoice(h: NeueHolders, left: Boolean, hand: TrialDraws.Ordered, width: Dp, height: Dp, gap: Dp, phone: Boolean, modifier: Modifier, lying: Boolean = false) {
    val s = h.shootout
    Column(
        modifier
            .cursorPointer(caption = "Open with this", showsWords = true)
            .muClickable(enabled = !s.thinking) { s.prefer(left) }
            .padding(if (lying) 4.dp else 12.dp),
        verticalArrangement = Arrangement.spacedBy(if (lying) 4.dp else 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(if (left) "This hand" else "Or this hand", Modifier.weight(1f))
            KeyCap(if (left) "←" else "→")
        }
        Hand(h, TrialDraws.Shown(hand.opening, emptyList(), hand.draw, false), width, height, gap, phone, roles = true, oneRow = lying)
    }
}

/** One row of a hand: the cards that are rated, then — apart — cards drawn by effects; [labelled] says the drawn ones' words go over them. */
private class HandRow(val rated: List<Pair<Int, String?>>, val drawn: List<Pair<Int, String?>>, val labelled: Boolean)

/**
 * The micro words over cards drawn by effects. Off the top of the second player's deck the first is their marked sixth,
 * which is rated, and the turn's draw follows the drawn ones, so those words say what the cards are instead (1.1.7).
 */
private const val DRAWN_WORDS = "Drawn by effects · not rated"
private const val DRAWN_SHORT = "Drawn · not rated"
private const val TOP_WORDS = "Off the top · drawn by effects, then the turn's draw"
private const val TOP_SHORT = "Off the top"

/** The drawn cards' label's height. */
@Composable
private fun drawnLabel(): Dp = 18.dp * LocalDensity.current.fontScale

/**
 * How a hand's cards stand in rows. On the desk, one row: the rated cards, a space, the drawn ones. On a phone, up to
 * three in a row, else rows of up to four — and with draws by effects, rows of four, the drawn cards after the rated ones
 * in the last row, apart, so a hand of six with two draws is still two rows, never three of thumbnails (1.1.5).
 */
private fun handRows(rated: List<Pair<Int, String?>>, drawn: List<Pair<Int, String?>>, phone: Boolean): List<HandRow> {
    if (!phone) return listOf(HandRow(rated, drawn, drawn.isNotEmpty()))
    val total = rated.size + drawn.size
    return handRows(rated, drawn, if (drawn.isEmpty()) phoneAcross(total) else 4)
}

/** The same in rows of [across]. */
private fun handRows(rated: List<Pair<Int, String?>>, drawn: List<Pair<Int, String?>>, across: Int): List<HandRow> {
    val rows = mutableListOf<HandRow>()
    val ratedRows = rated.chunked(across)
    var left = drawn
    ratedRows.forEachIndexed { i, r ->
        if (i == ratedRows.lastIndex && left.isNotEmpty()) {
            val room = (across - r.size).coerceAtLeast(0)
            val fits = left.take(room)
            rows += HandRow(r, fits, fits.isNotEmpty())
            left = left.drop(fits.size)
        } else {
            rows += HandRow(r, emptyList(), false)
        }
    }
    left.chunked(across).forEachIndexed { i, d -> rows += HandRow(emptyList(), d, i == 0 && rows.none { it.labelled }) }
    return rows
}

/** Cards to a row on a phone without draws: up to three in one row, else two rows of up to four. */
private fun phoneAcross(n: Int): Int = if (n <= 3) n.coerceAtLeast(1) else minOf(4, (n + 1) / 2)

/** How wide a card is in [rows] that fill [width] × [height]; its group's line is [chip] high, the drawn cards' words [label]. */
private fun cardWidth(rows: List<HandRow>, width: Dp, height: Dp, gap: Dp, chip: Dp, label: Dp): Dp {
    val across = rows.maxOf { it.rated.size + it.drawn.size }.coerceAtLeast(1)
    val sep = if (rows.any { it.rated.isNotEmpty() && it.drawn.isNotEmpty() }) separator(gap) else 0.dp
    val labels = if (rows.any { it.labelled }) label else 0.dp
    val byWidth = (width - sep - gap * (across - 1)) / across
    val byHeight = ((height - labels - gap * (rows.size - 1)) / rows.size - chip) * CARD_RATIO
    return min(byWidth, byHeight)
}

/** The smallest a hand's card is drawn. */
private val LEAST_CARD = 24.dp

/** Whether [height] is too low for the rows a phone's hand stands in, its cards as small as they are ever drawn (B1054). */
@Composable
private fun losesARow(hand: TrialDraws.Shown, height: Dp, gap: Dp, roles: Boolean): Boolean {
    val (rated, drawn) = marked(hand)
    return cardWidth(handRows(rated, drawn, phone = true), Dp.Infinity, height, gap, if (roles) roleChip() else 0.dp, drawnLabel()) < LEAST_CARD
}

/** A hand's cards, each with its mark: those rated, and those drawn apart from them. */
private fun marked(hand: TrialDraws.Shown): Pair<List<Pair<Int, String?>>, List<Pair<Int, String?>>> {
    val turn = hand.draw?.let { it to "Draw" }
    val rated = hand.opening.map { it to null } + listOfNotNull(turn.takeUnless { hand.shifted })
    val extra = hand.drawn.mapIndexed { i, id -> id to "+${i + 1}" } + listOfNotNull(turn.takeIf { hand.shifted })
    return rated to extra
}

/** The space between the rated cards and the drawn ones: three gaps where cards stand one apart (§6.13, no rule). */
private fun separator(gap: Dp): Dp = gap * 3

/**
 * A hand as card art in [handRows], each card as large as [width] × [height] allows; the turn's draw wears "Draw", cards
 * drawn by effects "+1", "+2"… after a space, under "Drawn by effects · not rated" (design review, 1.1.6). Once an
 * effect has taken the top card, the turn's draw stands after the drawn ones, in the order the cards came off the deck,
 * under "Off the top" (1.1.7).
 */
@Composable
internal fun Hand(
    h: NeueHolders, hand: TrialDraws.Shown, width: Dp, height: Dp, gap: Dp, phone: Boolean, roles: Boolean = false,
    /** The card marked as the one that decided the hand (S4.1), and how a press marks one; null where none is marked. */
    deciding: Int? = null,
    onMark: ((Int) -> Unit)? = null,
    /** One row, as on the desk: a phone lying down is wide enough for it and has no height for two. */
    oneRow: Boolean = false,
) {
    // Each card's group under it (Phase G, G.4): the band under a hand was paper, and the groups are how the deck is read.
    // A deck with none has no line there, nor room kept for one (B1151).
    val named = roles && h.shootout.grouped
    val roleOf: ((Int) -> String?)? = if (named) h.shootout::roleOf else null
    val (rated, extra) = marked(hand)
    // Where a phone has no room for its rows it stands in as many as leave the cards the largest, and never loses one (B1054).
    val (chip, words) = (if (named) roleChip() else 0.dp) to drawnLabel()
    val wide = { rows: List<HandRow> -> cardWidth(rows, width, height, gap, chip, words) }
    var rows = handRows(rated, extra, phone && !oneRow)
    if (phone && wide(rows) < LEAST_CARD) rows = (listOf(rows) + (1..rated.size + extra.size).map { handRows(rated, extra, it) }).maxBy(wide)
    val cardW = wide(rows).coerceAtLeast(LEAST_CARD)
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap), horizontalAlignment = Alignment.CenterHorizontally) {
        rows.forEachIndexed { r, row ->
            key(r) {
                Row(horizontalArrangement = Arrangement.spacedBy(gap), verticalAlignment = Alignment.Bottom) {
                    row.rated.forEachIndexed { i, (id, mark) -> key("r", i, id) { HandCard(h, id, cardW, mark, roleOf?.invoke(id), decided = id == deciding, onMark = onMark) } }
                    // The rated cards and the drawn ones a space apart: the row's gaps either side of it make [separator].
                    if (row.rated.isNotEmpty() && row.drawn.isNotEmpty()) Space(width = gap)
                    if (row.drawn.isNotEmpty()) {
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            if (row.labelled) {
                                val words = if (hand.shifted) (if (phone) TOP_SHORT else TOP_WORDS) else if (phone) DRAWN_SHORT else DRAWN_WORDS
                                Label(words, Modifier.height(drawnLabel() - 2.dp), quiet = true)
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                                row.drawn.forEachIndexed { i, (id, mark) -> key("d", i, id) { HandCard(h, id, cardW, mark, roleOf?.invoke(id), decided = id == deciding, onMark = onMark) } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * One card, with its mark when it was drawn rather than dealt: ink on paper, the page's own tag. The card's limit mark
 * is left off here (design review, 1.1.6): the deck's legality is not the question, and Forbidden's "0" in the same
 * corner read as one more draw tag.
 */
@Composable
internal fun HandCard(
    h: NeueHolders, id: Int, width: Dp, mark: String? = null, role: String? = null,
    decided: Boolean = false, onMark: ((Int) -> Unit)? = null,
) {
    if (role == null) {
        HandCardFace(h, id, width, mark, decided, onMark)
        return
    }
    Column(Modifier.width(width), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        HandCardFace(h, id, width, mark, decided, onMark)
        Label(role, Modifier.fillMaxWidth().height(roleChip() - 2.dp), quiet = true, align = TextAlign.Center)
    }
}

/** A group chip's room under a card: a Label's line, as large as the letters are (B958). */
@Composable
private fun roleChip(): Dp = 16.dp * LocalDensity.current.fontScale

@Composable
private fun HandCardFace(h: NeueHolders, id: Int, width: Dp, mark: String?, decided: Boolean = false, onMark: ((Int) -> Unit)? = null) {
    val s = h.shootout
    val card = s.card(id)
    val size = Modifier.size(width, width / CARD_RATIO)
    // A press marks the card that decided the hand (S4.1): the click a mouse makes, the tap a finger makes. Innermost, so
    // its cursor is the one shown; a finger held still reads the card and marks nothing.
    val place = remember { Any() }
    if (onMark != null) DisposableEffect(place) { onDispose { s.markable.remove(place) } }
    fun Modifier.marking(): Modifier = if (onMark == null) this else onGloballyPositioned { s.markable[place] = it.boundsInWindow() to id }.cursorPointer(caption = if (decided) "Unmark" else "Decided it").muClickable { onMark(id) }
    Box {
        if (card == null) {
            Box(size.marking(), contentAlignment = Alignment.Center) { Label(id.toString(), quiet = true) }
        } else {
            val unmarked = remember(card) { card.copy(tcgBanStatus = BanStatus.UNLIMITED, ocgBanStatus = BanStatus.UNLIMITED) }
            NeueCard(
                unmarked,
                size.reads(s, card).marking(),
                format = h.builder.format,
                foil = h.neue.prefs.foil,
            )
        }
        val small = width < 72.dp
        if (mark != null) {
            // A small card wears a short tag, or the tag outgrows the card: D for the turn's draw. The word stands on a ground
            // over the art (§6.9), never an ink block.
            Box(Modifier.align(Alignment.TopStart).holdOver().padding(horizontal = if (small) 3.dp else 6.dp)) {
                Label(if (small && mark == "Draw") "D" else mark)
            }
        }
        if (decided) {
            // The card that decided it (S4.1): said on its foot, so a glance tells which; a small card wears the focus
            // triangle in its place (§6.6), paper with an ink edge over the art.
            if (small) {
                FocusMark(true, Modifier.align(Alignment.BottomCenter).padding(bottom = 4.dp), onCard = true)
            } else {
                Box(Modifier.align(Alignment.BottomCenter).holdOver().padding(horizontal = 6.dp)) { Label("Decided it") }
            }
        }
    }
}

/**
 * A card read without leaving the trial: hovered with a mouse, held with a finger (`ShootoutMouse`, `ShootoutTouch`).
 * The hold spends nothing: a hand being chosen still hears a tap.
 */
private fun Modifier.reads(s: Shootouts, card: Card): Modifier = this
    .cursor(CursorMode.DEFAULT, caption = "Read", emphasis = true)
    .onPointer(PointerEventType.Enter) { e -> if (e.changes.none { it.byFinger }) s.reading = card }
    .onPointer(PointerEventType.Exit) { e -> if (e.changes.none { it.byFinger } && s.reading == card) s.reading = null }
    .pointerInput(card) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            if (down.byFinger) {
                val up = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) { waitForUpOrCancellation(PointerEventPass.Initial) }
                if (up == null) s.reading = card
            }
        }
    }

/**
 * A phone's swipe on a rating (`ShootoutWords.swipe`): right a win, left a loss, long the clear one, up a coin flip.
 * Only a finger swipes; while it moves, the answer it would give is named over the hands.
 */
internal fun Modifier.swipeToAnswer(
    onHint: (Answer?) -> Unit, onAnswer: (Answer) -> Unit,
    /** Whether up answers: not where that draws the hands up. */
    up: () -> Boolean = { true },
): Modifier = pointerInput(Unit) {
    fun Offset.says(): Answer? = ShootoutWords.swipe(x / size.width, y / size.height)?.takeIf { it != Answer.COIN_FLIP || up() }
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        if (down.byFinger) {
            val slop = viewConfiguration.touchSlop
            val hold = viewConfiguration.longPressTimeoutMillis
            var travel = Offset.Zero
            // A finger still within the slop for the long press is reading a card (`reads`), and its drift after answers
            // nothing (2026-10, the red team: a hold to read, then a lift a little aside, recorded an answer).
            var left = false
            var held = false
            while (true) {
                val event = awaitPointerEvent()
                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                if (!left && change.uptimeMillis - down.uptimeMillis >= hold) held = true
                travel = change.position - down.position
                if (travel.getDistance() > slop) left = true
                if (!held) onHint(travel.says())
                if (!change.pressed) break
            }
            onHint(null)
            if (!held) travel.says()?.let(onAnswer)
        }
    }
}

@Composable
internal fun ReadingStrip(card: Card?, said: String? = null, swipes: Boolean = true, lying: Dp? = null, up: Boolean = true) {
    Box(Modifier.fillMaxWidth().height(lying ?: 56.dp)) {
        if (card != null && lying != null) {
            // All of it, drawn up by a finger, on a phone lying down.
            key(card.id) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Label(card.name)
                    Words(card.description.replace('\n', ' '))
                }
            }
        } else if (card != null) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Label(card.name)
                Words(card.description.replace('\n', ' '), maxLines = 2)
            }
        } else {
            Words(
                when {
                    said != null -> "$said Hold a card to read it."
                    swipes && LocalPhone.current -> "Hold a card to read it. " + if (up) "Swipe right for a win, left for a loss, up for a coin flip." else "Swipe right for a win, left for a loss."
                    LocalTouchFirst.current -> "Hold a card to read it."
                    else -> "Hover a card to read it."
                },
                quiet = true,
            )
        }
    }
}

/** The width under which a phone is held upright. */
private val UPRIGHT = 600.dp

/**
 * The five answers, best to worst, each a word and its band in tens ("Clear win · 8+ in 10"); on the desk each under its
 * key. In supervised mode Ai's answer is marked in its own place, [aiSaid], with its name over it (design review, 1.1.6).
 * Each answer is its column of words, a whole press wide; no box round it (Neue UI): the cursor's caption names it.
 */
@Composable
internal fun AnswerScale(thinking: Boolean, onAnswer: (Answer) -> Unit, alone: Boolean, phone: Boolean, aiSaid: Answer? = null, aiName: String = "") {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // A fifth of an upright phone is no room for "Plays through" on one line: it has two there, and less round them (B131).
        val upright = phone && maxWidth < UPRIGHT
        Row(Modifier.fillMaxWidth().height(if (phone) 64.dp else 72.dp), horizontalArrangement = Arrangement.spacedBy(if (phone) 4.dp else 8.dp)) {
            ShootoutWords.SCALE.forEach { a ->
                key(a) { AnswerBox(thinking, onAnswer, a, alone, phone, upright, if (a == aiSaid) aiName else null, Modifier.weight(1f).fillMaxSize()) }
            }
        }
    }
}

@Composable
private fun AnswerBox(thinking: Boolean, onAnswer: (Answer) -> Unit, a: Answer, alone: Boolean, phone: Boolean, upright: Boolean, ai: String?, modifier: Modifier) {
    val label = ShootoutWords.label(a, alone)
    Box(
        modifier
            .cursorPointer(caption = label, showsWords = true, enabled = !thinking)
            .muClickable(enabled = !thinking) { onAnswer(a) },
    ) {
        Column(
            Modifier.fillMaxSize().padding(horizontal = if (upright) 4.dp else if (phone) 6.dp else 12.dp, vertical = if (upright) 3.dp else 8.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                // A phone has no keys: the band alone, which fits its width.
                if (!phone) Label(ShootoutWords.keyOf(a).toString())
                // A phone's place has room for the band or Ai's name, not both side by side.
                if (phone && ai != null) AiTag(ai) else Label(ShootoutWords.band(a), quiet = true)
            }
            // Ai's answer is "this one": its words in Medium.
            Words(label, medium = ai != null, maxLines = if (phone) 2 else 1)
        }
        if (ai != null && !phone) {
            AiTag(ai, Modifier.align(Alignment.TopEnd).padding(horizontal = 12.dp, vertical = 8.dp))
        }
    }
}

/** Ai's name over the answer it chose, in Label: the page's own tag, no block round it. */
@Composable
private fun AiTag(name: String, modifier: Modifier = Modifier) {
    Label(name, modifier)
}

/** What a key still does while a note has the page: nothing that answers or marks the hand behind it. */
private val OVER_A_NOTE = setOf(DeskAction.GO_SHOOTOUT, DeskAction.SHOOTOUT_TRUST, DeskAction.SHOOTOUT_STOP, DeskAction.SHOOTOUT_RESULTS)

/** The page's keys (`DeskScope.SHOOTOUT`), and the same actions from the palette and the menus. */
internal fun runShootout(h: NeueHolders, action: DeskAction) {
    val s = h.shootout
    if (s.view == Shootouts.View.VERSUS && h.neue.page == Page.SHOOTOUT && runVersus(h, action)) return
    if (s.behind != null && action != DeskAction.SHOOTOUT_RESULTS) return
    // The trust panel and the rubric stand over the trial: nothing under them answers (stage 3).
    if ((s.teach.trustOpen || s.teach.rubricOpen) && action != DeskAction.SHOOTOUT_TRUST) return
    if (h.neue.page == Page.SHOOTOUT && s.view == Shootouts.View.TRIAL && noteAlone(h, h.neue.phone) && action !in OVER_A_NOTE) return
    when (action) {
        DeskAction.SHOOTOUT_ACCEPT -> if (s.running && h.ai.enabled) s.teach.accept()
        DeskAction.SHOOTOUT_DRAW_MINE -> if (s.running) s.drawMine()
        DeskAction.SHOOTOUT_DRAW_THEIRS -> if (s.running) s.drawTheirs()
        DeskAction.SHOOTOUT_TRUST -> if (h.ai.enabled) {
            h.neue.go(Page.SHOOTOUT)
            if (s.teach.trustOpen) s.teach.trustOpen = false else s.teach.openTrust()
        }
        DeskAction.GO_SHOOTOUT -> h.neue.go(Page.SHOOTOUT)
        DeskAction.SHOOTOUT_ANSWER_1, DeskAction.SHOOTOUT_ANSWER_2, DeskAction.SHOOTOUT_ANSWER_3,
        DeskAction.SHOOTOUT_ANSWER_4, DeskAction.SHOOTOUT_ANSWER_5,
        -> if (s.running) ShootoutWords.byKey(action.ordinal - DeskAction.SHOOTOUT_ANSWER_1.ordinal + 1)?.let(s::answer)
        DeskAction.SHOOTOUT_TAG_BRICKED -> if (s.running) s.toggleTag(Reasons.BRICKED)
        DeskAction.SHOOTOUT_TAG_INTERRUPTED -> if (s.running && s.bench?.alone == false) s.toggleTag(Reasons.INTERRUPTED)
        DeskAction.SHOOTOUT_TAG_OUT_RESOURCED -> if (s.running && s.bench?.alone == false) s.toggleTag(Reasons.OUT_RESOURCED)
        DeskAction.SHOOTOUT_TAG_THEY_BRICKED -> if (s.running && s.bench?.alone == false) s.toggleTag(Reasons.THEY_BRICKED)
        DeskAction.SHOOTOUT_DECIDING -> if (s.running) s.cycleDeciding()
        DeskAction.SHOOTOUT_LEFT -> if (s.running) s.prefer(true)
        DeskAction.SHOOTOUT_RIGHT -> if (s.running) s.prefer(false)
        // Enter is always a session of the person's own (kai's choice, 1.1.8): a key never starts spending Ai's requests.
        DeskAction.SHOOTOUT_START -> {
            h.neue.go(Page.SHOOTOUT)
            // The surprise question waits (S4.1): Enter is Done.
            if (s.asking != null) s.closeWhy(true) else if (!s.running) s.teach.begin(ShootoutTeach.Mode.JUDGE)
        }
        DeskAction.SHOOTOUT_STOP -> s.stop()
        DeskAction.SHOOTOUT_RESULTS -> {
            h.neue.go(Page.SHOOTOUT)
            s.behind = null
            // Nothing judged, nothing to show (design review, 1.1.6): the key does what the disabled button would.
            if (s.view == Shootouts.View.RESULTS || s.handsJudged > 0 || s.running) s.toggleResults()
        }
        else -> Unit
    }
}

/** Esc on Shootout: the trials list closes, then the card being read, then the session stops (every answer kept). */
internal fun dismissShootout(h: NeueHolders): Boolean {
    if (h.neue.page != Page.SHOOTOUT || h.neue.hasTop || h.overlays.isOpen || h.textFocus.any) return false
    if (!h.shootoutStarted) return false
    val s = h.shootout
    if (s.view == Shootouts.View.VERSUS) return dismissVersus(h)
    when {
        s.behind != null -> s.behind = null
        s.teach.trustOpen -> s.teach.trustOpen = false
        s.teach.rubricOpen -> s.teach.rubricOpen = false
        s.teach.ask != null -> s.teach.skipAsk()
        s.asking != null -> s.closeWhy(false)
        s.reading != null -> s.reading = null
        s.running -> s.stop()
        s.view == Shootouts.View.RESULTS || s.view == Shootouts.View.EXAM -> s.toSetup()
        else -> return false
    }
    return true
}
