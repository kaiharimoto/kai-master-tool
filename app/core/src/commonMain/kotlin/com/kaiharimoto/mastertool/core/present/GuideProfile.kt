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
    private fun clean(words: String) = link.replace(words) {
        it.groupValues[1].substringAfter('|').trimStart('#', '^')
    }.replace("**", "").trim()

    private data class Citation(val chapter: String, val topic: String, val quote: String)

    private fun index(book: GuideBook?): Map<String, Citation> = buildMap {
        if (book == null) return@buildMap
        for (chapter in book.chapters) for (s in chapter.sections) {
            for (block in s.blocks) {
                if (block is Block.CardNotes) for (c in block.cards) {
                    if (c.note.isNotBlank()) put(guideNameKey(c.card), Citation(chapter.id, s.id, clean(c.note)))
                }
            }
        }
        for (role in book.roles) for (c in role.cards) {
            if (c.note.isNotBlank() && guideNameKey(c.card) !in this) put(guideNameKey(c.card), Citation("", "", clean(c.note)))
        }
    }

    /** A guide chapter, with its own summary and source in notes. Never flatten a chapter into a wall of type. */
    fun chapter(data: ProfileInputs, id: String): ProfilePage {
        val c = requireNotNull(data.chapters[id]) { "The selected chapter is no longer available." }
        val names = data.deck.distinct.mapNotNull { key -> data.card(key)?.let { guideNameKey(it.name) to key } }.toMap()
        val cards = c.sections.flatMap { s -> s.blocks.flatMap { it.cards() } }
            .mapNotNull { names[guideNameKey(it)] }.distinct().take(4)
        val quote = clean(c.summary).ifBlank {
            c.sections.asSequence().flatMap { it.blocks.asSequence() }.filterIsInstance<Block.Text>().firstOrNull()?.let { clean(it.text) }.orEmpty()
        }
        val label = c.part.ifBlank { data.book?.title.orEmpty() }
        return if (cards.isNotEmpty()) ProfilePage(
            layout = "row", title = c.title, label = label, cards = cards, body = quote.takeIf { it.length <= 98 }.orEmpty(),
            notes = quote, chapters = listOf(c.id),
        ) else ProfilePage(
            layout = "index", title = c.title, label = label, notes = quote, chapters = listOf(c.id),
            points = c.sections.take(4).map { ProfilePoint(it.title) }.ifEmpty { listOf(ProfilePoint(label)) },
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
        val lead = data.book?.bigIdea?.let(::clean).orEmpty()
        pages += ProfilePage("cover", title = deck.name.ifBlank { name }, label = creator,
            body = lead.takeIf { it.length <= 86 }.orEmpty(), cards = deck.main.distinct().take(2),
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
                pages += ProfilePage("row", label = if (parts > 1) "${zoneName(zone)}    ${i + 1} / $parts" else zoneName(zone),
                    title = label, zone = zone, cards = pile,
                    section = if (i == 0) section else "",
                    body = "$total " + if (total == 1) "card" else "cards", notes = line)
            }
            if (individual) for (cardId in cards) {
                val title = data.card(cardId)?.name ?: error("Missing print $cardId")
                val fact = facts[guideNameKey(title)]
                val quote = fact?.quote.orEmpty()
                pages += ProfilePage(
                    "card", title = title, label = label, zone = zone, cards = listOf(cardId),
                    body = quote.takeIf { it.length <= 142 }.orEmpty(), notes = quote,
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
