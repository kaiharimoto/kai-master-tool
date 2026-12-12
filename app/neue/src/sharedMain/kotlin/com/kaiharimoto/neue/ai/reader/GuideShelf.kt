package com.kaiharimoto.neue.ai.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Titles are not identities. A duplicate/import can share a name with a deck that owns a book. */
internal fun guideChapters(files: AiFiles, ids: List<String>): Map<String, Int> = buildMap {
    for (id in ids) {
        val count = GuideBook.read(files.read(GuideBook.path(id)))?.chapters?.size ?: continue
        if (count > 0) put(id, count)
    }
}

/** A link switches the reader only. Loading the other deck into the builder could discard a draft. */
@Composable
internal fun OtherDeckGuides(h: NeueHolders, deckId: String) {
    val choices by produceState(emptyList<Pair<String, String>>(), deckId, h.decksReload, h.ai.bookVersion) {
        value = withContext(Dispatchers.IO) {
            val decks = h.deps.deckRepository.all().associate { it.entry.id to it.entry.name }
            val name = decks[deckId]?.trim()
            guideChapters(h.ai.files, decks.keys.filter { it != deckId }).keys
                .map { it to decks.getValue(it) }
                .sortedByDescending { it.second.trim().equals(name, ignoreCase = true) }
        }
    }
    val (id, title) = choices.firstOrNull() ?: return
    Words("Guides belong to a saved deck. Another deck has a guide" +
        if (choices.size > 1) ". See Decks for all guides." else ".", quiet = true)
    Action("Open $title", { h.neue.reading = id }, Modifier.flushStart(), goes = true)
}
