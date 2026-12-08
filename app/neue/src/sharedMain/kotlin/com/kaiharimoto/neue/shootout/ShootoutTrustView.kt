package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.shootout.bench.Behind
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutTrustWords
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.bench.TrustReport
import com.kaiharimoto.mastertool.core.shootout.teach.KindTrust
import com.kaiharimoto.mastertool.core.shootout.teach.Range
import com.kaiharimoto.mastertool.core.shootout.teach.RubricNotes
import com.kaiharimoto.mastertool.core.shootout.teach.Trust
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.startRubricInterview
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.NuGrid

// The trust panel and the rubric (Phase S stage 3, S.md §6½ "What the person sees"). Every number opens its trials.

/**
 * How far Ai is trusted on this matchup (design review, 1.1.6: the answer first). A headline sentence and the switch;
 * the kinds of hand, open first, each with its state and reason on its row; the person's own consistency, a warning
 * when it caps the bar; the bar and how sure counts, each explained; the audits; and the details — the data, Ai's
 * certainty, what its answers moved — in words, folded until asked for.
 */
@Composable
internal fun TrustDialog(h: NeueHolders) {
    val s = h.shootout
    val t = s.teach
    val c = Mu.colors
    val r = t.trust
    val phone = LocalPhone.current
    val name = h.ai.name
    MuDialog(
        title = "Trust",
        onDismiss = { t.trustOpen = false },
        width = 880.dp,
        description = "Which kinds of hand $name may judge for you on ${s.deckName} ${s.bench?.opponentName?.let { "against $it" } ?: "on its own"}, measured only on hands it never learned from.",
    ) {
        val settings = t.settings
        // One form (§6.13): the answer first, the switch, then TrustBody's parts, a line between each.
        Form {
            if (r == null) Working("Reading every answer kept")
            else Words(ShootoutTrustWords.headline(r.state, name), medium = true, maxLines = 4)
            Labelled("Judging alone") {
                Words("$name judges the open kinds alone, a share of them back to you blind", quiet = true)
                Toggle(settings.solo, { t.setSettings(settings.copy(solo = it)) }, Modifier.flushStart(), name = "Judging alone")
            }
            if (r != null) TrustBody(h, r, settings.bar, phone)
        }
    }
}

/** The form's parts after the switch, each a part of the dialog's form: no column of its own. */
@Composable
private fun TrustBody(h: NeueHolders, r: TrustReport, bar: Double, phone: Boolean) {
    val t = h.shootout.teach
    val settings = t.settings
    val name = h.ai.name
    var details by remember { mutableStateOf(false) }
    // The person is the ceiling (S.md §6¾): said first, in Medium when it caps the bar, since then no kind may ever open.
    r.state.selfAgree?.let { self ->
        Words(ShootoutTrustWords.ceiling(self, r.state.repeats, bar), medium = self < bar)
    }
    Labelled("Kinds of hand") {
        Words(ShootoutTrustWords.kindHelp(name), quiet = true)
        if (!phone) ScaleHead(bar)
        ShootoutTrustWords.ordered(r.state.kinds).forEach { k -> key(k.kind.key) { KindRow(h, k, bar, phone) } }
    }
    Labelled("Your bar") {
        SettingRow(
            control = { Choice.menu(settings.bar, Trust.BARS, { ShootoutTrustWords.pct(it) }, { t.setSettings(settings.copy(bar = it)) }, name = "Your bar") },
            help = ShootoutTrustWords.barHelp(name),
        )
    }
    Labelled("Sure from") {
        SettingRow(
            control = { Choice.menu(settings.sure, SURE, { ShootoutTrustWords.pct(it) }, { t.setSettings(settings.copy(sure = it)) }, name = "Sure from") },
            help = ShootoutTrustWords.sureHelp(name),
        )
    }
    Labelled("Audits") {
        val missed = r.state.audits.count { !it.agrees }
        Words("${r.state.audits.size} of $name's solo hands came back to you blind; $missed missed. Two misses beyond what a kind's range allows close it until it is earned again.")
        r.state.kinds.filter { it.closedAt != null }.forEach { k -> Words("Closed by its audits: ${k.kind.words}.") }
    }
    Action(if (details) "Hide the details" else "Details: the data, its certainty, what its answers moved", { details = !details }, Modifier.flushStart())
    if (details) Details(h, r)
}

/** A setting of the gate, its control and its one line of why, side by side (stacked on a phone). */
@Composable
private fun SettingRow(control: @Composable () -> Unit, help: String) {
    if (LocalPhone.current) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            control()
            Words(help, quiet = true)
        }
    } else {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            control()
            Words(help, Modifier.weight(1f), quiet = true)
        }
    }
}

/** The data, Ai's certainty and what its answers moved, in words (no Brier, no `said · agreed` rows). */
@Composable
private fun Details(h: NeueHolders, r: TrustReport) {
    val name = h.ai.name
    // Parts of the dialog's form, like TrustBody's: no column of their own.
    Labelled("The data") {
        Words(ShootoutTrustWords.shareWords(r, name))
        Words("$name: ${ShootoutTrustWords.lean(r.aiLean)}.")
        r.seenLean?.let { Words("Your answers after seeing $name's: ${ShootoutTrustWords.lean(it)}. One of them is worth ${"%.1f".format(r.seenWeight ?: 0.0)} of a blind one.") }
        val seen = r.state.seen
        if (seen.sameSeen != null && seen.sameBlind != null) {
            Words("Seeing its answer first, you give that very answer about ${ShootoutWords.inTen(seen.sameSeen!!)} times; blind, about ${ShootoutWords.inTen(seen.sameBlind!!)}.")
        }
    }
    val cal = r.state.calibration
    if (cal.n > 0) {
        Labelled("Its certainty") {
            Words(ShootoutTrustWords.certainty(cal))
            cal.bins.filter { it.n > 0 }.forEach { b -> key(b.from) { Words(ShootoutTrustWords.certaintyBin(b)) } }
        }
    }
    Moved(h, r)
}

/** The bars' scale, once over the rows: 50% at the left, 100% at the right, and the tick that is the person's bar. */
@Composable
private fun ScaleHead(bar: Double) {
    val c = Mu.colors
    Row(Modifier.fillMaxWidth().padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.weight(1f))
        Box(Modifier.width(NUMBER_COLUMN))
        // Two lines, so the bar's word never sits on the ends' figures: 50% and 100% over "your bar" under its tick.
        Box(Modifier.width(BAR_WIDTH).height(30.dp)) {
            Label("50%", Modifier.align(Alignment.TopStart), quiet = true)
            Label("100%", Modifier.align(Alignment.TopEnd), quiet = true)
            val x = BAR_WIDTH * ((bar - 0.5) / 0.5).coerceIn(0.0, 1.0).toFloat()
            Label("your bar", Modifier.align(Alignment.BottomStart).offset(x = (x - BAR_WORD / 2).coerceIn(0.dp, BAR_WIDTH - BAR_WORD)))
        }
        Box(Modifier.width(STATE_COLUMN))
    }
}

private val NUMBER_COLUMN = 96.dp
private val BAR_WIDTH = 160.dp
private val STATE_COLUMN = 250.dp

/** About how wide "your bar" is in micro caps, to centre it on the tick. */
private val BAR_WORD = 56.dp

/** A kind's row: its words, its agreement with the range drawn in ink, the hands behind it, its state and why. */
@Composable
private fun KindRow(h: NeueHolders, k: KindTrust, bar: Double, phone: Boolean) {
    val s = h.shootout
    val c = Mu.colors
    val share = k.share
    val number: @Composable () -> Unit = {
        if (share != null) {
            Number("${ShootoutTrustWords.pct(share)} of ${k.pairs.toInt()}", "The hands behind it") { s.behind = Behind.Kind(k.kind.key) }
        } else {
            Label("–", quiet = true)
        }
    }
    val state: @Composable (Modifier) -> Unit = { m ->
        Row(m, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(ShootoutTrustWords.status(k), quiet = !(k.open))
            ShootoutTrustWords.reason(k, bar)?.let { Words(it, quiet = true, maxLines = 1) }
        }
    }
    Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit)) {
        if (phone) {
            Words(k.kind.words.replaceFirstChar { it.uppercase() }, maxLines = 2)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                number()
                Box(Modifier.weight(1f).height(14.dp)) { AgreementBar(k.range, k.sureRange, bar) }
            }
            state(Modifier)
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Words(k.kind.words.replaceFirstChar { it.uppercase() }, Modifier.weight(1f), maxLines = 1)
                Box(Modifier.width(NUMBER_COLUMN)) { number() }
                Box(Modifier.width(BAR_WIDTH).height(14.dp)) { AgreementBar(k.range, k.sureRange, bar) }
                state(Modifier.width(STATE_COLUMN))
            }
        }
        if (k.audits > 0) Action("${k.audits} audit${if (k.audits == 1) "" else "s"} · ${k.misses} missed", { s.behind = Behind.Kind(k.kind.key, audits = true) }, Modifier.flushStart(), goes = true)
    }
}

/**
 * Agreement in ink: 50% to 100% across (the scale's head names both ends and the bar's tick); the range thin, the range
 * on the hands Ai was sure of thick, the person's bar a tick that the thick range's left end must clear.
 */
@Composable
private fun AgreementBar(all: Range, sure: Range, bar: Double) {
    val c = Mu.colors
    Box(
        Modifier.fillMaxWidth().height(14.dp).drawBehind {
            val w = size.width
            val mid = size.height / 2
            fun x(v: Double) = (((v - 0.5) / 0.5).coerceIn(0.0, 1.0) * w).toFloat()
            drawLine(c.ink12, Offset(0f, mid), Offset(w, mid), 1.dp.toPx())
            drawLine(c.ink45, Offset(x(all.lower), mid), Offset(x(all.upper), mid), 1.dp.toPx())
            if (sure.upper > sure.lower) drawLine(c.ink, Offset(x(sure.lower), mid), Offset(x(sure.upper), mid), 3.dp.toPx())
            val b = x(bar)
            drawRect(c.ink, Offset(b - 0.5.dp.toPx(), 0f), Size(1.dp.toPx(), size.height))
        },
    )
}

/** What Ai's answers moved: each card's worth with them and without, the largest first; a large change is flagged. */
@Composable
private fun Moved(h: NeueHolders, r: TrustReport) {
    val s = h.shootout
    Labelled("What ${h.ai.name}'s answers moved") { if (r.moved.isEmpty()) Words("Nothing yet: no answer of ${h.ai.name}'s is in the ratings.") else MovedRows(h, r) }
}

@Composable
private fun MovedRows(h: NeueHolders, r: TrustReport) {
    val s = h.shootout
    Words("Each card's worth per copy with ${h.ai.name}'s answers and without them, in points. A change past the card's own range without them is marked for a look.", quiet = true)
    r.moved.take(8).forEach { m ->
        key(m.card, m.stratum) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                Words(s.card(m.card)?.name ?: "#${m.card}", Modifier.weight(1f), maxLines = 1)
                Words(ShootoutWords.stratum(m.stratum), quiet = true, maxLines = 1)
                Number(ShootoutWords.points(m.with.value), "Its hands") { s.behind = Behind.Card(m.card, m.stratum) }
                Words("without ${ShootoutWords.points(m.without.value)}", quiet = true, maxLines = 1)
                Box(Modifier.width(40.dp)) { if (m.flagged) Label("Look") }
            }
        }
    }
    Action("Every answer of ${h.ai.name}'s", { s.behind = Behind.Ai }, Modifier.flushStart(), goes = true)
}

private val SURE = listOf(0.7, 0.8, 0.9)

/** The rubric: how the person judges this matchup, the notes that keep coming back, and the interview that writes it. */
@Composable
internal fun RubricDialog(h: NeueHolders) {
    val s = h.shootout
    val t = s.teach
    val c = Mu.colors
    val target = s.rubricTarget()
    val entries = remember(s.rubricText) { s.rubricText?.let { AiMemory.parse(it).entries }.orEmpty() }
    val themes = remember(s.log?.notes) { RubricNotes.recurring(s.log?.notes.orEmpty()) }
    var draft by remember { mutableStateOf("") }
    MuDialog(
        title = "Rubric",
        onDismiss = { t.rubricOpen = false },
        width = 720.dp,
        description = "How you judge ${s.deckName} ${target?.opponentName?.let { "against $it" } ?: "on its own"}, in rules ${h.ai.name} is handed with every hand. Written in the interview and from your notes; yours to change.",
        footer = {
            Action("Done", { t.rubricOpen = false })
            Action("Start the interview", { t.rubricOpen = false; h.ai.startRubricInterview() }, primary = true, opens = true)
        },
    ) {
        Form {
            Labelled("Rules") {
                if (entries.isEmpty()) Words("No rules yet. The interview writes them with you; a note that keeps coming back can become one.", quiet = true)
                entries.forEach { e ->
                    key(e) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                            Words(e, Modifier.weight(1f))
                            Action("Remove", { s.removeRubricEntry(e) })
                        }
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2), verticalAlignment = Alignment.Bottom) {
                Field(draft, { draft = it }, Modifier.weight(1f), label = "A rule of yours", placeholder = "In a line", onSubmit = { if (draft.isNotBlank()) { s.addRubricEntry(draft.trim()); draft = "" } })
                Action("Add rule", { s.addRubricEntry(draft.trim()); draft = "" }, enabled = draft.isNotBlank(), reason = "Write a rule first")
            }
            if (themes.isNotEmpty()) {
                Labelled("From your notes") {
                    themes.forEach { theme ->
                        key(theme.word) {
                            Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit)) {
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                                    Words("“${theme.word}” · ${ShootoutWords.hands(theme.notes.size)}", Modifier.weight(1f), medium = true, maxLines = 1)
                                    Action("Turn the latest into a rule", { s.addRubricEntry(theme.notes.maxBy { it.at }.text) })
                                }
                                theme.notes.takeLast(3).forEach { n -> Words(n.text, quiet = true, maxLines = 2) }
                            }
                        }
                    }
                }
            }
        }
    }
}
