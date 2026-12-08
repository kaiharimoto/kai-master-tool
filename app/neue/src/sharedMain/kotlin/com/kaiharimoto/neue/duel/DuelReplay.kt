package com.kaiharimoto.neue.duel

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.MarkCount
import com.kaiharimoto.mastertool.core.duel.coach.MisplayLessons
import com.kaiharimoto.mastertool.core.duel.coach.MisplayRate
import com.kaiharimoto.mastertool.core.duel.replay.ReplayUnit
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.neue.ai.avatar.AiName
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.neue.kit.Badge
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.HRule
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.RowText
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.delay

private fun kbd(a: DeskAction) = DeskShortcuts.chordFor(a)?.let(DeskShortcuts::kbd)

/**
 * The misplay finder's place in a replay (Phase F, F.1): its marks by step, the decision just played and how it was judged,
 * and Review — or the review's progress and Stop.
 */
internal class ReviewView(
    val marks: Map<Int, Mark>,
    val here: Judged?,
    val progress: Pair<Int, Int>?,
    val reviewed: Boolean,
    /** Reviewed, but the replay was edited since: its marks no longer line up, so none are shown. */
    val stale: Boolean,
    val start: () -> Unit,
    val stop: () -> Unit,
    /** Opens the better line from the decision's step (Solve this turn there). */
    val better: (Judged) -> Unit,
    /**
     * Ai's own misplays this review found, offered as decisions for its deck's playbook (wave 1, `MisplayLessons`), with
     * Ai's name for the button; [keep] writes the ones the person keeps and says what it did.
     */
    val lessons: List<MisplayLessons.Lesson> = emptyList(),
    val aiName: String = "Ai",
    val keep: (List<MisplayLessons.Lesson>) -> String = { "" },
)

/**
 * A replay's controls, in place of the duel's: back and forward a step, a phase or a turn; play either
 * way at a speed; take the step just played out, write a note here, or play on from here as a duel of
 * its own. Below them, the timeline: a tick for every step, a taller one at each phase, the turns
 * numbered, notes marked, struck steps hatched — and a click or a drag anywhere on it goes there.
 */
@Composable
internal fun ReplayBar(duels: Duels, replay: Replay, solve: (() -> Unit)? = null, solveWhy: String? = null, review: ReviewView? = null) {
    val c = Mu.colors
    val e = replay.record.entries
    var noting by remember { mutableStateOf(false) }
    var teaching by remember { mutableStateOf(false) }
    if (teaching && review != null) LessonsDialog(review) { teaching = false }
    var note by remember { mutableStateOf("") }
    // Playback: a step every 700 ms at 1×, either way, stopping at the end it is playing toward.
    LaunchedEffect(replay.playing, replay.speed) {
        // not ambient: replay playback, a step each 700 ms at 1x, while the person plays it
        while (duels.replay?.playing?.let { it != 0 } == true) {
            delay((700f / replay.speed).toLong())
            if (!duels.tick()) break
        }
    }
    val phone = LocalPhone.current
    // The steps, shared by the desk's one row and the phone's second.
    val steps: @Composable () -> Unit = {
        Tip("A turn back", kbd = kbd(DeskAction.REPLAY_BACK_TURN)) { MuButton("«", { duels.step(ReplayUnit.TURN, -1) }, size = BtnSize.SM, variant = BtnVariant.GHOST) }
        Tip("A step back", kbd = kbd(DeskAction.REPLAY_BACK)) { MuButton("‹", { duels.step(ReplayUnit.GROUP, -1) }, size = BtnSize.SM, variant = BtnVariant.GHOST) }
        if (!phone) Tip("Play backwards") { MuButton("◂", { duels.play(-1) }, size = BtnSize.SM, variant = BtnVariant.GHOST, toggled = replay.playing < 0) }
        Tip("Play", kbd = kbd(DeskAction.REPLAY_PLAY)) { MuButton(if (replay.playing > 0) "Pause" else "Play", { duels.play(1) }, size = BtnSize.SM, variant = BtnVariant.PRIMARY) }
        Tip("A step on", kbd = kbd(DeskAction.REPLAY_FORWARD)) { MuButton("›", { duels.step(ReplayUnit.GROUP, 1) }, size = BtnSize.SM, variant = BtnVariant.GHOST) }
        Tip("A turn on", kbd = kbd(DeskAction.REPLAY_FORWARD_TURN)) { MuButton("»", { duels.step(ReplayUnit.TURN, 1) }, size = BtnSize.SM, variant = BtnVariant.GHOST) }
    }
    // A game opened to watch (a goldfish hand) is not in the library until the person keeps it.
    val keep: @Composable () -> Unit = {
        if (!replay.kept) {
            Tip("Keep it with your replays: until then it is only on screen") {
                MuButton("Keep", { duels.keepOpenReplay() }, size = BtnSize.SM, variant = BtnVariant.SECONDARY)
            }
        }
    }
    val edits: @Composable () -> Unit = {
        Tip("Take out the step just played", kbd = kbd(DeskAction.REPLAY_DELETE)) {
            MuButton("Cut step", { duels.deleteStep() }, size = BtnSize.SM, variant = BtnVariant.SUBTLE, enabled = replay.at > 0)
        }
        Tip("What if: play on from here as a duel of its own", kbd = kbd(DeskAction.REPLAY_BRANCH)) {
            MuButton(if (phone) "From here" else "Play from here", { duels.branch() }, size = BtnSize.SM)
        }
        // Review (Phase F, F.1): every decision weighed by the search, marked on the timeline.
        if (review != null) {
            val p = review.progress
            if (p != null) {
                MuButton("Stop ${p.first}/${p.second}", review.stop, size = BtnSize.SM, variant = BtnVariant.GHOST)
            } else {
                Tip(
                    if (review.stale) "The replay was edited since its review: review it again to mark its steps"
                    else "Review: every decision weighed by the app's own search from that seat's view, marked ?!, ? or ??",
                ) {
                    MuButton(if (review.reviewed) "Review again" else "Review", review.start, size = BtnSize.SM, variant = BtnVariant.SUBTLE)
                }
            }
        }
        // What the review found of Ai's own misplays, offered to its playbook (wave 1): kept only by the person.
        if (review != null && review.lessons.isNotEmpty() && review.progress == null) {
            Tip("${review.aiName}'s own mistakes in this duel, as lessons for its playbook: you keep the ones worth keeping") {
                MuButton("Teach ${review.aiName} ${review.lessons.size}", { teaching = true }, size = BtnSize.SM, variant = BtnVariant.SUBTLE)
            }
        }
        // Solve from here (Phase E, E.2): the best turn for the seat whose turn it is at this step, as an unsaved replay.
        if (solve != null) {
            Tip("Solve from here: the best turn the written effects allow, for the seat whose turn it is", kbd = kbd(DeskAction.DUEL_SOLVE)) {
                MuButton("Solve", solve, size = BtnSize.SM, variant = BtnVariant.SUBTLE, enabled = solveWhy == null, reason = solveWhy)
            }
        }
    }
    Column(Modifier.fillMaxWidth()) {
        if (phone) {
            // 360 dp: the name with Keep and Close, then the steps, then the edits.
            Row(
                Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Micro("Replay", color = c.ink45)
                RowText(replay.record.name.ifBlank { "Untitled duel" }, Modifier.weight(1f), color = c.ink)
                keep()
                MuButton("Close", { duels.closeReplay() }, size = BtnSize.SM, variant = BtnVariant.GHOST)
            }
            Row(
                Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                steps()
                Box(Modifier.weight(1f))
                Mono("${replay.at} / ${e.size}", color = c.ink70)
            }
            Row(
                Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (noting) {
                    MuInput(note, { note = it }, Modifier.weight(1f), placeholder = "A note at this moment", dense = true, onSubmit = {
                        duels.note(note); note = ""; noting = false
                    })
                } else {
                    MuButton("Note", { noting = true }, size = BtnSize.SM, variant = BtnVariant.SUBTLE)
                    edits()
                }
            }
        } else {
            Row(
                Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Micro("Replay", color = c.ink45)
                RowText(replay.record.name.ifBlank { "Untitled duel" }, Modifier.width(if (replay.kept) 180.dp else 300.dp), color = c.ink)
                steps()
                Segmented(replay.speed, listOf(0.5f, 1f, 2f, 4f), { if (it < 1f) "½×" else "${it.toInt()}×" }, { duels.speed(it) }, small = true, compact = true)
                Mono("${replay.at} / ${e.size}", color = c.ink70)
                Box(Modifier.weight(1f))
                if (noting) {
                    MuInput(note, { note = it }, Modifier.width(220.dp), placeholder = "A note at this moment", dense = true, onSubmit = {
                        duels.note(note); note = ""; noting = false
                    })
                } else {
                    MuButton("Note", { noting = true }, size = BtnSize.SM, variant = BtnVariant.SUBTLE)
                }
                edits()
                keep()
                MuButton("Close", { duels.closeReplay() }, size = BtnSize.SM, variant = BtnVariant.GHOST)
            }
        }
        Timeline(duels, replay, Modifier.fillMaxWidth().height(28.dp).padding(horizontal = 12.dp), review?.marks.orEmpty())
        review?.here?.let { j -> Judgement(j) { review.better(j) } }
    }
}

/** The decision just played, as the review judged it: its mark and drop, what was played and the better way, and its line. */
@Composable
private fun Judgement(j: Judged, better: () -> Unit) {
    val c = Mu.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        val mark = j.mark?.let { runCatching { Mark.valueOf(it) }.getOrNull() }
        if (!j.judged) Help("Not judged: ${j.why}.") else Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (mark != null) Badge("${mark.sign} ${mark.words}", inverted = mark != Mark.INACCURACY)
            Small(
                (if (mark == null) "Fine: " else "") + "${fmt(j.drop)} points of win chance" + (if (mark == null) " given up at most" else " given up") +
                    " · played ${j.played}" + (if (j.best != j.played) " · better: ${j.best}" else ""),
                Modifier.weight(1f), color = c.ink70, maxLines = 2,
            )
            if (mark != null) MuButton("Show the better line", better, size = BtnSize.SM, variant = BtnVariant.SUBTLE)
        }
        if (j.judged && mark != null && j.line.isNotEmpty()) Help("The search's line: " + j.line.joinToString(" · "), maxLines = 2)
        if (j.judged && !j.complete) Help("Not every line was searched within the budget: the numbers are its best estimate.")
    }
}

private fun fmt(x: Double): String = if (x == x.toInt().toDouble()) "${x.toInt()}" else "%.1f".format(x)

@Composable
private fun Timeline(duels: Duels, replay: Replay, modifier: Modifier, review: Map<Int, Mark> = emptyMap()) {
    val c = Mu.colors
    val e = replay.record.entries
    val marks = remember(replay.record) { Replays.marks(e) }
    val refused = duels.refused()
    fun at(x: Float, w: Float): Int = if (e.isEmpty()) 0 else ((x / w) * e.size).toInt().coerceIn(0, e.size)
    Canvas(
        modifier
            .cursor(CursorMode.POINTER, caption = "Go here")
            .pointerInput(e.size) { detectTapGestures { p -> duels.seek(at(p.x, size.width.toFloat())) } }
            .pointerInput(e.size) { detectDragGestures { change, _ -> duels.seek(at(change.position.x, size.width.toFloat())) } },
    ) {
        val n = maxOf(e.size, 1)
        val step = size.width / n
        val base = size.height
        drawLine(c.ink12, Offset(0f, base - 0.5f), Offset(size.width, base - 0.5f), 1.dp.toPx())
        // Played steps in ink, the rest in grey; a struck step a short tick.
        e.forEachIndexed { i, entry ->
            if (entry.seat == null) return@forEachIndexed
            val x = i * step + step / 2f
            val h = if (i in refused) base * 0.2f else base * 0.35f
            drawLine(if (i < replay.at) c.ink else c.ink45, Offset(x, base), Offset(x, base - h), 1.dp.toPx())
        }
        marks.forEach { m ->
            val x = m.at * step
            when (m.kind) {
                Replays.Mark.TURN -> drawLine(c.ink, Offset(x, 0f), Offset(x, base), 2.dp.toPx())
                Replays.Mark.PHASE -> drawLine(c.ink45, Offset(x, base * 0.3f), Offset(x, base), 1.dp.toPx())
                Replays.Mark.NOTE -> drawRect(c.ink, Offset(x - 3.dp.toPx(), 0f), androidx.compose.ui.geometry.Size(6.dp.toPx(), 6.dp.toPx()))
            }
        }
        // The review's marks (F.1): a blunder a filled square, a mistake an open one, an inaccuracy a short bar, over its step.
        review.forEach { (i, m) ->
            val mx = i * step + step / 2f
            val r = 3.dp.toPx()
            when (m) {
                Mark.BLUNDER -> drawRect(c.ink, Offset(mx - r, 0f), androidx.compose.ui.geometry.Size(2 * r, 2 * r))
                Mark.MISTAKE -> drawRect(c.ink, Offset(mx - r, 0f), androidx.compose.ui.geometry.Size(2 * r, 2 * r), style = Stroke(1.dp.toPx()))
                Mark.INACCURACY -> drawLine(c.ink70, Offset(mx, 0f), Offset(mx, 2 * r), 2.dp.toPx())
            }
        }
        // Where the replay stands.
        val x = replay.at * step
        drawLine(c.ink, Offset(x, 0f), Offset(x, base), 3.dp.toPx())
    }
}

/** The tally's columns: who Ai played, how it went, what Ai saw, what they saw, who went first. */
private val TALLY_WEIGHTS = listOf(0.9f, 1.1f, 1.1f, 1.1f, 1.2f)

/** A micro-caps header strip over a ruled table (the kit's §12): [cells] side by side, or one [label] across. */
@Composable
private fun TallyHead(cells: List<String>) {
    val c = Mu.colors
    Row(
        Modifier.fillMaxWidth().drawBehind { drawLine(c.ink, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1.dp.toPx()) }
            .padding(vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (cells.size == 1) Micro(cells.single(), Modifier.weight(1f), color = c.ink70)
        else cells.forEachIndexed { i, t -> Micro(t, Modifier.weight(TALLY_WEIGHTS[i]), color = c.ink70) }
    }
}

/**
 * Ai's games against people, counted (Phase C; the design review, finding 11): a row per person and setting, read down by
 * column — on a phone, where five columns do not fit, a sentence a row.
 */
@Composable
private fun ResultsTable(scores: List<DuelResults.Score>, aiName: String) {
    val c = Mu.colors
    val phone = LocalPhone.current
    Column {
        TallyHead(if (phone) listOf("Against people") else listOf("Against", "Result", "$aiName saw", "They saw", "First"))
        scores.forEach { s ->
            Column(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                if (phone) {
                    Small(DuelResults.words(s, aiName), color = c.ink70)
                } else {
                    val cells = DuelResults.cells(s, aiName)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(cells.against, cells.result, cells.aiSaw, cells.theySaw, cells.first).forEachIndexed { i, t ->
                            Small(t, Modifier.weight(TALLY_WEIGHTS[i]), color = if (i == 0) c.ink else c.ink70)
                        }
                    }
                    cells.note?.let { Help(it) }
                }
            }
            HRule()
        }
    }
}

/** Ai vs Ai, counted apart by the models and the decks that met: its own strip, a sentence a pairing, at ink-70 like the rest. */
@Composable
private fun MatchesTable(matches: List<DuelResults.MatchScore>) {
    val c = Mu.colors
    Column {
        TallyHead(listOf("Ai vs Ai"))
        matches.forEach { m ->
            Small(DuelResults.matchWords(m), Modifier.fillMaxWidth().padding(vertical = 6.dp), color = c.ink70)
            HRule()
        }
    }
}

/** The library of replays: save the duel in play as one, open one, or let one go. */
@Composable
internal fun ReplayLibrary(duels: Duels, aiName: String = "Ai", coach: Reviews? = null) {
    val c = Mu.colors
    var name by remember { mutableStateOf("") }
    LaunchedEffect(Unit) {
        duels.loadReplays()
        duels.loadResults()
        coach?.load()
    }
    // Your misplays by month (F.1), over the replays reviewed: none until one is.
    val months = remember(coach?.books) { coach?.months().orEmpty().filter { it.decisions > 0 } }
    // The finished duels against Ai, counted (Phase C): one quiet line per person and setting, read off the records.
    val scores = remember(duels.results) { DuelResults.aiAgainst(duels.results) }
    // Ai vs Ai (two sessions, one a seat): counted apart, a line per pairing of models.
    val matches = remember(duels.results) { DuelResults.aiVsAi(duels.results) }
    MuDialog("Replays", { duels.libraryOpen = false }, width = 560.dp, description = "Every duel can be kept and watched again, a step, a phase or a turn at a time, either way — and edited, noted, or played on from any point.") {
        if (duels.game != null) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MuInput(name, { name = it }, Modifier.weight(1f), placeholder = "Name this duel", dense = true, onSubmit = { duels.saveReplay(name); name = "" })
                // A networked duel still going is two people's (R8): kept once it has ended.
                val refusal = duels.keepRefusal
                MuButton("Keep the duel in play", { duels.saveReplay(name); name = "" }, size = BtnSize.SM, variant = BtnVariant.PRIMARY, enabled = refusal == null, reason = refusal)
            }
            HRule()
        }
        if (scores.isNotEmpty() || matches.isNotEmpty()) {
            Column(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                AiName(aiName, c.ink)
                if (scores.isNotEmpty()) ResultsTable(scores, aiName)
                if (matches.isNotEmpty()) MatchesTable(matches)
            }
            HRule()
        }
        if (months.isNotEmpty()) {
            MisplayChart(months)
            HRule()
        }
        if (duels.replays.isEmpty()) {
            Help("No replays yet. Keep a duel above and it is here to watch.")
        }
        duels.replays.forEach { r ->
            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Column(Modifier.weight(1f)) {
                    RowText(r.name, color = c.ink)
                    Small(
                        listOfNotNull(
                            java.text.SimpleDateFormat("d MMM yyyy, HH:mm").format(java.util.Date(r.saved)),
                            "${r.entries} steps",
                            r.decks.ifBlank { null },
                            if (r.parent != null) "a what-if" else null,
                        ).joinToString(" · "),
                        color = c.ink45,
                    )
                    coach?.books?.get(r.id)?.let { b ->
                        Small(
                            "Reviewed: " + MarkCount.of(b).words + when {
                                !b.fits(r.entries) -> " (edited since: review it again)"
                                !b.complete -> " (stopped part way)"
                                else -> ""
                            },
                            color = c.ink70,
                        )
                    }
                }
                MuButton("Watch", { duels.openReplay(r.id) }, size = BtnSize.SM)
                MuButton("Delete", { duels.deleteReplay(r.id) }, size = BtnSize.SM, variant = BtnVariant.GHOST)
            }
            HRule()
        }
    }
}

/**
 * Your misplays by month (F.1): mistakes and blunders per 100 of your decisions judged, a bar a month with its 95 % range as a
 * whisker, the count under it. Drawn in ink.
 */
@Composable
private fun MisplayChart(months: List<MisplayRate.Month>) {
    val c = Mu.colors
    val shown = months.takeLast(MAX_MONTHS)
    val top = maxOf(10.0, shown.maxOf { it.range.second })
    Column(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        RowText("Your misplays by month", color = c.ink)
        Help("Mistakes and blunders per 100 of your decisions, judged by the app's own search from your view of the table; the line is the range the count allows.")
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
            shown.forEach { m ->
                Column(Modifier.width(52.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Micro(fmt(m.rate), color = c.ink)
                    Box(
                        Modifier.width(52.dp).height(72.dp).drawBehind {
                            val h = size.height
                            fun y(v: Double) = (h - (v / top) * h).toFloat()
                            val bw = size.width * 0.5f
                            val x0 = (size.width - bw) / 2f
                            drawRect(c.ink, Offset(x0, y(m.rate)), androidx.compose.ui.geometry.Size(bw, h - y(m.rate)))
                            val cx = size.width / 2f
                            val (lo, hi) = m.range
                            drawLine(c.ink45, Offset(cx + bw / 2f + 4.dp.toPx(), y(lo)), Offset(cx + bw / 2f + 4.dp.toPx(), y(hi)), 1.dp.toPx())
                            drawLine(c.ink12, Offset(0f, h), Offset(size.width, h), 1.dp.toPx())
                        },
                    )
                    Micro(m.label, color = c.ink70)
                    Micro("${m.misplays}/${m.decisions}", color = c.ink45)
                }
            }
        }
    }
}

/** The chart's months: the last year. */
private const val MAX_MONTHS = 12

/**
 * Ai's misplays as lessons (wave 1, 2026-11): each the turn, what Ai played, the search's better way and why in its numbers,
 * with Keep and Not now; Keep all for the rest. What is kept becomes a decision in the playbook of the deck Ai played, read
 * at the table when the same cards are in play; nothing is written without the person's click.
 */
@Composable
private fun LessonsDialog(review: ReviewView, onClose: () -> Unit) {
    val c = Mu.colors
    var gone by remember { mutableStateOf(emptySet<String>()) }
    var said by remember { mutableStateOf<String?>(null) }
    val left = review.lessons.filter { it.ref !in gone }
    MuDialog(
        title = "Teach ${review.aiName} from this duel",
        onDismiss = onClose,
        width = 640.dp,
        description = "The review's search found these of ${review.aiName}'s own decisions a mistake or a blunder. Keep a lesson and it " +
            "becomes a decision in the playbook of the deck ${review.aiName} played, which it reads at the table when the same cards are in " +
            "play. The search's numbers are its estimate of the turn, not a proof: keep what you agree with.",
        footer = {
            MuButton("Close", onClose, variant = BtnVariant.GHOST)
            MuButton(
                "Keep all ${left.size}",
                {
                    said = review.keep(left)
                    gone = gone + left.map { it.ref }
                },
                variant = BtnVariant.PRIMARY,
                enabled = left.isNotEmpty(),
                reason = "Nothing left to keep",
            )
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            said?.let { Small(it, color = c.ink70) }
            if (left.isEmpty()) Help("Nothing left: every lesson is kept or put aside.", color = c.ink70)
            left.forEach { lesson ->
                val d = lesson.draft
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    RowText(d.title.orEmpty(), color = c.ink)
                    Small(d.situation.orEmpty(), color = c.ink70)
                    Small("Better: " + d.choice.orEmpty(), color = c.ink)
                    Small(d.why.orEmpty(), color = c.ink70)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        MuButton(
                            "Keep",
                            {
                                said = review.keep(listOf(lesson))
                                gone = gone + lesson.ref
                            },
                            size = BtnSize.SM,
                        )
                        MuButton("Not now", { gone = gone + lesson.ref }, size = BtnSize.SM, variant = BtnVariant.GHOST)
                    }
                }
            }
        }
    }
}
