package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.shootout.bench.Behind
import com.kaiharimoto.mastertool.core.shootout.bench.PatternCell
import com.kaiharimoto.mastertool.core.shootout.bench.PatternFamily
import com.kaiharimoto.mastertool.core.shootout.bench.PatternRow
import com.kaiharimoto.mastertool.core.shootout.bench.PatternWords
import com.kaiharimoto.mastertool.core.shootout.bench.PlanResult
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutPatterns
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutResults
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.model.Estimate
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiCodeTools
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.Nu
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/*
 * What the hands say (Phase S, S4.2; `docs/phases/S.md` §5): which kinds of opening hand win, first and second, and what each
 * siding plan does on the hands it leaves — read off the same answers as every card's number, every number opening its hands.
 */

/**
 * Opening patterns: the kinds of hand (a starter of yours, interaction of theirs), how many of each group the hand opens, and
 * the commonest mixes of groups — each one's win rate over real hands with its range, on 0–100 with a tick where the whole
 * situation stands, and how often a real hand is one. A pattern clear of its situation with every one counted is set heavier,
 * and the headline names the ones that win most and least.
 */
@Composable
internal fun OpeningPatterns(h: NeueHolders, r: ShootoutResults, shown: List<Stratum>, phone: Boolean) {
    val s = h.shootout
    val alone = s.bench?.alone ?: true
    val called = remember(r) { ShootoutPatterns.called(r.patterns) }
    // The classifier's classes are called apart, by a Holm family of their own (the review of the brain's finish).
    val classCalled = remember(r) { ShootoutPatterns.called(r.classPatterns) }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Title("Opening patterns")
        Words(
            "Which kinds of opening hand " + (if (alone) "do what the deck wants" else "win") + ", read off the same answers as the cards: each one's " +
                (if (alone) "rate" else "win rate") + " over real hands with its 80% and 95% ranges, the tick where the whole situation stands, and how often a real hand is one. " +
                "A pattern is set heavier where it stands clear of its situation, by three points or more, with every pattern counted. A press on a number lists the hands behind it.",
            Modifier.widthIn(max = 900.dp),
            quiet = true,
        )
        // A classifier's classes as one more grouping (2026-12): the deck's admitted classifiers, chosen by the person.
        val deck = s.deckId
        val classifiers by produceState(emptyList<String>(), deck, h.neue.prefs.ai.enabled) {
            value = if (deck == null || !h.neue.prefs.ai.enabled) emptyList() else withContext(Dispatchers.IO) { AiCodeTools(h, h.ai).classifiers(deck) }
        }
        if (classifiers.isNotEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Words("Also by Ai's code")
                Choice.menu(s.byCode, listOf<String?>(null) + classifiers, { it ?: "None" }, { s.groupByCode(it) }, name = "classifier")
            }
            Words("A classifier ${h.ai.name} wrote, admitted on this computer, sorts each hand; its classes are read off the same fit as the rest. A reading of its own: it never moves a card's rating.")
        }
        if (r.patterns.isEmpty() && r.classPatterns.isEmpty()) Words("No pattern is common enough to read yet.", quiet = true) else PatternTable(h, r, shown, phone, called, classCalled, alone)
    }
}

@Composable
private fun PatternTable(h: NeueHolders, r: ShootoutResults, shown: List<Stratum>, phone: Boolean, called: Set<Pair<String, Stratum>>, classCalled: Set<Pair<String, Stratum>>, alone: Boolean) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        shown.mapNotNull { PatternWords.headline(r.patterns, it, called, alone) }.forEach { Words(it) }
        val name: Dp? = if (phone) null else 260.dp
        if (!phone && shown.size > 1) {
            Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.Bottom) {
                Spacer(Modifier.width(name ?: 0.dp))
                shown.forEachIndexed { i, st ->
                    key(st) {
                        if (i > 0) Spacer(Modifier.width(16.dp))
                        Label(ShootoutWords.stratum(st), Modifier.weight(1f))
                    }
                }
            }
        }
        PatternFamily.entries.forEach { family ->
            val rows = if (family == PatternFamily.CLASS) r.classPatterns else r.patterns.filter { it.pattern.family == family }
            val calledHere = if (family == PatternFamily.CLASS) classCalled else called
            if (rows.isNotEmpty()) {
                key(family) {
                    // A family's name over its rows, the rows on lines: no rules (§6.14).
                    Column {
                        Label(familyWords(family, alone), Modifier.padding(top = 8.dp, bottom = 4.dp))
                        rows.forEach { row ->
                            key(row.pattern.key) {
                                PatternLine(h, row, shown, name, calledHere, alone)
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun familyWords(f: PatternFamily, alone: Boolean): String = when (f) {
    PatternFamily.KIND -> if (alone) "With a starter or without" else "Your starters and their interaction"
    PatternFamily.ROLE -> "How many of each group the hand opens"
    PatternFamily.MIX -> "The groups a hand opens together, the commonest"
    PatternFamily.CLASS -> "Ai's code's classes — a reading of its own, never your ratings"
}

@Composable
private fun PatternLine(h: NeueHolders, row: PatternRow, shown: List<Stratum>, name: Dp?, called: Set<Pair<String, Stratum>>, alone: Boolean) {
    val heavy = shown.any { (row.pattern.key to it) in called }
    // A pattern clear of its situation is set heavier: Medium.
    val title: @Composable (Modifier) -> Unit = { m -> Words(row.pattern.words, m, medium = heavy, maxLines = 2) }
    Column(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (name == null) title(Modifier.fillMaxWidth())
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (name != null) title(Modifier.width(name).padding(end = 12.dp))
            shown.forEachIndexed { i, st ->
                key(st) {
                    if (i > 0) Spacer(Modifier.width(16.dp))
                    Box(Modifier.weight(1f)) {
                        val cell = row.cells[st]
                        if (cell == null) Label(if ((row.shares[st] ?: 0.0) > 0.5) "nearly all" else "rare", quiet = true)
                        else PatternCellView(h, row, st, cell, (row.pattern.key to st) in called, alone)
                    }
                }
            }
        }
    }
}

@Composable
private fun PatternCellView(h: NeueHolders, row: PatternRow, stratum: Stratum, cell: PatternCell, called: Boolean, alone: Boolean) {
    val s = h.shootout
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(Modifier.width(40.dp), contentAlignment = Alignment.CenterEnd) {
            Number("${cell.rate.value.roundToInt()}%", "${PatternWords.lift(cell, alone)} · ${ShootoutWords.hands(cell.trials)}", medium = called) {
                s.behind = Behind.Pattern(row.pattern.key, stratum)
            }
        }
        RangeBar(
            cell.rate, cell.rate.value - cell.lift.value,
            Modifier.weight(1f).height(10.dp),
        )
        Box(Modifier.width(34.dp), contentAlignment = Alignment.CenterEnd) { Label(ShootoutWords.percent(cell.share), quiet = true) }
    }
}

/**
 * A rate on 0–100 % with its situation's [base] as a tick, as the shared axis draws a card (`ShootoutAxis.kt`): a chart's
 * marks (NEUE-UI §6.19) in the two inks words have — the tick and the 95 % range thin and quiet, the 80 % thick in ink, the
 * value a square. The faint rule across was a wash and is gone.
 */
@Composable
private fun RangeBar(e: Estimate, base: Double, modifier: Modifier) {
    val c = Nu.colors
    Box(
        modifier.drawBehind {
            val w = size.width
            val mid = size.height / 2
            fun x(v: Double) = (v / 100).coerceIn(0.0, 1.0).toFloat() * w
            drawLine(c.quiet, Offset(x(base), 0f), Offset(x(base), size.height), 1.dp.toPx())
            drawLine(c.quiet, Offset(x(e.range95.start), mid), Offset(x(e.range95.endInclusive), mid), 1.dp.toPx())
            drawLine(c.ink, Offset(x(e.range80.start), mid), Offset(x(e.range80.endInclusive), mid), 3.dp.toPx())
            val d = 6.dp.toPx()
            drawRect(c.ink, Offset(x(e.value) - d / 2, mid - d / 2), Size(d, d))
        },
    )
}

/**
 * Siding plans compared (S4.2): in each sided situation, your plan read on the hands it leaves you — the win rate after
 * siding, less the same game with game one's deck — and theirs against you, each with its range; a situation still waiting
 * for a plan says why. A press on a number lists the hands holding a card the plan moves.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SidingPlans(h: NeueHolders, r: ShootoutResults, shown: List<Stratum>) {
    val s = h.shootout
    val opponent = s.bench?.opponentName ?: return
    val sided = (r.strata + r.waiting.keys).filter { it.sided && (it in shown || shown.any { x -> x.goingFirst == it.goingFirst }) }.distinct()
    if (sided.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Title("Siding plans")
        Words(
            "Each plan read on the hands it leaves: the win rate after siding, less the same game with game one's deck — yours, and $opponent's against you — " +
                "with the same answers as every number above. A press on a number lists the hands holding a card the plan moves.",
            Modifier.widthIn(max = 900.dp),
            quiet = true,
        )
        Column {
            sided.forEach { st ->
                key(st) {
                    val plan = r.plans.firstOrNull { it.stratum == st }
                    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Label(ShootoutWords.stratum(st))
                        val waiting = r.waiting[st]
                        when {
                            waiting != null -> Words(waiting, quiet = true)
                            plan == null -> Words("Not read yet.", quiet = true)
                            else -> {
                                PlanLine(h, "Your plan", plan, plan.yours, plan.yourCards, theirs = false, plan.yourTrials, "Your plan changes no Main Deck card.")
                                PlanLine(h, "$opponent's plan", plan, plan.theirs, plan.theirCards, theirs = true, plan.theirTrials, "$opponent's plan changes no Main Deck card.")
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PlanLine(h: NeueHolders, who: String, plan: PlanResult, e: Estimate?, cards: Set<Int>, theirs: Boolean, trials: Int, none: String) {
    val s = h.shootout
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Words("$who:")
        if (e == null) {
            Words(none, quiet = true)
        } else {
            val clear = e.excludesZero
            Number(ShootoutWords.points(e.value) + " points", ShootoutWords.hands(trials), medium = clear) {
                s.behind = Behind.Plan(plan.stratum, cards, theirs)
            }
            Words("95 %: ${ShootoutWords.points(e.range95.start)} to ${ShootoutWords.points(e.range95.endInclusive)}", quiet = true)
            Words(if (theirs) "on your win rate, against their game one's deck" else "on the hands it leaves you, against keeping game one's deck", quiet = true)
        }
    }
}
