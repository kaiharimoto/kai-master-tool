package com.kaiharimoto.neue.mapper

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.effects.FxFrom
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressRun
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSet
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSuite
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressWords
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.effects.goldfishDeck
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.effects.writeEffects
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid

/*
 * The Stress tab (Phase E, E.1; M.md §3, E.md §4.1): the interruptions a deck is tested against — its suite — and what the
 * boards and starters keep through each set. The other seat holds the set in hand and answers at the worst moment, knowing
 * the hand: the worst case. Every number comes from the engine playing the written effects; a card of a set with no written
 * effect is named, with Write these, and nothing is tested until the person asks for it.
 */

/** The Stress tab: the suite beside the set chosen; on a phone the suite as a row of sets over it. */
@Composable
internal fun StressTab(h: NeueHolders, phone: Boolean) {
    val m = h.mapper
    LaunchedEffect(Unit) { h.field.load() }
    val set = m.shownSet()
    if (m.suite.sets.isEmpty()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(if (phone) 16.dp else 32.dp)) {
            // A column of its own, so the field is a field's width and not the window's.
            Column(Modifier.widthIn(max = 560.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                EmptyState(
                    "No interruptions to test against yet.",
                    "Add the hand traps you expect to face: the other seat holds them, nothing else, and answers at the worst moment for " +
                        "you. What each board and starter keeps through them is measured by the engine, from the effects that are written.",
                )
                AddSet(h, null)
            }
        }
        return
    }
    if (phone) {
        Column(Modifier.fillMaxSize()) {
            SuiteChips(h)
            Space(height = NuGrid.line / 2)
            Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                set?.let { SetView(h, it, phone) }
                Space(height = NuGrid.line / 2)
                AddSet(h, set)
            }
        }
        val open = m.stressStarter?.let { s -> set?.let { m.stressReport(it.key) }?.hands?.firstOrNull { it.starter == s } }
        if (open != null && set != null) NuDialog("Through ${setWords(h, set)}", { m.stressStarter = null }) { HandLine(h, set, open) }
        return
    }
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.width(300.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Label("The suite")
            Words("What the other seat holds, a set at a time: in hand, nothing on the field, answering at the worst moment for you.", quiet = true)
            m.suite.sets.forEach { s -> key(s.key) { SetRow(h, s, s.key == set?.key) } }
            Space(height = NuGrid.line / 2)
            AddSet(h, set)
        }
        // Panes a gutter apart, no rule between them (§6.13).
        Space(width = NuGrid.gutter)
        Column(Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            set?.let { SetView(h, it, phone) }
        }
        val open = m.stressStarter?.let { s -> set?.let { m.stressReport(it.key) }?.hands?.firstOrNull { it.starter == s } }
        if (open != null && set != null) {
            Space(width = NuGrid.gutter)
            Box(Modifier.width(380.dp).fillMaxHeight()) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp)) { HandLine(h, set, open) }
            }
        }
    }
}

/** A set's cards in words: "Ash Blossom & Joyous Spring + Effect Veiler". */
internal fun setWords(h: NeueHolders, s: StressSet): String = StressSuite.words(s.key) { name(h, it) }

/** One set of the suite, chosen by a press: its cards, whose it is, and what is not written yet. */
@Composable
private fun SetRow(h: NeueHolders, s: StressSet, chosen: Boolean) {
    val m = h.mapper
    // Chosen is the triangle before the row, not an inverted row (Neue UI).
    Row(
        Modifier.fillMaxWidth()
            .cursorPointer(caption = "Show").muClickable { m.stressSet = s.key; m.stressStarter = null }.padding(vertical = 8.dp),
        verticalAlignment = Alignment.Top,
    ) {
        FocusMark(chosen, Modifier.padding(end = 8.dp, top = 8.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                s.cards.forEach { id -> key(id) { BoardCard(h, Shown(id), 28.dp) } }
            }
            Words(setWords(h, s), medium = chosen, maxLines = 3)
            if (s.by == StressSet.AI) Words("Ai's: ${s.why.ifBlank { "proposed" }}")
            else if (s.why.isNotBlank()) Words(s.why)
        }
    }
}

/** The suite on a phone: a row of sets to choose from. */
@Composable
private fun SuiteChips(h: NeueHolders) {
    val m = h.mapper
    val chosen = m.shownSet()?.key
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        m.suite.sets.forEach { s ->
            key(s.key) {
                // The sets are one choice (§6.5 A): the one shown in Medium, the rest quiet.
                Action(
                    StressSuite.short(s.key) { name(h, it) },
                    { m.stressSet = s.key; m.stressStarter = null },
                    toggled = s.key == chosen,
                )
            }
        }
    }
}

/** A card added by name: alone as a new set, or into the set shown; and the field's sets proposed. */
@Composable
private fun AddSet(h: NeueHolders, shown: StressSet?) {
    val m = h.mapper
    var text by remember { mutableStateOf("") }
    val found = remember(text, h.builder.index) {
        if (text.trim().length < 2) null else h.builder.index.search(text.trim(), limit = 1).cards.firstOrNull()
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("Add a card")
        Field(text, { text = it }, Modifier.fillMaxWidth(), placeholder = "A card's name", onSubmit = {
            found?.let { m.putSet(StressSet(listOf(h.goldfishKit().canonical(it.id.value)), at = System.currentTimeMillis())); text = "" }
        })
        if (found != null) {
            Words(found.name)
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("As a set", {
                    m.putSet(StressSet(listOf(h.goldfishKit().canonical(found.id.value)), at = System.currentTimeMillis()))
                    text = ""
                })
                if (shown != null) Action("With ${StressSuite.short(shown.key) { name(h, it) }}", {
                    m.removeSet(shown.key)
                    m.putSet(shown.copy(cards = (shown.cards + h.goldfishKit().canonical(found.id.value)).sorted()))
                    text = ""
                })
            }
        } else if (text.trim().length >= 2) Words("No card by that name.", quiet = true)
        val profile = h.field.read?.profile
        if (profile != null) {
            val proposals = remember(profile, m.suite) {
                StressSuite.fromField(profile, { h.builder.index.byId(it) }, at = System.currentTimeMillis()).filter { m.suite.byKey(it.key) == null }
            }
            if (proposals.isNotEmpty()) {
                Action("Add the field's ${proposals.size}", { proposals.forEach { m.putSet(it) } }, Modifier.flushStart())
                Words("What the field plays most, alone and the top two together: ${proposals.take(3).joinToString { setWords(h, it) }}" + (if (proposals.size > 3) "…" else "."), quiet = true)
            }
        } else {
            Words("Read the field on the Prep page, and its most played answers are offered here.", quiet = true)
        }
    }
}

/** One set: what is tested, the run, then what the starters and the boards keep through it. */
@Composable
private fun SetView(h: NeueHolders, s: StressSet, phone: Boolean) {
    val m = h.mapper
    val kit = remember(h.effects.revision, h.builder.index) { h.goldfishKit() }
    val missing = remember(s, kit) { StressRun.missing(s, kit) }
    Title("Through ${setWords(h, s)}", maxLines = 3)
    Words(
        "The other seat holds ${if (s.cards.size == 1) "it" else "them"} in hand, nothing else, and answers at the worst moment for you, " +
            "knowing your hand. ${if (m.first) "Going first." else "Going second."}",
    )
    if (missing.isNotEmpty()) {
        // What stands in the way, in Medium (an ask), and its press: no box round it.
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Words("Not written yet: ${missing.joinToString { name(h, it) }}. A card with no written effect cannot answer, so nothing is tested until it is.", medium = true)
            Action(
                if (missing.size == 1) "Write it" else "Write these ${missing.size}",
                { h.writeEffects(missing, FxFrom.STRESS, "the stress suite: ${setWords(h, s)}") },
                Modifier.flushStart(),
                primary = true,
            )
        }
    }
    Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Action("Remove the set", { m.removeSet(s.key) })
        Action(
            "Stress test", { runStress(h, s) }, primary = true,
            enabled = !m.busy && missing.isEmpty() && m.side.library.live.isNotEmpty(),
            reason = when {
                m.busy -> "A run is going"
                missing.isNotEmpty() -> "Write its effects first"
                else -> "Map the starters first: there is nothing to test"
            },
        )
    }
    val report = m.stressReport(s.key)
    BoardsKept(h, s, phone)
    Space(height = NuGrid.line / 2)
    Label("Starters")
    if (report == null || report.hands.isEmpty()) {
        Words(
            if (m.side.starters == null) "Map the starters, then stress test: each starter's hand is tested whole, for the most it can guarantee and the line that does."
            else "Stress test to see each starter's guarantee and the line that keeps it.",
            quiet = true,
        )
    } else {
        report.hands.forEach { hand -> key(hand.starter.joinToString(",")) { HandRow(h, s, hand, phone) } }
    }
}

/** What the library's boards keep through [s]: how many keep how much, against what they make unopposed. */
@Composable
private fun BoardsKept(h: NeueHolders, s: StressSet, phone: Boolean) {
    val m = h.mapper
    val head = BoardTraits.THROUGH + s.key
    val live = m.side.library.live
    val tested = remember(live, s.key) { live.filter { s.key in it.traits.through } }
    Label("Boards")
    if (tested.isEmpty()) {
        Words("No board is tested through it yet: the run tests the first ${StressRun.MOST_BOARDS} of the library, in its order on screen.", quiet = true)
        return
    }
    val byKeep = remember(tested, s.key) { tested.groupingBy { it.traits.through.getValue(s.key) }.eachCount().toSortedMap(compareByDescending { it }) }
    Row(horizontalArrangement = Arrangement.spacedBy(if (phone) 16.dp else 24.dp)) {
        byKeep.forEach { (keeps, n) ->
            Column {
                Title(keeps.toString())
                Words("kept by ${n} board${if (n == 1) "" else "s"}")
            }
        }
    }
    val dropped = tested.count { it.traits.through.getValue(s.key) < it.traits.interruptions }
    Words(
        "${tested.size} of ${live.size} boards tested. $dropped lose interruptions to it when their line is answered at its worst point; " +
            "the rest keep every one.",
    )
    Action("Weigh it in the library", {
        m.weigh(head, 1.0)
        m.tab = MapperTab.LIBRARY
    }, Modifier.flushStart(), goes = true)
}

/** One starter's test: its cards, what it guarantees of what it makes, and where they answer. */
@Composable
private fun HandRow(h: NeueHolders, s: StressSet, hand: StressRun.Hand, phone: Boolean) {
    val m = h.mapper
    val chosen = m.stressStarter == hand.starter
    val r = hand.result
    Row(
        Modifier.fillMaxWidth()
            .cursorPointer(caption = "Read").muClickable { m.stressStarter = hand.starter }.padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FocusMark(chosen)
        if (!phone) Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { hand.starter.forEach { id -> key(id) { BoardCard(h, Shown(id), 32.dp) } } }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Words(hand.starter.joinToString(" + ") { name(h, it) }, medium = chosen, maxLines = 2)
            val chokes = StressWords.chokes(r) { name(h, it) }
            Words(if (chokes.isEmpty()) "They never need to answer" else "They answer: ${chokes.joinToString("; ")}", quiet = true, maxLines = 2)
        }
        Words((if (r.complete) "" else "≥") + "${r.guarantee}" + (r.unopposed?.let { " / $it" } ?: ""), maxLines = 1)
    }
}

/** A starter's stress line, step by step, with what it guarantees and what playing around costs. */
@Composable
internal fun HandLine(h: NeueHolders, s: StressSet, hand: StressRun.Hand) {
    val r = hand.result
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Title(hand.starter.joinToString(" + ") { name(h, it) }, maxLines = 3)
        Words(StressWords.guarantee(r, setWords(h, s)) + ".")
        Words(
            if (r.complete) "Searched to the end: no line keeps more." else "Cut short after ${r.moves} engine moves: at least this, perhaps more.",
            quiet = true,
        )
        Label("The line")
        StressWords.line(r) { name(h, it) }.forEachIndexed { i, step ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Label("${i + 1}".padStart(2, '0'), quiet = true)
                // Their answers are what the line is about: in Medium.
                Words(step, medium = step.startsWith("They answer"))
            }
        }
        StressWords.cost(r)?.let { Words(it) }
        r.end?.let { end ->
            Label("The board it keeps")
            FieldStrip(h, end, 40.dp, most = 8)
        }
    }
}

/** [s] stressed against the library in its order on screen, and the starter table. */
internal fun runStress(h: NeueHolders, s: StressSet) {
    val m = h.mapper
    if (m.busy || !h.effects.loaded) return
    val keys = m.ordered().filterNot { it.entry.stale }.map { it.entry.key }
    m.startStress(h.goldfishDeck(), h.goldfishKit(), s, keys)
}
