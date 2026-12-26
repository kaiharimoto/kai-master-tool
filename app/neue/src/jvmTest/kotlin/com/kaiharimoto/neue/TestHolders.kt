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
import com.kaiharimoto.mastertool.core.data.Unread
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.cards.LimitationList
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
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
import com.kaiharimoto.mastertool.ui.Exported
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
import io.ktor.client.HttpClient as KtorClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.respondError
import io.ktor.http.HttpStatusCode
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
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
 * The app's holders, headless (1.0.43, shared since I.4): a real [DeckBuilderState], [Webs], [Prep] and [NeueState] on an
 * in-memory database with a seeded card pool, nothing reaching the network. What `AiEndToEndTest` drives Ai's tools through
 * and `BackupRoundTripTest` backs up and restores.
 */
internal object TestHolders {
    /**
     * [webClient]: Ai's web tools' client, offline unless a test hands one of its own (a recording engine). [picked]: the file
     * its Import finds. [opened] is handed the database, for a test that has it refuse a write; [library] is what the decks are
     * read and written on, for a test that holds one up. [stored] is what the preference rows hold as the app is opened, by
     * key, and [unread] where one that does not read is kept; [under] is the database, to be written to beneath the app.
     */
    fun make(
        scope: CoroutineScope,
        updates: NeueUpdates? = null,
        webClient: (() -> KtorClient)? = null,
        /** The pool, when it is another than the seeded one (the tools' fixture: made-up cards alone). */
        cards: List<Card>? = null,
        clock: () -> Long = System::currentTimeMillis,
        /** How far ahead of UTC the person is, in milliseconds. */
        offset: Long = 0,
        picked: ImportedFile? = null,
        /** Hears each file handed out to be kept, by its name and what it holds; none is kept anywhere. */
        handed: (String, String) -> Unit = { _, _ -> },
        /** How an export ends. */
        exported: Exported = Exported.PutAway,
        opened: (JdbcSqliteDriver) -> Unit = {},
        library: CoroutineDispatcher = Dispatchers.IO,
        /** What the settings, the webs and Prep are read and written on. */
        settings: CoroutineDispatcher = Dispatchers.IO,
        stored: Map<String, String> = emptyMap(),
        unread: Unread = Unread.NOWHERE,
        under: (MasterToolDatabase) -> Unit = {},
        /** Where the database is: in memory, but for a test that ends the app and opens it again on the same file. */
        file: File? = null,
        /** What is stored before the app opens on it: the last, so that a block after the call is it. */
        fill: suspend (DeckRepository, PreferencesRepository) -> Unit = { _, _ -> },
    ): NeueHolders {
        val driver = JdbcSqliteDriver(file?.let { "jdbc:sqlite:${it.path}" } ?: JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema)
        opened(driver)
        val database = DatabaseFactory.create { driver }
        under(database)
        stored.forEach { (key, text) -> database.preferenceQueries.upsert(key, text) }
        if (cards != null) database.transaction { cards.forEach { insert(database, it) } } else database.transaction {
            listOf(
                Seed(14558127, "Ash Blossom & Joyous Spring", "Effect Monster", "effect", alts = listOf(14558128)),
                Seed(27204311, "Nibiru, the Primal Being", "Effect Monster", "effect"),
                Seed(23434538, "Maxx \"C\"", "Effect Monster", "effect", tcg = "FORBIDDEN"),
                Seed(86066372, "Accesscode Talker", "Link Monster", "link"),
                Seed(10045474, "Infinite Impermanence", "Trap Card", "trap"),
                Seed(55144522, "Pot of Greed", "Spell Card", "spell", tcg = "FORBIDDEN"),
                Seed(12580477, "Raigeki", "Spell Card", "spell"),
            ).forEach { s ->
                database.cardQueries.insert(
                    id = s.id.toLong(), name = s.name, type = s.type, frameType = s.frame,
                    description = "Text of ${s.name}.", race = if (s.frame == "spell") "Normal" else "Spellcaster", attribute = "DARK",
                    atk = 0L, def = 0L, level = if (s.frame == "link") null else 4L,
                    linkValue = if (s.frame == "link") 4L else null, linkMarkers = "", pendulumScale = null, archetype = null,
                    imageUrl = null, imageUrlSmall = null, tcgBanStatus = s.tcg, ocgBanStatus = "UNLIMITED", alternateIds = (listOf(s.id) + s.alts).joinToString(","),
                    konamiId = null, tcgDate = null, ocgDate = null, formats = "", genesysPoints = null,
                )
            }
        }
        // Nothing here may reach the network: the pool's refresh is answered with an error.
        val offline = HttpClientFactory.create(MockEngine { respondError(HttpStatusCode.ServiceUnavailable) })
        val decks = DeckRepository(database = database, clock = clock, ioDispatcher = library, unread = unread)
        val preferences = PreferencesRepository(database = database, ioDispatcher = settings, unread = unread)
        runBlocking { fill(decks, preferences) }
        val deps = AppDependencies(
            cardRepository = CardRepository(database = database, api = YgoProDeckApi(offline), clock = clock, ioDispatcher = Dispatchers.IO),
            deckRepository = decks,
            preferencesRepository = preferences,
            fileAccess = object : DeckFileAccess {
                override suspend fun importDeck(): ImportedFile? = picked
                override suspend fun exportDeck(suggestedName: String, content: String) = exported.also { handed(suggestedName, content) }
                override suspend fun shareDeck(suggestedName: String, content: String) = Unit
            },
            updateChecker = UpdateChecker(GitHubReleaseApi(offline), "test"),
            updater = object : AppUpdater {
                override val currentVersionName = "test"
                override val canInstallInPlace = false
                override suspend fun downloadAndInstall(release: Release, onProgress: (Float?) -> Unit) = InstallOutcome.HandedToInstaller
                override fun openReleasePage(url: String) = Unit
            },
            newDeckId = { UUID.randomUUID().toString() },
            now = clock,
            offsetAt = { offset },
            // Ai's own web tools too: a scripted search answered offline, never the live web (StudyCrewProofTest, 48009823802).
            webClient = webClient ?: { offline },
        )
        val builder = DeckBuilderState(deps, scope)
        val art = ArtLibrary(Files.createTempDirectory("art").toFile(), scope)
        val h = NeueHolders(
            deps = deps,
            builder = builder,
            layout = DeckLayoutState(deps.preferencesRepository, scope),
            neue = NeueState(deps.preferencesRepository, scope),
            drag = NeueDrag(builder),
            updates = updates ?: NeueUpdates(NeueUpdateChecker(GitHubReleaseApi(offline), "test", DesktopOs.LINUX), scope),
            art = art,
            shots = DeckShots(art, scope),
            webs = Webs(deps, scope),
            prep = Prep(deps, scope),
        )
        h.banlistsFrom = { throw java.io.IOException("a test asks nobody") }
        // The duel has a scope of its own, and writes 300 ms after a move: it ends with the test's, or it writes into the next one's.
        scope.coroutineContext[Job]?.invokeOnCompletion { if (h.duelStarted) h.duel.scope.cancel() }
        builder.start()
        h.webs.load()
        // The webs too: one made before they were read is put away by what was read.
        runBlocking { withTimeout(10_000) { while (builder.index.size < (cards?.size ?: 7) || !h.webs.loaded) delay(20) } }
        return h
    }

    private fun insert(database: MasterToolDatabase, c: Card) = database.cardQueries.insert(
        id = c.id.value.toLong(), name = c.name, type = c.type, frameType = c.frameType, description = c.description, race = c.race,
        attribute = c.attribute.name, atk = c.atk?.toLong(), def = c.def?.toLong(), level = c.level?.toLong(), linkValue = c.linkValue?.toLong(),
        linkMarkers = c.linkMarkers.joinToString(","), pendulumScale = c.pendulumScale?.toLong(), archetype = c.archetype, imageUrl = null,
        imageUrlSmall = null, tcgBanStatus = c.tcgBanStatus.name, ocgBanStatus = c.ocgBanStatus.name,
        alternateIds = c.alternateIds.joinToString(",") { it.value.toString() }, konamiId = c.konamiId?.toLong(), tcgDate = c.tcgDate,
        ocgDate = c.ocgDate, formats = c.formats.joinToString(","), genesysPoints = c.genesysPoints?.toLong(),
    )

    private class Seed(val id: Int, val name: String, val type: String, val frame: String, val tcg: String = "UNLIMITED", val alts: List<Int> = emptyList())
}

/**
 * [folders] of the tests' own data folder emptied, for a test that takes them to be empty: every test of a run has the same one, and
 * one before it may have left a duel in play or a campaign at work.
 */
internal fun nothingLeftIn(vararg folders: String) {
    check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath) { "${Platform.dataDir} is not the tests' own" }
    folders.forEach { File(Platform.dataDir, it).deleteRecursively() }
}

/**
 * The saved deck [id] on the builder, and its loading over. Its id stands there a moment before the rest of it does, and an edit
 * made between, from another thread than the builder's own as a test's is, is put away: so the load itself is waited for.
 */
internal suspend fun DeckBuilderState.opened(id: String) {
    val there = CompletableDeferred<Unit>()
    load(id) { there.complete(Unit) }
    withTimeout(20_000) { there.await() }
}
