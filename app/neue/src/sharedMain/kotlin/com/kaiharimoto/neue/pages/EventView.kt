package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.prep.EventOdds
import com.kaiharimoto.mastertool.core.prep.PracticePlan
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.remote.DeckFormat
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.world.MatchMath
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Figure
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.prep.RangeLine
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.web.Webs
import kotlin.math.round
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/*
 * Format as the event (Phase G, G.5; mockup B): where the event is won or lost. The field as one strip; a row per deck with
 * your match win against it (its range and the games behind it), how far its siding is written, what it costs you — its
 * share times the matches you lose to it — and the roll's call; Shootout's rates beside Prep's when they have been read;
 * and what to practise next. Read from the same reading as Prep ([EventOdds]).
 */

/**
 * The field in numbers (NEUE-UI §6.19: a chart that was decoration becomes its figures): each deck's share of the room,
 * yours in Medium, where a strip of shares in steps of ink stood above them.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FieldStrip(web: DeckWeb, names: Map<String, String>, other: Int) {
    val parts = web.entries.filter { (it.share ?: 0) > 0 }.map { Triple(names[it.deckId] ?: "A deck", it.share!!, it.mine) } +
        listOfNotNull(other.takeIf { it > 0 }?.let { Triple("The rest of the room", it, false) })
    if (parts.isEmpty()) return
    Column {
        Label("The room")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
            parts.forEach { (name, share, mine) -> Words("${if (mine) "★ " else ""}$name $share%", medium = mine) }
        }
    }
}

/** A share's source in a word (Phase G, F3): where the number came from. */
internal fun sourceWord(source: String?): String? = when (source) {
    WebEntry.SOURCE_TOPS -> "top cuts"
    WebEntry.SOURCE_ESTIMATE -> "estimate"
    WebEntry.SOURCE_HAND -> "yours"
    else -> null
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EventTable(web: DeckWeb, decks: List<StoredDeck>, state: DeckBuilderState, neue: NeueState, webs: Webs, modifier: Modifier, scrolls: Boolean = true) {
    val h = LocalEffectsHolders.current ?: return
    val phone = LocalPhone.current
    val mine = decks.filter { web.entry(it.entry.id)?.mine == true }
    if (mine.isEmpty()) {
        EmptyState("None of these decks is marked as yours.", "Mark the deck you play — Mine, on its tile — and the event is read from its side: your match win against each deck, and what each costs you.")
        return
    }
    var asId by remember(web.id) { mutableStateOf(mine.first().entry.id) }
    val me = mine.firstOrNull { it.entry.id == asId } ?: mine.first()
    // The event this web is the field of, for the rest of the room and the clock; else none.
    val event = h.prep.doc.events.firstOrNull { it.webId == web.id && it.deckId == me.entry.id } ?: h.prep.doc.events.firstOrNull { it.webId == web.id }
    val doc = h.prep.doc
    val names = remember(decks) { decks.associate { it.entry.id to it.entry.name } }
    val reading by produceState<EventOdds.Reading?>(null, doc.games, doc.sources, doc.earlier, web.entries, event, me.entry.id, h.versions.revision, names) {
        // The deck's games from the one ledger (Phase G, G.8), as Prep reads them.
        val games = h.ledger(me.entry.id, web, h.prep.doc).games
        value = withContext(Dispatchers.Default) {
            EventOdds.read(games, web.entries, event ?: PrepEvent("", "", ""), me.entry.id, me.entry.name, names = names)
        }
    }
    val siding = webs.sidingOf(me, state)
    val scroll = rememberScrollState()
    BoxWithConstraints(modifier) {
        // The narrow table by width, not by phone: a tablet held upright gave the desk's columns 431 dp and the
        // names none (the red team, 2026-10).
        val phone = phone || maxWidth < 640.dp
        Column((if (scrolls) Modifier.fillMaxSize().verticalScroll(scroll) else Modifier.fillMaxWidth()).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (mine.size > 1) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                mine.forEach { d -> Tag("★ ${d.entry.name}", d.entry.id == me.entry.id, { asId = d.entry.id }, caption = "Read as") }
            }
            FieldStrip(web, names, event?.otherShare ?: 0)
            val r = reading
            val i = r?.interval
            if (r != null && i != null) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Column(Modifier.width(if (phone) 140.dp else 220.dp)) {
                        // The one figure in Title (NEUE-UI §3): its label above, its range under it.
                        Figure("Your match win", EventOdds.pct(i.point), big = true)
                        Words("${EventOdds.pct(i.low)}–${EventOdds.pct(i.high)} · ${EventOdds.gamesWords(r.games)}")
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        r.cut?.let { Words("Top ${r.swiss?.topCut}: ${EventOdds.pct(it)} at this rate. ${r.cutRecord}.") }
                        r.next?.takeIf { it.gain >= 0.5 }?.let { Words("Practise next: ${PracticePlan.words(it)}.") }
                    }
                }
            } else if (r != null) {
                Words("Give the decks their shares (a tile's menu) and your match win against the field stands here with its range.", quiet = true)
            }
            FieldBlock(state)
            EventRows(r, web, decks, me, state, neue, siding, phone)
            Words("Your match win against each deck is best of three from your logged games (Prep), with its 95% range. What it costs you is its share times the matches you lose to it, in points of your event's match win: the deck to work on first. Shares are of the room as you set them; a share taken from top cuts over-counts strong decks.", quiet = true)
        }
        if (scrolls) ScrollbarFor(scroll)
    }
}

@Composable
private fun EventRows(
    r: EventOdds.Reading?,
    web: DeckWeb,
    decks: List<StoredDeck>,
    me: StoredDeck,
    state: DeckBuilderState,
    neue: NeueState,
    siding: DeckSiding,
    phone: Boolean,
) {
    val h = LocalEffectsHolders.current ?: return
    val opponents = decks.filter { it.entry.id != me.entry.id }
    val total = (r?.shares?.values?.sum() ?: 0) + (r?.other?.share ?: 0)
    val rows = r?.rows.orEmpty().associateBy { it.opponent }
    // Each deck's match win and its range, and what it costs: share × matches lost, in points of the event's match win.
    class Line(val deck: StoredDeck, val share: Int, val win: Double, val low: Double, val high: Double, val games: Int, val cost: Double)
    val lines = remember(r, decks, web.entries, me.entry.id) {
        opponents.map { o ->
            val share = web.entry(o.entry.id)?.share ?: 0
            val row = rows[o.entry.id]
            val point = TestStats.matchAgainst(row)
            val range = MatchMath.field(listOfNotNull(row), mapOf(o.entry.id to 100), draws = 1500)
            Line(o, share, point, range.low, range.high, row?.all?.games ?: 0, if (total > 0) 100.0 * share / total * (1 - point) else 0.0)
        }.sortedByDescending { it.cost }
    }
    if (!phone) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label("Deck", Modifier.weight(1.4f), quiet = true)
            Label("Share", Modifier.width(88.dp), quiet = true)
            Label("Your match win", Modifier.weight(1.2f), quiet = true)
            Label("Siding", Modifier.width(96.dp), quiet = true)
            Label("Costs you", Modifier.width(88.dp), quiet = true)
            Label("Win the roll", Modifier.weight(1f), quiet = true)
        }
    }
    lines.forEach { l ->
        key(l.deck.entry.id) {
            val m = siding.against(l.deck.entry.id, l.deck.entry.name)
            val plans = m?.let { x -> Turn.entries.count { x.plan(it).sided } } ?: 0
            val entry = web.entry(l.deck.entry.id)
            val call = r?.calls?.get(l.deck.entry.id)
            val shootout = if (h.shootoutStarted) h.shootout.rates[h.shootout.ratesKey(me.entry.id, l.deck.entry.id)] else null
            val name: @Composable (Modifier) -> Unit = { mod ->
                Row(mod, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    faces(l.deck, neue, state).take(2).forEach { NeueCard(it, Modifier.size(20.dp, 29.dp), foil = "off") }
                    Words(l.deck.entry.name, Modifier.weight(1f), maxLines = 2)
                }
            }
            val win: @Composable (Modifier) -> Unit = { mod ->
                Column(mod, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    RangeLine(l.low, l.win, l.high, Modifier.fillMaxWidth().height(10.dp), faint = l.games < 5)
                    Words("${EventOdds.pct(l.win)} (${EventOdds.pct(l.low)}–${EventOdds.pct(l.high)}) · ${EventOdds.gamesWords(l.games)}", quiet = l.games < 5, maxLines = 1)
                    shootout?.let { s ->
                        val g1 = listOfNotNull(s[Stratum.G1_FIRST], s[Stratum.G1_SECOND])
                        if (g1.size == 2) Words("Shootout, Game 1: ${round(g1[0].value).toInt()}% first · ${round(g1[1].value).toInt()}% second", quiet = true, maxLines = 1)
                    }
                }
            }
            if (phone) {
                Column(Modifier.fillMaxWidth().padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    name(Modifier.fillMaxWidth())
                    Words("${l.share}% of the room" + (sourceWord(entry?.shareSource)?.let { " ($it)" } ?: "") + " · costs you ${round(l.cost).toInt()} points · $plans of 2 plans")
                    win(Modifier.fillMaxWidth())
                    call?.let { Words("Win the roll: ${EventOdds.callWords(it)}") }
                    Action(if (plans > 0) "Siding" else "Write the plans", { h.webs.side(me.entry.id, l.deck.entry.id) })
                }
            } else {
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    name(Modifier.weight(1.4f))
                    Column(Modifier.width(88.dp)) {
                        Words("${l.share}%")
                        sourceWord(entry?.shareSource)?.let { Words(it, quiet = true, maxLines = 1) }
                    }
                    win(Modifier.weight(1.2f))
                    Box(Modifier.width(96.dp)) {
                        Action("$plans of 2", { h.webs.side(me.entry.id, l.deck.entry.id) })
                    }
                    Words(if (l.share == 0) "--" else "−${round(l.cost).toInt()}", Modifier.width(88.dp))
                    Words(call?.let(EventOdds::callWords) ?: "", Modifier.weight(1f), maxLines = 2)
                }
            }
        }
    }
    Spacer(Modifier.height(4.dp))
}

/**
 * What the field interrupts with (Phase G, G.5; the red team's F1): from the lists last read, how often it opens a hand trap
 * or a negate going first and second, and the cards it plays most; "Read the field" fetches the lists for someone without Ai.
 */
@Composable
private fun FieldBlock(state: DeckBuilderState) {
    val h = LocalEffectsHolders.current ?: return
    val f = h.field
    LaunchedEffect(Unit) { f.load() }
    val read = f.read
    Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label("What the field interrupts with")
            if (read == null) {
                Words("Read the field to see the hand traps and negates of every list that topped lately, and how often it opens them.", quiet = true)
            } else {
                val o = read.profile.field
                Words("It opens a hand trap or a negate ${EventOdds.pct(o.one5)} of the time going first (five cards) and ${EventOdds.pct(o.one6)} going second; " +
                        "two or more ${EventOdds.pct(o.two5)} and ${EventOdds.pct(o.two6)}.")
                val names = read.profile.interaction().take(6).joinToString(" · ") { "${h.builder.index.byId(it.card)?.name ?: "#${it.card.value}"} ${EventOdds.pct(it.share)}" }
                if (names.isNotEmpty()) Words("Most played: $names", maxLines = 2)
                val ago = ((System.currentTimeMillis() - read.snapshot.readAt) / 86_400_000L).toInt()
                Words("From ${read.snapshot.lists.size} ${read.snapshot.format} lists that topped (tier ${read.snapshot.tier}+, ${read.snapshot.days} days, YGOPRODeck), read " +
                        (if (ago <= 0) "today" else if (ago == 1) "yesterday" else "$ago days ago") + ". Counts only: the share of lists, weighted by result.", quiet = true)
            }
            f.problem?.let { Words(it) }
        }
        Action(
            if (f.reading) "Reading…" else if (read == null) "Read the field" else "Read again",
            { f.fetch(appFormat(state)) },
            enabled = !f.reading,
            reason = "Reading YGOPRODeck",
        )
    }
}

/** The app's play as the field is read for: Genesys is played on the TCG's region, so it is asked for by name. */
internal fun appFormat(state: DeckBuilderState): DeckFormat = when {
    state.rulesInForce.genesys -> DeckFormat.GENESYS
    state.format.name == "OCG" -> DeckFormat.OCG
    else -> DeckFormat.TCG
}
