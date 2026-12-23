package com.kaiharimoto.neue.present

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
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
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.PriorCannons
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfilePage
import com.kaiharimoto.mastertool.core.present.ProfilePoint
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.example
import com.kaiharimoto.mastertool.core.present.openingPair
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.pages.NotesField
import com.kaiharimoto.neue.present.paint.SlideView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private data class Shelf(
    val source: ProfileInputs, val pages: Map<String, List<ProfilePage>>, val rounds: List<PriorCannons>,
)

private const val CARD = "Card choice"
private const val GROUP = "Group"
private const val SPREAD = "Deck spread"
private const val PAIR = "Opening pair"
private const val CANNONS = "Equation Cannons"
private const val TOTALS = "Cannons totals"
private const val SLOT = "Extra Deck example"
private const val SIDE = "Side swap"
private const val SEQUENCE = "Play sequence"
private const val CHAPTER = "Guide chapter"
private const val LINK = "Guide link"

/** Load the slide data from the presentation's frozen deck. Live deck changes belong in Review. */
private fun shelf(data: ProfileInputs): Shelf {
    val deck = data.deck
    val ready = !deck.isEmpty && deck.distinct.all { data.card(it) != null }
    val pages = if (ready) GuideProfile.outline(data, "Profile").pages else emptyList()
    val rounds = (1..13).flatMap { target ->
        data.cannons.splits(target).filter { it.paid }.map { PriorCannons(it.n, target) }
    }
    val choices = buildMap {
        for ((label, layout) in listOf(CARD to "card", GROUP to "group", SPREAD to "spread")) {
            val group = pages.filter { it.layout == layout }
            if (group.isNotEmpty()) put(label, group)
        }
        if (ready && deck.main.size >= 5 && deck.main.distinct().size > 1) put(PAIR, emptyList())
        if (ready) put(SEQUENCE, emptyList())
        if (ready && deck.side.isNotEmpty() && deck.main.isNotEmpty()) put(SIDE, emptyList())
        if (rounds.isNotEmpty()) {
            put(CANNONS, emptyList())
            put(TOTALS, emptyList())
            put(SLOT, emptyList())
        }
        if (data.chapters.isNotEmpty()) put(CHAPTER, data.chapters.keys.map { GuideProfile.chapter(data, it) })
        put(LINK, listOf(ProfilePage("link", "Read the guide")))
    }
    return Shelf(data, choices, rounds)
}

@Composable
private fun SwapPile(
    label: String, source: ProfileInputs, available: List<Int>, taken: List<Int>, update: (List<Int>) -> Unit,
) {
    val rest = available.toMutableList().apply { for (id in taken) remove(id) }.distinct()
    fun name(id: Int) = source.card(id)?.name ?: id.toString()
    Labelled("$label    ${taken.size}") {
        taken.forEachIndexed { i, code ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Choice.menu(code, (listOf(code) + rest).distinct(), ::name,
                    { other -> update(taken.toMutableList().apply { set(i, other) }) }, Modifier.weight(1f), name = label)
                Action("Remove", { update(taken.filterIndexed { j, _ -> j != i }) })
            }
        }
        if (rest.isNotEmpty() && taken.size < 10) {
            Choice.menu(0, listOf(0) + rest, { if (it == 0) "Add a card" else name(it) },
                { if (it != 0) update(taken + it) }, name = label)
        }
    }
}

@Composable
internal fun ProfileSlideDialog(h: NeueHolders, p: Presentation) {
    val present = h.present
    var ready by remember(p) { mutableStateOf<Shelf?>(null) }
    var error by remember(p) { mutableStateOf<String?>(null) }
    fun close() { present.composingProfile = false }
    LaunchedEffect(p, h.ai.bookVersion) {
        try {
            val data = ProfileService(h).sources(p.deck ?: DeckSnapshot())
            ready = withContext(Dispatchers.Default) { shelf(data) }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (ex: Exception) {
            error = ex.message ?: "Check the saved list and try again."
        }
    }
    val data = ready
    if (data == null) {
        NuDialog("Profile slide", ::close, footer = { Action("Cancel", ::close) }) {
            if (error == null) Working("Reading the list and guide") else Words(error.orEmpty())
        }
        return
    }
    val source = data.source
    val options = data.pages.keys.toList()
    var kind by remember(options) { mutableStateOf(options.first()) }
    key(kind, data) {
        val pages = data.pages.getValue(kind)
        var choice by remember { mutableStateOf(pages.firstOrNull()) }
        val names = source.deck.main.distinct()
        var base by remember { mutableStateOf(names.firstOrNull() ?: 0) }
        var partners by remember { mutableStateOf(names.drop(1).take(1)) }
        var hand by remember { mutableStateOf(5) }
        val first = data.rounds.firstOrNull { it.total == 12 && it.target == 8 } ?: data.rounds.firstOrNull()
        var destinations by remember { mutableStateOf(false) }
        var round by remember { mutableStateOf(first) }
        var after by remember { mutableStateOf<PriorCannons?>(null) }
        val next = remember(round) {
            if (kind != CANNONS) emptyList() else round?.let { old ->
                val totals = source.cannons.totals ?: return@let emptyList()
                (1..13).flatMap { m -> totals.mapNotNull { n ->
                    source.example(n, m, old)?.let { PriorCannons(n, m) }
                } }.sortedBy { if (it.target == old.target) 0 else 1 }
            }.orEmpty()
        }
        val candidates = remember(data, kind) {
            if (kind != SLOT) emptyMap() else source.deck.extra.distinct().associateWith { code ->
                data.rounds.filter { source.example(it.total, it.target, focus = code) != null }
            }.filterValues { it.isNotEmpty() }
        }
        var slot by remember { mutableStateOf(candidates.keys.firstOrNull()) }
        var comparison by remember(slot) { mutableStateOf(candidates[slot]?.firstOrNull()) }
        var target by remember { mutableStateOf(first?.target ?: 8) }
        var address by remember { mutableStateOf("") }
        var out by remember { mutableStateOf(emptyList<Int>()) }
        var incoming by remember { mutableStateOf(emptyList<Int>()) }
        var points by remember { mutableStateOf(List(2) { ProfilePoint("") }) }
        val page = when (kind) {
            PAIR -> {
                val codes = listOf(base) + partners
                val math = source.openingPair(codes, hand)
                val named = codes.map { source.card(it)!!.name }
                ProfilePage("pair", "Opening both pieces", label = "Main Deck", cards = codes, zone = "M", hand = hand,
                    notes = "${math.percent} in the first $hand of ${math.deckSize}. ${named.first()} alongside " +
                        named.drop(1).joinToString(" or ") + ". This counts the cards together, before effects.")
            }
            CANNONS -> {
                val question = after ?: round!!
                val ex = source.example(question.total, question.target, round.takeIf { after != null })!!
                ProfilePage(if (destinations) "resolution" else "cannons",
                    if (destinations) "Which two come back?" else if (after == null) "Two subtractions" else "A second Cannons",
                    label = "Simultaneous Equation Cannons", target = question.target, total = question.total,
                    prior = round.takeIf { after != null }, reveal = true,
                    notes = "${question.total} across both hands and fields at resolution. Banish two Rank ${ex.rank} Xyz and a Level ${ex.level} Fusion. " +
                        "Return ${if (after == null) "one" else "the earlier"} Rank ${ex.returnRank} and the Fusion for ${question.target}.")
            }
            TOTALS -> ProfilePage("totals", "Against Level or Rank $target", label = "Simultaneous Equation Cannons",
                target = target, notes = "Count both hands and fields at resolution. This assumes an untouched Extra Deck.")
            SLOT -> ProfilePage("slot", slot?.let { source.card(it)?.name }.orEmpty(), label = "Simultaneous Equation Cannons",
                cards = listOfNotNull(slot), zone = "E", total = comparison?.total, target = comparison?.target,
                notes = comparison?.let { "Fresh Extra Deck. ${it.total} cards against Level or Rank ${it.target}." }.orEmpty())
            SIDE -> ProfilePage("side", "After siding", label = "Side Deck", cards = incoming,
                points = out.map { ProfilePoint("", card = it) }, reveal = true)
            SEQUENCE -> ProfilePage("sequence", "The play", points = points, reveal = true)
            LINK -> choice!!.copy(address = address.trim())
            else -> choice!!
        }
        var title by remember(choice) { mutableStateOf("") }
        var body by remember(choice) { mutableStateOf(page.body) }
        var cue by remember(page.notes) { mutableStateOf(page.notes) }
        var reveal by remember(choice) { mutableStateOf(page.reveal) }
        val buildable = page.layout in listOf("cannons", "resolution", "card", "index", "slot", "side", "sequence") ||
            page.layout in listOf("group", "row", "totals") && body.isNotBlank()
        val edited = page.copy(title = title.ifBlank { page.title }, body = body, reveal = buildable && reveal, notes = cue, section = "")
        val made = remember(edited, p.webcam) { runCatching { source.make(edited, p.webcam) } }
        val reason = made.exceptionOrNull()?.message
        val fresh = made.getOrNull()
        fun add() {
            if (fresh == null || present.open !== p) return
            val slides = PresentEdits.addSlide(p, fresh, present.slideIndex)
            val origin = p.profile ?: p.deck?.let { source.origin(false) }
            present.commit(slides.copy(profile = origin), "Add profile slide")
            present.seal()
            present.slideId = fresh.id
            present.selection = emptySet()
            present.slidesPicked = emptySet()
            present.editingText = null
            present.cameraPicked = false
            close()
        }

        NuDialog("Profile slide", ::close, width = 970.dp,
            description = if (p.deck == null) "Add a scannable link. A deck profile also includes cards, groups and examples."
                else "Using the list saved with this presentation.",
            footer = {
                Action("Cancel", ::close)
                Action("Add slide", ::add, enabled = fresh != null, primary = true, reason = reason ?: "Choose an example")
            },
        ) {
            val fields: @Composable () -> Unit = {
                Form {
                    Labelled("Show") { Choice.menu(kind, options, { it }, { kind = it }, name = "Profile slide") }
                    when (kind) {
                        PAIR -> {
                            fun name(id: Int) = source.card(id)?.name ?: id.toString()
                            Labelled("First card") {
                                Choice.menu(base, names, ::name, {
                                    base = it
                                    partners = (partners - it).ifEmpty { listOf(names.first { n -> n != it }) }
                                }, name = "First card")
                            }
                            Labelled("With any of") {
                                partners.forEach { code ->
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Choice.menu(code, names.filter { it != base && (it == code || it !in partners) }, ::name,
                                            { freshId -> partners = partners.map { if (it == code) freshId else it } },
                                            Modifier.weight(1f), name = "Partner")
                                        if (partners.size > 1) Action("Remove", { partners = partners - code })
                                    }
                                }
                                val other = names.firstOrNull { it != base && it !in partners }
                                if (other != null && partners.size < 4) Action("Add partner", { partners = partners + other }, Modifier.flushStart())
                            }
                            if (source.deck.main.size >= 6) Labelled("Cards seen") {
                                Choice.row(hand, listOf(5, 6), { it.toString() }, { hand = it })
                            }
                        }
                        CANNONS -> {
                            fun caption(s: PriorCannons) = "${s.total} cards   /   Level or Rank ${s.target}"
                            Labelled("Show") {
                                Choice.row(destinations, listOf(false, true), { if (it) "Card movement" else "Equations" },
                                    { destinations = it })
                            }
                            Labelled("First resolution") {
                                Choice.menu(round!!, data.rounds, ::caption, { round = it; after = null }, name = "First resolution")
                            }
                            if (next.isNotEmpty()) Labelled("With one Xyz still banished") {
                                Choice.menu(after, listOf(null) + next, { it?.let(::caption) ?: "Show only the first" },
                                    { after = it }, name = "Second resolution")
                            }
                        }
                        TOTALS -> Labelled("Opposing Level or Rank") {
                            Choice.menu(target, data.rounds.map { it.target }.distinct(), { it.toString() },
                                { target = it }, name = "Opposing Level or Rank")
                        }
                        SLOT -> {
                            Labelled("Extra Deck card") {
                                Choice.menu(slot, candidates.keys.toList(), { it?.let { card -> source.card(card)?.name }.orEmpty() },
                                    { slot = it }, name = "Extra Deck card")
                            }
                            Labelled("Payment and return") {
                                Choice.menu(comparison, candidates[slot].orEmpty(),
                                    { "${it?.total} cards   /   Level or Rank ${it?.target}" },
                                    { comparison = it }, name = "Payment and return")
                            }
                        }
                        SIDE -> {
                            SwapPile("Out of Main", source, source.deck.main, out) { out = it }
                            SwapPile("In from Side", source, source.deck.side, incoming) { incoming = it }
                        }
                        SEQUENCE -> {
                            for ((i, entry) in points.withIndex()) {
                                fun edit(value: ProfilePoint) {
                                    points = points.toMutableList().apply { set(i, value) }
                                }
                                Labelled("Step ${i + 1}") {
                                    Choice.menu(entry.card, listOf(null) + source.deck.distinct,
                                        { it?.let { code -> source.card(code)?.name } ?: "No picture" },
                                        { code -> edit(entry.copy(card = code)) }, name = "Card in step ${i + 1}")
                                    Field(entry.title, { edit(entry.copy(title = it)) }, Modifier.fillMaxWidth(),
                                        placeholder = "Short heading")
                                    Field(entry.detail, { edit(entry.copy(detail = it)) }, Modifier.fillMaxWidth(),
                                        placeholder = "What changes")
                                    Field(entry.value, { edit(entry.copy(value = it)) }, Modifier.fillMaxWidth(),
                                        placeholder = "Optional figure")
                                    if (points.size > 2) Action("Remove step", { points = points.filterIndexed { j, _ -> j != i } })
                                }
                            }
                            if (points.size < 4) Action("Add step", { points = points + ProfilePoint("") }, Modifier.flushStart())
                        }
                        LINK -> Field(address, { address = it }, Modifier.fillMaxWidth(), label = "Link for the QR code", placeholder = "https://")
                        else -> Labelled(if (kind == CHAPTER) "Chapter" else "From the deck") {
                            Choice.menu(choice!!, pages, { item ->
                                when (kind) {
                                    SPREAD -> ProfileInputs.zoneName(item.zone)
                                    CARD -> ProfileInputs.zoneName(item.zone) + "   /   " + item.title
                                    GROUP -> item.title + "   /   " + item.label
                                    else -> item.title
                                }
                            }, { choice = it }, name = "Source")
                        }
                    }
                    Field(title, { title = it }, Modifier.fillMaxWidth(), label = "Title", placeholder = page.title)
                    if (page.layout != "index") Labelled("On the slide") {
                        NotesField(body, { body = it }, "One decision or reason")
                    }
                    if (buildable) Row(verticalAlignment = Alignment.CenterVertically) {
                        Words("Reveal in steps", Modifier.weight(1f))
                        Toggle(reveal, { reveal = it }, name = "Reveal in steps")
                    }
                }
            }
            val preview: @Composable () -> Unit = {
                Form {
                    if (fresh == null) Words(reason ?: "Choose a complete example.", quiet = true)
                    else {
                        val example = remember(fresh, p) { p.copy(slides = listOf(fresh)) }
                        val ctx = rememberSlideContext(h, example)
                        val show = remember(example) { CompiledShow(example) }
                        SlideView(ctx, fresh, show.zone(0), show.stage(0), Modifier.fillMaxWidth().aspectRatio(16f / 9f).slideEdge())
                    }
                    Labelled("Speaker notes") { NotesField(cue, { cue = it }, "What to say or show") }
                }
            }
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                if (maxWidth >= 700.dp) Row(horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                    Column(Modifier.weight(0.94f)) { fields() }
                    Column(Modifier.weight(1.06f)) { preview() }
                } else Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    fields()
                    preview()
                }
            }
        }
    }
}
