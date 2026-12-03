package com.kaiharimoto.neue.remote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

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
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        FieldLabel("Heavy Swarm", hint = "The advisor keeps or undoes what the swarm writes; every decision is yours to reverse.")
        if (f.campaigns.size > 1) MuSelect(c, f.campaigns, { it.name }, { campaign = it }, Modifier.fillMaxWidth())
        Segmented(tab, TABS, { it }, { tab = it }, Modifier.fillMaxWidth(), small = true)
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
    Body("${c.name}: ${c.state}")
    Small("${c.running} running · ${c.queued} queued · ${c.waiting} drafts waiting for the advisor · ${c.held} held for you")
    if (c.spend.isNotBlank()) Small(c.spend, color = Mu.colors.ink)
    Small(c.counts.entries.joinToString(" · ") { "${it.value} ${it.key}" })
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (c.state == "running") MuButton("Pause", { send(RemoteMessage.SwarmStart(c.id, "pause", print = SwarmFeed.print(c)), c.name) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
        else if (c.state == "paused") MuButton("Go on", { send(RemoteMessage.SwarmStart(c.id, "start", print = SwarmFeed.print(c)), c.name) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
        if (c.state != "stopped") MuButton("Stop", { send(RemoteMessage.SwarmStart(c.id, "stop", print = SwarmFeed.print(c)), c.name) }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
    }
    if (f.orders.isNotEmpty()) {
        FieldLabel("Providers", hint = "An order saved on your desk: no connection or key is sent from here.")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            f.orders.forEach { o -> MuButton(o, { send(RemoteMessage.SwarmRoute(c.id, o, print = SwarmFeed.print(c)), "") }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy) }
        }
    }
}

/** What waits as a draft, by status: shown from the desk's signed feed, under "Draft · not kept", never as the guide. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Guide(c: SwarmFeed.CampaignCard, f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    val mine = f.drafts.filter { it.campaign == c.id }
    Small("Status as of the desk's last word. The guide itself holds kept knowledge only: open it from Ai's brain.")
    if (mine.isEmpty()) Small("No drafts wait.")
    mine.takeLast(30).reversed().forEach { d ->
        Small("Draft · not kept — ${d.title} (${d.outcome})", color = Mu.colors.ink70, maxLines = 2)
    }
    var target by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    FieldLabel("Steer", hint = "Marks move where the swarm works next; they never change a rating. Wrong with words is kept as your own words.")
    // A mark goes on one of the campaign's parts, chosen from the desk's list (the X.4 review): the desk refuses any other.
    if (c.targets.isEmpty()) Small("The desk has not listed what this campaign studies yet.")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        c.targets.forEach { t ->
            MuButton(t.words.take(40), { target = t.id }, variant = if (target == t.id) BtnVariant.SUBTLE else BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
        }
    }
    MuInput(words, { words = it }, Modifier.fillMaxWidth(), placeholder = "Your words (for Wrong or Question)")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf(Steer.PRIORITY, Steer.DEEPER, Steer.QUESTION, Steer.WRONG, Steer.ENOUGH).forEach { mark ->
            MuButton(mark.lowercase().replaceFirstChar { it.uppercase() }, {
                send(RemoteMessage.SwarmSteer(c.id, c.deck, target.trim(), mark, words.trim(), print = SwarmFeed.print(c)), target.trim())
                words = ""
            }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy && c.targets.any { it.id == target }, reason = "Choose what it is on first")
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Decisions(c: SwarmFeed.CampaignCard, f: SwarmFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    val rows = f.journal.filter { it.campaign == c.id }.sortedByDescending { it.n }
    var filter by remember { mutableStateOf(ALL) }
    Segmented(filter, FILTERS, { it }, { filter = it }, Modifier.fillMaxWidth(), small = true)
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
        FieldLabel("Today's spot check", hint = "Look at these first: what you say of them is how the advisor is measured.")
        spot.forEach { r -> DecisionRow(c, r, busy, send) }
        FieldLabel("Everything else")
    }
    if (shown.isEmpty()) Small("Nothing here.")
    shown.filter { filter != ALL || it.n !in c.spot }.take(40).forEach { r -> DecisionRow(c, r, busy, send) }
    f.classes.filter { it.paused && (it.campaign == c.id || it.campaign.isBlank()) }.forEach { k ->
        Small(k.words, color = Mu.colors.ink)
        MuButton("Let the advisor decide these again", { send(RemoteMessage.SwarmClass(c.id, k.cls, "resume", print = SwarmFeed.print(k)), k.words) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DecisionRow(c: SwarmFeed.CampaignCard, r: SwarmFeed.Row, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    var why by remember(r.n) { mutableStateOf("") }
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Body("${r.n}. ${r.title}", maxLines = 2)
        Small("${r.outcome} by ${r.by}" + (if (r.sameModel) " · judged by the model that wrote it" else "") + (if (r.outside) " · read from outside" else "") +
            (if (r.sure > 0) " · sure ${r.sure}/5" else "") + if (r.reversed) " · reversed" else "")
        r.reasons.forEach { Small("– $it", color = Mu.colors.ink70, maxLines = 3) }
        // The print is worked out here from what is shown, never taken from the desk's word.
        val print = SwarmFeed.print(r)
        if (!r.reversed && (r.outcome == "kept" || r.outcome == "undone" || r.outcome == "held")) {
            MuInput(why, { why = it }, Modifier.fillMaxWidth(), placeholder = "Why (the advisor reads it next time)", dense = true)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MuButton("Agree", { send(RemoteMessage.SwarmReverse(c.id, r.n, "agree", "", print, sampled = r.n in c.spot), r.title) }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
                if (r.outcome == "kept") MuButton("Undo", { send(RemoteMessage.SwarmReverse(c.id, r.n, "undo", why.trim(), print, sampled = r.n in c.spot), r.title) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
                else MuButton("Keep", { send(RemoteMessage.SwarmReverse(c.id, r.n, "keep", why.trim(), print, sampled = r.n in c.spot), r.title) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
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
        Small("Nothing waits for you.")
        return
    }
    held.forEach { r ->
        Body("${r.n}. ${r.title}", maxLines = 2)
        r.reasons.take(2).forEach { Small("– $it", color = Mu.colors.ink70, maxLines = 2) }
    }
    val titles = held.joinToString("\n") { "${it.n}. ${it.title}" }
    val print = SwarmFeed.batchPrint(held)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        MuButton("Keep these ${held.size}", { send(RemoteMessage.SwarmReverseBatch(c.id, held.map { it.n }, "keep", print = print, sampled = held.map { it.n }.filter { it in c.spot }), titles) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
        MuButton("Undo these ${held.size}", { send(RemoteMessage.SwarmReverseBatch(c.id, held.map { it.n }, "undo", print = print, sampled = held.map { it.n }.filter { it in c.spot }), titles) }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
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
