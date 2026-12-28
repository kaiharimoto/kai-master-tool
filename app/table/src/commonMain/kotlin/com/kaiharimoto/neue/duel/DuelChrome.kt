package com.kaiharimoto.neue.duel

import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import kotlin.math.roundToInt
import com.kaiharimoto.mastertool.core.duel.text.ShortcutWindow
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelSeats
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.layout.CardFrame
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import com.kaiharimoto.mastertool.core.layout.DuelFrames
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import com.kaiharimoto.mastertool.core.layout.DuelSpot
import com.kaiharimoto.mastertool.core.layout.PhaseBox
import com.kaiharimoto.mastertool.core.layout.Slot
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.duel.dice.DICE_Z
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.RequestFocusOnce
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.WithLetters
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.actionWords
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.keepsPresses
import com.kaiharimoto.neue.kit.muClickable

/** The short names on the phase strip, as players say them. */
private val PHASE_SHORT = mapOf(
    DuelPhase.DRAW to "DP", DuelPhase.STANDBY to "SP", DuelPhase.MAIN1 to "M1",
    DuelPhase.BATTLE to "BP", DuelPhase.MAIN2 to "M2", DuelPhase.END to "EP",
)

/**
 * The score column (1.0.78, kai: the seat bars took a row each for what the piles already show): each
 * seat's name and life points at its own end of the column — theirs at the top, yours at the bottom —
 * the seat whose turn it is in ink, and the turn between. A click on the life points opens the pad.
 */
@Composable
fun ScoreColumn(h: TableHost, duels: Duels, s: DuelState, l: DuelLayout) {
    // Watching Ai vs Ai or a room, the life points are read, never changed (the design review, finding 1): no pad, no pointer.
    val watching = duels.looksOn
    l.score.forEach { (seat, slot) ->
        val st = s.seats[seat]
        val turn = s.active == seat
        val top = seat != l.bottom
        // Neue UI (07-duel): no box. The seat's name in Label, in ink on its turn and quiet off it; the life points in Title;
        // what the seat is doing under them in Label quiet. Words start at the column's edge, as the board sets them.
        val mark = when {
            s.conceded == seat -> "Conceded"
            seat in s.thinking -> "Thinking"
            l.farHandFolded && top -> "Hand ${st.hand.size}"
            else -> null
        }
        // The board's three lines (name, life points, mark) want 60: a shorter block grows past its slot away from the table's
        // middle — the far seat's upward, the near seat's downward — so the turn and the phases between keep their places.
        val need = if (mark != null) SCORE_LINES else SCORE_TWO
        val grow = (need - slot.height).coerceAtLeast(0f)
        // A table for one has no players to tell apart: what is asked there is which deck this is (B189). Its name takes what
        // lines it needs: the life points keep their place, and it goes on under them.
        val deck = duels.shown?.header?.seats?.getOrNull(seat)?.deckName?.takeIf { s.solo && it.isNotBlank() }
        val y = if (deck != null) slot.top + slot.height + grow - need else if (top) slot.top - grow else slot.top
        Column(
            Modifier.zIndex(30f).offset(slot.left.dp, y.dp).width(slot.width.dp)
                .then(if (deck != null) Modifier.heightIn(min = need.dp) else Modifier.height((slot.height + grow).dp))
                .then(
                    if (watching) Modifier
                    else Modifier.cursorPointer(caption = if (aimed(duels, s, seat)) "Attack directly" else "Change LP")
                        .muClickable {
                            // An attack waiting (1.0.86): their life points take it directly.
                            if (aimed(duels, s, seat)) duels.attack(null)
                            else { duels.attacking = null; duels.lpPad = if (duels.lpPad == seat) null else seat }
                        },
                ),
            verticalArrangement = if (top || deck != null) Arrangement.Top else Arrangement.Bottom,
        ) {
            val name = DuelWords.seatName(s, seat)
            // Two lines when it must and there is room (the design review, finding 2): "Opus 5.5" is never cut to "Opus…".
            val head: @Composable () -> Unit = {
                if (deck == null) Label(name, Modifier.unbounded(), quiet = !turn, maxLines = if (mark == null && grow == 0f) 2 else 1)
                else {
                    val room = (l.log?.left ?: l.width) - slot.left - DECK_EDGE
                    Label(deck, Modifier.unbounded().widthIn(max = room.coerceAtLeast(slot.width).dp), quiet = !turn, maxLines = DECK_LINES)
                }
            }
            val foot: @Composable () -> Unit = { if (mark != null) Label(mark, Modifier.unbounded(), quiet = true) }
            if (top) head()
            Title("${st.lp}", Modifier.unbounded())
            if (top) foot() else { foot(); head() }
        }
    }
    // A short column folds the turn into the phase now (1.0.86).
    if (l.phasesCompact) return
    val t = l.turn
    Box(
        Modifier.zIndex(30f).offset(t.left.dp, t.top.dp).size(t.width.dp, t.height.dp),
        contentAlignment = Alignment.CenterStart,
    ) { Label("Turn ${s.turn}", Modifier.unbounded()) }
}

/** Three lines of the score's block: a Label, the life points in Title and a Label; two without the mark. */
private const val SCORE_LINES = 60f
private const val SCORE_TWO = 44f

/** A deck's name under the life points of a table for one: at most so many lines, and so far from what is beside it. */
private const val DECK_LINES = 3
private const val DECK_EDGE = 8f

/** Words that may stand a little past the column's edge rather than be cut ("Standby" in a 52 dp column). */
private fun Modifier.unbounded(): Modifier = wrapContentWidth(Alignment.Start, unbounded = true)

/**
 * The phases in the score column, in words (07-duel): the phase now in Medium, the ones behind it quiet, the ones ahead in
 * ink, any of them a press away, End turn last. Where the column is short (1.0.86, a phone lying down gave each phase about
 * 12 dp), it holds the phase now with the turn — its name opens every phase as a menu — Next and the phase it goes to, and
 * End turn, each at least a finger's height ([DuelLayout.phaseBoxes]).
 */
@Composable
fun PhaseStrip(h: TableHost, duels: Duels, s: DuelState, l: DuelLayout) {
    // Watching Ai vs Ai or a room, the phases are the players' (the design review, finding 1): quiet, no pointer, no press.
    val watching = duels.looksOn
    fun Modifier.acts(caption: String, onClick: () -> Unit): Modifier = if (watching) this else cursorPointer(caption = caption).muClickable(onClick = onClick)
    var menuAt by remember { mutableStateOf(Offset.Zero) }
    val (boxes, lines) = phaseBoxes(l)
    phaseLetters(l, boxes, lines, listOf(actionWords(s.phase.label, opens = !watching), if (s.solo) "Next turn" else "End turn")) { boxes.forEach { b ->
        val slot = b.slot
        val place = Modifier.zIndex(30f).offset(slot.left.dp, slot.top.dp).size(slot.width.dp, slot.height.dp)
        when (b.kind) {
            PhaseBox.Kind.PHASE -> {
                val p = b.phase ?: DuelPhase.DRAW
                val on = s.phase == p
                Box(place.acts(p.label) { if (!on) duels.goPhase(p) }, contentAlignment = Alignment.CenterStart) {
                    Words(p.label, Modifier.unbounded(), medium = on, quiet = watching || (!on && p < s.phase), maxLines = 1)
                }
            }
            PhaseBox.Kind.NOW -> Column(
                place.onGloballyPositioned { menuAt = it.boundsInWindow().topLeft }
                    .acts("${s.phase.label} Phase · every phase") { h.menu(MenuSpec(menuAt, phaseMenu(duels, s))) },
                verticalArrangement = Arrangement.Center,
            ) {
                if (lines > 1) Label("Turn ${s.turn}", Modifier.unbounded(), quiet = true)
                Words(actionWords(s.phase.label, opens = !watching), Modifier.unbounded(), medium = true, quiet = watching, maxLines = 1)
            }
            PhaseBox.Kind.NEXT -> {
                // In the End Phase the next thing is the other player's turn.
                val ends = s.phase == DuelPhase.END
                val next = s.phase.next()
                Column(
                    place.acts(if (ends) "End turn" else "Next phase: ${next.label}") { if (ends) duels.goPhase(null, end = true) else duels.goPhase(next) },
                    verticalArrangement = Arrangement.Center,
                ) {
                    Label(if (ends) "End" else "Next", Modifier.unbounded(), quiet = true)
                    Words(if (ends) "turn" else next.label, Modifier.unbounded(), quiet = watching, maxLines = 1)
                }
            }
            PhaseBox.Kind.END -> Box(place.acts("End turn") { duels.goPhase(null, end = true) }, contentAlignment = Alignment.CenterStart) {
                Words(if (s.solo) "Next turn" else "End turn", Modifier.unbounded(), quiet = watching, maxLines = 1)
            }
        }
    } }
}

/**
 * The boxes of the phases, and how many lines the phase now has. A short column whose three boxes are lower than a press may be
 * (a phone lying down), or whose letters are larger, gives each what its words ask at their own size and shares the rest; where that
 * is more than there is, the phase next is left out, which the phase now's menu has, and then the turn over the phase (B1257).
 */
@Composable
private fun phaseBoxes(l: DuelLayout): Pair<List<PhaseBox>, Int> {
    val own = l.phaseBoxes()
    val larger = LocalPhone.current && LocalDensity.current.fontScale > 1f
    if (!l.phasesCompact || !larger && own.all { it.slot.height >= DuelLayouter.PHASE_MIN }) return own to 2
    val space = DuelLayouter.PHASE_SPACING
    val room = l.phases.bottom - l.turn.top
    val (now, next, end) = Triple(PhaseBox.Kind.NOW, PhaseBox.Kind.NEXT, PhaseBox.Kind.END)
    val all = listOf(listOf(now to TWO_LINES, next to TWO_LINES, end to ONE_LINE), listOf(now to TWO_LINES, end to ONE_LINE), listOf(now to ONE_LINE, end to ONE_LINE))
    fun spare(boxes: List<Pair<PhaseBox.Kind, Float>>) = room - boxes.fold(0f) { sum, b -> sum + b.second } - space * (boxes.size - 1)
    val boxes = all.firstOrNull { spare(it) >= 0f } ?: all.last()
    val more = spare(boxes) / boxes.size
    var top = l.turn.top
    return boxes.map { (kind, tall) ->
        PhaseBox(kind, Slot(l.phases.left, top, l.phases.width, tall + more)).also { top += tall + more + space }
    } to if (boxes[0].second < TWO_LINES) 1 else 2
}

/** What a Label over a line of Text takes at their own size, and a line of Text alone. */
private const val TWO_LINES = 36f
private const val ONE_LINE = 20f

/** [content] with larger letters no larger than a short column's boxes hold, since it cannot grow and End turn has to be read. */
@Composable
private fun phaseLetters(l: DuelLayout, boxes: List<PhaseBox>, lines: Int, words: List<String>, content: @Composable () -> Unit) {
    val asked = LocalDensity.current.fontScale
    if (!l.phasesCompact || asked <= 1f) return content()
    val high = boxes.minOf { it.slot.height / if (it.kind == PhaseBox.Kind.END || lines == 1) ONE_LINE else TWO_LINES }
    val medium = NuType.textMedium(LocalNuFonts.current)
    val room = (l.log?.left ?: l.width) - l.phases.left - DECK_EDGE / 2
    val wide = asked * room / words.maxOf { NuType.widthOf(it, medium).value }
    WithLetters(minOf(asked, high, wide).coerceAtLeast(1f), content)
}

/** Every phase, and End turn, from the phase now's name on a short column (a menu in the window's own layer). */
private fun phaseMenu(duels: Duels, s: DuelState): List<MenuEntry> =
    DuelPhase.entries.map { p ->
        MenuEntry(
            "${p.label} Phase",
            hint = if (p == s.phase) "now" else PHASE_SHORT.getValue(p),
            enabled = p != s.phase,
            reason = if (p == s.phase) "The phase now" else null,
        ) { duels.goPhase(p) }
    } + MenuEntry("End turn", separatorBefore = true) { duels.goPhase(null, end = true) }

/** Whether a click on [seat]'s life points would declare the waiting attack directly (1.0.86). */
private fun aimed(duels: Duels, s: DuelState, seat: Int): Boolean {
    val a = duels.attacking ?: return false
    val by = duels.seatFor(a)
    return seat != by && DuelVerbs.canAttack(s, by, a)
}

/**
 * The band over the near hand while an attack waits for what it attacks (1.0.86): which monster, what to
 * click, and a way out for a finger (Esc, Back or a right-click elsewhere).
 */
@Composable
fun AttackBand(duels: Duels, s: DuelState, l: DuelLayout, attacker: Int) {
    val hand = l.pile(l.bottom, PileKind.HAND) ?: l.field
    val name = duels.nameShown(s, attacker) ?: return
    Row(
        // Over the near hand on the ground held for it, with no edge (NEUE-UI §6.9): the words, then the way out.
        Modifier.zIndex(BAND_Z).offset(l.field.left.dp, hand.top.dp).width(l.field.width.dp)
            .holdOver().padding(start = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // A finger taps, and has no Esc to be told of (2026-10, the red team); its Cancel is a line's height.
        val touch = LocalTouchFirst.current
        Words(
            if (touch) "Attacking with $name: tap a monster, or their life points for a direct attack"
            else "Attacking with $name: click a monster, or their life points for a direct attack",
            Modifier.weight(1f), maxLines = 2,
        )
        if (!touch) Keys("Esc")
        Action("Cancel", { duels.attacking = null }, caption = "Stop attacking")
    }
}

/**
 * The battle chip (1.0.86): after an attack is declared, what the printed numbers say battle comes to —
 * "Apply 700 to Rival", "Destroy Spark" — as one press that commits the life points and the moves to the
 * GY as one group. A suggestion only: it goes on the next move that changes the table, or by its ✕.
 */
@Composable
fun BattleChip(h: TableHost, duels: Duels, game: DuelGame, l: DuelLayout) {
    val outcome = remember(game.cursor, game.entries.size, game.state) { DuelBattle.pending(game, duels.catalog) } ?: return
    if (duels.battleLetGo === game) return
    val s = game.state
    val words = DuelBattle.words(s, outcome, duels.catalog)
    // Beside the life points it changes, in the column's middle when it changes none.
    val anchor = outcome.damaged?.let { l.score[it] } ?: l.turn
    val nearSeat = outcome.damaged == l.bottom
    val density = androidx.compose.ui.platform.LocalDensity.current
    androidx.compose.ui.layout.Layout(
        content = {
            // Held on the ground with no edge, beside the life points it changes: the outcome's words are the press, in
            // Medium (the one to press); × lets it go.
            Row(Modifier.width(BATTLE_CHIP_W.dp).holdOver(), verticalAlignment = Alignment.Top) {
                Column(
                    Modifier.weight(1f)
                        .cursorPointer(caption = "Apply battle")
                        .muClickable { duels.act(DuelBattle.actions(s, outcome), duels.bottom) }
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                ) {
                    words.forEach { Words(it, medium = true, maxLines = 2) }
                }
                Glyph("×", { duels.battleLetGo = game }, label = "Not this time")
            }
        },
        modifier = Modifier.zIndex(DuelFrames.Z_STRIP + 3f),
    ) { measurables, constraints ->
        val p = measurables.first().measure(androidx.compose.ui.unit.Constraints())
        val px = density.density
        val gap = l.gap * px
        val w = p.width.toFloat()
        val hgt = p.height.toFloat()
        // Left of the score column, level with the seat's block: its top for the far seat, its bottom for the near.
        val x = (anchor.left * px - gap - w).coerceAtLeast(0f)
        val y = if (nearSeat) anchor.bottom * px - hgt else anchor.top * px
        layout(constraints.maxWidth, constraints.maxHeight) {
            p.place(x.toInt(), y.coerceIn(0f, (l.height * px - hgt).coerceAtLeast(0f)).toInt())
        }
    }
}

private const val BATTLE_CHIP_W = 176

/**
 * The chain written down: its links, newest at the bottom, each with where its card is now ("Fuwalo ·
 * GY") — named only for the eyes the table is drawn through, so a face-down link stays "A set card".
 * A click resolves the newest (a Normal Spell or Trap to the GY with it); a right-click clears it.
 */
@Composable
fun ChainWell(s: DuelState, l: DuelLayout, duels: Duels, viewers: Set<Int>) {
    val slot = l[DuelSpot.Chain] ?: return
    Column(
        // In the table's own layer, under an open pile and every window (1.1.9): at 20 its words showed through them.
        Modifier.zIndex(DuelFrames.Z_CHAIN).offset(slot.left.dp, slot.top.dp).size(slot.width.dp, slot.height.dp)
            // The table's one arbiter takes the press; this says what it will do (1.0.86).
            .then(if (s.chain.isEmpty()) Modifier else Modifier.cursorPointer(caption = "Resolve · right-click clears"))
            .padding(4.dp),
    ) {
        // The chain's well in the Neue type (NEUE-UI §12): its name in Label, each link's number and card in Text.
        Label("Chain", quiet = s.chain.isEmpty())
        // The link the keys stand on (1.0.90): in Medium, as a menu's chosen entry is.
        val focused = (duels.focus as? DuelFocus.Slot.Link)?.takeIf { duels.byKeys }?.index ?: duels.chainMenu
        val shown = s.chain.takeLast(6)
        shown.forEachIndexed { i, link ->
            val n = s.chain.size - minOf(6, s.chain.size) + i + 1
            val on = focused == n - 1
            val card = link.uid?.let { s.cards[it] }
            val sees = card != null && viewers.any { v -> DuelSight.sees(s, card.uid, v) }
            val where = link.uid?.let { s.placeOf(it) }?.let { p ->
                when (p) {
                    is Place.Pile -> p.kind.label
                    is Place.Zone -> DuelWords.zoneName(p).removePrefix("the ")
                    else -> null
                }
            }
            val name = when {
                card == null -> link.note.ifBlank { "Effect" }
                sees -> duels.catalog.nameOf(card)
                else -> "A set card"
            }
            // A link or two have room for their names on two lines; a longer chain, one each.
            Words("$n  $name" + (where?.let { " · $it" } ?: "") + if (link.negated) " · negated" else "", medium = on, maxLines = if (shown.size == 1 && slot.height >= CHAIN_ROOMY) 2 else 1)
        }
        // Its keys, while a chain stands (1.0.90).
        if (s.chain.isNotEmpty() && s.chain.size <= 2 && slot.height >= CHAIN_ROOMY) {
            DeskShortcuts.chordFor(DeskAction.DUEL_RESOLVE)?.let(DeskShortcuts::kbd)?.let { Keys("$it resolves") }
            DeskShortcuts.chordFor(DeskAction.DUEL_RESOLVE_ALL)?.let(DeskShortcuts::kbd)?.let { Keys("$it all") }
        }
    }
}

/** A chain well tall enough for a link's name on two lines and its keys under it. */
private const val CHAIN_ROOMY = 100f

/** The ground of an open pile, over the field, with its name, its rows when it scrolls, and a way to close it. */
@Composable
fun StripGround(duels: Duels, s: DuelState, l: DuelLayout, seat: Int, kind: PileKind) {
    val n = s.seats[seat].pile(kind).size
    val grid = DuelFrames.stripGrid(n, l)
    val ground = stripGround(s, l, seat to kind)
    val touch = LocalTouchFirst.current
    // The pile's cards stand on the ground held for them over the field, with no edge (NEUE-UI §6.9).
    Box(
        Modifier.zIndex(DuelFrames.Z_STRIP - 0.5f)
            .offset(ground.left.dp, ground.top.dp)
            .size(ground.width.dp, ground.height.dp)
            .hold(),
    ) {
        if (!touch) {
            Row(
                Modifier.fillMaxWidth().height(DuelFrames.STRIP_HEAD.dp).padding(start = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) { StripHead(duels, s, seat, kind, n, grid) }
        }
    }
    if (touch) {
        // A finger's head is a line's height (2026-10, the red team: 22 dp arrows and ✕): it stands up out of the ground's
        // top where the table has room, else over its first row's top edge, and keeps its presses from the table under it.
        val extra = TouchMetrics.ICON - DuelFrames.STRIP_HEAD
        val top = (ground.top - extra).coerceAtLeast(0f)
        Row(
            Modifier.zIndex(DuelFrames.Z_STRIP + 0.5f)
                .offset(ground.left.dp, top.dp)
                .width(ground.width.dp).heightIn(min = TouchMetrics.ICON.dp)
                .hold().keepsPresses().padding(start = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) { StripHead(duels, s, seat, kind, n, grid) }
    }
}

/**
 * An open pile's head: its name in Label, its rows when it scrolls, Shuffle and close on a Deck, and ×. The glyphs are a line
 * square (a finger's line on a tablet) and are measured first, so the words give way and × is never squeezed out (2026-10,
 * the red team).
 */
@Composable
private fun RowScope.StripHead(duels: Duels, s: DuelState, seat: Int, kind: PileKind, n: Int, grid: DuelFrames.StripGrid) {
    Label("${DuelWords.seatName(s, seat)} · ${kind.label} · $n", Modifier.weight(1f))
    if (grid.scrolls) {
        val first = duels.stripRow.coerceIn(0, grid.rows - grid.visibleRows)
        Label("Rows ${first + 1} to ${first + grid.visibleRows} of ${grid.rows}", Modifier.weight(1f, fill = false), quiet = true)
        Glyph("↑", { duels.stripRow = (first - 1).coerceAtLeast(0) }, label = "Earlier rows", enabled = first > 0, reason = "The first rows")
        Glyph("↓", { duels.stripRow = (first + 1).coerceAtMost(grid.rows - grid.visibleRows) }, label = "Later rows", enabled = first < grid.rows - grid.visibleRows, reason = "The last rows")
    }
    if (kind == PileKind.DECK) {
        Action("Shuffle and close", { duels.act(DuelAction.Shuffle(seat, PileKind.DECK), seat); duels.strip = null }, Modifier.weight(1f, fill = false))
    }
    Glyph("×", { duels.closeStrip() }, label = "Close")
}

/** A deck looked through and closed: "Shuffle" stands on it for a few seconds, as a player shuffles after a search. */
@Composable
fun ShuffleOffer(duels: Duels, s: DuelState, l: DuelLayout) {
    val (seat, until) = duels.offerShuffle ?: return
    LaunchedEffect(until) {
        kotlinx.coroutines.delay((until - Duels.now()).coerceAtLeast(0))
        if (duels.offerShuffle?.second == until) duels.offerShuffle = null
    }
    val slot = l.pile(seat, PileKind.DECK) ?: return
    // On the Deck's foot, on the ground held for it: the verb a player says after a search.
    Box(
        Modifier.zIndex(45f).offset(slot.left.dp, (slot.bottom - 26f).dp).width(slot.width.dp).heightIn(min = 26.dp).holdOver(),
        contentAlignment = Alignment.Center,
    ) {
        Action("Shuffle", { duels.act(DuelAction.Shuffle(seat, PileKind.DECK), seat); duels.offerShuffle = null }, caption = "Shuffle the Deck")
    }
}

/**
 * The verbs the strip offers for [uid] (1.0.78), and whether the person plays the card or only points at it:
 * the obvious verb first, then the rest; Target first for a card that is not theirs. The strip's last
 * item, after [verbs], is Point at it. One list for the pointer's strip and the keyboard's menu (1.0.87).
 */
data class VerbMenu(val uid: Int, val verbs: List<DuelVerb>, val mine: Boolean) {
    /** The verbs and Point at it. */
    val size: Int get() = verbs.size + 1
}

fun verbMenu(duels: Duels, s: DuelState, uid: Int, playsBoth: Boolean): VerbMenu? {
    // Whoever watches a room has no moves there (B1145).
    if (uid !in s.cards || duels.network.watching) return null
    val actor = duels.seatFor(uid)
    val inStrip = duels.strip?.let { (seat, kind) -> s.placeOf(uid).let { it is Place.Pile && it.seat == seat && it.kind == kind } } == true
    // Another seat's open pile is for pointing at, unless the person plays both seats (1.0.86).
    val mine = s.solo || actor == duels.bottom || (inStrip && DuelSeats.stripPlays(s, actor, duels.bottom, playsBoth))
    // Shortcut (Phase D §5½) is offered on a card with a written effect, after its default, from the one list.
    val offered = DuelVerbs.offeredTo(s, actor, uid, duels.catalog, duels.shortcuts(), duels.shows(uid), duels.ownDeck(uid))
    val verbs = if (mine) offered else listOf(DuelVerb.TARGET) + offered.filter { it != DuelVerb.TARGET }
    return if (verbs.isEmpty()) null else VerbMenu(uid, verbs, mine)
}

/** The menu's [i]-th item done: a verb, or (past the verbs) Point at it. The strip goes away. */
fun runVerbItem(duels: Duels, menu: VerbMenu, i: Int) {
    duels.verbStrip = false
    val v = menu.verbs.getOrNull(i)
    when {
        v == null -> duels.act(DuelAction.Ping(duels.bottom, DuelAction.PING_LOOK, uid = menu.uid))
        v == DuelVerb.TARGET && !menu.mine -> duels.verb(menu.uid, v, seat = duels.bottom)
        else -> duels.verb(menu.uid, v)
    }
    // A verb chosen from the strip ends a finger's select mode, whatever it did (2026-10, the red team): Point at it and an
    // armed attack never reach the move that would.
    if (duels.selecting) duels.clearSelection()
}

/**
 * What the selected card can do, standing beside it on the table (1.0.78, kai's pick of three): the
 * obvious verb first, in ink, every one with its key. Right of the card where there is room, else left;
 * above a card in the hand, or below it, and never over it. Esc, a click on the table, or a verb run puts it away. Opened by Enter on the
 * focus (1.0.87), it is a menu: the verb in ink is the one ↑/↓ have chosen and Enter does.
 */
@Composable
fun VerbStrip(duels: Duels, s: DuelState, l: DuelLayout, frames: List<CardFrame>, playsBoth: Boolean) {
    val uid = duels.inspected?.takeIf { it in s.cards } ?: return
    val f = frames.firstOrNull { it.uid == uid && it.shown } ?: return
    val menu = verbMenu(duels, s, uid, playsBoth)
    val touch = LocalTouchFirst.current
    val reads = touch && l.drawers && (menu != null || duels.network.watching)
    if (menu == null && !reads) return
    val cursor = menu?.let { duels.verbCursor?.coerceIn(0, it.size - 1) }
    val turned = f.rotation % 180f != 0f
    val vw = if (turned) f.h else f.w
    val vh = if (turned) f.w else f.h
    val anchor = com.kaiharimoto.mastertool.core.layout.Slot(f.centerX - vw / 2f, f.centerY - vh / 2f, vw, vh)
    val inHand = s.placeOf(uid).let { it is Place.Pile && it.kind == PileKind.HAND }
    val density = androidx.compose.ui.platform.LocalDensity.current
    // Another card's menu begins at its top, whatever this one was scrolled to (B239).
    val scroll = remember(uid) { ScrollState(0) }
    androidx.compose.ui.layout.Layout(
        content = {
            Column(
                // Scrolls where the table is short of its height (2026-10, the red team: a field card's dozen verbs ran off a
                // phone lying down); the measure below caps it at the table's height. A menu (05-menu): on the ground held
                // for it with no edge, the chosen verb in Medium, each with its key in Label quiet.
                Modifier.width(VERB_STRIP_W.dp).holdOver().verticalScroll(scroll).padding(vertical = 4.dp),
            ) {
                // Upright on a phone the inspector is a drawer, and a finger had no way to it from the card (2026-10, the
                // red team): Read it opens it, as Table ▾ › The card does.
                if (reads) VerbChip("Read it", modifier = Modifier.fillMaxWidth()) {
                    duels.drawer = "card"
                    // Put away behind it: the drawer shut, the next tap would press one of its verbs (B1034).
                    duels.verbStrip = false
                }
                menu?.verbs?.forEachIndexed { i, v ->
                    val key = VERB_KEYS[v]?.let { DeskShortcuts.chordFor(it) }?.let(DeskShortcuts::kbd)
                    VerbChip(verbWords(v, s), key, strong = if (cursor == null) i == 0 else i == cursor, modifier = Modifier.fillMaxWidth()) { runVerbItem(duels, menu, i) }
                }
                // A finger has no Alt click: the row is its only way to point.
                if (menu != null) VerbChip("Point at it", if (touch) null else "Alt click", strong = cursor == menu.verbs.size, modifier = Modifier.fillMaxWidth()) { runVerbItem(duels, menu, menu.verbs.size) }
                if (cursor != null) Keys("↑ ↓ choose · Enter · Esc", Modifier.padding(horizontal = 8.dp))
            }
        },
        // Over everything the table draws — the score column, the phases, the arrows (kai, 1.0.88: the menu sat under the
        // phase buttons and the life points) — below only a card being carried and the drop's highlight.
        modifier = Modifier.zIndex(VERB_Z),
    ) { measurables, constraints ->
        val px = density.density
        // Beside its card and never over it, no taller than its room there: past that it scrolls (ShortcutWindow.menu).
        val menuOf = measurables.first()
        val wide = (VERB_STRIP_W * px).roundToInt()
        val slot = ShortcutWindow.menu(
            l.width * px, l.height * px, com.kaiharimoto.mastertool.core.layout.Slot(anchor.left * px, anchor.top * px, anchor.width * px, anchor.height * px),
            wide.toFloat(), menuOf.maxIntrinsicHeight(wide).toFloat(), inHand, px,
        )
        val p = menuOf.measure(androidx.compose.ui.unit.Constraints(maxHeight = slot.height.toInt()))
        layout(constraints.maxWidth, constraints.maxHeight) { p.place(slot.left.toInt(), slot.top.toInt()) }
    }
}

/** The verb strip's width: the longest verb and its key. */
private const val VERB_STRIP_W = 168

/**
 * Where the life-point pad stands: beside the score it changes, level with its top for the far seat, its bottom for the
 * near. Shared with the table's arbiter, which closes the pad on a press outside it (1.0.94, kai: "it doesn't close when I
 * click out of it like the other windows"). [letters] is how many times their size words are: a third larger, the changes
 * have the room they ask for, and a line more where the table is too narrow for it (B238).
 */
fun lpPadSlot(l: DuelLayout, seat: Int, touch: Boolean = false, letters: Float = 1f): com.kaiharimoto.mastertool.core.layout.Slot {
    val anchor = l.score[seat] ?: l.turn
    // Your own seat's pad has a row more: Concede (kai, after 1.1.49). A finger's pad is taller, for its ✕ and chips.
    val base = if (touch) LP_PAD_H_TOUCH else LP_PAD_H
    val asks = LP_PAD_W * letters.coerceAtLeast(1f)
    val wide = asks.coerceAtMost(l.width.coerceAtLeast(LP_PAD_W))
    val more = if (asks > wide) LP_PAD_LINE else 0f
    val height = (if (seat == l.bottom) base + LP_PAD_CONCEDE else base) + more
    val top = if (seat != l.bottom) anchor.top else anchor.bottom - height
    val left = (anchor.left - 8f - wide).coerceAtLeast(0f)
    return com.kaiharimoto.mastertool.core.layout.Slot(left, top, wide, height)
}

private const val LP_PAD_W = 340f
private const val LP_PAD_H = 92f
/** A finger's pad (2026-10, the red team): a line's × and changes a line high. */
private const val LP_PAD_H_TOUCH = 120f
private const val LP_PAD_CONCEDE = 40f
private const val LP_PAD_LINE = 36f

/** The life-point pad: type a change (−1000, +500, =4000, /2) or tap one. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun LpPad(duels: Duels, s: DuelState, l: DuelLayout, seat: Int) {
    val touch = LocalTouchFirst.current
    val keys = LocalHardwareKeyboard.current
    val focus = remember { FocusRequester() }
    var text by remember(seat) { mutableStateOf("") }
    fun apply(expr: String) {
        val who = if (seat == duels.bottom) "" else "opp "
        if (duels.run("lp $who$expr")) duels.lpPad = null
    }
    val at = lpPadSlot(l, seat, touch, LocalDensity.current.fontScale)
    Column(
        // Held on the ground beside the life points it changes, with no edge (NEUE-UI §6.9).
        Modifier.zIndex(70f).offset(at.left.dp, at.top.dp).width(at.width.dp).height(at.height.dp)
            .holdOver().keepsPresses().padding(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label("${DuelWords.seatName(s, seat)} · ${s.seats[seat].lp}")
            Field(text, { text = it }, Modifier.weight(1f), placeholder = "-1000", dense = true, focusRequester = focus, onSubmit = { apply(text) })
            Glyph("×", { duels.lpPad = null }, label = "Close")
        }
        // The usual changes, a press each: words on a line, as a choice's options are.
        FlowRow(Modifier.flushStart(), horizontalArrangement = Arrangement.SpaceBetween) {
            listOf("-1000", "-500", "-100", "+500", "+1000", "/2").forEach { chip ->
                Action(if (chip == "/2") "Half" else chip, { apply(chip) }, caption = if (chip == "/2") "Halve the life points" else "$chip LP")
            }
        }
        // Where the life points are, the way out of the duel: your own seat's.
        if (seat == l.bottom) ConcedeButton(duels)
    }
    // A finger's tap on its life points opens the chips, never the soft keyboard over the table (2026-10, the red team):
    // the field takes focus by itself only where a keyboard is attached.
    if (!touch || keys) RequestFocusOnce(focus, seat)
}

/** The verb strip's layer: above the score column (30), the arrows (50) and open piles, under a carried card (100). */
private const val VERB_Z = 85f

/** The bands over the near hand: over the coin and the die too, whose home at a desk reaches into them (B921). */
internal const val BAND_Z = DICE_Z + 1f
