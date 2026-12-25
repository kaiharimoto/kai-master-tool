package com.kaiharimoto.neue.builder

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.run
import com.kaiharimoto.mastertool.core.input.DeskAction
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/**
 * What becomes of a deck that is not saved: the ways another takes its place, the question of one never saved and its answers,
 * Auto save on and off, a library that refuses to be written, and what is owed as the app closes.
 */
internal class BuilderKept : Part {
    override val steps = 40

    override fun begin(app: Played) = runBlocking {
        broken(false)
        val library = app.h.deps.deckRepository
        library.all().forEach { library.delete(it.entry.id) }
        BuilderScripts.decks.forEachIndexed { n, (name, deck, extended) -> library.save(BuilderScripts.deckId(n), name, deck, extended) }
    }

    private var refused = false

    private fun broken(on: Boolean) {
        BuilderScripts.refuses(on)
        refused = on
    }

    override fun next(d: Draw, app: Played): Step {
        val s = app.state
        // A save that fails puts Kotlin's question away with it, and the port's stays up to be answered again: neither is asked.
        if (s.asking != null && !d.rarely(4)) return listOf("answer", if (!refused) d.of(listOf("save", "discard", "stay")) else if (s.deckId == null && d.below(2) == 0) "discard" else "stay")
        return when (d.below(26)) {
            0, 1, 2 -> listOf("add", BuilderScripts.a(d).id.value)
            3 -> listOf("less")
            4 -> listOf("rename", d.of(listOf("Lanterns", "", "Tide", s.deckName)))
            5 -> listOf("auto", d.below(2) == 0)
            6, 7 -> listOf("new")
            8, 9, 10 -> listOf("open", d.below(BuilderScripts.decks.size))
            11, 12 -> listOf("import", d.below(BuilderScripts.decks.size))
            13 -> listOf("step to", d.below(BuilderScripts.decks.size))
            // A save that fails says so where the app keeps its background work, and not here.
            14 -> if (refused) listOf("add", BuilderScripts.a(d).id.value) else listOf("save")
            15 -> if (refused) listOf("refuses", false) else listOf("due")
            16 -> if (refused) listOf("refuses", false) else listOf("closing")
            17 -> listOf("undo")
            18 -> listOf("refuses", !refused)
            19 -> listOf("groups", d.below(2) == 0)
            // Ai's hand and the operator's, between two of the person's steps.
            20, 21 -> listOf("ai edits", BuilderScripts.someCodes(d, 8).map { it.value }, d.of(listOf("Ai: added 3 cards", "More starters: cut 1 card. Save to keep it.")))
            22 -> if (refused) listOf("undo") else listOf("ai makes", d.below(BuilderScripts.decks.size))
            23 -> if (refused) listOf("undo") else listOf("ai saves")
            else -> if (app.notes.isEmpty()) listOf("undo") else listOf("back", if (d.rarely(3)) d.below(app.notes.size) else app.notes.lastIndex)
        }
    }

    override fun play(step: Step, app: Played): Any? {
        val s = app.state
        when (step[0]) {
            "add" -> CardActions.add(s, s.index.byId(CardId(step[1] as Int))!!)
            "less" -> s.deck.main.firstOrNull()?.let(s.index::byId)?.let { s.removeAt(it, DeckSection.MAIN, 0) }
            "rename" -> s.rename(step[1] as String)
            "auto" -> app.h.neue.update(persist = false) { it.copy(autoSave = step[1] as Boolean) }
            "new" -> app.h.run(DeskAction.NEW_DECK)
            "open" -> BuilderScripts.deckId(step[1] as Int).let { if (it != s.deckId) s.load(it) }
            "import" -> BuilderScripts.decks[step[1] as Int].let { (_, deck, extended) ->
                s.importFrom("Scanned deck", JvmZlib) { YdkCodec.write(deck, createdBy = "a friend", extended = extended) }
            }
            // As the arrows of a web go through its decks: nothing is asked.
            "step to" -> BuilderScripts.deckId(step[1] as Int).let { if (it != s.deckId) s.load(it, KeepFirst.ALWAYS) }
            "save" -> s.save()
            // `edit_deck` and a proposal's Apply.
            "ai edits" -> s.setCards(s.deck.copy(main = s.deck.main.drop(2) + (step[1] as List<*>).map { CardId(it as Int) }), step[2] as String)
            // `new_deck` and `import_deck`: what stands there is kept without a question, and the new one is saved.
            "ai makes" -> BuilderScripts.decks[step[1] as Int].let { (name, deck, extended) ->
                if (runBlocking { s.keepStanding() }) { s.adoptDeck(deck, name.ifBlank { "Made" }, extended); s.save(quiet = true) }
            }
            "ai saves" -> s.save(quiet = true)
            "back" -> app.notes[step[1] as Int].undo!!()
            // Auto save's turn, a moment after the last change (`NeueApp`'s `AutoSave`).
            "due" -> if (app.h.neue.prefs.autoSave && s.dirty && !(s.deckId == null && s.deck.totalCards == 0)) s.save(quiet = true)
            "closing" -> s.owed()?.let { owed -> runBlocking { owed.write() }; owed.told() }
            "undo" -> s.undo()
            "groups" -> app.h.setGroups(step[1] as Boolean)
            "refuses" -> broken(step[1] as Boolean)
            "answer" -> when (step[1]) {
                "save" -> s.answer(save = true)
                "discard" -> s.answer(save = false)
                else -> s.stay()
            }
            else -> error("no such step: $step")
        }
        return null
    }

    /** The same JSON, its keys in order. */
    private fun sorted(e: JsonElement): JsonElement = when (e) {
        is JsonArray -> JsonArray(e.map(::sorted))
        is JsonObject -> JsonObject(e.entries.sortedBy { it.key }.associate { (k, v) -> k to sorted(v) })
        else -> e
    }

    override fun left(app: Played): Map<String, Any?> {
        val s = app.state
        val all = runBlocking { app.h.deps.deckRepository.all() }.map { stored ->
            val e = stored.entry
            (if (e.id.startsWith("deck-")) e.id else "new") to BuilderScripts.json(listOf(e.name, e.deck.main.map { it.value }, e.deck.extra.map { it.value }, e.deck.side.map { it.value }, stored.extended?.let(::sorted)))
        }
        val shown = app.stands().filterKeys { it in setOf("main", "extra", "side", "name", "unsaved", "out", "undo", "redo") }
        // Every deck of the library, as it is kept: those that were there, and those saved since.
        val there = all.filter { it.first != "new" }.associate { (id, deck) -> "kept $id" to deck }
        return shown + there + mapOf(
            "id" to s.deckId?.let { if (it.startsWith("deck-")) it else "new" },
            "asks" to s.asking?.let { "“${it.name}” has never been saved. ${it.by} replaces it on the builder." },
            "kept" to all.filter { it.first == "new" }.map { it.second }.sortedBy { it.toString() },
        )
    }

    /** Why a library was not written is the database's to say. */
    override fun said(said: Any?): Any? = (said as? List<*>)?.takeIf { (it[0] as String).startsWith("The deck was not saved: ") }?.let { listOf("The deck was not saved", it[1]) } ?: said
}
