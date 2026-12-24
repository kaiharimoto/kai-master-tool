package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.meta.FieldArchive
import com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.remote.DeckFormat
import com.kaiharimoto.mastertool.core.remote.TournamentDeck
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.banlists
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.decks
import com.kaiharimoto.neue.tools.DeckToolScenes.grouped
import com.kaiharimoto.neue.tools.DeckToolScenes.webs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement

/** What the tools of the meta are asked: tournament lists, players, the field, and a past day's format. */
object MetaToolScenes {
    private const val SITE = "https://ygoprodeck.com"

    private fun page(tier: Int, page: Int) = "$SITE/api/decks/getDecks.php?tournament=tier-$tier&offset=${page * 20}"

    private val lanterns = codes(1, 1, 1, 2, 2, 2, 6, 6, 7, 4)
    private val tides = codes(4, 7, 7, 7, 13, 13, 14, 14, 14)
    private val embers = codes(3, 3, 3, 14, 14, 7)

    /** One list as the site gives it. */
    private fun list(number: Int, name: String, main: List<com.kaiharimoto.mastertool.core.model.CardId>, place: String, players: Int?, ago: String, date: String? = null, format: String = "TCG Meta Decks", pilot: String? = "A. Player", event: String = "Winter Cup", extra: List<com.kaiharimoto.mastertool.core.model.CardId> = codes(8, 9), side: List<com.kaiharimoto.mastertool.core.model.CardId> = codes(7, 5)) = input(
        "deckNum" to number, "deck_name" to name, "tournamentName" to event, "tournamentPlacement" to place, "tournamentPlayerCount" to players, "tournamentPlayerName" to pilot, "format" to format, "submit_date" to ago,
        "main_deck" to "[" + main.joinToString(",") { "\"${it.value}\"" } + "]", "extra_deck" to "[" + extra.joinToString(",") { "\"${it.value}\"" } + "]", "side_deck" to "[" + side.joinToString(",") { "\"${it.value}\"" } + "]",
        "pretty_url" to "a-list-$number", "deck_description" to date?.let { "<p>Tournament: $event &ndash; $it</p>" },
    )
    private fun lists(vararg all: JsonElement) = 200 to JsonArray(all.toList()).toString()
    private val none = 200 to "[]"

    private val now = mapOf(
        page(1, 0) to lists(list(101, "Locals Lanterns", lanterns, "1st", 12, "1 day ago"), list(102, "Old Locals", embers, "Top 4", 9, "3 years ago")),
        page(2, 0) to lists(
            list(201, "Lantern Control", lanterns, "Winner", 210, "2 days ago"), list(202, "Lantern Turbo", lanterns.drop(1), "Top 8", 210, "2 days ago", side = codes(7, 7)), list(203, "Tide Pool", tides, "Top 4", 210, "2 days ago", pilot = null),
            list(204, "Far Tide", tides + codes(12), "Top 8", null, "5 days ago", event = "Harbour Open", side = emptyList()), list(205, "Lantern in the East", lanterns, "1st", 64, "6 days ago", format = "OCG"), list(206, "Points", lanterns, "Top 16", 64, "6 days ago", format = "Genesys"),
        ),
        page(3, 0) to lists(list(301, "Embers", embers, "Runner-Up", 900, "9 days ago", side = codes(4)), list(302, "Lantern Control", lanterns + codes(14), "Top 32", 900, "9 days ago"), list(303, "Three Archives", codes(5, 5, 1, 1), "Top 32", 900, "9 days ago"), list(304, "Four Nix", codes(4, 4, 4, 7), "Top 64", 900, "3 years ago")),
        page(4, 0) to lists(list(401, "Tide Pool", tides, "Winner", 2_000, "20 days ago"), list(401, "Tide Pool again", tides, "Winner", 2_000, "20 days ago")), page(4, 1) to none,
        page(2, 2) to lists(list(221, "An older one", embers, "Top 8", 50, "80 days ago")), page(3, 2) to none, page(4, 2) to none, page(3, 1) to none, page(2, 1) to none, page(1, 1) to none,
    )
    /** The same site when a day long gone is asked for: every list of a page is dated, so that no page is searched for by how long ago it is now. */
    private val then = mapOf(
        page(2, 0) to lists(
            list(501, "Lantern Control", lanterns, "Winner", 210, "9 years ago", "April 26th 2025"), list(502, "Tide Pool", tides, "Top 4", 210, "9 years ago", "April 26th 2025"), list(503, "One Warden", codes(1, 2, 2, 6, 7), "Top 8", 210, "9 years ago", "April 12 2025"),
            list(504, "From the East", codes(1, 12, 2), "Top 8", 210, "9 years ago", "April 12 2025"), list(505, "Not out yet", codes(13, 2, 2), "Top 8", 210, "9 years ago", "April 11 2025"), list(506, "Before", embers, "Top 8", 210, "9 years ago", "January 3 2025"),
        ),
        page(3, 0) to lists(list(601, "Embers", embers, "1st", 90, "9 years ago", "April 20 2025"), list(602, "Long before", embers, "1st", 90, "9 years ago", "May 5 2024")), page(4, 0) to none,
    )

    private val reading = Scene(
        "tournament lists", decks, "deck-lanterns", session = chat(), banlists = banlists, web = now,
        calls = badly("ygopro_tournament_decks", "tier" to "low") + listOf(
            call("ygopro_tournament_decks", "tier" to 1, "days" to 3), call("ygopro_tournament_decks", "format" to "ocg"), call("ygopro_tournament_decks", "format" to "Genesys", "days" to 30), call("ygopro_tournament_decks", "archetype" to "tide"), call("ygopro_tournament_decks", "event" to "harbour"),
            call("ygopro_tournament_decks", "player" to "player a"), call("ygopro_tournament_decks", "player" to "nobody"), call("ygopro_tournament_decks", "page" to 2), call("ygopro_tournament_decks", "page" to 2, "days" to 100), call("ygopro_tournament_decks", "page" to 7), call("ygopro_tournament_decks", "archetype" to "zzz"),
            call("ygopro_tournament_decks", "as_of" to "soon"), call("ygopro_tournament_decks", "as_of" to "2999-01-01"),
            call("ygopro_deck", "deck_number" to 201), call("ygopro_deck", "deck_number" to 9_999), call("ygopro_deck", "deck_number" to "many"),
        ),
    )
    private val past = Scene(
        "tournament lists of a past day", decks, "deck-lanterns", session = chat(), banlists = banlists, web = then,
        calls = listOf(
            call("ygopro_tournament_decks", "as_of" to "2025-05-01"), call("ygopro_tournament_decks", "as_of" to "2025-05-01", "page" to 3, "archetype" to "tide"), call("ygopro_tournament_decks", "as_of" to "2025-05-01", "format" to "genesys"),
            call("ygopro_tournament_decks", "as_of" to "2025-05-01", "format" to "ocg"), call("ygopro_tournament_decks", "as_of" to "2019-05-01"),
            call("field_profile", "as_of" to "2025-05-01"), call("field_profile", "as_of" to "2025-05-01"), call("ygopro_field_snapshot", "as_of" to "2025-05-01", "trend" to true), call("field_compare", "as_of" to "2025-05-01"), call("past_format", "date" to "2025-05-03"), call("past_format", "date" to "2025-05-01"),
        ),
    )
    private val busy = Scene("lists that cannot be read", decks, "deck-lanterns", session = chat(), calls = listOf(call("ygopro_tournament_decks"), call("ygopro_tournament_decks", "page" to 1), call("ygopro_deck", "deck_number" to 7), call("ygopro_player", "name" to "An Example"), call("ygopro_field_snapshot"), call("field_profile"), call("field_compare"), call("import_ygopro_deck", "deck_number" to 7)))
    private val short = Scene(
        "a tier cut short", decks, "deck-lanterns", session = chat(),
        web = (0..5).associate { page(2, it) to lists(list(700 + it, "Lantern Control", lanterns, "Top 8", 64, "${it + 1} days ago"), list(710 + it, "Tide Pool", tides, "Top 8", 64, "${it + 1} days ago")) } +
            mapOf(page(3, 0) to lists(list(801, "Embers", embers, "Winner", 64, "2 days ago"), list(802, "Embers", embers, "Winner", 64, "40 days ago")), page(3, 1) to none, page(4, 0) to (200 to "<html>x</html>")),
        calls = listOf(call("ygopro_tournament_decks"), call("ygopro_field_snapshot"), call("field_profile", "days" to 7)),
    )

    // ---- players and lists by number -----------------------------------------------------------------------------------

    private fun cell(words: String) = "<span class=\"as-tablecell\" role=\"gridcell\">$words</span>"
    private fun row(href: String, vararg cells: String, rest: String = "") = "<a class=\"tournament_table_row\" role=\"row\" href=\"$href\">" + cells.joinToString("") { cell(it) } + "$rest</a>"
    private fun search(words: String) = "$SITE/tournaments/player-search/?search=$words"
    private val career = "<h1>An Example's Tournament Results</h1><p>Nationality: <span class=\"country-flag\" title=\"Sweden\">x</span></p><b><abbr>Tier 3+</abbr> events:</b> 1st x2<div class=\"tournament_table_header\"></div>" +
        row("/deck/lanterns-901", "2026-09-27", "Winner", "Winter Cup", rest = "<span class=\"badge\">Lantern</span><span class=\"badge\">Tide</span>") + row("/tournament/winter-9", "2026-05-01", "Top 8", "Spring Cup", rest = "<span class=\"badge\">Embers</span>") + row("/tournament/9", "2025-05-01", "Top 8", "Old Cup")
    private val deckPage = "<meta property=\"og:url\" content=\"$SITE/deck/lanterns-901\"><script>var deckname = \"Lanterns, \\\"at last\\\"\"; var maindeckjs = '[\"900000001\",\"900000001\",\"900000006\",\"912345678\"]'; var extradeckjs = '[\"900000008\"]'; var sidedeckjs = '[]';</script><p>Tournament: Winter Cup &ndash; September 27th 2026</p><p>Placement: Winner</p><p>Creator: An Example</p>"

    private val people = Scene(
        "players and their lists", decks, "deck-lanterns", webs, session = chat(),
        web = now + mapOf(
            search("an+example") to (200 to row("/tournaments/by-player/An+Example", "An Example", "2026") + row("/tournaments/by-player/An+Example+Jr", "An Example Jr", "2025")), search("an") to (200 to (1..26).joinToString("") { row("/tournaments/by-player/An+$it", "An Example $it", "2026") }),
            search("only") to (200 to career), search("nobody") to (200 to "<p>Tournament players matching 'nobody':</p> No results."), search("new") to (200 to "<h1>All new</h1>"), search("empty") to (200 to row("/tournaments/by-player/Empty", "Empty", "2026")), search("moved") to (200 to row("/tournaments/by-player/Moved", "Moved", "2026")),
            "$SITE/tournaments/by-player/An+Example" to (200 to career), "$SITE/tournaments/by-player/Empty" to (200 to "<h1>Empty</h1><div class=\"tournament_table_header\"></div>"), "$SITE/tournaments/by-player/Moved" to (200 to "<h1>Moved</h1>"),
            "$SITE/deck/901" to (200 to deckPage), "$SITE/deck/902" to (200 to "<h1>Not Found</h1>"), "$SITE/deck/903" to (200 to "<h1>A deck</h1>"), "$SITE/deck/904" to (200 to deckPage.replace("900000006", "99999999999")),
        ),
        calls = badly("ygopro_player") + badly("ygopro_deck") + badly("import_ygopro_deck", "web_id" to "web-1") + listOf(
            call("ygopro_player", "name" to "an example"), call("ygopro_player", "name" to "an example", "archetype" to "lantern"), call("ygopro_player", "name" to "an"), call("ygopro_player", "name" to "only"), call("ygopro_player", "name" to "nobody"), call("ygopro_player", "name" to "new"), call("ygopro_player", "name" to "empty"), call("ygopro_player", "name" to "moved"),
            call("ygopro_deck", "deck_number" to 901), call("ygopro_deck", "deck_number" to 902), call("ygopro_deck", "deck_number" to 903), call("ygopro_deck", "deck_number" to 904),
            call("import_ygopro_deck", "deck_number" to 901), call("import_ygopro_deck", "deck_number" to 901, "name" to "Mine now", "web_id" to "web-1", "share" to 14, "share_source" to "tops"), call("import_ygopro_deck", "deck_number" to 901, "web_id" to "web-9"), call("import_ygopro_deck", "deck_number" to 902),
            call("ygopro_tournament_decks"), call("import_ygopro_deck", "deck_number" to 204),
        ),
    )

    // ---- the field ---------------------------------------------------------------------------------------------------

    private val field = Scene(
        "the field", decks + Kept("deck-empty", "Empty", Deck(emptyList(), codes(8), emptyList()), null, BEGAN), "deck-lanterns", session = chat(), banlists = banlists, web = now,
        calls = badly("ygopro_field_snapshot", "top" to "all") + badly("field_profile", "top" to "all") + badly("field_compare", "strategy" to 4) + listOf(
            call("ygopro_field_snapshot", "weighting" to " Results ", "top" to 3, "tier" to 1), call("ygopro_field_snapshot", "format" to "genesys"), call("ygopro_field_snapshot", "format" to "ocg"), call("ygopro_field_snapshot", "tier" to 4, "days" to 7), call("ygopro_field_snapshot", "as_of" to "never"),
            call("field_profile", "weighting" to "results"), call("field_compare", "strategy" to " tide "), call("field_compare", "deck_id" to "deck-tide"), call("field_compare", "deck_id" to "deck-field", "weighting" to "results"), call("field_compare", "deck_id" to "deck-gone"), call("field_compare", "deck_id" to "deck-empty"),
            call("ygopro_deck", "deck_number" to 301),
        ),
    )
    /** Two windows on one page, most of it in the older, so that both are read from it whatever the day. */
    private val trend = Scene(
        "a trend", decks, "deck-lanterns", session = chat(), banlists = banlists,
        web = mapOf(
            page(4, 0) to lists(list(1, "Lantern Control", lanterns, "Winner", 64, "2 days ago"), list(2, "Lantern Control", lanterns, "Top 8", 64, "3 days ago"), list(3, "Tide Pool", tides, "Top 8", 64, "50 days ago"), list(4, "Tide Pool", tides, "Winner", 64, "52 days ago"), list(5, "Embers", embers, "Top 4", 64, "60 days ago"), list(6, "Long ago", embers, "Top 4", 64, "3 years ago")),
            page(3, 0) to none,
        ),
        calls = listOf(call("ygopro_field_snapshot", "tier" to 4, "trend" to true), call("ygopro_deck", "deck_number" to 5), call("ygopro_field_snapshot", "tier" to 4, "trend" to true, "format" to "genesys"), call("ygopro_field_snapshot", "tier" to 4, "trend" to true, "days" to 7)),
    )
    private val illegal = Scene(
        "a field nobody may play", decks, "deck-lanterns", session = chat(), web = mapOf(page(4, 0) to lists(list(1, "Archives", codes(5, 5), "1st", 64, "1 day ago"))),
        calls = listOf(call("ygopro_field_snapshot", "tier" to 4), call("field_profile", "tier" to 4)),
    )

    private fun kept(day: String, format: DeckFormat, lists: List<TournamentDeck>): Pair<String, String> {
        val s = FieldSnapshot.of(BEGAN, format, 2, 45, day, lists)
        return "field/archive/${FieldArchive.name(s)}" to FieldSnapshot.encode(s)
    }
    private fun top(number: Int, name: String, main: List<com.kaiharimoto.mastertool.core.model.CardId>, format: DeckFormat = DeckFormat.TCG) = TournamentDeck(number, name, "Winter Cup", "Top 8", 90, null, format, 400, 2, Deck(main, codes(8), codes(7)), "$SITE/deck/$number", day = "2025-04-02")
    private val archive = mapOf(
        kept("2025-04-15", DeckFormat.TCG, listOf(top(1, "Lantern Control", lanterns), top(2, "One Warden", codes(1, 2, 2, 6)), top(3, "Tide Pool", tides))), kept("2025-02-15", DeckFormat.TCG, listOf(top(4, "Snares", codes(7, 7, 1, 2)))),
        kept("2025-04-15", DeckFormat.GENESYS, listOf(top(5, "Points", lanterns, DeckFormat.GENESYS))), "field/archive/notes.txt" to "x",
    )
    private val formats = Scene(
        "a past format", decks, "deck-lanterns", session = chat(), banlists = banlists, files = archive,
        calls = badly("past_format", "date" to 5) + listOf(
            call("past_format", "date" to "2025-04-15"), call("past_format", "date" to " 2025-05-20 "), call("past_format", "date" to "2025-02-01", "deck_id" to "deck-tide"), call("past_format", "date" to "2019-01-01"), call("past_format", "date" to "2999-01-01"), call("past_format", "date" to "2025-04-20", "format" to "genesys"), call("past_format", "date" to "2025-04-20", "format" to "ocg"),
            call("past_format", "date" to "2025-04-20", "deck_id" to "deck-gone"),
            call("field_profile", "as_of" to "2025-04-15"), call("ygopro_field_snapshot", "as_of" to "2025-04-15"), call("field_compare", "as_of" to "2025-04-15"), call("field_profile", "as_of" to "2025-02-15"), call("field_profile", "as_of" to "2025-04-15", "format" to "genesys"),
        ),
    )
    private val analysed = Scene(
        "decks in numbers", decks, "deck-lanterns", session = chat(), calls = badly("analyze_deck", "deck_id" to listOf(1)) + listOf(call("analyze_deck", "deck_id" to "deck-tide"), call("analyze_deck", "deck_id" to "deck-gone")),
    )
    private val inGenesys = Scene("the meta of Genesys", decks, "deck-lanterns", session = chat(), settings = NeuePreferences(genesys = true, genesysCap = 100), web = now, calls = listOf(call("analyze_deck"), call("ygopro_tournament_decks"), call("past_format", "date" to "2025-04-20")))
    private val inOcg = Scene("the meta of the OCG", listOf(Kept("deck-lanterns", "Lanterns", Deck(lanterns, emptyList(), emptyList()), grouped, BEGAN)), "deck-lanterns", session = chat(), format = Format.OCG, web = now, calls = listOf(call("analyze_deck"), call("ygopro_tournament_decks")))

    val scenes = listOf(reading, past, busy, short, people, field, trend, illegal, formats, analysed, inGenesys, inOcg)
}
