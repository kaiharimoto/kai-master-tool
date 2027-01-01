package com.kaiharimoto.mastertool.core.remote

import com.kaiharimoto.mastertool.core.model.CardId
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpStatusCode
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A player's lists on YGOPRODeck (1.0.59): the deck API cannot filter by player, so the site's
 * own pages are read — its player search, the player's results, and a deck's page — each
 * captured from the live site (September 2026) and trimmed; the people, the events and the lists in them are made up.
 */
class YgoProDeckPlayersTest {
    private val search = """<div id="tournament_table" style="width: 100%" class="as-table" role="grid"> <div id="tournament_table_header" class="as-tablerow" role="row"> <span class="as-tablecell" role="columnheader">Player</span> <span class="as-tablecell" role="columnheader">Last Appearance</span> </div> <a class="tournament_table_row as-tablerow even" role="row" href="/tournaments/by-player/Rowan+Hale" target="_blank"> <span class="as-tablecell" role="gridcell"> <span class="country-flag" title="United Kingdom" alt="United Kingdom">🇬🇧</span> Rowan Hale </span> <span class="as-tablecell" role="gridcell"><b>Sep 27, 2026</b></span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/tournaments/by-player/Rowan+Hale" target="_blank"> <span class="as-tablecell" role="gridcell"> <span class="country-flag unknown" title="Nationality unknown" alt="Nationality unknown">🇺🇳</span> Rowan Hale </span> <span class="as-tablecell" role="gridcell"><b>Jan 11, 2025</b></span> </a> </div> </div>"""

    private val player = """<h1 class="mt-5">Rowan Hale's Tournament Results</h1> <p>Tournament results and decklists from Rowan Hale's Yu-Gi-Oh! tournament career.</p> <div class="container-card mb-3"> <div class="d-flex flex-column flex-lg-row p-3" style="gap: 16px;"> <span> <b>Nationality:</b> <span class="country-flag" title="United Kingdom" alt="United Kingdom">🇬🇧</span> United Kingdom </span> <span> <b><abbr title="Tier 2 events are Regional Qualifiers">Tier 2</abbr> events:</b> 13 tops (Wins: 1) </span> </div> </div> <div id="tournament_table" style="width: 100%" class="as-table" role="grid"> <div id="tournament_table_header" class="as-tablerow" role="row"> <span class="as-tablecell" role="columnheader">Date</span> <span class="as-tablecell" role="columnheader">Placement</span> <span class="as-tablecell" role="columnheader">Tournament</span> <span class="as-tablecell" role="columnheader">Archetypes</span> <span class="as-tablecell" role="columnheader">Deck Price</span> </div> <a class="tournament_table_row as-tablerow even" role="row" href="/deck/lantern-parade-900002" data-deckurl="/deck/lantern-parade-900002" target="_blank"> <span class="as-tablecell" role="gridcell">Sep 27, 2026</span> <span class="as-tablecell" role="gridcell"><b>Top 4</b></span> <span class="as-tablecell" role="gridcell">Example WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/900000001.jpg">Lanterns</span><span><img class="archetype-tournament-img" src="https://images.ygoprodeck.com/images/cards_cropped/900000002.jpg" title="Parades" alt="Parades"></span> </div> </span> <span class="as-tablecell" role="gridcell"> $304.49 </span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/deck/lantern-parade-900001" data-deckurl="/deck/lantern-parade-900001" target="_blank"> <span class="as-tablecell" role="gridcell">Sep 26, 2026</span> <span class="as-tablecell" role="gridcell"><b>Runner-Up</b></span> <span class="as-tablecell" role="gridcell">Another WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/900000001.jpg">Lanterns</span><span><img class="archetype-tournament-img" src="https://images.ygoprodeck.com/images/cards_cropped/900000002.jpg" title="Parades" alt="Parades"></span> </div> </span> <span class="as-tablecell" role="gridcell"> $304.49 </span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/tournament/third-wcq-regional-4971" target="_blank"> <span class="as-tablecell" role="gridcell">Sep 6, 2026</span> <span class="as-tablecell" role="gridcell"><b>Top 8</b></span> <span class="as-tablecell" role="gridcell">Third WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/900000003.jpg">Newts</span><span><img class="archetype-tournament-img" src="https://images.ygoprodeck.com/images/cards_cropped/900000004.jpg" title="Reeds" alt="Reeds"></span> </div> </span> <span class="as-tablecell" role="gridcell"> </span> </a> </div>"""

    private val deck = """<meta property="og:url" content="https://ygoprodeck.com/deck/lantern-parade-900002"/>
<p>Category: Tournament Meta Decks (TCG)</p>
<p>Creator: Rowan Hale</p><p>Tournament: Example WCQ Regional &ndash; September 27th 2026</p><p>Placement: Top 4</p>
var maindeckjs = '["900000001","900000002","900000003","900000004","900000004","900000004","900000005","900000005","900000005","900000006","900000007","900000007","900000007","900000008","900000009","900000009","900000009","900000010","900000010","900000010","900000011","900000011","900000012","900000012","900000013","900000014","900000015","900000016","900000016","900000017","900000018","900000018","900000019","900000020","900000021","900000022","900000022","900000023","900000023","900000023","900000024","900000025"]'
var extradeckjs = '["900000026","900000027","900000028","900000029","900000030","900000031","900000032","900000033","900000034","900000035","900000036","900000037","900000038","900000039","900000040"]'
var sidedeckjs = '["900000041","900000041","900000041","900000042","900000042","900000043","900000043","900000017","900000044","900000044","900000044","900000045","900000046","900000046","900000047"]'
var deckname = "Lantern Parade""""

    /** A player the search matches alone, whose page the site redirects to: two tiers of tops. The player and the results are made up. */
    private val onlyOne = """<h1 class="mt-5">Robin Vale's Tournament Results</h1> <p>Tournament results and decklists from Robin Vale's Yu-Gi-Oh! tournament career.</p> <div class="container-card mb-3"> <div class="d-flex flex-column flex-lg-row p-3" style="gap: 16px;"> <span> <b>Nationality:</b> <span class="country-flag" title="United States" alt="United States">🇺🇸</span> United States </span> <span> <b><abbr title="Tier 3 events are Yu-Gi-Oh! Championship Series events, National Championships and World Championship Qualifiers.">Tier 3</abbr> events:</b> 1 tops </span> <span> <b><abbr title="Tier 2 events are Regional Qualifiers">Tier 2</abbr> events:</b> 4 tops </span> </div> </div> <div id="tournament_table" style="width: 100%" class="as-table" role="grid"> <div id="tournament_table_header" class="as-tablerow" role="row"> <span class="as-tablecell" role="columnheader">Date</span> <span class="as-tablecell" role="columnheader">Placement</span> <span class="as-tablecell" role="columnheader">Tournament</span> <span class="as-tablecell" role="columnheader">Archetypes</span> <span class="as-tablecell" role="columnheader">Deck Price</span> </div> <a class="tournament_table_row as-tablerow even" role="row" href="/deck/labrynth-123456" data-deckurl="/deck/labrynth-123456" target="_blank"> <span class="as-tablecell" role="gridcell">May 16, 2026</span> <span class="as-tablecell" role="gridcell"><b>Top 8</b></span> <span class="as-tablecell" role="gridcell">Northport WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/2347656.jpg">Labrynth</span> </div> </span> <span class="as-tablecell" role="gridcell"> $161.57 </span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/deck/labrynth-123400" data-deckurl="/deck/labrynth-123400" target="_blank"> <span class="as-tablecell" role="gridcell">Jun 7, 2025</span> <span class="as-tablecell" role="gridcell"><b>Top 8</b></span> <span class="as-tablecell" role="gridcell">Westhaven WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/2347656.jpg">Labrynth</span> </div> </span> <span class="as-tablecell" role="gridcell"> $104.82 </span> </a></div>"""

    /** The player search with no match, captured live (October 2026): the site's own "No results." */
    private val nobody = """<h1 class="mt-5">Player Search Results</h1>

                <form method="GET">
                <input type="text" class="form-control" name="search" value="zzqxjvwk qqzzv" placeholder="Enter (partial) player name...">
                </form>


                <p class="mt-5">Tournament players matching 'zzqxjvwk qqzzv':</p>

                No results.
            </div>"""

    /** Where a player or deck that does not exist is sent (a 303 or 302 to `/not-found/`), captured live. */
    private val notFound = """<div class="info-area">
                <h1 class="mt-5">Not Found</h1>

                <p>The page you were looking for could not be found.</p>"""

    /** A real page with none of what the app reads on it: the site redesigned. */
    private val redesigned = """<h1 class="mt-5">Rowan Hale's Tournament Results</h1> <div class="results-grid"><div class="result-card"><time>Sep 27, 2026</time> Top 4 · Example WCQ Regional</div></div>"""

    @Test
    fun nobodyIsAnAnswerAndAPageTheAppCannotReadIsAnError() = runTest {
        // Red team: a page whose layout changed read as "no such player", for ever.
        assertTrue(PlayerPages.noMatches(nobody))
        assertTrue(!PlayerPages.noMatches(search))
        assertTrue(PlayerPages.notFound(notFound))
        assertTrue(PlayerPages.notFound("", "https://ygoprodeck.com/not-found/"))
        assertTrue(!PlayerPages.notFound(player))
        assertNull(PlayerPages.readCareer(notFound))
        assertEquals(3, PlayerPages.readCareer(player)!!.results.size)
        assertFailsWith<PlayerPages.LayoutChanged> { PlayerPages.readCareer(redesigned) }
        assertFailsWith<PlayerPages.LayoutChanged> { PlayerPages.readCareer("<html><body>Something else</body></html>") }
        // The table there, every row in a shape it cannot read: changed, not empty.
        assertFailsWith<PlayerPages.LayoutChanged> { PlayerPages.readCareer(player.replace("as-tablecell", "cell")) }
        assertNull(PlayerPages.readDeck(notFound, "https://ygoprodeck.com/not-found/", 1))
        assertEquals(42, PlayerPages.readDeck(deck, "https://ygoprodeck.com/deck/900002", 900002)!!.deck.main.size)
        val changed = assertFailsWith<PlayerPages.LayoutChanged> { PlayerPages.readDeck("<h1>Lantern Parade</h1><script>const main = []</script>", "https://ygoprodeck.com/deck/900002", 900002) }
        assertTrue("changed its layout" in changed.message!!)

        val source = YgoProDeckDecks(
            HttpClientFactory.create(
                MockEngine { request ->
                    val url = request.url.toString()
                    when {
                        "search=zzqxjvwk" in url -> respond(nobody, HttpStatusCode.OK)
                        "search=rowan" in url -> respond(redesigned.replace("Rowan Hale's Tournament Results", "Player Search Results"), HttpStatusCode.OK)
                        "by-player/Nobody" in url -> respond("", HttpStatusCode.SeeOther, io.ktor.http.headersOf(io.ktor.http.HttpHeaders.Location, "/not-found/"))
                        "by-player/Rowan" in url -> respond(redesigned, HttpStatusCode.OK)
                        "/not-found" in url -> respond(notFound, HttpStatusCode.OK)
                        "/deck/1" in url -> respond("", HttpStatusCode.Found, io.ktor.http.headersOf(io.ktor.http.HttpHeaders.Location, "/not-found/"))
                        else -> respond("", HttpStatusCode.NotFound)
                    }
                },
            ),
            clock = { 0L },
        )
        assertEquals(emptyList(), source.players("zzqxjvwk qqzzv").getOrThrow(), "the site said nobody")
        assertTrue(source.players("rowan").exceptionOrNull() is PlayerPages.LayoutChanged, "a search page without its table")
        assertNull(source.career("Nobody").getOrThrow(), "a missing player is the Not Found page")
        assertTrue(source.career("Rowan Hale").exceptionOrNull() is PlayerPages.LayoutChanged)
        assertNull(source.deck(1).getOrThrow(), "a missing deck is the Not Found page")
    }

    @Test
    fun theSearchListsEachPlayerWithWhereTheyAreFrom() {
        val found = PlayerPages.search(search)
        assertEquals(2, found.size)
        assertEquals("Rowan Hale", found[0].name)
        assertEquals("United Kingdom", found[0].country)
        assertEquals("Sep 27, 2026", found[0].lastSeen)
        assertEquals("/tournaments/by-player/Rowan+Hale", found[0].path)
        assertNull(found[1].country, "nationality unknown is no country")
        assertTrue(PlayerPages.search("<p>No players found</p>").isEmpty())
    }

    @Test
    fun aPlayersPageIsEveryResultAndTheListsItLinks() {
        val career = PlayerPages.career(player)!!
        assertEquals("Rowan Hale", career.name)
        assertEquals("United Kingdom", career.country)
        assertEquals(listOf("Tier 2 events: 13 tops (Wins: 1)"), career.tally)
        assertEquals(3, career.results.size)
        val first = career.results[0]
        assertEquals("Sep 27, 2026", first.date)
        assertEquals("Top 4", first.placement)
        assertEquals("Example WCQ Regional", first.event)
        assertEquals(listOf("Lanterns", "Parades"), first.archetypes)
        assertEquals(900002, first.deckNumber)
        assertEquals("https://ygoprodeck.com/deck/lantern-parade-900002", first.url)
        assertEquals("Runner-Up", career.results[1].placement)
        val noList = career.results[2]
        assertNull(noList.deckNumber, "a top recorded without a list")
        assertEquals(listOf("Newts", "Reeds"), noList.archetypes)
    }

    @Test
    fun aDecksOwnPageIsItsList() {
        val d = PlayerPages.deckPage(deck, 900002)!!
        assertEquals("Lantern Parade", d.name)
        assertEquals("Rowan Hale", d.pilot)
        assertEquals("Example WCQ Regional", d.event)
        assertEquals("September 27th 2026", d.date)
        assertEquals("Top 4", d.placement)
        assertEquals(DeckFormat.TCG, d.format)
        assertEquals(42, d.deck.main.size)
        assertEquals(15, d.deck.extra.size)
        assertEquals(15, d.deck.side.size)
        assertEquals(CardId(900000001), d.deck.main.first())
        assertEquals("https://ygoprodeck.com/deck/lantern-parade-900002", d.url)
        assertNull(PlayerPages.deckPage("<html>not a deck</html>", 1))
    }

    /** The page is the web's: a name of any length is read or passed over, and takes no more stack than a short one. */
    @Test
    fun aDecksNameOfAnyLengthIsRead() {
        fun page(name: String) = "var deckname = \"$name; var maindeckjs = '[900000001]';"
        val long = "Lantern \\\"x\\\" ".repeat(20_000)
        assertEquals("Lantern \"x\" ".repeat(20_000).trim(), PlayerPages.deckPage(page("$long\""), 7)?.name)
        // With no end to it there is no name.
        assertEquals("Deck 7", PlayerPages.deckPage(page(long), 7)?.name)
    }

    @Test
    fun namesAndAddressesAreReadAsAPersonWritesThem() {
        assertEquals("/tournaments/by-player/Rowan+Hale", PlayerPages.playerPath(" Rowan  Hale "))
        assertEquals("/tournaments/by-player/Nguy%E1%BB%85n+Vi%E1%BB%87t", PlayerPages.playerPath("Nguyễn Việt"))
        assertEquals(900002, PlayerPages.numberOf("https://ygoprodeck.com/deck/lantern-parade-900002"))
        assertEquals(900002, PlayerPages.numberOf("/deck/900002/"))
        assertEquals(12, PlayerPages.numberOf("12"))
        assertNull(PlayerPages.numberOf("/tournament/third-wcq-regional-4971"))
        assertTrue(PlayerPages.names("rowan hale", "Rowan Hale"))
        assertTrue(PlayerPages.names("hale", "Rowan Hale"))
        assertTrue(PlayerPages.names("nguyen viet", "Nguyễn Hoàng Việt"))
        assertTrue(!PlayerPages.names("alex hale", "Rowan Hale"))
        assertEquals("A & B – C", PlayerPages.text("<b>A &amp; B</b> &ndash;  C"))
    }

    @Test
    fun playersAreFetchedThroughTheSamePoliteReader() = runTest {
        val asked = mutableListOf<String>()
        val source = YgoProDeckDecks(
            HttpClientFactory.create(
                MockEngine { request ->
                    val url = request.url.toString()
                    asked += url
                    when {
                        "player-search" in url -> respond(search, HttpStatusCode.OK)
                        "by-player" in url -> respond(player, HttpStatusCode.OK)
                        "/deck/" in url -> respond(deck, HttpStatusCode.OK)
                        else -> respond("", HttpStatusCode.NotFound)
                    }
                },
            ),
            clock = { 0L },
        )
        assertEquals(2, source.players("rowan hale").getOrThrow().size)
        assertEquals("https://ygoprodeck.com/tournaments/player-search/?search=rowan+hale", asked.last())
        assertEquals(3, source.career("Rowan Hale").getOrThrow()!!.results.size)
        assertEquals("https://ygoprodeck.com/tournaments/by-player/Rowan+Hale", asked.last())
        assertEquals(42, source.deck(900002).getOrThrow()!!.deck.main.size)
        assertEquals("https://ygoprodeck.com/deck/900002", asked.last())
        source.career("/tournaments/by-player/Rowan+Hale")
        assertEquals(3, asked.size, "the page is kept an hour")
    }

    @Test
    fun aSearchThatMatchesOnePlayerIsSentToTheirPage() = runTest {
        // kai (1.0.60): Ai looked for a player by the whole name and found nobody. One match,
        // and the site answers with a 303 to the player's page, not a list of one.
        val asked = mutableListOf<String>()
        val source = YgoProDeckDecks(
            HttpClientFactory.create(
                MockEngine { request ->
                    val url = request.url.toString()
                    asked += url
                    when {
                        "player-search" in url -> respond("", HttpStatusCode.SeeOther, io.ktor.http.headersOf(io.ktor.http.HttpHeaders.Location, "/tournaments/by-player/Robin+Vale"))
                        "by-player/Robin+Vale" in url -> respond(onlyOne, HttpStatusCode.OK)
                        else -> respond("", HttpStatusCode.NotFound)
                    }
                },
            ),
            clock = { 0L },
        )
        val found = source.players("robin vale").getOrThrow()
        assertEquals(1, found.size)
        assertEquals("Robin Vale", found[0].name)
        assertEquals("United States", found[0].country)
        assertEquals("/tournaments/by-player/Robin+Vale", found[0].path)
        assertEquals("May 16, 2026", found[0].lastSeen)
        val career = source.career(found[0].path).getOrThrow()!!
        assertEquals(listOf("Tier 3 events: 1 tops", "Tier 2 events: 4 tops"), career.tally)
        assertEquals(listOf(123456, 123400), career.results.map { it.deckNumber })
        assertEquals(listOf("Labrynth"), career.results[0].archetypes)
        assertEquals(2, asked.size, "the redirect's page is kept, not asked for again")
    }
}
