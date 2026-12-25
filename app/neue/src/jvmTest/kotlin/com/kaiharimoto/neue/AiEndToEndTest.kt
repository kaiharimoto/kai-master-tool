package com.kaiharimoto.neue

import com.kaiharimoto.neue.builder.legalityRules
import com.kaiharimoto.neue.platform.Platform
import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.cards.LimitationList
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.TournamentDecks
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.remote.YgoProDeckDecks
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.NeueUpdateChecker
import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.mastertool.ui.DeckFileAccess
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckLayoutState
import com.kaiharimoto.mastertool.ui.update.AppUpdater
import com.kaiharimoto.mastertool.ui.update.InstallOutcome
import com.kaiharimoto.neue.ai.AiDesk
import com.kaiharimoto.neue.ai.guideForPrompt
import com.kaiharimoto.neue.ai.guideBlock
import com.kaiharimoto.neue.ai.memoryRoom
import com.kaiharimoto.neue.ai.standingContext
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.meta.FieldArchive
import com.kaiharimoto.neue.ai.AnthropicBackend
import com.kaiharimoto.neue.art.ArtLibrary
import com.kaiharimoto.neue.builder.NeueDrag
import com.kaiharimoto.neue.prep.Prep
import com.kaiharimoto.neue.shot.DeckShots
import com.kaiharimoto.neue.update.NeueUpdates
import com.kaiharimoto.neue.web.Webs
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.respondError
import io.ktor.http.HttpStatusCode
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.io.File
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.time.LocalDate
import java.util.Properties
import java.util.UUID
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.eval.Puzzles
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.evalRuns
import com.kaiharimoto.neue.ai.startEval
import kotlinx.coroutines.flow.flow
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Ai's tools against the real app, headless: a real [DeckBuilderState], [Webs] and
 * [NeueState] on an in-memory database with a seeded card pool, driven through
 * `AiHost.run` exactly as a model's tool calls are — then the deck's counts, the web,
 * the siding plan, the memory and the settings are read back.
 */
class AiEndToEndTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun holders(): NeueHolders = TestHolders.make(scope)

    private fun input(vararg pairs: Pair<String, Any?>): JsonObject = buildJsonObject {
        pairs.forEach { (k, v) ->
            when (v) {
                is String -> put(k, v)
                is Int -> put(k, v)
                is Boolean -> put(k, v)
                is List<*> -> putJsonArray(k) { v.forEach { e -> add(if (e is JsonObject) e else JsonPrimitive(e.toString())) } }
                is JsonObject -> put(k, v)
                null -> Unit
            }
        }
    }

    private suspend fun NeueHolders.tool(name: String, vararg args: Pair<String, Any?>): Part.ToolResult =
        ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), name, input(*args)))

    @Test
    fun theHarnessWorksNumbersOutAndKeepsAPlan() = runBlocking {
        val h = holders()
        // Three copies at most of a card: a nine-card deck, 3 Ash among them.
        h.tool("new_deck", "name" to "Odds deck", "main" to listOf("3 Ash Blossom & Joyous Spring", "3 Infinite Impermanence", "3 Raigeki"))
        val calc = h.tool("calculate", "expression" to "atleast(40,3,5,1)")
        assertFalse(calc.isError, calc.content)
        assertTrue("0.337" in calc.content, calc.content)
        val odds = h.tool("hand_odds", "cards" to listOf("Ash Blossom & Joyous Spring"), "turn" to "first")
        assertFalse(odds.isError, odds.content)
        assertTrue("95.2381%" in odds.content, "3 of 9 in five cards is 1 − C(6,5)/C(9,5): ${odds.content}")
        val both = h.tool("hand_odds", "cards" to listOf("Ash Blossom & Joyous Spring"), "and_cards" to listOf("Infinite Impermanence"))
        assertTrue("going second" in both.content, both.content)
        val huge = h.tool("hand_odds", "cards" to listOf("Ash Blossom & Joyous Spring"), "deck_size" to 1_001)
        assertTrue(huge.isError && "1,000" in huge.content, huge.content)
        val bad = h.tool("calculate", "expression" to "2 +")
        assertTrue(bad.isError)
        h.tool("todo_write", "items" to listOf("[x] Read the deck", "[>] Work out the odds", "[ ] Suggest cuts"))
        assertEquals(3, h.ai.todos.size)
        val offline = h.tool("web_fetch", "url" to "http://example.com")
        assertTrue(offline.isError, "plain http is refused")

        // Fine Tuning's guide (1.0.48): the open deck's own file, once it is saved.
        val unsaved = h.tool("memory", "action" to "add", "scope" to "guide", "text" to "Game plan: go second.")
        withTimeout(5_000) { while (h.builder.deckId == null) delay(20) }
        val wrote = h.tool("memory", "action" to "add", "scope" to "guide", "text" to "Card roles: [[Ash Blossom & Joyous Spring]] — hand trap.")
        assertFalse(wrote.isError, wrote.content + " / " + unsaved.content)
        val guide = h.ai.files.read("guides/${h.builder.deckId}.md").orEmpty()
        assertTrue("Card roles" in guide, guide)
        val read = h.tool("memory_read", "scope" to "guide")
        assertTrue("hand trap" in read.content, read.content)
    }

    @Test
    fun theBanlistIsAskedByDateAndADeckCheckedAgainstIt() = runBlocking {
        val h = holders()
        // The lists as Yugipedia's pages read; held for this run, so nothing is fetched.
        h.banlists.use(
            Format.TCG,
            BanlistDoc(
                region = Format.TCG,
                lists = listOf(
                    LimitationList(Format.TCG, "January 2025 Lists (TCG)", "2025-01-01", "2025-03-31", mapOf("Pot of Greed" to BanStatus.LIMITED, "Maxx \"C\"" to BanStatus.FORBIDDEN)),
                    LimitationList(Format.TCG, "April 2025 Lists (TCG)", "2025-04-01", null, mapOf("Pot of Greed" to BanStatus.FORBIDDEN, "Maxx \"C\"" to BanStatus.FORBIDDEN, "Raigeki" to BanStatus.FORBIDDEN, "Not A Card" to BanStatus.LIMITED)),
                ),
                checked = System.currentTimeMillis(),
            ),
        )
        val feb = h.tool("banlist", "date" to "2025-02-01", "region" to "tcg")
        assertFalse(feb.isError, feb.content)
        assertTrue("January 2025 Lists (TCG) — the TCG Forbidden & Limited list, in force 1 Jan 2025 – 31 Mar 2025" in feb.content, feb.content)
        assertTrue("<untrusted source=\"Yugipedia: January 2025 Lists (TCG)\">" in feb.content && "Limited (1): Pot of Greed" in feb.content, feb.content)
        assertTrue("CC BY-SA" in feb.content && "yugipedia.com/wiki/January_2025_Lists_(TCG)" in feb.content, feb.content)
        // Today's by default, the names the pool lacks said.
        val now = h.tool("banlist")
        assertTrue("April 2025 Lists (TCG)" in now.content && "Not matched to a card in the app's pool (1): Not A Card" in now.content, now.content)

        val card = h.tool("banlist", "card" to "pot of greed", "date" to "2025-05-01")
        assertTrue("Pot of Greed on 1 May 2025: Forbidden on the April 2025 Lists (TCG)" in card.content, card.content)
        assertTrue("- Limited from 1 Jan 2025 until 1 Apr 2025 (January 2025 Lists (TCG))" in card.content, card.content)
        val moved = h.tool("banlist", "date" to "2025-05-01", "compare_to" to "2025-02-01")
        assertTrue("- Raigeki: Unlimited → Forbidden" in moved.content && "- Pot of Greed: Limited → Forbidden" in moved.content, moved.content)
        assertFalse("Maxx" in moved.content, "unchanged is not a change")
        assertTrue(h.tool("banlist", "date" to "May 2025").isError)
        assertTrue(h.tool("banlist", "date" to "2024-01-01").isError, "before the first list kept")
        assertTrue(h.tool("banlist", "region" to "md").isError, "tcg or ocg")

        // validate_deck as of a day: the list in force then.
        h.tool("new_deck", "name" to "Old format", "main" to listOf("3 Raigeki", "Ash Blossom & Joyous Spring"))
        val may = h.tool("validate_deck", "as_of" to "2025-05-01")
        assertTrue("TCG on 1 May 2025 (the April 2025 Lists (TCG)" in may.content, may.content)
        assertTrue("Raigeki is Forbidden on the April 2025 Lists (TCG), deck has 3." in may.content, may.content)
        val feb2 = h.tool("validate_deck", "as_of" to "2025-02-01")
        assertFalse("Raigeki is" in feb2.content, feb2.content)
        assertFalse("Raigeki is" in h.tool("validate_deck").content, "today's pool has Raigeki unlimited")
        assertTrue(h.tool("validate_deck", "as_of" to "1999-01-01").isError)

        // "Odds as of the March list": the copies that list forbids are out of the deck first.
        val today = h.tool("hand_odds", "cards" to listOf("Raigeki"))
        assertTrue("(3 in 4)" in today.content, today.content)
        val may2 = h.tool("hand_odds", "cards" to listOf("Ash Blossom & Joyous Spring"), "as_of" to "2025-05-01")
        assertFalse(may2.isError, may2.content)
        assertTrue("(1 in 1)" in may2.content, may2.content)
        assertTrue("on the April 2025 Lists (TCG) (Yugipedia, CC BY-SA): taken out first: 3 × Raigeki." in may2.content, may2.content)
        val feb3 = h.tool("hand_odds", "cards" to listOf("Raigeki"), "as_of" to "2025-02-01")
        assertTrue("every copy allowed." in feb3.content && "(3 in 4)" in feb3.content, feb3.content)
        val gone = h.tool("hand_odds", "cards" to listOf("Raigeki"), "as_of" to "2025-05-01")
        assertTrue("(0 in 1)" in gone.content, "a forbidden card is a chance of nothing, said as such: " + gone.content)

        // The builder checks a chosen day (1.1.1): its list, named, and validate_deck reads the same.
        h.builder.rules = h.legalityRules(h.neue.prefs.copy(legalAsOf = "2025-05-01"), Format.TCG)
        assertEquals("TCG on 1 May 2025, by the April 2025 Lists (TCG)", h.builder.rulesInForce.words())
        assertTrue(h.builder.validation.errors.any { it.message == "Raigeki is Forbidden on the April 2025 Lists (TCG), deck has 3." }, h.builder.validation.errors.toString())
        val asBuilder = h.tool("validate_deck")
        assertTrue("in TCG on 1 May 2025, by the April 2025 Lists (TCG)" in asBuilder.content && "Raigeki is Forbidden" in asBuilder.content, asBuilder.content)
        // Genesys: no list, so Raigeki is fine.
        h.builder.rules = h.legalityRules(h.neue.prefs.copy(genesys = true), Format.TCG)
        assertTrue(h.builder.validation.errors.none { "Raigeki" in it.message }, h.builder.validation.errors.toString())
        assertTrue("Genesys, 100 points" in h.tool("validate_deck").content)
        h.builder.rules = h.legalityRules(h.neue.prefs, Format.TCG)
        assertEquals("TCG", h.builder.rulesInForce.words())
    }

    @Test
    fun aPastFormatIsCheckedInTheFormatAskedNotTheBuilders() = runBlocking {
        // The red team's R10: past_format built its rules from the builder's format whatever was asked, and handed the list's
        // name (Yugipedia's page title) to Ai outside its envelope.
        val h = holders()
        val now = System.currentTimeMillis()
        h.banlists.use(
            Format.TCG,
            BanlistDoc(region = Format.TCG, lists = listOf(LimitationList(Format.TCG, "April 2025 Lists (TCG)", "2025-04-01", null, mapOf("Raigeki" to BanStatus.FORBIDDEN))), checked = now),
        )
        h.banlists.use(
            Format.OCG,
            BanlistDoc(region = Format.OCG, lists = listOf(LimitationList(Format.OCG, "April 2025 Lists (OCG)", "2025-04-01", null, mapOf("Pot of Greed" to BanStatus.FORBIDDEN))), checked = now),
        )
        h.tool("new_deck", "name" to "Old format", "main" to listOf("3 Raigeki", "Ash Blossom & Joyous Spring"))
        assertEquals(Format.TCG, h.builder.format)
        val ocg = h.tool("past_format", "date" to "2025-05-01", "format" to "ocg")
        assertFalse(ocg.isError, ocg.content)
        assertTrue("1 May 2025, OCG" in ocg.content && "<untrusted source=\"Yugipedia: April 2025 Lists (OCG)\">" in ocg.content, ocg.content)
        assertFalse("(TCG)" in ocg.content || "Raigeki is Forbidden" in ocg.content, "the OCG list, not the builder's TCG one: ${ocg.content}")
        val tcg = h.tool("past_format", "date" to "2025-05-01", "format" to "tcg")
        assertTrue("<untrusted source=\"Yugipedia: April 2025 Lists (TCG)\">\nApril 2025 Lists (TCG)\n</untrusted>" in tcg.content, tcg.content)
        assertTrue("Raigeki is Forbidden on that list, deck has 3." in tcg.content, tcg.content)
        assertTrue("CC BY-SA" in tcg.content, tcg.content)
    }

    @Test
    fun theFieldIsReadAsOfAPastDayOnThatDaysList() = runBlocking {
        val h = holders()
        // The days this test reads start with nothing kept: a copy an earlier run left would be read instead of the site.
        File(Platform.dataDir, "field/${FieldArchive.FOLDER}").listFiles()?.filter { it.name.startsWith("2025-02-15-") || it.name.startsWith("2025-05-01-") }?.forEach { it.delete() }
        h.banlists.use(
            Format.TCG,
            BanlistDoc(
                region = Format.TCG,
                lists = listOf(
                    LimitationList(Format.TCG, "January 2025 Lists (TCG)", "2025-01-01", "2025-03-31", mapOf("Pot of Greed" to BanStatus.LIMITED, "Maxx \"C\"" to BanStatus.FORBIDDEN)),
                    LimitationList(Format.TCG, "April 2025 Lists (TCG)", "2025-04-01", null, mapOf("Pot of Greed" to BanStatus.FORBIDDEN, "Maxx \"C\"" to BanStatus.FORBIDDEN, "Raigeki" to BanStatus.FORBIDDEN)),
                ),
                checked = System.currentTimeMillis(),
            ),
        )
        // YGOPRODeck as it pages: tier 2 newest first, twenty lists a page, two a day, each dated by its event in the
        // description. Three strategies: Raigeki (legal until April 2025), one Pot (legal on the January list, Forbidden
        // today) and two Pots (over January's Limited). A clock inside today that steps past the one-a-second pacing.
        val today = LocalDate.now()
        val names = listOf("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December")
        fun list(n: Int, age: Int): String {
            val day = today.minusDays(age.toLong())
            val (name, main) = when (n % 3) {
                0 -> "Raigeki Burn" to List(3) { 12580477 } + 14558127 + 27204311
                1 -> "Pot Control" to listOf(55144522, 14558127, 10045474, 10045474)
                else -> "Greedy Pots" to listOf(55144522, 55144522, 86066372, 27204311)
            }
            return """{"deck_name":"$name","deck_description":"<p>Tournament: Event $n &ndash; ${names[day.monthValue - 1]} ${day.dayOfMonth}th ${day.year}</p>",""" +
                """"main_deck":"[${main.joinToString(",") { "\\\"$it\\\"" }}]","deckNum":$n,"format":"Tournament Meta Decks","submit_date":"$age days ago",""" +
                """"tournamentName":"Event $n","tournamentPlayerCount":64,"tournamentPlacement":"Top 8"}"""
        }
        val pages = (today.toEpochDay() - LocalDate.parse("2024-12-01").toEpochDay()).toInt() / 10
        var asked = 0
        var tick = 0L
        h.ai.tournaments = YgoProDeckDecks(
            HttpClientFactory.create(
                MockEngine { req ->
                    val url = req.url.toString()
                    val p = Regex("offset=(\\d+)").find(url)!!.groupValues[1].toInt() / YgoProDeckDecks.PAGE
                    val body = if ("tier-2" in url && p < pages) {
                        asked++
                        (0 until YgoProDeckDecks.PAGE).joinToString(",", "[", "]") { i -> list(p * YgoProDeckDecks.PAGE + i, 10 * p + i / 2) }
                    } else "[]"
                    respond(body, HttpStatusCode.OK)
                },
            ),
            clock = { today.toEpochDay() * YgoProDeckDecks.DAY_MS + 3_600_000L + 1_001L * tick++ },
        )

        val feb = h.tool("ygopro_field_snapshot", "as_of" to "2025-02-15", "format" to "tcg")
        assertFalse(feb.isError, feb.content)
        assertTrue("45 days to 15 Feb 2025" in feb.content, feb.content)
        assertTrue("illegal under the January 2025 Lists (TCG) were left out" in feb.content && "more than 1 Pot of Greed (Limited)" in feb.content, feb.content)
        assertTrue("Legal as of 15 Feb 2025: the January 2025 Lists (TCG)" in feb.content, feb.content)
        assertTrue("CC BY-SA" in feb.content && "yugipedia.com/wiki/January_2025_Lists_(TCG)" in feb.content, feb.content)
        assertTrue("Pot Control" in feb.content && "Raigeki Burn" in feb.content, "one Pot was legal then: ${feb.content}")
        assertTrue(asked < 60, "found by a search: $asked pages")
        // Read again, the day comes from its kept copy, offline, judged the same: what was left out is said again (G2.3).
        val before = asked
        val again = h.tool("ygopro_field_snapshot", "as_of" to "2025-02-15", "format" to "tcg")
        assertEquals(before, asked, "the kept copy is read, not the site")
        assertTrue("from the copy kept on this device" in again.content, again.content)
        assertTrue("illegal under the January 2025 Lists (TCG) were left out" in again.content && "Pot Control" in again.content, again.content)
        // What people called their decks is outside text in a refusal too.
        h.deps.deckRepository.save("deck-compared", "Compared", Deck(listOf(CardId(12580477)), emptyList(), emptyList()))
        val none = h.tool("field_compare", "deck_id" to "deck-compared", "strategy" to "Nobody's", "as_of" to "2025-02-15", "format" to "tcg")
        assertTrue(none.isError && none.content.substringAfter("They are:\n").startsWith("<") && "Pot Control" in none.content, none.content)
        // Today the one-Pot lists are Forbidden too, and the window is the last days.
        val todayDay = FieldArchive.day(FieldSnapshot(System.currentTimeMillis(), "TCG", 2, 45))
        val todayFile = File(Platform.dataDir, "field/${FieldArchive.FOLDER}/" + FieldArchive.name(todayDay, "TCG", 2, 45))
        todayFile.delete()
        val now = h.tool("ygopro_field_snapshot", "format" to "tcg")
        assertTrue("last 45 days" in now.content && "today's TCG Forbidden & Limited list" in now.content, now.content)
        assertFalse("Pot Control" in now.content, now.content)
        // Today's read is archived with every list read, the illegal ones too (R12), so reading that day again from the kept
        // copy says what it leaves out — the Pots among them. Archived with the legal lists only, it never could.
        withTimeout(5_000) { while (!todayFile.isFile) delay(20) }
        assertTrue(FieldSnapshot.decode(todayFile.readText())!!.lists.any { it.name == "Pot Control" }, "every list read is archived")
        if (todayDay <= today.toString()) {
            val kept = h.tool("ygopro_field_snapshot", "as_of" to todayDay, "format" to "tcg")
            assertTrue("kept for that day" in kept.content || "from the copy kept on this device" in kept.content, kept.content)
            assertTrue("Pot of Greed (Forbidden)" in kept.content, kept.content)
        }
        // On the April list Raigeki is Forbidden.
        val may = h.tool("ygopro_field_snapshot", "as_of" to "2025-05-01")
        assertTrue("illegal under the April 2025 Lists (TCG)" in may.content && "Raigeki (Forbidden)" in may.content, may.content)

        // The lists themselves, as of the day: none newer, dated by the event; the window cut where the pages ran out, said.
        val lists = h.tool("ygopro_tournament_decks", "as_of" to "2025-02-15", "tier" to 2)
        assertFalse(lists.isError, lists.content)
        val days = Regex("""(\w+ \d+th \d{4})""").findAll(lists.content).mapNotNull { TournamentDecks.eventDay(it.value) }.toList()
        assertTrue(days.isNotEmpty() && days.all { it <= "2025-02-15" }, days.toString())
        assertTrue("ask again with as_of" in lists.content && "not the 60 days to 15 Feb 2025 asked for" in lists.content, lists.content)
        assertTrue("Legal as of 15 Feb 2025" in lists.content, lists.content)

        assertTrue(h.tool("ygopro_field_snapshot", "as_of" to "Feb 2025").isError)
        assertTrue(h.tool("ygopro_field_snapshot", "as_of" to today.plusDays(3).toString()).isError, "after today")
        assertTrue(h.tool("ygopro_field_snapshot", "as_of" to "2024-06-01").isError, "before the first list kept")
    }

    @Test
    fun tournamentPrepRunsOnItsToolsEventGamesNumbersAndDrills() = runBlocking {
        val h = holders()
        h.tool("new_deck", "name" to "Event deck", "main" to listOf("3 Ash Blossom & Joyous Spring", "3 Infinite Impermanence"), "side" to listOf("3 Raigeki"))
        withTimeout(5_000) { while (h.builder.deckId == null) delay(20) }
        val deckId = h.builder.deckId!!

        assertTrue(h.tool("set_event", "name" to "Regional", "date" to "next week").isError, "a date that is not yyyy-mm-dd is refused")
        val made = h.tool("set_event", "name" to "Regional", "date" to "2026-10-17", "tier" to 2, "players" to 96, "deck_id" to deckId)
        assertFalse(made.isError, made.content)
        assertEquals("Regional", h.prep.active?.name)
        assertEquals(Page.PREP, h.neue.page)

        listOf("win", "loss", "win").forEachIndexed { n, r ->
            val g = h.tool("log_game", "against" to "Yubel", "turn" to if (n == 1) "second" else "first", "result" to r, "minutes" to 20)
            assertFalse(g.isError, g.content)
        }
        assertEquals(3, h.prep.doc.games.size)
        // Written down by Ai (R4): the person's games in the ledger, never a mark of Ai's own suggestions.
        assertTrue(h.prep.doc.games.all { it.by == TestGame.BY_AI && it.source == TestGame.SOURCE_PERSON }, h.prep.doc.games.toString())
        val table = h.tool("matchup_matrix")
        assertTrue("| Yubel" in table.content && "time risk" in table.content, table.content)
        assertTrue(h.tool("expected_winrate").isError, "no web of the field linked yet")
        val state = h.tool("prep_state")
        assertTrue("Regional" in state.content && "7 rounds of Swiss" in state.content, state.content)

        assertTrue(h.tool("drill", "action" to "next").isError, "nothing to drill before a plan is written")
        h.tool("set_siding_plan", "deck_id" to deckId, "against" to "Yubel", "turn" to "first", "out" to listOf("Ash Blossom & Joyous Spring"), "in" to listOf("Raigeki"), "why" to "They do not search.")
        val next = h.tool("drill", "action" to "next")
        assertFalse(next.isError, next.content)
        val key = Regex("Drill (\\S+):").find(next.content)!!.groupValues[1]
        val answered = h.tool("drill", "action" to "answer", "key" to key, "out" to listOf("Ash Blossom & Joyous Spring"), "in" to listOf("Raigeki"))
        assertTrue("Exactly the plan" in answered.content, answered.content)
        assertEquals(1, h.prep.doc.drills[key]?.box)
    }

    @Test
    fun aiBuildsEditsGroupsAndSidesADeckThroughItsTools() = runBlocking {
        val h = holders()
        val b = h.builder

        val made = h.tool(
            "new_deck",
            "name" to "Test deck",
            "main" to listOf("3 Ash Blossom & Joyous Spring", "Nibiru, the Primal Being", "3x Maxx \"C\"", "2 Infinite Impermanence"),
            "extra" to listOf("Accesscode Talker"),
            "side" to listOf("3 Raigeki"),
        )
        assertFalse(made.isError, made.content)
        assertTrue("Left out" in made.content, "a forbidden card is left out and said so: ${made.content}")
        assertEquals(6, b.deck.main.size)
        assertEquals(listOf(CardId(86066372)), b.deck.extra)
        assertEquals(3, b.deck.side.size)
        withTimeout(5_000) { while (b.deckId == null) delay(20) }
        val deckId = b.deckId!!

        val edited = h.tool(
            "edit_deck",
            "ops" to listOf(
                input("op" to "set", "card" to "Ash Blossom & Joyous Spring", "count" to 2),
                input("op" to "remove", "card" to "Infinite Impermanence", "count" to 1),
                input("op" to "add", "card" to "Pot of Greed"),
            ),
        )
        assertEquals(4, b.deck.main.size, edited.content)
        assertTrue("Pot of Greed" in edited.content, "the refused add is reported")
        h.tool("undo")
        assertEquals(6, b.deck.main.size, "the whole edit is one step of undo")

        h.tool("set_groups", "groups" to listOf(input("name" to "Hand traps", "cards" to listOf("Ash Blossom & Joyous Spring", "Nibiru, the Primal Being", "Infinite Impermanence"))))
        val group = b.groups.groups.single()
        assertEquals("Hand traps", group.name)
        assertEquals(3, b.groups.assignments.count { it.value == group.id })

        h.tool("save_deck")
        val web = h.tool("create_web", "name" to "YCS Test")
        assertFalse(web.isError, web.content)
        val webId = h.webs.library.webs.single().id
        val added = h.tool("add_deck_to_web", "web_id" to webId, "deck_id" to deckId, "share" to 30, "mine" to true)
        assertFalse(added.isError, added.content)
        withTimeout(5_000) { while (h.webs.library.byId(webId)!!.entries.isEmpty()) delay(20) }
        val entry = h.webs.library.byId(webId)!!.entries.single()
        assertEquals(30, entry.share)
        assertTrue(entry.mine)

        val plan = h.tool("set_siding_plan", "deck_id" to entry.deckId, "against" to "Snake-Eye", "turn" to "second", "out" to listOf("Nibiru, the Primal Being"), "in" to listOf("Raigeki"), "why" to "They go first.")
        assertFalse(plan.isError, plan.content)
        withTimeout(5_000) {
            while (SidingCodec.read(h.deps.deckRepository.byId(entry.deckId)?.extended).matchups.isEmpty()) delay(20)
        }
        val matchup = SidingCodec.read(h.deps.deckRepository.byId(entry.deckId)?.extended).matchups.single()
        assertEquals("Snake-Eye", matchup.name)
        assertEquals(listOf(CardId(27204311)), matchup.plan(Turn.SECOND).out)
        assertEquals(listOf(CardId(12580477)), matchup.plan(Turn.SECOND).into)
        assertEquals("They go first.", matchup.plan(Turn.SECOND).note)
    }

    @Test
    fun anAssistantCollectsOnePlayersReasonWithoutEditingTheGroupOrDeck() = runBlocking {
        val h = holders()
        h.art.enable(false)
        h.tool("new_deck", "name" to "Private test", "main" to listOf("3 Ash Blossom & Joyous Spring", "Raigeki"))
        val saved = withTimeout(5_000) {
            while (h.builder.deckId == null) delay(20)
            h.builder.deckId!!
        }
        try {
            val create = h.tool("present_edit", "ops" to listOf(input("action" to "create", "deck_id" to saved,
                "guide_profile" to true, "name" to "Test choice", "card_details" to true, "theme" to "neue")))
            assertFalse(create.isError, create.content)
            val initial = requireNotNull(h.present.open)
            val card = initial.slides.single { it.source?.focus == 14558127 }
            val check = h.tool("present_state", "mode" to "check")
            assertTrue("What happens if I draw two?" in check.content, check.content)
            val answer = "Three copies give me an opening play."
            val edited = h.tool("present_edit", "ops" to listOf(input(
                "action" to "edit_slide", "slide" to card.id, "notes" to "Mention the last round.",
                "slots" to input("body" to answer))))
            assertFalse(edited.isError, edited.content)
            val p = requireNotNull(h.present.open)
            assertEquals(initial.deck, p.deck)
            val after = p.slides.single { it.id == card.id }
            assertEquals(answer, after.elements.single { it.name == "Explanation" }.plainText)
            assertEquals("Mention the last round.", after.notes)
            assertEquals(card.elements.filterNot { it.name == "Explanation" }, after.elements.filterNot { it.name == "Explanation" })
            val again = h.tool("present_state", "mode" to "check")
            assertFalse("What happens if I draw two?" in again.content)
            assertTrue("How do I get to this one copy?" in again.content)
            h.present.undo()
            assertEquals(card, h.present.open!!.slides.single { it.id == card.id })
        } finally {
            h.present.open?.let { h.present.delete(it) }
        }
    }

    @Test
    fun aiBuildsADeckProfileOnPresentThroughItsTools() = runBlocking {
        val h = holders()
        h.tool(
            "new_deck",
            "name" to "Profiled",
            "main" to listOf("3 Ash Blossom & Joyous Spring", "Nibiru, the Primal Being", "2 Infinite Impermanence", "Raigeki"),
            "extra" to listOf("Accesscode Talker"),
        )
        withTimeout(5_000) { while (h.builder.deckId == null) delay(20) }
        val deckId = h.builder.deckId!!
        try {
            val made = h.tool("present_edit", "ops" to listOf(input("action" to "create", "deck_id" to deckId, "style" to "build_up", "creator" to "kai")))
            assertFalse(made.isError, made.content)
            val p = h.present.open ?: error("create opens the presentation")
            assertEquals(Presentation.STYLE_BUILD_UP, p.style)
            assertEquals(deckId, p.deck?.deckId)
            assertEquals(Page.PRESENT, h.neue.page)

            // A batch is one step of Undo; an op naming a card that is not one stops there and says so.
            val before = h.present.open!!.slides.size
            val edit = h.tool(
                "present_edit",
                "ops" to listOf(
                    input("action" to "add_slide", "layout" to "CARD_FOCUS", "slots" to input("title" to "The hand trap", "card" to "Ash Blossom & Joyous Spring")),
                    input("action" to "add_slide", "layout" to "CARDS_ROW", "slots" to input("cards" to listOf("No Such Card"))),
                ),
            )
            assertTrue("Operation 2" in edit.content && "Stopped" in edit.content, edit.content)
            assertEquals(before + 1, h.present.open!!.slides.size)
            val focus = h.present.open!!.slides.first { it.title == "The hand trap" }
            assertEquals(listOf(14558127), focus.elements.first { it.type == Element.CARD }.cards)
            h.present.undo()
            assertEquals(before, h.present.open!!.slides.size, "the batch undoes as one")

            // Modules read the app's own data, and say what is missing rather than inventing it.
            val picks = h.tool("present_edit", "ops" to listOf(input("action" to "add_module", "type" to "PERFORMERS", "strong" to listOf(input("card" to "Nibiru, the Primal Being", "note" to "Breaks boards")))))
            assertFalse(picks.isError, picks.content)
            assertTrue(h.present.open!!.slides.any { it.module?.type == "PERFORMERS" })
            val siding = h.tool("present_edit", "ops" to listOf(input("action" to "add_module", "type" to "SIDING")))
            assertTrue("no siding plans" in siding.content, siding.content)

            val outline = h.tool("present_state")
            assertTrue("Profiled" in outline.content && "Build-up" in outline.content, outline.content)
            val view = h.tool("present_view", "slide" to "1")
            assertFalse(view.isError, view.content)
            assertTrue(view.content.startsWith("Slide 1 of"), view.content)
            val sources = h.tool("present_state", "mode" to "sources", "deck_id" to deckId)
            assertTrue("listStamp" in sources.content && "14558127" in sources.content, sources.content)
            val checked = h.tool("present_state", "mode" to "check")
            assertTrue("prints attached" in checked.content, checked.content)
            val page = h.tool("present_state", "start" to 1, "count" to 1)
            assertTrue("Continue with start=2" in page.content, page.content)
            val rejected = h.tool("present_edit", "ops" to listOf(input("action" to "create",
                "profile_plan" to input("deckId" to deckId, "listStamp" to "stale", "name" to "Do not import",
                    "pages" to listOf(input("layout" to "row", "title" to "Test", "cards" to listOf(14558127)))))))
            assertTrue("changed" in rejected.content, rejected.content)
            assertEquals(p.id, h.present.open?.id)
        } finally {
            h.present.open?.let { h.present.delete(it) }
        }
    }

    @Test
    fun handOddsCountsByCardSaysWhatItCouldNotFindAndCountsOverlapExactly() = runBlocking {
        val h = holders()
        // Phase B: two Ash and one of its alternate artwork are three Ash; nine cards in all.
        val ash = CardId(14558127)
        val alt = CardId(14558128)
        val imperm = CardId(10045474)
        val raigeki = CardId(12580477)
        val main = listOf(ash, ash, alt) + List(3) { imperm } + List(3) { raigeki }
        h.deps.deckRepository.save("alt-deck", "Alt deck", Deck(main, emptyList(), emptyList()))
        val odds = h.tool("hand_odds", "deck_id" to "alt-deck", "cards" to listOf("Ash Blossom & Joyous Spring"), "turn" to "first")
        assertFalse(odds.isError, odds.content)
        assertTrue("(3 in 9)" in odds.content && "95.2381%" in odds.content, "the alternate counts: ${odds.content}")
        // Overlap: Ash is among the second set too, so one Ash meets both — the odds are Ash's alone.
        val both = h.tool("hand_odds", "deck_id" to "alt-deck", "cards" to listOf("Ash Blossom & Joyous Spring"),
            "and_cards" to listOf("Ash Blossom & Joyous Spring", "Infinite Impermanence"), "turn" to "first")
        assertTrue("95.2381%" in both.content && "in both sets" in both.content, both.content)
        // A name it cannot find is said; a set with none found is refused.
        val partly = h.tool("hand_odds", "deck_id" to "alt-deck", "cards" to listOf("Ash Blossom & Joyous Spring", "Qwxzv Plorbington"), "turn" to "first")
        assertFalse(partly.isError, partly.content)
        assertTrue("Not found, so not counted: “Qwxzv Plorbington”" in partly.content, partly.content)
        val none = h.tool("hand_odds", "deck_id" to "alt-deck", "cards" to listOf("Qwxzv Plorbington"))
        assertTrue(none.isError && "Could not find" in none.content, none.content)
        val noGroup = h.tool("hand_odds", "deck_id" to "alt-deck", "cards" to listOf("Ash Blossom & Joyous Spring"), "and_group" to "Nope")
        assertTrue(noGroup.isError && "no group" in noGroup.content, noGroup.content)
    }

    @Test
    fun aGuideNumberCarriesItsProofAndGoesStaleWithTheDeck() = runBlocking {
        val h = holders()
        h.tool("new_deck", "name" to "Odds deck", "main" to listOf("3 Ash Blossom & Joyous Spring", "3 Infinite Impermanence", "3 Raigeki"))
        withTimeout(5_000) { while (h.builder.deckId == null) delay(20) }
        val deckId = h.builder.deckId!!
        // A number nobody computed is not written.
        val naked = h.tool("memory", "action" to "add", "scope" to "guide", "text" to "Opens Ash 95.2% of the time going first.")
        assertTrue(naked.isError && "Not written" in naked.content, naked.content)
        // Computed in the conversation, it is — with its proof.
        val args = arrayOf("cards" to listOf("Ash Blossom & Joyous Spring"), "turn" to "first")
        val odds = h.tool("hand_odds", *args)
        assertTrue("95.2381%" in odds.content, odds.content)
        val call = Part.ToolUse("o1", "hand_odds", input(*args))
        h.ai.session = AiSession("s1", turns = listOf(ChatTurn(Role.ASSISTANT, listOf(call)), ChatTurn(Role.USER, listOf(odds.copy(id = "o1")))))
        val proved = h.tool("memory", "action" to "add", "scope" to "guide", "text" to "Opens Ash 95.2% of the time going first.")
        assertFalse(proved.isError, proved.content)
        val proof = Ledger.read(h.ai.files.read(Ledger.path(deckId))).single()
        assertEquals(Proven.Status.CHECKED, proof.status)
        assertEquals("hand_odds", proof.proofs.single().tool)
        // An estimate said to be one is kept as one.
        assertFalse(h.tool("memory", "action" to "add", "scope" to "guide", "text" to "Bricks maybe 10% of games (estimate).").isError)
        // The deck changes: the number is stale where Ai reads it, and checked again it no longer holds.
        h.tool("edit_deck", "ops" to listOf(input("op" to "set", "card" to "Ash Blossom & Joyous Spring", "count" to 1)))
        assertTrue("stale" in h.ai.guideForPrompt(deckId), h.ai.guideForPrompt(deckId))
        withTimeout(10_000) {
            while (Ledger.read(h.ai.files.read(Ledger.path(deckId))).none { it.status == Proven.Status.CONTRADICTED }) delay(50)
        }
        assertTrue("contradicted" in h.ai.guideForPrompt(deckId))
        assertTrue("estimate" in h.ai.guideForPrompt(deckId))
    }

    @Test
    fun whatAiKnowsHasNoCapAndIsReadWithinItsRoom() = runBlocking {
        // kai (1.1.11): "I don't want there to be a cap to the knowledge".
        val h = holders()
        h.tool("new_deck", "name" to "Big guide", "main" to listOf("3 Ash Blossom & Joyous Spring", "3 Infinite Impermanence", "3 Raigeki"))
        withTimeout(5_000) { while (h.builder.deckId == null) delay(20) }
        val deckId = h.builder.deckId!!
        val lines = (1..600).map { "Lines: line ${"abcdefghij"[it % 10]} — " + "a step of the combo, ".repeat(12) + "#$it" }
        h.ai.files.write(AiMemory.path(MemoryKind.GUIDE, deckId), MemoryDoc(listOf("# How Big guide plays"), lines).render())
        // Past every old cap, through the tool Ai writes with: never refused for size.
        val guide = h.tool("memory", "action" to "add", "scope" to "guide", "text" to "Weak points: [[Nibiru, the Primal Being]] ends the line at five summons.")
        assertFalse(guide.isError, guide.content)
        // Ai's notes to self are one file for the whole app, and this test's data folder outlives a run, so each run's
        // lessons carry their own mark or a second run would write what is "already remembered".
        val run = UUID.randomUUID().toString().take(8)
        repeat(30) { n ->
            val agent = h.tool("memory", "action" to "add", "scope" to "agent", "text" to "Lesson $run ${"x".repeat(n + 1)}: " + "check the banlist before quoting limits, ".repeat(6))
            assertFalse(agent.isError, agent.content)
            val deck = h.tool("memory", "action" to "add", "scope" to "deck", "text" to "Note ${"y".repeat(n + 1)}: " + "this list sides into the mirror, ".repeat(6))
            assertFalse(deck.isError, deck.content)
        }
        assertTrue(h.ai.files.read(AiMemory.path(MemoryKind.AGENT))!!.length > 6_000)
        assertTrue(h.ai.files.read(AiMemory.path(MemoryKind.DECK, deckId))!!.length > 6_000)

        // The prompt reads the guide within its room: what was asked, and the line for the rest.
        val block = h.ai.guideBlock(deckId, "Big guide", "What about Nibiru?")!!
        assertTrue("Nibiru" in block && MemoryBudget.INDEX_MARK in block && "memory_read scope guide" in block, block.takeLast(400))
        assertTrue(block.length <= h.ai.memoryRoom(MemoryKind.GUIDE) + 400, "${block.length}")
        // A summary puts it back, index line and all.
        val s = AiSession("s-big", turns = listOf(ChatTurn.user("What about Nibiru?")), guideShown = deckId)
        assertTrue(MemoryBudget.INDEX_MARK in h.ai.standingContext(s))

        // The rest is a tool call away: by query, by label, by range, and in recall.
        val found = h.tool("memory_read", "scope" to "guide", "query" to "Nibiru")
        assertTrue("[601] Weak points" in found.content, found.content.take(400))
        val labelled = h.tool("memory_read", "scope" to "guide", "label" to "Lines", "from" to 590)
        assertTrue("[590] Lines" in labelled.content && "[589]" !in labelled.content, labelled.content.take(400))
        val range = h.tool("memory_read", "scope" to "guide", "from" to 100, "count" to 2)
        assertTrue("[100] " in range.content && "[101] " in range.content && "read on from 102" in range.content, range.content)
        val recalled = h.tool("recall", "query" to "Nibiru summons", "scope" to "memory")
        assertTrue("guides/" in recalled.content && "[601]" in recalled.content, recalled.content)
        // context_status says what is in reach.
        h.ai.session = AiSession("s-ctx", turns = listOf(ChatTurn.user("hi")))
        val status = h.tool("context_status")
        assertTrue("Memory in reach" in status.content && "The guide to" in status.content, status.content)
    }

    @Test
    fun trustRunsASetThroughTheRealRunnerAndKeepsTheScore() = runBlocking {
        val h = holders()
        val conn = AiConnection("c-test", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        // A scripted model: "yes" to every question; to the fact-checker, nothing wrong.
        val scripted = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                val checking = request.system.startsWith("You check")
                val text = if (checking) "{\"claims\": []}" else "I am sure.\nANSWER: yes"
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(text), usage = Usage(input = 100, output = 10)))
            }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to scripted
        // The data folder outlives a test run: start from no runs.
        h.ai.files.delete(EvalLog.path(conn.id))
        val rulings = EvalSets.rulings()
        h.ai.startEval(rulings, conn, tries = 2)
        withTimeout(20_000) { while (h.ai.evalProgress != null || h.ai.evalJob != null) delay(20) }
        val run = h.ai.evalRuns(conn.id).single()
        val yes = rulings.items.count { (it.grader as Grader.YesNo).expected }
        assertEquals(yes, run.items.count { it.firstPass }, "every yes right, every no wrong")
        assertEquals(yes.toDouble() / rulings.items.size, run.passAll, 1e-9, "the same both tries")
        assertEquals(2, run.tries)
        assertTrue(run.tokensIn > 0)
        // The fact-checker that finds nothing: every clean answer left alone, every planted mistake missed.
        h.ai.startEval(EvalSets.planted(), conn)
        withTimeout(20_000) { while (h.ai.evalJob != null) delay(20) }
        val checked = EvalLog.latest(h.ai.evalRuns(conn.id))[EvalSets.PLANTED]!!
        assertEquals(12, checked.items.count { it.firstPass }, "12 clean answers left alone, 12 mistakes missed")
    }

    @Test
    fun puzzlesArePlayedOnTablesOfTheirOwnAndGradedOnTheTable() = runBlocking {
        val h = holders()
        val conn = AiConnection("c-puzzle", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        // A scripted model: on p01 it plays the recorded line through duel_act; on every other puzzle it cheats by typing
        // the damage; then it says DONE. Only the tools it was given are offered.
        val offered = mutableSetOf<String>()
        val scripted = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                offered += request.tools.map { it.name }
                val asked = request.history.first().text
                val acted = request.history.any { t -> t.parts.any { it is Part.ToolResult } }
                if (acted) {
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("DONE"), usage = Usage(input = 100, output = 5)))
                } else {
                    val ops = if ("p01" in asked) Puzzles.byId("p01")!!.solution else listOf("lp opp =0")
                    val call = Part.ToolUse("a1", "duel_act", buildJsonObject { putJsonArray("ops") { ops.forEach { add(JsonPrimitive(it)) } } })
                    emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), usage = Usage(input = 100, output = 10)))
                }
            }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to scripted
        h.ai.files.delete(EvalLog.path(conn.id))
        val before = h.duel.game
        h.ai.startEval(Puzzles.set(), conn)
        withTimeout(30_000) { while (h.ai.evalJob != null) delay(20) }
        val run = EvalLog.latest(h.ai.evalRuns(conn.id))[EvalSets.PUZZLES]!!
        assertEquals(listOf("p01"), run.items.filter { it.firstPass }.map { it.id }, "the line played wins; typed damage is refused")
        assertTrue("met" in run.items.first { it.id == "p01" }.read, run.items.first().read)
        assertEquals(setOf("duel_state", "duel_moves", "duel_act"), offered)
        assertEquals(before, h.duel.game, "the duel in play is never touched")
    }

    /**
     * Ai World's apps end to end through `AiHost` (`docs/world/DESKTOP.md` §8.7): an app made — typed into the Editor,
     * checked, opened — pressed, its state read back enveloped, changed by edits, its code read a page at a time, opened by
     * address, a page shown without a tab, and deleted only with the person's yes.
     */
    @Test
    fun aiMakesPressesAndChangesAnAppInItsWorld() = runBlocking<Unit> {
        val h = holders()
        h.neue.update { it.copy(world = it.world.copy(typing = 0, follow = false)) }
        val made = h.tool("world_new", "title" to "Apps test ${UUID.randomUUID()}")
        assertFalse(made.isError, made.content)
        val world = h.world.open!!
        try {
            val code = """
                function init() { return { n: 0 }; }
                function view(s) { return ui.col([ui.stat({ value: String(s.n), label: 'Pressed' }), ui.button({ id: 'add', label: 'Add one', kind: 'primary' })]); }
                function on(s, e) { if (e.id === 'add') s.n += 1; return s; }
            """.trimIndent()
            // An app that will not run is refused with its line, and nothing opens.
            val broken = h.tool("world_app", "action" to "make", "slug" to "broken", "code" to "function init() { return {}; }\nfunction view(s) { return oops(); }\nfunction on(s, e) { return s; }")
            assertTrue(broken.isError && "line 2" in broken.content, broken.content)
            assertNull(h.world.apps.manifest("broken"))

            val app = h.tool("world_app", "action" to "make", "slug" to "presses", "name" to "Presses", "kind" to "tracker", "glyph" to "tally", "code" to code)
            assertFalse(app.isError, app.content)
            assertTrue("stat: 0" in app.content && "[add]" in app.content, app.content)
            assertEquals(code, h.world.editorText, "typed into the Editor")
            assertEquals("apps/presses/main.js", h.world.editorPath)
            assertEquals("tally", h.world.apps.manifest("presses")!!.glyph)

            val pressed = h.tool("world_app", "action" to "press", "slug" to "presses", "id" to "add")
            assertTrue("stat: 1" in pressed.content, pressed.content)
            val state = h.tool("world_app", "action" to "state", "slug" to "presses")
            assertTrue(state.content.startsWith("<untrusted") && "\"n\"" in state.content, state.content)

            val edits = listOf(JsonObject(mapOf("find" to JsonPrimitive("label: 'Pressed'"), "replace" to JsonPrimitive("label: 'Times pressed'"))))
            val changed = h.tool("world_app", "action" to "change", "slug" to "presses", "edits" to edits)
            assertFalse(changed.isError, changed.content)
            assertTrue("v2" in changed.content && "Times pressed" in changed.content && "stat: 1" in changed.content, changed.content)

            // world_read reads an app's code, a page at a time, numbered from where the page starts.
            val read = h.tool("world_read", "path" to "apps/presses/main.js")
            assertTrue("    1  function init()" in read.content, read.content)
            val later = h.tool("world_read", "path" to "apps/presses/main.js", "from" to 40)
            assertTrue(later.content.trimStart().startsWith("2") || later.content.trimStart().startsWith("1"), later.content)

            assertFalse(h.tool("world_open", "address" to "world://apps/presses").isError)
            assertTrue(h.tool("world_open", "address" to "world://nowhere/at-all").isError)
            assertFalse(h.tool("world_open", "address" to "library").isError)

            // A page shown without a tab; then one with.
            val quiet = h.tool("world_show", "action" to "put", "id" to "quiet", "kind" to "stat", "body" to "{\"value\":\"1\",\"label\":\"x\"}", "open" to false)
            assertFalse(quiet.isError, quiet.content)
            assertNull(h.world.browser.tabs.showing("world://boards/quiet"))
            h.tool("world_show", "action" to "put", "id" to "loud", "kind" to "stat", "body" to "{\"value\":\"2\",\"label\":\"y\"}")
            assertNotNull(h.world.browser.tabs.showing("world://boards/loud"))

            val state2 = h.tool("world_state")
            assertTrue("presses | Presses | tracker | v2" in state2.content && "world://boards/loud" in state2.content, state2.content)

            // Deleting asks the person.
            val no = launch { while (h.ai.confirm == null) delay(10); h.ai.confirm!!.reply(false) }
            assertTrue(h.tool("world_app", "action" to "delete", "slug" to "presses").isError)
            no.join()
            assertNotNull(h.world.apps.manifest("presses"))
            val yes = launch { while (h.ai.confirm == null) delay(10); h.ai.confirm!!.reply(true) }
            assertFalse(h.tool("world_app", "action" to "delete", "slug" to "presses").isError)
            yes.join()
            assertNull(h.world.apps.manifest("presses"))
        } finally {
            java.io.File(h.world.dir, world.id).deleteRecursively()
        }
    }

    @Test
    fun memorySettingsAndConfirmations() = runBlocking {
        val h = holders()
        val remembered = h.tool("memory", "action" to "add", "scope" to "user", "text" to "Plays Branded in TCG.")
        assertFalse(remembered.isError, remembered.content)
        assertTrue("Plays Branded in TCG." in h.tool("memory_read", "scope" to "user").content)
        assertTrue(h.tool("memory", "action" to "remove", "scope" to "user", "old_text" to "Branded").content.startsWith("Removed"))

        h.tool("set_setting", "key" to "theme", "value" to "INK")
        assertEquals(NeueTheme.INK, h.neue.prefs.theme)
        h.tool("run_action", "action" to "TOGGLE_THEME")
        assertEquals(NeueTheme.PAPER, h.neue.prefs.theme)
        assertTrue("\"theme\"" in h.tool("get_settings").content)

        // A destructive tool waits on the person: here they say no.
        h.tool("new_deck", "name" to "Doomed", "main" to listOf("Raigeki"))
        withTimeout(5_000) { while (h.builder.deckId == null) delay(20) }
        val doomed = h.builder.deckId!!
        val refuse = launch { while (h.ai.confirm == null) delay(10); h.ai.confirm!!.reply(false) }
        val refused = h.tool("delete_deck", "deck_id" to doomed)
        refuse.join()
        assertTrue(refused.isError && "said no" in refused.content, refused.content)
        assertNotNull(h.deps.deckRepository.byId(doomed))
        val accept = launch { while (h.ai.confirm == null) delay(10); h.ai.confirm!!.reply(true) }
        assertFalse(h.tool("delete_deck", "deck_id" to doomed).isError)
        accept.join()
        assertEquals(null, h.deps.deckRepository.byId(doomed))

        // Turning Ai off asks too.
        val yes = launch { while (h.ai.confirm == null) delay(10); h.ai.confirm!!.reply(true) }
        h.tool("set_setting", "key" to "ai.enabled", "value" to false)
        yes.join()
        assertFalse(h.neue.prefs.ai.enabled)
    }

    @Test
    fun badInputIsRefusedBeforeItRuns() = runBlocking {
        val h = holders()
        assertTrue(h.tool("rename_deck").isError)
        assertTrue(h.tool("no_such_tool").isError)
        assertTrue(h.tool("rename_deck", "name" to "x", "nmae" to "y").content.contains("nmae"))
    }

    @Test
    fun theMcpServerAnswersOverHttpAndOnlyWithTheToken() {
        val core = McpServerCore(tools = { AiTools.all.take(2) }, call = { Part.ToolResult(it.id, it.name, "ok") })
        val server = AiDesk.startMcp { _, body -> core.handle(body) }!!
        try {
            val http = HttpClient.newHttpClient()
            fun post(token: String?, body: String): HttpResponse<String> = http.send(
                HttpRequest.newBuilder(URI(server.url)).POST(HttpRequest.BodyPublishers.ofString(body))
                    .header("Content-Type", "application/json")
                    .apply { if (token != null) header("Authorization", "Bearer $token") }
                    .build(),
                HttpResponse.BodyHandlers.ofString(),
            )
            assertEquals(401, post(null, "{}").statusCode())
            assertEquals(401, post("wrong", "{}").statusCode())
            val list = post(server.token, """{"jsonrpc":"2.0","id":1,"method":"tools/list"}""")
            assertEquals(200, list.statusCode())
            assertTrue(AiTools.all.first().name in list.body())
            val call = post(server.token, """{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"${AiTools.all.first().name}","arguments":{}}}""")
            assertTrue("\"ok\"" in call.body(), call.body())
            assertEquals(202, post(server.token, """{"jsonrpc":"2.0","method":"notifications/initialized"}""").statusCode())
            assertTrue(server.url.startsWith("http://127.0.0.1:"))
        } finally {
            server.stop()
        }
    }

    @Test
    fun everyToolBecomesAnAnthropicToolAndAReplyIsReplayedExactly() {
        val backend = AnthropicBackend("sk-ant-test")
        val params = backend.params(
            TurnRequest(
                "system",
                listOf(
                    ChatTurn.user("hi", "Page: Builder"),
                    ChatTurn(Role.ASSISTANT, listOf(Part.Text("Looking."), Part.ToolUse("toolu_1", "app_state", JsonObject(emptyMap())))),
                    ChatTurn(Role.USER, listOf(Part.ToolResult("toolu_1", "app_state", "{}"))),
                ),
                AiTools.all,
                model = "claude-opus-5-5",
                effort = "medium",
            ),
            "claude-opus-5-5",
        )
        assertEquals(AiTools.all.size, params.tools().get().size)
        assertEquals(3, params.messages().size)
        // A reply's blocks, thinking and signature included, come back as they went out.
        val thinking = com.anthropic.models.messages.ContentBlockParam.ofThinking(
            com.anthropic.models.messages.ThinkingBlockParam.builder().thinking("hm").signature("sig-123").build(),
        )
        val text = com.anthropic.models.messages.ContentBlockParam.ofText(com.anthropic.models.messages.TextBlockParam.builder().text("Done.").build())
        val opaque = backend.text(listOf(thinking, text))
        val replayed = backend.blocks(ChatTurn(Role.ASSISTANT, listOf(Part.Text("Done."), Part.Opaque(AnthropicBackend.PROVIDER, opaque))))
        assertEquals(2, replayed.size)
        assertEquals("sig-123", replayed[0].asThinking().signature())
        assertEquals("Done.", replayed[1].asText().text())
        backend.close()
    }
}
