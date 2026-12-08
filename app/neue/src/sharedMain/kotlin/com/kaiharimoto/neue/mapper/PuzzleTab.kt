package com.kaiharimoto.neue.mapper

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.BoardGoals
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzle
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzles
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.PuzzleSolve
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid

/*
 * The Puzzles tab (Phase M, M4; M.md §5): positions saved from the Duel page with a goal, solved by the turn search against
 * every card of theirs the solver could see, and opened back on the Duel page — the position, or the line that solves it.
 * Paper and ink: the line is words, the cards are on the Duel page.
 */

/** The Puzzles tab: the puzzles beside the one chosen; on a phone the list over it. */
@Composable
internal fun PuzzlesTab(h: NeueHolders, phone: Boolean) {
    val z = h.puzzles
    LaunchedEffect(Unit) { z.load() }
    val chosen = z.selected?.let(z::byId) ?: z.puzzles.firstOrNull()
    if (z.loaded && z.puzzles.isEmpty()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(if (phone) 16.dp else 32.dp)) {
            EmptyState(
                "No puzzles yet.",
                "Save a position from the Duel page — the duel in play, a replay at its step, a DuelingBook replay — with Table › " +
                    "Save as puzzle, and a goal: lethal, their field clear, no answer left, or a board to end on. The search solves it " +
                    "against every card of theirs you could see.",
                inset = 0.dp,
            ) {
                Action("Go to the Duel page", { h.neue.go(Page.DUEL) }, Modifier.flushStart(), goes = true)
            }
            if (z.unreadable > 0) Words("${z.unreadable} puzzle file${if (z.unreadable == 1) " was" else "s were"} written by a newer version: update the app to read them.", quiet = true)
        }
        return
    }
    if (phone) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            z.puzzles.forEach { p -> key(p.id) { PuzzleRow(h, p, p.id == chosen?.id) } }
            Space(height = NuGrid.line / 2)
            chosen?.let { PuzzleView(h, it) }
        }
        return
    }
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.width(300.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Label("Your puzzles")
            Words("Positions saved from the Duel page, each with its goal. Table › Save as puzzle adds one.", quiet = true)
            z.puzzles.forEach { p -> key(p.id) { PuzzleRow(h, p, p.id == chosen?.id) } }
            if (z.unreadable > 0) Words("${z.unreadable} written by a newer version, left as they are.", quiet = true)
        }
        // Panes a gutter apart, no rule between them (§6.13).
        Space(width = NuGrid.gutter)
        Column(Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            chosen?.let { PuzzleView(h, it) }
        }
    }
}

/** One puzzle, chosen by a press: its title, its goal, and where its last solve stands. */
@Composable
private fun PuzzleRow(h: NeueHolders, p: MapPuzzle, chosen: Boolean) {
    val z = h.puzzles
    // Chosen is the triangle before the row, not an inverted row (Neue UI).
    Row(
        Modifier.fillMaxWidth()
            .cursorPointer(caption = "Show").muClickable { z.selected = p.id }.padding(vertical = 8.dp),
        verticalAlignment = Alignment.Top,
    ) {
        FocusMark(chosen, Modifier.padding(end = 8.dp, top = 4.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Words(p.title, medium = chosen, maxLines = 2)
            Words(p.goal.words(z::name), maxLines = 2)
            Label(verdictTag(h, p), quiet = true)
        }
    }
}

/** Where a puzzle's solve stands, in a few words. */
private fun verdictTag(h: NeueHolders, p: MapPuzzle): String {
    val z = h.puzzles
    if (z.solving == p.id) return "Solving…"
    val a = p.answer ?: return "Not solved yet"
    val v = PuzzleSolve.Verdict.entries.firstOrNull { it.name == a.verdict }?.words ?: "Not solved yet"
    return if (z.stale(p)) "$v · effects changed" else v
}

/** The puzzle chosen: its position and goal, its answer, and the ways to the Duel page. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PuzzleView(h: NeueHolders, p: MapPuzzle) {
    val z = h.puzzles
    var renaming by remember(p.id) { mutableStateOf(false) }
    var draft by remember(p.id) { mutableStateOf(p.title) }
    if (renaming) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Field(draft, { draft = it }, Modifier.widthIn(max = 360.dp), onSubmit = { z.rename(p.id, draft); renaming = false })
            Action("Cancel", { renaming = false; draft = p.title })
            Action("Keep", { z.rename(p.id, draft); renaming = false }, primary = true)
        }
    } else {
        Title(p.title, maxLines = 2)
    }
    Words("Goal: ${p.goal.words(z::name)}, by the end of the turn.")
    // Words that wrap: the position wraps on a phone rather than losing its end.
    Words(MapPuzzles.position(p))
    Words(
        listOfNotNull(
            p.from.ifBlank { null },
            if (p.knows == DuelBrief.FULL) "both seats' cards known" else "their hidden cards unknown",
        ).joinToString(" · "),
        quiet = true,
    )
    FlowRow(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Action("Open the position", { z.openPosition(p.id) }, goes = true)
        val line = z.solvedNow(p.id)?.takeIf { it.met }
        if (line != null) Action("Play the line", { z.playLine(p.id) }, goes = true)
        if (z.solving == p.id) {
            Working("Solving")
            Action("Stop", { z.stop() })
        } else {
            val why = PuzzleSolve.refusal(p)
            Action(if (p.answer == null) "Solve" else "Solve again", { z.solve(p.id) }, primary = true, enabled = why == null && z.solving == null, reason = why ?: z.solving?.let { "Another puzzle is being solved." })
        }
    }
    z.problem?.takeIf { z.selected == null || z.selected == p.id }?.let { Words(it, medium = true) }
    Space(height = NuGrid.line / 2)
    val a = p.answer
    if (a == null) {
        Words("Not solved yet. Solve searches every line the written effects allow from here, with their cards answering at the worst moment.", quiet = true)
    } else {
        Label("The answer")
        Words(PuzzleSolve.words(a))
        if (z.stale(p)) Words("The written effects of these cards have changed since: solve again for an answer that holds now.", medium = true)
        a.line.forEachIndexed { i, w ->
            Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Label((i + 1).toString().padStart(2, '0'), Modifier.width(20.dp), quiet = true)
                // Their moves are the other seat's: quiet, as the other seat's lines in a log are (§4).
                Words(w, quiet = w.startsWith("They: "))
            }
        }
        if (a.line.isNotEmpty() && z.solvedNow(p.id) == null) Words("Solve again to play the line on the Duel page.", quiet = true)
        Label((if (a.complete) "Every line searched" else "Cut short") + " · ${a.moves} moves · ${a.positions} tables", quiet = true)
    }
    Words(PuzzleSolve.assumes(p), quiet = true)
    Row(Modifier.flushStart().padding(top = 8.dp)) {
        Action("Rename", { renaming = true; draft = p.title })
        Action("Delete", { z.delete(p.id) })
    }
}

/** Save as puzzle (the Duel page's Table ▾): the table on screen kept with a goal and a name. */
@Composable
internal fun SavePuzzleDialog(h: NeueHolders) {
    val z = h.puzzles
    var title by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf(BoardGoals.kinds.first()) }
    var count by remember { mutableIntStateOf(2) }
    val why = z.saveRefusal()
    val goal = BoardGoals.of(kind.key, count)
    NuDialog(
        "Save as puzzle",
        { z.saving = false },
        width = 520.dp,
        description = "The table as it stands, kept with a goal for the seat whose turn it is. Solve it on the Mapper's Puzzles tab.",
        footer = {
            Action("Cancel", { z.saving = false })
            Action("Save puzzle", { goal?.let { z.save(it, title) } }, primary = true, enabled = why == null && goal != null, reason = why)
        },
    ) {
        Form {
            if (why != null) Words(why, medium = true)
            Field(title, { title = it }, Modifier.fillMaxWidth(), label = "Its name", placeholder = h.duel.shown?.state?.turn?.let { "Turn $it" }.orEmpty())
            // One goal of several, each a word that stays on while chosen (§6.5 A), one under another and flush.
            Labelled("The goal, by the end of the turn") {
                BoardGoals.kinds.forEach { k ->
                    key(k.key) { Action(k.words.replace(" N ", " $count "), { kind = k }, Modifier.flushStart(), toggled = k.key == kind.key, caption = "Choose") }
                }
            }
            if (kind.counted) Labelled("At least") { Choice.row(count, (1..5).toList(), { it.toString() }, { count = it }, Modifier.flushStart()) }
            Words("What the search will know of their cards is what you see of them now.", quiet = true)
        }
    }
}
