package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.model.Deck

/**
 * kai's rules for a legal deck, as the Lounge checks friends' decks by them (`docs/LOUNGE.md`, round two): the builder's
 * rules in force ([words]: "TCG", "Genesys, 100 points"), and what is wrong with a deck under them ([check], one line a
 * problem, empty when it is legal). A room kai keeps to legal decks refuses any other.
 * [mark] is another whenever a deck may check another way: what was found of one under a mark stands while it is the same.
 */
class LoungeLegality(val words: String, val mark: Any = words, val check: (Deck) -> List<String>)
