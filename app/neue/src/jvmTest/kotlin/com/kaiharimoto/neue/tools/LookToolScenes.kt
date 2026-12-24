package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.deck.DeckVersionCodec
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.banlists
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What Ai reads of the decks and the cards, over a larger pool: each facet of a search alone, a legal deck, a deck's versions. */
object LookToolScenes {
    private val both = listOf("TCG", "OCG")
    private val races = listOf("Warrior", "Dragon", "Aqua")
    private val attributes = listOf(Attribute.LIGHT, Attribute.DARK, Attribute.WATER, Attribute.WIND)

    /** Seventy more cards, plain ones that differ by a rule. */
    val cards: List<Card> = DeckToolScenes.cards + (20..89).map { n ->
        Card(
            id(n), "Harbour Guard $n", if (n % 4 == 0) "Normal Monster" else "Effect Monster", if (n % 4 == 0) "normal" else "effect", if (n % 4 == 0) "A guard of the harbour." else "Once per turn: You can draw 1 card. " + "It waits. ".repeat(n % 5 * 5),
            races[n % 3], attributes[n % 4], 1000 + n * 10, 2000 - n * 10, 1 + n % 8, archetype = if (n % 5 == 0) "Harbour Guard" else null, alternateIds = listOf(id(n)), tcgDate = "20%02d-01-02".format(n % 24 + 1), ocgDate = "2020-11-14", formats = if (n % 7 == 0) listOf("OCG") else both,
            genesysPoints = n % 6 * 10, tcgBanStatus = if (n % 11 == 0) BanStatus.SEMI_LIMITED else BanStatus.UNLIMITED,
        )
    } + listOf(
        Card(id(90), "Edge of Words", "Effect Monster", "effect", "e".repeat(170), "Warrior", Attribute.LIGHT, 0, 0, 4, alternateIds = listOf(id(90)), formats = both), Card(id(91), "Past the Edge of Words", "Effect Monster", "effect", "e".repeat(171), "Warrior", Attribute.LIGHT, 0, 0, 4, alternateIds = listOf(id(91)), formats = both),
        Card(id(92), "Blank Slate", "Normal Monster", "normal", " ", "Warrior", Attribute.LIGHT, 0, 0, 4, alternateIds = listOf(id(92)), formats = both), Card(id(93), "Twin Star Pike", "XYZ Monster", "xyz", "2 Level 4 monsters", "Warrior", Attribute.EARTH, 100, 2000, 4, alternateIds = listOf(id(93)), formats = both),
        Card(id(94), "Harbour Tuner", "Synchro Monster", "synchro", "1 Tuner + 1 non-Tuner", "Machine", Attribute.LIGHT, 2400, 100, 8, alternateIds = listOf(id(94)), formats = both),
    )
    private val legal = Deck((20..41).filter { it % 7 != 0 && it % 11 != 0 }.flatMap { n -> List(3) { id(n) } }.take(40), codes(93, 94), codes(43, 45))
    private val grouped = DeckGroupsCodec.write(null, StoredGroups(DeckGroups(listOf(DeckGroup("g-a", "Guards", 2, 0), DeckGroup("g-b", "Nothing", 0, 1)), mapOf(id(20) to "g-a", id(23) to "g-a")), Lens.DECK))
    private val decks = listOf(
        Kept("deck-old", "An old deck", Deck(codes(1, 6), codes(9), codes(14)), null, BEGAN + 5 * DAY), Kept("deck-legal", "Harbour", legal, grouped, BEGAN), Kept("deck-odd", "Odd one", Deck(codes(5, 11) + CardId(912_345_678), codes(8), emptyList()), null, BEGAN + 2 * DAY),
    )

    private val searching = Scene(
        "each facet alone", decks, "deck-legal", session = chat(), banlists = banlists,
        calls = listOf(
            call("search_cards", "categories" to listOf("spell")), call("search_cards", "categories" to listOf("Spell", "TRAP", "spell")), call("search_cards", "attributes" to listOf("water"), "limit" to 3), call("search_cards", "types" to listOf("dragon"), "limit" to 3), call("search_cards", "types" to listOf(" dragon ", "field")), call("search_cards", "types" to listOf("quick-play")),
            call("search_cards", "levels" to listOf(3), "limit" to 4), call("search_cards", "levels" to listOf(3, 3, 11)), call("search_cards", "archetypes" to listOf(" harbour guard "), "limit" to 4), call("search_cards", "archetypes" to listOf("nobody's")), call("search_cards", "atk_max" to 200), call("search_cards", "atk_min" to 1880), call("search_cards", "def_min" to 2000), call("search_cards", "def_max" to 1115), call("search_cards", "atk_min" to 0, "query" to "pike"),
            call("search_cards", "points_max" to 0, "limit" to 3), call("search_cards", "points_min" to 50, "limit" to 3), call("search_cards", "points_min" to 95), call("search_cards", "released_after" to "2024-01-01", "limit" to 5), call("search_cards", "released_after" to "2024/01/01", "limit" to 2), call("search_cards", "released_after" to "2024-01-01x", "limit" to 2), call("search_cards", "released_after" to "20240-1-01", "limit" to 2),
            call("search_cards", "sort" to "newest", "limit" to 4), call("search_cards", "sort" to "name", "limit" to 4), call("search_cards", "sort" to "atk", "limit" to 4), call("search_cards", "sort" to "level", "limit" to 4), call("search_cards", "sort" to "points", "limit" to 4), call("search_cards", "sort" to "nothing", "limit" to 2),
            call("search_cards", "query" to "guard"), call("search_cards", "query" to "guard", "limit" to 60), call("search_cards", "query" to "guard", "limit" to 61), call("search_cards", "query" to "guard", "limit" to 59), call("search_cards", "query" to "guard", "limit" to 0), call("search_cards", "query" to "guard", "limit" to 1), call("search_cards", "query" to " "), call("search_cards", "query" to "draw", "scope" to "text", "limit" to 2), call("search_cards", "query" to "draw", "scope" to "name"), call("search_cards", "query" to "draw", "limit" to 2),
            call("search_cards", "query" to "words"), call("search_cards", "query" to "slate"), call("search_cards", "extra_deck" to false, "limit" to 2), call("search_cards", "extra_deck" to true), call("search_cards", "ban_status" to listOf("semi_limited", "Semi-Limited"), "limit" to 3), call("search_cards", "legal_only" to true, "query" to "guard 2"), call("search_cards", "not_yet_in_tcg" to true),
            call("search_cards", "effects" to listOf("draw"), "types" to listOf("Aqua"), "limit" to 2), call("search_cards", "effects" to listOf("nonsense"), "limit" to 2),
            call("card_info", "cards" to (20..34).map { "Harbour Guard $it" }), call("card_info", "cards" to (20..22).map { "Harbour Guard $it" }), call("card_info", "cards" to (20..23).map { "Harbour Guard $it" }), call("card_info", "cards" to listOf("Harbour Grd")), call("card_info", "cards" to listOf("Blank Slate", "Twin Star Pike", "Harbour Tuner", "Harbour Guard 21")),
        ),
    )
    private val alike = Scene(
        "cards alike", decks, "deck-legal", session = chat(), banlists = banlists,
        calls = listOf(
            call("similar_cards", "card" to "Harbour Guard 21"), call("similar_cards", "card" to "Harbour Guard 21", "limit" to 30), call("similar_cards", "card" to "Harbour Guard 21", "limit" to 31), call("similar_cards", "card" to "Harbour Guard 21", "limit" to 0), call("similar_cards", "card" to "Harbour Guard 21", "limit" to 29),
            call("similar_cards", "group" to "GUARDS", "limit" to 5), call("similar_cards", "group" to "Nothing"), call("similar_cards", "card" to "Dawn Token"), call("similar_cards", "card" to "Harbour Guard 21", "group" to "Nothing", "limit" to 1),
        ),
    )
    private val genesys = Scene(
        "cards alike within the points left", decks, "deck-legal", session = chat(), settings = NeuePreferences(genesys = true, genesysCap = 760),
        calls = listOf(call("get_deck"), call("validate_deck"), call("similar_cards", "card" to "Harbour Guard 25", "limit" to 5), call("similar_cards", "card" to "Quiet Harbour", "limit" to 5), call("similar_cards", "group" to "Guards", "limit" to 5), call("search_cards", "legal_only" to true, "query" to "guard 5"), call("search_cards", "sort" to "points", "limit" to 5)),
    )
    private val reading = Scene(
        "decks read", decks, "deck-legal", session = chat(), banlists = banlists,
        calls = listOf(
            call("app_state"), call("list_decks"), call("list_decks", "query" to "HARBOUR"), call("list_decks", "query" to "old DECK"), call("list_decks", "query" to "Runner"), call("list_decks", "query" to "quiet harbour"), call("get_deck", "deck_id" to "deck-odd"), call("get_deck", "deck_id" to "deck-old"),
            call("validate_deck"), call("validate_deck", "deck_id" to "deck-legal"), call("validate_deck", "format" to "TCG"), call("validate_deck", "format" to "OCG"), call("validate_deck", "as_of" to "2025-05-01"), call("validate_deck", "as_of" to " "), call("validate_deck", "as_of" to " ", "format" to "tcg"), call("validate_deck", "deck_id" to "deck-old"), call("validate_deck", "deck_id" to "deck-odd", "format" to "ocg", "as_of" to "2025-05-01"), call("validate_deck", "as_of" to "2009-01-01"),
            call("edit_deck", "ops" to listOf(input("op" to "add", "card" to "Harbour Guard 52"))), call("app_state"), call("get_deck"), call("validate_deck"), call("edit_deck", "ops" to listOf(input("op" to "remove", "card" to "Harbour Guard 52"), input("op" to "remove", "card" to "Harbour Guard 20"))), call("validate_deck"), call("validate_deck", "format" to "tcg"), call("get_deck", "deck_id" to "deck-legal"),
        ),
    )

    // ---- a deck's versions -----------------------------------------------------------------------------------------------

    private val pool: Map<CardId, Card> = cards.flatMap { c -> (c.alternateIds + c.id).map { it to c } }.toMap()
    private fun print(d: Deck) = DeckVersions.print(d, pool::get)
    private val first = Deck(codes(1, 1, 2, 6, 14), codes(8), codes(7))
    private val then = Deck(codes(1, 1, 2, 2, 6, 14, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31) + CardId(912_345_678), codes(8, 9), codes(7, 7))
    private val last = Deck(codes(1, 1, 1, 2, 2, 6, 14), codes(8, 9), codes(7, 7, 4))
    private fun version(deck: String, d: Deck, n: Int, parent: Deck?, label: String = "", of: String? = null) =
        DeckVersion(deck, print(d), "Versions", BEGAN + n * DAY, d.main.map { it.value }, d.extra.map { it.value }, d.side.map { it.value }, parent?.let(::print), of, label).let { DeckVersions.path(deck, it.print) to DeckVersionCodec.encode(it) }
    private fun game(n: Int, d: Deck?, won: Boolean, source: String? = null, round: Int? = null, deck: String = "deck-v") =
        TestGame("game-$n", BEGAN + n * DAY, deck, "deck-old", "An old deck", if (n % 2 == 0) "first" else "second", result = if (won) "W" else "L", deckPrint = d?.let(::print), source = source, round = round)
    private val played = (1..12).map { game(it, first, it % 3 == 0) } + (13..30).map { game(it, last, it % 3 != 0) } + game(31, null, true) + game(32, last, false, MatchupLedger.OTHERS.first()) + game(33, last, false, round = 2) + game(34, Deck(codes(5)), true) + game(35, last, true, deck = "deck-old")
    private val versions = Scene(
        "a deck's versions", listOf(Kept("deck-v", "Versions", last, null, BEGAN + 40 * DAY), Kept("deck-copy", "A copy", last, null, BEGAN + 41 * DAY)) + decks, "deck-v", session = chat(),
        webs = WebLibrary(listOf(DeckWeb("web-1", "One", entries = listOf(WebEntry("deck-old", share = 10))), DeckWeb("web-2", "Two", entries = listOf(WebEntry("deck-v", mine = true), WebEntry("deck-old", share = 20))))),
        prep = PrepDoc(games = played, events = listOf(PrepEvent("event-1", "Regional", "2031-05-04", deckId = "deck-v", webId = "web-1")), active = "event-1"),
        files = mapOf(version("deck-v", first, 0, null, "The first"), version("deck-v", then, 10, first, " "), version("deck-v", last, 20, then), version("deck-copy", last, 41, last, of = "deck-v")),
        calls = listOf(
            call("compare_versions"), call("compare_versions", "all_sources" to true), call("compare_versions", "all_sources" to false), call("compare_versions", "from" to "v1"), call("compare_versions", "from" to "v1", "to" to "v2"), call("compare_versions", "from" to " V1 ", "to" to "current"), call("compare_versions", "to" to "now"), call("compare_versions", "from" to "before"), call("compare_versions", "from" to print(first), "to" to " ${print(then)} "),
            call("compare_versions", "from" to "v4"), call("compare_versions", "from" to "v"), call("compare_versions", "from" to "v0"), call("compare_versions", "from" to "2"), call("compare_versions", "deck_id" to "deck-copy"), call("compare_versions", "deck_id" to "deck-copy", "from" to "previous"), call("compare_versions", "deck_id" to "deck-old"),
        ),
    )

    val scenes = listOf(searching, alike, genesys, reading, versions)
}
