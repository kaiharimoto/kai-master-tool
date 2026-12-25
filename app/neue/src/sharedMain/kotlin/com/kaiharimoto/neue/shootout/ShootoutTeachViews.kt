package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutTrustWords
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.shootout.teach.HandKind
import com.kaiharimoto.mastertool.core.shootout.teach.StepState
import com.kaiharimoto.mastertool.core.shootout.teach.TeachAction
import com.kaiharimoto.mastertool.core.shootout.teach.TeachModes
import com.kaiharimoto.mastertool.core.shootout.teach.TeachStep
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.avatar.AiName
import com.kaiharimoto.neue.ai.startRubricInterview
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.Nu

// Teaching Ai on Shootout (Phase S stage 3, S.md §6½): the setup's choice of how, the line over a trial, Ai's answer in
// supervised mode, its one question in apprentice mode, and the calibration set's exam. Words only; nothing moves.

/** The keys a row names, read from the table so the words can never drift from the keys. */
private fun key(action: DeskAction, fallback: String) = DeskShortcuts.chordFor(action)?.let(DeskShortcuts::kbd) ?: fallback

/**
 * Teaching Ai on the setup, as four numbered steps with their state (kai's choice, 1.1.8): `01` Calibration set → `02`
 * Apprentice → `03` Supervised → `04` Ai judges alone, read from the matchup's trials by `TeachSteps`. The next step is
 * marked; its action is the page's one primary button, in the setup's action row ([SetupActions]), and every other step
 * keeps a small button of its own, so a step can be run again or taken out of order. The switch for judging alone and the
 * bar live in the trust panel alone (design review, 1.1.6); the interview is a link. Shown only once [Shootouts.teachShown].
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun TeachSetup(h: NeueHolders) {
    val s = h.shootout
    val t = s.teach
    if (!h.ai.enabled) return
    val progress = t.progress
    val next = progress?.next
    val busy = s.thinking || t.examRunning
    Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label("Teach")
            AiName(h.ai.name, Nu.colors.ink)
        }
        Words("Four steps, in order. ${h.ai.name} learns from your answers and is measured against them; you stay the judge.")
        if (progress == null) {
            Working("Reading what ${h.ai.name} has learned")
        } else {
            // The steps on lines, no rules between them (§6.13).
            Column(Modifier.fillMaxWidth()) {
                progress.steps.forEach { step ->
                    key(step.number) {
                        StepRow(step, isNext = step === next, enabled = !busy, reason = if (t.examRunning) "${h.ai.name} is sitting its exam" else null) {
                            // The fourth step's own button is always the trust panel, where judging alone is switched on.
                            t.act(if (step.number == 4) TeachAction.TRUST else step.action)
                        }
                    }
                }
            }
        }
        t.problem?.let { Words(it, medium = true) }
        FlowRow(
            Modifier.flushStart(),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Action("Tell ${h.ai.name} how you judge (interview)", { h.ai.startRubricInterview() }, goes = true)
            Action("The rubric", { t.rubricOpen = true }, opens = true)
        }
    }
}

/**
 * One step: its numeral, name and state in a word, the counts under them; the next step marked "Next" (its action is the
 * page's primary button, below), every other step a small button of its own.
 */
@Composable
private fun StepRow(step: TeachStep, isNext: Boolean, enabled: Boolean, reason: String?, onAct: () -> Unit) {
    val phone = LocalPhone.current
    Row(
        Modifier.fillMaxWidth().padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (phone) 12.dp else 16.dp),
    ) {
        Label(step.number.toString().padStart(2, '0'), quiet = !isNext)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                // The next step is "this one": its name in Medium and "Next" in ink, no inverted tag.
                Words(step.name, Modifier.weight(1f, fill = false), medium = isNext, maxLines = 1)
                if (isNext) Label("Next") else Label(step.status, quiet = step.state == StepState.NOT_STARTED)
            }
            Words(step.words, maxLines = 2)
        }
        if (!isNext) Action(shortLabel(step), onAct, enabled = enabled, reason = reason)
    }
}

/** A step's own button, short enough to stand beside it at 360 dp. */
private fun shortLabel(step: TeachStep): String = when {
    step.number == 4 -> "Trust"
    step.action == TeachAction.EXAM -> "Exam"
    step.action == TeachAction.CALIBRATION && step.state == StepState.DONE -> "New set"
    step.state == StepState.NOT_STARTED -> "Begin"
    step.state == StepState.IN_PROGRESS -> "Continue"
    else -> "Again"
}

/**
 * The setup's actions (kai's choice, 1.1.8): the next step's action as the page's one primary button while teaching is
 * offered and a step is left, with **Begin a session** — you judge, Ai not asked — beside it; otherwise Begin a session is
 * the primary. `Enter` is always Begin a session, so a key never starts spending Ai's requests.
 */
@Composable
internal fun SetupActions(h: NeueHolders, teaching: Boolean) {
    val s = h.shootout
    val t = s.teach
    val exam = t.examRunning
    val next = if (teaching && h.ai.enabled) t.progress?.next else null
    val reason = if (exam) "${h.ai.name} is sitting its exam" else null
    // The one to press stands last (§6.2): the next step's action while there is one, else Begin a session.
    FlowRow(
        Modifier.flushStart(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Action(
                "Begin a session", { t.begin(ShootoutTeach.Mode.JUDGE) },
                primary = next == null,
                enabled = !s.thinking && !exam, reason = reason,
            )
            KeyCap(keyOf(DeskAction.SHOOTOUT_START, "Enter"))
        }
        if (next != null) {
            Action(next.label, { t.act(next.action) }, primary = true, enabled = !s.thinking && !exam, reason = reason)
        }
    }
}

/** The line over a trial: how this session teaches, and what Ai has done alone. The note on the last hand is not here where it is [folded] away with the reasons. */
@Composable
internal fun TeachBanner(h: NeueHolders, folded: Boolean) {
    val s = h.shootout
    val t = s.teach
    if (!h.ai.enabled) return
    val parts = mutableListOf<String>()
    // The calibration set's progress is the progress line's own (design review, 1.1.6); here only that it is blind.
    if (t.set != null) parts += "Calibration set · judged blind"
    if (t.mode == ShootoutTeach.Mode.APPRENTICE) parts += "Apprentice · ${h.ai.name} is predicting silently"
    if (t.mode == ShootoutTeach.Mode.SUPERVISED) parts += "You see ${h.ai.name}'s answer first, so your answers count a little less"
    if (t.solo > 0 || t.audits > 0) parts += "${h.ai.name} judged ${t.solo} alone · ${t.audits} back to you"
    if (t.routing) parts += "${h.ai.name} is judging a hand of a kind it has earned"
    if (s.proposal != null && s.teach.modeFor(s.proposal!!) == TeachModes.AUDIT) parts += "An audit: ${h.ai.name} judged this hand; you judge it blind"
    val notes = t.lastAnswered != null && !folded
    if (parts.isEmpty() && !notes) return
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Words(parts.joinToString(" · "), Modifier.weight(1f), quiet = true, maxLines = 2)
        if (notes && t.ask == null) Action("Note on the last hand", t::noteOnLast, opens = true)
    }
}

/**
 * Supervised: Ai's answer and its reason, taken with a key or corrected by any answer. One fixed height whether it is
 * judging or has answered, so the hands never move when the answer lands; its box on the scale is marked too, and how
 * sure it is is said in words, so "%" stays the win chance's (design review, 1.1.6).
 */
@Composable
internal fun VerdictBox(h: NeueHolders, alone: Boolean) {
    val t = h.shootout.teach
    if (t.mode != ShootoutTeach.Mode.SUPERVISED || !h.ai.enabled) return
    val phone = LocalPhone.current
    val v = t.verdict
    // One fixed height, no box round it: Ai's name heads it, its answer in Medium.
    Box(Modifier.fillMaxWidth().height(if (phone) VERDICT_PHONE else VERDICT_DESK).padding(vertical = 8.dp)) {
        when {
            v != null -> {
                val said = v.answer?.let { "${if (phone) "" else "${ShootoutWords.keyOf(it)} · "}${ShootoutWords.label(it, alone)}" }
                    ?: v.prefersLeft?.let { if (it) "← the left hand" else "the right hand →" } ?: "?"
                val sure = v.verdict.sure?.let(ShootoutWords::certainty)
                Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        AiName(h.ai.name, Nu.colors.ink)
                        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                            Words("says $said", Modifier.weight(1f, fill = false), medium = true, maxLines = 1)
                            sure?.let { Words(it, quiet = true, maxLines = 1) }
                        }
                        Action("Accept", t::accept, primary = true)
                        if (!phone) Keys(key(DeskAction.SHOOTOUT_ACCEPT, "Space"))
                    }
                    v.verdict.why?.let { Words("“$it”", maxLines = 2) }
                }
            }
            t.judging -> Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                Words("${h.ai.name} is judging this hand. Answer whenever you like: an answer before it lands is blind.", Modifier.weight(1f), maxLines = 3)
            }
            else -> Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                Words(t.trouble ?: "${h.ai.name} has no answer for this hand.", Modifier.weight(1f), quiet = true, maxLines = 3)
            }
        }
    }
}

/** The verdict strip's one height, waiting or answered: the Accept row and two lines of reason. */
private val VERDICT_DESK = 76.dp
private val VERDICT_PHONE = 92.dp

/** Ai's one question about the hand just answered, or the person's own note on it: the answer is a note on that trial. */
@Composable
internal fun AskCard(h: NeueHolders) {
    val t = h.shootout.teach
    val a = t.ask ?: return
    // A question asked of the person: its words in Medium, its field and presses under it; no box round it.
    Column(
        Modifier.fillMaxWidth().padding(vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (a.question != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                AiName(h.ai.name, Nu.colors.ink)
                Label("asks about the hand you just answered", Modifier.weight(1f, fill = false), quiet = true)
            }
            a.shown?.let { AskedHand(h, it) }
            if (a.aiSaid != null && a.youSaid != null) Words("It said ${a.aiSaid}; you said ${a.youSaid}.")
            Words(a.question, medium = true)
        } else {
            Label("A note on the hand you just answered")
            a.shown?.let { AskedHand(h, it) }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Field(t.draft, { t.draft = it }, Modifier.weight(1f), placeholder = if (a.question != null) "Your answer, in a line" else "What decided it", onSubmit = t::sendNote)
            Action(if (a.question != null) "Skip" else "Cancel", t::skipAsk)
            Action("Keep", t::sendNote, primary = true, enabled = t.draft.isNotBlank(), reason = "Write a line first")
        }
        Words("It goes with that hand into the examples ${h.ai.name} is shown; notes that keep coming back are offered for the rubric.", quiet = true)
    }
}

/**
 * The hand a question or a note is about, as it was kept (kai's choice, 1.1.8): the next hand is already on screen, so the
 * one asked about stands in the card as small card art — its situation, their hand when it was a matchup, then yours (or
 * the two of a comparison) — and nobody answers from memory. Hovering a card reads it, as on the trial.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AskedHand(h: NeueHolders, t: StoredTrial) {
    val s = h.shootout
    val phone = LocalPhone.current
    val width = if (phone) ASKED_PHONE else ASKED_DESK
    val stratum = Stratum.entries.firstOrNull { it.name == t.stratum }
    val strips = buildList {
        t.opponent?.let { add("Their hand" to (it to t.theirTurnDraw)) }
        if (t.kind == StoredTrial.COMPARE) {
            add("This hand" to (t.left to null))
            add("Or this hand" to (t.right to null))
        } else {
            add("Your hand" to (t.hand to t.turnDraw))
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        stratum?.let { Words(ShootoutWords.situation(it, s.bench?.opponentName)) }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(if (phone) 12.dp else 24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            strips.forEach { (words, hand) ->
                key(words) {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Label(words)
                        Row(horizontalArrangement = Arrangement.spacedBy(if (phone) 3.dp else 4.dp)) {
                            asked(hand.first, hand.second).forEachIndexed { i, (id, draw) ->
                                key(i, id) { HandCard(h, id, width, if (draw) "Draw" else null) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** A kept hand in the order it was shown: the turn's draw, when it is one of the hand, last and marked. */
private fun asked(hand: List<Int>, draw: Int?): List<Pair<Int, Boolean>> {
    if (draw == null || draw !in hand) return hand.map { it to false }
    val rest = hand.toMutableList().apply { remove(draw) }
    return rest.map { it to false } + (draw to true)
}

/** The asked-about hand's card width: small, so the card stays a card over the scale. */
private val ASKED_DESK = 44.dp

// On a phone their hand and yours stand side by side at 411 dp and wrap at 360, so the trial keeps its room.
private val ASKED_PHONE = 26.dp

/**
 * A calibration set done: Ai's exam on it, as it goes and when it is done. The agreement is the page's figure, and the
 * next step — an apprentice session — its first action, the trust panel beside it (design review, 1.1.6).
 */
@Composable
internal fun ExamView(h: NeueHolders) {
    val s = h.shootout
    val t = s.teach
    val e = t.exam
    val phone = LocalPhone.current
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = if (phone) 16.dp else 32.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                AiName(h.ai.name, Nu.colors.ink)
                Title("The first exam")
            }
            Words("${h.ai.name} answers the calibration set you just judged, each hand blind: shown only the hands you had answered before it, your rubric and the model as it stood before the set. Agreement is counted within one step of your answer.")
        }
        when {
            e == null -> Words("No calibration set to answer.")
            e.problem != null -> Words(e.problem, medium = true)
            !e.finished -> Working(
                listOfNotNull(
                    "${e.done} of ${e.of} answered",
                    e.leftMs?.let(::timeLeft),
                    if (e.failed > 0) "${e.failed} not judged" else null,
                ).joinToString(" · "),
            )
            else -> {
                if (e.of > 0) {
                    // The page's one figure, in Title.
                    Title("${e.agreed} of ${e.of} · ${ShootoutTrustWords.pct(e.agreed.toDouble() / e.of)}")
                    Words("hands agreed with you, within one step" + if (e.failed > 0) " · ${e.failed} not judged" else "")
                } else {
                    Words(t.trouble ?: "No hand was judged.", medium = true)
                }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    e.byKind.forEach { (kind, agreed, n) ->
                        key(kind) {
                            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                                Words(HandKind.parse(kind)?.sentence ?: kind, Modifier.widthIn(min = if (phone) 220.dp else 360.dp))
                                Words("$agreed of $n", maxLines = 1)
                            }
                        }
                    }
                }
                Words("One exam is a first reading, not a verdict: a kind opens only once enough hands agree that the bottom of its range clears your bar. Apprentice sessions add to it without asking anything of you.", quiet = true)
            }
        }
        Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            val done = e?.finished == true
            Action("Back", { s.view = Shootouts.View.SETUP })
            Action("Trust panel", t::openTrust, opens = true, enabled = done, reason = if (!done) "${h.ai.name} is sitting its exam" else null)
            Action(
                "Begin an apprentice session",
                { t.begin(ShootoutTeach.Mode.APPRENTICE) },
                primary = true, enabled = done && !s.thinking,
                reason = if (!done) "${h.ai.name} is sitting its exam" else null,
            )
        }
    }
}

/** How long the exam has left, said roughly: "about a minute left". */
private fun timeLeft(ms: Long): String {
    val minutes = (ms + 30_000) / 60_000
    return when {
        ms < 45_000 -> "under a minute left"
        minutes <= 1 -> "about a minute left"
        else -> "about $minutes minutes left"
    }
}

/**
 * A hand's kind as a line starts with it: "Going first with a starter, interaction from them". [HandKind.words] is the
 * phrase for inside a sentence, always "going …"; this one leads a row.
 */
internal val HandKind.sentence: String get() = "Going " + words.removePrefix("going ")
