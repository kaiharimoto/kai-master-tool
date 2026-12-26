package com.kaiharimoto.neue.duel

import androidx.compose.runtime.SideEffect
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDrawer
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.theme.Nu

/**
 * The duel in play, drawn (1.0.74; one place since the Lounge): the table between the inspector and the log, their
 * drawers where there is no room for them, what the table waits on over its top edge, and the Spotlight over it all.
 * Neue's Duel page and the Lounge's browser table both compose this, so a friend in a browser sees kai's table.
 * Everything about the table's size is [DuelLayouter]'s; this only gives it the room. The app's own pieces come in:
 * the log's head ([logHead]). What a networked table waits on ([NetBar]) is over the table's top edge, and on a phone in a
 * row of its own, which the page round this places.
 */
@Composable
fun DuelPlayArea(
    h: TableHost,
    duels: Duels,
    game: DuelGame,
    form: FormFactor,
    phone: Boolean,
    modifier: Modifier = Modifier,
    logHead: @Composable () -> Unit = {},
) {
    val c = Nu.colors
    val prefs = h.duelPrefs
    val replay = duels.replay
    BoxWithConstraints(modifier.clipToBounds()) {
        // A question on a phone lying down stands in the card's column, and the table is seen whole (B998). Where there is no
        // such column one is made. What else is read there is not drawn under it.
        val asked = phone && duels.shortcutPart.question != null
        val layout = remember(maxWidth, maxHeight, prefs.twoSided, game.state.solo, form, duels.bottom, prefs.logShown, asked) {
            DuelLayouter.solve(
                maxWidth.value, maxHeight.value,
                twoSided = prefs.twoSided && !game.state.solo,
                form = form,
                bottom = duels.bottom,
                // The log and the card beside the table, or both put away together (kai, 1.0.93): the table takes
                // their room, and they open from the Table menu as drawers.
                wantRails = prefs.logShown || asked,
                column = asked,
            )
        }
        SideEffect { duels.logPlace = layout.logPlace }
        // The same eyes as the last frame are the same set (1.0.92): a new one equal to it each time made every
        // part of the table that takes it draw itself again.
        val eyes = duels.viewers(prefs)
        val viewers = remember(eyes) { eyes }
        val viewer = if (viewers.size > 1) null else viewers.first()
        DuelTable(h, duels, game, layout, viewers)
        layout.inspector?.takeIf { !asked }?.let { r ->
            Box(Modifier.offset(r.left.dp, r.top.dp).size(r.width.dp, r.height.dp)) {
                if (layout.logInInspector) {
                    Column(Modifier.fillMaxSize()) {
                        Choice.row(duels.logTab, listOf(false, true), { if (it) "Log" else "Card" }, { duels.logTab = it }, Modifier.padding(start = 4.dp, top = 8.dp), role = Role.Tab)
                        if (!duels.logTab) DuelInspector(h, duels, game, viewers, Modifier.weight(1f))
                        else DuelLogRail(h, duels, game, viewer, Modifier.weight(1f), head = logHead)
                    }
                } else {
                    DuelInspector(h, duels, game, viewers, Modifier.fillMaxSize())
                }
            }
        }
        layout.log?.takeIf { prefs.logShown }?.let { r ->
            Box(Modifier.offset(r.left.dp, r.top.dp).size(r.width.dp, r.height.dp)) {
                DuelLogRail(h, duels, game, viewer, Modifier.fillMaxSize(), head = logHead)
            }
        }
        // What a networked table waits on, over its top edge: never a row that pushes the cards down.
        // Over the table's own width, between the rails, never over their heads.
        val across = Modifier.offset(layout.field.left.dp, 4.dp).width((layout.phases.right - layout.field.left).dp)
        if (duels.role != null && !phone) Box(Modifier.zIndex(95f).then(across)) { NetBar(h, duels, overlay = true) }
        // The other seat's ask to move on, for the turn player to answer (1.0.79).
        if (game.state.proposal != null && replay == null && !duels.spectating) {
            Box(Modifier.zIndex(96f).then(across)) { ProposalBar(duels, game.state) }
        }
        // A duel that has ended says so (kai, after 1.1.49): who won and how, and what comes next.
        // Upright on a phone a card's moves come as high as these words, and the first of them is the way to read it (B1148).
        val moves = layout.drawers && duels.verbStrip && duels.inspected != null
        if (replay == null && !moves) DuelResults.ending(game.state)?.let { end -> Box(Modifier.zIndex(96f).then(across)) { DuelOverBar(h, game.state, end) } }
        // A drawer over all of these: what the table waits on is read again once it is closed, and never lies over its Close.
        if (layout.drawers) Box(Modifier.fillMaxSize().zIndex(97f)) {
            NuDrawer(duels.drawer == "card", { duels.drawer = null }, header = { Label("The card") }) {
                // A long text runs past a phone's foot: the drawer is scrolled to its end (B1033).
                DuelInspector(h, duels, game, viewers, Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()), fill = false)
            }
            NuDrawer(duels.drawer == "log", { duels.drawer = null }, header = { Label("Log") }) {
                DuelLogRail(h, duels, game, viewer, Modifier.fillMaxWidth().height(480.dp), head = logHead)
            }
        }
        // Command mode's Spotlight (1.0.87): over the table and its rails, in the window's own layer.
        SpotlightWhenOpen(h, game, phone, replay == null)
    }
}

/**
 * The Spotlight's layer while it is open and no replay is (1.0.92): whether it is open is read here, so opening it and
 * every key typed in it redraws the Spotlight, never the page round it.
 */
@Composable
private fun SpotlightWhenOpen(h: TableHost, game: DuelGame, phone: Boolean, live: Boolean) {
    if (h.duel.spotlight != null && live) SpotlightLayer(h, game, phone)
}

/**
 * The other seat asks to move on (1.0.79, `DuelAction.Propose`): a row over the table's top edge for the
 * turn player to answer — Go on or Not yet — and, for the one who asked, that it is waiting. Never a dialog.
 */
@Composable
fun ProposalBar(duels: Duels, s: DuelState) {
    val p = s.proposal ?: return
    val asker = DuelWords.seatName(s, p.seat)
    val what = if (p.end) "end the turn" else "go to the ${p.phase?.label} Phase"
    // At a hot-seat the screen answers for the turn player; online only the turn player's screen does, and never a watcher's.
    val answers = !duels.networked || !duels.network.watching && duels.mySeat == s.active
    // Over the table's top edge on the ground held for it, with no edge (NEUE-UI §6.9): the ask in words, the answers
    // after it (07-duel: "Go on  Not yet").
    Row(
        Modifier.fillMaxWidth().heightIn(min = 40.dp).holdOver().padding(start = 12.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Words(
            if (answers) "$asker asks to $what" else "Waiting for ${DuelWords.seatName(s, s.active)} to answer: $what",
            Modifier.weight(1f), medium = answers, maxLines = 1,
        )
        if (answers) {
            Action("Go on", { duels.answerProposal(true) })
            Action("Not yet", { duels.answerProposal(false) })
        }
    }
}

