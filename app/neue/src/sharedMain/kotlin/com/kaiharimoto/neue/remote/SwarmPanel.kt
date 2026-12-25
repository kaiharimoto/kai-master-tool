package com.kaiharimoto.neue.remote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid

/**
 * Heavy Swarm on the phone (Phase X, `X.md` §10.4): one column, four tabs — **Now** (state, lanes, spend against the line,
 * Pause and Stop), **Guide** (what waits as a draft, never drawn from a synced file), **Decisions** (the advisor's journal,
 * the spot check first) and **Held** (what waits for the person, a batch at a time). Every decision is a signed message,
 * its print worked out here from what is shown; nothing is decided on the phone without the unlock.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SwarmSection(f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (f.campaigns.isEmpty()) return
    var tab by remember { mutableStateOf(TABS.first()) }
    var campaign by remember { mutableStateOf(f.campaigns.first()) }
    val c = f.campaigns.firstOrNull { it.id == campaign.id } ?: f.campaigns.first()
    // A part of the remote panel's form: its Label, then the campaign, the tabs and what the tab shows, a unit apart.
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Heavy Swarm")
        Words("The advisor keeps or undoes what the swarm writes; every decision is yours to reverse.", quiet = true)
        if (f.campaigns.size > 1) Choice.menu(c, f.campaigns, { it.name }, { campaign = it }, name = "Campaign")
        Choice.row(tab, TABS, { it }, { tab = it }, Modifier.flushStart())
        when (tab) {
            NOW -> Now(c, f, busy, send)
            GUIDE -> Guide(c, f, busy, send)
            DECISIONS -> Decisions(c, f, busy, send)
            else -> Held(c, f, busy, send)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Now(c: SwarmFeed.CampaignCard, f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    Words("${c.name}: ${c.state}", medium = true)
    Words("${c.running} running · ${c.queued} queued · ${c.waiting} drafts waiting for the advisor · ${c.held} held for you")
    if (c.review.isNotBlank()) Words(c.review)
    if (c.spend.isNotBlank()) Words(c.spend)
    Words(c.counts.entries.joinToString(" · ") { "${it.value} ${it.key}" })
    FlowRow(Modifier.flushStart()) {
        if (c.state == "running") Action("Pause", { send(RemoteMessage.SwarmStart(c.id, "pause", print = SwarmFeed.print(c)), c.name) }, enabled = !busy)
        else if (c.state == "paused") Action("Go on", { send(RemoteMessage.SwarmStart(c.id, "start", print = SwarmFeed.print(c)), c.name) }, enabled = !busy)
        if (c.state != "stopped") Action("Stop", { send(RemoteMessage.SwarmStart(c.id, "stop", print = SwarmFeed.print(c)), c.name) }, enabled = !busy)
    }
    if (f.orders.isNotEmpty()) {
        Label("Providers")
        Words("An order saved on your desk: no connection or key is sent from here.", quiet = true)
        FlowRow(Modifier.flushStart()) {
            f.orders.forEach { o -> Action(o, { send(RemoteMessage.SwarmRoute(c.id, o, print = SwarmFeed.print(c)), "") }, enabled = !busy) }
        }
    }
}

/** What waits as a draft, by status: shown from the desk's signed feed, under "Draft · not kept", never as the guide. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Guide(c: SwarmFeed.CampaignCard, f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    val mine = f.drafts.filter { it.campaign == c.id }
    Words("Status from the latest desktop sync. Open Guide to read the accepted chapters.", quiet = true)
    if (mine.isEmpty()) Words("No drafts wait.", quiet = true)
    mine.takeLast(30).reversed().forEach { d ->
        Words("Draft · not kept — ${d.title} (${d.outcome})", maxLines = 2)
    }
    var target by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    Label("Steer")
    Words("Marks move where the swarm works next; they never change a rating. Wrong with words is kept as your own words.", quiet = true)
    // A mark goes on one of the campaign's parts, chosen from the desk's list (the X.4 review): the desk refuses any other.
    if (c.targets.isEmpty()) Words("The desk has not listed what this campaign studies yet.")
    FlowRow(Modifier.flushStart()) {
        c.targets.forEach { t ->
            Action(t.words.take(40), { target = t.id }, toggled = target == t.id, enabled = !busy)
        }
    }
    Field(words, { words = it }, Modifier.fillMaxWidth(), label = "Your words", placeholder = "For Wrong or Question")
    FlowRow(Modifier.flushStart()) {
        listOf(Steer.PRIORITY, Steer.DEEPER, Steer.QUESTION, Steer.WRONG, Steer.ENOUGH).forEach { mark ->
            Action(steerWords(mark), {
                send(RemoteMessage.SwarmSteer(c.id, c.deck, target.trim(), mark, words.trim(), print = SwarmFeed.print(c)), target.trim())
                words = ""
            }, enabled = !busy && c.targets.any { it.id == target }, reason = "Choose what it is on first")
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Decisions(c: SwarmFeed.CampaignCard, f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    val rows = f.journal.filter { it.campaign == c.id }.sortedByDescending { it.n }
    var filter by remember { mutableStateOf(ALL) }
    Choice.row(filter, FILTERS, { it }, { filter = it }, Modifier.flushStart())
    val shown = rows.filter { r ->
        when (filter) {
            OUTSIDE -> r.outside
            SAME -> r.sameModel
            LOW -> r.sure in 1..3
            else -> true
        }
    }
    // Today's spot check first (§5.8): drawn by the desk, so the rate it gives is a fair reading of the advisor.
    val spot = rows.filter { it.n in c.spot }
    if (spot.isNotEmpty() && filter == ALL) {
        Label("Today's spot check")
        Words("Look at these first: what you say of them is how the advisor is measured.", quiet = true)
        spot.forEach { r -> DecisionRow(c, r, busy, send) }
        Label("Everything else")
    }
    if (shown.isEmpty()) Words("Nothing here.", quiet = true)
    shown.filter { filter != ALL || it.n !in c.spot }.take(40).forEach { r -> DecisionRow(c, r, busy, send) }
    f.classes.filter { it.paused && (it.campaign == c.id || it.campaign.isBlank()) }.forEach { k ->
        Words(k.words)
        Action("Let the advisor decide these again", { send(RemoteMessage.SwarmClass(c.id, k.cls, "resume", print = SwarmFeed.print(k)), k.words) }, enabled = !busy)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DecisionRow(c: SwarmFeed.CampaignCard, r: SwarmFeed.Row, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    var why by remember(r.n) { mutableStateOf("") }
    Column(Modifier.padding(vertical = NuGrid.unit)) {
        Words("${r.n}. ${r.title}", medium = true, maxLines = 2)
        Words("${r.outcome} by ${r.by}" + (if (r.sameModel) " · judged by the model that wrote it" else "") + (if (r.outside) " · read from outside" else "") +
            (if (r.sure > 0) " · sure ${r.sure}/5" else "") + if (r.reversed) " · reversed" else "")
        r.reasons.forEach { Words("– $it", maxLines = 3) }
        // The print is worked out here from what is shown, never taken from the desk's word.
        val print = SwarmFeed.print(r)
        if (!r.reversed && (r.outcome == "kept" || r.outcome == "undone" || r.outcome == "held")) {
            Field(why, { why = it }, Modifier.fillMaxWidth(), label = "Why", placeholder = "The advisor reads it next time")
            FlowRow(Modifier.flushStart()) {
                Action("Agree", { send(RemoteMessage.SwarmReverse(c.id, r.n, "agree", "", print, sampled = r.n in c.spot), r.title) }, enabled = !busy)
                if (r.outcome == "kept") Action("Undo", { send(RemoteMessage.SwarmReverse(c.id, r.n, "undo", why.trim(), print, sampled = r.n in c.spot), r.title) }, enabled = !busy)
                else Action("Keep", { send(RemoteMessage.SwarmReverse(c.id, r.n, "keep", why.trim(), print, sampled = r.n in c.spot), r.title) }, enabled = !busy)
            }
        }
    }
}

/** Held for the person, a batch of up to twenty, one signature over every title shown. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Held(c: SwarmFeed.CampaignCard, f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    val held = f.journal.filter { it.campaign == c.id && it.outcome == "held" && !it.reversed }.sortedBy { it.n }.take(RemoteMessages.SWARM_BATCH)
    if (held.isEmpty()) {
        Words("Nothing waits for you.", quiet = true)
        return
    }
    held.forEach { r ->
        Words("${r.n}. ${r.title}", maxLines = 2)
        r.reasons.take(2).forEach { Words("– $it", maxLines = 2) }
    }
    val titles = held.joinToString("\n") { "${it.n}. ${it.title}" }
    val print = SwarmFeed.batchPrint(held)
    FlowRow(Modifier.flushStart()) {
        Action("Keep these ${held.size}", { send(RemoteMessage.SwarmReverseBatch(c.id, held.map { it.n }, "keep", print = print, sampled = held.map { it.n }.filter { it in c.spot }), titles) }, enabled = !busy)
        Action("Undo these ${held.size}", { send(RemoteMessage.SwarmReverseBatch(c.id, held.map { it.n }, "undo", print = print, sampled = held.map { it.n }.filter { it in c.spot }), titles) }, enabled = !busy)
    }
}

private const val NOW = "Now"
private const val GUIDE = "Guide"
private const val DECISIONS = "Decisions"
private const val HELD = "Held"
private val TABS = listOf(NOW, GUIDE, DECISIONS, HELD)

private const val ALL = "All"
private const val OUTSIDE = "Outside"
private const val SAME = "Same model"
private const val LOW = "Unsure"
private val FILTERS = listOf(ALL, OUTSIDE, SAME, LOW)

/** A steering mark as the phone shows it: the stored word (`PRIORITY`) in sentence case. */
private fun steerWords(mark: String): String = when (mark) {
    Steer.PRIORITY -> "Priority"
    Steer.DEEPER -> "Deeper"
    Steer.QUESTION -> "Question"
    Steer.WRONG -> "Wrong"
    Steer.ENOUGH -> "Enough"
    Steer.LIFT -> "Lift"
    else -> mark.lowercase()
}
