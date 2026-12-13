package com.kaiharimoto.neue.ai

import androidx.compose.ui.graphics.toArgb
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideDeckFit
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cards.GroupMarkers
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The lists and their group assignments must come from one deck, before asynchronous artwork loading. */
internal class GuideHtmlDeck(
    val main: List<String>?, val extra: List<String>?, val side: List<String>?, val fit: GuideDeckFit?,
)

/** Publishing supplies its saved snapshot. A local preview or export can use unsaved edits to this deck. */
internal suspend fun guideHtmlDeck(
    h: NeueHolders, deckId: String, book: GuideBook, main: List<String>? = null, saved: StoredDeck? = null,
): GuideHtmlDeck {
    require(saved == null || saved.entry.id == deckId)
    val live = saved == null && h.builder.deckId == deckId
    val stored = saved ?: if (live) null else withContext(Dispatchers.IO) { h.deps.deckRepository.byId(deckId) }
    val deck = if (live) h.builder.deck else stored?.entry?.deck
    if (deck == null) return GuideHtmlDeck(main, null, null, null)
    val index = h.builder.index
    val overview = book.home.enabled && book.chapters.any { chapter ->
        chapter.sections.any { section -> section.blocks.any { it is Block.Cells && it.overview } }
    }
    fun names(section: DeckSection) = deck[section].mapNotNull { index.byId(it)?.name }
    val current = names(DeckSection.MAIN)
    val extra = names(DeckSection.EXTRA).ifEmpty { null }
    val side = names(DeckSection.SIDE).ifEmpty { null }
    if (!overview || (main != null && main != current)) {
        return GuideHtmlDeck(main ?: current.ifEmpty { null }, extra, side, null)
    }
    val all = deck.main + deck.extra + deck.side
    val groups = if (live) h.builder.groups else DeckGroupsCodec.read(stored?.extended).groups.projectedOnto(all) {
        CardIdentity.canonical(it, index::byId)
    }
    val ids = all.distinct().mapNotNull { id -> index.byId(id)?.name?.let { it to id.value } }.toMap()
    // An alternate printing can share a name. Never apply cached coordinates to a different order of ids.
    val shown = if (h.builder.deckId == deckId && h.builder.deck.main == deck.main &&
        current.map(ids::get) == deck.main.map { it.value }
    ) h.neue.bandCache.fittedFor(deckId, deck.main, groups) else null
    val colors = GroupMarkers.byId(h.neue.prefs.groupPalette).colors
    val palette = groups.groups.associate { it.color to colors[it.color.mod(colors.size)].toArgb() }
    val fit = GuideDeckFit(groups, ids, palette, shown, if (shown != null) deck.main.map { it.value } else emptyList())
    return GuideHtmlDeck(current, extra, side, fit)
}
