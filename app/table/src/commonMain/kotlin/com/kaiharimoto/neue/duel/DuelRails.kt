package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.text.HandWords
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskScope
import kotlin.math.roundToInt
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.text.DuelLetters
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.cards.TokenFace
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.releasesTyping
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuGrid

/** The key each verb answers to, for the verb strip: [DuelLetters.KEYS], the one list of the verb keys. */
val VERB_KEYS: Map<DuelVerb, DeskAction> = DuelLetters.KEYS

/**
 * The inspector (1.0.78, kai: "the action guide gets shoved down … the card art is a bit too big … the
 * stats take up too much space"): the card read — its art at a modest size, its name and its whole
 * text, with no scrolling for most cards — and, pinned at the foot where nothing pushes it, the keys.
 * What a card can do is no longer here: it stands beside the card on the table ([VerbStrip]).
 * [fill] false lays it out for a drawer, which has no height to share.
 */
@Composable
fun DuelInspector(h: TableHost, duels: Duels, game: DuelGame, viewers: Set<Int>, modifier: Modifier = Modifier, fill: Boolean = true) {
    val s = game.state
    // The focus's card while the keys lead (1.0.87): the card is read without a mouse.
    val uid = duels.reading()?.takeIf { it in s.cards }
    val body: @Composable (room: Dp?) -> Unit = { room ->
        if (uid == null) {
            Label("The card")
            Words(quiet = true, text = HandWords.read(LocalTouchFirst.current))
        } else {
            InspectedCard(h, duels, game, viewers, uid, room)
        }
    }
    Column(modifier.releasesTyping()) {
        if (fill) {
            // The column's own height, measured, is what the art may grow into (1.0.87).
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
                val room = maxHeight - 24.dp
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { body(room) }
            }
        } else {
            Column(Modifier.fillMaxWidth().padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { body(null) }
        }
        KeyCheat(h)
    }
}

@Composable
private fun InspectedCard(h: TableHost, duels: Duels, game: DuelGame, viewers: Set<Int>, uid: Int, room: Dp?) {
    val s = game.state
    val inst = s.cards.getValue(uid)
    val sees = viewers.any { DuelSight.sees(s, uid, it) }
    val card = if (sees && !(inst.token && inst.code == 0)) h.cards.byId(CardId(inst.code)) else null
    // The words are measured first; the art takes what height they leave (1.0.87, kai: "the card art should
    // grow to fill leftover space") — never narrower than [INSPECTOR_ART] unless the column is, never wider
    // than the column, always 59:86. Past the minimum the column scrolls as before; the keys stay pinned.
    SubcomposeLayout { cons ->
        val gap = 8.dp.roundToPx()
        val width = cons.maxWidth
        val words = subcompose("words") { InspectedWords(duels, game, uid, sees, card, h.cardExtra) }
            .map { it.measure(Constraints(maxWidth = width)) }
        val wordsH = words.sumOf { it.height }
        val least = minOf(INSPECTOR_ART.dp.roundToPx(), width)
        val artW = if (room == null) least else {
            val spare = room.roundToPx() - wordsH - gap
            (spare * CARD_RATIO).toInt().coerceIn(least, width)
        }
        val artH = (artW / CARD_RATIO).roundToInt()
        val art = subcompose("art") {
            Box(Modifier.fillMaxSize()) {
                when {
                    card != null -> NeueCard(card, Modifier.fillMaxSize(), foil = h.foil)
                    sees -> TokenFace(duels.catalog.nameOf(inst), Modifier.fillMaxSize())
                    else -> CardBack(Modifier.fillMaxSize())
                }
            }
        }.map { it.measure(Constraints.fixed(artW, artH)) }
        layout(width, artH + gap + wordsH) {
            art.forEach { it.place((width - artW) / 2, 0) }
            var y = artH + gap
            words.forEach { it.place(0, y); y += it.height }
        }
    }
}

/** Everything the inspector says under the art: name, text, rulings, materials. */
@Composable
private fun InspectedWords(duels: Duels, game: DuelGame, uid: Int, sees: Boolean, card: com.kaiharimoto.mastertool.core.model.Card?, extra: (@Composable (com.kaiharimoto.mastertool.core.model.Card) -> Unit)? = null) {
    val s = game.state
    val inst = s.cards.getValue(uid)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Title(if (sees) duels.catalog.nameOf(inst) else "A face-down card", maxLines = 2)
        if (sees && inst.token && (inst.atk != null || inst.def != null)) Words("ATK ${inst.atk ?: "?"} / DEF ${inst.def ?: "?"}", medium = true)
        if (card != null) Words(card.description)
        // Its Shortcuts (Phase D §5½): each written effect by its short name, what it needs, and whether the engine allows it
        // now — greyed with its rule where not; unverified until the tests of step 3 say otherwise.
        val shortcuts = if (sees) duels.shortcutPart.options(uid) else emptyList()
        if (shortcuts.isNotEmpty()) {
            val key = DeskShortcuts.chordFor(DeskAction.DUEL_SHORTCUT)?.let(DeskShortcuts::kbd)
            Label("Shortcut · ${shortcuts.size}")
            shortcuts.forEachIndexed { i, o ->
                if (o.legal) VerbChip(o.label + if (o.verified) "" else " · unverified", if (i == 0) key else null, modifier = Modifier.fillMaxWidth()) { duels.useShortcut(uid, o.effect) }
                else Words("${o.label}: ${o.why ?: "not now"} · by hand: Activate", quiet = true, maxLines = 2)
                if (o.needs.isNotBlank()) Label(o.needs, quiet = true, maxLines = 2)
            }
        }
        // Its effect written as code (Phase D step 2): the words, or Write its effect.
        if (card != null) extra?.invoke(card)
        // What the two players agreed about this card (1.0.79).
        if (sees && inst.code != 0) duels.rulings.forCode(inst.code).forEach { r ->
            // A ruling the two agreed, named in Label (no badge), × forgets it.
            Row(verticalAlignment = Alignment.Top) {
                Column(Modifier.weight(1f)) {
                    Label("Ruling")
                    Words(r.text)
                }
                Glyph("×", { duels.forgetRuling(r.id) }, label = "Forget the ruling")
            }
        }
        if (inst.under.isNotEmpty()) {
            Label("Materials · ${inst.under.size}")
            inst.under.forEach { m ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Words(duels.catalog.nameOf(s.cards.getValue(m)), Modifier.weight(1f), maxLines = 2)
                    VerbChip("Detach") { duels.verb(m, DuelVerb.DETACH) }
                }
            }
        }
        if (duels.attaching == uid) Words("Now click the monster it goes under. Esc to stop.", quiet = true)
    }
}

/**
 * This turn's counts and the locks written down (1.0.79, Ai: "a tracker for running counts and locks"):
 * each seat's Summons and activations, and every lock with a way to lift it. Gone when there is nothing.
 */
@Composable
fun TurnTally(duels: Duels, game: DuelGame, viewer: Int? = null) {
    val tally = remember(game, viewer) { duels.tally(viewer) } ?: return
    val s = game.state
    val lines = tally.words(s).dropLast(tally.locks.size)
    if (lines.isEmpty() && s.locks.isEmpty()) return
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp)) {
        Label("This turn")
        lines.forEach { Words(it, maxLines = 2) }
        // A lock in words (07-duel: "Locked: …, until the end of the turn"), no badge; × lifts it.
        s.locks.forEach { l ->
            Row(verticalAlignment = Alignment.Top) {
                Words("Locked: ${l.text}, ${DuelWords.untilWords(l.until)}", Modifier.weight(1f), maxLines = 3)
                Glyph("×", { duels.act(DuelAction.Unlock(l.id)) }, label = "Lift the lock")
            }
        }
    }
    // Space where a rule stood (NEUE-UI §6.13).
    Space(height = 12.dp)
}

/** The four arrows, as the key cheat writes them. */
private const val ARROWS = "← ↑ → ↓"

/**
 * The inspector's least art: big enough to know the card, small enough that its text needs no scrolling.
 * Where the column has height to spare the art grows past it, up to the column's width (1.0.87).
 */
private const val INSPECTOR_ART = 150

/**
 * A verb as a menu's entry (05-menu): its words in Text, Medium when it is the one Enter does ([strong]), its key in Label
 * quiet. No box: the cursor's caption names it. A finger's row is a menu row's height, and a key is printed only where there
 * are keys to press (2026-10, the red team).
 */
@Composable
fun VerbChip(label: String, key: String? = null, strong: Boolean = false, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val touch = LocalTouchFirst.current
    val keys = LocalHardwareKeyboard.current
    Row(
        modifier.heightIn(min = if (touch) TouchMetrics.MENU_ROW.dp else NuGrid.line)
            .cursorPointer(caption = label, showsWords = true).muClickable(onClick = onClick).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Words(label, Modifier.weight(1f, fill = false), medium = strong, maxLines = 1)
        if (key != null && keys) Label(key, quiet = true)
    }
}

/** The keys [KeyCheat] shows, as `chord to words`, the arrows first. */
private fun keyRows(): List<Pair<String, String>> = listOf(
    DeskAction.DUEL_DEFAULT to "Default", DeskAction.DUEL_SUMMON to "Summon", DeskAction.DUEL_SET to "Set",
    DeskAction.DUEL_ACTIVATE to "Activate", DeskAction.DUEL_GRAVE to "To GY", DeskAction.DUEL_BANISH to "Banish",
    DeskAction.DUEL_HAND to "To hand", DeskAction.DUEL_DRAW to "Draw", DeskAction.DUEL_NEXT_PHASE to "Next phase",
    DeskAction.DUEL_END_TURN to "End turn", DeskAction.DUEL_COMMAND to "Command", DeskAction.UNDO to "Undo",
    // Command mode (1.0.87): the whole table without a mouse.
    DeskAction.DUEL_FOCUS_ACT to "Act on the focus", DeskAction.DUEL_PICK to "Pick up", DeskAction.DUEL_COORDINATES to "Coordinates",
).mapNotNull { (a, words) ->
    DeskShortcuts.all.firstOrNull { it.action == a && (it.scope == DeskScope.DUEL || a == DeskAction.UNDO) }?.chord?.let { DeskShortcuts.kbd(it) to words }
}.let { listOf(ARROWS to "Walk the table") + it }

/**
 * The keys a watcher has while Ai vs Ai is on the table (the design review, finding 1): Esc stops the match, or once it is
 * over takes the person back to their duel; the arrows walk the table to read its cards; the coordinates. A player's keys
 * would only be refused.
 */
private fun watcherRows(running: Boolean): List<Pair<String, String>> = listOfNotNull(
    DeskShortcuts.chordFor(DeskAction.DISMISS)?.let { DeskShortcuts.kbd(it) to if (running) "Stop the match" else "Back to your duel" },
    ARROWS to "Walk the table",
    DeskShortcuts.all.firstOrNull { it.action == DeskAction.DUEL_COORDINATES && it.scope == DeskScope.DUEL }?.chord?.let { DeskShortcuts.kbd(it) to "Coordinates" },
)

/** The keys that matter most, pinned at the inspector's foot, two to a row; a click folds them away. */
@Composable
private fun KeyCheat(h: TableHost) {
    // A list of keys is nothing to a hand that has none (B704): its room is the card's words'.
    if (!LocalHardwareKeyboard.current) return
    val shown = h.duelPrefs.keysShown
    // The keys' words are the tables', which do not change while the app runs: read once (1.0.92).
    val all = remember(DeskShortcuts.all) {
        keyRows()
    }
    val rows = if (h.duel.spectating) watcherRows(h.duel.match.running) else all
    Column(Modifier.fillMaxWidth()) {
        // Space where a rule stood (NEUE-UI §6.13); the head is the Label and the verb that folds it away (07-duel).
        Space(height = 12.dp)
        Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Label("Keys", Modifier.weight(1f))
            Action(if (shown) "Hide" else "Show", { h.updateDuelPrefs { it.copy(keysShown = !shown) } }, caption = if (shown) "Hide the keys" else "Show the keys")
        }
        if (shown) {
            Column(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 10.dp)) {
                rows.chunked(2).forEach { pair ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        pair.forEach { (chord, words) ->
                            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Keys(chord, Modifier.widthIn(min = 44.dp))
                                Words(words, maxLines = 1)
                            }
                        }
                        if (pair.size == 1) Box(Modifier.weight(1f))
                    }
                }
            }
        }
    }
}

