package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject

/**
 * A deck's brain read (Phase W, W.1b): its playbook and guide entries, each with how it is known — computed from the
 * stores as they stand ([BrainItems]), never written. Reading only; the table and the matchup study never call it.
 */
internal class AiBrainTools(private val h: NeueHolders, private val ai: AiState) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? {
        if (name !in setOf("brain_state", "brain_search", "brain_read")) return null
        val deck = ToolArgs.string(i, "deck_id")?.takeIf { it.isNotBlank() && it != "open" } ?: h.builder.deckId
            ?: return fail("The builder's deck is not saved yet: a brain belongs to a saved deck.")
        val items = items(deck) ?: return fail("The deck's playbook could not be read; nothing is shown rather than half of it.")
        return when (name) {
            "brain_state" -> {
                val c = BrainItems.count(items)
                val lines = buildList {
                    add("Deck $deck: ${c.total} entries.")
                    listOf(BrainItems.PLAYBOOK, BrainItems.GUIDE).forEach { layer ->
                        val by = c.byLayer[layer].orEmpty()
                        add("$layer: " + if (by.isEmpty()) "none" else BrainState.entries.filter { (by[it] ?: 0) > 0 }.joinToString { "${by[it]} ${it.word}" })
                    }
                    add("Only checked is proven. brain_search state 'said' lists what still needs a run; 'uncheckable' what needs cards written.")
                }
                MetaAnswer(lines.joinToString("\n"), "Brain: ${c.of(BrainState.CHECKED)} of ${c.total} checked")
            }
            "brain_search" -> {
                val state = ToolArgs.string(i, "state")?.let { w -> BrainState.entries.firstOrNull { it.word == w } }
                val found = BrainItems.search(items, ToolArgs.string(i, "query").orEmpty(), ToolArgs.string(i, "layer"), state, ToolArgs.string(i, "card"))
                val from = ((ToolArgs.int(i, "from") ?: 1) - 1).coerceAtLeast(0)
                val page = found.drop(from).take(PAGE)
                if (page.isEmpty()) return MetaAnswer("No entries match.", "No entries match")
                MetaAnswer(
                    "Matches ${from + 1}–${from + page.size} of ${found.size}:\n" + page.joinToString("\n") { line(it) } +
                        if (from + page.size < found.size) "\n(More: from ${from + page.size + 1}.)" else "",
                    "Found ${found.size} entries",
                )
            }
            "brain_read" -> {
                val ids = ToolArgs.strings(i, "ids").take(20)
                val byId = items.associateBy { it.id }
                val got = ids.map { id -> byId[id.trim()]?.let(::whole) ?: "$id: no such entry" }
                MetaAnswer(got.joinToString("\n\n"), "Read ${ids.size} entries")
            }
            else -> null
        }
    }

    private suspend fun items(deck: String): List<BrainItem>? = ai.brainItems(deck)

    private fun line(it: BrainItem) = "${it.id} · ${it.layer} ${it.kind} · ${it.state.word}${if (it.why.isNotBlank()) " (${it.why})" else ""}" +
        (if (it.source.isNotBlank()) " · ${it.source}'s word" else "") + " · ${it.title}"

    private fun whole(it: BrainItem) = line(it) + if (it.cards.isEmpty()) "" else "\nCards: " + it.cards.joinToString()

    companion object {
        const val PAGE = 30
    }
}

/**
 * [deck]'s brain (W.1b): its playbook and guide entries with how each is known, computed off the frame thread; the effects'
 * trust is read first, on the main thread where it lives. Null when the playbook cannot be read: nothing rather than half.
 */
internal suspend fun AiState.brainItems(deck: String): List<BrainItem>? {
    // The playbook as stored, not the table's view, which lets checks on another version of the deck go: here they are
    // stale, the one state that says "worth checking again" (W.1's review). Its prints only when the deck as it stands is
    // known (the builder's, saved); else no claim either way.
    val book = PlaybookCodec.read(files.read(PlaybookPaths.of(deck)), deck) ?: return null
    val b = h.builder
    val prints = if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) setOf(Ledger.fingerprint(b.deck, b.index::byId), Ledger.fingerprintV1(b.deck)) else emptySet()
    val fx = h.effects
    if (!fx.loaded) fx.reloadNow()
    val trust = fx.trust()
    val index = h.builder.index
    val guideText = files.read(AiMemory.path(MemoryKind.GUIDE, deck))
    val ledgerText = files.read(Ledger.path(deck))
    return withContext(Dispatchers.Default) {
        val kit = GoldfishKit(trust) { code -> index.byId(CardId(code)) }
        val inert: (String) -> Boolean = { name -> index.byName(name)?.id?.value?.let(kit::inert) ?: false }
        val guide = guideText?.let { AiMemory.parse(it).entries }.orEmpty()
        BrainItems.of(book, prints = prints, inert = inert) + BrainItems.guide(guide, Ledger.read(ledgerText))
    }
}
