package com.kaiharimoto.neue.builder

import androidx.compose.ui.geometry.Offset
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.MouseAction
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.run

/**
 * What a press on a card does (`CardActions.onPool`, `onDeck`), what its menus say and do, and the keys that act on the card
 * chosen, through the window's own `run`.
 */
internal class BuilderHands : Part {
    override val steps = 45

    /** Nothing is searched for yet: the pool is as a person first sees it. */
    private var begun = false

    /** The keys that act on the deck or on what is chosen, as the builder's page has them. */
    private val keys = listOf(
        DeskAction.REMOVE_SELECTED, DeskAction.REMOVE_SELECTED, DeskAction.POOL_NEXT, DeskAction.POOL_PREVIOUS, DeskAction.SELECT_LEFT, DeskAction.SELECT_RIGHT,
        DeskAction.POOL_NEXT, DeskAction.POOL_PREVIOUS, DeskAction.SELECT_RIGHT, DeskAction.POOL_ADD, DeskAction.POOL_ADD_TO_SIDE, DeskAction.UNDO, DeskAction.REDO,
        DeskAction.NEW_GROUP, DeskAction.TOGGLE_KEYS, DeskAction.GROUPS, DeskAction.GROUP_ARRANGEMENT, DeskAction.VIEW_SELECTED,
    )

    override fun next(d: Draw, app: Played): Step {
        if (!begun) return listOf("search", "").also { begun = true }
        val s = app.state
        val section = d.section()
        val at = d.below(s.deck[section].size + 1)
        val row = d.below(s.results.size + 1)
        return when (d.below(24)) {
            // The same presses by a finger, for what it is shown of them.
            21, 22 -> listOf("finger", d.of(listOf(MouseAction.ADD, MouseAction.ADD_TO_SIDE)).name, row)
            23 -> listOf("finger", MouseAction.REMOVE.name, section.name, at)
            0 -> listOf("search", d.of(listOf("", "lamp", "lantern", "two-faced", "nothing like it", "tide")))
            1, 2, 3, 4, 5 -> listOf("pool", d.of(MouseAction.entries).name, row)
            6, 7, 8, 9, 10 -> listOf("deck", d.of(MouseAction.entries).name, section.name, at)
            11 -> listOf("menu", row)
            12 -> listOf("menu", section.name, at)
            13 -> listOf("choose", d.below(4), row)
            14, 15 -> listOf("choose", d.below(18), section.name, at)
            16 -> when (d.below(4)) {
                0 -> listOf("to side", !app.h.neue.prefs.poolToSide)
                1 -> listOf("shown", d.below(2) == 0, d.below(2) == 0)
                2 -> listOf("cancel")
                else -> listOf("nothing chosen")
            }
            else -> listOf("key", d.of(keys).name)
        }
    }

    private fun card(app: Played, step: Step, from: Int): Card? =
        if (step[from] is Int) app.state.results.getOrNull(step[from] as Int)
        else app.state.deck[DeckSection.valueOf(step[from] as String)].getOrNull(step[from + 1] as Int)?.let(app.state.index::byId)

    private fun menu(app: Played, step: Step, from: Int): List<MenuEntry>? {
        val card = card(app, step, from) ?: return null
        val neue = app.h.neue
        return if (step[from] is Int) CardActions.poolMenu(card, app.state, neue) else CardActions.deckMenu(card, DeckSection.valueOf(step[from] as String), step[from + 1] as Int, app.state, neue)
    }

    override fun play(step: Step, app: Played): Any? {
        val (s, neue) = app.state to app.h.neue
        when (step[0]) {
            "search" -> {
                s.onQueryChange(step[1] as String)
                val found = s.index.search(step[1] as String, s.withRules(s.filter), SearchScope.ALL, limit = 150)
                s.adoptIndex(s.index)
                BuilderScripts.waited { s.results == found.cards && s.matchCount == found.matchCount }
                neue.poolCursor = 0
            }
            "pool" -> card(app, step, 2)?.let { card ->
                val action = MouseAction.valueOf(step[1] as String)
                // The pool's own press puts the keyboard's place there too (`PoolPane.kt`).
                if (action == MouseAction.SELECT) neue.poolCursor = step[2] as Int
                CardActions.onPool(action, Offset.Zero, card, step[2] as Int, s, neue)
            }
            "deck" -> card(app, step, 2)?.let { CardActions.onDeck(MouseAction.valueOf(step[1] as String), Offset.Zero, it, DeckSection.valueOf(step[2] as String), step[3] as Int, s, neue) }
            "finger" -> {
                s.revealRequest = null
                neue.actingBy(finger = true) { play(listOf(if (step[2] is Int) "pool" else "deck") + step.drop(1), app) }
                return s.revealRequest?.let { listOf(it.section.name, it.position) }
            }
            "menu" -> return menu(app, step, 1)?.map { e -> listOf(e.label, e.hint, if (e.enabled) null else e.reason, e.enabled, e.chosen, e.onClick != null) }
            "choose" -> menu(app, step, 2)?.getOrNull(step[1] as Int)?.let { e ->
                // What copies words, or keeps them in the settings, is asked of its words alone.
                if (e.enabled && e.label != "Copy name") e.onClick?.invoke()
                return e.label
            }
            "to side" -> neue.update(persist = false) { it.copy(poolToSide = step[1] as Boolean) }
            "shown" -> neue.update(persist = false) { it.copy(extraVisible = step[1] as Boolean, sideVisible = step[2] as Boolean) }
            "cancel" -> s.cancelGroupDraft()
            "nothing chosen" -> neue.selection = null
            "key" -> app.h.run(DeskAction.valueOf(step[1] as String))
            else -> error("no such step: $step")
        }
        return null
    }

    override fun left(app: Played): Map<String, Any?> {
        val neue = app.h.neue
        val shown = app.stands().filterKeys { it !in setOf("copies", "held", "lands", "issues") }
        return shown + mapOf(
            "chosen" to when (val on = neue.selection) {
                null -> null
                is Selection.InDeck -> listOf(on.card.id.value, on.section.name, on.index)
                is Selection.InPool -> listOf(on.card.id.value, on.row)
            },
            "read" to neue.viewing?.let { it.card.id.value },
            "cursor" to neue.poolCursor,
            "stands" to neue.prefs.arrangement.name,
            "covers" to app.state.deckId?.let { neue.prefs.covers[it] },
            "lists" to neue.prefs.cardLists.map { listOf(it.name, it.ids) },
        )
    }
}
