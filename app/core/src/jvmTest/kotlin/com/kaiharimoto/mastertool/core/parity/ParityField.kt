package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.meta.CardCopies
import com.kaiharimoto.mastertool.core.ai.meta.CardRatio
import com.kaiharimoto.mastertool.core.ai.meta.FieldArchive
import com.kaiharimoto.mastertool.core.ai.meta.FieldBuilder
import com.kaiharimoto.mastertool.core.ai.meta.FieldLegality
import com.kaiharimoto.mastertool.core.ai.meta.FieldProfiles
import com.kaiharimoto.mastertool.core.ai.meta.FieldShares
import com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot
import com.kaiharimoto.mastertool.core.ai.meta.Opens
import com.kaiharimoto.mastertool.core.ai.meta.StrategyRatios
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.remote.DeckFormat
import com.kaiharimoto.mastertool.core.remote.PlayerPages
import com.kaiharimoto.mastertool.core.remote.TournamentDeck
import com.kaiharimoto.mastertool.core.remote.TournamentDecks
import com.kaiharimoto.mastertool.core.search.CardIndex
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.2b, the field, from tournament results.
 *
 * field-lists: a page of lists read, and a list's date, age and weight.
 * player-pages: the site's pages of players and of one deck, read off their HTML, and a player's name as it is typed.
 * field-strategies: lists grouped into strategies, those no longer legal left out, and what the field interrupts with and sides.
 * strategy-ratios: a strategy's lists card by card with a list beside them, the list most agree on, and the strategy a deck is most like.
 * field-store: the field as it is kept on a device, and the name a day's is kept under.
 *
 * Cards, events and lists are made up. A double is its raw bits in hexadecimal. One a logarithm or a power had a part in (a
 * list's weight, and every share, mean, chance and likeness weighed by it) is written `near`, for the last digit is each
 * system's own; the runner declares the tolerance. What is decided from one, and the words that round it, are exact.
 */
internal object ParityField {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("field-lists", "com.kaiharimoto.mastertool.core.remote.TournamentDecks", lists()),
        ParityLane("player-pages", "com.kaiharimoto.mastertool.core.remote.PlayerPages", players()),
        ParityLane("field-store", "com.kaiharimoto.mastertool.core.ai.meta: FieldSnapshot, StoredList, FieldArchive (day, whole, name)", store()),
        ParityLane("strategy-ratios", "com.kaiharimoto.mastertool.core.ai.meta.StrategyRatios", ratios()),
        ParityLane("field-strategies", "com.kaiharimoto.mastertool.core.ai.meta: FieldBuilder, FieldShares.weigher, FieldLegality.check, FieldProfiles", strategies()),
    )

    private fun ask(op: String, put: JsonObjectBuilder.() -> Unit): JsonObject = buildJsonObject { put("op", op); put() }
    private fun strings(list: List<String?>): JsonArray = buildJsonArray { list.forEach { add(it?.let(::JsonPrimitive) ?: JsonNull) } }
    private fun bits(x: Double): String = "%016x".format(x.toRawBits())
    private fun near(x: Double): JsonObject = buildJsonObject { put("near", bits(x)) }
    private fun cards(ids: List<CardId>): String = ids.joinToString(" ") { "${it.value}" }

    /** Every field of a list, in their order. */
    private fun said(d: TournamentDeck): JsonArray = strings(listOf("${d.number}", d.name, d.event, d.placement, d.players?.toString(), d.pilot, d.format.name, "${d.daysAgo}", "${d.tier}", cards(d.deck.main), cards(d.deck.extra), cards(d.deck.side), d.url, d.date, d.day))

    /** The lanes read from other people's words, for [ParityStir]. */
    fun stirred(): List<ParityLane> = lanes().filter { it.name != "field-strategies" && it.name != "strategy-ratios" }

    // -- lists -----------------------------------------------------------------------------------------------------

    private fun lists(): List<ParityCase> = buildList {
        val whole = """{"deckNum":12,"deck_name":" Lantern Parade ","tournamentName":" Winter Cup ","tournamentPlacement":"Top 8","tournamentPlayerCount":128,"tournamentPlayerName":" A. Player ","format":"TCG Meta Decks","submit_date":"3 days ago","main_deck":"[\"1\",\"1\",\"2\"]","extra_deck":"[\"5\"]","side_deck":"[\"7\",\" 8 \"]","pretty_url":"lantern-parade-12","deck_description":"<p>Tournament: Winter Cup &ndash; September 27th 2026</p>"}"""
        val bodies = listOf(
            "[$whole]", "[]", "", "  ", "{}", "<html>\n  <b>not</b>   here</html>", "null", "[1, null, \"x\", [], {}]", "[{\"deckNum\":1}]", "[{\"deckNum\":\"7\",\"main_deck\":\"[1,2,\\\"x\\\",null,3.5,\\\"4\\\"]\"}]",
            "[{\"deckNum\":\" 8 \",\"main_deck\":[1,2]},{\"deckNum\":9,\"main_deck\":\"[1]\",\"deck_name\":\"null\",\"deck_excerpt\":\"1st / Harbour Open / x\",\"format\":\"ocg\",\"tournamentPlacement\":\" \"}]",
            "[{\"deckNum\":10,\"main_deck\":\"[1]\",\"deck_excerpt\":\" No slash \",\"format\":\"Genesys and OCG\",\"tournamentPlayerCount\":\" 64 \",\"submit_date\":null,\"extra_deck\":\"nonsense\",\"side_deck\":\"{}\"}]",
            "[{\"deckNum\":11,\"main_deck\":\"[]\"},{\"deckNum\":\"x\",\"main_deck\":\"[1]\"},{\"deckNum\":13,\"main_deck\":\"[2]\",\"tournamentPlayerCount\":\"many\",\"pretty_url\":\"\"}]", "[{deckNum:14,main_deck:\"[3]\",deck_name:\"Unquoted\"}]", "[$whole", "x".repeat(300), "[{\"deckNum\":99999999999,\"main_deck\":\"[1]\"}]",
            "\t<html>\u000bin\u000crows\r\r\nof\t \tit", "[{\"deckNum\":\" 15 \",\"main_deck\":\"[\\\" 1 \\\",2]\",\"deck_name\":null,\"tournamentPlayerCount\":\" 64 \"}]",
        )
        add(ParityCase("pages read", ask("parse") { put("bodies", strings(bodies)) }, buildJsonArray {
            bodies.forEach { b -> add(runCatching { TournamentDecks.parse(b, 3) }.fold({ all -> buildJsonArray { all.forEach { add(said(it)) } } }, { e -> buildJsonObject { put("throws", e.message) } })) }
        }))
        val described = listOf(
            null, "", "<p>Tournament: Winter Cup \u2013 September 27th 2026</p>", "<P> tournament:Cup &ndash; 27 September 2026</P>", "<p>Tournament: A \u2013 B \u2013 Sept. 27, 2026</p>", "<p>Notes</p><p>\nTournament:\n A <b>big</b> cup &#8211; <i>Oct 3rd</i>, 2026 </p>", "<p>Tournament: Cup - May 1 2026</p>",
            "<p>Tournament: Cup \u2013 some day</p>", "<p>Tournament: Cup \u2013 May 1 2026", "Tournament: Cup \u2013 May 1 2026</p>", "<p>Tournament: Cup &#x2013; May 1st 2026</p>", "<p>Tournament: Cup &amp; Co &ndash;&nbsp;May 1st 2026</p>", "<p>Tournament: Cup &bogus; \u2013 May 1st 2026</p>", "<p>Tournament: &#99999999999; \u2013 May 1st, 2026</p>", "<p>Tournament: <> \u2013 May 1st 2026</p>", "<p><p>Tournament: x \u2013 May 2 2026</p>", "<p>Tournament: \u2013 May 2 2026</p>",
            "<p>Tournament: A <b>big</b> cup &#8211; <i>May</i> 3rd, 2026</p>", "<p>Tournament: x \u2013 May 1 2026 &#3a2; &#; &#x; &#X41; &#x41; &#65; &#x1f600; &#4294967296; &#x4g; &lt;&gt;&quot;&hellip; &AMP; a > b < c <i> d</p>", "<p>Notes of the day \u2013 May 9 2026</p><p>Tournament: x \u2013 May 2 2026</p>", "<pre>Tournament: x \u2013 May 9 2026</p><p>Tournament: y \u2013 May 2 2026</p>",
            "<p>Tournament: x </pre> \u2013 May 2 2026</p>", "<p>Tournament: x \u2013 May 2 2026</p><p>y \u2013 May 3 2026</p>", "<p>Tournament: Cup \u2013May 1 2026</p>", "<p>Tournament: Cup \u2013 \u00a0May 1 2026</p>", "<p>Tournament:</p>", "<p>Tournament: x \u2013\u000bMay 1 2026</p>", "<p>\u000c\r\tTournament: x \u2013 <a href='/x'>May</a> 1 2026</p>", "<p>",
        )
        add(ParityCase("an event's date", ask("dates") { put("said", strings(described)) }, strings(described.map(TournamentDecks::eventDate))))
        val days = listOf(
            null, " ", "September 27th 2026", "Sept. 27, 2026", "27 September 2026", "27th Sep, 2026", "sep 27 2026", "SEPTEMBER 27TH, 2026", "Sept.27 2026", "September 27th2026", "September 271 2026", "September 27 20261", "February 29th 2024", "February 29th 2026", "February 31 2026", "Octember 3 2026", "Marchish 3rd 2026", "xSeptember 3 2026",
            "on 3 May, 2026 or June 4th 2026", "0 May 2026", "May 0 2026", "May 32 2026", "2026-09-27", "May 2026", "3 2026", "13 May 5 2026", "May 5 2026a", "May 5 2026.", "5 May. 2026", "5 May., 2026", "5May 2026", "5st May 2026", "12 3 May 2026", "\u00e9May 5 2026", "_May 5 2026", "1 Jan 0001", "June  7th ,  2026", "June 7th,\n2026", "Dec 31 9999", "2nd May 2026", "22ND may 2026", "May 1 20x6 or June 2 2026", "May 1 2026x or June 2 2026", "May 5 2026 is the day", "May 1  2026\u000b", "May\u000c1\r2026", "123 May 2026", "Ma 1 2026", "M\u00e4y 1 2026",
        )
        add(ParityCase("a day read", ask("days") { put("said", strings(days)) }, strings(days.map(TournamentDecks::eventDay))))
        val ages = listOf(null, "", "today", "8 hours ago", "1 minute ago", "Just now", "Yesterday", "3 days ago", "1 week ago", "2 Months ago", "1 year ago", "a week ago", "an year ago", "  a month ago", "days ago", "3 fortnights ago", "12", "99999999999 days ago", "a 99999999999 days", "two days ago", "-4 days", "10 weeks and 3 days ago", "\u0663 days ago", "seconds", "99999999 years", "about days ago", "another week ago", "about 1 week ago", "1 minute", "a second ago", "an hour ago", "a year and a day")
        ParityStir.documents("lists", listOf("[$whole]")).chunked(20).forEachIndexed { i, some -> add(ParityCase("shaken pages, ${i + 1}", ask("parse") { put("bodies", strings(some)) }, buildJsonArray {
            some.forEach { b -> add(runCatching { TournamentDecks.parse(b, 3) }.fold({ all -> buildJsonArray { all.forEach { add(said(it)) } } }, { e -> buildJsonObject { put("throws", e.message) } })) }
        })) }
        val marks = listOf("<p>", "</p>", "Tournament:", " \u2013 ", "&ndash;", "&#8211;", "&#x2013;", "&amp;", "<b>", "May 1st 2026", "Sept.", "2 October, 2025", "&", ";", "<", ">")
        ParityStir.texts("dates", described.filterNotNull(), marks).chunked(20).forEachIndexed { i, some -> add(ParityCase("shaken dates, ${i + 1}", ask("dates") { put("said", strings(some)) }, strings(some.map(TournamentDecks::eventDate)))) }
        ParityStir.texts("days", days.filterNotNull(), marks + listOf("th", "31", "Feb", " 2026", ",")).chunked(20).forEachIndexed { i, some -> add(ParityCase("shaken days, ${i + 1}", ask("days") { put("said", strings(some)) }, strings(some.map(TournamentDecks::eventDay)))) }
        ParityStir.texts("ages", ages.filterNotNull(), listOf("day", "week", "a ", "an ", "3", "ago", "yesterday")).chunked(20).forEachIndexed { i, some -> add(ParityCase("shaken ages, ${i + 1}", ask("ages") { put("said", strings(some)) }, strings(some.map { "${TournamentDecks.daysAgo(it)}" }))) }
        add(ParityCase("how long ago", ask("ages") { put("said", strings(ages)) }, strings(ages.map { "${TournamentDecks.daysAgo(it)}" })))
        val places = listOf("Winner", "1st", "1st Place", "first", "First Place", "21st", "winners", "Runner-Up", "Runner up", "runners", "2nd", "22nd", "Finalist", "Top 4", "Top 48", "3rd", "4th", "13th", "Top 8", "Top 80", "Top 16", "Top 32", "Top 64", "", "TOP 8", "semi_top 4", "(top 4)", "Top  8", "3rd/4th", "Top 16 \u00e91st")
        add(ParityCase("what a placement says", ask("places") { put("said", strings(places)) }, strings(places.map { bits(TournamentDecks.placementWeight(it)) })))
        val sizes = listOf(null, -5, 0, 1, 4, 5, 16, 32, 33, 64, 65, 100, 128, 500, 1000, 1781, 1782, 1783, 5000, 2147483647)
        add(ParityCase("what a size says", ask("sizes") { put("said", strings(sizes.map { it?.toString() })) }, JsonArray(sizes.map { near(TournamentDecks.sizeWeight(it)) })))
    }

    // -- players ---------------------------------------------------------------------------------------------------

    /** What each page reads as: the players found, the career, the deck (its number 7), and whether it says that there is nobody. */
    private fun read(html: String, landed: String): JsonArray = buildJsonArray {
        fun said(e: Throwable) = buildJsonObject { put("throws", e.message) }
        add(buildJsonArray { PlayerPages.search(html).forEach { add(strings(listOf(it.name, it.country, it.lastSeen, it.path))) } })
        add(runCatching { PlayerPages.readCareer(html, landed) }.fold({ c ->
            if (c == null) JsonNull else buildJsonArray {
                add(c.name); add(c.country); add(strings(c.tally))
                add(buildJsonArray { c.results.forEach { r -> add(buildJsonArray { add(r.date); add(r.placement); add(r.event); add(strings(r.archetypes)); add(r.deckNumber?.toString()); add(r.url) }) } })
            }
        }, ::said))
        add(runCatching { PlayerPages.readDeck(html, landed, 7) }.fold({ d -> if (d == null) JsonNull else said(d) }, ::said))
        add(buildJsonArray { add(PlayerPages.noMatches(html)); add(PlayerPages.notFound(html, landed)) })
    }

    private fun players(): List<ParityCase> = buildList {
        fun cell(words: String) = "<span class=\"as-tablecell\" role=\"gridcell\">$words</span>"
        fun row(href: String, vararg cells: String, rest: String = "") = "<a class=\"tournament_table_row\" role=\"row\" href=\"$href\">\n${cells.joinToString("\n") { cell(it) }}$rest</a>"
        val flag = "<span class=\"country-flag flag-se\" title=\"Sweden\">\ud83c\uddf8\ud83c\uddea</span>"
        val found = "<p>Tournament players matching 'an':</p>" + row("/tournaments/by-player/An+Example", "$flag An Example", "September 27th 2026") + row("/tournaments/by-player/An+Other", "<span class=\"country-flag\" title=\"Unknown country\">\u2753</span> An &amp; Other", "May 1st 2025") + row("/deck/x-9", "No player", "x") + row("/tournaments/by-player/Bare")
        val badge = "<span class=\"badge badge-ygoprodeck\"><img src=\"x\">Lantern</span><span class=\"badge\">Marsh &amp; Choir</span><span class=\"badge\">Lantern</span><img class=\"archetype-tournament-img\" src=\"y\" title=\"Glass &quot;Heron&quot;\">"
        val career = "<h1 class=\"x\">An  Example's Tournament Results</h1><p>Nationality: $flag</p><b><abbr title=\"t\">Tier 3+</abbr> events:</b> 1st x2, Top 8 x1<br><b><abbr>Tier 1</abbr> events:</b> none<div class=\"tournament_table_header\"></div>" +
            row("/deck/lantern-parade-735623", "2026-09-27", "Winner", "Winter <b>Cup</b> &ndash; Harbour", rest = badge) + row("/tournament/winter-9", "2026-05-01", "Top 8", "Spring Cup") + row("https://elsewhere.example/deck/12/", "2025-01-01", "Top 4", "Old Cup", "more") + row("/deck/99999999999", "2025", "x", "y") + row("/deck/1", "two", "cells")
        val deck = "<meta property=\"og:url\" content=\"https://ygoprodeck.com/deck/lantern-7\"><script>var deckname = \"Lantern \\\"Parade\\\" \\u00e9 \\ud83d\\ude00 a\\tb &amp; co\";\nvar maindeckjs = '[\"1\",\"1\",\"2\"]'; var extradeckjs='[\"5\"]';\nvar sidedeckjs = '[]';</script><p>Tournament: Winter Cup &ndash; September 27th 2026</p><p>Placement:\n Top 8</p><p>Creator: <a href=\"x\">An Example</a></p><p>Category: Genesys Meta Decks</p>"
        val pages = listOf(
            found, found.replace("An Example", "\u00c9l\u00e9a \ud835\udc00"), "<p>Tournament players matching 'x':</p>\n No results.", "<p>players matching</p><b>No results</b>", "", "x", "<h1>Not Found</h1>", "<h1> not  <b>found</b></h1>", "<h1>Somebody</h1>",
            career, career.replace("'s Tournament", "\u2019s Tournament"), career.replace("Sweden", "UNKNOWN"), career.replace("Nationality:", ""), career.replace("as-tablecell", "a-cell"), career.replace("tournament_table_row", "row"), "<h1>A B Tournament Results</h1><div class=\"tournament_table_header\"></div>",
            deck, deck.replace("Genesys", "OCG"), deck.replace("Category", "Kind"), deck.replace("&ndash; September 27th 2026", ""), deck.replace("Tournament:", "Event:").replace("Placement", "Place").replace("Creator", "By"), deck.replace("var deckname", "var name").replace("og:url", "og:title"),
            deck.replace("\"1\"", "\"99999999999\""), deck.replace("maindeckjs = '[\"1\",\"1\",\"2\"]'", "maindeckjs = '[]'"), deck.replace("maindeckjs", "decklist"), deck.replace("sidedeckjs = '[]'", "sidedeckjs = '4294967296'"), deck.replace("Lantern \\\"Parade\\\" \\u00e9 \\ud83d\\ude00 a\\tb &amp; co", " "),
            row("/tournaments/by-player/x", "$flag", "today") + row("/tournaments/by-player/y", "\u2013 !", "today"), deck.replace(" &ndash; ", "\u2013"), deck.replace(" &ndash; ", "\u2013Harbour \u2013 "),
        )
        fun ask(pages: List<Pair<String, String>>, name: String) = ParityCase(name, ask("pages") { put("pages", buildJsonArray { pages.forEach { (html, landed) -> add(strings(listOf(html, landed))) } }) }, buildJsonArray { pages.forEach { (html, landed) -> add(read(html, landed)) } })
        add(ask(pages.map { it to "" } + (career to "https://ygoprodeck.com/not-found/") + (career to "https://ygoprodeck.com/tournaments/by-player/An+Example"), "pages read"))
        val marks = listOf("<a class=\"tournament_table_row\" href=\"/deck/a-1\">", "</a>", cell(""), "<h1>", "</h1>", "Tournament Results", "'s", "&amp;", "&#8211;", " \u2013 ", "\\u0041", "\\", "\"", "'", "<p>", "</p>", "Unknown", "Not Found", "9999999999", "\n", "players matching", "No results")
        ParityStir.texts("players", listOf(found, career, deck), marks).chunked(10).forEachIndexed { i, some -> add(ask(some.map { it to "" }, "shaken pages of players, ${i + 1}")) }
        val names = listOf(
            "An Example" to "An Example", "example an" to "An  EXAMPLE", "ex mple" to "An Example", "xample" to "An Example", "" to "An Example", "an" to null, "Jos\u00e9 \u0141uk" to "jose luk", "JOS\u00c9" to "Jos\u00e9", "\u0110\u1ed7 \u1ef4" to "do y", " a\tb  c " to "a b c", "\u0130" to "i\u0307", "a+b&c%" to "a+b&c%",
            "\u5c71\u7530 -_.~" to "\u5c71\u7530 -_.~", "/deck/9" to "x", "http://x" to "x", "\ud83d\ude00 x" to "x", "stra\u00dfe" to "strasse", "\u1ea1\u1ea3\u1ebb\u1ec9\u1ecf\u1ee7\u1ef5" to "aaeiouy", "\u0149\u0127\u0135\u0137\u013a\u0155\u0175\u017a\u0165" to "nhjklrwzt",
        )
        add(ParityCase("names", ask("names") { put("names", buildJsonArray { names.forEach { (q, n) -> add(strings(listOf(q, n))) } }) }, buildJsonArray { names.forEach { (q, n) -> add(buildJsonArray { add(PlayerPages.names(q, n)); add(PlayerPages.fold(q)); add(PlayerPages.playerPath(q)); add(PlayerPages.encodeWord(q)); add(PlayerPages.absolute(q)) }) } }))
    }

    // -- strategies ------------------------------------------------------------------------------------------------

    private val TRAP = "(Quick Effect): You can discard this card; negate that effect."
    internal val POOL: List<Card> = (1..60).map { n ->
        val text = when {
            n % 9 == 0 -> TRAP
            n % 9 == 4 -> "When a card is activated: You can negate the activation, and if you do, destroy it."
            else -> "A made-up card. It does nothing."
        }
        Card(
            CardId(n), "Card $n", if (n in 41..50) "Fusion Monster" else "Effect Monster", if (n in 41..50) "fusion" else "effect", description = text,
            tcgBanStatus = when (n) { 7 -> BanStatus.FORBIDDEN; 8 -> BanStatus.LIMITED; 9 -> BanStatus.SEMI_LIMITED; else -> BanStatus.UNLIMITED },
            ocgBanStatus = if (n == 12) BanStatus.FORBIDDEN else BanStatus.UNLIMITED,
            alternateIds = if (n <= 5) listOf(CardId(1000 + n)) else emptyList(),
        )
    }

    /** A made-up field: [n] lists of a few engines, hybrids of them and staples, by a small sum so both sides make the same. */
    internal fun field(n: Int, seed: Int): List<TournamentDeck> {
        var x = seed
        fun next(most: Int): Int { x = (x * 1103515245 + 12345) and 0x7fffffff; return (x shr 8) % most }
        val places = listOf("Winner", "Runner-Up", "Top 4", "Top 8", "Top 16", "Top 32", "Top 64")
        return (0 until n).map { i ->
            val engine = next(4)
            val other = if (next(4) == 0) next(4) else engine
            fun three(card: Int) = List(1 + next(3)) { CardId(if (card <= 5 && next(2) == 0) 1000 + card else card) }
            val main = (0 until 7).flatMap { k -> three((if (k < 4) engine else other) * 8 + k + 1) } + (33..36).filter { next(5) > 0 }.flatMap(::three) + (0 until next(4)).flatMap { three(37 + next(4)) }
            val extra = (0 until 1 + next(5)).map { CardId(41 + (engine * 2 + next(4)) % 10) }
            val side = (0 until next(6)).flatMap { three(51 + next(10)) }
            val name = listOf("Lantern Parade", "Marsh Choir", "Glass Heron", "Tin Orchard")[engine] + if (other != engine) " and Company" else if (next(3) == 0) " Midrange" else ""
            val day = if (next(3) == 0) null else "2026-0${1 + next(9)}-1${next(9)}"
            TournamentDeck(next(n * 4), name, " Cup ${next(5)}", places[next(places.size)], if (next(4) == 0) null else 8 + next(900), null, DeckFormat.TCG, next(60), 1 + next(4), Deck(main, extra, side), "", null, day)
        }
    }

    internal fun json(d: TournamentDeck): JsonArray = said(d)
    private fun copies(c: List<CardCopies>): JsonArray = JsonArray(c.map { JsonArray(listOf(JsonPrimitive("${it.card.value}"), near(it.share), near(it.mean))) })
    private fun opens(o: Opens): JsonArray = JsonArray(listOf(o.one5, o.two5, o.one6, o.two6).map(::near))

    private fun strategies(): List<ParityCase> = buildList {
        val index = CardIndex.build(POOL)
        fun list(number: Int, name: String, main: List<Int>, placement: String = "Top 8", players: Int? = 64, side: List<Int> = emptyList(), event: String = "Cup $number", ago: Int = 5) =
            TournamentDeck(number, name, event, placement, players, null, DeckFormat.TCG, ago, 2, Deck(main.map(::CardId), emptyList(), side.map(::CardId)), "", null, null)
        val fields = listOf(
            "none" to emptyList(), "one list" to listOf(list(1, "Alone", listOf(1, 1, 1, 2, 9))), "the same list twice" to List(2) { list(1, "Twins", listOf(1, 2, 3, 13)) },
            "empty lists" to listOf(list(1, "", emptyList()), list(2, " ", emptyList())), "nothing alike" to (1..6).map { list(it, "Deck $it", listOf(it * 3, it * 3 + 1, it * 3 + 2), side = listOf(51, 52)) },
            "names" to listOf("Bell and Lamp Rite", "Marsh bell AND lamp rite", "Lamp Rite of Bell and").mapIndexed { i, n -> list(i, n, listOf(1, 2, 3, 4)) }, "short names" to listOf("Ox A", "Ox B", "Ox B").mapIndexed { i, n -> list(i, n, listOf(1, 2, 3, 4)) },
            "a bridge" to listOf(list(1, "A", (1..8).toList(), "Winner"), list(2, "AB", (1..5).toList() + (21..24), "Top 4"), list(3, "B", (21..28).toList(), "Top 8"), list(4, "BA", (21..25).toList() + (1..3), "Top 16"), list(5, "A", (1..7).toList() + 30, "Top 32")),
            "illegal ones" to listOf(list(1, "Forbidden", listOf(7)), list(2, "Two of one", listOf(8, 8)), list(3, "Over three sections", listOf(9, 9), side = listOf(9)), list(4, "Four", listOf(1, 1001, 1, 1001)), list(5, "Unknown", List(9) { 4000 }), list(6, "Fine", listOf(1, 1, 1001, 8, 9, 9, 12))),
            "a name of four letters shared" to listOf("Bell One", "Two Bell").mapIndexed { i, n -> list(i, n, listOf(1, 2, 3, 4)) }, "a name of three" to listOf("Box Two", "One Box").mapIndexed { i, n -> list(i, n, listOf(1, 2, 3, 4)) }, "two spaces in every name" to listOf("Lantern  Rite A", "B Lantern  Rite").mapIndexed { i, n -> list(i, n, listOf(1, 2, 3, 4)) },
            "one event's many" to (1..8).map { list(it, "Deck", listOf(1, 2, 3), listOf("Winner", "Runner-Up", "Top 4", "Top 4", "Top 8")[(it - 1).coerceAtMost(4)], if (it == 1) null else 200, event = " The CUP ", ago = -3) } + list(20, "Other", listOf(11, 12, 13), "Top 8", 1000, event = "the cup", ago = 60),
            "a name with two spaces in it" to listOf(list(1, " Alone  Again ", listOf(1, 2, 3))),
            "a word in two cases" to listOf(list(1, "The Bell rite", listOf(1, 2, 3, 4)), list(2, "bell Rite of Marsh", listOf(1, 2, 3, 4))),
            "one event said two ways" to listOf(list(1, "Deck", listOf(1, 2, 3), "Winner", 200, event = " The CUP "), list(2, "Deck", listOf(1, 2, 3), "Top 8", null, event = "the cup"), list(3, "Other", listOf(11, 12, 13), "Top 8", 1000, event = "a cup")),
            "a side in two printings" to listOf(list(1, "Deck", listOf(1, 2, 3), side = listOf(1, 1001, 2, 1005)), list(2, "Deck", listOf(1, 2, 3), side = listOf(1001, 5))),
            // The winner's list lacks a card the other two hold, and wins all the same: a result breaks what is all but a tie.
            "the best result, a shade less like the rest" to listOf(list(1, "Deck", (101..400).toList(), "Winner", 1000), list(2, "Deck", (100..400).toList(), "Top 64", 4), list(3, "Deck", (100..400).toList(), "Top 64", 4)),
            // Cards in every one of sixty lists count for the least a card can, which is just enough to make one strategy of them.
            "a hundred cards everyone plays" to (1..60).map { list(it, "Deck", (101..200).toList() + if (it <= 30) 1 else 2) },
            "a small field" to field(12, 7), "a field" to field(40, 11), "a big field" to field(150, 23), "another" to field(60, 101),
        )
        for ((what, decks) in fields) {
            fun put(op: String, more: JsonObjectBuilder.() -> Unit = {}) = ask(op) { put("decks", buildJsonArray { decks.forEach { add(json(it)) } }); more() }
            for (budget in listOf(false, true)) {
                val weigh = if (budget) FieldShares.weigher(decks, FieldShares.Weighting.BUDGET) else FieldShares.weigher(decks, FieldShares.Weighting.RESULTS)
                for (known in listOf(true, false).filter { it || !budget }) {
                    val cards: (CardId) -> Card? = if (known) index::byId else FieldBuilder.AS_PRINTED
                    val top = if (decks.size > 100) 3 else 12
                    val clusters = FieldBuilder.build(decks, top, cards, weigh)
                    val profile = FieldProfiles.of(clusters, cards, weigh)
                    add(ParityCase("$what, ${if (budget) "by event" else "by result"}${if (known) "" else ", as printed"}", put("build") { put("budget", budget); put("known", known); put("top", top) }, buildJsonObject {
                        put("weights", JsonArray(decks.map { near(weigh(it)) }))
                        put("clusters", buildJsonArray { clusters.forEach { c -> add(strings(listOf(c.name, "${c.share}", c.decks.joinToString(" ") { "${it.number}" }, "${c.representative.number}", cards(c.core)))) } })
                        put("profiles", buildJsonArray { profile.strategies.forEach { s -> add(buildJsonArray { add(strings(listOf(s.name, "${s.share}", "${s.lists}"))); add(opens(s.opens)); add(copies(s.handTraps)); add(copies(s.negates)); add(copies(s.side)) }) } })
                        put("field", opens(profile.field)); put("interaction", copies(profile.interaction())); put("sided", copies(profile.sided()))
                    }))
                }
            }
            for (format in Format.entries) add(ParityCase("$what, legal in the ${format.name}", put("legal") { put("format", format.name) }, FieldLegality.check(decks, index::byId, format).let { r ->
                buildJsonObject { put("kept", r.kept.joinToString(" ") { "${it.number}" }); put("dropped", strings(r.dropped.map { "${it.deck.number} ${it.card.id.value} ${it.copies} ${it.limit}" })) }
            }))
        }
        add(ParityCase("the pool", ask("pool") {}, strings(POOL.map { "${it.id.value}~${it.name}~${it.type}~${it.frameType}~${it.description}~${it.tcgBanStatus}~${it.ocgBanStatus}~${cards(it.alternateIds)}" })))
    }

    // -- a deck against its strategy -------------------------------------------------------------------------------

    private fun ratios(): List<ParityCase> = buildList {
        val index = CardIndex.build(POOL)
        fun list(number: Int, main: List<Int>, extra: List<Int> = emptyList(), side: List<Int> = emptyList(), placement: String = "Top 8", players: Int? = 64) =
            TournamentDeck(number, "Deck $number", "Cup $number", placement, players, null, DeckFormat.TCG, 5, 2, Deck(main.map(::CardId), extra.map(::CardId), side.map(::CardId)), "", null, null)
        fun of(main: List<Int>, extra: List<Int> = emptyList(), side: List<Int> = emptyList()) = Deck(main.map(::CardId), extra.map(::CardId), side.map(::CardId))
        val whole = (1..20).flatMap { listOf(it, it, it) }
        val sets = listOf(
            Triple("none", emptyList(), of(listOf(1, 1, 2))), Triple("one list", listOf(list(1, listOf(1, 1, 1, 2, 9), listOf(41), listOf(51, 51))), of(listOf(1, 1001, 3), listOf(42), listOf(51))),
            Triple("two counts as common", listOf(list(1, listOf(1, 1, 1, 2)), list(2, listOf(1, 1, 2, 2))), of(listOf(1, 2, 2, 2))), Triple("a printing of its own", listOf(list(1, listOf(1, 1001, 2)), list(2, listOf(1001, 1002, 1002))), of(listOf(1001, 1, 1, 2))),
            // Events of four: their weight is the least there is, no logarithm's, so one list in ten is a tenth on every system.
            Triple("half the lists", listOf(list(1, listOf(1, 2, 2)), list(2, listOf(1, 3))), of(listOf(2, 4))), Triple("a tenth of the lists", (1..10).map { list(it, listOf(1, 1) + if (it == 4) listOf(7) else emptyList(), players = 4) }, of(listOf(7, 1), emptyList(), listOf(8))),
            Triple("results weigh", listOf(list(1, listOf(1, 1, 5), placement = "Winner", players = 900), list(2, listOf(1, 6)), list(3, listOf(1, 6), placement = "Top 64", players = 8)), of(listOf(1, 5, 6))),
            Triple("a whole Main Deck", listOf(list(1, whole, (41..50) + (41..45), (51..55).flatMap { listOf(it, it, it) }), list(2, whole.take(45), (41..48).toList(), whole.take(12))), of(whole.take(40))),
            Triple("more than one of a section's cards elsewhere", List(3) { list(it, listOf(1, 1, 2, 2, 2, 3), emptyList(), listOf(1, 1, 2, 3, 3, 3)) }, of(listOf(1, 1, 1), emptyList(), listOf(2))),
            Triple("a card past a section's most", listOf(list(1, listOf(1), emptyList(), (1..14).toList() + listOf(20, 20, 20)), list(2, listOf(1), emptyList(), (1..14).toList())), of(listOf(1))),
            Triple("a field", field(40, 11), field(1, 3)[0].deck), Triple("another field", field(60, 101), field(1, 17)[0].deck),
        )
        fun json(d: Deck?): JsonElement = d?.let { strings(listOf(cards(it.main), cards(it.extra), cards(it.side))) } ?: JsonNull
        for ((what, lists, yours) in sets) for (mine in listOf(yours, null)) for (known in listOf(true, false)) for (none in if (known && mine != null) listOf(false, true) else listOf(false)) {
            val resolve: (CardId) -> Card? = if (known) index::byId else FieldBuilder.AS_PRINTED
            val r = StrategyRatios.of("Made-up", lists, mine, resolve) { if (none) -1.0 else it.weight }
            fun said(rows: List<CardRatio>) = strings(rows.map { "${it.section.name} ${it.card.value}" })
            add(ParityCase("$what${if (mine == null) ", no list beside" else ""}${if (known) "" else ", as printed"}${if (none) ", no weight" else ""}", ask("ratios") { put("decks", buildJsonArray { lists.forEach { add(json(it)) } }); put("yours", json(mine)); put("known", known); put("none", none) }, buildJsonObject {
                put("rows", JsonArray(r.rows.map { JsonArray(listOf(JsonPrimitive("${it.section.name} ${it.card.value} ${it.mode} ${it.yours} ${StrategyRatios.line(it, r.lists)}"), near(it.share), near(it.mean))) })); put("missing", said(r.missing)); put("counts", said(r.counts)); put("techs", said(r.techs))
                put("consensus", json(r.consensus())); put("row", r.of(CardId(1), DeckSection.SIDE)?.let { JsonPrimitive("${it.mode} ${it.yours}") } ?: JsonNull)
            }))
        }
        for ((what, decks) in listOf("nothing" to emptyList(), "a field" to field(40, 11), "a big field" to field(150, 23), "one strategy" to List(3) { list(it, listOf(1, 2, 3)) })) for (known in listOf(true, false)) {
            val resolve: (CardId) -> Card? = if (known) index::byId else FieldBuilder.AS_PRINTED
            val clusters = FieldBuilder.build(decks, 12, resolve)
            val asked = listOf(of(emptyList()), of(listOf(1, 2, 3)), of(listOf(99))) + field(6, 71).map { it.deck }
            add(ParityCase("most like, $what${if (known) "" else ", as printed"}", ask("closest") { put("decks", buildJsonArray { decks.forEach { add(json(it)) } }); put("asked", buildJsonArray { asked.forEach { add(json(it)) } }); put("known", known) }, buildJsonArray {
                asked.forEach { d -> add(StrategyRatios.closest(clusters, d, resolve)?.let { (c, x) -> JsonArray(listOf(JsonPrimitive(clusters.indexOf(c)), near(x))) } ?: JsonNull) }
            }))
        }
    }

    // -- the store -------------------------------------------------------------------------------------------------

    private fun store(): List<ParityCase> = buildList {
        val decks = field(3, 5) + TournamentDeck(9, "Named", "Cup", "Top 8", 12, "Someone", DeckFormat.OCG, 2, 3, Deck(listOf(CardId(1))), "https://example.com/deck/9", "May 1st 2026", "2026-05-01")
        for ((read, format) in listOf(0L to DeckFormat.TCG, 1_782_000_000_000L to DeckFormat.OCG, -1L to DeckFormat.GENESYS, 951_782_400_000L to DeckFormat.TCG, 253_402_300_799_999L to DeckFormat.TCG)) {
            val s = FieldSnapshot.of(read, format, 2, 45, null, decks)
            add(ParityCase("kept, read at $read", ask("keep") { put("at", read); put("format", format.name); put("decks", buildJsonArray { decks.forEach { add(json(it)) } }) }, buildJsonObject {
                put("text", FieldSnapshot.encode(s)); put("name", FieldArchive.name(s)); put("whole", FieldSnapshot.encode(FieldArchive.whole(s, decks.drop(2)))); put("back", buildJsonArray { s.decks().forEach { add(json(it)) } })
            }))
        }
        val texts = listOf(
            "", "{}", "[]", "null", """{"readAt":1,"format":"TCG","tier":2,"days":45}""", """{"readAt":1,"format":"tcg","tier":2,"days":45,"asOf":"2025-03-12T00:00","more":true}""", """{"readAt":"1","format":"X","tier":2,"days":45,"asOf":"soon"}""", """{"readAt":1,"format":"TCG","tier":2}""", """{"readAt":1.5,"format":"TCG","tier":2,"days":45}""",
            """{"readAt":1,"format":"TCG","tier":2,"days":45,"lists":[{"number":1,"name":"a","event":"b","placement":"c"}]}""", """{"readAt":1,"format":"TCG","tier":2,"days":45,"lists":[{"number":1,"name":"a","event":"b","placement":"c","format":"NONE","players":null,"main":[1,"2"],"else":{}}]}""", """{"readAt":1,"format":"TCG","tier":2,"days":45,"lists":[{"number":1}]}""", """{"readAt":1,"format":"TCG","tier":2,"days":45,"lists":null}""", """{readAt:1,"format":"TCG","tier":2,"days":45}""",
        ) + listOf(
            // The ends of years, of leap days, of centuries and of the calendar's own four hundred years, before 1970 and after.
            10956L, 10957L, 11015L, 11016L, 11017L, 47540L, 47541L, 47542L, -719468L, -719469L, -719528L, -573372L, -573371L, -682945L, -682944L, -682943L, -718008L, -718007L, -718006L, -146098L, -146097L, -1L, 1L, 58L, 59L, 60L, 364L, 365L, 789L, 790L, 1460L, 1461L, 19722L, 19723L, 19782L, 19783L, 2932896L, 2932897L, 157113L, 157112L, 157114L, 120530L, 120529L, 84006L, 84005L,
        ).map { """{"readAt":${it * 86_400_000},"format":"TCG","tier":2,"days":45}""" }
        val shaken = ParityStir.documents("fields", texts.filter { it.length > 60 } + FieldSnapshot.encode(FieldSnapshot.of(1_782_000_000_000L, DeckFormat.TCG, 2, 45, null, decks)))
        for ((i, some) in (listOf(texts) + shaken.chunked(20)).withIndex()) add(ParityCase(if (i == 0) "read back" else "shaken fields, $i", ask("read") { put("texts", strings(some)) }, buildJsonArray {
            some.forEach { t -> add(FieldSnapshot.decode(t)?.let { s -> buildJsonObject { put("text", FieldSnapshot.encode(s)); put("name", FieldArchive.name(s)); put("decks", buildJsonArray { s.decks().forEach { add(json(it)) } }) } } ?: JsonNull as JsonElement) }
        }))
    }
}
