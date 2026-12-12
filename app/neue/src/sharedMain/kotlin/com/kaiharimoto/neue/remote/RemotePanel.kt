package com.kaiharimoto.neue.remote

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Alignment
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback as FeedbackTaps
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import androidx.compose.runtime.produceState
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.Schedules as ScheduleCards
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Toggle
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
    val fromSync by produceState<PhoneRemote.Synced?>(null, remote.connected, remote.busy, ai.bookVersion) {
        value = if (remote.connected) null else withContext(Dispatchers.IO) { remote.synced() }
    }
    val replies by produceState(emptyList<RemoteMail.Reply>(), remote.connected, remote.busy, ai.bookVersion) {
        value = if (remote.connected) emptyList() else withContext(Dispatchers.IO) { remote.syncedReplies() }
    }
    val synced = fromSync?.feed
    val send: (RemoteMessage, String) -> Unit = { m, asked ->
        scope.launch {
            if (remote.connected) remote.send(m, System.currentTimeMillis(), asked)
            else if (remote.sendBySync(m, System.currentTimeMillis(), asked) && ai.h.sync.prefs.auto) ai.h.sync.syncNow(quiet = true)
        }
    }
    NuDialog(
        title = "Your desk",
        onDismiss = { ai.remoteOpen = false },
        width = 560.dp,
        description = if (remote.connected) "${ai.name}'s swarms on your computer, live. Every yes asks you to unlock this phone first." else null,
        footer = {
            Action("Close", { ai.remoteOpen = false })
            if (!remote.connected) Action("Try again", { scope.launch { remote.connect() } }, primary = true)
        },
    ) {
        // One form (§6.13): what the line says, then a section a part, a line apart.
        Form {
            remote.note?.let { Words(it, medium = true) }
            fromSync?.problem?.let { Words(it, medium = true) }
            if (synced != null) {
                Column {
                    Words("Not reachable now: through sync instead. What you send is signed and taken at your desk's next sync; this is the desk as it last wrote.", quiet = true)
                    replies.takeLast(3).forEach { r -> Words("Letter ${r.seq}: ${r.said}", maxLines = 2) }
                }
            }
            val feed = remote.feed ?: synced
            if (remote.connected && feed == null) Working("Waiting for the desk")
            if (feed != null) {
                Questions(feed, remote.busy, send)
                Reviews(feed, remote.busy, send)
                Crews(feed, remote.busy, send)
                StartCrew(feed, remote.busy, send)
                Schedules(feed, remote.busy, send)
                feed.swarm?.let { SwarmSection(it, remote.busy, send) }
            }
        }
    }
}

// Each section below is a part of the panel's form: a Label over it, its items a line apart's half (a unit), each item's
// actions flush on the line under its words, the one that signs last. No `return@forEach` out of a composable's inline
// lambda (NonLocalReturnTest): an item too long to show is an else.

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Questions(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (feed.questions.isEmpty()) return
    Labelled("Waiting for you") {
        feed.questions.forEach { q ->
            Column(Modifier.padding(vertical = NuGrid.unit)) {
                // Shown whole, and the print worked out here from what is shown (the red team on 680dbe9c): never the desk's word for it.
                Words(q.title, medium = true)
                if (q.tooLong) {
                    Words(TOO_LONG, quiet = true)
                } else {
                    if (q.detail.isNotBlank()) Words(q.detail)
                    FlowRow(Modifier.flushStart()) {
                        Action("No", { send(RemoteMessage.Answer(q.conversation, q.id, RemoteMessages.NO), "") }, enabled = !busy)
                        Action("Assume", { send(RemoteMessage.Answer(q.conversation, q.id, RemoteMessages.ASSUME), "") }, enabled = !busy)
                        Action("Yes", { send(RemoteMessage.Answer(q.conversation, q.id, RemoteMessages.YES, print = RemoteMessages.print(q)), q.title) }, primary = true, enabled = !busy)
                    }
                }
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
    Labelled("Changes waiting for your Keep") {
        Words("Each one signed after you unlock: nothing is kept by itself.", quiet = true)
        feed.reviews.forEach { r ->
            Column(Modifier.padding(vertical = NuGrid.unit)) {
                Words("${r.on} — ${r.summary}", medium = true)
                if (r.tooLong) {
                    Words(TOO_LONG, quiet = true)
                } else {
                    Words(r.who + if (r.outside) " · it read outside the app" else "", quiet = true)
                    if (r.words.isNotBlank()) Words(r.words)
                    FlowRow(Modifier.flushStart()) {
                        val asked = "${r.on}, ${r.summary}"
                        Action("Undo", { send(RemoteMessage.Review(r.conversation, r.n, keep = false, print = RemoteMessages.print(r)), asked) }, enabled = !busy)
                        // One-tap feedback (AUTONOMY §3), signed like a Review: the person's word on the change, never a decision.
                        Action("Good", { send(RemoteMessage.Feedback(r.conversation, r.n, FeedbackTaps.GOOD, print = RemoteMessages.print(r)), asked) }, enabled = !busy)
                        Action("Not good", { send(RemoteMessage.Feedback(r.conversation, r.n, FeedbackTaps.NOT_GOOD, print = RemoteMessages.print(r)), asked) }, enabled = !busy)
                        Action("Keep", { send(RemoteMessage.Review(r.conversation, r.n, keep = true, print = RemoteMessages.print(r)), asked) }, primary = true, enabled = !busy)
                    }
                }
            }
        }
    }
}

@Composable
private fun Crews(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    Labelled("Swarms") {
        if (feed.crews.isEmpty()) Words("None running.", quiet = true)
        feed.crews.forEach { crew ->
            Column(Modifier.padding(vertical = NuGrid.unit)) {
                Words(crew.title + if (crew.over) " · over" else "", medium = true)
                if (crew.limit.isNotBlank()) Words(crew.limit, quiet = true)
                crew.tasks.forEach { t ->
                    val state = TaskState.entries.firstOrNull { it.name.lowercase() == t.state }
                    Words("${t.role} · ${state?.word ?: t.state}" + if (t.progress.isNotBlank()) " · ${t.progress}" else "", maxLines = 2)
                    if (t.report.isNotBlank()) Words(t.report, quiet = true, maxLines = 6)
                    if (!crew.over && (state == TaskState.RUNNING || state == TaskState.QUEUED)) {
                        Action("Stop this ${t.role}", { send(RemoteMessage.Stop(crew.conversation, t.id), "") }, Modifier.flushStart(), enabled = !busy)
                    }
                }
                if (!crew.over) Action("Stop the swarm", { send(RemoteMessage.Stop(crew.conversation), "") }, Modifier.flushStart(), enabled = !busy)
            }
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
    Labelled("Start a swarm") {
        Words("Under a profile saved on your desk; what it may do is set there.", quiet = true)
        Words(if (feed.deckName.isBlank()) "No deck is open on your desk." else "On ${feed.deckName}, the deck open on your desk.")
        Choice.menu(profile, feed.profiles, { it.name }, { profile = it }, name = "Profile")
        Field(brief, { brief = it.take(RemoteMessages.MOST / 2) }, Modifier.fillMaxWidth(), label = "What to do")
        // Nothing from outside the app (IMPROVEMENTS #74): the desk holds it in code for the crew and every agent. A word that
        // stays on (NEUE-UI §6.5), Medium while on.
        Toggle(insideOnly, { insideOnly = it }, Modifier.flushStart(), name = "Nothing from outside the app", bar = true)
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Field(minutes, { minutes = it.filter(Char::isDigit).take(4) }, Modifier.width(96.dp), label = "Minutes")
            Action("Start the swarm", { send(RemoteMessage.Start(profile.name, brief.trim(), m ?: 0, deck = feed.deck, deckName = feed.deckName, insideOnly = insideOnly), ""); brief = "" }, primary = true, enabled = !busy && why == null, reason = why)
        }
        why?.let { Words(it, quiet = true) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Schedules(feed: RemoteFeed, busy: Boolean, send: (RemoteMessage, String) -> Unit) {
    if (feed.schedules.isEmpty()) return
    Labelled("Schedules") {
        feed.schedules.forEach { s ->
            // The schedule's whole card, and the print worked out from it here (the red team on 680dbe9c). A desk that sent no
            // schedule (older) offers nothing to sign.
            val whole = s.schedule
            Column(Modifier.padding(vertical = NuGrid.unit)) {
                when {
                    s.tooLong -> {
                        Words(s.brief, medium = true)
                        Words(TOO_LONG, quiet = true)
                    }
                    whole == null -> {
                        Words(s.brief, medium = true)
                        Words("Update Neue on your computer to act on this schedule from here.", quiet = true)
                    }
                    else -> {
                        val card = ScheduleCards.card(whole)
                        val print = ScheduleCards.print(whole)
                        Words(whole.brief, medium = true)
                        Words(card)
                        Words(s.rhythm + (if (s.paused) " · paused" else "") + if (s.runsHere) "" else " · not confirmed on the desk", quiet = true)
                        FlowRow(Modifier.flushStart()) {
                            val op = if (s.paused) "resume" else "pause"
                            Action(op.replaceFirstChar(Char::uppercase), { send(RemoteMessage.Schedule(s.id, op, print), "") }, enabled = !busy)
                            if (!s.runsHere) Action("Confirm", { send(RemoteMessage.Schedule(s.id, "confirm", print), card) }, primary = true, enabled = !busy)
                        }
                    }
                }
            }
        }
    }
}

/** Said on an item too long to show whole on the phone: it is never signed from here (the re-check of f3caf14a). */
private const val TOO_LONG = "Too long for the phone: open it on the desk."
