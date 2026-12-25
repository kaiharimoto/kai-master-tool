package com.kaiharimoto.neue.duel

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Given
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ShortcutAsking
import com.kaiharimoto.mastertool.core.duel.ShortcutStep
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.Purpose
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.text.PositionGlyphs
import com.kaiharimoto.mastertool.core.duel.text.ShortcutWindow
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.layout.CardFrame
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.Slot
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.CountMark
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cards.PositionGlyph
import com.kaiharimoto.neue.cards.TokenFace
import com.kaiharimoto.neue.cards.selectedLine
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.RequestFocusOnce
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.softKeyboardVisible
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import kotlin.math.roundToInt

// ---- The Shortcut window (Phase D §5¾): the table's `Chooser`, drawn from the Decision alone ------------------------------
//
// Its arithmetic — the words, the groups, the chips, where it stands — is core's `ShortcutWindow`; its state is the
// `DuelShortcuts` part of `Duels`. This file only draws: the table marks (the dim holed for what is lit, rings, the picks'
// numbers, the zones' keys and glyphs) and the window itself (the frame every choice shares, and one of seven bodies).

/** Over the cards and the verb strip (85), the dim just under the window; below a carried card (100). */
private const val DIM_Z = 86f
private const val MARK_Z = 86.5f
private const val WINDOW_Z = 87f

/** What the question lights on the table, in table dp: its cards, zones and piles, and the card using the effect. */
private class Lit(
    val cards: List<Pair<Int, Slot>>,
    val zones: List<Pair<Place.Zone, Slot>>,
    val closed: List<Pair<String, Slot>>,
    val piles: List<Triple<Place.Pile, Slot, Int>>,
    val source: Slot?,
) {
    val all: List<Slot> get() = cards.map { it.second } + zones.map { it.second } + piles.map { it.second } + listOfNotNull(source)
}

private fun frameOf(frames: List<CardFrame>, uid: Int?): Slot? = uid?.let { u -> frames.firstOrNull { it.uid == u && it.shown }?.let(::seenBox) }

private fun litOf(s: DuelState, l: DuelLayout, frames: List<CardFrame>, step: ShortcutStep.Asking, source: Int?): Lit {
    val q = step.decision
    val cards = mutableListOf<Pair<Int, Slot>>()
    val zones = mutableListOf<Pair<Place.Zone, Slot>>()
    val closed = mutableListOf<Pair<String, Slot>>()
    val piles = mutableListOf<Triple<Place.Pile, Slot, Int>>()
    when (q) {
        is Decision.Cards -> {
            val byPile = HashMap<Place.Pile, Int>()
            q.among.forEach { u ->
                val f = frameOf(frames, u)
                val p = s.placeOf(u)
                if (f != null) cards += u to f
                else if (p is Place.Pile) p.copy(at = null).let { k -> byPile[k] = (byPile[k] ?: 0) + 1 }
            }
            // A pile holding candidates is lit with their count, open or shut: the source of a summon, a target's GY.
            q.among.mapNotNull { s.placeOf(it) as? Place.Pile }.filter { it.kind != PileKind.HAND }.map { it.copy(at = null) }.distinct()
                .forEach { p -> l.pile(p.seat, p.kind)?.let { piles += Triple(p, it, q.among.count { u -> (s.placeOf(u) as? Place.Pile)?.let { pp -> pp.seat == p.seat && pp.kind == p.kind } == true }) } }
        }
        is Decision.Zone -> {
            q.among.forEach { z -> l.zone(z)?.let { zones += z to it } }
            q.closed.forEach { (z, why) -> l.zone(z)?.let { closed += why to it } }
        }
        else -> {}
    }
    return Lit(cards, zones, closed, piles, frameOf(frames, source))
}

/** The card a question is for: the card using the effect, else the card being placed. */
private fun sourceOf(a: ShortcutAsking, q: Decision): Int? = when (q) {
    is Decision.Cards -> q.effect?.uid
    is Decision.Zone -> q.effect?.uid
    is Decision.Position -> q.effect?.uid
    is Decision.YesNo -> q.effect?.uid
    is Decision.Option -> q.effect?.uid
    is Decision.Declare -> q.effect?.uid
    is Decision.Order -> null
} ?: a.uid

/**
 * The Shortcut window and what it marks on the table, while a Shortcut asks (D.md §5¾). Drawn inside the table's box, in
 * its dp; the table's one arbiter takes every press on the table and hands it to the window's part.
 */
@Composable
fun ShortcutLayer(h: TableHost, duels: Duels, s: DuelState, l: DuelLayout, frames: List<CardFrame>, viewers: Set<Int>) {
    val part = duels.shortcutPart
    val step = part.question ?: return
    val a = part.asking ?: return
    val source = sourceOf(a, step.decision)
    val lit = remember(step, s, frames, l) { litOf(s, l, frames, step, source) }
    ShortcutMarks(duels, s, l, frames, step, a, lit)
    ShortcutPrompt(h, duels, s, l, frames, viewers, step, a, lit, source)
}

/** A card's name where the choosing seat may name it — one it sees, or its own Deck's as a search shows them — else where it is. */
private fun nameFor(duels: Duels, s: DuelState, uid: Int?, seat: Int): String {
    val c = uid?.let { s.cards[it] } ?: return "it"
    val p = s.placeOf(c.uid)
    val own = c.owner == seat && p is Place.Pile && (p.kind == PileKind.DECK || p.kind == PileKind.EXTRA)
    return if (DuelSight.sees(s, c.uid, seat) || own) duels.catalog.nameOf(c)
    else ShortcutWindow.coord(s, c.uid, seat, duels.shown?.header?.seed ?: 0L)?.let { "the card in $it" } ?: "a card"
}

// ---- the table's marks ----------------------------------------------------------------------------------------------

@Composable
private fun ShortcutMarks(duels: Duels, s: DuelState, l: DuelLayout, frames: List<CardFrame>, step: ShortcutStep.Asking, a: ShortcutAsking, lit: Lit) {
    val c = Nu.colors
    val part = duels.shortcutPart
    val q = step.decision
    val picks = part.picks
    val phone = LocalPhone.current
    val placed = a.placed(step.asked)
    val targetsFrom = lit.source
    // The dim, the rings and the arrows are play marks, drawn by the table's own file (NEUE-UI §12).
    val focusedZone = if (q is Decision.Zone) lit.zones.getOrNull(part.cursor)?.second else null
    val arrows = if (q is Decision.Cards && q.purpose == Purpose.TARGET && targetsFrom != null) {
        picks.mapNotNull { i -> lit.cards.firstOrNull { it.first == q.among.getOrNull(i) }?.second }.map { targetsFrom to it }
    } else emptyList()
    val placedSlots = placed.mapNotNull { l.zone(it.zone) }
    Canvas(Modifier.fillMaxSize().zIndex(DIM_Z)) {
        shortcutMarks(
            c.ink, c.veil, c.paper, c.quiet,
            all = lit.all, cards = lit.cards.map { it.second }, piles = lit.piles.map { it.second }, zones = lit.zones.map { it.second },
            closed = lit.closed.map { it.second }, source = lit.source, focused = focusedZone, arrows = arrows, placed = placedSlots,
        )
    }
    // The picks' numbers, on the cards as they lie.
    if (q is Decision.Cards) {
        val badges = picks.mapIndexedNotNull { k, i -> lit.cards.firstOrNull { it.first == q.among.getOrNull(i) }?.let { Triple(k, it.first, it.second) } }
        badges.forEach { (k, uid, b) ->
            key(uid) {
                CountMark("${k + 1}", Modifier.zIndex(MARK_Z).offset((b.left - 3).dp, (b.top - 3).dp))
            }
        }
        // What a lit card on the table answers to the pointer: its caption, never a click of its own (the arbiter's).
        lit.cards.forEach { (uid, b) ->
            key("cap", uid) {
                val coord = ShortcutWindow.coord(s, uid, a.seat, duels.shown?.header?.seed ?: 0L) ?: ""
                val verb = if (q.purpose == Purpose.TARGET) "Target" else "Pick"
                Box(Modifier.zIndex(MARK_Z).offset(b.left.dp, b.top.dp).size(b.width.dp, b.height.dp).cursorPointer(caption = "$verb · $coord", emphasis = true))
            }
        }
        // A pile holding candidates: its count, and a press opens it as a row (§5¾.4, §5¾.6).
        lit.piles.forEach { (p, b, n) ->
            key("pile", p.seat, p.kind) {
                val word = when (p.kind) {
                    PileKind.DECK -> "in Deck"
                    PileKind.GY -> "in GY"
                    PileKind.BANISHED -> "banished"
                    PileKind.EXTRA -> "in Extra"
                    PileKind.HAND -> "in hand"
                }
                val opens = p.kind == PileKind.GY || p.kind == PileKind.BANISHED
                Box(
                    Modifier.zIndex(MARK_Z).offset(b.left.dp, b.top.dp).size(b.width.dp, b.height.dp)
                        .then(if (opens) Modifier.cursorPointer(caption = "Open it as a row") else Modifier),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    // At the pile's head, clear of its own count at the foot.
                    Label("$n $word", Modifier.padding(top = 3.dp).holdOver().padding(horizontal = 4.dp))
                }
            }
        }
    }
    // The zones a card may go to: each with its key and the glyph of the position chosen; the focused one heavier.
    if (q is Decision.Zone) {
        val pos = part.position ?: q.positions.firstOrNull() ?: CardPosition.FACE_UP_ATK
        lit.zones.forEachIndexed { i, (z, b) ->
            key("zone", z.seat, z.kind, z.index) {
                val focused = i == part.cursor
                Box(
                    Modifier.zIndex(MARK_Z).offset(b.left.dp, b.top.dp).size(b.width.dp, b.height.dp)
                        .cursorPointer(caption = "Place · ${ShortcutWindow.zoneLabel(z, a.seat)} · ${PositionGlyphs.word(pos)}"),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        PositionGlyph(pos, if (phone) 20.dp else 30.dp)
                        Label(ShortcutWindow.zoneKey(z), Modifier.holdOver().padding(horizontal = 5.dp), quiet = !focused)
                    }
                }
            }
        }
        lit.closed.forEach { (why, b) ->
            key("closed", b.left, b.top) {
                Box(Modifier.zIndex(MARK_Z).offset(b.left.dp, b.top.dp).size(b.width.dp, b.height.dp).cursor(CursorMode.NO, reason = why))
            }
        }
    }
    // The cards placed so far in this use, named in their zones.
    placed.forEach { p ->
        val b = l.zone(p.zone)
        if (b != null) key("placed", p.zone.seat, p.zone.kind, p.zone.index) {
            Box(Modifier.zIndex(MARK_Z).offset(b.left.dp, b.top.dp).size(b.width.dp, b.height.dp).padding(3.dp), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    p.position?.let { PositionGlyph(it, 16.dp) }
                    Label(nameFor(duels, s, p.card, a.seat), Modifier.holdOver().padding(horizontal = 2.dp), maxLines = 2, align = TextAlign.Center)
                }
            }
        }
    }
}

// ---- the window ---------------------------------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ShortcutPrompt(
    h: TableHost, duels: Duels, s: DuelState, l: DuelLayout, frames: List<CardFrame>, viewers: Set<Int>,
    step: ShortcutStep.Asking, a: ShortcutAsking, lit: Lit, source: Int?,
) {
    val part = duels.shortcutPart
    val q = step.decision
    val body = ShortcutWindow.body(step)
    val phone = LocalPhone.current
    val px = LocalDensity.current.density
    val onTable = ShortcutWindow.onTable(q)
    // A phone lying down has no edge a sheet could stand on and leave the table seen: it stands in the card's column (B998),
    // and one is made where there is none.
    val aside = if (phone) l.inspector else null
    // There an answer is typed on the line of the way back. While the soft keyboard is up, which leaves little more than that
    // line, the question gives up its room to what was typed, and the whole width is the window's: the table is under the keys.
    val named = q is Decision.Declare && q.kind == DeclareKind.NAME
    val typedHere = aside != null && (named || (part.typed != null && body != ShortcutWindow.Body.DECLARE))
    val raised = typedHere && softKeyboardVisible()
    val width = when {
        raised -> l.width
        aside != null -> aside.width
        phone -> l.width
        body == ShortcutWindow.Body.WHICH -> minOf(340f, l.width - 8f)
        else -> l.field.width.coerceAtMost(l.width)
    }
    val sourceSlot = lit.source
    val inHand = source?.let { s.placeOf(it) }.let { it is Place.Pile && it.kind == PileKind.HAND }
    androidx.compose.ui.layout.Layout(
        content = {
            // On the ground held for it over the dimmed table, with no edge (NEUE-UI §6.9): the head, the body, the foot.
            Column(
                Modifier.width(width.dp).then(if (raised) Modifier.fillMaxHeight() else Modifier).holdOver().padding(horizontal = 12.dp, vertical = if (aside != null) 4.dp else 10.dp),
                verticalArrangement = Arrangement.spacedBy(if (aside != null) 4.dp else 8.dp),
            ) {
                val asks: @Composable () -> Unit = {
                    Head(h, duels, s, step, a, source, small = aside != null)
                    when (body) {
                        ShortcutWindow.Body.WHICH -> WhichBody(duels, a)
                        ShortcutWindow.Body.OPTION -> OptionBody(duels, q as Decision.Option)
                        ShortcutWindow.Body.YES_NO -> YesNoBody(duels, q as Decision.YesNo)
                        ShortcutWindow.Body.PICK -> PickBody(h, duels, s, q as Decision.Cards, a, phone)
                        ShortcutWindow.Body.PLACE -> PlaceBody(h, duels, s, q as Decision.Zone, step, a, phone, small = aside != null)
                        ShortcutWindow.Body.POSITION -> PositionBody(duels, q as Decision.Position, small = aside != null)
                        ShortcutWindow.Body.ORDER -> OrderBody(duels, q as Decision.Order)
                        ShortcutWindow.Body.DECLARE -> if (!typedHere) DeclareBody(h, duels, q as Decision.Declare)
                    }
                }
                if (typedHere) {
                    val half = (((aside?.height ?: 0f) - 64f) / (if (named) 2 else 1)).coerceAtLeast(0f)
                    if (!raised) key(step.asked.size, body) {
                        Column(Modifier.heightIn(max = half.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) { asks() }
                    }
                    AnswerLine(h, duels, s, step, a, body)
                    if (named) Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) { DeclareRows(duels, q as Decision.Declare, declareRows(h, duels, q), told = !raised) }
                } else {
                    // On a phone the buttons are always in sight: whatever the letters are, the question scrolls with what it asks.
                    if (!phone) asks()
                    else key(step.asked.size, body) {
                        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(if (aside != null) 4.dp else 8.dp)) { asks() }
                    }
                    Foot(duels, s, step, a, body, phone, small = aside != null)
                }
            }
        },
        // Over the soft keyboard, which stands on the window's edge as the table does (B1060).
        modifier = Modifier.zIndex(WINDOW_Z).imePadding(),
    ) { measurables, constraints ->
        val room = constraints.maxHeight / px
        val most = if (raised) room else minOf(aside?.height ?: l.height, room - (aside?.top ?: 0f)).coerceAtLeast(0f)
        val p = measurables.first().measure(androidx.compose.ui.unit.Constraints(maxHeight = (most * px).roundToInt()))
        val hDp = p.height / px
        val slot = if (raised) Slot(0f, 0f, width, hDp) else if (aside != null) aside else if (body == ShortcutWindow.Body.WHICH && sourceSlot != null && !phone) ShortcutWindow.beside(l, sourceSlot, width, hDp, inHand)
        else ShortcutWindow.place(l, lit.all, hDp, onTable, phone).slot.let { it.copy(top = minOf(it.top, room - hDp).coerceAtLeast(0f)) }
        // The window's own presses are its own: the table's arbiter leaves a press here to the chips.
        part.windowAt = Slot(slot.left, slot.top, p.width / px, hDp)
        layout(constraints.maxWidth, constraints.maxHeight) { p.place((slot.left * px).roundToInt(), (slot.top * px).roundToInt()) }
    }
}

/** The frame's head (§5¾.2): the card, who and which, the sentence; the step, its crumbs and the count. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Head(h: TableHost, duels: Duels, s: DuelState, step: ShortcutStep.Asking, a: ShortcutAsking, source: Int?, small: Boolean = false) {
    val q = step.decision
    val part = duels.shortcutPart
    val inst = source?.let { s.cards[it] }
    val name = inst?.let { duels.catalog.nameOf(it) }
    val label = when (q) {
        is Decision.Cards -> q.effect?.label
        is Decision.Zone -> q.effect?.label
        is Decision.Position -> q.effect?.label
        is Decision.YesNo -> q.effect?.label
        is Decision.Option -> q.effect?.label
        is Decision.Declare -> q.effect?.label
        is Decision.Order -> null
    }
    val effect = (a.ask as? com.kaiharimoto.mastertool.core.duel.text.ShortcutAsk.Use)?.effect
    val verified = inst != null && label != null && duels.shortcuts()?.let { sc ->
        (effect ?: sc.book.script(inst.code)?.effects?.firstOrNull { it.label == label }?.id)?.let { sc.isVerified(inst.code, it) }
    } == true
    if (small) {
        // In the card's column the question comes first, has the whole width and is never cut, whatever the letters are, and the
        // small words wrap under it. The card is ringed on the table, and that is enough.
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Words(ShortcutWindow.sentence(q, s, a.seat, duels.catalog), medium = true)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Label(ShortcutWindow.who(name, if (step.which) null else label))
                if (!verified) Label("Unverified", quiet = true)
                ShortcutWindow.step(q)?.let { Label(it, quiet = true) }
                ShortcutWindow.crumbs(step).forEach { cr -> Label(cr.word, quiet = cr.state != ShortcutWindow.Crumb.State.NOW) }
                if (q is Decision.Cards) Label(ShortcutWindow.count(q, part.picks.size))
            }
        }
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
        if (source != null) Thumb(h, duels, s, source, 30.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Label(ShortcutWindow.who(name, if (step.which) null else label), Modifier.weight(1f, fill = false))
                if (!verified) Label("Unverified", quiet = true)
            }
            Words(ShortcutWindow.sentence(q, s, a.seat, duels.catalog), medium = true, maxLines = 3)
        }
        Column(horizontalAlignment = Alignment.End) {
            ShortcutWindow.step(q)?.let { Label(it, quiet = true) }
            // The steps in words, the one now in ink, the others quiet (no boxes, no ticks: the family has no ✓).
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ShortcutWindow.crumbs(step).forEach { cr ->
                    Label(cr.word, quiet = cr.state != ShortcutWindow.Crumb.State.NOW)
                }
            }
            val count = when (q) {
                is Decision.Cards -> ShortcutWindow.count(q, part.picks.size)
                else -> ""
            }
            if (count.isNotEmpty()) Title(count)
        }
    }
}

/** What Enter answers, in words, and why it waits while it does. */
private fun entered(duels: Duels, s: DuelState, a: ShortcutAsking, q: Decision): Pair<String, String?> {
    val part = duels.shortcutPart
    return when (q) {
        is Decision.Cards -> ShortcutWindow.enter(q, part.picks.map { nameFor(duels, s, q.among.getOrNull(it), a.seat) }) to ShortcutWindow.waiting(q, part.picks.size)
        is Decision.Zone -> {
            val z = q.among.getOrNull(part.cursor)
            ShortcutWindow.enter(q, listOf(nameFor(duels, s, q.card, a.seat)), z?.let { ShortcutWindow.zoneLabel(it, a.seat) }, part.position) to null
        }
        is Decision.Position -> ShortcutWindow.enter(q, emptyList(), position = part.position) to null
        is Decision.Option -> ShortcutWindow.enter(q, listOfNotNull(q.among.getOrNull(part.cursor))) to null
        is Decision.YesNo -> "Yes" to null
        is Decision.Order -> ShortcutWindow.enter(q, emptyList()) to null
        is Decision.Declare -> "Declare" to "Choose a row"
    }
}

/** The way back and the field an answer is typed in, on one line, for a phone lying down: the soft keyboard leaves no more. */
@Composable
private fun AnswerLine(h: TableHost, duels: Duels, s: DuelState, step: ShortcutStep.Asking, a: ShortcutAsking, body: ShortcutWindow.Body) {
    val part = duels.shortcutPart
    val q = step.decision
    val back = ShortcutWindow.back(a, ShortcutWindow.lastWords(a, step.asked, s, a.seat, duels.catalog))
    part.hint?.let { Words(it) }
    Row(Modifier.fillMaxWidth().flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Action(back.substringBefore(":"), { part.back() }, caption = back)
        val focus = remember { FocusRequester() }
        // A name's field does not take the keys unasked: the keyboard would stand over a question nobody has read.
        if (q is Decision.Declare) DeclareField(duels, declareRows(h, duels, q), focus, Modifier.weight(1f))
        else {
            Field(part.typed.orEmpty(), { part.typed = it }, Modifier.weight(1f), placeholder = "gy1, om2, m3, yes, 2", dense = true, focusRequester = focus, onSubmit = { part.typedAnswer(part.typed ?: "") })
            RequestFocusOnce(focus, step)
            if (body != ShortcutWindow.Body.YES_NO) {
                val (enter, waits) = entered(duels, s, a, q)
                Action(enter, { part.confirm() }, Modifier.weight(1f, fill = false), primary = true, enabled = waits == null, reason = waits)
            }
        }
    }
}

/** The frame's foot (§5¾.2): Esc's words, Enter's chip — the answer said exactly — and this body's keys. */
@Composable
private fun Foot(duels: Duels, s: DuelState, step: ShortcutStep.Asking, a: ShortcutAsking, body: ShortcutWindow.Body, phone: Boolean, small: Boolean) {
    val part = duels.shortcutPart
    val q = step.decision
    val back = ShortcutWindow.back(a, ShortcutWindow.lastWords(a, step.asked, s, a.seat, duels.catalog))
    val (enter, waits) = entered(duels, s, a, q)
    part.hint?.let { Words(it) }
    // An answer typed (/, or any letter that is not a key here): a coordinate, a label, yes or no — the line's own words.
    val typed = part.typed
    if (typed != null && body != ShortcutWindow.Body.DECLARE) {
        val focus = remember { FocusRequester() }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Label("Type")
            Field(typed, { part.typed = it }, Modifier.weight(1f), placeholder = "gy1, om2, m3, yes, 2", dense = true, focusRequester = focus, onSubmit = { part.typedAnswer(part.typed ?: "") })
        }
        RequestFocusOnce(focus, step)
    }
    // Back, then the answer said exactly as the primary action, last on its line (NEUE-UI §6.2), its key beside it.
    // Where one line does not hold Back and the answer, the answer goes on the next (B238); the keys give way before that.
    // In the card's column of a phone lying down the height is the question's, so there it keeps to one.
    val answers = body != ShortcutWindow.Body.DECLARE && body != ShortcutWindow.Body.YES_NO
    // A phone keeps Back short (§5¾.11); its words are the cursor's.
    val short = if (phone) back.substringBefore(":") else back
    val f = LocalNuFonts.current
    val asks = NuType.widthOf(short, NuType.text(f)) + NuType.widthOf(if (answers) enter else "", NuType.textMedium(f)) + NuType.widthOf("Enter", NuType.label(f))
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (small || asks + 40.dp <= maxWidth) {
            Row(Modifier.fillMaxWidth().flushStart(), verticalAlignment = Alignment.CenterVertically) {
                Action(short, { part.back() }, caption = back)
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { if (!phone) Keys(ShortcutWindow.keys(body)) }
                if (answers) Answer(part, enter, waits)
            }
        } else {
            Column(Modifier.flushStart()) {
                Action(short, { part.back() }, caption = back)
                if (answers) Row(verticalAlignment = Alignment.CenterVertically) { Answer(part, enter, waits) }
            }
        }
    }
}

/** What Enter does, in words, and its key. */
@Composable
private fun Answer(part: DuelShortcuts, enter: String, waits: String?) {
    Action(enter, { part.confirm() }, primary = true, enabled = waits == null, reason = waits)
    Keys("Enter")
}

/** A card's face, small: its art where the pool has it, its name in a paper box where it does not, its back unseen. */
@Composable
private fun Thumb(h: TableHost, duels: Duels, s: DuelState, uid: Int, width: Dp, seat: Int = duels.bottom, modifier: Modifier = Modifier) {
    val inst = s.cards[uid] ?: return
    val p = s.placeOf(uid)
    val own = inst.owner == seat && p is Place.Pile && (p.kind == PileKind.DECK || p.kind == PileKind.EXTRA)
    val sees = DuelSight.sees(s, uid, seat) || own || (duels.eyes.viewers.isNotEmpty() && duels.eyes.viewers.any { DuelSight.sees(s, uid, it) })
    val card = if (sees && !(inst.token && inst.code == 0)) h.cards.byId(CardId(inst.code)) else null
    Box(modifier.size(width, width / CARD_RATIO)) {
        when {
            card != null -> NeueCard(card, Modifier.fillMaxSize(), foil = "off")
            sees -> TokenFace(duels.catalog.nameOf(inst), Modifier.fillMaxSize(), token = inst.token)
            else -> CardBack(Modifier.fillMaxSize())
        }
    }
}

// ---- the bodies ---------------------------------------------------------------------------------------------------

/**
 * Which Shortcut (§5¾.3): every one of the card's, numbered, as a menu's entries (05-menu): the keys' one with the small
 * triangle and in Medium; those the engine refuses now quiet, with their rule.
 */
@Composable
private fun WhichBody(duels: Duels, a: ShortcutAsking) {
    val part = duels.shortcutPart
    val uid = a.uid ?: return
    val opts = part.options(uid)
    val legal = opts.filter { it.legal }
    Column(Modifier.fillMaxWidth()) {
        opts.forEach { o ->
            val k = legal.indexOf(o)
            val on = o.legal && k == part.cursor
            Row(
                Modifier.fillMaxWidth()
                    .then(if (o.legal) Modifier.cursorPointer(caption = "Use ${o.label}").muClickable { part.cursor = k; part.answer(listOf(k)) }
                    else Modifier.cursor(CursorMode.NO, reason = o.why ?: "Not now"))
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.Top,
            ) {
                FocusMark(on, Modifier.padding(top = 5.dp))
                Box(Modifier.width(16.dp)) { Label(if (o.legal) "${k + 1}" else "", quiet = true) }
                Column(Modifier.weight(1f)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Words(o.label, medium = on, quiet = !o.legal, maxLines = 1)
                        if (!o.verified) Label("Unverified", quiet = true)
                    }
                    if (o.needs.isNotBlank()) Label(o.needs, quiet = true, maxLines = 2)
                    if (!o.legal) Words("${o.why ?: "Not now"} · by hand: Activate", quiet = true, maxLines = 2)
                }
            }
        }
    }
}

/** An option of the effect's own (§5¾.3): numbered entries, the keys' one with the triangle and in Medium. */
@Composable
private fun OptionBody(duels: Duels, q: Decision.Option) {
    val part = duels.shortcutPart
    Column(Modifier.fillMaxWidth()) {
        q.among.forEachIndexed { i, o ->
            val on = i == part.cursor
            Row(
                Modifier.fillMaxWidth().heightIn(min = NuGrid.line).cursorPointer(caption = o).muClickable { part.cursor = i; part.answer(listOf(i)) }
                    .padding(vertical = 2.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FocusMark(on)
                Box(Modifier.width(16.dp)) { Label("${i + 1}", quiet = true) }
                Words(o, medium = on, maxLines = 2)
            }
        }
    }
}

/** Yes or no (§5¾.3); a waiting trigger's is Use or Skip (§5¾.7): two actions, the yes last and primary, each with its key. */
@Composable
private fun YesNoBody(duels: Duels, q: Decision.YesNo) {
    val part = duels.shortcutPart
    val trigger = q.by != null
    Row(Modifier.fillMaxWidth().flushStart(), verticalAlignment = Alignment.CenterVertically) {
        Action(if (trigger) "Skip" else "No", { part.answer(listOf(0)) })
        Keys("N")
        Spacer(Modifier.width(16.dp))
        Action(if (trigger) "Use" else "Yes", { part.answer(listOf(1)) }, primary = true)
        Keys("Y")
    }
}

/** One candidate cell of the picking strip: the card, its pick number, its name and coordinate (§5¾.4). */
@Composable
private fun Cell(h: TableHost, duels: Duels, s: DuelState, q: Decision.Cards, indices: List<Int>, seat: Int, phone: Boolean) {
    val part = duels.shortcutPart
    val first = indices.first()
    val uid = q.among[first]
    val picked = indices.filter { it in part.picks }
    val n = picked.firstOrNull()?.let { part.picks.indexOf(it) + 1 }
    val still = FxEngine.stillLegal(q, part.picks)
    val offered = picked.isNotEmpty() || indices.any { it in still }
    val focus = part.cursor in indices
    val coord = ShortcutWindow.coord(s, uid, seat, duels.shown?.header?.seed ?: 0L) ?: ""
    val w = if (phone) 40.dp else 46.dp
    Column(
        // Wide enough for a name's longest word in Label ("Gatekeeper"), so a name breaks between words, never inside one.
        Modifier.width(w + CELL_ROOM.dp)
            .cursorPointer(caption = "${if (q.purpose == Purpose.TARGET) "Target" else "Pick"} · $coord", emphasis = true)
            .muClickable {
                // A hidden pile's copies are one cell: a click takes the next copy, or lets the last go.
                val next = indices.firstOrNull { it !in part.picks }
                if (next != null && (offered || q.max == 1)) part.togglePick(next) else picked.lastOrNull()?.let { part.togglePick(it) }
            },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        // A pick carries the selected line (NEUE-UI §12) and its number; the keys' cell has the focus triangle at its corner
        // (§6.6).
        Box(
            Modifier.padding(6.dp).selectedLine(n != null)
                .graphicsLayer { alpha = if (offered) 1f else 0.3f },
        ) {
            Thumb(h, duels, s, uid, w, seat)
            if (n != null) CountMark("$n", Modifier.align(Alignment.TopStart))
            if (indices.size > 1) CountMark("×${indices.size}", Modifier.align(Alignment.BottomEnd), outline = true)
            if (focus) FocusMark(true, Modifier.align(Alignment.TopStart).offset((-10).dp, 2.dp), onCard = true)
        }
        // On a phone the card's face names it; the cell keeps its coordinate.
        if (!phone) Label(nameFor(duels, s, uid, seat), quiet = !offered, maxLines = 2, align = TextAlign.Center)
        Label(coord, quiet = true)
    }
}

/** A pick cell's room beside its card: the card's padding and the name's longest word under it. */
private const val CELL_ROOM = 30

/** The picking strip (option B, §5¾.4): every candidate in one row, grouped by place in the effect's order. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PickBody(h: TableHost, duels: Duels, s: DuelState, q: Decision.Cards, a: ShortcutAsking, phone: Boolean) {
    val seat = q.by ?: a.seat
    val groups = remember(q, s) { ShortcutWindow.groups(q, s, seat) }
    // A search through a hidden pile is the chooser's to see: across a table, the other player sees only that it happens.
    val hidden = q.hidden && duels.eyes.viewers.isNotEmpty() && seat !in duels.eyes.viewers
    if (hidden) {
        Words("${duels.shown?.header?.seats?.getOrNull(seat)?.name ?: "They"} ${if (q.purpose == Purpose.TARGET) "are choosing" else "are searching"} · ${q.among.size} to choose from")
        return
    }
    val empty = groups.filter { it.indices.isEmpty() }
    if (phone && empty.isNotEmpty()) Words(empty.joinToString(" · ") { "${it.head} · ${it.none}" }, quiet = true, maxLines = 2)
    val content: @Composable () -> Unit = {
        groups.filter { it.indices.isNotEmpty() || !phone }.forEachIndexed { gi, gr ->
            key(gr.head) {
                // Each place a group of its own, apart by space where a rule stood (NEUE-UI §6.13); its head in Label.
                Column(Modifier.padding(start = if (gi == 0) 0.dp else 24.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Label(gr.head, quiet = gr.indices.isEmpty())
                        gr.coord?.let { Label(it, quiet = true) }
                        Label("${gr.indices.size}", quiet = true)
                    }
                    if (gr.indices.isEmpty()) Words(gr.none ?: "none", quiet = true, maxLines = 2)
                    else Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        // Identical copies in a hidden pile are one card, ×2 (§5¾.4); elsewhere each copy stands, so the copy is chosen.
                        val hiddenPile = (gr.place as? Place.Pile)?.kind.let { it == PileKind.DECK || it == PileKind.EXTRA }
                        val cells = if (hiddenPile) gr.indices.groupBy { s.cards[q.among[it]]?.code }.values.toList() else gr.indices.map { listOf(it) }
                        cells.forEach { idx -> key(idx.first()) { Cell(h, duels, s, q, idx, seat, phone) } }
                    }
                }
            }
        }
    }
    if (phone) Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) { content() }
    else FlowRow(Modifier.fillMaxWidth().heightIn(max = 300.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }
    // The picks as chips, each with ✕ to let it go (a target's are numbered, §5¾.6).
    val part = duels.shortcutPart
    if (part.picks.isNotEmpty() && q.purpose == Purpose.TARGET) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            part.picks.forEachIndexed { k, i ->
                val uid = q.among.getOrNull(i)
                // A pick in words, its press lets it go: the number, the name, where it is, and × that says so.
                Row(
                    Modifier.heightIn(min = NuGrid.line).cursorPointer(caption = "Let it go").muClickable { part.togglePick(i) }.padding(end = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    Label("${k + 1}")
                    Words(nameFor(duels, s, uid, seat), maxLines = 1)
                    Label(uid?.let { ShortcutWindow.coord(s, it, seat) } ?: "", quiet = true)
                    Words("×")
                }
            }
        }
    }
}

/**
 * The positions (§5¾.5, §5¾.9): a glyph and its word each, the chosen in Medium, one the rules forbid quiet with why — a
 * choice's options in words (NEUE-UI §6.5), no boxes.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PositionChips(duels: Duels, allowed: List<CardPosition>, link: Boolean, big: Boolean, small: Boolean = false) {
    val part = duels.shortcutPart
    val chips = ShortcutWindow.chips(allowed, link)
    val c = Nu.colors
    // In the card's column a third of the width is too little for a word: each is as wide as it is, and wraps.
    val share: RowScope.() -> Modifier = { if (big && !small) Modifier.weight(1f) else Modifier }
    val all: @Composable RowScope.() -> Unit = {
        chips.forEach { chip ->
            val on = chip.allowed && chip.position == part.position
            Row(
                share().heightIn(min = if (big) 44.dp else NuGrid.line)
                    .cursorPointer(caption = chip.word, showsWords = true, enabled = chip.allowed, reason = chip.why)
                    .muClickable(enabled = chip.allowed) { part.choosePosition(chip.position) }
                    .padding(horizontal = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, if (big && !small) Alignment.CenterHorizontally else Alignment.Start),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PositionGlyph(chip.position, if (big) 24.dp else 20.dp, if (chip.allowed) c.ink else c.quiet)
                Column {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Words(chip.word, medium = on, quiet = !chip.allowed, maxLines = 1)
                        Keys(chip.key)
                    }
                    chip.why?.let { Label(it, quiet = true) }
                }
            }
        }
    }
    if (small) FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) { all() }
    else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) { all() }
}

/**
 * The place step (§5¾.5): the queue of cards to place — placed with its zone, placing now inverted, next — and the
 * position chips. The zones themselves are lit on the table, each with its key.
 */
@Composable
private fun PlaceBody(h: TableHost, duels: Duels, s: DuelState, q: Decision.Zone, step: ShortcutStep.Asking, a: ShortcutAsking, phone: Boolean, small: Boolean = false) {
    // The cards picked for this summon, in the order they will be placed.
    val pickedIdx = step.asked.indexOfLast { it is Decision.Cards && it.purpose == Purpose.SUMMON }
    val queue = (step.asked.getOrNull(pickedIdx) as? Decision.Cards)?.let { d ->
        (a.given.getOrNull(pickedIdx) as? Given.Pick)?.answer?.mapNotNull { d.among.getOrNull(it) }
    }.orEmpty().ifEmpty { listOfNotNull(q.card) }
    val placed = a.placed(step.asked)
    // The head names the one placed now, and the zones the ones that are: beside a low table the queue is left out.
    if (!small && (queue.size > 1 || placed.isNotEmpty())) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            queue.forEachIndexed { i, uid ->
                val done = placed.firstOrNull { it.card == uid }
                val now = uid == q.card && done == null
                // The queue in words: the card placing now in ink and Medium, the others quiet.
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Thumb(h, duels, s, uid, 22.dp, a.seat)
                    Column {
                        Words(nameFor(duels, s, uid, a.seat), medium = now, quiet = !now, maxLines = 1)
                        when {
                            done != null -> Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                                Label("Placed · ${ShortcutWindow.zoneLabel(done.zone, a.seat)}", quiet = true)
                                done.position?.let { PositionGlyph(it, 12.dp, Nu.colors.quiet) }
                            }
                            now -> Label("Placing now")
                            else -> Label("Next", quiet = true)
                        }
                    }
                }
                if (i < queue.size - 1) Label("→", quiet = true)
            }
        }
    }
    val link = q.card?.let { s.cards[it] }?.let { duels.catalog.info(it.code)?.link } == true
    PositionChips(duels, q.positions, link, big = phone, small = small)
    Words(if (phone) "Tap a lit zone" else "Click a lit zone, or press its number: ${q.among.joinToString(" · ") { ShortcutWindow.zoneKey(it) }}", quiet = true, maxLines = 2)
}

/** A position asked alone (§5¾.3): the three chips, large. */
@Composable
private fun PositionBody(duels: Duels, q: Decision.Position, small: Boolean) {
    val s = duels.shown?.state
    val link = s?.cards?.get(q.card)?.let { duels.catalog.info(it.code)?.link } == true
    PositionChips(duels, q.among, link, big = true, small = small)
}

/** Several Shortcuts waiting (§5¾.7): their order on the chain, L1 first; ↑↓ choose, Alt ↑↓ or the arrows move. */
@Composable
private fun OrderBody(duels: Duels, q: Decision.Order) {
    val part = duels.shortcutPart
    Column(Modifier.fillMaxWidth()) {
        part.order.forEachIndexed { k, i ->
            val on = k == part.cursor
            Row(
                Modifier.fillMaxWidth().cursorPointer(caption = "Choose it").muClickable { part.cursor = k },
                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                FocusMark(on)
                Box(Modifier.width(34.dp)) { Label("L${(duels.shown?.state?.chain?.size ?: 0) + k + 1}", quiet = !on) }
                Words(q.labels.getOrNull(i) ?: "Trigger ${i + 1}", Modifier.weight(1f), medium = on, maxLines = 1)
                Glyph("↑", { part.cursor = k; part.moveOrder(-1) }, label = "Earlier")
                Glyph("↓", { part.cursor = k; part.moveOrder(1) }, label = "Later")
            }
        }
    }
    Words("They go on the chain in this order: the last resolves first.", quiet = true)
}

/** One row of a declaration's results: a name on the table (by its index) or any card of the pool (by its passcode). */
private data class DeclareRow(val name: String, val kind: String, val index: Int? = null, val code: Int? = null)

/** The names that answer what is typed: the ones the seat has seen first, then any card of the pool, a few of each. */
@Composable
private fun declareRows(h: TableHost, duels: Duels, q: Decision.Declare): List<DeclareRow> {
    val query = duels.shortcutPart.typed ?: ""
    return remember(q, query) {
        val onTable = q.among.mapIndexed { i, n -> DeclareRow(n, "Seen", index = i) }.filter { query.isBlank() || it.name.contains(query, ignoreCase = true) }
        val pool = if (!q.open || query.isBlank()) emptyList() else h.cards.search(query, limit = 12).cards
            .filter { card -> onTable.none { it.name.equals(card.name, ignoreCase = true) } }
            .map { card -> DeclareRow(card.name, listOfNotNull(card.frameType.substringBefore('_').replaceFirstChar(Char::titlecase), card.level?.let { "Level $it" }).joinToString(" · "), code = card.id.value) }
        if (pool.isEmpty()) onTable.take(9) else onTable.take(4) + pool.take(9 - minOf(4, onTable.size))
    }
}

private fun choose(duels: Duels, r: DeclareRow) {
    val part = duels.shortcutPart
    if (r.code != null) part.named(r.code) else r.index?.let { part.answer(listOf(it)) }
}

/** The field a name is typed in: the arrows walk the names under it, and Enter declares the one they stand on. */
@Composable
private fun DeclareField(duels: Duels, rows: List<DeclareRow>, focus: FocusRequester, modifier: Modifier) {
    val part = duels.shortcutPart
    Field(
        part.typed ?: "", { part.typed = it; part.cursor = 0 },
        modifier.onPreviewKeyEvent { e ->
            if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
            when (e.key) {
                Key.DirectionDown -> { part.cursor = (part.cursor + 1).coerceAtMost((rows.size - 1).coerceAtLeast(0)); true }
                Key.DirectionUp -> { part.cursor = (part.cursor - 1).coerceAtLeast(0); true }
                else -> false
            }
        },
        placeholder = "Any card's name", focusRequester = focus,
        onSubmit = { rows.getOrNull(part.cursor)?.let { choose(duels, it) } },
    )
}

@Composable
private fun DeclareRows(duels: Duels, q: Decision.Declare, rows: List<DeclareRow>, told: Boolean = true) {
    val part = duels.shortcutPart
    if (told) Label(if (q.open) "Any card that exists may be named · ${q.among.size} on the table" else "${rows.size} of ${q.among.size} you can name", quiet = true)
    Column(Modifier.fillMaxWidth()) {
        rows.forEachIndexed { i, r ->
            val on = i == part.cursor
            Row(
                Modifier.fillMaxWidth().heightIn(min = NuGrid.line).cursorPointer(caption = "Declare ${r.name}").muClickable { choose(duels, r) },
                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                FocusMark(on)
                Box(Modifier.width(16.dp)) { Label("${i + 1}", quiet = true) }
                Words(r.name, Modifier.weight(1f), medium = on, maxLines = 1)
                Label(r.kind, quiet = true)
            }
        }
    }
}

/** A declaration (§5¾.8): a search for a name — any card that exists — or short lists for a Type, an Attribute, a Level. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DeclareBody(h: TableHost, duels: Duels, q: Decision.Declare) {
    val part = duels.shortcutPart
    val query = part.typed ?: ""
    val focus = remember { FocusRequester() }
    if (q.kind == DeclareKind.NAME) {
        val rows = declareRows(h, duels, q)
        DeclareField(duels, rows, focus, Modifier.fillMaxWidth())
        RequestFocusOnce(focus, q)
        DeclareRows(duels, q, rows)
    } else {
        val shown = ShortcutWindow.offered(q, query)
        val on = ShortcutWindow.declared(q, query, part.cursor)
        // A choice's options in words (NEUE-UI §6.5), the keys' one in Medium.
        FlowRow(Modifier.flushStart()) {
            shown.forEach { i ->
                val w = q.among[i]
                Action(w, { part.answer(listOf(i)) }, primary = i == on, caption = "Declare $w")
            }
        }
    }
}

// ---- Shift Q's strip (§5½ 3) --------------------------------------------------------------------------------------

/** Shift Q while a written link stands: By hand (Enter), as before, or By Shortcut (U), each written link as written. */
@Composable
fun ResolveStrip(duels: Duels, s: DuelState, l: DuelLayout) {
    if (!duels.shortcutPart.resolveStrip || s.chain.isEmpty()) return
    val phone = LocalPhone.current
    val u = DeskShortcuts.all.firstOrNull { it.action == DeskAction.DUEL_SHORTCUT }?.chord?.let(DeskShortcuts::kbd) ?: "U"
    val hand = l.pile(l.bottom, PileKind.HAND) ?: l.field
    Row(
        // Over the near hand on the ground held for it, with no edge (NEUE-UI §6.9).
        Modifier.zIndex(WINDOW_Z).offset(l.field.left.dp, (hand.top - (if (phone) 64 else 48)).coerceAtLeast(0f).dp).width(l.field.width.dp)
            .holdOver().padding(horizontal = 8.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Label("Resolve the whole chain (${s.chain.size})", Modifier.weight(1f))
        VerbChip("By hand", "Enter", strong = true) { duels.byHandAll() }
        VerbChip("By Shortcut", u) { duels.resolveByShortcut(all = true) }
        VerbChip("Cancel", "Esc") { duels.shortcutPart.resolveStrip = false }
    }
}
