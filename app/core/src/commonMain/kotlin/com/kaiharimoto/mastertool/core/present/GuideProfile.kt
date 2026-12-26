package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import com.kaiharimoto.mastertool.core.present.ProfileInputs.Companion.zoneName
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone

/**
 * The same starting point for a player and an assistant. Missing reasons stay missing.
 * Never derive a matchup or a ratio recommendation from the rules text of a card.
 */
object GuideProfile {
    private val link = Regex("""\[\[([^\]]+)]]""")
    private fun clean(words: String, book: GuideBook? = null) = link.replace(words) {
        val raw = it.groupValues[1]
        val id = raw.removePrefix("#")
        when {
            '|' in raw -> raw.substringAfter('|')
            raw.startsWith("#") -> book?.chapters?.firstOrNull { ch -> ch.id == id }?.title
                ?: book?.chapters?.asSequence()?.flatMap { ch -> ch.sections.asSequence() }
                    ?.firstOrNull { part -> part.id == id }?.title ?: id
            else -> raw.trimStart('^')
        }
    }.replace("**", "").trim()

    /** Show a complete thought or leave the copy in notes. Never cut a sentence to fit. */
    internal fun line(quote: String, limit: Int): String {
        if (quote.length <= limit) return quote
        val stop = Regex("""[。！？]|[.!?](?=\s|$)""").findAll(quote)
            .firstOrNull { it.range.first in 18 until limit && !shortened(quote.substring(0, it.range.first)) }
        return if (stop != null) quote.substring(0, stop.range.last + 1) else ""
    }

    /** Whether [upto] ends in a word whose stop ends no sentence ("e.g."), and not in one that only ends like it (B161). */
    private fun shortened(upto: String): Boolean = SHORTENED.any {
        upto.endsWith(it, ignoreCase = true) && upto.getOrNull(upto.length - it.length - 1)?.isLetterOrDigit() != true
    }

    private val SHORTENED = listOf("e.g", "i.e", "vs")

    private data class Citation(val chapter: String, val topic: String, val quote: String, val zone: String?, val copies: Int = 0, val role: Boolean = false)

    /** Only a caption from the deck-list block, keyed by the saved group or pile. No partial matches. */
    private fun captions(book: GuideBook?): Map<String, Citation> {
        if (book == null) return emptyMap()
        val found = mutableMapOf<String, MutableList<Citation>>()
        for (chapter in book.chapters) for (part in chapter.sections) for (block in part.blocks) {
            if (block !is Block.Cells) continue
            for ((label, words) in block.captions) {
                val note = clean(words, book)
                if (note.isNotBlank()) found.getOrPut(label) { mutableListOf() }
                    .add(Citation(chapter.id, part.id, note, null))
            }
        }
        return found.mapNotNull { (key, sources) -> sources.singleOrNull()?.let { key to it } }.toMap()
    }

    // A card can have two separate jobs and copy counts in Main and Side. Avoid last-write-wins,
    // avoid assigning a shared card to a pile just because both piles have the same copy count.
    private fun zoneHint(label: String): String? {
        val name = label.trim().lowercase()
        return when {
            // The bare word is the pile only as the whole heading, or beside a word that makes it one: never "Side by side" (B159).
            Regex("""\bside(?:[ -]?deck|[ -]?boarding|[ -]?board)\b|\bsiding\b|^(?:the |my |your )?side$|\bside (?:plans?|cards?)\b|^side (?:in|out)\b|サイドデッキ""").containsMatchIn(name) -> DeckSnapshot.SECTION_SIDE
            Regex("""\bextra[ -]?deck\b|エクストラデッキ""").containsMatchIn(name) -> DeckSnapshot.SECTION_EXTRA
            Regex("""\bmain[ -]?deck\b|メインデッキ""").containsMatchIn(name) -> DeckSnapshot.SECTION_MAIN
            else -> null
        }
    }

    private fun index(book: GuideBook?): Map<String, List<Citation>> {
        if (book == null) return emptyMap()
        val notes = mutableMapOf<String, MutableList<Citation>>()
        for (chapter in book.chapters) for (s in chapter.sections) {
            val zone = zoneHint(s.title) ?: zoneHint(chapter.title)
            for (block in s.blocks) {
                if (block is Block.CardNotes && !block.comparison) for (c in block.cards) {
                    if (c.note.isNotBlank()) notes.getOrPut(guideNameKey(c.card)) { mutableListOf() }
                        .add(Citation(chapter.id, s.id, clean(c.note, book), zone, c.copies))
                }
            }
        }
        for (role in book.roles) for (c in role.cards) {
            val key = guideNameKey(c.card)
            if (c.note.isNotBlank() && notes[key].orEmpty().none { it.zone == DeckSnapshot.SECTION_MAIN }) {
                notes.getOrPut(key) { mutableListOf() }.add(Citation("", "", clean(c.note, book), DeckSnapshot.SECTION_MAIN, c.copies, role = true))
            }
        }
        return notes
    }

    private fun select(candidates: List<Citation>, zone: String, zones: Set<String>): Citation? {
        val marked = candidates.filter { it.zone == zone }
        if (marked.isNotEmpty()) return marked.distinctBy { it.quote }.singleOrNull()
        // Unlabelled notes only work if there is exactly one possible pile left. A role's note is the Main Deck's by default,
        // not by its heading: it does not say that an unlabelled one is another pile's (B158).
        val remaining = zones - candidates.filterNot { it.role }.mapNotNull { it.zone }.toSet()
        if (remaining.singleOrNull() != zone) return null
        return candidates.filter { it.zone == null }.distinctBy { it.quote }.singleOrNull()
    }

    /** A note may still explain a role after a list edit. Keep such notes private and flag the
     *  original cue until the speaker rewrites it or reconciles the guide with the saved pile. */
    internal fun disputedNotes(data: ProfileInputs): Map<Pair<String, Int>, String> {
        val facts = index(data.book)
        if (facts.isEmpty()) return emptyMap()
        return buildMap {
            for (id in data.deck.distinct) {
                val name = data.card(id)?.name ?: continue
                val zones = ProfileInputs.ZONES.filterTo(mutableSetOf()) { id in data.deck.section(it) }
                for (zone in zones) {
                    val note = select(facts[guideNameKey(name)].orEmpty(), zone, zones) ?: continue
                    if (note.copies > 0 && note.copies != data.deck.section(zone).count { it == id }) put(zone to id, note.quote)
                }
            }
        }
    }

    /** A guide chapter, with its own summary and source in notes. Never flatten a chapter into a wall of type. */
    fun chapter(data: ProfileInputs, id: String): ProfilePage {
        val c = requireNotNull(data.chapters[id]) { "The selected chapter is no longer available." }
        val names = data.deck.distinct.mapNotNull { key -> data.card(key)?.let { guideNameKey(it.name) to key } }.toMap()
        val cards = c.sections.flatMap { s -> s.blocks.flatMap { it.cards() } }
            .mapNotNull { names[guideNameKey(it)] }.distinct().take(4)
        val quote = clean(c.summary, data.book).ifBlank {
            c.sections.asSequence().flatMap { it.blocks.asSequence() }.filterIsInstance<Block.Text>().firstOrNull()?.let { clean(it.text, data.book) }.orEmpty()
        }
        val label = c.part.ifBlank { data.book?.title.orEmpty() }
        return if (cards.isNotEmpty()) ProfilePage(
            layout = "row", title = c.title, label = label, cards = cards, body = line(quote, 98),
            notes = quote, chapters = listOf(c.id),
        ) else ProfilePage(
            layout = "index", title = c.title, label = label, notes = quote, chapters = listOf(c.id),
            points = c.sections.filter { it.title.isNotBlank() }.take(4).map { ProfilePoint(it.title) }.ifEmpty { listOf(ProfilePoint(label.ifBlank { c.title })) },
        )
    }

    /** Fitted stores one passcode per set, even when the Main Deck has several copies.
     * Group order comes first, followed by each group's saved order. Newly added cards
     * follow in deck order. Keep every physical copy and never reorder the playing list. */
    internal fun readingOrder(deck: DeckSnapshot, zone: String): List<Int> {
        val ids = deck.section(zone)
        if (zone != DeckSnapshot.SECTION_MAIN || deck.arrangement == "AS_IS" ||
            deck.groups.isEmpty() && deck.fitted.isEmpty()) return ids
        val counts = ids.groupingBy { it }.eachCount()
        val ordered = (deck.fitted.filter { it in counts } + ids).distinct()
        val groups = deck.ordered().mapIndexed { i, group -> group.id to i }.toMap()
        return ordered.sortedBy { deck.assignments[it]?.let(groups::get) ?: Int.MAX_VALUE }
            .flatMap { id -> List(counts.getValue(id)) { id } }
    }

    /** Form the deck tour in saved group order, with optional individual card slides and guide bookmarks. */
    fun outline(
        data: ProfileInputs, name: String, creator: String = "", theme: String = Themes.NEUE,
        camera: String = WebcamZone.BOTTOM_RIGHT, individual: Boolean = true, chapterIds: List<String> = emptyList(),
    ): ProfilePlan {
        val deck = data.deck
        require(!deck.isEmpty) { "The deck is empty." }
        val pages = mutableListOf<ProfilePage>()
        val facts = index(data.book)
        val captions = captions(data.book)
        val names = deck.distinct.mapNotNull { id -> data.card(id)?.name?.let(::guideNameKey) }.toSet()
        // Only the writer defines shorthand. The card slide and private notes keep the printed name.
        val aliases = data.book?.cardAliases.orEmpty().entries.filter { (alias, name) ->
            alias.isNotBlank() && alias.length < name.length && alias.none(Char::isISOControl) &&
                guideNameKey(alias) !in names && guideNameKey(name) in names
        }.groupBy { guideNameKey(it.key) }.values.mapNotNull { it.singleOrNull() }
            .groupBy { guideNameKey(it.value) }.mapValues { (_, v) -> v.first().key }
        val lead = clean(data.book?.bigIdea.orEmpty(), data.book)
        pages += ProfilePage("cover", title = deck.name.ifBlank { name }, label = creator,
            body = line(lead, 86), cards = deck.main.distinct().take(2),
            notes = lead, credit = data.book?.title.orEmpty())
        fun group(zone: String, label: String, cards: List<Int>, section: String) {
            if (cards.isEmpty()) return
            // Partition long groups into near-equal portions, so nine cards never end as eight and one.
            val parts = (cards.size + 5) / 6
            val count = (cards.size + parts - 1) / parts
            cards.chunked(count).forEachIndexed { i, pile ->
                val total = deck.section(zone).count { it in pile }
                val inventory = pile.joinToString("\n") { id ->
                    "${deck.section(zone).count { it == id }} × ${data.card(id)?.name ?: id}"
                }
                val note = captions[label]?.takeIf {
                    i == 0 && when (zone) {
                        DeckSnapshot.SECTION_MAIN -> label !in listOf("Extra Deck", "Side Deck") &&
                            (deck.groups.isEmpty() || deck.groups.count { it.name == label } == 1 && section.isNotBlank())
                        else -> deck.groups.none { it.name == label }
                    }
                }
                val display = pile.map { id ->
                    val printed = data.card(id)?.name ?: id.toString()
                    ProfilePoint(aliases[guideNameKey(printed)] ?: printed)
                }
                val heading = if (parts > 1) "${zoneName(zone)}    ${i + 1} / $parts" else zoneName(zone)
                val explanation = note?.let { line(it.quote, 138) }.orEmpty()
                // Keep long captions intact as speaker cues when the printed names fill the slide.
                val words = (heading + " " + label + " " + display.joinToString(" ") { it.title } + " " + explanation)
                    .split(Regex("""\s+""")).count { word -> word.any(Char::isLetterOrDigit) } + pile.size
                pages += ProfilePage("group", label = heading, points = display,
                    title = label, zone = zone, cards = pile,
                    section = if (i == 0) section else "",
                    body = explanation.takeIf { words <= com.kaiharimoto.mastertool.core.present.ai.PresentReport.WORDS }
                        .orEmpty().ifBlank { "$total " + if (total == 1) "card" else "cards" },
                    notes = if (note == null) inventory else note.quote + "\n\n" + inventory,
                    chapters = listOfNotNull(note?.chapter), topic = note?.topic.orEmpty())
            }
            if (individual) for (cardId in cards) {
                val title = data.card(cardId)?.name ?: error("Missing print $cardId")
                val zones = ProfileInputs.ZONES.filterTo(mutableSetOf()) { cardId in deck.section(it) }
                val fact = select(facts[guideNameKey(title)].orEmpty(), zone, zones)
                val count = deck.section(zone).count { it == cardId }
                val quote = fact?.quote.orEmpty()
                pages += ProfilePage(
                    "card", title = title, label = label, zone = zone, cards = listOf(cardId),
                    body = if (fact != null && fact.copies > 0 && fact.copies != count) "" else line(quote, 142), notes = quote,
                    chapters = listOfNotNull(fact?.chapter?.takeIf { it.isNotBlank() }), topic = fact?.topic.orEmpty(),
                )
            }
        }
        for (zone in ProfileInputs.ZONES) {
            val ids = readingOrder(deck, zone).distinct()
            if (ids.isEmpty()) continue
            val zoneTitle = zoneName(zone)
            pages += ProfilePage("spread", title = deck.name.ifBlank { name }, zone = zone, section = zoneTitle,
                label = zoneTitle, notes = ids.joinToString("\n") { "${deck.section(zone).count { n -> it == n }} × ${data.card(it)?.name}" })
            if (zone == DeckSnapshot.SECTION_MAIN) {
                for (g in deck.ordered()) group(zone, g.name, ids.filter { deck.groupOf(it) == g.id }, g.name)
                group(zone, if (deck.groups.isEmpty()) zoneTitle else "Other cards", ids.filter { deck.groupOf(it) == null }, "")
            } else group(zone, zoneTitle, ids, "")
        }
        chapterIds.distinct().forEachIndexed { i, chapter ->
            pages += chapter(data, chapter).copy(section = if (i == 0) data.book?.title.orEmpty() else "")
        }
        return ProfilePlan(deckId = deck.deckId.orEmpty(), name = name, creator = creator,
            theme = theme, camera = camera, listStamp = data.listStamp,
            chapters = data.stamps.filterKeys { key -> pages.any { key in it.chapters } },
            complete = individual, pages = pages)
    }
}
