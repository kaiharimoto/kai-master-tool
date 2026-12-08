package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.theme.ink12
import com.kaiharimoto.neue.theme.ink25
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.GuideDoc
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.ReportPdf
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * A living document Ai keeps (1.0.54, kai: "a living document for each deck that is a guide that
 * Ai updates across sessions … formatted in Master UI and … PDF exportable"): a deck's guide, or
 * the person's profile (Learn About You). Read here as a document — its scores and how they moved,
 * its key cards, its sections numbered — and exported as the same thing in a PDF. It is the memory
 * file itself: what Ai writes in any session appears here, and the brain edits the words.
 */
@Composable
fun LivingDocDialog(ai: AiState) {
    val open = ai.docOpen ?: return
    val h = ai.h
    val scope = rememberCoroutineScope()
    var making by remember { mutableStateOf(false) }
    // Read afresh each time the document is opened, and after an edit in the brain.
    val stamp = remember(open) { mutableIntStateOf(0) }
    when (open) {
        is LivingDoc.Guide -> {
            // Read and sorted off the frame thread (1.1.11): the guide has no cap, and may be thousands of entries.
            val read by androidx.compose.runtime.produceState<GuideRead?>(null, open, stamp.intValue) {
                val deck = h.builder.deck.takeIf { h.builder.deckId == open.deckId }
                val print = deck?.let { Ledger.fingerprint(it, h.builder.index::byId) }
                val earlier = deck?.let { setOf(Ledger.fingerprintV1(it)) }.orEmpty()
                value = withContext(Dispatchers.IO) { GuideRead.of(ai, open.deckId, print, earlier) }
            }
            val doc = read?.doc ?: GuideDoc("", emptyList())
            val reports = read?.reports.orEmpty()
            NuDialog(
                title = "How ${open.deckName} plays",
                onDismiss = { ai.docOpen = null },
                width = 880.dp,
                description = "${ai.name}'s guide to this deck, kept across every Fine Tuning session. ${sessionsWords(reports.size)}." +
                    (read?.let { r -> if (r.doc.entryCount > 0) " ${r.doc.entryCount} entries, all of them here." else "" } ?: ""),
                scrolls = false,
                footer = {
                    Action("Edit in the brain", {
                        ai.docOpen = null
                        ai.memoryOpen = AiMemory.path(MemoryKind.GUIDE, open.deckId)
                    }, opens = true)
                    // Refactor guide (1.0.66): drop what does not help, sharpen the rest, put it in order.
                    Action("Refactor", {
                        ai.docOpen = null
                        ai.askTune(AiSession.MODE_REFACTOR)
                    }, opens = true, enabled = h.builder.deckId == open.deckId && !doc.isEmpty, reason = if (doc.isEmpty) "Nothing to refactor yet" else "Open the deck in the builder first")
                    // The reader's guide (1.0.67): the book written for people from these notes.
                    Action("Reader's guide", {
                        ai.docOpen = null
                        ai.openBook(open.deckId)
                    }, goes = true)
                    Action("Teach it more", {
                        ai.docOpen = null
                        ai.askTune()
                    }, opens = true, enabled = h.builder.deckId == open.deckId, reason = "Open the deck in the builder first")
                    Action(if (making) "Making the PDF…" else "Save the guide as a PDF", {
                        making = true
                        scope.launch {
                            try {
                                AiDocs.deliverGuide(h, open.deckId, open.deckName)
                            } finally {
                                making = false
                            }
                        }
                    }, primary = true, enabled = !making, reason = "The PDF is being made")
                },
            ) {
                // Every entry its own row of a lazy list (1.1.11): the whole guide, never cut, and light to scroll.
                val r = read
                LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (r == null) item { Words("Reading the guide…", quiet = true) }
                    if (r != null) item {
                        Form(Modifier.padding(bottom = NuGrid.line)) {
                            val latest = reports.lastOrNull()
                            if (latest != null) {
                                Labelled("How well it knows this deck") {
                                    ScoresRow(latest, reports)
                                    // Its why a step below the scores' own words, which end quiet just above it.
                                    if (latest.why.isNotBlank()) Words(latest.why, Modifier.padding(top = NuGrid.unit * 2))
                                }
                                if (reports.size >= 2) HistoryBars(reports.takeLast(8))
                            } else {
                                Words("No session has scored this deck yet: each Fine Tuning session ends with ${ai.name}'s confidence, and it shows here.", quiet = true)
                            }
                            val cards = remember(doc) { AiDocs.keyCards(h, doc) }
                            if (cards.isNotEmpty()) KeyCards(ai, cards)
                        }
                    }
                    // Each number's proof, as it stands (1.0.98, the evidence ledger): checked, stale, contradicted, estimate.
                    if (r != null) sections(r.doc, empty = "The guide is empty. Teach ${ai.name} the deck, let it study it, or have it learn it from first principles.") { e -> r.proofOf(e) }
                }
            }
        }
        LivingDoc.Profile -> {
            val doc = androidx.compose.runtime.produceState(GuideDoc("", emptyList()), stamp.intValue) {
                value = withContext(Dispatchers.IO) { GuideDoc.profile(ai.files.read(AiMemory.path(MemoryKind.USER))) }
            }.value
            NuDialog(
                title = "What ${ai.name} knows about you",
                onDismiss = { ai.docOpen = null },
                width = 760.dp,
                description = "Your profile: in front of ${ai.name} in every conversation, and built on each time it learns about you.",
                scrolls = false,
                footer = {
                    Action("Edit in the brain", {
                        ai.docOpen = null
                        ai.memoryOpen = AiMemory.path(MemoryKind.USER)
                    }, opens = true)
                    Action("Learn more about me", {
                        ai.docOpen = null
                        ai.profileAsk = true
                    }, primary = true, opens = true, enabled = ai.configured, reason = "Set up ${ai.name} first")
                },
            ) {
                LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    sections(doc, empty = "Nothing yet. Learn About You is an interview — your goals, your preferences, how you work — and what ${ai.name} learns is kept here.")
                }
            }
        }
    }
}

private fun sessionsWords(n: Int) = when (n) {
    0 -> "No sessions scored yet"
    1 -> "One session so far"
    else -> "$n sessions so far"
}

private const val MIRROR = "Mirror match"

/** The three scores side by side (§6.15): each a figure in Title with how it moved since last time, and what it measures. */
@Composable
internal fun ScoresRow(r: SessionReport, log: List<SessionReport>) {
    // A phone's column is a third of 360 dp: the short words, or "Understanding" is cut.
    val phone = LocalPhone.current
    Row(horizontalArrangement = Arrangement.spacedBy(if (phone) 14.dp else 20.dp)) {
        listOf(
            Triple(if (phone) "Knows it" else "Understanding", r.understanding, "What the deck is for, and how its cards fit") to ReportLog.change(log, r) { it.understanding },
            Triple(if (phone) "Plays it" else "Playing it", r.playing, "Piloting it, turn by turn") to ReportLog.change(log, r) { it.playing },
            Triple(MIRROR, r.mirror, "Best-of-three wins it expects against the same deck") to ReportLog.change(log, r) { it.mirror },
        ).forEach { (t, delta) ->
            val (label, value, caption) = t
            Column(Modifier.weight(1f)) {
                Label(label)
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    Title(if (label == MIRROR) "$value%" else value.toString())
                    if (label != MIRROR) Words("of 100", quiet = true)
                    delta?.let { Label(if (it == 0) "±0" else if (it > 0) "+$it" else "−${-it}", quiet = it < 0) }
                }
                Words(caption, quiet = true)
            }
        }
    }
}

/** The scores session by session, three bars a session in the ink ramp. */
@Composable
private fun HistoryBars(reports: List<SessionReport>) {
    val c = Nu.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("Session by session")
        Canvas(Modifier.fillMaxWidth().height(72.dp)) {
            val slot = size.width / reports.size
            val bar = minOf(14.dp.toPx(), (slot - 16.dp.toPx()) / 3)
            listOf(0f, 0.5f, 1f).forEach { v ->
                val y = size.height * (1 - v)
                drawLine(if (v == 0f) c.ink else c.ink12, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
            }
            reports.forEachIndexed { i, r ->
                val x0 = i * slot + (slot - 3 * bar - 4.dp.toPx()) / 2
                listOf(r.understanding to c.ink, r.playing to c.quiet, r.mirror to c.ink25).forEachIndexed { k, (v, g) ->
                    val hgt = size.height * v / 100f
                    drawRect(g, Offset(x0 + k * (bar + 2.dp.toPx()), size.height - hgt), Size(bar, hgt))
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            listOf("Understanding" to c.ink, "Playing it" to c.quiet, "Mirror match" to c.ink25).forEach { (name, g) ->
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(8.dp).background(g))
                    Words(name)
                }
            }
            Box(Modifier.weight(1f))
            Label("${reports.size} sessions", quiet = true)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KeyCards(ai: AiState, cards: List<ReportPdf.KeyCard>) {
    Labelled("Key cards") {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            cards.forEach { k ->
                val card = ai.h.builder.index.byId(k.id) ?: return@forEach
                Column(Modifier.width(84.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    NeueCard(card, Modifier.fillMaxWidth().aspectRatio(CARD_RATIO), foil = "off")
                    Label(card.name, maxLines = 2)
                }
            }
        }
    }
}

/**
 * Each section numbered over a rule, its entries as hanging lines with their cards in bold — each heading and each entry
 * an item of the lazy list it is put in (1.1.9), so a guide of any length is shown whole and scrolls lightly.
 */
private fun LazyListScope.sections(doc: GuideDoc, empty: String, proofOf: (String) -> Proven? = { null }) {
    if (doc.isEmpty) {
        item { Words(empty, quiet = true) }
        return
    }
    doc.sections.forEachIndexed { i, s ->
        item(key = "section-$i") {
            // A section's head: its number quiet, its name in Medium, its count quiet; two lines above it, where the rule stood (§6.13).
            Row(
                Modifier.padding(top = if (i == 0) 0.dp else NuGrid.line * 2),
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Label((i + 1).toString().padStart(2, '0'), quiet = true)
                Words(s.name, Modifier.weight(1f), medium = true)
                Label(s.entries.size.toString(), quiet = true)
            }
        }
        items(s.entries.size) { k ->
            val e = s.entries[k]
            val c = Nu.colors
            val f = LocalNuFonts.current
            Row(Modifier.padding(top = 2.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Label("–", quiet = true)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    NuText(styled(ChatMarkdown.inline(e)), Modifier.fillMaxWidth(), style = NuType.text(f), color = c.ink)
                    proofOf(e)?.let { p -> ProofLine(p) }
                }
            }
        }
    }
}

/**
 * A deck's guide as the living document shows it (1.1.9), read off the frame thread: the guide sorted by its labels,
 * the reports, and each entry's proof found by its words in one lookup, never a search of the ledger per entry.
 */
private class GuideRead(val doc: GuideDoc, val reports: List<SessionReport>, private val proofs: Map<String, Proven>) {
    fun proofOf(entry: String): Proven? = proofs[entry]

    companion object {
        fun of(ai: AiState, deckId: String, print: String?, also: Set<String> = emptySet()): GuideRead {
            val doc = GuideDoc.parse(ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId)))
            val ledger = Ledger.read(ai.files.read(Ledger.path(deckId))).let { l -> print?.let { Ledger.staleAgainst(l, it, also = also) } ?: l }
            // A section shows an entry without its label: a proof is found by the whole entry or by what follows the label.
            val proofs = HashMap<String, Proven>()
            ledger.forEach { p ->
                proofs.putIfAbsent(p.entry, p)
                proofs.putIfAbsent(GuideDoc.split(p.entry).second, p)
            }
            return GuideRead(doc, ai.files.reports(deckId), proofs)
        }
    }
}

/**
 * Where a guide entry's number came from (1.0.98): what checked it and on what, or why it no longer holds. Ink only:
 * a contradicted number is set in Medium, never in colour.
 */
@Composable
private fun ProofLine(p: Proven) {
    val words = when (p.status) {
        // Ai's own code said apart from the app's (W.4d), wherever a number shows its proof.
        Proven.Status.CHECKED -> (if (Evidence.byCode(p)) "Computed by Ai's code · " else "Checked · ") + p.proofs.joinToString(" · ") { proof -> Evidence.proofWords(proof) }
        else -> Ledger.mark(p).orEmpty().replaceFirstChar(Char::titlecase)
    }
    // A contradicted number is said in Medium, never in colour; a checked one is quiet.
    Words(words, medium = p.status == Proven.Status.CONTRADICTED, quiet = p.status == Proven.Status.CHECKED)
}

/**
 * How a Fine Tuning session ended (1.0.54), for the end dialog: the report Ai filed, with its PDF
 * and the guide's. Empty when it filed none.
 */
@Composable
internal fun EndReport(ai: AiState, report: SessionReport) {
    val c = Nu.colors
    val scope = rememberCoroutineScope()
    var making by remember { mutableStateOf(false) }
    val log = remember(report) { ai.files.reports(report.deckId).ifEmpty { listOf(report) } }
    Form {
        if (report.summary.isNotBlank()) NuText(styled(ChatMarkdown.inline(report.summary)), style = NuType.text(LocalNuFonts.current), color = c.ink)
        ScoresRow(report, log)
        if (report.why.isNotBlank()) Words(report.why)
        // The report's actions, the first flush with the words above (board `04-dialog`).
        Row(Modifier.flushStart()) {
            Action(if (making) "Making the PDF…" else "Save the report as a PDF", {
                making = true
                scope.launch {
                    try {
                        AiDocs.deliverReport(ai.h, report)
                    } finally {
                        making = false
                    }
                }
            }, enabled = !making, reason = "The PDF is being made")
            Action("Open the guide", { ai.docOpen = LivingDoc.Guide(report.deckId, report.deckName) }, opens = true)
        }
    }
}
