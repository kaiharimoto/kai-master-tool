package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.cards.LimitationList
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.decks
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement

/** The meta's tools at their limits: a trend with lists on both sides, more lists than are shown, more strategies than are named, a day's list with names the pool lacks. */
object MetaMoreScenes {
    private const val SITE = "https://ygoprodeck.com"

    private fun page(tier: Int, page: Int) = "$SITE/api/decks/getDecks.php?tournament=tier-$tier&offset=${page * 20}"
    private fun ids(all: List<CardId>) = "[" + all.joinToString(",") { "\"${it.value}\"" } + "]"
    private fun list(number: Int, name: String, main: List<CardId>, ago: String, place: String = "Top 8", players: Int? = 64, format: String = "TCG Meta Decks", date: String? = null, event: String = "Winter Cup") = input(
        "deckNum" to number, "deck_name" to name, "tournamentName" to event, "tournamentPlacement" to place, "tournamentPlayerCount" to players, "tournamentPlayerName" to "A. Player", "format" to format, "submit_date" to ago,
        "main_deck" to ids(main), "extra_deck" to ids(codes(8)), "side_deck" to ids(codes(7, 7)), "pretty_url" to "a-list-$number", "deck_description" to date?.let { "<p>Tournament: $event &ndash; $it</p>" },
    )
    private fun lists(all: List<JsonElement>) = 200 to JsonArray(all).toString()
    private val none = 200 to "[]"

    private val lanterns = codes(1, 1, 1, 2, 2, 2, 6, 6, 7, 4)
    private val tides = codes(4, 7, 7, 7, 13, 13, 14, 14, 14)
    private val embers = codes(3, 3, 3, 14, 14, 7)

    private val trend = Scene(
        "a trend with lists on both sides", decks, "deck-lanterns", session = chat(),
        web = mapOf(
            page(4, 0) to lists((1..12).map { list(it, "Lantern Control", lanterns, "$it days ago", if (it == 1) "Winner" else "Top 8") } + (13..15).map { list(it, "Tide Pool", tides, "$it days ago") } + (16..26).map { list(it, "Tide Pool", tides, "${it + 34} days ago") } + (27..28).map { list(it, "Lantern Control", lanterns, "${it + 34} days ago") } + (29..30).map { list(it, "Embers", embers, "${it + 34} days ago", "Winner") } + list(31, "Long ago", embers, "3 years ago")),
            page(3, 0) to none,
        ),
        calls = listOf(call("ygopro_field_snapshot", "tier" to 4, "trend" to true), call("ygopro_deck", "deck_number" to 20), call("ygopro_field_snapshot", "tier" to 4, "trend" to true, "weighting" to "results", "top" to 3), call("ygopro_field_snapshot", "tier" to 4, "trend" to true, "days" to 100), call("ygopro_field_snapshot", "tier" to 4, "trend" to false)),
    )

    /** Fifty strategies of a card or two each, one with twelve cards, and lists on the edges of the windows. */
    private val crowd = LookToolScenes.cards.map { it.id }.filter { val n = (it.value - 900_000_000).toInt(); n in 20..89 && n % 7 != 0 && n % 11 != 0 }
    private val dozen = crowd.takeLast(12)
    private val many = lists(
        crowd.dropLast(12).chunked(2).flatMapIndexed { n, two -> List(if (n < 4) 6 - n else 1) { list(1_000 + n * 10 + it, "Guards ${two.first().value % 100}", two.flatMap { id -> List(3) { id } }, "${1 + (n * 7 + it) % 40} days ago", listOf("Winner", "Top 8", "Top 4", "Top 32")[it % 4], 40 + it * 100) } } +
            List(4) { list(1_900 + it, "A dozen guards", dozen, "${it + 1} days ago", players = 300 + it) } +
            listOf(0 to "3 hours ago", 6 to "6 days ago", 7 to "7 days ago", 8 to "8 days ago", 44 to "44 days ago", 45 to "45 days ago", 46 to "46 days ago", 59 to "59 days ago", 60 to "60 days ago", 61 to "61 days ago", 364 to "364 days ago", 365 to "365 days ago", 366 to "366 days ago").map { (n, ago) -> list(2_000 + n, "At $n", lanterns, ago) } +
            List(8) { list(2_500 + it, "Lantern again", lanterns, "2 days ago") } + list(2_600, "Points", embers, "2 days ago", format = "Genesys") + list(2_601, "Whenever", embers, ""),
    )
    private fun only(tier: Int, p: Pair<Int, String>) = (1..4).associate { page(it, 0) to if (it == tier) p else none } + (1..4).associate { page(it, 1) to if (it == tier) p else none }
    private val crowded = Scene(
        "more than is shown", decks, "deck-lanterns", session = chat(), web = only(4, many),
        calls = listOf(
            call("ygopro_tournament_decks"), call("ygopro_tournament_decks", "days" to 0), call("ygopro_tournament_decks", "days" to 1), call("ygopro_tournament_decks", "days" to 2), call("ygopro_tournament_decks", "days" to 364), call("ygopro_tournament_decks", "days" to 400), call("ygopro_tournament_decks", "days" to 60, "event" to "winter"), call("ygopro_tournament_decks", "archetype" to "lantern"), call("ygopro_tournament_decks", "archetype" to "whenever", "days" to 365),
            call("ygopro_tournament_decks", "page" to 1), call("ygopro_tournament_decks", "page" to 1, "days" to 8), call("ygopro_tournament_decks", "page" to 1, "days" to 7, "format" to "genesys"), call("ygopro_tournament_decks", "tier" to 9, "days" to 3), call("ygopro_tournament_decks", "archetype" to "guards 2", "days" to 59),
            call("ygopro_field_snapshot"), call("ygopro_field_snapshot", "top" to 1), call("ygopro_field_snapshot", "top" to 4), call("ygopro_field_snapshot", "top" to 40), call("ygopro_field_snapshot", "days" to 1, "top" to 3), call("ygopro_field_snapshot", "days" to 8, "top" to 3), call("ygopro_field_snapshot", "days" to 900, "top" to 3), call("ygopro_field_snapshot", "days" to 364, "top" to 3), call("ygopro_field_snapshot", "tier" to 9, "top" to 3, "weighting" to "RESULTS"),
            call("field_profile"), call("field_profile", "top" to 1), call("field_profile", "top" to 4), call("field_profile", "top" to 40), call("field_compare"), call("field_compare", "strategy" to "guards"), call("field_compare", "strategy" to "GUARDS 22"),
        ),
    )
    private val lowest = Scene(
        "the lowest tier", decks, "deck-lanterns", session = chat(),
        web = mapOf(page(1, 0) to lists(listOf(list(1, "Locals", lanterns, "1 day ago"))), page(2, 0) to lists(listOf(list(2, "Regionals", tides, "2 days ago"))), page(3, 0) to (500 to "busy"), page(4, 0) to lists(listOf(list(4, "Worlds", embers, "3 days ago"))), page(1, 1) to none, page(2, 1) to none, page(4, 1) to none),
        calls = listOf(call("ygopro_tournament_decks"), call("ygopro_tournament_decks", "tier" to 0), call("ygopro_tournament_decks", "archetype" to "none such"), call("ygopro_field_snapshot"), call("ygopro_field_snapshot", "tier" to 0), call("field_profile"), call("ygopro_tournament_decks", "tier" to 3, "days" to 1)),
    )

    // ---- past days ------------------------------------------------------------------------------------------------------

    private val named = listOf(
        BanlistDoc(
            region = Format.TCG, checked = 4_000_000_000_000L,
            lists = listOf(
                LimitationList(Format.TCG, "January 2025 Lists (TCG)", "2025-01-01", "2025-03-31", mapOf("Not a Card" to BanStatus.FORBIDDEN, "Nor This" to BanStatus.LIMITED, "Lantern Warden" to BanStatus.LIMITED)),
                LimitationList(Format.TCG, "April 2025 Lists (TCG)", "2025-04-01", null, mapOf("Not a Card" to BanStatus.FORBIDDEN)),
            ),
        ),
    )
    /** Every page full of lists of one month, so that the reading stops before the window does. */
    private fun month(day: (Int) -> String) = (0..9).associate { p -> page(4, p) to lists(List(20) { list(3_000 + p * 20 + it, if (it % 2 == 0) "Tide Pool" else "Embers", if (it % 2 == 0) tides else embers, "9 years ago", date = day(p)) }) }
    private val long = Scene(
        "a past day with more pages than are read", decks, "deck-tide", session = chat(), banlists = named, web = month { "March ${28 - it} 2025" },
        calls = listOf(call("ygopro_tournament_decks", "tier" to 4, "as_of" to " 2025-03-29 "), call("ygopro_tournament_decks", "tier" to 4, "as_of" to "2025-03-29", "page" to 1, "archetype" to "nothing"), call("ygopro_field_snapshot", "tier" to 4, "as_of" to "2025-03-29"), call("field_profile", "tier" to 4, "as_of" to "2025-03-29"), call("past_format", "date" to "2025-03-29"), call("past_format", "date" to "2025-03-29", "deck_id" to "deck-tide"), call("field_profile", "tier" to 4, "as_of" to "2025-03-29", "days" to 30)),
    )
    /** Every list kept of the day plays a card it forbids, and its copy on this device is asked again. */
    private val shut = Scene(
        "a past day nobody may play", decks + Kept("deck-legal", "Quiet", Deck(codes(7, 14), emptyList(), emptyList()), null, BEGAN) + Kept("deck-empty", "Empty", Deck(emptyList(), codes(8), emptyList()), null, BEGAN), "deck-lanterns", session = chat(),
        banlists = listOf(BanlistDoc(region = Format.TCG, checked = 4_000_000_000_000L, lists = listOf(LimitationList(Format.TCG, "April 2025 Lists (TCG)", "2025-04-01", null, mapOf("Lantern Warden" to BanStatus.FORBIDDEN))))),
        web = mapOf(page(4, 0) to lists(listOf(list(1, "Lantern Control", lanterns, "9 years ago", date = "April 26th 2025"), list(2, "Long before", embers, "9 years ago", date = "May 5 2024"))), page(3, 0) to none),
        calls = listOf(call("field_profile", "tier" to 4, "as_of" to "2025-05-01"), call("field_profile", "tier" to 4, "as_of" to "2025-05-01"), call("field_compare", "tier" to 4, "as_of" to "2025-05-01", "days" to 46), call("ygopro_tournament_decks", "tier" to 4, "as_of" to "2025-05-01"), call("past_format", "date" to "2025-05-01"), call("past_format", "date" to "2025-05-01", "deck_id" to "deck-legal"), call("past_format", "date" to "2025-05-01", "deck_id" to "deck-empty")),
    )

    // ---- players --------------------------------------------------------------------------------------------------------

    private fun row(href: String, vararg cells: String, rest: String = "") = "<a class=\"tournament_table_row\" role=\"row\" href=\"$href\">" + cells.joinToString("") { "<span class=\"as-tablecell\" role=\"gridcell\">$it</span>" } + "$rest</a>"
    private fun search(words: String) = "$SITE/tournaments/player-search/?search=$words"
    private fun found(n: Int) = 200 to (1..n).joinToString("") { row("/tournaments/by-player/Pilot+$it", "Pilot $it", "2026") }
    private fun career(n: Int, tally: String = "<b><abbr>Tier 3+</abbr> events:</b> 1st x2", name: String = "Solo Pilot") = "<h1>$name's Tournament Results</h1><p>Nationality: <span class=\"country-flag\" title=\"Sweden\">x</span></p>$tally<div class=\"tournament_table_header\"></div>" +
        (1..n).joinToString("") { row("/deck/lanterns-${900 + it}", "2026-09-%02d".format(1 + it % 28), "Top $it", "Cup $it", rest = "<span class=\"badge\">Lantern</span>") }
    private val people = Scene(
        "many players and a long record", decks, "deck-lanterns", session = chat(),
        web = mapOf(
            search("p24") to found(24), search("p25") to found(25), search("p26") to found(26), search("p31") to found(31), search("p30") to found(30), search("listed") to (200 to row("/tournaments/by-player/Solo+Pilot", "Solo Pilot", "2026")), search("shown") to (200 to row("/tournaments/by-player/Bare", "Bare", "2026")), search("solo") to (200 to career(61)), search("two") to (200 to row("/tournaments/by-player/Two", "Two", "2026") + row("/tournaments/by-player/Two", "Two", "2025")), search("same") to (200 to row("/tournaments/by-player/Same", "Same", "2026") + row("/tournaments/by-player/Same+2", "SAME", "2025")),
            search("flag") to (200 to row("/tournaments/by-player/A", "A", "2026", rest = "<span class=\"country-flag\" title=\"Sweden\">x</span>") + row("/tournaments/by-player/B", "B", "2026")),
            "$SITE/tournaments/by-player/Two" to (200 to career(60, "<b><abbr>Tier 3+</abbr> events:</b> 1st x2<b><abbr>Tier 2</abbr> events:</b> 1st x3, Top 8 x1")), search("bare") to (200 to career(2, "", "Bare")),
            // The site sends a search with one match on to the player's page: here that page has been read before.
            "$SITE/tournaments/by-player/Solo+Pilot" to (200 to career(61)), "$SITE/tournaments/by-player/Bare" to (200 to career(2, "", "Bare")),
        ),
        calls = listOf("p24", "p25", "p26", "p30", "p31", "listed", "solo", "two", "same", "flag", "shown", "bare").map { call("ygopro_player", "name" to it) } + call("ygopro_player", "name" to "solo", "archetype" to "tide"),
    )

    private val byWord = Scene("the format by its name", decks, "deck-lanterns", session = chat(), settings = NeuePreferences(genesys = true, genesysCap = 100), web = only(4, many), calls = listOf(call("ygopro_tournament_decks", "format" to " TCG ", "days" to 2), call("ygopro_tournament_decks", "days" to 2), call("ygopro_tournament_decks", "format" to "speed", "days" to 2), call("ygopro_tournament_decks", "format" to " ocg", "days" to 2), call("field_profile")))

    val scenes = listOf(trend, crowded, lowest, long, shut, people, byWord)
}
