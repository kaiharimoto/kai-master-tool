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
    private fun line(quote: String, limit: Int): String {
        if (quote.length <= limit) return quote
        val stop = Regex("""[。！？]|[.!?](?=\s|$)""").findAll(quote)
            .firstOrNull { it.range.first in 18 until limit && !quote.substring(0, it.range.first).endsWith("e.g") }
        return if (stop != null) quote.substring(0, stop.range.last + 1) else ""
    }

    private data class Citation(val chapter: String, val topic: String, val quote: String, val zone: String?)

    // A card can have two separate jobs and copy counts in Main and Side. Avoid last-write-wins,
    // avoid assigning a shared card to a pile just because both piles have the same copy count.
    private fun zoneHint(label: String): String? {
        val name = label.trim().lowercase()
        return when {
            Regex("""\bside(?:[ -]?deck|boarding|board)?\b|\bsiding\b|サイドデッキ""").containsMatchIn(name) -> DeckSnapshot.SECTION_SIDE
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
                        .add(Citation(chapter.id, s.id, clean(c.note, book), zone))
                }
            }
        }
        for (role in book.roles) for (c in role.cards) {
            val key = guideNameKey(c.card)
            if (c.note.isNotBlank() && notes[key].orEmpty().none { it.zone == DeckSnapshot.SECTION_MAIN }) {
                notes.getOrPut(key) { mutableListOf() }.add(Citation("", "", clean(c.note, book), DeckSnapshot.SECTION_MAIN))
            }
        }
        return notes
    }

    private fun select(candidates: List<Citation>, zone: String, zones: Set<String>): Citation? {
        val marked = candidates.filter { it.zone == zone }
        if (marked.isNotEmpty()) return marked.distinctBy { it.quote }.singleOrNull()
        // Unlabelled notes only work if there is exactly one possible pile left.
        val remaining = zones - candidates.mapNotNull { it.zone }.toSet()
        if (remaining.singleOrNull() != zone) return null
        return candidates.filter { it.zone == null }.distinctBy { it.quote }.singleOrNull()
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

    /** Form the deck tour in saved group order, with optional individual card slides and guide bookmarks. */
    fun outline(
        data: ProfileInputs, name: String, creator: String = "", theme: String = Themes.NEUE,
        camera: String = WebcamZone.BOTTOM_RIGHT, individual: Boolean = true, chapterIds: List<String> = emptyList(),
    ): ProfilePlan {
        val deck = data.deck
        require(!deck.isEmpty) { "The deck is empty." }
        val pages = mutableListOf<ProfilePage>()
        val facts = index(data.book)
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
                val line = pile.joinToString("\n") { id ->
                    "${deck.section(zone).count { it == id }} × ${data.card(id)?.name ?: id}"
                }
                pages += ProfilePage("group", label = if (parts > 1) "${zoneName(zone)}    ${i + 1} / $parts" else zoneName(zone),
                    title = label, zone = zone, cards = pile,
                    section = if (i == 0) section else "",
                    body = "$total " + if (total == 1) "card" else "cards", notes = line)
            }
            if (individual) for (cardId in cards) {
                val title = data.card(cardId)?.name ?: error("Missing print $cardId")
                val zones = ProfileInputs.ZONES.filterTo(mutableSetOf()) { cardId in deck.section(it) }
                val fact = select(facts[guideNameKey(title)].orEmpty(), zone, zones)
                val quote = fact?.quote.orEmpty()
                pages += ProfilePage(
                    "card", title = title, label = label, zone = zone, cards = listOf(cardId),
                    body = line(quote, 142), notes = quote,
                    chapters = listOfNotNull(fact?.chapter?.takeIf { it.isNotBlank() }), topic = fact?.topic.orEmpty(),
                )
            }
        }
        for (zone in ProfileInputs.ZONES) {
            val ids = deck.section(zone).distinct()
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
