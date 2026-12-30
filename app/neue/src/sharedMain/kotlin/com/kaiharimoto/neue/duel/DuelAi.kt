package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.text.HandWords
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.operator.OperatorActing
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.neue.ai.tablePlaybook
import com.kaiharimoto.neue.ai.printsNow
import com.kaiharimoto.neue.ai.aiScriptsOf
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.duel.ai.DuelPosition
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.TurnStart
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboBook
import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.ai.DuelGuide
import com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.effects.ComboWriteButton
import com.kaiharimoto.neue.ai.guideForPrompt
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.launch

/** Asks Ai to play its seat's turn now, in the duel's log (1.0.80; before, the side panel). */
internal fun askAiToPlay(h: NeueHolders) {
    if (!h.neue.prefs.ai.enabled) { h.neue.note = Note("Ai is off. Turn it on in Settings › Ai."); return }
    val g = h.duel.game ?: return
    // Marked as asked only once the cue went (1.0.85): a refused one is asked again when Ai is free.
    if (cueAi(h, Cue.YOUR_MOVE)) h.duel.aiAskedTurn = g.state.turn
}

/**
 * The words the person can hand Ai at the table without typing (1.0.80, kai: "there should be assigned
 * buttons where I make some actions and then I can have it pick up based on what I did"), each with what
 * it asks of Ai. [shown] is what the log shows the person said.
 */
internal enum class Cue(val shown: String, val ask: String) {
    SAY("", "They said this to you at the table. Answer briefly; move only if they ask you to."),
    YOUR_MOVE("Your move", "Your move: respond to what they did, or play your turn with duel_act. Stop where they could respond."),
    CATCH_UP("Catch up", "Read what they did. If a move of theirs is unclear, or could have been an activation you would answer, ask with ask_user. Move nothing yet."),
    NO_RESPONSE("No response", "They do not respond to your last move. Go on."),
    DONE("Done responding", "They responded on the table: their moves are above. Go on from there, resolving the chain as it now stands."),
    PASS("Over to you", "They activated something and pass priority to you: respond with a chain link, or say you do not and let them resolve it."),
}

/**
 * A duel that has ended — a concession, or life points at 0 — logged to Prep once as a practice game
 * against the other deck (1.0.80, Ai: "save this game automatically with log_game"), when both seats
 * played known decks and the person has not turned it off. A note says so, with Undo. The game is named after its duel, so
 * an end taken back takes it out again, another end is written in its place, and a finished duel still on the table when
 * the app opens is not logged twice.
 */
internal fun logFinishedDuel(h: NeueHolders) {
    val duels = h.duel
    val g = duels.game ?: return
    val s = g.state
    val d = h.neue.prefs.duel
    if (s.solo || !d.logGames || duels.role != null || duels.replay != null || !h.prep.loaded) return
    val id = "g-${duels.resultId}"
    val kept = h.prep.doc.games.firstOrNull { it.id == id }
    if (DuelResults.ending(s) == null) {
        if (kept != null) h.prep.removeGame(id)
        duels.loggedDuel = null
        return
    }
    // The person's seat: the one Ai does not play, else the bottom.
    val aiSat = h.neue.prefs.ai.enabled && (d.aiPlays || duels.aiSession != null)
    // A game kept is its own seat's for good, whoever sits at the bottom when it is looked at again.
    val first = DuelResults.firstSeat(g.header, s)
    val whose = kept?.let { if (it.turn == TestGame.FIRST) first else 1 - first }?.takeIf { g.header.seats.getOrNull(it)?.deckId == kept.deckId }
    val me = whose ?: if (aiSat) 1 - d.aiSeat else duels.bottom
    val mine = g.header.seats.getOrNull(me) ?: return
    val theirs = g.header.seats.getOrNull(1 - me) ?: return
    val deckId = mine.deckId ?: return
    // One deck in both the person's hands is nobody's win: it would count as a loss, or a win, of the deck against itself (B705).
    if (!aiSat && theirs.deckId == deckId) return
    val foeName = theirs.deckName
    // First or second from who really had turn 1 — the dice's winner's choice when the roll decided it (Phase C; before,
    // seat 0 was always logged as going first).
    val game = DuelResults.practice(
        g, me, id, System.currentTimeMillis(),
        opponent = theirs.deckId ?: foeName, opponentName = foeName, deckId = deckId, note = "From the Duel page, turn ${s.turn}",
        // The deck as dealt, by card (Phase G: record now), and who sat across: Ai, else the person playing both seats.
        deckPrint = mine.main.takeIf { it.isNotEmpty() }?.let { Ledger.fingerprint(Deck(main = it.map(::CardId), extra = mine.extra.map(::CardId)), h.builder.index::byId) },
        source = if (aiSat) TestGame.SOURCE_AI else TestGame.SOURCE_SELF,
    )?.copy(opening = DuelResults.openingHand(g, me).takeIf { it.isNotEmpty() }) ?: return
    // The same end looked at again; or one the person took out of Prep themselves.
    if (kept == null && duels.loggedDuel == id) return
    duels.loggedDuel = id
    if (kept?.result == game.result) return
    h.prep.log(game)
    val word = when (game.result) {
        TestGame.WIN -> "win"
        TestGame.LOSS -> "loss"
        else -> "draw"
    }
    h.neue.note = Note("Logged to Prep: a $word against $foeName", action = "Undo") { h.prep.removeGame(game.id) }
}

/**
 * How the duel table is set now, for every move's provenance (Phase C, `Duels.context`): the seat Ai holds and its
 * knowledge while Ai sits at a table of this device's (on, playing its seat's turns or in the duel's conversation, or
 * acting), and the person's eyes at a hot-seat. A networked table has no Ai seat: both seats are people's.
 */
internal fun duelContext(h: NeueHolders): Provenance {
    val d = h.neue.prefs.duel
    val duels = h.duel
    val net = duels.role != null
    val sits = !net && h.neue.prefs.ai.enabled && (d.aiPlays || duels.aiSession != null || duels.aiActing)
    val solo = duels.game?.state?.solo == true
    return Provenance(
        aiSeat = if (sits) (if (solo) 0 else d.aiSeat) else null,
        aiKnows = if (sits) d.aiKnowledge else null,
        eyes = if (net) null else d.knowledge,
        // Claude at your desk moving kai's seat as kai (Phase K, K.2): the person's move, said as Claude's hand.
        via = if (OperatorActing.now) Provenance.VIA_OPERATOR else null,
    )
}

/**
 * The other seat's deck as Ai's seat may know it, by id (wave 1: its matchup notes come with it): the deck Ai named with
 * duel_opponent for this duel, else the other seat's own with full knowledge; null when Ai has not named it.
 */
internal fun knownOpponent(h: NeueHolders, seat: Int): String? {
    val g = h.duel.game ?: return null
    if (g.state.solo) return null
    h.searchSeat.opponent?.takeIf { it.duel == g.header.id }?.let { return it.deckId }
    if (h.neue.prefs.duel.aiKnowledge != DuelBrief.FULL) return null
    return g.header.seats.getOrNull(1 - seat)?.deckId
}

/**
 * Ai's guide at the table (Phase C stage 2): the guide and the combos of the deck its seat plays, within `DuelGuide`'s
 * budget — and the other seat's deck's, only when Ai reads the table with full knowledge. Its key names the decks, so a
 * conversation is given it once ([AiState.sendDuel]); the block is made only when it is needed. Null when Ai's seat
 * plays no saved deck.
 */
internal fun duelGuide(h: NeueHolders): Pair<String, () -> String>? {
    val g = h.duel.game ?: return null
    if (h.duel.role != null) return null
    val d = h.neue.prefs.duel
    val seat = if (g.state.solo) 0 else d.aiSeat
    val mine = g.header.seats.getOrNull(seat)?.takeIf { it.deckId != null } ?: return null
    val theirs = g.header.seats.getOrNull(1 - seat)?.takeIf { !g.state.solo && d.aiKnowledge == DuelBrief.FULL && it.deckId != null && it.deckId != mine.deckId }
    val key = mine.deckId + (theirs?.let { "+full:${it.deckId}" } ?: "")
    return key to {
        listOfNotNull(mine, theirs).map { s ->
            val id = s.deckId!!
            DuelGuide.block(s.deckName, tableGuide(h.ai.guideForPrompt(id)), h.duel.combosNow(id).combos, theirs = s !== mine)
        }.filter { it.isNotBlank() }.joinToString("\n\n")
    }
}

/**
 * The guide as the table reads it (mastery, 1.1.43): its most useful entries within the table's room — the game plan,
 * the lines and the card roles before the sources — never just its first ones; the rest named for `playbook_search`.
 */
internal fun tableGuide(guide: String): String {
    val entries = DuelGuide.entries(guide)
    if (entries.isEmpty()) return guide
    return MemoryBudget.pick(entries, DuelGuide.GUIDE_BUDGET, kind = MemoryKind.GUIDE, scope = "guide").lines()
}

/**
 * The seat Ai plays at this screen's own table, or null: it takes its turns, is spoken to there, or [deals] a duel for its own
 * seat now.
 */
internal fun aiSitsAt(h: NeueHolders, deals: Boolean): Int? {
    val g = h.duel.game ?: return null
    val d = h.neue.prefs.duel
    return d.aiSeat.takeIf { aiAtTable(h) && !g.state.solo && (d.aiPlays || h.duel.aiSession != null || deals) }
}

/** Whether Ai sits at this table: on, and not a networked table (there the log is the other player's). */
internal fun aiAtTable(h: NeueHolders): Boolean = h.neue.prefs.ai.enabled && h.duel.role == null && h.duel.game != null

/**
 * Hands Ai a cue (1.0.80): what the person did on the table since Ai last read — in the log's words as
 * Ai's seat may see them — its seat and knowledge, and what the cue asks. The person's moves never start
 * Ai on their own; only a cue or a message does, so a small move never costs a turn of the model.
 */
internal fun cueAi(h: NeueHolders, cue: Cue, words: String = ""): Boolean {
    val duels = h.duel
    val g = duels.game ?: return false
    // Ai sits at this screen's own table alone.
    if (duels.role != null) return false
    // A cue given while Ai answers waits for it (1.0.85; before, it was dropped with a note).
    if (h.ai.running) {
        duels.queuedCue = cue.name to words
        h.neue.note = Note("${h.ai.name} will read that when it finishes.")
        return false
    }
    val said = words.ifBlank { cue.shown }.ifBlank { "(the table)" }
    // The person's own words are coaching asked for (F.2): the answer is checked when it lands.
    val asked = cue == Cue.SAY && words.isNotBlank()
    val handed = cue != Cue.SAY && cue != Cue.CATCH_UP
    val id = h.ai.sendDuel(said, cueContext(h, cue.ask, said), duels.aiSession, fresh = duels.aiFresh, guide = duelGuide(h), asked = asked, handed = handed) ?: return false
    duels.aiFresh = false
    duels.aiSession = id
    duels.aiRead = g.cursor
    duels.aiResponding = false
    // On a table put back, a cue that hands Ai the move is the person asking it to go on (B1160); words and Catch up are not.
    if (handed) duels.aiWatch.goOn()
    return true
}

/**
 * What every cue carries (1.0.85): Ai's seat and knowledge, what happened since it last read, **the table as
 * its seat sees it** (so it need not spend a round on duel_state), and its watches — then the ask.
 */
internal fun cueContext(h: NeueHolders, ask: String, said: String): List<String> {
    val duels = h.duel
    val g = duels.game ?: return listOf(ask)
    val d = h.neue.prefs.duel
    val s = g.state
    val seat = if (s.solo) 0 else d.aiSeat
    val viewer = DuelBrief.viewer(d.aiKnowledge, seat)
    // Moves taken back since Ai last read leave its mark past the log's end (1.0.85: it was told "nothing new").
    val takenBack = (duels.aiRead ?: 0) > g.cursor
    val from = (duels.aiRead ?: g.floor).coerceIn(0, g.cursor)
    // Every move but Ai's own, by who made it (Phase C stage 2): a person's move on Ai's cards is logged as Ai's seat, and
    // filtering by seat dropped it.
    val lines = DuelBrief.since(g, from, seat, viewer, duels.catalog, duels.folds(g))
        // The cue's own words reach Ai as the message; not twice.
        .filterNot { it.chat && it.text.endsWith(said) }
        .map { "${it.i}. ${it.text}" }
    val knows = when (d.aiKnowledge) {
        DuelBrief.FULL -> "full knowledge"
        DuelBrief.AUTO -> "auto knowledge (duel_peek only if a hidden card would change your play)"
        else -> "your seat's knowledge only"
    }
    return buildList {
        add("At the duel table: you are ${DuelWords.seatLabel(s, seat)}, with $knows. Turn ${s.turn}, ${DuelWords.seatLabel(s, s.active)} to play, ${s.phase.label} Phase.")
        // Turns that start themselves (1.0.86): the table has drawn for Ai's seat, so it must not draw again.
        if (d.autoDraw) {
            add(TurnStart.FOR_AI)
            // Said only as it is (1.0.86, the red team): on Ai's turn with its opening not yet made, the next step is named.
            if (s.active == seat) TurnStart.next(g)?.let { step ->
                add("Your turn's draw is not made yet; the table makes it — wait for it, then move on through the phases yourself.")
            }
        }
        if (takenBack || duels.aiTookBack) add("Moves were taken back since you last read: the table below is how it stands now.")
        duels.aiTookBack = false
        if (lines.isEmpty()) add("Nothing new on the table since you last read.")
        else {
            add("What happened on the table since you last read (entries $from–${g.cursor - 1}), as your seat saw it:")
            addAll(lines.takeLast(60))
        }
        add("The table now, as your seat sees it (duel_state only if you need it again):")
        add(DuelBrief.describe(s, viewer, duels.catalog, g.header.seed, seat, duels.tally(viewer), duels.rulings))
        // The playbook's entries for this position (mastery, 1.1.43): what Ai learned about the hand and board in front of it.
        g.header.seats.getOrNull(seat)?.let { dealt -> dealt.deckId?.let { h.ai.tablePlaybook(it, dealt) } }?.takeIf { it.entries.isNotEmpty() }?.let { book ->
            // What is disproved on this deck is never among them, whatever the switch says; the rest of
            // W.2b's retrieval only when the person turned it on: otherwise the table reads exactly as it did.
            val by = if (h.ai.prefs.brainRetrieval) brainByState(h, book) else null
            DuelGuide.playbook(book, DuelPosition.of(s, seat, viewer, duels.catalog, against = knownOpponent(h, seat)), by = by).takeIf { it.isNotBlank() }?.let(::add)
        }
        val watches = duels.liveWatches()
        if (d.aiTriggers) {
            add(
                if (watches.isEmpty()) "Your watches: none. Leave one with duel_watch for each response your hand or set cards hold."
                else "Your watches (private):\n" + watches.joinToString("\n") { "- " + DuelTriggers.describe(it) },
            )
        }
        add(ask)
    }
}

/**
 * Wakes Ai on its watches (1.0.85): what fired, the table, and a short ask — respond or let it pass. The
 * person's moves wait while it decides; a phase change it watched is held until it has.
 */
internal fun cueTriggered(h: NeueHolders) {
    val duels = h.duel
    val g = duels.game?.takeIf { duels.role == null } ?: return
    val hits = duels.fired
    if (hits.isEmpty() || h.ai.running) return
    duels.fired = emptyList()
    val held = duels.held
    val what = hits.joinToString("\n") { hit ->
        "- watch #${hit.watch.id} (${hit.watch.on.joinToString(", ")}${hit.watch.note.takeIf { it.isNotBlank() }?.let { " — $it" } ?: ""}) fired on: ${hit.happening.words}"
    }
    val ask = buildString {
        append("Your watches fired:\n$what\n")
        if (held != null) append("They are about to leave the ${g.state.phase.label} Phase and wait on you; when you finish, the phase moves on. ")
        else append("They wait on you before their next move. ")
        append(
            "Respond now only if it is worth it: your chain link or move with duel_act, your seat only. If you let it pass, write nothing " +
                "at all — no words — and end. Decide quickly. Then keep your watches true to your hand with duel_watch (clear the ones you spent).",
        )
    }
    val said = "(trigger) " + hits.joinToString("; ") { it.happening.kind.words }
    val id = h.ai.sendDuel(said, cueContext(h, ask, said), duels.aiSession, fresh = duels.aiFresh, guide = duelGuide(h), handed = true)
    if (id == null) {
        // No connection, or it would not start: the person is never left waiting.
        duels.dontWait()
        return
    }
    duels.aiFresh = false
    duels.aiSession = id
    duels.aiRead = g.cursor
    duels.aiAnswering = true
}

/** A cue kept while Ai answered, given now it is free. */
internal fun cueQueued(h: NeueHolders) {
    val (name, words) = h.duel.queuedCue ?: return
    h.duel.queuedCue = null
    val cue = Cue.entries.firstOrNull { it.name == name } ?: return
    cueAi(h, cue, words)
}

/**
 * Ai and combos on the Duel page (1.0.76): which seat Ai plays, what it may know (its own seat's eyes,
 * the other's, everything, or *auto* — its own, peeking when it judges it must, every peek in the log),
 * how fast its moves play out, whether it takes its turns by itself; and the deck's combos — kept with
 * the deck, recorded from this turn, run on the table step by step. Combos need no Ai.
 */
@Composable
internal fun DuelAiDialog(h: NeueHolders) {
    val duels = h.duel
    val neue = h.neue
    val d = neue.prefs.duel
    val g = duels.game
    // The duel a turn is recorded from: over an open replay the replay, whose deck the combos kept here are then.
    val recorded = duels.combosPart.recorded
    val scope = rememberCoroutineScope()
    val seat = if (recorded?.state?.solo == true) 0 else duels.bottom
    val deckId = duels.deckOf(seat) ?: if (g == null) h.builder.deckId else null
    var book by remember(deckId) { mutableStateOf(ComboBook()) }
    var name by remember { mutableStateOf("") }
    LaunchedEffect(deckId) { if (deckId != null) book = duels.combos(deckId) }
    fun update(f: (DuelPrefs) -> DuelPrefs) = neue.update { it.copy(duel = f(it.duel)) }

    // On a phone it is as wide and as tall as the window, with no veil to press and no Esc (B1247).
    val done: @Composable RowScope.() -> Unit = { Action("Done", { duels.combosOpen = false }) }
    NuDialog("Ai and combos", { duels.combosOpen = false }, width = 600.dp, footer = done.takeIf { LocalPhone.current }) {
        Form {
            if (neue.prefs.ai.enabled && g != null) {
                // Three blocks, two lines apart where the rules stood (§6.13), each led by its name in Medium.
                Words("${h.ai.name} at the table", medium = true)
                if (!g.state.solo) {
                    Labelled("Plays") { Choice.row(d.aiSeat, listOf(0, 1), { DuelWords.seatName(g.state, it) }, { v -> update { it.copy(aiSeat = v) } }, Modifier.flushStart()) }
                    // Who plays it (Phase E, E.3b): Ai's connection, or the app's own search.
                    Labelled("Player") { Choice.row(d.aiPlayer, listOf(DuelPrefs.MODEL, DuelPrefs.SEARCH), { if (it == DuelPrefs.SEARCH) "Search" else h.ai.name }, { v -> update { it.copy(aiPlayer = v) } }, Modifier.flushStart()) }
                    if (d.aiPlayer == DuelPrefs.SEARCH) {
                        val st = SearchPlayer.Strength.of(d.aiStrength)
                        Words("The app's own search plays the seat: no key and no tokens. It searches every line the written effects allow — " +
                                "${st.label}: ${"%,d".format(st.moves)} engine moves over ${st.worlds} guesses at your hand a decision — and a card " +
                                "with no written effect plays only by its printed facts. A choice its effect gives you is asked in the Shortcut window.", quiet = true)
                    }
                }
                Labelled("Knows") {
                    Choice.row(d.aiKnowledge, listOf(DuelBrief.SELF, DuelBrief.AUTO, DuelBrief.FULL), { when (it) { DuelBrief.SELF -> "Its seat's eyes"; DuelBrief.AUTO -> "Auto"; else -> "Everything" } }, { v -> update { it.copy(aiKnowledge = v) } }, Modifier.flushStart())
                    Words(when (d.aiKnowledge) {
                        DuelBrief.SELF -> "Only what that player could see: the honest opponent."
                        DuelBrief.AUTO -> "Its own seat's eyes, and a peek when it judges a hidden card would change its play — every peek written in the log with its reason."
                        else -> "Every card, the decks' order aside: for testing a line, not for a fair duel."
                    }, quiet = true)
                }
                Labelled("Strength") {
                    Choice.row(d.aiStrength, listOf(DuelPrefs.FAST, DuelPrefs.STRONG, DuelPrefs.MAX), { when (it) { DuelPrefs.FAST -> "Fast"; DuelPrefs.MAX -> "Max"; else -> "Strong" } }, { v -> update { it.copy(aiStrength = v) } }, Modifier.flushStart())
                    Words(when (d.aiStrength) {
                        DuelPrefs.FAST -> "Answers quickly, thinking lightly: for casual play."
                        DuelPrefs.MAX -> "Thinks as hard as the model can and reads more before each move: slowest, costs the most."
                        else -> "Thinks hard and checks its playbook before moving: turns take longer, and it plays its best."
                    }, quiet = true)
                }
                Labelled("Pace") { Choice.row(d.aiPace, listOf(0, 250, 450, 900), { when (it) { 0 -> "At once"; 250 -> "Quick"; 450 -> "Watchable"; else -> "Slow" } }, { v -> update { it.copy(aiPace = v) } }, Modifier.flushStart()) }
                if (!g.state.solo) {
                    Labelled("Takes its seat's turns by itself") { Toggle(d.aiPlays, { v -> update { it.copy(aiPlays = v) } }, Modifier.flushStart(), name = "Takes its seat's turns by itself") }
                    if (d.aiPlayer != DuelPrefs.SEARCH) {
                        Labelled("May move your cards too") {
                            Toggle(d.aiBothSeats, { v -> update { it.copy(aiBothSeats = v) } }, Modifier.flushStart(), name = "May move your cards too")
                            Words(if (d.aiBothSeats) "${h.ai.name} may move either seat's cards, when you ask it to." else "${h.ai.name} moves only its own seat's cards; on your turn it asks you to move the phase on.", quiet = true)
                        }
                        Labelled("Responds by itself") {
                            Toggle(d.aiTriggers, { v -> update { it.copy(aiTriggers = v) } }, Modifier.flushStart(), name = "Responds by itself")
                            Words(if (d.aiTriggers) "${h.ai.name} leaves watches for what its hand could answer — a Summon, an activation, leaving a phase — and the table wakes it on those alone; your move waits for its answer."
                            else "${h.ai.name} reads the table only when you cue it.", quiet = true)
                        }
                    }
                    // Behind Thinking, as in the log: what Ai waits for tells what it holds (1.0.85).
                    val live = DuelTriggers.alive(duels.watches, g?.state?.turn ?: 0)
                    if (d.aiTriggers && d.aiThinking && live.isNotEmpty()) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Words("Watching for ${com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers.kindsWords(live).lowercase()}", Modifier.weight(1f))
                            Action("Clear", { duels.unwatch(null) })
                        }
                    }
                }
                if (d.aiPlayer == DuelPrefs.SEARCH) Action("Play this turn, Search", { duels.combosOpen = false; h.searchSeat.poke(force = true) }, Modifier.flushStart(), primary = true)
                else Action("Play this turn, ${h.ai.name}", { duels.combosOpen = false; askAiToPlay(h) }, Modifier.flushStart(), primary = true)
                Space()
            }
            // The table draws for each turn (1.0.86; the draw alone from 1.0.93): a table setting, here beside Ai because it decides
            // who draws for Ai.
            Words("Turns", medium = true)
            Labelled("Draw for each turn's player") {
                Toggle(d.autoDraw, { v -> update { it.copy(autoDraw = v) } }, Modifier.flushStart(), name = "Draw for each turn's player")
                Words(if (d.autoDraw) {
                    "After End Turn the table draws one card for the next player — never on the first turn — and the turn waits in the " +
                        "Draw Phase: move on (N) through the Standby Phase to Main Phase 1 yourself." +
                        if (neue.prefs.ai.enabled) " A response ${h.ai.name} is watching for in the Draw Phase pauses the draw until ${h.ai.name} has answered." else ""
                } else {
                    "Each turn starts in the Draw Phase with nothing drawn: draw (D) and move on (N) yourself."
                }, quiet = true)
            }
            Space()
            Words("Combos", medium = true)
            if (deckId == null) {
                Words("Combos are kept with a deck from the library: start a duel with a saved deck to keep one.", quiet = true)
            } else {
                if (book.combos.isEmpty()) Words("None kept for this deck yet. Play a line, then record it here — it plays again against any shuffle.", quiet = true)
                // The kept lines a row each, together (no rule between): a list is one part.
                if (book.combos.isNotEmpty()) Column { book.combos.forEach { combo ->
                    val missing = g?.let { ComboRunner.missing(it.state, seat, combo, duels.catalog) }.orEmpty()
                    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Column(Modifier.weight(1f)) {
                            Words(combo.name)
                            Words("${HandWords.steps(combo.steps.size)} · needs ${combo.needs.joinToString().ifBlank { "nothing" }}" +
                                    if (missing.isNotEmpty()) " · not in hand: ${missing.joinToString()}" else "", quiet = true, maxLines = 2)
                        }
                        Action("Run", {
                            duels.combosOpen = false
                            scope.launch { neue.note = Note("${combo.name}: ${duels.playOut(combo.steps, seat, d.aiPace.toLong().coerceAtLeast(250)).text.lineSequence().first()}") }
                        }, enabled = g != null && missing.isEmpty() && !duels.playing, reason = if (missing.isNotEmpty()) "Not in hand: ${missing.joinToString()}" else null)
                        // Phase D step 2: the person's go for the cards this line uses.
                        ComboWriteButton(h, combo, deckId) { duels.combosOpen = false }
                        Action("Delete", {
                            scope.launch {
                                val next = duels.changeCombos(deckId) { it.copy(combos = it.combos - combo) }
                                if (next == null) neue.note = Note(DuelCombos.HELD) else book = next
                            }
                        })
                    }
                } }
                if (recorded != null && duels.deckOf(seat) == deckId) {
                    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                        Field(name, { name = it }, Modifier.weight(1f), label = "A line of this turn's", placeholder = "Its name")
                        Action("Record this turn", {
                            // From the start of this turn (the last End Turn), past its draw and phases (1.0.86), the bottom seat's own moves.
                            val turnFrom = recorded.entries.subList(0, recorded.cursor).indexOfLast { it.action == DuelAction.EndTurn }.let { if (it < 0) recorded.floor else it + 1 }
                            val from = TurnStart.afterOpening(recorded.entries, turnFrom, recorded.cursor)
                            val start = recorded.stateAt(from)
                            val span = recorded.entries.subList(from, recorded.cursor).filter { it.seat == seat }
                            val steps = ComboRecorder.steps(start, span, duels.catalog, seat, recorded.header.seed)
                            if (steps.isEmpty()) { neue.note = Note("Nothing played this turn to record."); return@Action }
                            val combo = Combo("", name.ifBlank { "Line ${book.combos.size + 1}" }, deckId, ComboRecorder.needs(start, seat, span, duels.catalog), steps, created = System.currentTimeMillis())
                            scope.launch {
                                val next = duels.changeCombos(deckId) { it.copy(combos = it.combos + it.fresh(combo)) }
                                if (next == null) { neue.note = Note(DuelCombos.HELD); return@launch }
                                book = next
                                name = ""
                                neue.note = Note("Kept “${combo.name}”: ${HandWords.steps(steps.size)}")
                            }
                        })
                    }
                }
            }
        }
    }
}

/**
 * W.2b (`W.md` §7): a card's name read as its card — the canonical id, so an alternate artwork's or a differently cased name is
 * the same card — and each entry's state as the brain computes it from its own check records.
 */
internal fun brainByState(h: NeueHolders, book: Playbook): PlaybookSearch.ByState {
    val index = h.builder.index
    val key: (String) -> String = { name ->
        index.byName(name)?.let { c -> "#" + CardIdentity.canonical(c.id, index::byId).value } ?: name.trim().lowercase()
    }
    val checks = BrainChecks.read(h.ai.files.read(BrainChecks.path(book.deckId)))
    // As the brain dialog reads them (the review of 46658159): the deck's prints, and a check through Ai's own unasked script
    // shown, never checked. With the effects not loaded here, no check through a written script is taken as checked.
    val fx = h.effects
    val aiScripts: (List<Int>) -> List<String> = if (fx.loaded) h.ai.aiScriptsOf(GoldfishKit(fx.trust()) { code -> index.byId(CardId(code)) }) else { cards -> cards.map { "#$it" } }
    val states = BrainItems.of(book, prints = h.ai.printsNow(book.deckId), checks = checks, aiScripts = aiScripts).associate { it.id to it.state.word }
    // Sleep's cooled items, only once the person turned cue cooling on (after Dec 7): otherwise the table reads no mark.
    val cold = if (h.ai.prefs.sleepCueCooling) SleepCodec.marks(h.ai.files.read(SleepPaths.marks(book.deckId)))?.cold.orEmpty() else emptySet()
    return PlaybookSearch.ByState(key, states, cold)
}
