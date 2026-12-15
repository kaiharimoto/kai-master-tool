package com.kaiharimoto.mastertool.core.data

import app.cash.sqldelight.db.QueryResult
import app.cash.sqldelight.db.SqlDriver
import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put
import java.io.File
import java.security.MessageDigest
import java.util.Properties
import kotlin.io.path.createTempDirectory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFails
import kotlin.test.assertTrue

/**
 * The database files the Rust rewrite and this app hand each other (`docs/rust/R2.md`): §3's second condition, that
 * each reads what the other wrote. Both write the made-up cards and decks of `fixtures/exchange/store.json`, and each
 * reads the other's file and has to find the fixture's `expect`.
 *
 * Kotlin writes and reads here exactly as the desktop app does: the driver made as `NeueDatabaseDriverFactory` makes
 * it, decks through the real `DeckRepository`, and the pool as `CardRepository.replaceAll` writes it (private, and
 * reached in the app only after a fetch, so its body is written out below). The Rust side is `cargo xtask exchange`.
 *
 * `NEUE_EXCHANGE_OUT=<folder>` writes `kotlin-wrote.db` there for Rust; `NEUE_EXCHANGE_IN=<folder>` reads every
 * `rust-wrote.db` below it. With neither, Kotlin's own file is written and read back, so the two halves stay honest.
 */
class RustExchangeTest {

    private val root: File by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "app/settings.gradle.kts").isFile) dir = dir.parentFile
        dir ?: error("the repository's root was not found above ${File("").absolutePath}")
    }

    private val fixture: JsonObject by lazy {
        Json.parseToJsonElement(File(root, "fixtures/exchange/store.json").readText()).jsonObject
    }

    /** How the desktop app opens its database (`NeueDatabaseDriverFactory`). */
    private fun appDriver(file: File): SqlDriver = JdbcSqliteDriver("jdbc:sqlite:${file.path}", Properties(), MasterToolDatabase.Schema)

    private fun card(c: JsonObject): Card {
        fun text(key: String) = (c[key] as? JsonPrimitive)?.takeIf { it !is JsonNull }?.content
        fun int(key: String) = (c[key] as? JsonPrimitive)?.takeIf { it !is JsonNull }?.int
        fun strings(key: String) = c.getValue(key).jsonArray.map { it.jsonPrimitive.content }
        return Card(
            id = CardId(c.getValue("id").jsonPrimitive.int), name = text("name")!!, type = text("type")!!,
            frameType = text("frameType")!!, description = text("description")!!, race = text("race"),
            attribute = Attribute.valueOf(text("attribute")!!), atk = int("atk"), def = int("def"), level = int("level"),
            linkValue = int("linkValue"), linkMarkers = strings("linkMarkers"), pendulumScale = int("pendulumScale"),
            archetype = text("archetype"), imageUrl = text("imageUrl"), imageUrlSmall = text("imageUrlSmall"),
            tcgBanStatus = BanStatus.valueOf(text("tcgBanStatus")!!), ocgBanStatus = BanStatus.valueOf(text("ocgBanStatus")!!),
            alternateIds = c.getValue("alternateIds").jsonArray.map { CardId(it.jsonPrimitive.int) }, konamiId = int("konamiId"),
            tcgDate = text("tcgDate"), ocgDate = text("ocgDate"), formats = strings("formats"), genesysPoints = int("genesysPoints"),
        )
    }

    private fun cardJson(card: Card) = buildJsonObject {
        put("id", card.id.value); put("name", card.name); put("type", card.type); put("frameType", card.frameType)
        put("description", card.description); put("race", card.race); put("attribute", card.attribute.name)
        put("atk", card.atk); put("def", card.def); put("level", card.level); put("linkValue", card.linkValue)
        put("linkMarkers", JsonArray(card.linkMarkers.map { JsonPrimitive(it) })); put("pendulumScale", card.pendulumScale)
        put("archetype", card.archetype); put("imageUrl", card.imageUrl); put("imageUrlSmall", card.imageUrlSmall)
        put("tcgBanStatus", card.tcgBanStatus.name); put("ocgBanStatus", card.ocgBanStatus.name)
        put("alternateIds", JsonArray(card.alternateIds.map { JsonPrimitive(it.value) }))
        put("konamiId", card.konamiId); put("tcgDate", card.tcgDate); put("ocgDate", card.ocgDate)
        put("formats", JsonArray(card.formats.map { JsonPrimitive(it) })); put("genesysPoints", card.genesysPoints)
    }

    private fun ids(array: JsonElement) = array.jsonArray.map { CardId(it.jsonPrimitive.int) }
    private fun idsJson(ids: List<CardId>) = JsonArray(ids.map { JsonPrimitive(it.value) })

    /** `CardRepository.replaceAll`'s body: the pool written whole at [now]. */
    private fun replaceAll(database: MasterToolDatabase, cards: List<Card>, now: Long) {
        database.transaction {
            database.cardQueries.deleteAll()
            cards.forEach { card ->
                database.cardQueries.insert(
                    id = card.id.value.toLong(), name = card.name, type = card.type, frameType = card.frameType,
                    description = card.description, race = card.race, attribute = card.attribute.name, atk = card.atk?.toLong(),
                    def = card.def?.toLong(), level = card.level?.toLong(), linkValue = card.linkValue?.toLong(),
                    linkMarkers = CardMapper.joinStrings(card.linkMarkers), pendulumScale = card.pendulumScale?.toLong(),
                    archetype = card.archetype, imageUrl = card.imageUrl, imageUrlSmall = card.imageUrlSmall,
                    tcgBanStatus = card.tcgBanStatus.name, ocgBanStatus = card.ocgBanStatus.name,
                    alternateIds = CardMapper.joinIds(card.alternateIds), konamiId = card.konamiId?.toLong(), tcgDate = card.tcgDate,
                    ocgDate = card.ocgDate, formats = CardMapper.joinStrings(card.formats), genesysPoints = card.genesysPoints?.toLong(),
                )
            }
            database.cardQueries.upsertSyncState(now, cards.size.toLong())
        }
    }

    /** The fixture's writes, as the app makes them, into a new database at [file]. */
    private fun write(file: File) = runBlocking {
        check(!file.exists()) { "$file is already there" }
        val driver = appDriver(file)
        try {
            val database = MasterToolDatabase(driver)
            val pool = fixture.getValue("pool").jsonObject
            replaceAll(database, pool.getValue("cards").jsonArray.map { card(it.jsonObject) }, pool.getValue("now").jsonPrimitive.long)
            var now = 0L
            val decks = DeckRepository(database, { now })
            val writes = fixture.getValue("decks").jsonObject
            writes.getValue("saves").jsonArray.forEach { s ->
                val save = s.jsonObject
                now = save.getValue("now").jsonPrimitive.long
                decks.save(
                    save.getValue("id").jsonPrimitive.content, save.getValue("name").jsonPrimitive.content,
                    Deck(main = ids(save.getValue("main")), extra = ids(save.getValue("extra")), side = ids(save.getValue("side"))),
                    save.getValue("extended") as? JsonObject, notes = save.getValue("notes").jsonPrimitive.content,
                )
            }
            writes.getValue("renames").jsonArray.forEach { r ->
                now = r.jsonObject.getValue("now").jsonPrimitive.long
                decks.rename(r.jsonObject.getValue("id").jsonPrimitive.content, r.jsonObject.getValue("name").jsonPrimitive.content)
            }
            writes.getValue("deletes").jsonArray.forEach { decks.delete(it.jsonPrimitive.content) }
        } finally {
            driver.close()
        }
    }

    private fun SqlDriver.texts(sql: String): List<String?> = executeQuery(
        null, sql,
        { cursor ->
            val out = mutableListOf<String?>()
            while (cursor.next().value) out += cursor.getString(0)
            QueryResult.Value(out)
        },
        0,
    ).value

    private fun sha256(file: File) = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }

    /**
     * What the app finds in [file], opened as it opens its database. The file must already be at the schema's version
     * and whole: the driver must neither make it nor migrate it, and reading it leaves every byte as it was.
     */
    private fun read(file: File): JsonObject = runBlocking {
        assertTrue(file.isFile, "$file is there")
        val bytes = sha256(file)
        val plain = JdbcSqliteDriver("jdbc:sqlite:${file.path}", Properties())
        val before = try {
            plain.texts("PRAGMA user_version") to plain.texts("SELECT type || ' ' || name || ' ' || coalesce(sql, '') FROM sqlite_master ORDER BY type, name")
        } finally {
            plain.close()
        }
        assertEquals(listOf(MasterToolDatabase.Schema.version.toString()), before.first, "$file is at the schema's version already")
        val driver = appDriver(file)
        try {
            assertEquals(before.first, driver.texts("PRAGMA user_version"), "the driver did not migrate $file")
            assertEquals(before.second, driver.texts("SELECT type || ' ' || name || ' ' || coalesce(sql, '') FROM sqlite_master ORDER BY type, name"))
            assertEquals(listOf("ok"), driver.texts("PRAGMA integrity_check"), "$file is whole")
            val database = MasterToolDatabase(driver)
            val decks = DeckRepository(database, { error("a read never asks the time") })
            buildJsonObject {
                put("userVersion", before.first.single()!!.toInt())
                put("cards", JsonArray(database.cardQueries.selectAll().executeAsList().map { cardJson(CardMapper.toDomain(it)) }))
                put("count", database.cardQueries.countAll().executeAsOne())
                put("saved", database.cardQueries.selectSyncState().executeAsOneOrNull()?.lastSyncEpochMs)
                put("decks", buildJsonArray {
                    decks.all().forEach { s ->
                        add(buildJsonObject {
                            put("id", s.entry.id); put("name", s.entry.name); put("main", idsJson(s.entry.deck.main))
                            put("extra", idsJson(s.entry.deck.extra)); put("side", idsJson(s.entry.deck.side)); put("notes", s.entry.notes)
                            put("extended", s.extended ?: JsonNull); put("created", s.entry.createdAtEpochMs); put("updated", s.entry.updatedAtEpochMs)
                        })
                    }
                })
            }
        } finally {
            driver.close()
            assertEquals(bytes, sha256(file), "reading $file changed it")
        }
    }

    private val expect: JsonObject get() = fixture.getValue("expect").jsonObject

    @Test
    fun whatKotlinWritesKotlinReadsAsTheFixtureSays() {
        val dir = createTempDirectory("exchange").toFile()
        try {
            val file = File(dir, "kotlin-wrote.db")
            write(file)
            assertEquals(expect, read(file))
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun kotlinWritesItsFileForRust() {
        val out = System.getenv("NEUE_EXCHANGE_OUT").orEmpty()
        if (out.isEmpty()) return
        val dir = File(out).also { it.mkdirs() }
        val file = File(dir, "kotlin-wrote.db")
        write(file)
        assertEquals(expect, read(file))
        println("exchange: Kotlin wrote $file")
    }

    @Test
    fun kotlinReadsWhatRustWrote() {
        val given = System.getenv("NEUE_EXCHANGE_IN").orEmpty()
        if (given.isEmpty()) return
        val files = File(given).walkTopDown().filter { it.isFile && it.name == "rust-wrote.db" }.sortedBy { it.path }.toList()
        assertTrue(files.isNotEmpty(), "no rust-wrote.db below $given")
        // One line a file, written only once every file has read as the fixture says: the workflow counts them, so
        // a run that read nothing cannot pass.
        val receipt = files.map { file ->
            assertEquals(expect, read(file), "what Kotlin finds in $file")
            println("exchange: Kotlin read $file as the fixture says")
            file.relativeTo(File(given)).invariantSeparatorsPath
        }
        File(given, "read-by-kotlin.txt").writeText(receipt.joinToString("\n", postfix = "\n"))
    }

    /**
     * What the app's driver does with a file it did not make, which the port answers otherwise (docs/harness/DECISIONS.md):
     * a newer file is opened as it is and read with this build's queries, where the port refuses it; and a file at
     * version 0 that already holds tables fails to open, as the port's does.
     */
    @Test
    fun theDriverOpensANewerFileAsItIsAndCannotMakeOneThatHoldsTables() {
        val dir = createTempDirectory("exchange").toFile()
        try {
            val newer = File(dir, "newer.db")
            appDriver(newer).close()
            JdbcSqliteDriver("jdbc:sqlite:${newer.path}", Properties()).let { it.execute(null, "PRAGMA user_version = 5", 0); it.close() }
            val bytes = sha256(newer)
            val opened = appDriver(newer)
            try {
                assertEquals(listOf("5"), opened.texts("PRAGMA user_version"), "the driver leaves a newer file at its version")
            } finally {
                opened.close()
            }
            assertEquals(bytes, sha256(newer), "and writes nothing to it")

            val tables = File(dir, "tables.db")
            JdbcSqliteDriver("jdbc:sqlite:${tables.path}", Properties()).let { plain ->
                plain.execute(null, "CREATE TABLE cardEntity (id INTEGER NOT NULL PRIMARY KEY)", 0)
                plain.close()
            }
            assertFails("the driver cannot make a schema over tables already there") { appDriver(tables).close() }
        } finally {
            dir.deleteRecursively()
        }
    }
}
