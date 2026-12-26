package com.kaiharimoto.neue.shell

import com.kaiharimoto.neue.builder.RulesPicker
import com.kaiharimoto.neue.builder.showInDeck
import com.kaiharimoto.mastertool.core.deck.DeckIssue
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.cursor.cursorPointer
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.IssueSeverity
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.Drawer
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.kit.Action
import androidx.compose.foundation.layout.width
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.NuDrawer
import com.kaiharimoto.neue.kit.ScrollbarFor

/**
 * The right-hand drawer: what the deck is checked against, and what fails it (the 1.1.2 design review, finding 4:
 * the ✓ opens it to choose the rules, so it is Legality, not Issues). [event] is the Prep event whose day it offers.
 * (The groups are edited beside the deck since 1.0.15.)
 */
@Composable
fun BoxScope.Drawers(state: DeckBuilderState, neue: NeueState, event: PrepEvent? = null) {
    val open = neue.drawer
    NuDrawer(
        visible = open != null,
        onDismiss = { neue.drawer = null },
        header = {
            Title("Legality")
            Words("What the deck is checked against, and what fails it.", Modifier.padding(top = 4.dp))
        },
    ) {
        when (open) {
            Drawer.ISSUES -> Issues(state, neue, event)
            null -> Unit
        }
    }
}

@Composable
private fun Issues(state: DeckBuilderState, neue: NeueState, event: PrepEvent?) {
    val validation = state.validation
    val scroll = rememberScrollState()
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll)) {
            RulesPicker(state, neue, event)
            val waits = state.unjudged
            if (waits != null) {
                EmptyState("$waits.", "The deck is checked once its cards are here.", inset = 24.dp)
            } else if (validation.issues.isEmpty()) {
                // Kit §6's empty state: the verdict, then what it was checked against in one line.
                val words = state.rulesInForce.words()
                EmptyState("Legal.", "In $words.", inset = 24.dp)
            }
            listOf(IssueSeverity.ERROR to "Not legal", IssueSeverity.WARNING to "Worth a look").forEach { (severity, heading) ->
                val rows = if (waits != null) emptyList() else validation.issues.filter { it.severity == severity }
                if (rows.isNotEmpty()) IssueRows(state, neue, rows, severity, heading)
            }
        }
        ScrollbarFor(scroll)
    }
}

/**
 * One severity's issues under its heading, each with Show when it names a card the deck holds. A failure is said in ink,
 * `Failed`, and a note quiet, `Note` (NEUE-UI §6.12): no inverted row, no ✕, no rule between them.
 */
@Composable
private fun IssueRows(state: DeckBuilderState, neue: NeueState, rows: List<DeckIssue>, severity: IssueSeverity, heading: String) {
    val failed = severity == IssueSeverity.ERROR
    Column {
        // A list's head: its name in Label, its count after it, lined up with the rows.
        Row(Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin, vertical = NuGrid.unit * 2), verticalAlignment = Alignment.CenterVertically) {
            Label(heading, Modifier.weight(1f))
            Label(rows.size.toString(), quiet = true)
        }
        rows.forEach { issue ->
            Row(
                Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin, vertical = NuGrid.unit * 2),
                verticalAlignment = Alignment.Top,
                horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
            ) {
                Label(if (failed) "Failed" else "Note", Modifier.width(NuGrid.module / 2).padding(top = 2.dp), quiet = !failed)
                Words(issue.message, Modifier.weight(1f), maxLines = 3)
                // A card's issue shows it wherever the deck holds it, named section or not (finding 5).
                val id = issue.cardId
                if (id != null && (issue.section != null || DeckSection.entries.any { id in state.deck[it] })) {
                    Action("Show", { showInDeck(state, neue, id, issue.section) }, goes = true)
                }
            }
        }
    }
}

/** Deletes a group, frees its cards, and offers the way back. */
fun deleteGroup(state: DeckBuilderState, id: String) = state.deleteGroup(id)
