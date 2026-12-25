package com.kaiharimoto.neue.effects

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.duel.effects.FxFrom
import com.kaiharimoto.mastertool.core.duel.effects.FxCost
import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckCoverage
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCheck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardPlace
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Goldfish
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishBrowse
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishResult
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishSetup
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishWords
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandEnd
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandOutcome
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandPick
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.LineCount
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.NeedKind
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Needed
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.NotComputable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.TargetDraft
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/*
 * The goldfish in the Effects app (Phase D step 4, agent (c); `docs/phases/D.md` §5, §11): the open deck's end boards — made,
 * edited and deleted here without the vocabulary, Ai's marked as Ai's — then a run (going first or second, how many hands,
 * the seed) with its progress and Stop, and the result: the headline sentence, reached / no line / undecided in words, the
 * lines as strips of art, the written effects it trusted (open warnings accepted in place), the cards it played as inert
 * with Write these. **Every number opens its hands**, and a hand opens as a replay on the Duel page, unsaved unless kept.
 */

/** The open deck as the goldfish deals it. */
fun NeueHolders.goldfishDeck(): GoldfishDeck {
    val b = builder
    return GoldfishDeck(
        b.deck.main.map { it.value }, b.deck.extra.map { it.value }, b.deckId, Ledger.fingerprint(b.deck, b.index::byId), b.deckName,
        also = setOf(Ledger.fingerprintV1(b.deck)),
    )
}

/** What a run reads by: the library as the goldfish trusts it now (read here, on the main thread) and the pool. */
fun NeueHolders.goldfishKit(): GoldfishKit {
    val index = builder.index
    return GoldfishKit(effects.trust()) { code -> index.byId(CardId(code)) }
}

/** The goldfish, opened: Ai World's Effects app on its Goldfish tab (the palette's command). */
fun NeueHolders.openGoldfish() {
    effects.goldfishRuns.tab = EffectsTab.GOLDFISH
    neue.go(Page.WORLD)
    world.desk.open(BuiltInApp.EFFECTS.ref)
}

/** Hand [k] of the result on screen opened as a replay on the Duel page: not saved unless the person keeps it. */
fun NeueHolders.openGoldfishHand(k: Int): Job? {
    val runs = effects.goldfishRuns
    return runs.open(k, goldfishKit()) { r, replay ->
        duel.openGame(GoldfishBrowse.replayName(r, k), replay.game)
        neue.go(Page.DUEL)
        replay.problem?.let { neue.note = Note("The line stopped short: $it") }
    }
}

private fun name(h: NeueHolders): (Int) -> String {
    val index = h.builder.index
    return { code -> index.byId(CardId(code))?.name ?: "#$code" }
}

/** The goldfish tab of the Effects app, on the open deck. */
@Composable
internal fun GoldfishPane(h: NeueHolders) {
    val b = h.builder
    val runs = h.effects.goldfishRuns
    val deckId = b.deckId
    LaunchedEffect(deckId) { runs.on(deckId) }
    // Blocks two lines apart, where rules stood between them (NEUE-UI §6.13).
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(NuGrid.line * 2)) {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
            Label("The goldfish")
            Words(b.deckName.ifBlank { "Untitled deck" }, medium = true, maxLines = 1)
            Words(
                "Deals hands from a seed and searches the written effects for a line to an end board you name, in one turn with " +
                    "no opponent. Cards with no written effect are played as inert, so the number is a lower bound.",
            )
        }
        when {
            b.deck.totalCards == 0 -> Words("Open a deck in the builder: the goldfish deals its hands.")
            deckId == null -> Words("Save the deck first: its end boards and the results you keep are kept with it.")
            else -> {
                val doc by produceState(GoldfishDoc(deck = deckId), deckId, h.effects.goldfishRevision) {
                    value = withContext(Dispatchers.IO) { h.effects.goldfish(deckId) }
                }
                val editing = runs.editing
                if (editing != null) {
                    TargetEditor(h, deckId, editing)
                } else {
                    // What the goldfish can play of the deck, the inert cards dimmed (Phase G: one coverage, three places).
                    val coverage = remember(b.deck, h.effects.revision, h.effects.loaded) { DeckCoverage.of(h.goldfishDeck(), h.goldfishKit()) }
                    CoverageStrip(h, coverage, "the cards the goldfish plays as inert in ${b.deckName}")
                    Targets(h, deckId, doc)
                    RunControls(h, doc)
                    runs.shown?.let { s -> ResultView(h, s) }
                    Kept(h, doc)
                }
            }
        }
    }
}

// ---- End boards ---------------------------------------------------------------------------------------------------

/** The end board chosen: the one picked, else the first. */
private fun chosen(runs: GoldfishRuns, doc: GoldfishDoc): EndBoard? = runs.targetId?.let(doc::target) ?: doc.targets.firstOrNull()

@Composable
private fun Targets(h: NeueHolders, deckId: String, doc: GoldfishDoc) {
    val runs = h.effects.goldfishRuns
    val scope = rememberCoroutineScope()
    val chosen = chosen(runs, doc)
    var deleting by remember(deckId) { mutableStateOf<String?>(null) }
    val name = name(h)
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("End boards")
        if (doc.targets.isEmpty()) {
            Words("No end board yet. Make one: what the deck wants on the table after its first turn.", quiet = true)
        }
        doc.targets.forEach { t ->
            key(t.id) {
                // The one a run uses is named in Medium (a selected row, §6.14); a press on another chooses it.
                val on = t.id == chosen?.id
                Column(
                    Modifier.fillMaxWidth()
                        .cursorPointer(caption = if (on) null else "Run this one")
                        .muClickable { runs.targetId = t.id }
                        .semantics { selected = on }
                        .padding(vertical = NuGrid.unit),
                    verticalArrangement = Arrangement.spacedBy(NuGrid.unit),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                        Words(t.name, Modifier.weight(1f), medium = on, maxLines = 2)
                        if (t.by == EndBoard.AI) Label("${h.ai.name}'s", quiet = true)
                    }
                    Words(BoardCheck.words(t, name))
                    if (deleting == t.id) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                            Words("Delete “${t.name}”? Kept results keep their copy of it.", Modifier.weight(1f), medium = true)
                            Action("Cancel", { deleting = null })
                            Action("Delete", {
                                deleting = null
                                scope.launch {
                                    if (h.effects.updateGoldfish(deckId) { GoldfishCodec.dropTarget(it, t.id) } == null) h.neue.note = Note(Effects.GOLDFISH_HELD)
                                    else runs.forgetTarget(t.id)
                                }
                            }, primary = true)
                        }
                    } else {
                        Row(Modifier.flushStart()) {
                            Action("Edit", { runs.editing = GoldfishRuns.Editing(t.id, TargetDraft.of(t), t.by) })
                            Action("Delete", { deleting = t.id }, opens = true)
                        }
                    }
                }
            }
        }
        Action(
            "New end board",
            { runs.editing = GoldfishRuns.Editing(null, TargetDraft(), EndBoard.PERSON) },
            Modifier.flushStart(),
            enabled = doc.targets.size < GoldfishDoc.MOST_TARGETS,
            reason = "At most ${GoldfishDoc.MOST_TARGETS} end boards a deck: delete one first",
        )
    }
}

// ---- The run ------------------------------------------------------------------------------------------------------

/** The hand counts offered: a phone's default, the desk's, and two larger runs. */
private val HAND_COUNTS = listOf(Goldfish.PHONE_HANDS, Goldfish.DESK_HANDS, 5_000, Goldfish.MOST_HANDS)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RunControls(h: NeueHolders, doc: GoldfishDoc) {
    val runs = h.effects.goldfishRuns
    val phone = LocalPhone.current
    val target = chosen(runs, doc)
    val default = if (phone) Goldfish.PHONE_HANDS else Goldfish.DESK_HANDS
    val hands = runs.hands(default)
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Run")
        FlowRow(
            Modifier.flushStart(),
            horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
            verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Choice.row(runs.first, listOf(true, false), { if (it) "Going first" else "Going second" }, { runs.first = it })
            Choice.row(hands, (HAND_COUNTS + hands).distinct().sorted(), { GoldfishWords.count(it) }, { runs.handsText = it.toString() })
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Label("Seed")
                Field(runs.seedText, { t -> runs.seedText = t.filter { it.isDigit() || it == '-' }.take(18) }, Modifier.width(120.dp), placeholder = "1", dense = true)
                Action("Re-roll", { runs.reroll() }, caption = "Another seed: the next run deals other hands")
            }
        }
        Words("The same seed deals the same hands everywhere. ${GoldfishWords.count(hands)} hands, at most ${GoldfishWords.count(Goldfish.MOST_HANDS)}.", quiet = true)
        val busy = runs.busy
        if (busy) {
            val p = runs.progress
            // What is running, in its own words: the controls above may already be set for the next run.
            runs.running?.let { s ->
                Words(
                    "Running “${s.target.name}”: going ${if (s.first) "first" else "second"}, ${GoldfishWords.count(s.hands)} hands, seed ${s.seed}",
                    maxLines = 2,
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                Working(
                    p?.takeIf { it.total > 0 }?.let { GoldfishWords.pct(it.done.toDouble() / it.total) } ?: "Starting…",
                    p?.let(GoldfishBrowse::progressWords),
                    Modifier.weight(1f),
                )
                Action("Stop", { runs.stop() })
            }
        } else {
            val why = when {
                target == null -> "Make an end board first"
                !h.effects.loaded -> "The library of written effects is still being read"
                else -> null
            }
            Action(
                "Run",
                { target?.let { t -> runs.start(GoldfishSetup(h.goldfishDeck(), t, runs.first, hands, runs.seed), h.goldfishKit()) } },
                Modifier.flushStart(),
                primary = true,
                enabled = why == null,
                reason = why,
            )
        }
        runs.said?.let { Words(it) }
        runs.refusal?.let { Refusal(h, it) }
    }
}

/** A run that could not start: why, the cards it needs, and Write these (the person's go). */
@Composable
private fun Refusal(h: NeueHolders, nc: NotComputable) {
    // A problem in Medium (§6.12), where it stood in a frame.
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Not computable yet")
        Words(nc.why, medium = true)
        if (nc.cards.isNotEmpty()) {
            ArtStrip(h, nc.cards, if (LocalPhone.current) 44.dp else 56.dp)
            WriteThese(h, nc.cards, "the cards the end board “${nc.name}” needs")
        }
    }
}

/** **Write these** for [cards]: the cost said first, the person's go (`NeueHolders.go`). */
@Composable
internal fun WriteThese(h: NeueHolders, cards: List<Int>, what: String) {
    val deckId = h.builder.deckId
    val offer = remember(cards, h.effects.revision, h.effects.asked, h.ai.prefs.connection) { h.offerFor(cards, what, deckId) }
    Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Action(
            if (offer.toWrite.size <= 1) "Write it" else "Write these ${offer.toWrite.size}",
            { h.go(offer, FxFrom.PANE) },
            enabled = offer.toWrite.isNotEmpty() && h.neue.prefs.ai.enabled && !h.ai.running,
            reason = h.goBlocked(offer) ?: "${h.ai.name} is answering: wait, or Stop it first",
        )
        Words(FxCost.words(offer.estimate), Modifier.weight(1f), quiet = true)
    }
}

// ---- The result ---------------------------------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Composable
private fun ResultView(h: NeueHolders, s: GoldfishRuns.Shown) {
    val runs = h.effects.goldfishRuns
    val r = s.result
    val scope = rememberCoroutineScope()
    val name = name(h)
    val deck = h.builder.deck
    val copies = remember(deck, h.builder.index.size) {
        val canon = h.goldfishKitCanon()
        val counts = deck.main.map { canon(it.value) }.groupingBy { it }.eachCount()
        val f: (Int) -> Int = { counts[it] ?: 0 }
        f
    }
    val stale = remember(r, deck, h.effects.revision) {
        if (s.deckId != h.builder.deckId) emptyList()
        else GoldfishBrowse.stale(
            r, Ledger.fingerprint(deck, h.builder.index::byId), h.effects.trust().library((deck.main + deck.extra).map { it.value }),
            also = setOf(Ledger.fingerprintV1(deck)),
        )
    }
    // A result that arrives while the pane is open is brought into view: the headline, not the controls above it.
    val into = remember { BringIntoViewRequester() }
    val seen = remember { runs.reveal }
    LaunchedEffect(runs.reveal) { if (runs.reveal != seen) into.bringIntoView() }
    Column(Modifier.bringIntoViewRequester(into), verticalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Label(if (s.kept) "Kept result" else "Result")
            Words("“${r.target.name}”", Modifier.weight(1f), maxLines = 1)
            Action("Close", { runs.shown = null; runs.picked = null })
        }
        if (stale.isNotEmpty()) Words("Stale: ${stale.joinToString(", and ")}. Run it again for today's number.", medium = true)
        // The number big and plain; what follows it (the cards played as inert) in the body's tier, so a long list of
        // names never buries the number.
        val headline = remember(r, copies) { GoldfishWords.headline(r, name, copies) }
        val cut = headline.indexOf(". ").let { if (it < 0) headline.length else it + 1 }
        Title(headline.substring(0, cut), maxLines = 6)
        if (cut < headline.length) Words(headline.substring(cut).trim(), maxLines = 12)
        // Reached, no line and undecided, each with its share and its count: a press lists its hands (they stood as a bar
        // across the width too; the words say the same, NEUE-UI §6.19).
        FlowRow(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            listOf(HandEnd.REACHED, HandEnd.NO_LINE, HandEnd.UNDECIDED).forEach { end ->
                val pick = HandPick.End(end)
                val n = GoldfishBrowse.count(r, pick)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Action(
                        "${GoldfishBrowse.endWords(end)} ${GoldfishWords.pct(n.toDouble() / r.hands.coerceAtLeast(1))}",
                        { runs.pick(pick) },
                        toggled = runs.picked == pick,
                        caption = "List these hands",
                    )
                    Label(GoldfishWords.count(n), quiet = true)
                }
            }
        }
        (runs.picked as? HandPick.End)?.let { HandList(h, s, it) }
        Lines(h, s)
        Trust(h, r)
        Inert(h, s)
        r.notComputable.forEach { nc -> Words(nc.why) }
        if (!s.kept) {
            Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Action("Keep this result", { scope.launch { if (!runs.keep()) h.neue.note = Note(Effects.GOLDFISH_HELD) } }, enabled = s.deckId != null, reason = "Save the deck first")
                Words("Kept with the deck, its seed beside it, to compare with the next run. ${(r.ms / 100) / 10.0} s.", Modifier.weight(1f), quiet = true)
            }
        }
    }
}

private fun NeueHolders.goldfishKitCanon(): (Int) -> Int {
    val index = builder.index
    return { code -> index.byId(CardId(code))?.id?.value ?: code }
}

/** The lines found, each as its cards' art with the hands it reached; a line pressed lists them. */
@Composable
private fun Lines(h: NeueHolders, s: GoldfishRuns.Shown) {
    val runs = h.effects.goldfishRuns
    val r = s.result
    val phone = LocalPhone.current
    var all by remember(r) { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Lines")
        Words(GoldfishWords.lines(r), maxLines = 4)
        val shown = if (all) r.lines else r.lines.take(LINES)
        shown.forEachIndexed { i, line ->
            key(i) {
                val pick = HandPick.Line(i)
                val on = runs.picked == pick
                Column(
                    Modifier.fillMaxWidth()
                        .cursorPointer(caption = "List these hands")
                        .muClickable { runs.pick(pick) }
                        .semantics { selected = on }
                        .padding(vertical = NuGrid.unit),
                    verticalArrangement = Arrangement.spacedBy(NuGrid.unit),
                ) {
                    LineStrip(h, line, if (phone) 36.dp else 44.dp)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                        Words("${GoldfishWords.count(line.count)} hands · ${GoldfishWords.pct(line.count.toDouble() / r.hands.coerceAtLeast(1))}", medium = on, maxLines = 1)
                        if (line.touches.isNotEmpty()) Words("touches ${line.touches.joinToString { name(h)(it) }}, unknown", quiet = true)
                    }
                }
                if (on) HandList(h, s, pick)
            }
        }
        if (r.lines.size > LINES) Action(if (all) "Fewer lines" else "All ${r.lines.size} lines", { all = !all }, Modifier.flushStart())
    }
}

/** At most this many lines before "All N lines". */
private const val LINES = 6

/** A line as its cards' art in order, an arrow between; its words under the art where a card cannot be drawn. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LineStrip(h: NeueHolders, line: LineCount, width: Dp) {
    val index = h.builder.index
    // A result kept before the line carried its cards: read them off the skeleton's names.
    val cards = remember(line, index.size) {
        line.cards.ifEmpty {
            if (line.skeleton == "as dealt") emptyList()
            else line.skeleton.split(" → ").mapNotNull { part -> index.byName(part.removePrefix("Set "))?.id?.value }
        }
    }
    if (cards.isEmpty()) {
        Words(line.skeleton, maxLines = 3)
    } else {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            cards.forEachIndexed { i, code ->
                if (i > 0) Words("→", quiet = true)
                CardArt(h, code, width, dimmed = false, caption = "Open") { openCard(h, code) }
            }
        }
        Words(line.skeleton, quiet = true, maxLines = 3)
    }
}

/** The hands [pick] stands for, a page at a time, each its cards' art; a hand pressed opens as a replay. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun HandList(h: NeueHolders, s: GoldfishRuns.Shown, pick: HandPick) {
    val runs = h.effects.goldfishRuns
    val r = s.result
    val hands = remember(r, pick) { GoldfishBrowse.hands(r, pick) }
    val phone = LocalPhone.current
    // Pressed open, the list is brought into view.
    val into = remember { BringIntoViewRequester() }
    LaunchedEffect(pick) { into.bringIntoView() }
    // Set in a gutter under what opened it, where it stood on a wash: what it belongs to is told by where it starts (§6.13).
    Column(
        Modifier.fillMaxWidth().bringIntoViewRequester(into).padding(start = NuGrid.gutter, top = NuGrid.unit * 2, bottom = NuGrid.unit * 2),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Words(GoldfishBrowse.title(r, pick), Modifier.weight(1f), medium = true, maxLines = 3)
            Action("Close", { runs.pick(null) })
        }
        Words(GoldfishBrowse.explain(pick))
        s.why?.let { Words(it, medium = true) } ?: Words("Press a hand to watch it as a replay on the Duel page: the deal, then its line a step at a time.", quiet = true)
        hands.take(runs.listed).forEach { o -> key(o.index) { HandRow(h, s, o, if (phone) 30.dp else 44.dp) } }
        if (hands.size > runs.listed) {
            Action("${GoldfishWords.count(hands.size - runs.listed)} more — show ${GoldfishRuns.PAGE} more", { runs.listed += GoldfishRuns.PAGE }, Modifier.flushStart())
        }
        if (hands.isEmpty()) Words("No hands.", quiet = true)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun HandRow(h: NeueHolders, s: GoldfishRuns.Shown, o: HandOutcome, width: Dp) {
    val runs = h.effects.goldfishRuns
    val opens = s.setup != null
    val opening = runs.opening == o.index
    Row(
        Modifier.fillMaxWidth()
            .cursorPointer(caption = "Watch it as a replay", enabled = opens && runs.opening == null, reason = s.why ?: "Another hand is opening")
            .muClickable(enabled = opens && runs.opening == null) { h.openGoldfishHand(o.index) }
            .padding(vertical = NuGrid.unit),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        Column(Modifier.widthIn(min = 64.dp)) {
            Words(GoldfishBrowse.handName(o), maxLines = 1)
            Label(if (opening) "Opening…" else GoldfishBrowse.endWords(o.end), quiet = true)
        }
        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            o.hand.forEach { code -> CardThumb(h, code, width) }
        }
    }
}

/** The written effects the run trusted, and those with open warnings — accepted here, with why, or repaired. */
@Composable
private fun Trust(h: NeueHolders, r: GoldfishResult) {
    val name = name(h)
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Written effects it used")
        Words(GoldfishWords.trust(r, name), maxLines = 8)
        if (r.used.isNotEmpty()) ArtStrip(h, r.used, if (LocalPhone.current) 36.dp else 44.dp)
        r.warned.forEach { code ->
            key(code) {
                val e = h.effects.entry(code)
                Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                        CardArt(h, code, 36.dp, dimmed = false, caption = "Open") { openCard(h, code) }
                        Column(Modifier.weight(1f)) {
                            Words(name(code), medium = true, maxLines = 1)
                            Words(
                                if (e == null || e.open.isEmpty()) "Its warnings are settled: the next run says so."
                                else "${e.open.size} open warning${if (e.open.size == 1) "" else "s"}: accept with why if it is right, or repair it.",
                            )
                        }
                    }
                    e?.open?.forEach { f -> key(f.key) { WarningRow(h, code, f.key, "Warning${f.effect?.let { " · $it" }.orEmpty()}: ${f.message}") } }
                    if (e != null && e.open.isNotEmpty() && h.neue.prefs.ai.enabled) {
                        Action("Repair it", { h.writeEffects(listOf(code), FxFrom.PANE, "${name(code)}'s effect") }, Modifier.flushStart())
                    }
                }
            }
        }
    }
}

/** The cards played as inert: how many hands held one (pressable), their art, and Write these. */
@Composable
private fun Inert(h: NeueHolders, s: GoldfishRuns.Shown) {
    val runs = h.effects.goldfishRuns
    val r = s.result
    if (r.unknown.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Played as inert")
        Words(
            "${r.unknown.size} card${if (r.unknown.size == 1) "" else "s"} of the deck ha${if (r.unknown.size == 1) "s" else "ve"} no written effect the goldfish trusts: never activated, summoned or used as material.",
            maxLines = 4,
        )
        Row(Modifier.flushStart()) {
            Action("${GoldfishWords.count(r.heldUnknown)} hands held one", { runs.pick(HandPick.HeldUnknown) }, toggled = runs.picked == HandPick.HeldUnknown)
            if (r.touchedUnknown > 0) {
                Action("${GoldfishWords.count(r.touchedUnknown)} reached through one", { runs.pick(HandPick.TouchedUnknown) }, toggled = runs.picked == HandPick.TouchedUnknown)
            }
        }
        (runs.picked as? HandPick.HeldUnknown)?.let { HandList(h, s, it) }
        (runs.picked as? HandPick.TouchedUnknown)?.let { HandList(h, s, it) }
        ArtStrip(h, r.unknown, if (LocalPhone.current) 36.dp else 44.dp)
        WriteThese(h, r.unknown, "the cards the goldfish played as inert in ${h.builder.deckName}")
    }
}

// ---- Kept results -------------------------------------------------------------------------------------------------

@Composable
private fun Kept(h: NeueHolders, doc: GoldfishDoc) {
    val runs = h.effects.goldfishRuns
    val deck = h.builder.deck
    val fingerprint = remember(deck) { Ledger.fingerprint(deck, h.builder.index::byId) }
    val earlier = remember(deck) { Ledger.fingerprintV1(deck) }
    val library = remember(deck, h.effects.revision) { h.effects.trust().library((deck.main + deck.extra).map { it.value }) }
    val results = remember(doc) { GoldfishBrowse.newestFirst(doc.results) }
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label("Kept results")
        if (results.isEmpty()) Words("A result you keep stays here with its seed, to set beside the next run.", quiet = true)
        results.forEach { r ->
            key(r.at, r.seed, r.target.id) {
                val stale = GoldfishBrowse.stale(r, fingerprint, library, also = setOf(earlier))
                val on = runs.shown?.result == r
                Column(
                    Modifier.fillMaxWidth()
                        .cursorPointer(caption = "Show it")
                        .muClickable { runs.show(r, h.goldfishDeck()) }
                        .semantics { selected = on }
                        .padding(vertical = NuGrid.unit),
                ) {
                    Words(GoldfishBrowse.keptWords(r), medium = on, maxLines = 2)
                    Words(
                        listOfNotNull(
                            r.at.takeIf { it > 0 }?.let { java.text.SimpleDateFormat("d MMM yyyy, HH:mm").format(java.util.Date(it)) },
                            if (stale.isEmpty()) null else "stale: ${stale.joinToString(", ")}",
                        ).joinToString(" · ").ifEmpty { "kept" },
                        quiet = stale.isEmpty(),
                    )
                }
            }
        }
    }
}

// ---- The target editor --------------------------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TargetEditor(h: NeueHolders, deckId: String, e: GoldfishRuns.Editing) {
    val runs = h.effects.goldfishRuns
    val scope = rememberCoroutineScope()
    val name = name(h)
    val d = e.draft
    fun set(next: TargetDraft) { runs.editing = e.copy(draft = next) }
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
            Label(if (e.id == null) "New end board" else "Edit end board")
            if (e.by == EndBoard.AI) Words("${h.ai.name} named this one. Saved here, it is yours.", quiet = true)
            Field(d.name, { set(d.copy(name = it.take(120))) }, Modifier.fillMaxWidth(), placeholder = d.suggestedName(name))
        }
        BoardPlace.entries.forEach { p -> key(p) { PlaceEditor(h, e, p) } }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
            Column(Modifier.weight(1f)) {
                Words("Set Spells and Traps", maxLines = 1)
                Words("Face-down in your Spell & Trap Zones at the turn's end.", quiet = true)
            }
            Amount(d.set, { set(d.copy(set = it)) }, min = 0, max = TargetDraft.MOST, name = "Set Spells and Traps")
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
            Column(Modifier.weight(1f)) {
                Words("Interruptions", maxLines = 1)
                Words(
                    "Counted from the written effects on the board, never guessed: an effect usable on their turn that negates, or " +
                        "destroys, banishes or returns a card of theirs — one per once-per-turn.",
                    quiet = true,
                )
            }
            Amount(d.interruptions, { set(d.copy(interruptions = it)) }, min = 0, max = TargetDraft.MOST, name = "Interruptions")
        }
        if (d.kept.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
                Label("Also, as written")
                d.kept.forEachIndexed { i, cond ->
                    key(i) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                            Words(BoardCheck.words(cond, name), Modifier.weight(1f))
                            Action("Remove", { set(d.copy(kept = d.kept.filterIndexed { k, _ -> k != i })) })
                        }
                    }
                }
            }
        }
        val board = d.board(e.id ?: "", deckId, EndBoard.PERSON, 0L, name)
        Words(if (d.conditions == 0) "Nothing asked yet." else "Reads: ${BoardCheck.words(board, name)}.")
        val problem = d.problem()
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2, Alignment.End), modifier = Modifier.fillMaxWidth()) {
            Action("Cancel", { runs.editing = null })
            Action(
                "Save",
                {
                    val id = e.id ?: "t${System.currentTimeMillis().toString(36)}"
                    val target = d.board(id, deckId, EndBoard.PERSON, System.currentTimeMillis(), name)
                    // What was made stays on screen until it is kept.
                    scope.launch {
                        if (h.effects.putTarget(deckId, target) == null) {
                            h.neue.note = Note(Effects.GOLDFISH_HELD)
                        } else if (h.builder.deckId == deckId) {
                            runs.targetId = id
                            runs.editing = null
                        }
                    }
                },
                primary = true,
                enabled = problem == null,
                reason = problem,
            )
        }
    }
}

/** One place's needs — each its art (or its kind's words), a count and ×, "any one of these", and Add with its picker. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PlaceEditor(h: NeueHolders, e: GoldfishRuns.Editing, p: BoardPlace) {
    val runs = h.effects.goldfishRuns
    val name = name(h)
    val d = e.draft
    val s = d.section(p)
    val phone = LocalPhone.current
    fun set(next: TargetDraft) { runs.editing = (runs.editing ?: e).copy(draft = next) }
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Label(p.words, Modifier.weight(1f))
            val picking = e.picking == p
            Action(
                if (picking) "Done" else "Add",
                { runs.editing = (runs.editing ?: e).copy(picking = if (picking) null else p) },
            )
        }
        s.needs.forEach { need ->
            key(need.what) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                    when (val w = need.what) {
                        is Needed.Card -> CardArt(h, w.code, 36.dp, dimmed = false, caption = "Open") { openCard(h, w.code) }
                        else -> Box(Modifier.size(36.dp, 52.dp))
                    }
                    Words(TargetDraft.needWords(need.copy(n = 1), name).removePrefix("1 "), Modifier.weight(1f), maxLines = 2)
                    Amount(need.n, { set(d.count(p, need.what, it)) }, min = 1, max = TargetDraft.MOST)
                    Glyph("×", { set(d.remove(p, need.what)) }, label = "Take it out")
                }
            }
        }
        if (s.needs.size >= 2) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Words("Any one of these is enough")
                Toggle(s.anyOne, { set(d.anyOne(p, it)) }, name = "Any one of these is enough")
            }
        }
        if (e.picking == p) {
            val index = h.builder.index
            val deck = h.builder.deck
            val cards = remember(deck, index.size, p) {
                val canon = h.goldfishKitCanon()
                val main = deck.main.map { canon(it.value) }.distinct()
                val extra = deck.extra.map { canon(it.value) }.distinct()
                if (p == BoardPlace.FIELD) extra + main else if (p == BoardPlace.HAND) main else main + extra
            }
            // In a gutter under Add, where it stood on a wash.
            Column(Modifier.fillMaxWidth().padding(start = NuGrid.gutter), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Words("Pick by art: the deck's cards. Or a kind, below.", quiet = true)
                BoxWithConstraints(Modifier.fillMaxWidth()) {
                    val across = if (phone) 5 else 8
                    val w = ((maxWidth - 4.dp * (across - 1)) / across).coerceIn(40.dp, 64.dp)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        cards.forEach { code ->
                            key(code) {
                                val had = s.needs.any { it.what == Needed.Card(code) }
                                CardArt(h, code, w, dimmed = had, caption = if (had) "One more" else "Add it") { set(d.add(p, Needed.Card(code))) }
                            }
                        }
                    }
                }
                FlowRow(Modifier.flushStart()) {
                    NeedKind.offered(p).forEach { k ->
                        val had = s.needs.any { it.what == Needed.Kind(k) }
                        Action("Any ${k.words}", { set(d.add(p, Needed.Kind(k))) }, toggled = had, caption = "Add it")
                    }
                }
            }
        }
    }
}

// ---- Art ----------------------------------------------------------------------------------------------------------

/** Cards' art in a row that wraps, each opening the card. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ArtStrip(h: NeueHolders, cards: List<Int>, width: Dp) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        cards.forEach { code -> key(code) { CardArt(h, code, width, dimmed = false, caption = "Open") { openCard(h, code) } } }
    }
}

/** A card in a hand's row: its art, small, not a target of its own (the row opens the hand). */
@Composable
private fun CardThumb(h: NeueHolders, code: Int, width: Dp) {
    val card = h.builder.index.byId(CardId(code))
    if (card == null) {
        Box(Modifier.width(width).height(width / CARD_RATIO))
    } else {
        NeueCard(card, Modifier.width(width), format = h.builder.format, foil = "off")
    }
}

/** Opens [code] large, in the card viewer. */
private fun openCard(h: NeueHolders, code: Int) {
    h.builder.index.byId(CardId(code))?.let { h.neue.viewing = Viewing(it, null, 0) }
}
