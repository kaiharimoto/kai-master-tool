package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable

/**
 * A card entry's role ("our best starter", "an extender", "a brick") measured by the Mapper's starter table (Phase W, W.2a;
 * `W.md` §4.2): what the card reaches alone and beside each partner, mapped on the engine. Only a table made on the deck as
 * it stands, with the scripts as they are, is read — the caller holds it to the print (`StarterRun.stale`) — and a card the
 * table could not map is never held against its entry.
 *
 * "Best" is the table's own measure, said in its words: the most boards reached alone of any one card. A role the table does
 * not settle (a row cut short, a table stopped before the card) is UNCHECKABLE, naming why — and so is any contradiction
 * while a card of the deck is not written ([measure]'s `unwritten`): the table reaches only what is written.
 */
object StarterRole {
    enum class Role(val word: String) { BEST_STARTER("its best starter"), STARTER("a starter"), EXTENDER("an extender"), BRICK("a brick") }

    /** The role [p]'s words claim for its card, the strongest first; null when it claims none. */
    fun claimed(p: Play): Role? {
        val words = (p.title + " " + p.body).lowercase()
        fun has(vararg w: String) = w.any { Regex("\\b" + Regex.escape(it) + "\\b").containsMatchIn(words) }
        return when {
            has("brick", "bricks", "dead alone", "not a starter", "does nothing alone", "never starts") -> Role.BRICK
            Regex("\\bbest (one[- ]card )?starter\\b").containsMatchIn(words) -> Role.BEST_STARTER
            has("extender", "extenders") -> Role.EXTENDER
            has("starter", "starters", "one-card combo", "starts the deck", "starts the combo", "starts our combo") -> Role.STARTER
            else -> null
        }
    }

    /**
     * [card] (canonical) as [table] maps it, against [role]; [name] for the words. Null when the table has nothing to say of
     * it (no row: the table stopped before it, or the card is not one it maps — then [CardCheck]'s reading stands).
     */
    fun measure(card: Int, role: Role, table: StarterRun, name: (Int) -> String, unwritten: List<String> = emptyList()): CardCheck.Reading? {
        val r = read(card, role, table, name) ?: return null
        // The table knows only the written effects (the review of ccf6bd65): while any card of the deck is not written, a
        // board it did not find may be one a real table reaches — said on what is written, never a contradiction.
        if (r.state != BrainState.CONTRADICTED || unwritten.isEmpty()) return r
        val few = unwritten.take(3).joinToString(", ") + if (unwritten.size > 3) ", …" else ""
        return CardCheck.Reading(
            BrainState.UNCHECKABLE,
            "on the written effects, ${r.why}; ${unwritten.size} of the deck's cards ${if (unwritten.size == 1) "is" else "are"} not written yet ($few)",
        )
    }

    private fun read(card: Int, role: Role, table: StarterRun, name: (Int) -> String): CardCheck.Reading? {
        val alone = table.rows.firstOrNull { it.cards == listOf(card) }
            ?: return if (table.stopped) null else CardCheck.Reading(BrainState.UNCHECKABLE, "${name(card)} is not a card the starter table maps: no trusted effect starts with it")
        val pairs = table.rows.filter { it.cards.size == 2 && card in it.cards }
        val partners = pairs.filter { it.together.isNotEmpty() }
        fun partner(r: StarterTable.Row) = r.cards.firstOrNull { it != card } ?: card
        val pct = (alone.odds * 100).toInt()
        val reaches = "alone it reaches ${alone.ends.size} board${if (alone.ends.size == 1) "" else "s"} ($pct % to open)"
        // A map cut short proves only what it found: no board found is no finding.
        val settled = alone.complete
        return when (role) {
            Role.STARTER -> when {
                alone.ends.isNotEmpty() -> CardCheck.Reading(BrainState.MEASURED, "a starter: $reaches")
                !settled -> CardCheck.Reading(BrainState.UNCHECKABLE, "its map was cut short before a board")
                else -> CardCheck.Reading(BrainState.CONTRADICTED, "alone it reaches no board" + extends(partners, ::partner, name))
            }
            Role.BEST_STARTER -> {
                val ones = table.rows.filter { it.cards.size == 1 }
                if (table.stopped || ones.any { !it.complete }) return CardCheck.Reading(BrainState.UNCHECKABLE, "the starter table is not whole: map its starters to the end to compare them")
                val most = ones.maxOf { it.ends.size }
                val leaders = ones.filter { it.ends.size == most }.map { it.cards.single() }
                when {
                    most == 0 -> CardCheck.Reading(BrainState.CONTRADICTED, "no card reaches a board alone")
                    card in leaders -> CardCheck.Reading(
                        BrainState.MEASURED,
                        "$reaches, the most of any one card" + if (leaders.size > 1) " (tied with ${leaders.filter { it != card }.joinToString { name(it) }})" else "",
                    )
                    else -> CardCheck.Reading(BrainState.CONTRADICTED, "$reaches; ${name(leaders.first())} reaches $most")
                }
            }
            Role.EXTENDER -> when {
                partners.isNotEmpty() -> CardCheck.Reading(BrainState.MEASURED, "an extender" + extends(partners, ::partner, name))
                !table.pairs -> CardCheck.Reading(BrainState.UNCHECKABLE, "the starter table was mapped without pairs")
                pairs.any { !it.complete } -> CardCheck.Reading(BrainState.UNCHECKABLE, "a pair with it was cut short")
                else -> CardCheck.Reading(BrainState.CONTRADICTED, "no partner reaches a board with it that neither reaches alone")
            }
            Role.BRICK -> when {
                alone.ends.isNotEmpty() -> CardCheck.Reading(BrainState.CONTRADICTED, "not a brick: $reaches")
                !settled -> CardCheck.Reading(BrainState.UNCHECKABLE, "its map was cut short")
                partners.isNotEmpty() -> CardCheck.Reading(BrainState.CONTRADICTED, "alone it reaches no board, but" + extends(partners, ::partner, name))
                else -> CardCheck.Reading(BrainState.MEASURED, "alone it reaches no board" + if (table.pairs) ", nor with any partner" else "")
            }
        }
    }

    private fun extends(
        partners: List<StarterTable.Row>,
        partner: (StarterTable.Row) -> Int,
        name: (Int) -> String,
    ): String = if (partners.isEmpty()) "" else {
        val top = partners.sortedByDescending { it.together.size }.take(3)
        " with " + top.joinToString(", ") { "${name(partner(it))} (${it.together.size} new)" } + if (partners.size > 3) " and ${partners.size - 3} more" else ""
    }
}
