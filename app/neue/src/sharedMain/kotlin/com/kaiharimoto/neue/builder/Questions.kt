package com.kaiharimoto.neue.builder

import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.GoalCount
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.world.Goals
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.muClickable
import kotlin.math.roundToInt

/*
 * The deck's questions, drawn at last (Phase G, G.3; mockup C). A deck has always carried its questions about the opening
 * hand (`HandGoal`, the payload's `goals`), and Neue never drew them. They stand over the groups, each going first and going
 * second, recomputed on every edit with the change since the step before; the inspector puts each one beside the copy
 * stepper at −1, now and +1; the deck's row carries the first one. Counted exactly (`GoalCount`), asks and condition together.
 */

/** A whole percentage, no sign: "57"; ">99" and "<1" at the ends. */
internal fun pctBare(p: Double): String = when {
    p.isNaN() -> "--"
    p <= 0.0 -> "0"
    p >= 1.0 -> "100"
    p < 0.01 -> "<1"
    p > 0.99 -> ">99"
    else -> (p * 100).roundToInt().toString()
}

/** "57 · 65": going first, then going second. */
internal fun pair(o: GoalCount.Odds): String = "${pctBare(o.first)} · ${pctBare(o.second)}"

/** A change in points, signed and whole-ish: "+1.2", "−0.4"; empty when nothing moved. */
private fun moved(now: Double, before: Double?): String {
    if (before == null) return ""
    val d = Math.round((now - before) * 1000) / 10.0
    return when {
        d >= 0.1 -> "+$d"
        d <= -0.1 -> "−${-d}"
        else -> ""
    }
}

/** Each stored goal's odds over the deck as it stands, null for one whose condition no longer reads. */
internal fun goalOdds(state: DeckBuilderState): List<Pair<HandGoal, GoalCount.Odds?>> =
    state.goals.goals.map { g -> g to runCatching { GoalCount.odds(g, state.deck.main, state.groups, state::nameOf, known = state::couldStand) }.getOrNull() }

/** A Main Deck card of the pool: one the deck has lost is counted as nought copies, and named (B601). */
private fun DeckBuilderState.couldStand(name: String): Boolean =
    index.byName(name)?.let { it.name.equals(name, ignoreCase = true) && it.requiredSection() == DeckSection.MAIN } == true

/** What [goal] says of the cards it names that the deck has none of; empty where it has them all. */
internal fun gone(goal: HandGoal, state: DeckBuilderState): String =
    GoalCount.absent(goal, state.deck.main, state.groups, state::nameOf, state::couldStand).joinToString("") { " · $it: no copy in this deck" }

/** The odds before the latest edit, kept beside the ones now: what "the change since the last step" is measured from. */
internal class Since {
    private var deck: Any? = null
    private var now: Map<HandGoal, GoalCount.Odds?> = emptyMap()
    private var before: Map<HandGoal, GoalCount.Odds?> = emptyMap()

    fun follow(deck: Any, odds: List<Pair<HandGoal, GoalCount.Odds?>>) {
        if (this.deck !== deck) {
            before = now
            now = odds.toMap()
            this.deck = deck
        } else if (now.keys != odds.mapTo(HashSet()) { it.first }) {
            // Asked, or asked otherwise, since the last edit: what it comes to now is what the next one is measured from (B602).
            now = odds.toMap()
        }
    }

    /** What [goal] was before the last edit; null where that was not asked, or asked otherwise. */
    fun before(goal: HandGoal): GoalCount.Odds? = before[goal]
}

/** The questions over the groups: each going first and second, what the last step did to it, and a new one. */
@Composable
internal fun QuestionsStrip(state: DeckBuilderState, neue: NeueState, trailing: (@Composable () -> Unit)? = null) {
    val odds = remember(state.deck, state.groups, state.goals, state.index) { goalOdds(state) }
    val since = remember { Since() }
    since.follow(state.deck, odds)
    // Board `01-builder`: `Questions  1st 2nd`, each question a line of its name and its two figures (the step its last
    // edit moved it beside them, quiet), then `New question…`. No box round a question: a press on it opens it.
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(0.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Questions", Modifier.weight(1f))
            if (odds.isNotEmpty()) {
                Label("1st", Modifier.width(QUESTION_FIGURE), quiet = true, align = TextAlign.End)
                Label("2nd", Modifier.width(QUESTION_FIGURE), quiet = true, align = TextAlign.End)
            }
            // The side column's own Hide, at the end of its first line (LAYOUT.md §3).
            trailing?.invoke()
        }
        if (odds.isEmpty()) {
            Words("Ask what an opening hand must hold — a starter and a hand trap, no more than one brick — and it is counted on every edit.", quiet = true)
        }
        odds.forEach { (goal, o) ->
            key(goal.id) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = NuGrid.line).cursorPointer(caption = "Edit", showsWords = true).muClickable { state.openGoal(goal.id) },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.unit),
                ) {
                    // A card the deck lost is said in the question's own row, in as many lines as it needs (B601).
                    val gone = remember(goal, state.deck, state.groups, state.index) { gone(goal, state) }
                    Words(goal.name.ifBlank { "A question" } + gone, Modifier.weight(1f), maxLines = if (gone.isEmpty()) 1 else Int.MAX_VALUE)
                    if (o == null) {
                        Words("–", Modifier.width(QUESTION_FIGURE * 2), quiet = true, align = TextAlign.End)
                    } else {
                        val step = moved(o.first, since.before(goal)?.first)
                        if (step.isNotEmpty()) Label(step, quiet = true)
                        Words(pctBare(o.first), Modifier.width(QUESTION_FIGURE), maxLines = 1, align = TextAlign.End)
                        Words(pctBare(o.second), Modifier.width(QUESTION_FIGURE), maxLines = 1, align = TextAlign.End)
                    }
                }
            }
        }
        Action("New question", { state.newGoal() }, opens = true)
    }
}

/** A figure's column under `1st` and `2nd`, as the Groups panel's. */
private val QUESTION_FIGURE = 32.dp

/** The goal open in the editor: its name, an ask per group, a condition, and what it comes out at as it is written. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun GoalDialog(state: DeckBuilderState) {
    val goal = state.editingGoal ?: return
    val stored = state.goals.byId(goal.id) != null
    val problem = remember(goal, state.deck, state.groups) { GoalCount.problem(goal, state.deck.main, state.groups, state::nameOf, known = state::couldStand) }
    val odds = remember(goal, state.deck, state.groups) { if (problem == null) runCatching { GoalCount.odds(goal, state.deck.main, state.groups, state::nameOf, known = state::couldStand) }.getOrNull() else null }
    NuDialog(
        if (stored) "Edit the question" else "A new question",
        { state.cancelGoal() },
        width = 560.dp,
        description = "What an opening hand must hold, counted exactly over the Main Deck going first (five cards) and going second (six).",
        footer = {
            if (stored) Action("Delete the question", { state.deleteGoal() })
            Action("Cancel", { state.cancelGoal() })
            Action("Save the question", { state.saveGoal() }, primary = true, enabled = !goal.isEmpty && problem == null, reason = problem ?: "Ask something of a group, or write a condition")
        },
    ) {
        // Board `04-dialog`: a form, its parts a line apart; each group's ask a choice in its row (§6.5 A).
        Form {
            Field(goal.name, state::setGoalName, Modifier.fillMaxWidth(), label = "Name", placeholder = "“Opens”, “No brick”")
            val groups = state.groups.ordered()
            if (groups.isNotEmpty()) {
                Labelled("Each group") {
                    (groups.map { it.id to it.name } + (HandGoal.UNGROUPED to GoalCount.UNGROUPED)).forEach { (id, name) ->
                        key(id) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Words(name, Modifier.weight(1f), maxLines = 1)
                                Choice.row(goal.ask(id), Ask.entries, { it.label }, { state.setGoalAsk(id, it) })
                            }
                        }
                    }
                }
            }
            Column {
                Field(goal.condition, state::setGoalCondition, Modifier.fillMaxWidth(), label = "Or a condition, for overlap, or and at most", placeholder = Goals.EXAMPLE)
                if (groups.isNotEmpty()) {
                    // Each group's name adds it to the condition, the first flush with the field above.
                    FlowRow(Modifier.flushStart()) {
                        groups.forEach { g ->
                            key(g.id) {
                                Action(g.name, {
                                    val clause = "\"${g.name}\">=1"
                                    state.setGoalCondition(if (goal.condition.isBlank()) clause else "${goal.condition.trimEnd()} & $clause")
                                }, caption = "Add")
                            }
                        }
                    }
                    Words("A group's name adds it; write | for or, <=1 for at most, a card by its name, any(a, b)>=1 for either.", quiet = true)
                }
            }
            when {
                problem != null -> Words(problem)
                odds != null && !goal.isEmpty -> Words("${pctFull(odds.first)} going first · ${pctFull(odds.second)} going second${gone(goal, state)}", medium = true)
                else -> Words("Ask something to see what it comes out at.", quiet = true)
            }
        }
    }
}

private fun pctFull(p: Double): String = "${Math.round(p * 1000) / 10.0} %"

/**
 * "In this deck" in the inspector (mockup C): each question with one copy of [card] fewer, as it is, and one more — first
 * and second — so the copy count is decided where it is changed. Main Deck cards only: the questions are of the opening hand.
 */
@Composable
internal fun InThisDeck(card: Card, state: DeckBuilderState) {
    if (card.requiredSection() != DeckSection.MAIN || state.goals.isEmpty) return
    // The copy the deck holds, by whichever printing it holds it as.
    val id = state.deck.main.lastOrNull { it in card.passcodes } ?: card.id
    val rows = remember(card.id, state.deck, state.groups, state.goals, state.index) {
        state.goals.goals.mapNotNull { g -> runCatching { g to GoalCount.steps(g, state.deck.main, id, state.groups, state::nameOf, state::couldStand) }.getOrNull() }
    }
    if (rows.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Questions", Modifier.weight(1f))
            Label("−1", Modifier.width(56.dp), quiet = true)
            Label("Now", Modifier.width(56.dp), quiet = true)
            Label("+1", Modifier.width(56.dp), quiet = true)
        }
        rows.forEach { (goal, s) ->
            key(goal.id) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Words(goal.name.ifBlank { "A question" }, Modifier.weight(1f), maxLines = 1)
                    Words(s.less?.let(::pair) ?: "", Modifier.width(56.dp), maxLines = 1)
                    Words(pair(s.now), Modifier.width(56.dp), maxLines = 1)
                    Words(s.more?.let(::pair) ?: "", Modifier.width(56.dp), maxLines = 1)
                }
            }
        }
        Words("Going first · going second, in a Main Deck of ${state.deck.main.size}; −1 and +1 change its size, as the stepper does.", quiet = true)
    }
}

/** The deck's first question, for the deck's row: "Opens 57 · 65", or null with none. */
internal fun headline(state: DeckBuilderState): String? {
    val (goal, odds) = goalOdds(state).firstOrNull { it.second != null } ?: return null
    return "${goal.name.ifBlank { "Question" }} ${pair(odds!!)}"
}
