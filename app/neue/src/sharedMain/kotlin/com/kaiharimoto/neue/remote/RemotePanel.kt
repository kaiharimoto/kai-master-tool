package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.feedback.Feedback as FeedbackTaps
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import androidx.compose.runtime.produceState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.Schedules as ScheduleCards
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.MuSwitch
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.launch

/**
 * The phone's view of the desk (O.3e; `O.md` §10.1): the crews as the desk's panel folds them, each task's Stop and the
 * crew's; the questions waiting, answered yes, no or assume; a Start under a profile saved on the desk, with its minutes;
 * the schedules' pause, resume and confirm. Every yes goes through the phone's own prompt first ([PhoneRemote.send]).
 * Open while [AiState.remoteOpen]; the line is held only while it is.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RemotePanel(ai: AiState) {
    if (!ai.remoteOpen) return
    val remote = ai.phoneRemote ?: return
    val c = Mu.colors
    val scope = rememberCoroutineScope()
    // On screen it is watched; closed, the line is kept only while the desk has something going, told by notifications.
    LaunchedEffect(Unit) {
        remote.watching = true
        remote.watched()
        if (!remote.connected) remote.connect()
    }
    DisposableEffect(Unit) { onDispose { remote.closed() } }
    // With no line to the desk, the same actions go as signed letters through sync (2026-12), the desk's feed as it last wrote it.
    // Read on IO, never in composition (the re-check of f3caf14a): its size, its seal, then its words.
    val fromSync by produceState<PhoneRemote.Synced?>(null, remote.connected, remote.busy) {
        value = if (remote.connected) null else withContext(Dispatchers.IO) { remote.synced() }
    }
    val replies by produceState(emptyList<RemoteMail.Reply>(), remote.connected, remote.busy) {
        value = if (remote.connected) emptyList() else withContext(Dispatchers.IO) { remote.syncedReplies() }
    }
    val synced = fromSync?.feed
    val send: (RemoteMessage, String) -> Unit = { m, asked ->
        scope.launch { if (remote.connected) remote.send(m, System.currentTimeMillis(), asked) else remote.sendBySync(m, System.currentTimeMillis(), asked) }
    }
    MuDialog(
        title = "Your desk",
        onDismiss = { ai.remoteOpen = false },
        width = 560.dp,
        description = if (remote.connected) "${ai.name}'s crews on your computer, live. Every yes asks you to unlock this phone first." else null,
        footer = {
            if (!remote.connected) MuButton("Try again", { scope.launch { remote.connect() } }, variant = BtnVariant.SUBTLE)
            MuButton("Close", { ai.remoteOpen = false }, variant = BtnVariant.PRIMARY)
        },
    ) {
        remote.note?.let { Small(it, color = c.ink) }
        fromSync?.problem?.let { Small(it, color = c.ink) }
        if (synced != null) {
            Small("Not reachable now: through sync instead. What you send is signed and taken at your desk's next sync; this is the desk as it last wrote.", color = c.ink70)
            replies.takeLast(3).forEach { r -> Small("Letter ${r.seq}: ${r.said}", color = c.ink70, maxLines = 2) }
        }
        val feed = remote.feed ?: synced
        if (remote.connected && feed == null) Small("Waiting for the desk…")
        if (feed != null) Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Questions(feed, remote.busy, send)
            Reviews(feed, remote.busy, send)
            Crews(feed, remote.busy, send)
            StartCrew(feed, remote.busy, send)
            Schedules(feed, remote.busy, send)
            feed.swarm?.let { SwarmSection(it, remote.busy, send) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Questions(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (feed.questions.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FieldLabel("Waiting for you")
        feed.questions.forEach { q ->
            // Shown whole, and the print worked out here from what is shown (the red team on 680dbe9c): never the desk's word for it.
            Body(q.title)
            if (q.tooLong) {
                Small(TOO_LONG)
                return@forEach
            }
            if (q.detail.isNotBlank()) Small(q.detail)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MuButton("Yes", { send(RemoteMessage.Answer(q.conversation, q.id, RemoteMessages.YES, print = RemoteMessages.print(q)), q.title) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
                MuButton("No", { send(RemoteMessage.Answer(q.conversation, q.id, RemoteMessages.NO), "") }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
                MuButton("Assume", { send(RemoteMessage.Answer(q.conversation, q.id, RemoteMessages.ASSUME), "") }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
            }
        }
    }
}

/**
 * The crews' changes waiting for Keep (2026-12): each read here and kept or undone one at a time, the phone's unlock showing
 * the change before it is signed. Nothing is kept by itself.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Reviews(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (feed.reviews.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FieldLabel("Changes waiting for your Keep", hint = "Each one signed after you unlock: nothing is kept by itself.")
        feed.reviews.forEach { r ->
            Body("${r.on} — ${r.summary}")
            if (r.tooLong) {
                Small(TOO_LONG)
                return@forEach
            }
            Small(r.who + if (r.outside) " · it read outside the app" else "")
            if (r.words.isNotBlank()) Small(r.words)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val asked = "${r.on}, ${r.summary}"
                MuButton("Keep", { send(RemoteMessage.Review(r.conversation, r.n, keep = true, print = RemoteMessages.print(r)), asked) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
                MuButton("Undo", { send(RemoteMessage.Review(r.conversation, r.n, keep = false, print = RemoteMessages.print(r)), asked) }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
                // One-tap feedback (AUTONOMY §3), signed like a Review: the person's word on the change, never a decision.
                MuButton("Good", { send(RemoteMessage.Feedback(r.conversation, r.n, FeedbackTaps.GOOD, print = RemoteMessages.print(r)), asked) }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
                MuButton("Not good", { send(RemoteMessage.Feedback(r.conversation, r.n, FeedbackTaps.NOT_GOOD, print = RemoteMessages.print(r)), asked) }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
            }
        }
    }
}

@Composable
private fun Crews(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FieldLabel("Crews")
        if (feed.crews.isEmpty()) Small("None running.")
        feed.crews.forEach { crew ->
            Body(crew.title + if (crew.over) " · over" else "")
            if (crew.limit.isNotBlank()) Small(crew.limit)
            crew.tasks.forEach { t ->
                val state = TaskState.entries.firstOrNull { it.name.lowercase() == t.state }
                Small("${t.role} · ${state?.word ?: t.state}" + if (t.progress.isNotBlank()) " · ${t.progress}" else "", maxLines = 2)
                if (t.report.isNotBlank()) Small(t.report, maxLines = 6)
                if (!crew.over && (state == TaskState.RUNNING || state == TaskState.QUEUED)) {
                    MuButton("Stop this ${t.role}", { send(RemoteMessage.Stop(crew.conversation, t.id), "") }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
                }
            }
            if (!crew.over) MuButton("Stop the crew", { send(RemoteMessage.Stop(crew.conversation), "") }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
        }
    }
}

@Composable
private fun StartCrew(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (feed.profiles.isEmpty()) return
    var profile by remember { mutableStateOf(feed.profiles.first()) }
    var minutes by remember(profile) { mutableStateOf(profile.minutes.toString()) }
    var brief by remember { mutableStateOf("") }
    // Nothing from outside the app (#78): the desk dialog's switch, signed with the rest of the start.
    var insideOnly by remember { mutableStateOf(false) }
    val m = minutes.toIntOrNull()
    val why = when {
        brief.isBlank() -> "Say what to do."
        m == null || m !in 1..CrewForm.MAX_MINUTES -> "Between 1 and ${CrewForm.MAX_MINUTES} minutes."
        else -> null
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FieldLabel("Start a crew", hint = "Under a profile saved on your desk; what it may do is set there.")
        Small(if (feed.deckName.isBlank()) "No deck is open on your desk." else "On ${feed.deckName}, the deck open on your desk.")
        MuSelect(profile, feed.profiles, { it.name }, { profile = it }, Modifier.fillMaxWidth())
        MuInput(brief, { brief = it.take(RemoteMessages.MOST / 2) }, Modifier.fillMaxWidth(), placeholder = "What to do")
        MuInput(minutes, { minutes = it.filter(Char::isDigit).take(4) }, placeholder = "minutes", mono = true)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MuSwitch(insideOnly, { insideOnly = it }, label = "Nothing from outside the app")
            Small("Nothing from outside the app")
        }
        why?.let { Small(it) }
        MuButton("Start", { send(RemoteMessage.Start(profile.name, brief.trim(), m ?: 0, deck = feed.deck, deckName = feed.deckName, insideOnly = insideOnly), ""); brief = "" }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy && why == null)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Schedules(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (feed.schedules.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FieldLabel("Schedules")
        feed.schedules.forEach { s ->
            // The schedule's whole card, and the print worked out from it here (the red team on 680dbe9c). A desk that sent no
            // schedule (older) offers nothing to sign.
            val whole = s.schedule
            if (s.tooLong) {
                Body(s.brief)
                Small(TOO_LONG)
                return@forEach
            }
            if (whole == null) {
                Body(s.brief)
                Small("Update Neue on your computer to act on this schedule from here.")
                return@forEach
            }
            val card = ScheduleCards.card(whole)
            val print = ScheduleCards.print(whole)
            Body(whole.brief)
            Small(card)
            Small(s.rhythm + (if (s.paused) " · paused" else "") + if (s.runsHere) "" else " · not confirmed on the desk")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val op = if (s.paused) "resume" else "pause"
                MuButton(op.replaceFirstChar(Char::uppercase), { send(RemoteMessage.Schedule(s.id, op, print), "") }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !busy)
                if (!s.runsHere) MuButton("Confirm", { send(RemoteMessage.Schedule(s.id, "confirm", print), card) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = !busy)
            }
        }
    }
}

/** Said on an item too long to show whole on the phone: it is never signed from here (the re-check of f3caf14a). */
private const val TOO_LONG = "Too long for the phone: open it on the desk."
