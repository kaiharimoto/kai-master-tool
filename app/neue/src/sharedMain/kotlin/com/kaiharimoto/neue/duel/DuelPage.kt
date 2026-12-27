package com.kaiharimoto.neue.duel

import androidx.compose.ui.platform.LocalWindowInfo
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.neue.ai.avatar.AiBadge
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.softKeyboardVisible
import com.kaiharimoto.neue.run
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.RowScope
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.muClickable
import androidx.compose.ui.Alignment
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.lounge.LoungeDialog
import com.kaiharimoto.neue.mapper.SavePuzzleDialog
import com.kaiharimoto.neue.lounge.LoungeAiHears
import com.kaiharimoto.neue.lounge.LoungeTableNet
import com.kaiharimoto.mastertool.core.duel.coach.MisplayLessons
import com.kaiharimoto.mastertool.core.duel.coach.AiBesideYou
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import androidx.compose.runtime.produceState
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Space
import androidx.compose.foundation.layout.heightIn

/** A deck a seat can sit down with: the builder's own, or one from the library. */
internal data class DeckChoice(val id: String?, val name: String, val deck: Deck) {
    /** The seat [who] takes with it, under the deck's own name, as the duel is logged (B180). */
    fun seat(who: String) = SeatSetup(who, deck.main.map { it.value }, deck.extra.map { it.value }, id, name.removeSuffix(BUILDERS))

    companion object {
        /** Said after the builder's deck where one is chosen. */
        const val BUILDERS = " (the builder)"
    }
}

/**
 * The Duel page (1.0.74): the duel simulator. A row of what the duel is (one table or two, whose seat
 * you are at, how much the hot-seat shows, undo, the command line), and below it the table between
 * the inspector and the log. Everything about the table's size is [DuelLayouter]'s; this only gives
 * it the room.
 */
@Composable
internal fun DuelPage(h: NeueHolders) {
    val duels = h.duel
    val neue = h.neue
    val prefs = neue.prefs.duel
    val index = h.builder.index
    duels.useIndex(index)
    LaunchedEffect(Unit) { duels.load() }
    // The speech model read in before the first command is spoken, when voice is set up (1.0.87).
    LaunchedEffect(Unit) { h.duelVoice.prewarm() }
    // The other player's moves said aloud, where that is asked for (B617): anew for another duel, never a replay's.
    LaunchedEffect(prefs.speak, duels.game?.header?.id, duels.role, duels.replay == null, duels.spectating) { h.duelVoice.readTheirMoves() }
    // A refusal is said once, at the foot of the window.
    LaunchedEffect(duels.problem) { duels.problem?.let { neue.note = Note(it); duels.problem = null } }

    val game = duels.shown
    val replay = duels.replay
    val phone = LocalPhone.current
    duels.myWindows = prefs.windows
    val review = replay?.let { reviewView(h, it) }
    // Drawn over the page, below: in its column it took the table's whole room while it was open.
    var teaching by remember(replay?.id) { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        // On a desk or a tablet the duel's row is the window's bar (1.0.78), so it folds away in
        // immersive mode; a phone's bar is its own, so the row stays here.
        if (replay != null) ReplayBar(duels, replay, solve = { h.solver.start() }, solveWhy = h.solver.refusal(), review = review, teach = { teaching = true })
        else if (phone || barCrowded(duels)) {
            // An answer typed on a phone lying down has the room these rows take: the soft keyboard leaves it nothing else (B1060).
            val lying = phone && LocalWindowInfo.current.containerSize.let { it.width > it.height }
            if (duels.shortcutPart.question == null || !lying || !softKeyboardVisible()) OwnDuelRows(h, duels, phone)
        }
        if (duels.role != null && phone) NetBar(h.table, duels)
        if (game == null) {
            Box(Modifier.weight(1f).fillMaxWidth()) {
                val does = if (LocalTouchFirst.current) "tap it for what it can do" else "right-click it"
                EmptyState(
                    "No duel yet.",
                    "Shuffle a deck and draw: one player's table to test a deck, or two to duel across a table. Every card moves by hand — drag it, $does, or type what you would say.",
                ) {
                    // The verbs on a line, the one to press last and in Medium (NEUE-UI §6.2).
                    Row(Modifier.flushStart()) {
                        Action("Replays", { duels.libraryOpen = true }, opens = true)
                        Action("Set up a duel", { duels.setupOpen = true }, opens = true)
                        Action("Test hand", { testHand(h) }, primary = true)
                    }
                }
            }
        } else {
            // Clipped (1.0.95): their hand stands a fifth past the table's top edge, which is the bar's foot, and must go
            // under the bar as yours goes under the window's edge.
            DuelPlayArea(
                h.table, duels, game, neue.form, phone, Modifier.weight(1f).fillMaxWidth(),
                logHead = { LogHead(h) },
            )
        }
    }
    if (duels.setupOpen) SetupDialog(h, duels)
    if (h.lounge.dialogOpen) LoungeDialog(h)
    if (duels.matches.dialogOpen) AiVsAiDialog(h)
    if (h.solver.open) SolveTurnDialog(h)
    if (h.puzzles.saving) SavePuzzleDialog(h)
    if (duels.libraryOpen) ReplayLibrary(duels, h.ai.name, h.reviews)
    if (duels.combosOpen) DuelAiDialog(h)
    if (teaching && review != null) LessonsDialog(review) { teaching = false }
    // Ai takes its seat's turns by itself when asked to (1.0.76): once a turn, when the turn passes to it.
    val live = duels.game
    // Search in Ai's seat (E.3b): every change to the table asks whether anything waits on it.
    LaunchedEffect(live?.cursor, live?.state?.window, prefs.aiPlayer, prefs.aiPlays, prefs.aiSeat, duels.shortcutPart.open, h.searchSeat.thinking, duels.replay, duels.spectating, duels.aiWatch.putBack) {
        h.searchSeat.poke()
    }
    // On a phone the log is shut, and with it the words that Ai's seat waits after an Undo: said once as it comes to wait (B1202).
    if (LocalPhone.current) {
        val waits = remember(live, duels.aiWatch.putBack, h.searchSeat.thinking, h.ai.running, prefs, duels.replay, duels.spectating) {
            live?.takeIf { duels.aiWatch.putBack }?.let { waitsInTheLog(h, it) }
        }
        LaunchedEffect(waits) {
            if (waits != null && duels.logPlace != DuelLayout.LogPlace.RAIL && !duels.logOpen) neue.note = Note(waits)
        }
    }
    // A duel that ends against a known deck is a practice game on Prep (1.0.80).
    // Every finished duel is a result too (Phase C): written as it ends, taken away if Undo takes the end back.
    LaunchedEffect(live?.header?.id, live?.state?.conceded, live?.state?.seats?.map { it.lp }, h.prep.loaded) {
        logFinishedDuel(h)
        duels.noteResult()
    }
    // Ai's response triggers (1.0.85): the table watches for it, and wakes it on what it could answer.
    // Search in Ai's seat (Phase E, E.3b) plays by the table itself: the model's watches, cues and turns stand aside.
    val search = prefs.aiPlayer == DuelPrefs.SEARCH
    val watching = aiAtTable(h) && prefs.aiTriggers && live?.state?.solo == false && duels.replay == null && !search
    // Ai changed seats: its watches were for the other hand (1.0.85).
    // Forgotten only on a real change of seat, never because the page opened again (1.0.86, the red team).
    LaunchedEffect(prefs.aiSeat) {
        if (duels.watchSeat != null && duels.watchSeat != prefs.aiSeat) duels.forgetTriggers()
        duels.watchSeat = prefs.aiSeat
    }
    // Ai sat down where the person sat, or was given that seat: they go across from it.
    LaunchedEffect(live?.header?.id, prefs.aiPlays, prefs.aiSeat, neue.prefs.ai.enabled, duels.aiSession, duels.bottom, duels.role) { duels.sitsAcross() }
    // The seat Ai throws the opening roll for (1.0.87): its own, while it takes its seat's turns.
    val aiRolls = if (aiAtTable(h) && prefs.aiPlays && live?.state?.solo == false) prefs.aiSeat else null
    SideEffect {
        // Holding M opens the Spotlight listening, and what is heard is understood there (1.0.87).
        wireSpotlightVoice(h)
        duels.stopAi = { h.ai.stop() }
        duels.cueAi = { u -> lineCue(h, u) }
        duels.watcher = if (watching) prefs.aiSeat else null
        duels.aiEngaged = aiAtTable(h) && live?.state?.solo == false && (prefs.aiPlays || duels.aiSession != null)
        duels.autoDraw = prefs.autoDraw
        duels.openingRoll = prefs.openingRoll
        // Ai throws its own dice for who goes first, and chooses when it wins (1.0.87), while it takes its seat's turns.
        duels.aiOpeningSeat = aiRolls
    }
    // Ai at the table throws a moment after the duel is dealt, and chooses once both seats' dice have landed.
    LaunchedEffect(live?.state?.opening, aiRolls) {
        val o = live?.state?.opening ?: return@LaunchedEffect
        val seat = aiRolls ?: return@LaunchedEffect
        duels.aiOpeningSeat = seat
        if (o.decided) return@LaunchedEffect
        if (o.waitsOn(seat)) { kotlinx.coroutines.delay(AI_THROW_MS); duels.aiOpening() }
        else if (o.winner == seat) { kotlinx.coroutines.delay(AI_CHOOSE_MS); duels.aiOpening() }
    }
    // One effect, in order (1.0.86, the red team): Ai's answer is settled — the person's moves go on, a held change is
    // made, the turn's opening resumes — before Ai is woken on its watches, a kept cue, or its own turn. Two effects
    // raced, and Ai was asked to play its turn while its opening still waited.
    LaunchedEffect(duels.fired, duels.queuedCue, h.ai.running, watching, live?.state?.turn, live?.state?.active, prefs.aiPlays, duels.aiAnswering, duels.held, duels.spectating, duels.aiWatch.putBack) {
        if (h.ai.running) return@LaunchedEffect
        // An Ai vs Ai match on the table: the duel in play waits behind it, and no one is asked to play it.
        if (duels.spectating) return@LaunchedEffect
        // Ai has answered (or stopped): the person's moves go on, and a phase change held for it is made.
        if (duels.aiAnswering || (!watching && duels.held != null)) duels.dontWait()
        if (!watching && duels.fired.isNotEmpty()) duels.fired = emptyList()
        // A turn's opening paused on a watch goes on once nothing waits on Ai (1.0.86); a step of it may fire a watch.
        duels.resumeTurn()
        val g = duels.game
        when {
            watching && duels.fired.isNotEmpty() -> cueTriggered(h)
            duels.queuedCue != null -> cueQueued(h)
            // Ai takes its seat's turns by itself when asked to (1.0.76): once a turn, once its opening is made.
            g != null && prefs.aiPlays && !search && neue.prefs.ai.enabled && !g.state.solo && g.state.active == prefs.aiSeat &&
                duels.aiAskedTurn != g.state.turn && duels.replay == null && !duels.waitingOnAi && !duels.opening &&
                // Nor on a table Undo or Redo put back, until the person has moved on it (B1160).
                !g.state.beforeTurnOne && !duels.aiWatch.putBack -> askAiToPlay(h)
        }
    }

}

/**
 * The duel's row (1.0.78, kai: "the top bar with duel controls should be auto-hiding in immersive
 * mode … the immersive button can be moved to the other top bar"): on a desk or a tablet it is the
 * window's bar, so it folds away with it; New duel, Replays, the Table menu (the table's shape, whose
 * eyes, which way their cards face, Ai and combos), the seat, undo, the command line and full screen.
 */
/**
 * The misplay finder in the replay bar (F.1): a kept replay's review, its marks by step and the decision just played; none for
 * a game opened only to watch (a goldfish hand, a solved line), which is not in the library.
 */
@Composable
private fun reviewView(h: NeueHolders, replay: Replay): ReviewView? {
    if (!replay.kept) return null
    val reviews = h.reviews
    LaunchedEffect(Unit) { reviews.load() }
    val all = reviews.books[replay.id]
    // A replay edited since its review (a step cut, a note put in) has moved its steps: its marks would point at the wrong ones.
    val print = remember(replay.record) { DuelCodec.print(replay.record) }
    val book = all?.takeIf { it.fits(replay.record.entries.size, print) }
    val mine = reviews.running == replay.id
    val judged = book?.decisions.orEmpty()
    val marks = remember(book) { judged.mapNotNull { j -> j.mark?.let { m -> runCatching { Mark.valueOf(m) }.getOrNull()?.let { j.at to it } } }.toMap() }
    // Ai's own misplays as lessons for the playbook of the deck it played (wave 1): those it already keeps never offered again.
    val header = replay.record.header
    val aiSeat = judged.firstOrNull { AiBesideYou.aisOwn(it) }?.seat
    val aiDeck = aiSeat?.let { header.seats.getOrNull(it)?.deckId }
    val other = aiSeat?.let { header.seats.getOrNull(1 - it) }
    var kept by remember(aiDeck) { mutableStateOf(0) }
    val known by produceState(emptySet<String>(), aiDeck, kept) {
        value = aiDeck?.let { d -> withContext(Dispatchers.IO) { AiLearn(h, h.ai).refs(d) } }.orEmpty()
    }
    val lessons = remember(book, aiDeck, known, h.builder.index.size) {
        if (book == null || aiDeck == null || !h.neue.prefs.ai.enabled) emptyList()
        else {
            val names = header.seats.flatMap { it.main + it.extra }.distinct().mapNotNull { h.builder.index.byId(CardId(it))?.name }.distinct()
            MisplayLessons.of(book, names, other?.deckName.orEmpty(), other?.deckId.orEmpty(), known)
        }
    }
    return ReviewView(
        marks = marks,
        here = judged.lastOrNull { it.at < replay.at },
        progress = if (mine) reviews.progress else null,
        reviewed = all != null,
        stale = all != null && book == null,
        start = { reviews.start(replay.id, replay.record) },
        stop = { reviews.stop() },
        better = { j ->
            h.duel.seek(j.at)
            h.solver.start()
        },
        lessons = lessons,
        aiName = h.ai.name,
        keep = { chosen ->
            aiDeck?.let { d -> AiLearn(h, h.ai).keep(d, chosen.map { it.draft }).also { kept++ } } ?: ""
        },
    )
}

/**
 * Whether the bar's last words would have no room in this window (B238): the command line then has a row of its own under the
 * bar, as on a phone, and the seat and Replays are in Table ▾. More is asked at another's table, in a Lounge room and beside a
 * match watched, and more as the letters are larger.
 */
@Composable
internal fun barCrowded(duels: Duels): Boolean {
    if (duels.shown == null || duels.replay != null) return false
    val least = when {
        duels.spectating -> 1560
        duels.network is LoungeTableNet -> 1200
        duels.role != null -> 1080
        else -> 1040
    }
    val density = LocalDensity.current
    return LocalWindowInfo.current.containerSize.width / density.density < least * density.fontScale
}

@Composable
internal fun RowScope.DuelBarItems(h: NeueHolders, narrow: Boolean, phone: Boolean = false) {
    val duels = h.duel
    val neue = h.neue
    // A guest's table is the host's duel as its seat sees it.
    val game = duels.shown
    val online = duels.role != null
    val crowded = !phone && barCrowded(duels)
    if (duels.replay != null) {
        Label("Replay", quiet = true)
        Box(Modifier.weight(1f))
    } else {
        // A phone's row is 360 dp (2026-10, the red team: Undo, Redo and the log were squeezed to nothing): New is its icon,
        // and Replays waits in Table ▾ while there is a table to have that menu.
        Tip("Start again with new decks", kbd = DeskShortcuts.chordFor(DeskAction.DUEL_NEW)?.let(DeskShortcuts::kbd)) {
            Action(if (phone || narrow) "New" else "New duel", { duels.setupOpen = true }, opens = true, caption = "New duel")
        }
        if (!(phone || crowded) || game == null) {
            Tip("Keep this duel, or watch one again") {
                Action("Replays", { duels.libraryOpen = true }, opens = true)
            }
        }
        if (game != null) {
            Box(Modifier.onGloballyPositioned { duels.tableMenuAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
                Tip("The table: its sides, whose eyes, which way their cards face") {
                    Action("Table", { neue.menu = MenuSpec(duels.tableMenuAt, tableMenu(h, replays = phone || crowded)) }, opens = true)
                }
            }
            // Watching Ai vs Ai there is no seat of the person's to sit at, and nothing of theirs to take back. A phone sits at
            // the other seat from Table ▾, and reads the names in the score column.
            if (!phone && !crowded && !game.state.solo && !online && !duels.spectating) {
                Tip("Sit at the other seat", kbd = DeskShortcuts.chordFor(DeskAction.DUEL_SWAP)?.let(DeskShortcuts::kbd)) {
                    Action("Seat: ${DuelWords.seatName(game.state, duels.bottom)}", { duels.swap() }, caption = "Sit at the other seat")
                }
            }
            if (online) Words(
                if (duels.network is LoungeTableNet) "Lounge · ${duels.peer.orEmpty()}" else netWords(duels),
                // Where there is little room the words give way, never Undo, Redo or the log after them.
                if (phone || crowded) Modifier.weight(1f, fill = false) else Modifier, maxLines = 1,
            )
            // kai seated at a Lounge room where Ai is allowed: the room, or Just me, as a friend's page offers (round three).
            if (!phone && duels.network is LoungeTableNet) h.lounge.client?.let { LoungeAiHears(it) }
            // Space where a rule stood (NEUE-UI §6.13); the verbs in words (07-duel: "Undo  Redo  Log  Full screen").
            Space(width = 16.dp)
            Action(if (online) "Ask to take back" else "Undo", { duels.undo() }, enabled = !duels.spectating && !duels.network.left && (game.canUndoMove || online || duels.held != null), reason = if (duels.spectating) "Ai vs Ai is on the table" else if (duels.network.left) "This table was left" else "Nothing to take back")
            if (!online) Action("Redo", { duels.redo() }, enabled = !duels.spectating && game.canRedo, reason = if (duels.spectating) "Ai vs Ai is on the table" else "Nothing to put back")
            if (phone) {
                if (online) {
                    Box(Modifier.weight(1f))
                    PhoneLog(duels)
                }
            } else if (crowded) {
                Box(Modifier.weight(1f))
            } else if (duels.spectating) {
                // Watching Ai vs Ai, the command line's place is the match's (the design review, findings 1 and 5): nothing
                // to type into a table no one of yours plays, and the bar no longer covers the far hand.
                MatchStatus(h)
            } else {
                SpotlightOpener(duels, Modifier.weight(1f), short = narrow)
                // Hold to speak a command (1.0.87): the M key for a hand on the mouse.
                DuelMic(h)
            }
        } else {
            Box(Modifier.weight(1f))
        }
    }
    if (!phone && game != null && duels.replay == null) {
        // The log and the card inspector, put away and brought back together (kai, 1.0.93).
        val shown = neue.prefs.duel.logShown
        Tip(if (shown) "Put the log and the card away: the table takes their room" else "Bring back the log and the card") {
            // A word that stays on (NEUE-UI §6.1): the log and the card beside the table.
            Action(
                "Log",
                { neue.update { it.copy(duel = it.duel.copy(logShown = !it.duel.logShown)) } },
                toggled = shown,
                caption = if (shown) "Hide the log and the card" else "Show the log and the card",
            )
        }
    }
    if (!phone) {
        Tip(if (neue.immersive) "Leave immersive mode" else "Immersive mode: full screen, the bar out of the way", kbd = DeskShortcuts.chordFor(DeskAction.IMMERSIVE)?.let(DeskShortcuts::kbd)) {
            Action(if (neue.immersive) "Leave full screen" else "Full screen", { h.run(DeskAction.IMMERSIVE) })
        }
    }
}

/** The log's head (1.0.78): Ai's face, which opens it, and the deck's combos — moved here from the bars. */
@Composable
private fun LogHead(h: NeueHolders) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        // Combos are played at the person's own table, never into a match being watched.
        if (!h.duel.spectating) Action("Combos", { h.duel.combosOpen = true }, opens = true)
        if (h.neue.prefs.ai.enabled) AiBadge(h, height = 28.dp)
    }
}

/**
 * Where the command line stood (1.0.87): a slim line that opens the Spotlight, for a mouse or a finger — the keys open it
 * themselves (`/`, `Ctrl L`, any letter that is no duel key).
 */
@Composable
private fun SpotlightOpener(duels: Duels, modifier: Modifier, short: Boolean) {
    // A field at rest (07-duel): its placeholder in Text quiet, no underline; its key beside it.
    Row(
        modifier
            .heightIn(min = NuGrid.line)
            .cursorPointer(caption = "Type a command")
            .muClickable { duels.openSpotlight() },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Words(if (short) "Type a command" else "Type a command · s h2 m3 · a m3 om1 · hand", Modifier.weight(1f), quiet = true, maxLines = 1)
        Keys("/")
    }
}

/** Who the networked table is with, and whether they are there. */
private fun netWords(duels: Duels): String {
    val peer = duels.peer ?: return "Online · waiting"
    return if (duels.network.left) "You left · $peer" else if (!duels.network.linked) "$peer left" else "Online · $peer"
}

/** The Table menu: the switches that change how the table is shown, not what is on it. */
private fun tableMenu(h: NeueHolders, replays: Boolean): List<MenuEntry> {
    val duels = h.duel
    val neue = h.neue
    val prefs = neue.prefs.duel
    val s = duels.shown?.state ?: return emptyList()
    val online = duels.role != null
    fun key(a: DeskAction) = DeskShortcuts.chordFor(a)?.let(DeskShortcuts::kbd)
    return buildList {
        if (!s.solo && !online) {
            add(MenuEntry(if (prefs.twoSided) "One side of the table" else "Both sides of the table", hint = key(DeskAction.DUEL_SIDES)) {
                neue.update { it.copy(duel = it.duel.copy(twoSided = !it.duel.twoSided)) }
            })
            add(MenuEntry(if (prefs.knowledge == DuelPrefs.KNOW_ALL) "Only this seat's eyes" else "Both hands face-up") {
                neue.update { it.copy(duel = it.duel.copy(knowledge = if (it.duel.knowledge == DuelPrefs.KNOW_ALL) DuelPrefs.KNOW_SEAT else DuelPrefs.KNOW_ALL)) }
            })
        }
        if (!s.solo) {
            add(MenuEntry(if (prefs.facing) "Their cards face you" else "Their cards face them", hint = key(DeskAction.DUEL_FACING)) {
                neue.update { it.copy(duel = it.duel.copy(facing = !it.duel.facing)) }
            })
        }
        if (!s.solo && !online) add(MenuEntry("Sit at the other seat", hint = key(DeskAction.DUEL_SWAP)) { duels.swap() })
        // Command mode (1.0.87): every place's coordinate, as a chessboard's edge.
        add(MenuEntry(if (prefs.coordinates) "Hide the coordinates" else "Show the coordinates", hint = key(DeskAction.DUEL_COORDINATES)) {
            neue.update { it.copy(duel = it.duel.copy(coordinates = !it.duel.coordinates)) }
        })
        // The table draws for each turn (1.0.86; the draw alone from 1.0.93); the help for it is in the Ai and combos dialog.
        if (!online) {
            add(MenuEntry(if (prefs.autoDraw) "Don't draw for each turn" else "Draw for each turn") {
                neue.update { it.copy(duel = it.duel.copy(autoDraw = !it.duel.autoDraw)) }
            })
        }
        // Cards that play themselves (Phase D §5½ 4, off by default): a default gesture uses a card's written effect once
        // you have played that Shortcut yourself; at a networked table nothing plays itself.
        if (!online) {
            add(MenuEntry(if (prefs.autoEffects) "Play every card by hand" else "Cards you've used play themselves") {
                neue.update { it.copy(duel = it.duel.copy(autoEffects = !it.duel.autoEffects)) }
            })
        }
        // The opening roll (1.0.87): new two-seat duels open with the dice, or the first seat goes first.
        if (!online) {
            add(MenuEntry(if (prefs.openingRoll) "New duels: the first seat goes first" else "New duels: roll for who goes first", hint = key(DeskAction.DUEL_ROLL)) {
                neue.update { it.copy(duel = it.duel.copy(openingRoll = !it.duel.openingRoll)) }
            })
        }
        // Command mode speaks back (1.0.87): the move understood, their moves, the answers — off unless asked for.
        add(MenuEntry(if (prefs.speak) "Keep the moves silent" else "Say the moves aloud") {
            neue.update { it.copy(duel = it.duel.copy(speak = !it.duel.speak)) }
        })
        // Show, then confirm (1.0.87, kai's choice): a spoken move waits for Enter or "yes" — or is made at once.
        add(MenuEntry(if (prefs.voiceConfirm) "Make spoken moves at once" else "Confirm spoken moves first") {
            neue.update { it.copy(duel = it.duel.copy(voiceConfirm = !it.duel.voiceConfirm)) }
        })
        add(MenuEntry(if (prefs.logShown) "Hide the log and the card" else "Show the log and the card", separatorBefore = true) {
            neue.update { it.copy(duel = it.duel.copy(logShown = !it.duel.logShown)) }
        })
        // Both beside the table, they are there to read already.
        if (duels.logPlace != DuelLayout.LogPlace.RAIL) {
            add(MenuEntry("The card", hint = "Read it large") { duels.read(log = false) })
            add(MenuEntry("Log and chat") { duels.read(log = true) })
        }
        // A phone's bar has no room for Replays (2026-10, the red team), nor has a crowded one: it is here.
        if (replays) add(MenuEntry("Replays…", hint = "Keep this duel, or watch one again") { duels.libraryOpen = true })
        add(MenuEntry(if (neue.prefs.ai.enabled) "${h.ai.name} and combos…" else "Combos…") { duels.combosOpen = true })
        // The best whole turn the written effects allow (Phase E, E.2): never at a table with another player.
        if (!online) add(MenuEntry("Solve this turn…", hint = key(DeskAction.DUEL_SOLVE)) { h.solver.start() })
        // A position kept with a goal (Phase M, M4): solved on the Mapper's Puzzles tab, against what you see of their cards.
        if (!online) add(MenuEntry("Save as puzzle…", hint = "Solve it on the Mapper") { h.puzzles.saving = true })
        // Two Ai sessions, one a seat (`docs/phases/C.md` §6): never on a networked table, never with Ai off.
        if (!online && neue.prefs.ai.enabled && !duels.matches.running) add(MenuEntry("Ai vs Ai…", hint = "Watch two Ai players duel") { duels.matches.dialogOpen = true })
        // Friends at this computer's tables from a browser (docs/LOUNGE.md): the lobby, from the table too.
        if (h.lounge.available) add(MenuEntry(if (duels.network is LoungeTableNet) "The Lounge's lobby…" else "The Lounge…", separatorBefore = true) { h.lounge.dialogOpen = true })
        // kai at a Lounge room's table: Ai let in or kept out, here as on the room's page.
        val loungeRoom = h.lounge.client?.room?.takeIf { duels.network is LoungeTableNet && h.lounge.client?.member?.host == true }
        if (loungeRoom != null) add(MenuEntry(if (loungeRoom.ai) "Keep Ai out of this room" else "Let Ai into this room") {
            h.lounge.client?.ask(LoungeWire.RoomSet(loungeRoom.id, ai = !loungeRoom.ai))
        })
        // The way out of a duel (kai, after 1.1.49): the other seat wins. Typed, `concede`.
        if (duels.canConcede) add(MenuEntry("Concede the duel", hint = "/concede", separatorBefore = true, danger = true) { duels.run("concede") })
        if (online && duels.network.canLeave) add(MenuEntry("Leave the table", separatorBefore = !h.lounge.available, danger = true) { duels.leave() })
    }
}

/** A phone's Log; beside the table it is there already, and the word would do nothing. */
@Composable
private fun PhoneLog(duels: Duels) {
    if (duels.logPlace != DuelLayout.LogPlace.RAIL) Action("Log", { duels.toggleLog() }, toggled = duels.logOpen)
}

/** A phone's duel row, under its own bar, and the row the command line has of its own there and in a crowded window. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun OwnDuelRows(h: NeueHolders, duels: Duels, phone: Boolean) {
    // In a window it stands on the bar's own margin.
    val side = if (phone) 12.dp else NuGrid.margin
    Column {
        // Log goes on a line of its own where larger letters leave it no room (B238); at another's table the words give way.
        if (phone) FlowRow(
            Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalArrangement = Arrangement.Center,
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) { DuelBarItems(h, narrow = true, phone = true) }
            if (duels.shown != null && duels.replay == null && duels.role == null) PhoneLog(duels)
        }
        if (duels.spectating) {
            // Watching Ai vs Ai: the match's two lines where the command line stands (the design review, finding 5).
            PhoneMatchBar(h, side)
        } else if (duels.shown != null && duels.replay == null) {
            Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = side), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SpotlightOpener(duels, Modifier.weight(1f), short = true)
                // A phone has no M key: the microphone is held instead (1.0.87).
                DuelMic(h, size = 36.dp)
            }
        }
    }
}

/**
 * The names the two seats sit down with (1.0.79): the names last typed, never the old "You" and
 * "Opponent" (which read as "You's turn"), and Ai's own name at the seat it plays, when it plays one.
 */
internal fun seatNames(h: NeueHolders, aiAtSeat: Int? = null): List<String> {
    val typed = h.neue.prefs.duel.names
    fun legacy(n: String) = n.isBlank() || n.equals("You", true) || n.equals("Opponent", true)
    val names = MutableList(2) { i -> typed.getOrNull(i)?.takeUnless(::legacy) ?: "Player ${i + 1}" }
    if (aiAtSeat != null && aiAtSeat in 0..1 && h.neue.prefs.ai.enabled) names[aiAtSeat] = h.ai.name
    return names
}

/** A test hand at once: the builder's deck, one player's table. */
internal fun testHand(h: NeueHolders, solo: Boolean = true) {
    val b = h.builder
    if (b.deck.main.isEmpty()) {
        h.neue.note = Note("The builder's deck is empty. Build one, or set up a duel with a deck from the library.")
        return
    }
    val names = seatNames(h)
    h.duel.start(
        DuelHeader(
            id = "d${System.currentTimeMillis()}",
            seed = System.nanoTime(),
            seats = listOf(
                SeatSetup(names[0], b.deck.main.map { it.value }, b.deck.extra.map { it.value }, b.deckId, b.deckName),
                if (solo) SeatSetup(names[1]) else SeatSetup(names[1], b.deck.main.map { it.value }, b.deck.extra.map { it.value }, b.deckId, b.deckName),
            ),
            solo = solo,
            created = System.currentTimeMillis(),
            openingRoll = !solo && h.neue.prefs.duel.openingRoll,
        ),
    )
    saySeated(h)
}

/**
 * A duel for two dealt while Ai still takes its seat's turns, as it was once set to: said as it is dealt, with a way to sit
 * at both seats. That it plays is kept from duel to duel, so nothing else here says it (B181).
 */
internal fun saySeated(h: NeueHolders) {
    val d = h.neue.prefs.duel
    val s = h.duel.game?.state ?: return
    if (s.solo || !d.aiPlays || !aiAtTable(h)) return
    val who = if (d.aiPlayer == DuelPrefs.SEARCH) "Search" else h.ai.name
    h.neue.note = Note("$who plays ${DuelWords.seatName(s, d.aiSeat)} in this duel.", action = "Play both seats", lastsMs = 12_000) {
        h.neue.update { it.copy(duel = it.duel.copy(aiPlays = false)) }
    }
}

/** Who sits where, with which deck: the builder's, any in the library, or — for the second seat — no one. */
@Composable
private fun SetupDialog(h: NeueHolders, duels: Duels) {
    val neue = h.neue
    val prefs = neue.prefs.duel
    var library by remember { mutableStateOf<List<StoredDeck>>(emptyList()) }
    LaunchedEffect(Unit) { library = h.deps.deckRepository.all() }
    val b = h.builder
    val builderChoice = DeckChoice(b.deckId, b.deckName + DeckChoice.BUILDERS, b.deck)
    val choices = listOf(builderChoice) + library.filter { it.entry.id != b.deckId }.map { DeckChoice(it.entry.id, it.entry.name, it.entry.deck) }
    val nobody = DeckChoice("-", "No one: one player's table", Deck())
    var mine by remember(library) { mutableStateOf(choices.firstOrNull { it.id == prefs.deckId } ?: builderChoice) }
    var theirs by remember(library) { mutableStateOf(if (prefs.opponentDeckId == "-") nobody else choices.firstOrNull { it.id == prefs.opponentDeckId } ?: mine) }
    var me by remember { mutableStateOf(seatNames(h)[0]) }
    var them by remember { mutableStateOf(seatNames(h)[1]) }
    val solo = theirs === nobody || theirs.id == "-"
    var where by remember { mutableStateOf(if (duels.network.left) "here" else if (duels.role == Duels.NetRole.HOST) "host" else if (duels.role == Duels.NetRole.GUEST) "join" else "here") }
    val seat = { mine.seat(me) }
    NuDialog(
        "New duel",
        { duels.setupOpen = false },
        description = "Both decks are shuffled and five cards drawn each. The duel is kept as you play, so closing the window loses nothing. The one on the table now goes to Replays.",
        footer = {
            if (where != "here") {
                Action("Close", { duels.setupOpen = false })
            } else {
            Action("Cancel", { duels.setupOpen = false })
            Action("Shuffle and draw", {
                if (mine.deck.main.isEmpty()) { neue.note = Note("That deck has no Main Deck to draw from."); return@Action }
                neue.update { it.copy(duel = it.duel.copy(deckId = mine.id, opponentDeckId = if (solo) "-" else theirs.id, names = listOf(me, them))) }
                duels.start(
                    DuelHeader(
                        id = "d${System.currentTimeMillis()}",
                        seed = System.nanoTime(),
                        seats = listOf(
                            mine.seat(me),
                            if (solo) SeatSetup(them) else theirs.seat(them),
                        ),
                        solo = solo,
                        created = System.currentTimeMillis(),
                        // Who goes first is rolled for (1.0.87), unless the setting says the first seat does.
                        openingRoll = !solo && prefs.openingRoll,
                    ),
                )
                saySeated(h)
                duels.setupOpen = false
            }, primary = true)
            }
        },
    ) { Form {
        // The Lounge (docs/LOUNGE.md) is its own dialog: friends from a browser, rooms instead of one table.
        Labelled("Where") {
            Choice.row(where, listOfNotNull("here", "host", "join", "lounge".takeIf { h.lounge.available }), {
                when (it) { "here" -> "On this screen"; "host" -> "Host on the network"; "lounge" -> "The Lounge"; else -> "Join a table" }
            }, { if (it == "lounge") { duels.setupOpen = false; h.lounge.dialogOpen = true } else where = it }, Modifier.flushStart(), wraps = true)
        }
        // A deck and a name a seat, side by side on a gutter (§6.5 B: each named over its control).
        Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
            Labelled("Your deck", Modifier.weight(1f)) { Choice.menu(mine, choices, { it.name }, { mine = it }, name = "Your deck") }
            Field(me, { me = it }, Modifier.weight(0.6f), label = "Your name")
        }
        if (where == "here") {
            Column {
                Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                    Labelled("Across the table", Modifier.weight(1f)) { Choice.menu(theirs, choices + nobody, { it.name }, { theirs = it }, name = "Across the table") }
                    Field(them, { them = it }, Modifier.weight(0.6f), label = "Their name")
                }
                val seats = if (LocalHardwareKeyboard.current) "Two seats on one screen is a hot-seat: Tab sits you at the other."
                else "Two seats on one screen is a hot-seat: Table… › Sit at the other seat changes over."
                Words(seats, quiet = true)
            }
            // A quiet way to a match of two Ai players instead (`docs/phases/C.md` §6): an action above the footer, never a
            // third footer action that reads as the dialog's own (the design review, finding 15).
            if (neue.prefs.ai.enabled && !duels.matches.running) {
                Action("Or watch Ai play Ai", { duels.setupOpen = false; duels.matches.dialogOpen = true }, Modifier.flushStart(), goes = true)
            }
        } else {
            OnlineSetup(h, duels, hosting = where == "host", mine = seat)
        }
    } }
}

/** Ai throws its dice this long after the duel is dealt, and chooses this long after the last die lands (1.0.87). */
private const val AI_THROW_MS = 1200L
private const val AI_CHOOSE_MS = 3200L

/** The command line's help, one line: what to type. */
internal val COMMAND_HINT: String = DuelCommand.EXAMPLES.take(8).joinToString(" · ")
