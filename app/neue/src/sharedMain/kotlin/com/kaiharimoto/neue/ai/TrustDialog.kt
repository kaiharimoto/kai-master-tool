package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.theme.ink25
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.BrainMeasure
import com.kaiharimoto.mastertool.core.ai.eval.CrewTrial
import com.kaiharimoto.mastertool.core.ai.eval.EvalRun
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.TrustWords
import com.kaiharimoto.mastertool.core.ai.predict.Prediction
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalScore
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.duel.mapper.train.Elo
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPlayers
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderQuestion
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRating
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRoster
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderSeeds
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderVerdict
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.duel.Ladders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Test scores (1.0.99, Phase A, named Trust until kai's pick in the design review, finding 8 — the code keeps that name;
 * Shootout's Trust is another thing): how each connection scores on questions with known answers. It opens on a table — a
 * row per set, the connection's last score with its verdict against fixed bars (`TrustWords.verdict`: Rely on it, Check
 * it, Do it yourself; finding 7), when, and Run — and a row opens out to what the score means, the bars, what it cost in
 * tokens and at list prices (`Prices`), and the items it missed, each led by its question (findings 7, 12–15). For the
 * fact-checker, how many planted mistakes it caught and how often it cried wolf; for the puzzles, a scale from doing
 * nothing to solved. A run is started here and asks first what it will spend, in tokens and in money (finding 4). Ink
 * only, as every other score in the app.
 */
@Composable
fun TrustDialog(ai: AiState) {
    if (!ai.trustOpen) return
    val phone = LocalPhone.current
    val connections = ai.prefs.connections
    var chosen by remember { mutableStateOf(ai.prefs.connection ?: connections.firstOrNull()) }
    var tries by remember { mutableStateOf(1) }
    val running = ai.evalProgress
    NuDialog(
        title = "How ${ai.name} scores on questions with known answers",
        onDismiss = { ai.trustOpen = false; ai.trustAsking = null },
        width = 760.dp,
        // The title says what is asked; the description, how it is graded and whose score it is.
        description = "Graded by the app, never by a model. A score is a connection's: the same questions, asked of " +
            "another model, give another score.",
        footer = {
            Action("Close", { ai.trustOpen = false; ai.trustAsking = null })
        },
    ) {
        val c = Nu.colors
        val connection = chosen
        if (connections.isEmpty() || connection == null) {
            Words("Set up a connection first: test scores measure one.", quiet = true)
        } else {
            Words(
                quiet = true,
                text = "Right first time: the share it got right on its first try. A score is one connection's; each run is a fresh " +
                    "sample, so a few points either way is noise.",
            )
            // The connection whole on a phone — the model is what is being scored — and Tries under it.
            val pick: @Composable (Modifier) -> Unit = { m ->
                Column(m) {
                    Label("Connection")
                    Choice.menu(connection, connections, { label(it) }, { chosen = it }, name = "connection")
                }
            }
            val times: @Composable () -> Unit = {
                // As wide as its control: a field label fills what it is given, and took the connection's room.
                Column(Modifier.width(IntrinsicSize.Max)) {
                    Label("Tries")
                    Choice.row(tries, listOf(1, 3), { if (it == 1) "Once" else "3 times" }, { tries = it }, Modifier.flushStart())
                }
            }
            if (phone) {
                Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    pick(Modifier.fillMaxWidth())
                    times()
                }
            } else {
                Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    pick(Modifier.weight(1f))
                    times()
                }
            }
            ai.evalNote?.let { Words(it, Modifier.padding(top = 8.dp)) }
            // Read afresh when a run is kept.
            val runs = remember(connection.id, ai.evalVersion) { ai.evalRuns(connection.id) }
            val latest = runs.groupBy { it.set }.mapValues { (_, r) -> r.maxBy { it.at } }
            // The run before each set's newest: a regression set falling below it is said (I.6).
            val before = runs.groupBy { it.set }.mapValues { (_, r) -> r.sortedBy { it.at }.dropLast(1).lastOrNull() }
            // The sets a line apart, two lines below the choices, where the rules stood (§6.13).
            Column(Modifier.padding(top = NuGrid.line * 2), verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                EvalSets.all.forEachIndexed { n, set ->
                    SetRow(
                        ai,
                        connection,
                        n + 1,
                        set,
                        latest[set.id],
                        before[set.id],
                        running = running?.takeIf { it.first == set.id }?.let { it.second to it.third },
                        busy = running != null,
                        confirming = ai.trustAsking == set.id,
                        tries = tries,
                        open = set.id in ai.trustExpanded,
                        onOpen = { ai.trustExpanded = if (set.id in ai.trustExpanded) ai.trustExpanded - set.id else ai.trustExpanded + set.id },
                        onRun = { ai.trustAsking = set.id },
                        onConfirm = {
                            ai.trustAsking = null
                            ai.startEval(set, connection, tries)
                        },
                        onCancel = { ai.trustAsking = null },
                        onStop = { ai.stopEval() },
                    )
                }
            }
        }
        // The app's own search needs no connection: its ladder stands whether one is set up or not.
        LadderSection(ai.h.ladder, EvalSets.all.size + 1)
        // Ai's suggestions held to the person's games since (G2.2's proposals, G2.3's score): needs no connection either.
        SuggestionsSection(ai, EvalSets.all.size + 2)
        // What helps Ai judge Shootout hands (S4.4): the ablation, on the deck and target Shootout is on.
        ShootoutAblationSection(ai, EvalSets.all.size + 3)
        // The chances Ai has said about games, against how they went (I.6): needs no connection either.
        PredictionsSection(ai, EvalSets.all.size + 4)
        // Does the brain make Ai play better (W.6a): the measures that exist, for the builder's deck. Needs no connection.
        BrainMeasureSection(ai, EvalSets.all.size + 5)
        // The search with the deck's checked lines against without (W.5d): kai's to start, its cost said first.
        PlaybookSeriesSection(ai, EvalSets.all.size + 6)
        // A crew against one loop at the same budget (O.md §11, 2026-12): the person's Run, on their connection.
        CrewTrialSection(ai, EvalSets.all.size + 7)
    }
}

/**
 * O.md §11's fan-out measure (`CrewTrial`): a lead with scouts against one loop, on the code-graded sets, each item held to
 * the same budget; run by the person, its reading shown and kept nowhere.
 */
@Composable
private fun CrewTrialSection(ai: AiState, n: Int) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val connection = ai.prefs.connection
    var reading by remember { mutableStateOf<List<String>?>(null) }
    var running by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val sets = remember { CrewTrial.SETS.mapNotNull { EvalSets.byId(it) } }
    val items = sets.sumOf { it.items.size }
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("Do agents together answer better than one", Modifier.weight(1f), maxLines = 2)
        }
        Words(
            quiet = true,
            text = "The $items questions of hand odds, rulings and card truth, asked twice on your connection: once by a lead that may send up to " +
                "${CrewTrial.SCOUTS} scouts out at once, once by one loop alone — each question held to the same ${CrewTrial.BUDGET / 1000}k tokens, " +
                "graded by code and read as pairs. It spends on your connection, about two Test scores runs.",
        )
        when {
            connection == null -> Words("Set up a connection first.", quiet = true)
            runsAsCli(connection) -> Words("API connections only: a plan's command-line app runs its own loop.", quiet = true)
            running -> Words("Asking…")
            else -> Action("Run", {
                running = true
                scope.launch {
                    // A cancellation is the scope's, never "it did not run" (the review of the brain's finish).
                    reading = runCatching { ai.crewTrial(sets, connection) }.fold({ (crew, loop) -> CrewTrial.read(crew, loop).words() }, { if (it is CancellationException) throw it; listOf("It did not run: ${it.message}") })
                    running = false
                }
            })
        }
        reading?.forEach { Words(it) }
    }
}

/**
 * W.5d's gate on the builder's deck (`W.md` §9): the plan and its time on this desk said first, then the person's Start;
 * judged once, when every deal is played.
 */
@Composable
private fun PlaybookSeriesSection(ai: AiState, n: Int) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val s = ai.h.playbookSeries
    val deck = ai.h.builder.deckId
    var said by remember(deck) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("Does the search play better reading the playbook", Modifier.weight(1f), maxLines = 2)
        }
        val plan = s.plan
        when {
            deck == null -> Words("Open a saved deck in the builder.", quiet = true)
            s.running -> {
                Words("Playing: ${s.played} of ${plan?.deals?.size ?: 0} deals.")
                Action("Stop", { s.stop() })
            }
            plan == null -> {
                said?.let { Words(it) }
                Action("Prepare a run", { scope.launch { said = s.prepare(deck) } })
            }
            else -> {
                Words(plan.words)
                Words(s.cost(plan))
                Action("Start", { s.start(deck) })
            }
        }
        s.verdict?.let { Words((if (it.pass) "Passed: " else "Not passed: ") + it.words) }
        s.problem?.let { Words(it) }
        // After a pass (the review of slice f): the person's switch, offered only beside a pass on the deck as it is.
        if (deck != null && !s.running) {
            var tick by remember(deck) { mutableStateOf(0) }
            val state by produceState<Triple<Boolean, Boolean, String>?>(null, deck, tick, s.verdict) {
                // A record that only counts a prior's attempts holds no lines' verdict: nothing is said of it (the review of 1cab99a6).
                val r = s.record(deck)?.takeIf { it.hasVerdict }
                val now = s.printNow(deck)
                value = r?.let { rec ->
                    val withdrawn = rec.withdrawn(now)
                    if (withdrawn != null) {
                        s.atTable(deck)
                        Triple(false, false, withdrawn.second)
                    } else {
                        val (ok, why) = rec.offer(now)
                        Triple(ok, rec.use, why)
                    }
                }
            }
            state?.let { (offered, on, why) ->
                if (offered) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Toggle(on, { v -> scope.launch { s.setUse(deck, v); tick++ } }, name = "Use it at the table")
                        Words("Use it at the table: Ai's search seat reads this deck's checked lines. $why")
                    }
                } else if (why.isNotBlank()) {
                    Words(why, quiet = true)
                }
            }
        }
        Words("The only gate for the search reading your playbook: your deck, the web's field, the same deals both ways. Until a run passes, and you say so, the seat at the table plays as it does now.", quiet = true)
    }
}

/**
 * Ai's predictions, against what happened (Phase I, I.6; F1): every chance it kept with `predict` about the duel in play or
 * a round at an event, settled by the duel's record or the round's games, scored by Brier against a coin — each model apart,
 * since a record is a model's.
 */
@Composable
private fun PredictionsSection(ai: AiState, n: Int) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val said by produceState<List<Prediction>?>(null, ai.evalVersion) { value = runCatching { ai.predictions() }.getOrDefault(emptyList()) }
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("${ai.name}'s predictions, against what happened", Modifier.weight(1f), maxLines = 2)
        }
        val all = said
        when {
            all == null -> Words("Reading the predictions…", quiet = true)
            all.isEmpty() -> Words(Predictions.words(all))
            else -> all.groupBy { it.model.ifBlank { "a model" } }.forEach { (model, ps) ->
                Words(model)
                Words(Predictions.words(ps))
            }
        }
        Words("When ${ai.name} gives a chance about the duel in play or a round at your event, it keeps it, and it is scored here once the duel's record or the round's games say how it went. A draw, or a round left even, is not scored.", quiet = true)
    }
}

/** W.6a: the brain measured, on the builder's deck — the exam and its control, predictions by brain, the report beside. */
@Composable
private fun BrainMeasureSection(ai: AiState, n: Int) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val deck = ai.h.builder.deckId
    val read by produceState<BrainMeasure.Reading?>(null, ai.evalVersion, deck) {
        value = deck?.let { d -> withContext(Dispatchers.IO) { runCatching { ai.brainMeasure(d) }.getOrNull() } }
    }
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("Does the brain make ${ai.name} play better", Modifier.weight(1f), maxLines = 2)
        }
        when {
            deck == null -> Words("Open a saved deck in the builder: its brain is measured here.", quiet = true)
            read == null -> Words("Reading the measures…", quiet = true)
            else -> read!!.lines().forEach { Words(it) }
        }
        // W.6b's automatic series, where it stands (2026-12): started from the Ai vs Ai dialog's More options.
        val pairs = ai.h.brainPairs
        if (pairs.running) Words("Pairs playing: ${pairs.played} of ${pairs.total} matches.")
        pairs.said?.takeIf { !pairs.running }?.let { Words(it) }
        Words("The exam against its control asks the same positions with nothing learned; predictions are split by how much of the deck's brain stood checked when ${ai.name} spoke. What has too little behind it says not measured, never a number.", quiet = true)
    }
}

/**
 * Ai's suggestions, against your games (Phase G part two, G2.3): every applied proposal that said what a win rate would do,
 * with a range, scored against the games played since — how often the gain seen lay in its range, and the Brier score of "it
 * helps" against a coin's 0.25 — each one's line, and those still waiting for games.
 */
@Composable
private fun SuggestionsSection(ai: AiState, n: Int) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val score by produceState<ProposalScore.Score?>(null, ai.proposalsRevision) { value = runCatching { ai.h.proposalScore() }.getOrNull() }
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("${ai.name}'s suggestions, against your games", Modifier.weight(1f), maxLines = 2)
        }
        val s = score
        if (s == null) {
            Words("Reading the proposals…", quiet = true)
        } else {
            val lines = ProposalScore.words(s).lines()
            Words(lines.first())
            lines.drop(1).forEach { Words(it.removePrefix("- ")) }
            Words("A suggestion is scored once its deck has ${ProposalScore.MIN_GAMES} games on each side of the change, at the versions it came from and made.", quiet = true)
        }
    }
}

private fun label(c: AiConnection?): String =
    (c?.label ?: "").ifBlank { c?.provider.orEmpty() } + (c?.model?.takeIf { it.isNotBlank() }?.let { " · $it" } ?: "")

/** One set's row: its number, title, score and Run, when it last ran, and — opened out — what the score means and what it missed. */
@Composable
private fun SetRow(
    ai: AiState,
    connection: AiConnection,
    n: Int,
    set: EvalSet,
    last: EvalRun?,
    previous: EvalRun?,
    running: Pair<Int, Int>?,
    busy: Boolean,
    confirming: Boolean,
    tries: Int,
    open: Boolean,
    onOpen: () -> Unit,
    onRun: () -> Unit,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
    onStop: () -> Unit,
) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val phone = LocalPhone.current
    // The connection's model at its provider's list prices; null when the table does not hold it (`Prices`).
    val price = Prices.of(connection)
    val missed = last?.items?.count { !it.firstPass } ?: 0
    val verdict = last?.let { TrustWords.verdict(set, it, greedy = if (set.id == EvalSets.PUZZLES) PUZZLE_BOUNDS.second else null) }
    // The verdict in Label beside the score (§6.18: a figure in Medium, no badge); "Do it yourself" in ink, the others quiet.
    val word: @Composable () -> Unit = { verdict?.let { Label(it.words, quiet = it != TrustWords.Verdict.YOURSELF) } }
    val run: @Composable () -> Unit = {
        if (running == null && !confirming) {
            Action(
                if (last == null) "Run" else "Run again", onRun,
                enabled = !busy, reason = "Another set is running",
            )
        }
    }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title(set.title, Modifier.weight(1f), maxLines = 2)
            if (last == null) Words("Not run", quiet = true)
            else Title(headline(set, last))
            if (!phone) {
                word()
                run()
            }
        }
        // The fact-checker is the one set whose name says nothing to a newcomer: said under its title.
        if (set.checker) Words("The pass that checks ${ai.name}'s answers after it replies (Settings › Ai › Fact-check).", Modifier.padding(start = 30.dp), quiet = true)
        // A regression set, read apart (I.6): answered by the app's own tools, it should hold near every answer.
        if (set.regression) Words("A regression set: the app's own tools answer it, so it should hold near every answer. A fall is the harness, not the model.", Modifier.padding(start = 30.dp), quiet = true)
        last?.let { TrustWords.regressed(set, previous, it) }?.let { Words(it, Modifier.padding(start = 30.dp)) }
        // On a phone when and on which model is a line of its own, whole, and the verdict leads the line under it with
        // the details and Run — so the title and the model keep their room at 360 dp.
        if (phone && last != null) Label(ranWhen(last), Modifier.padding(start = 30.dp), quiet = true)
        Row(Modifier.padding(start = 30.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (phone) {
                word()
                Spacer(Modifier.weight(1f))
            } else {
                Label(last?.let { ranWhen(it) }.orEmpty(), Modifier.weight(1f), quiet = true)
            }
            Action(
                when {
                    open -> "Less"
                    missed > 0 -> "$missed missed"
                    last != null -> "Details"
                    else -> "About"
                },
                onOpen,
            )
            if (phone) run()
        }
        when {
            running != null -> Row(Modifier.padding(start = 30.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Working("Asking", "${running.first} of ${running.second}", Modifier.weight(1f))
                Action("Stop", onStop)
            }
            confirming -> {
                // What it will spend, in tokens and at list prices — or where to look when the model has none (finding 4).
                val q = set.items.size * tries
                val spend = q.toLong() * tokensEach(set)
                val words: @Composable (Modifier) -> Unit = { m ->
                    Column(m) {
                        Words("$q question${if (q == 1) "" else "s"} · ≈ ${tokens(spend)} tokens on this connection")
                        Words(Prices.words(price?.let { Prices.estimate(it, spend) }))
                    }
                }
                val buttons: @Composable () -> Unit = {
                    Action("Run now", onConfirm, primary = true)
                    Action("Cancel", onCancel)
                }
                if (phone) {
                    Column(Modifier.padding(start = 30.dp, top = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        words(Modifier.fillMaxWidth())
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { buttons() }
                    }
                } else {
                    Row(Modifier.padding(start = 30.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        words(Modifier.weight(1f))
                        buttons()
                    }
                }
            }
        }
        if (open) Details(ai, set, last, connection.provider)
    }
}

/** A set opened out: what it asks, what the score means, the puzzles' scale, what it cost, and what it missed. */
@Composable
private fun Details(ai: AiState, set: EvalSet, last: EvalRun?, provider: String) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    Column(Modifier.padding(start = 30.dp, top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Words(set.about)
        if (last != null) {
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (set.checker) {
                    val (_, _, alarms, clean) = TrustWords.checker(set, last)
                    Title("$alarms")
                    Words("false alarm${if (alarms == 1) "" else "s"} in $clean clean answers: how often it cries wolf", Modifier.padding(bottom = 3.dp), quiet = true)
                } else {
                    Title("${(last.passAt1 * 100).toInt()}%")
                    Words(
                        "right first time" + if (last.tries > 1) " · right all ${last.tries} times ${(last.passAll * 100).toInt()}%" else "",
                        Modifier.padding(bottom = 3.dp), quiet = true,
                    )
                }
            }
        }
        if (set.id == EvalSets.PUZZLES) PuzzleScale(last?.items?.count { it.firstPass })
        // What the score means for you: the set's bars in words, under its own figure.
        Words(TrustWords.barsWords(set), quiet = true)
        if (last != null) Label(costWords(set, last, provider), quiet = true, maxLines = 3)
        if (last != null) Misses(ai, set, last)
    }
}

/**
 * The puzzles' frame of reference as a scale (finding 12): a 1px ink track from 0 to every puzzle, ticks where doing
 * nothing, only attacking and the known solutions land, and the score a 6px ink square on it.
 */
@Composable
private fun PuzzleScale(score: Int?) {
    val c = Nu.colors
    val (nothing, greedy, solved) = PUZZLE_BOUNDS
    val searched by produceState(PUZZLE_SEARCHED) { if (value == null) value = puzzleSearchBound() }
    val n = PUZZLE_COUNT.coerceAtLeast(1)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        BoxWithConstraints(Modifier.fillMaxWidth().height(30.dp)) {
            val w = maxWidth
            fun x(v: Int) = w * (v.toFloat() / n)
            listOf(nothing, greedy, solved).distinct().forEach { v ->
                val left = (x(v) - 8.dp).coerceIn(0.dp, w - 16.dp)
                Label("$v", Modifier.offset(x = left).width(16.dp), quiet = true, align = TextAlign.Center)
            }
            Canvas(Modifier.fillMaxWidth().height(14.dp).offset(y = 16.dp)) {
                val y = size.height / 2
                drawLine(c.ink, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
                listOf(nothing, greedy, solved).forEach { v ->
                    val tx = (size.width * v / n).coerceIn(0.5f, size.width - 0.5f)
                    drawLine(c.ink, Offset(tx, y - 4.dp.toPx()), Offset(tx, y + 4.dp.toPx()), 1.dp.toPx())
                }
                if (score != null) {
                    val s = 6.dp.toPx()
                    val sx = (size.width * score / n).coerceIn(s / 2, size.width - s / 2)
                    drawRect(c.ink, Offset(sx - s / 2, y - s / 2), Size(s, s))
                }
            }
        }
        Words(
            quiet = true,
            text = "For scale: a player who does nothing scores $nothing; one who only attacks scores $greedy; the known solutions score $solved." +
                (searched?.let { " The app's own search, with no model, scores $it." } ?: "") +
                if (score != null) " The square is this connection's $score." else "",
        )
    }
}

/** The score that matters most, large and in mono: right first time of all, or for the checker, mistakes caught. */
private fun headline(set: EvalSet, run: EvalRun): String {
    if (set.checker) {
        val (caught, planted) = TrustWords.checker(set, run)
        return "caught $caught of $planted"
    }
    return "${run.items.count { it.firstPass }} of ${run.items.size}"
}

/** When it last ran, and on which model: "3 Oct · claude-opus-5-5". */
private fun ranWhen(run: EvalRun): String = listOfNotNull(
    DateTimeFormatter.ofPattern("d MMM").format(Instant.ofEpochMilli(run.at).atZone(ZoneId.systemDefault())),
    run.model.takeIf { it.isNotBlank() },
).joinToString(" · ")

/**
 * What the run cost and when, whole: never cut (finding 14) — tokens, then at list prices when the run's model has one
 * (every token read priced as new, since a run keeps reads and cached reads together: "≈").
 */
private fun costWords(set: EvalSet, run: EvalRun, provider: String): String = buildList {
    add("${tokens(run.tokensIn)} in, ${tokens(run.tokensOut)} out")
    Prices.of(provider, run.model)?.let { p -> add(Prices.words(Prices.cost(p, Usage(input = run.tokensIn, output = run.tokensOut)))) }
    add(DateTimeFormatter.ofPattern("d MMM, HH:mm").format(Instant.ofEpochMilli(run.at).atZone(ZoneId.systemDefault())))
    if (run.model.isNotBlank()) add(run.model)
    if (run.stoppedEarly) add("stopped after ${run.items.size} of ${set.items.size}")
}.joinToString(" · ")

/**
 * The first few items it got wrong, each led by its question cut at a word, then what it answered against what is right,
 * and its id last in mono (finding 13); a card named in a question is the card, as in Ai's replies.
 */
@Composable
private fun Misses(ai: AiState, set: EvalSet, run: EvalRun) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val missed = run.items.filter { !it.firstPass }
    if (missed.isEmpty()) return
    val open: (String) -> Unit = remember(ai) { { name -> cardNamed(ai, name)?.let { ai.h.neue.viewing = Viewing(it, null, 0) } } }
    CompositionLocalProvider(LocalCardLink provides open) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            missed.take(5).forEach { m ->
                val miss = TrustWords.miss(set.items.firstOrNull { it.id == m.id }, m)
                val question = styled(ChatMarkdown.inline(miss.question))
                val line = buildAnnotatedString {
                    if (question.isNotEmpty()) {
                        append(question)
                        append(" — ")
                    }
                    append(miss.verdict)
                    withStyle(SpanStyle(color = c.quiet)) { append("  ·  ${miss.id}") }
                }
                NuText(line, style = NuType.text(f), color = c.ink)
            }
            if (missed.size > 5) Words("and ${missed.size - 5} more", quiet = true)
        }
    }
}

private fun tokens(n: Long): String = when {
    n >= 1_000_000 -> "%.1fM".format(n / 1_000_000.0)
    n >= 1_000 -> "${n / 1_000}k"
    else -> n.toString()
}

/**
 * The ladder (Phase E, E.4; E.md §4.5): the app's own players rated on the bench, no connection and nothing spent. A row
 * per player — its Elo, and its 95 % range drawn on one axis the rows share, Greedy's 1,000 marked — the gate's two
 * verdicts in words, what is owed, and Play. The puzzles stand beside it as a second number, never mixed in.
 */
@Composable
private fun LadderSection(ladder: Ladders, n: Int) {
    LaunchedEffect(Unit) { ladder.load() }
    val c = Nu.colors
    val f = LocalNuFonts.current
    val phone = LocalPhone.current
    val r = ladder.reading
    val progress = ladder.progress
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("The app's own search, on its ladder", Modifier.weight(1f), maxLines = 2)
            when {
                progress != null -> Action("Stop", { ladder.stop() })
                r != null && r.owed > 0 -> Action(
                    if (r.games == 0) "Play ${r.owed} games" else "Play ${r.owed} more", { ladder.run() },
                )
                // Nothing owed: tuning makes the next step from the search in use and plays it (E.5b).
                r != null -> Action("Tune", { ladder.tune() })
            }
        }
        Column(Modifier.padding(start = 30.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Words(
                "No connection, nothing spent: every player plays the same ${LadderSeeds.COUNT} deals from both seats, on three " +
                    "bench decks whose every card is written. Each rating is an Elo against Greedy at 1,000 with its 95 % range; " +
                    "a game is counted effort, never time, so it comes out the same on every device.",
            )
            Words(
                "The search in use is v${ladder.inUse.n}, at your table and in Ai vs Ai. A new version replaces it only when it beats " +
                    "it here: Tune tries one weight at a time, up and down, each step a version the gate judges — hours on the desk, " +
                    "and stopped and taken up again as you like.",
            )
            if (progress != null) {
                Working(
                    (if (ladder.tuning) "Tuning · " else "") + "Playing",
                    "${progress.first + 1} of ${progress.second}" + (ladder.playing?.let { " · $it" } ?: ""),
                )
            }
            ladder.problem?.let { Words(it) }
            when {
                r == null -> Words("Reading the ladder…", quiet = true)
                r.ratings.isEmpty() -> Words("Nothing played yet. A game takes seconds on the desk, longer on a phone; a run stopped goes on where it stood.", quiet = true)
                else -> {
                    // Tuning makes many versions: the fixed players, the one in use and the newest few are shown, the rest counted.
                    val newest = r.roster.candidates.filter { it.n >= 2 }.takeLast(SHOWN_CANDIDATES).map { LadderPlayers.fast(it.n) }.toSet()
                    val keep = { id: String -> !Regex("search-v(\\d+)/field/fast").matches(id) || id == LadderPlayers.FAST || id == LadderPlayers.V1_FAST || id == r.roster.inUse || id in newest }
                    val shown = r.ratings.filter { keep(it.player) }
                    LadderRows(shown, r.roster, phone)
                    val hidden = r.ratings.size - shown.size
                    if (hidden > 0) {
                        val best = r.ratings.filterNot { keep(it.player) }.maxBy { it.elo }
                        Words("$hidden more versions tried; the best of them, ${r.roster.of(best.player)?.name ?: best.player}, at ${elo(best.elo)} (${elo(best.low)}–${elo(best.high)}).", quiet = true)
                    }
                    val verdicts = r.verdicts.filter { (q, _) -> !q.gate || keep(q.candidate) }
                    verdicts.forEach { (q, v) -> Verdict(q, v, r.roster) }
                    val more = r.verdicts.size - verdicts.size
                    if (more > 0) Words("$more more candidates judged: ${r.verdicts.count { (q, v) -> q.gate && !keep(q.candidate) && v.pass }} passed.", quiet = true)
                    Label(
                        "${r.games} games counted · ${r.owed} owed · cards written ${(r.coverage * 100).toInt()} %" +
                            if (r.older > 0) " · ${r.older} kept, not counted" else "",
                        quiet = true,
                    )
                }
            }
            val searched by produceState(PUZZLE_SEARCHED) { if (value == null) value = puzzleSearchBound() }
            Words(
                quiet = true,
                text = "A second number, never in the Elo: on the ${PUZZLE_COUNT} puzzles, Greedy (only attacking) solves ${PUZZLE_BOUNDS.second}" +
                    (searched?.let { " and the search $it" } ?: "") + ".",
            )
        }
    }
}

/** Each player's row — name, Elo, range, games — over a range bar on one axis the rows share. */
@Composable
private fun LadderRows(ratings: List<LadderRating>, roster: LadderRoster, phone: Boolean) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val lo = ratings.minOf { it.low }.coerceAtMost(Elo.BASE) - 25
    val hi = ratings.maxOf { it.high }.coerceAtLeast(Elo.BASE) + 25
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ratings.forEach { r ->
            val name = roster.of(r.player)?.name ?: r.player
            val bar: @Composable (Modifier) -> Unit = { m -> LadderBar(r, lo, hi, m) }
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(name, Modifier.weight(1f), maxLines = 1)
                    if (!phone) bar(Modifier.width(220.dp))
                    Words(elo(r.elo), medium = true, maxLines = 1)
                }
                Label(
                    if (r.player == LadderPlayers.GREEDY) "the anchor · ${r.games} games"
                    else "${elo(r.low)}–${elo(r.high)} · ${r.games} games · ${(r.score * 100).roundToInt()} % of the points",
                    quiet = true,
                )
                if (phone) bar(Modifier.fillMaxWidth())
            }
        }
    }
}

/** One rating on the shared axis [lo]–[hi]: a 1px track, its range in 2px ink, a 6px square at the rating, 1,000 ticked. */
@Composable
private fun LadderBar(r: LadderRating, lo: Double, hi: Double, modifier: Modifier) {
    val c = Nu.colors
    Canvas(modifier.height(12.dp)) {
        val y = size.height / 2
        fun x(v: Double) = (size.width * ((v - lo) / (hi - lo))).toFloat().coerceIn(0f, size.width)
        drawLine(c.ink25, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
        val base = x(Elo.BASE)
        drawLine(c.quiet, Offset(base, y - 5.dp.toPx()), Offset(base, y + 5.dp.toPx()), 1.dp.toPx())
        drawLine(c.ink, Offset(x(r.low), y), Offset(x(r.high), y), 2.dp.toPx())
        val s = 6.dp.toPx()
        val sx = x(r.elo).coerceIn(s / 2, size.width - s / 2)
        drawRect(c.ink, Offset(sx - s / 2, y - s / 2), Size(s, s))
    }
}

/**
 * One of the ladder's questions answered in a line: whether the candidate is clearly ahead, the deals and test behind it,
 * and for the gate's own question what it decides.
 */
@Composable
private fun Verdict(q: LadderQuestion, v: LadderVerdict, roster: LadderRoster) {
    val c = Nu.colors
    val parent = roster.of(q.parent)?.name ?: q.parent
    val decides = when {
        !q.gate -> ""
        v.pass -> " It replaces ${parent.substringBefore(" ·")}."
        else -> " ${parent.substringBefore(" ·")} stays the search in use."
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Label(v.words.replaceFirstChar(Char::titlecase), quiet = v.pass)
        Words("${q.label}: ${v.why}.$decides", Modifier.weight(1f))
    }
}

/** How many of the newest candidates the ladder shows in full. */
private const val SHOWN_CANDIDATES = 3

private fun elo(x: Double): String {
    val n = x.roundToInt()
    return if (abs(n) >= 1000) "${n / 1000},${(abs(n) % 1000).toString().padStart(3, '0')}" else "$n"
}
