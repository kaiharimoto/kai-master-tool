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
 * captured from the live site (September 2026) and trimmed.
 */
class YgoProDeckPlayersTest {
    private val search = """<div id="tournament_table" style="width: 100%" class="as-table" role="grid"> <div id="tournament_table_header" class="as-tablerow" role="row"> <span class="as-tablecell" role="columnheader">Player</span> <span class="as-tablecell" role="columnheader">Last Appearance</span> </div> <a class="tournament_table_row as-tablerow even" role="row" href="/tournaments/by-player/Matthew+Cane" target="_blank"> <span class="as-tablecell" role="gridcell"> <span class="country-flag" title="United Kingdom" alt="United Kingdom">🇬🇧</span> Matthew Cane </span> <span class="as-tablecell" role="gridcell"><b>Sep 27, 2026</b></span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/tournaments/by-player/Matthew+Cane" target="_blank"> <span class="as-tablecell" role="gridcell"> <span class="country-flag unknown" title="Nationality unknown" alt="Nationality unknown">🇺🇳</span> Matthew Cane </span> <span class="as-tablecell" role="gridcell"><b>Jan 11, 2025</b></span> </a> </div> </div>"""

    private val player = """<h1 class="mt-5">Matthew Cane's Tournament Results</h1> <p>Tournament results and decklists from Matthew Cane's Yu-Gi-Oh! tournament career.</p> <div class="container-card mb-3"> <div class="d-flex flex-column flex-lg-row p-3" style="gap: 16px;"> <span> <b>Nationality:</b> <span class="country-flag" title="United Kingdom" alt="United Kingdom">🇬🇧</span> United Kingdom </span> <span> <b><abbr title="Tier 2 events are Regional Qualifiers">Tier 2</abbr> events:</b> 13 tops (Wins: 1) </span> </div> </div> <div id="tournament_table" style="width: 100%" class="as-table" role="grid"> <div id="tournament_table_header" class="as-tablerow" role="row"> <span class="as-tablecell" role="columnheader">Date</span> <span class="as-tablecell" role="columnheader">Placement</span> <span class="as-tablecell" role="columnheader">Tournament</span> <span class="as-tablecell" role="columnheader">Archetypes</span> <span class="as-tablecell" role="columnheader">Deck Price</span> </div> <a class="tournament_table_row as-tablerow even" role="row" href="/deck/ignister-maliss-735623" data-deckurl="/deck/ignister-maliss-735623" target="_blank"> <span class="as-tablecell" role="gridcell">Sep 27, 2026</span> <span class="as-tablecell" role="gridcell"><b>Top 4</b></span> <span class="as-tablecell" role="gridcell">Chelmsford WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/21848500.jpg">Maliss</span><span><img class="archetype-tournament-img" src="https://images.ygoprodeck.com/images/cards_cropped/30118811.jpg" title="@Ignister" alt="@Ignister"></span> </div> </span> <span class="as-tablecell" role="gridcell"> $304.49 </span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/deck/ignister-maliss-735622" data-deckurl="/deck/ignister-maliss-735622" target="_blank"> <span class="as-tablecell" role="gridcell">Sep 26, 2026</span> <span class="as-tablecell" role="gridcell"><b>Runner-Up</b></span> <span class="as-tablecell" role="gridcell">Folkestone WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/21848500.jpg">Maliss</span><span><img class="archetype-tournament-img" src="https://images.ygoprodeck.com/images/cards_cropped/30118811.jpg" title="@Ignister" alt="@Ignister"></span> </div> </span> <span class="as-tablecell" role="gridcell"> $304.49 </span> </a> <a class="tournament_table_row as-tablerow even" role="row" href="/tournament/chichester-wcq-regional-4971" target="_blank"> <span class="as-tablecell" role="gridcell">Sep 6, 2026</span> <span class="as-tablecell" role="gridcell"><b>Top 8</b></span> <span class="as-tablecell" role="gridcell">Chichester WCQ Regional</span> <span class="as-tablecell" role="gridcell"> <div class="d-flex align-content-start flex-wrap arch-link"> <span class="badge badge-ygoprodeck"><img class="tournament-badge-img-crop" src="https://images.ygoprodeck.com/images/cards_cropped_200/22912101.jpg">Blitzclique</span><span><img class="archetype-tournament-img" src="https://images.ygoprodeck.com/images/cards_cropped/34909328.jpg" title="Ryzeal" alt="Ryzeal"></span> </div> </span> <span class="as-tablecell" role="gridcell"> </span> </a> </div>"""

    private val deck = """<meta property="og:url" content="https://ygoprodeck.com/deck/ignister-maliss-735623"/>
<p>Category: Tournament Meta Decks (TCG)</p>
<p>Creator: Matthew Cane</p><p>Tournament: Chelmsford WCQ Regional &ndash; September 27th 2026</p><p>Placement: Top 4</p>
var maindeckjs = '["64865","32061192","69272449","96676583","96676583","96676583","20938824","20938824","20938824","3723262","30118811","30118811","30118811","18789533","42141493","42141493","42141493","14558128","14558128","14558128","59438930","59438930","94145021","94145021","33854624","6637331","60242223","68337209","68337209","93453053","1475311","1475311","25311006","73628505","75500286","10045474","10045474","40366667","40366667","40366667","94722358","57111661"]'
var extradeckjs = '["21848500","68059897","52698008","32995276","5043010","24842059","39138610","86066372","37458564","7594154","27519978","4993187","29301450","9763474","45112597"]'
var sidedeckjs = '["84192580","84192580","84192580","27204311","27204311","72656408","72656408","93453053","4227096","4227096","4227096","24224830","6325660","6325660","8264361"]'
var deckname = "@Ignister Maliss""""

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
    private val redesigned = """<h1 class="mt-5">Matthew Cane's Tournament Results</h1> <div class="results-grid"><div class="result-card"><time>Sep 27, 2026</time> Top 4 · Chelmsford WCQ Regional</div></div>"""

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
        assertEquals(42, PlayerPages.readDeck(deck, "https://ygoprodeck.com/deck/735623", 735623)!!.deck.main.size)
        val changed = assertFailsWith<PlayerPages.LayoutChanged> { PlayerPages.readDeck("<h1>@Ignister Maliss</h1><script>const main = []</script>", "https://ygoprodeck.com/deck/735623", 735623) }
        assertTrue("changed its layout" in changed.message!!)

        val source = YgoProDeckDecks(
            HttpClientFactory.create(
                MockEngine { request ->
                    val url = request.url.toString()
                    when {
                        "search=zzqxjvwk" in url -> respond(nobody, HttpStatusCode.OK)
                        "search=matthew" in url -> respond(redesigned.replace("Matthew Cane's Tournament Results", "Player Search Results"), HttpStatusCode.OK)
                        "by-player/Nobody" in url -> respond("", HttpStatusCode.SeeOther, io.ktor.http.headersOf(io.ktor.http.HttpHeaders.Location, "/not-found/"))
                        "by-player/Matthew" in url -> respond(redesigned, HttpStatusCode.OK)
                        "/not-found" in url -> respond(notFound, HttpStatusCode.OK)
                        "/deck/1" in url -> respond("", HttpStatusCode.Found, io.ktor.http.headersOf(io.ktor.http.HttpHeaders.Location, "/not-found/"))
                        else -> respond("", HttpStatusCode.NotFound)
                    }
                },
            ),
            clock = { 0L },
        )
        assertEquals(emptyList(), source.players("zzqxjvwk qqzzv").getOrThrow(), "the site said nobody")
        assertTrue(source.players("matthew").exceptionOrNull() is PlayerPages.LayoutChanged, "a search page without its table")
        assertNull(source.career("Nobody").getOrThrow(), "a missing player is the Not Found page")
        assertTrue(source.career("Matthew Cane").exceptionOrNull() is PlayerPages.LayoutChanged)
        assertNull(source.deck(1).getOrThrow(), "a missing deck is the Not Found page")
    }

    @Test
    fun theSearchListsEachPlayerWithWhereTheyAreFrom() {
        val found = PlayerPages.search(search)
        assertEquals(2, found.size)
        assertEquals("Matthew Cane", found[0].name)
        assertEquals("United Kingdom", found[0].country)
        assertEquals("Sep 27, 2026", found[0].lastSeen)
        assertEquals("/tournaments/by-player/Matthew+Cane", found[0].path)
        assertNull(found[1].country, "nationality unknown is no country")
        assertTrue(PlayerPages.search("<p>No players found</p>").isEmpty())
    }

    @Test
    fun aPlayersPageIsEveryResultAndTheListsItLinks() {
        val career = PlayerPages.career(player)!!
        assertEquals("Matthew Cane", career.name)
        assertEquals("United Kingdom", career.country)
        assertEquals(listOf("Tier 2 events: 13 tops (Wins: 1)"), career.tally)
        assertEquals(3, career.results.size)
        val first = career.results[0]
        assertEquals("Sep 27, 2026", first.date)
        assertEquals("Top 4", first.placement)
        assertEquals("Chelmsford WCQ Regional", first.event)
        assertEquals(listOf("Maliss", "@Ignister"), first.archetypes)
        assertEquals(735623, first.deckNumber)
        assertEquals("https://ygoprodeck.com/deck/ignister-maliss-735623", first.url)
        assertEquals("Runner-Up", career.results[1].placement)
        val noList = career.results[2]
        assertNull(noList.deckNumber, "a top recorded without a list")
        assertEquals(listOf("Blitzclique", "Ryzeal"), noList.archetypes)
    }

    @Test
    fun aDecksOwnPageIsItsList() {
        val d = PlayerPages.deckPage(deck, 735623)!!
        assertEquals("@Ignister Maliss", d.name)
        assertEquals("Matthew Cane", d.pilot)
        assertEquals("Chelmsford WCQ Regional", d.event)
        assertEquals("September 27th 2026", d.date)
        assertEquals("Top 4", d.placement)
        assertEquals(DeckFormat.TCG, d.format)
        assertEquals(42, d.deck.main.size)
        assertEquals(15, d.deck.extra.size)
        assertEquals(15, d.deck.side.size)
        assertEquals(CardId(64865), d.deck.main.first())
        assertEquals("https://ygoprodeck.com/deck/ignister-maliss-735623", d.url)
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
        assertEquals("/tournaments/by-player/Matthew+Cane", PlayerPages.playerPath(" Matthew  Cane "))
        assertEquals("/tournaments/by-player/Nguy%E1%BB%85n+Vi%E1%BB%87t", PlayerPages.playerPath("Nguyễn Việt"))
        assertEquals(735623, PlayerPages.numberOf("https://ygoprodeck.com/deck/ignister-maliss-735623"))
        assertEquals(735623, PlayerPages.numberOf("/deck/735623/"))
        assertEquals(12, PlayerPages.numberOf("12"))
        assertNull(PlayerPages.numberOf("/tournament/chichester-wcq-regional-4971"))
        assertTrue(PlayerPages.names("matthew cane", "Matthew Cane"))
        assertTrue(PlayerPages.names("cane", "Matthew Cane"))
        assertTrue(PlayerPages.names("nguyen viet", "Nguyễn Hoàng Việt"))
        assertTrue(!PlayerPages.names("alex cane", "Matthew Cane"))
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
        assertEquals(2, source.players("matthew cane").getOrThrow().size)
        assertEquals("https://ygoprodeck.com/tournaments/player-search/?search=matthew+cane", asked.last())
        assertEquals(3, source.career("Matthew Cane").getOrThrow()!!.results.size)
        assertEquals("https://ygoprodeck.com/tournaments/by-player/Matthew+Cane", asked.last())
        assertEquals(42, source.deck(735623).getOrThrow()!!.deck.main.size)
        assertEquals("https://ygoprodeck.com/deck/735623", asked.last())
        source.career("/tournaments/by-player/Matthew+Cane")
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
