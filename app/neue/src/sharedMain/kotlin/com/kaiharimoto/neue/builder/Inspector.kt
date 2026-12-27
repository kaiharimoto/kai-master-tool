package com.kaiharimoto.neue.builder

import androidx.compose.foundation.clickable
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPoint
import com.kaiharimoto.mastertool.core.deck.DeckEditor
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.duel.effects.FxFrom
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.DeskWords
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.UnknownCard
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.ai.chessy.chessySpot
import com.kaiharimoto.neue.art.ArtCropping
import com.kaiharimoto.neue.art.LocalCustomArt
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.effects.CardEffects
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Figure
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.percent
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.zen.zenDeep
import com.kaiharimoto.neue.zen.zenQuiet
import kotlinx.coroutines.launch

/**
 * The card under the pointer, or the one last clicked — the desktop's answer
 * to the tablet's long-press sheet. A large display can afford to keep it open,
 * so reading a card costs a hover rather than a gesture.
 *
 * The picture first, then what the card says — its name, its numbers and its
 * text — then two sections that fold shut and stay shut: the facets, and the
 * copies in the deck. (1.0.9 put the words above the picture; kai moved the
 * picture back.) The text is what must be read whole (1.0.88): the picture takes
 * the height the words leave, and the text steps down a size only once the picture
 * is at its least (`TextFirstCard`).
 */
@Composable
fun Inspector(state: DeckBuilderState, neue: NeueState, modifier: Modifier = Modifier) {
    val card = neue.inspected?.let(state::known)
    Box(modifier.zenDeep().chessySpot(ChessyPoint.INSPECTOR)) {
        // Hidden from where it stands (kai, 1.0.19), rather than from the window's bar.
        // Drawn last, in the corner, so it costs the picture nothing.
        val touch = neue.touchFirst
        val hide = @Composable {
            // On a tablet the top-right corner is Full screen's, and the screen's edge the
            // system's (touch swarm, rec 16): the button stands at the bottom left, 32 wide.
            Box(Modifier.fillMaxSize().zenQuiet(), contentAlignment = if (touch) Alignment.BottomStart else Alignment.TopEnd) {
                Tip("Hide the inspector", kbd = DeskShortcuts.chordFor(DeskAction.TOGGLE_INSPECTOR)?.let(DeskShortcuts::kbd)) {
                    // 20 px, 2 in from the corner: inside the 24 px margin, clear of the art.
                    Action("Hide", { neue.update { it.copy(inspectorVisible = false) } }, Modifier.padding(if (touch) 8.dp else 2.dp), caption = "Hide the inspector")
                }
            }
        }
        if (card == null) {
            hide()
            Column(Modifier.zenQuiet().padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Title("Nothing here.")
                Words(DeskWords.inspectorEmpty(LocalTouchFirst.current), quiet = true)
            }
        } else {
            InspectedCard(card, state, neue)
            hide()
        }
    }
}

/**
 * The card itself: its picture and its words, fitted so the text is read whole without scrolling
 * (1.0.88, `TextFirstCard`), then the folds below them — below the fold too, where the window is short.
 */
@Composable
private fun InspectedCard(card: Card, state: DeckBuilderState, neue: NeueState) {
    if (UnknownCard.holds(card)) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 20.dp).zenQuiet()) { UnknownRead(card, state) }
        return
    }
    val c = Nu.colors
    val scroll = rememberScrollState()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // What is seen without scrolling: the column less its top padding and a margin at its foot —
        // on a tablet the margin is the Hide button's corner, which stands over the column's last lines.
        val room = if (constraints.hasBoundedHeight) maxHeight - 20.dp - (if (neue.touchFirst) 48.dp else 16.dp) else null
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(start = 24.dp, end = 24.dp, top = 20.dp, bottom = 24.dp)) {
            // A picture dropped on the card is its own art, cropped in (1.0.34).
            val custom = LocalCustomArt.current
            val drop = rememberArtDrop(card, neue)
            // In zen the card stays a moment longer than what is written about it.
            TextFirstCard(
                room = room,
                text = card.description.ifBlank { "No card text." },
                style = NuType.text(LocalNuFonts.current),
                artGap = 20.dp,
                headGap = 16.dp,
                head = { Box(Modifier.zenQuiet()) { CardHeading(card, standing = state.standingOf(card)) } },
                art = {
                    NeueCard(
                        card = card,
                        modifier = Modifier.fillMaxSize().let { base ->
                            if (custom == null) base else base.dragAndDropTarget(shouldStartDragAndDrop = { com.kaiharimoto.neue.platform.mayBePicture(it) }, target = drop)
                        },
                        format = state.format,
                        marks = state.marks,
                        foil = neue.prefs.foil,
                    )
                },
                body = { style ->
                    Box(Modifier.zenQuiet()) {
                        SelectionContainer { NuText(card.description.ifBlank { "No card text." }, style = style, color = c.ink) }
                    }
                },
            )
            Column(Modifier.zenQuiet().padding(top = 20.dp)) {
                Fold("Details", "details", neue) { CardTags(card, state) }
                Fold("In the deck", "deck", neue) {
                    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        Copies(card, state)
                        InThisDeck(card, state)
                        CardWorth(card, state)
                    }
                }
                // Its effect written as code (Phase D step 2): the words, or Write its effect — while Ai is on.
                val holders = LocalEffectsHolders.current
                if (holders != null && neue.prefs.ai.enabled) Fold("Effect as code", "effects", neue) { CardEffects(holders, card, FxFrom.INSPECTOR) }
                // The artwork last (1.0.42, kai: "not vital to deckbuilding"): which picture, and your own.
                Fold("Artwork", "art", neue) { ArtSwitch(card, neue) }
            }
        }
        Box(Modifier.matchParentSize().zenQuiet()) { ScrollbarFor(scroll) }
    }
}


/** A picture dropped on a card is its own art, cropped in (1.0.34); an image dragged out of a browser is fetched first (1.0.89). */
@Composable
internal fun rememberArtDrop(card: Card, neue: NeueState): androidx.compose.ui.draganddrop.DragAndDropTarget {
    val fetching = androidx.compose.runtime.rememberCoroutineScope()
    return remember(card) {
        object : androidx.compose.ui.draganddrop.DragAndDropTarget {
            override fun onDrop(event: androidx.compose.ui.draganddrop.DragAndDropEvent): Boolean {
                val picked = com.kaiharimoto.neue.platform.droppedPicture(event)
                if (picked != null) {
                    neue.cropping = ArtCropping(card, picked)
                    return true
                }
                val link = com.kaiharimoto.neue.platform.droppedLink(event) ?: return false
                fetching.launch {
                    com.kaiharimoto.neue.platform.fetchPicture(link)?.let { neue.cropping = ArtCropping(card, it) }
                        ?: run { neue.note = com.kaiharimoto.neue.Note("That picture could not be fetched. Save it, then drop the file") }
                }
                return true
            }
        }
    }
}

/**
 * The side column's card part (kai's layout 2, `docs/neue-ui/LAYOUT.md` §3): the card under the pointer or the selected
 * one, as the inspector was — the card 140 wide at the column's edge, `Copies in the deck` and `Artwork` beside it from
 * 156, its name, kind and figures under it, then its text, and the inspector's folds after; the part scrolls alone.
 * The art's switch stays on the card (`A`, the chip): the column lets go of a card before the pointer reaches it, so
 * `Artwork` here is words (the coordinator, 2026-12-08). [hide] stands at its first line's end when groups are off.
 */
@Composable
internal fun CardPart(
    state: DeckBuilderState,
    neue: NeueState,
    modifier: Modifier = Modifier,
    hide: (() -> Unit)? = null,
    /** The card to show in place of the one under the pointer or selected: the phone's Card tab keeps the last one read. */
    shown: Card? = null,
) {
    val card = (shown ?: neue.inspected)?.let(state::known)
    val scroll = rememberScrollState()
    if (card != null && UnknownCard.holds(card)) {
        Column(modifier.zenDeep().chessySpot(ChessyPoint.INSPECTOR).verticalScroll(scroll).zenQuiet(), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            if (hide != null) Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) { Action("Hide", hide, caption = "Hide the column") }
            UnknownRead(card, state)
        }
        return
    }
    Box(modifier.zenDeep().chessySpot(ChessyPoint.INSPECTOR)) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            if (hide != null) {
                Row(Modifier.fillMaxWidth().zenQuiet(), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f))
                    Tip("Hide the column", kbd = DeskShortcuts.chordFor(DeskAction.TOGGLE_INSPECTOR)?.let(DeskShortcuts::kbd)) {
                        Action("Hide", hide, caption = "Hide the column")
                    }
                }
            }
            if (card == null) {
                Title("Nothing here.", Modifier.zenQuiet())
                Words(DeskWords.inspectorEmpty(LocalTouchFirst.current), Modifier.zenQuiet(), quiet = true)
                return@Column
            }
            val custom = LocalCustomArt.current
            val drop = rememberArtDrop(card, neue)
            Row {
                NeueCard(
                    card = card,
                    modifier = Modifier.width(CARD_PART_CARD).aspectRatio(CARD_RATIO).let { base ->
                        if (custom == null) base else base.dragAndDropTarget(shouldStartDragAndDrop = { com.kaiharimoto.neue.platform.mayBePicture(it) }, target = drop)
                    },
                    format = state.format,
                    marks = state.marks,
                    foil = neue.prefs.foil,
                )
                Column(Modifier.zenQuiet().padding(start = NuGrid.gutter), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                    val limit = DeckEditor.copyLimit(card, state.format, state.limits)
                    Column {
                        Label("Copies in the deck")
                        Words("${state.copiesInDeck(card.id)} of $limit", maxLines = 1)
                    }
                    val own = custom?.version
                    val arts = remember(card, own) { neue.artChoices(card) }
                    val chosen = neue.prefs.arts[card.id.value]?.takeIf { it in arts } ?: card.id.value
                    Column {
                        Label("Artwork")
                        Words(if (arts.size > 1) "${arts.indexOf(chosen) + 1} / ${arts.size}" else "1 / 1", maxLines = 1)
                    }
                }
            }
            Column(Modifier.zenQuiet(), verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
                Words(card.name, maxLines = 3)
                val kind = listOfNotNull(
                    card.race?.takeIf { it.isNotBlank() },
                    card.attribute.takeIf { it != Attribute.UNKNOWN }?.let { a -> a.name.lowercase().replaceFirstChar { it.titlecase() } },
                    card.level?.let { (if (card.frameType.contains("xyz")) "Rank " else "Level ") + it },
                    card.linkValue?.let { "Link $it" },
                ).ifEmpty { listOf(card.type) }
                Label(kind.joinToString(" · "), maxLines = 2)
                state.standingOf(card)?.let { Label(it.words, quiet = !it.blocked, maxLines = 2) }
                if (card.category == CardCategory.MONSTER) {
                    Words(listOfNotNull("ATK ${card.atk ?: "?"}", if (card.linkValue == null) "DEF ${card.def ?: "?"}" else null).joinToString("  "), maxLines = 1)
                }
            }
            Box(Modifier.zenQuiet()) { SelectionContainer { Words(card.description.ifBlank { "No card text." }) } }
            Column(Modifier.zenQuiet().padding(top = NuGrid.unit * 2)) {
                Fold("Details", "details", neue) { CardTags(card, state) }
                Fold("In the deck", "deck", neue) {
                    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        Copies(card, state)
                        InThisDeck(card, state)
                        CardWorth(card, state)
                    }
                }
                val holders = LocalEffectsHolders.current
                if (holders != null && neue.prefs.ai.enabled) Fold("Effect as code", "effects", neue) { CardEffects(holders, card, FxFrom.INSPECTOR) }
                Fold("Artwork", "art", neue) { ArtSwitch(card, neue) }
            }
        }
        Box(Modifier.matchParentSize().zenQuiet()) { ScrollbarFor(scroll) }
    }
}

/** A number the card list does not know, read (B923): the number, why it is one, the card list fetched anew, and its copies. */
@Composable
internal fun UnknownRead(card: Card, state: DeckBuilderState) {
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        CardHeading(card)
        SelectionContainer { Words(card.description) }
        Action(
            if (state.isSyncing) "Updating cards" else "Update cards",
            { state.refreshCardPool(force = true) },
            Modifier.flushStart(),
            enabled = !state.isSyncing,
            reason = "Asking YGOPRODeck",
        )
        Copies(card, state)
    }
}

/** The card part's card: 140 wide (LAYOUT.md §3), its words standing from 156. */
internal val CARD_PART_CARD = 140.dp

/**
 * Which of a card's artworks is drawn, for a card printed with more than one
 * (kai, 1.0.14): `Art 2 of 3` and a step either way, wrapping. The choice is
 * the card's everywhere — pool, deck, library, screenshot — and is only ever a
 * picture: the deck keeps the passcode it was built with (`CardArt`).
 */
@Composable
internal fun ArtSwitch(card: Card, neue: NeueState, modifier: Modifier = Modifier) {
    val custom = LocalCustomArt.current
    // Read, so adding or removing a picture redraws the count.
    val own = custom?.version
    val arts = remember(card, own) { neue.artChoices(card) }
    val chosen = neue.prefs.arts[card.id.value]?.takeIf { it in arts } ?: card.id.value
    Row(modifier.fillMaxWidth().height(if (neue.touchFirst) 40.dp else 32.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("Artwork")
        Words(if (arts.size > 1) "${arts.indexOf(chosen) + 1} / ${arts.size}" else "1", Modifier.weight(1f), maxLines = 1)
        // A card whose reprints share its passcode has one picture in the pool; the
        // person may add their own (1.0.18, `CustomArt`).
        // On a tablet Remove is on the card's hold menu, not beside the arrows; either way
        // it asks first, since it deletes the file (touch swarm, rec 24).
        val touch = neue.touchFirst
        if (custom != null) {
            if (chosen < 0 && !touch) {
                Action("Remove", { neue.confirmRemoveArt = card to -chosen }, opens = true)
            }
            // A picture picked, dropped or pasted, cropped into the art box or kept whole (1.0.34).
            val add = { neue.cropping = ArtCropping(card) }
            Action("Your own", add, opens = true)
        }
        if (arts.size > 1) {
            Glyph("‹", { neue.stepArt(card, -1) }, label = "Previous art")
            Glyph("›", { neue.stepArt(card, 1) }, label = "Next art")
        }
    }
}

/**
 * A section of the inspector with a rule and a name over it, which a click
 * folds shut. Which are shut is a preference, so it stays the way it was left.
 */
@Composable
private fun Fold(title: String, key: String, neue: NeueState, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val open = key !in neue.prefs.inspectorFolded
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHotAsState()
    Column(modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(top = NuGrid.unit * 3)
                .height(NuGrid.line)
                .hoverable(source)
                .cursorPointer(caption = if (open) "Fold" else "Unfold")
                .clickable(interactionSource = source, indication = null) {
                    neue.update { p -> p.copy(inspectorFolded = if (open) p.inspectorFolded + key else p.inspectorFolded - key) }
                },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Label(title, Modifier.weight(1f))
            Label(if (open) "−" else "+", quiet = true)
        }
        if (open) Box(Modifier.fillMaxWidth().padding(bottom = NuGrid.unit * 2)) { content() }
    }
}

/**
 * The card's name, what it is, where it stands, and its numbers. [standing] is one line under the type (the 1.1.2
 * design review, finding 7) — "Not in the TCG until 8 Oct 2026", "Forbidden · April 2005 list", "Genesys · 50 points"
 * — so it is read before the card is added, never below the fold; ✕ and full ink when it keeps the card out.
 */
@Composable
internal fun CardHeading(card: Card, large: Boolean = false, standing: DeckRules.Standing? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // The card's name is the pane's subject: Title, large or not (NEUE-UI §3: nothing over 20).
        Title(card.name, maxLines = 3)
        Label(card.type, quiet = true, maxLines = 2)
        // In words, ink when it keeps the card out and quiet when not (no ✕, NEUE-UI §3.3).
        if (standing != null) Label(standing.words, quiet = !standing.blocked, maxLines = 2)
        if (card.category == CardCategory.MONSTER) {
            Row(horizontalArrangement = Arrangement.spacedBy(if (large) 40.dp else 28.dp), modifier = Modifier.padding(top = 4.dp)) {
                card.level?.let { Figure(if (card.frameType.contains("xyz")) "Rank" else "Level", it.toString()) }
                card.linkValue?.let { Figure("Link", it.toString()) }
                Figure("ATK", card.atk?.toString() ?: "?")
                if (card.linkValue == null) Figure("DEF", card.def?.toString() ?: "?")
                card.pendulumScale?.let { Figure("Scale", it.toString()) }
            }
        }
    }
}

/** Where [card] stands under the rules the builder checks against, for [CardHeading]. */
internal fun DeckBuilderState.standingOf(card: Card): DeckRules.Standing = rulesInForce.standing(card, today)

/** What the card is filed under, each a question: click it to search the pool by it. Its standing is in the heading. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CardTags(card: Card, state: DeckBuilderState) {
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            card.race?.let { race -> Tag(race, false, { state.onFilterChange(CardFilter.ofType(card, state.format)) }, caption = "Search") }
            if (card.category == CardCategory.MONSTER) {
                val attribute = card.attribute
                Tag(attributeWords(attribute), false, {
                    state.onFilterChange(CardFilter(attributes = setOf(attribute), format = state.format))
                }, caption = "Search")
            }
            card.archetype?.let { archetype -> Tag(archetype, false, { state.onFilterChange(CardFilter(archetypes = setOf(archetype), format = state.format)) }, caption = "Search") }
        }
    }
}

/** Copies in each section it can go in, and what they buy: the chance of opening one. */
@Composable
internal fun Copies(card: Card, state: DeckBuilderState) {
    val home = card.requiredSection()
    // In the rules chosen (finding 1): three of anything in Genesys, the day's status on a dated list.
    val limit = DeckEditor.copyLimit(card, state.format, state.limits)
    val total = state.copiesInDeck(card.id)
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Copies in the deck", Modifier.weight(1f))
            Words("$total of $limit", medium = total > limit, maxLines = 1)
        }
        listOf(home, DeckSection.SIDE).forEach { section ->
            val count = state.copiesIn(card.id, section)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Words("${section.displayName} deck", Modifier.weight(1f))
                Amount(
                    count = count,
                    onChange = { state.setCount(card, section, it) },
                    max = (count + (limit - total)).coerceAtLeast(count).coerceAtMost(3),
                    name = "Copies in the ${section.displayName.lowercase()} deck",
                )
            }
        }
        // Every printing of the card is a copy you can draw (Phase B).
        val printings = card.passcodes
        val inMain = state.deck.main.count { it in printings }
        val size = state.deck.main.size
        if (home == DeckSection.MAIN && inMain > 0 && size > 0) {
            Words(openingHandWords(size, percent(state.mainStatistics.openingHandOdds(inMain, 5)), percent(state.mainStatistics.openingHandOdds(inMain, 6))))
        }
        val groups = state.groups.ordered()
        if (groups.isNotEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Label("Group", Modifier.weight(1f))
                val current = state.groups.groupOf(card.id)
                // The group by its name; its colour is on the deck (no tinted box in chrome, NEUE-UI §1).
                Choice.menu(
                    value = current,
                    options = listOf<String?>(null) + groups.map { it.id },
                    label = { id -> id?.let { state.groups.byId(it)?.name } ?: "No group" },
                    onSelect = { state.assignCardToGroup(card.id, it) },
                    name = "group",
                )
            }
        }
    }
}

/** How often a card opens the hand, of a main deck of [size] cards: [first] the odds going first, [second] going second. */
internal fun openingHandWords(size: Int, first: String, second: String): String =
    "Opening hand in $size ${if (size == 1) "card" else "cards"} · $first going first · $second going second"
