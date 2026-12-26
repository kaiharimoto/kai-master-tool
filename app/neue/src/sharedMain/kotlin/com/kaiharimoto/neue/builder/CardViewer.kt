package com.kaiharimoto.neue.builder

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import com.kaiharimoto.mastertool.core.duel.effects.FxFrom
import com.kaiharimoto.mastertool.core.model.UnknownCard
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.effects.CardEffects
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Menu
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.recede
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuMotion
import com.kaiharimoto.neue.theme.NuType

/**
 * A card opened large, in the middle of the window — a right-hold, or Space on
 * the selection. The art as tall as the window allows, and beside it
 * everything the inspector says, in larger type, with everything that can be
 * done to the card where the menu used to be.
 *
 * It leaves the way every overlay does: a click outside it, Esc, or the ×.
 */
@Composable
fun CardViewer(state: DeckBuilderState, neue: NeueState) {
    val viewing = neue.viewing ?: return
    val c = Nu.colors
    val close = { neue.viewing = null }
    val shown = remember(viewing) { Animatable(0f) }
    // The veil fades in, as a dialog's does (NEUE-UI §5); nothing else moves.
    LaunchedEffect(viewing) { shown.animateTo(1f, tween(NuMotion.FAST)) }
    // The soft keyboard is put away while the card covers the search, which keeps the keys, and comes back with it (B1275).
    val keyboard = LocalSoftwareKeyboardController.current
    if (neue.touchFirst) DisposableEffect(keyboard) {
        keyboard?.hide()
        onDispose { if (neue.searchFocused) keyboard?.show() }
    }

    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .graphicsLayer { alpha = shown.value }
            // A double-tap's second tap that a busy phone delivered after this opened (1.1.18): handed back to the
            // card, by its own event time, before anything in here sees it.
            .pointerInput(viewing) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    if (!neue.softlyOpened(viewing)) return@awaitEachGesture
                    val run = LateTap.take(down.uptimeMillis) ?: return@awaitEachGesture
                    down.consume()
                    do {
                        val e = awaitPointerEvent(PointerEventPass.Initial)
                        e.changes.forEach { it.consume() }
                    } while (e.changes.any { it.pressed })
                    run()
                }
            }
            .recede()
            // A resting thumb closes nothing (the red team, 2026-10): the kit's click spends a held lift.
            .muClickable(interactionSource = remember { MutableInteractionSource() }, onClick = close),
        contentAlignment = Alignment.Center,
    ) {
        val card = state.known(viewing.card)
        // A number the card list does not know has nothing to show large: what is known of it, and what to do with it.
        if (UnknownCard.holds(card)) {
            Column(
                Modifier
                    .padding(12.dp)
                    .widthIn(max = 480.dp)
                    .hold()
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
                    .verticalScroll(rememberScrollState())
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Row(verticalAlignment = Alignment.Top) {
                    Box(Modifier.weight(1f).padding(end = 12.dp)) { UnknownRead(card, state) }
                    Glyph("×", close, label = "Close")
                }
                Label("Do")
                Menu(entriesFor(viewing, state, neue), onDismiss = close, modifier = Modifier.fillMaxWidth())
            }
            return@BoxWithConstraints
        }
        // Taller than wide (a phone, v1.3.5): the art over the details, and the whole sheet
        // scrolls; there is no width for the two side by side.
        if (maxHeight > maxWidth) {
            val pad = 16.dp
            val artWidth = min(maxWidth - pad * 4, (maxHeight * 0.5f) * CARD_RATIO)
            val sheet = maxHeight - 24.dp - pad * 2
            val scroll = rememberScrollState()
            Box(
                Modifier
                    .padding(12.dp)
                    .fillMaxWidth()
                    .hold()
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {},
            ) {
                Column(Modifier.fillMaxWidth().verticalScroll(scroll).padding(pad), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    // The text first (1.0.88, as the inspector): the name, the art in the height the words
                    // leave of the sheet, the text whole — then what to do with the card.
                    val text = card.description.ifBlank { "No card text." }
                    TextFirstCard(
                        room = sheet,
                        text = text,
                        style = NuType.text(LocalNuFonts.current),
                        artGap = 16.dp,
                        headGap = 16.dp,
                        headFirst = true,
                        artMax = artWidth / CARD_RATIO,
                        head = {
                            ViewerHead(12.dp, { CardHeading(card, standing = state.standingOf(card)) }) {
                                // Full screen, turning with the phone (v1.3.6).
                                Action("Full screen", { neue.showcase = card })
                                Glyph("×", close, label = "Close")
                            }
                        },
                        art = { NeueCard(card = card, modifier = Modifier.fillMaxSize(), format = state.format, foil = neue.prefs.foil, marks = state.marks) },
                        body = { style -> SelectionContainer { NuText(text, style = style, color = c.ink) } },
                    )
                    viewing.afterText?.invoke()
                    // Where a rule stood, the space doubles (NEUE-UI §6.13): an empty item takes a second gap.
                    Space()
                    Label("Do")
                    Menu(entriesFor(viewing, state, neue), onDismiss = close, modifier = Modifier.fillMaxWidth())
                    Space()
                    ArtSwitch(card, neue)
                    CardTags(card, state)
                    Space()
                    Copies(card, state)
                    ViewerEffects(card, neue)
                }
                ScrollbarFor(scroll)
            }
            return@BoxWithConstraints
        }
        val pad = 32.dp
        val details = min(480.dp, maxWidth * 0.4f)
        // As tall as the window allows, unless the window is too narrow for that and the details beside it.
        val artHeight = min(maxHeight * 0.88f - pad * 2, (maxWidth * 0.94f - details - pad * 3) / CARD_RATIO)
        val artWidth = artHeight * CARD_RATIO
        Row(
            Modifier
                .hold()
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
                .padding(pad),
            horizontalArrangement = Arrangement.spacedBy(pad),
        ) {
            NeueCard(
                card = card,
                modifier = Modifier.size(artWidth, artHeight),
                format = state.format,
                marks = state.marks,
                foil = neue.prefs.foil,
            )
            Box(Modifier.width(details).height(artHeight)) {
                val scroll = rememberScrollState()
                Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(end = 12.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                    ViewerHead(16.dp, { CardHeading(card, large = true, standing = state.standingOf(card)) }) {
                        Tip("Full screen: the card as large as it goes, turning with the pointer or the tablet") {
                            Action("Full screen", { neue.showcase = card })
                        }
                        Glyph("×", close, label = "Close")
                    }
                    SelectionContainer {
                        Words(card.description.ifBlank { "No card text." })
                    }
                    viewing.afterText?.invoke()
                    Space()
                    ArtSwitch(card, neue)
                    CardTags(card, state)
                    Space()
                    Copies(card, state)
                    ViewerEffects(card, neue)
                    Space()
                    Label("Do")
                    Menu(entriesFor(viewing, state, neue), onDismiss = close, modifier = Modifier.fillMaxWidth())
                }
                ScrollbarFor(scroll)
            }
        }
    }
}

/**
 * The card's heading, and [actions] at the end of its line. Where they leave it a width that breaks its name inside a word, or
 * cuts a figure, they have a line of their own over it (B1276).
 */
@Composable
private fun ViewerHead(apart: Dp, heading: @Composable () -> Unit, actions: @Composable () -> Unit) {
    Layout(content = { Box { heading() }; Row { actions() } }) { (named, does), constraints ->
        val end = does.measure(constraints.copy(minWidth = 0, minHeight = 0))
        val wide = constraints.maxWidth
        val left = wide - end.width - apart.roundToPx()
        val over = named.minIntrinsicWidth(Constraints.Infinity) > left
        val start = named.measure(Constraints(maxWidth = if (over) wide else left))
        val top = if (over) end.height else 0
        layout(wide, maxOf(end.height, top + start.height)) {
            start.place(0, top)
            end.place(wide - end.width, 0)
        }
    }
}

/** The card's effect as code (Phase D step 2): its words, or Write its effect — while Ai is on, where the shell gives the holders. */
@Composable
private fun ViewerEffects(card: com.kaiharimoto.mastertool.core.model.Card, neue: NeueState) {
    val h = LocalEffectsHolders.current ?: return
    if (!neue.prefs.ai.enabled) return
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Space(height = NuGrid.unit * 3)
        Label("Effect as code")
        CardEffects(h, card, FxFrom.VIEWER)
    }
}

/**
 * The menu for where the card was opened from. A deck position can have moved
 * since (the viewer does not stop the deck being edited), so it is checked, and
 * found again by the card when it has.
 */
private fun entriesFor(viewing: Viewing, state: DeckBuilderState, neue: NeueState) = run {
    val section = viewing.section
    if (section == null) return@run CardActions.poolMenu(viewing.card, state, neue)
    val ids = state.deck[section]
    // Found by the card, whatever printing the deck holds it by (Phase B).
    val printings = viewing.card.passcodes
    val index = viewing.index.takeIf { ids.getOrNull(it) in printings } ?: ids.indexOfFirst { it in printings }
    if (index < 0) CardActions.poolMenu(viewing.card, state, neue) else CardActions.deckMenu(viewing.card, section, index, state, neue)
}

