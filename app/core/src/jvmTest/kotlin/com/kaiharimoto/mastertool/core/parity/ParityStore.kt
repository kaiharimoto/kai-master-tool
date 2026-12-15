package com.kaiharimoto.mastertool.core.parity

import app.cash.sqldelight.db.QueryResult
import app.cash.sqldelight.db.SqlDriver
import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.CardMapper
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.db.CardEntity
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.Properties

/*
 * The database's rows as the Kotlin app reads and writes them: a card read from its row (`CardMapper`, the stored
 * pool), the lists packed in a column, decks saved and read by the real `DeckRepository` over an in-memory SQLite, the
 * pool written as `CardRepository.replaceAll` writes it, and the schema itself: made new, and each shipped version as
 * version 1 migrated so far by the real `MasterToolDatabase.Schema`. Made-up cards and decks only.
 */
internal object ParityStore {

    private fun cardJson(card: Card) = buildJsonObject {
        put("id", card.id.value); put("name", card.name); put("type", card.type); put("frameType", card.frameType)
        put("description", card.description); put("race", card.race); put("attribute", card.attribute.name)
        put("atk", card.atk); put("def", card.def); put("level", card.level); put("linkValue", card.linkValue)
        put("linkMarkers", buildJsonArray { card.linkMarkers.forEach { add(JsonPrimitive(it)) } }); put("pendulumScale", card.pendulumScale)
        put("archetype", card.archetype); put("imageUrl", card.imageUrl); put("imageUrlSmall", card.imageUrlSmall)
        put("tcgBanStatus", card.tcgBanStatus.name); put("ocgBanStatus", card.ocgBanStatus.name)
        put("alternateIds", buildJsonArray { card.alternateIds.forEach { add(JsonPrimitive(it.value)) } })
        put("konamiId", card.konamiId); put("tcgDate", card.tcgDate); put("ocgDate", card.ocgDate)
        put("formats", buildJsonArray { card.formats.forEach { add(JsonPrimitive(it)) } }); put("genesysPoints", card.genesysPoints)
    }

    private fun row(
        id: Long, name: String = "Made-up Card", attribute: String = "DARK", linkMarkers: String = "", tcg: String = "UNLIMITED",
        ocg: String = "UNLIMITED", alternateIds: String = "", formats: String = "", atk: Long? = null, konamiId: Long? = null,
        race: String? = null, tcgDate: String? = null,
    ) = CardEntity(
        id = id, name = name, type = "Effect Monster", frameType = "effect", description = "Words.", race = race, attribute = attribute,
        atk = atk, def = null, level = 4, linkValue = null, linkMarkers = linkMarkers, pendulumScale = null, archetype = null,
        imageUrl = null, imageUrlSmall = null, tcgBanStatus = tcg, ocgBanStatus = ocg, alternateIds = alternateIds,
        konamiId = konamiId, tcgDate = tcgDate, ocgDate = null, formats = formats, genesysPoints = null,
    )

    private fun rowJson(r: CardEntity) = buildJsonObject {
        put("id", r.id); put("name", r.name); put("attribute", r.attribute); put("linkMarkers", r.linkMarkers)
        put("tcgBanStatus", r.tcgBanStatus); put("ocgBanStatus", r.ocgBanStatus); put("alternateIds", r.alternateIds)
        put("formats", r.formats); put("atk", r.atk); put("konamiId", r.konamiId); put("race", r.race); put("tcgDate", r.tcgDate)
    }

    private val rows = listOf(
        row(1), row(2, attribute = "LIGHT", atk = 1800, race = "Dragon"), row(3, attribute = "dark"), row(4, attribute = "SEPIA"),
        row(5, attribute = ""), row(6, tcg = "FORBIDDEN", ocg = "SEMI_LIMITED"), row(7, tcg = "Forbidden", ocg = "banned"),
        row(8, linkMarkers = "Top,Bottom-Left"), row(9, linkMarkers = "  "), row(10, linkMarkers = " Top , ,Left,"),
        row(11, alternateIds = "12,13"), row(12, alternateIds = " 14 , x, 15,,16 "), row(13, alternateIds = "\u0661\u0662,+7,-3"),
        row(14, alternateIds = "2147483648,99999999999"), row(15, formats = "TCG,OCG,Master Duel"), row(16, formats = "TCG,,OCG "),
        row(17, konamiId = 4007, tcgDate = "2002-03-08"), row(4294967297), row(-1, name = ""), row(18, atk = 4294967296 + 5),
        row(19, formats = "\t"), row(20, alternateIds = ","),
    )

    private val idLists = listOf(
        "", " ", "1", "1,2,3", "1, 2 ,3", ",1,,2,", "x,1", "\u0661", "-5,0", "2147483647,2147483648", "1,1,1", "\u00a01\u00a0",
    )

    private val stringLists = listOf(emptyList(), listOf("Top"), listOf("Top", "Bottom-Left"), listOf("a,b", " c "), listOf(""), listOf("x", ""))

    private fun deckJson(d: Deck) = buildJsonObject {
        put("main", buildJsonArray { d.main.forEach { add(JsonPrimitive(it.value)) } })
        put("extra", buildJsonArray { d.extra.forEach { add(JsonPrimitive(it.value)) } })
        put("side", buildJsonArray { d.side.forEach { add(JsonPrimitive(it.value)) } })
    }

    private fun ids(vararg n: Int) = n.map(::CardId)

    /** Decks saved through the repository, one after another, on a clock that moves a step each save. */
    private val saves: List<Triple<String, Deck, String?>> = listOf(
        Triple("a", Deck(main = ids(1, 2, 2), extra = ids(3), side = ids(4)), null),
        Triple("b", Deck(), """{"groups":{"x":1},"notes":"hi","n":1.50}"""),
        Triple("a", Deck(main = ids(5)), """{"siding":[]}"""),
        Triple("c", Deck(main = ids(-1, 0, 2147483647)), """{}"""),
    )

    /** Rows written by hand and read through the repository: what a database of another build may hold. */
    private val written = listOf(
        listOf("d1", "One", "1,2", "", "", "", null),
        listOf("d2", "Two", " 3 , x ,4", "5", "6,", "note", """{"a":1}"""),
        listOf("d3", "Three", "", "", "", "", """[1,2]"""),
        listOf("d4", "Four", "", "", "", "", """not json"""),
        listOf("d5", "Five", "", "", "", "", """{unquoted:1}"""),
        listOf("d6", "Six", "", "", "", "", """{"a":bare}"""),
        listOf("d7", "Seven", "", "", "", "", """{"a":1,"a":2}"""),
        listOf("d8", "Eight", "", "", "", "", ""),
    )

    /** The schema exactly as version 1 shipped it (`MigrationTest`'s copy). Never edit: history is fixed. */
    private val version1 = listOf(
        """
        CREATE TABLE cardEntity (
            id              INTEGER NOT NULL PRIMARY KEY,
            name            TEXT    NOT NULL,
            type            TEXT    NOT NULL,
            frameType       TEXT    NOT NULL,
            description     TEXT    NOT NULL DEFAULT '',
            race            TEXT,
            attribute       TEXT    NOT NULL DEFAULT 'UNKNOWN',
            atk             INTEGER,
            def             INTEGER,
            level           INTEGER,
            linkValue       INTEGER,
            linkMarkers     TEXT    NOT NULL DEFAULT '',
            pendulumScale   INTEGER,
            archetype       TEXT,
            imageUrl        TEXT,
            imageUrlSmall   TEXT,
            tcgBanStatus    TEXT    NOT NULL DEFAULT 'UNLIMITED',
            ocgBanStatus    TEXT    NOT NULL DEFAULT 'UNLIMITED',
            alternateIds    TEXT    NOT NULL DEFAULT ''
        )
        """.trimIndent(),
        "CREATE INDEX cardEntity_name ON cardEntity(name)",
        "CREATE INDEX cardEntity_archetype ON cardEntity(archetype)",
        """
        CREATE TABLE cardSyncState (
            id              INTEGER NOT NULL PRIMARY KEY,
            lastSyncEpochMs INTEGER NOT NULL,
            cardCount       INTEGER NOT NULL
        )
        """.trimIndent(),
        """
        CREATE TABLE deckEntity (
            id                TEXT    NOT NULL PRIMARY KEY,
            name              TEXT    NOT NULL,
            main              TEXT    NOT NULL DEFAULT '',
            extra             TEXT    NOT NULL DEFAULT '',
            side              TEXT    NOT NULL DEFAULT '',
            notes             TEXT    NOT NULL DEFAULT '',
            extendedJson      TEXT,
            createdAtEpochMs  INTEGER NOT NULL,
            updatedAtEpochMs  INTEGER NOT NULL
        )
        """.trimIndent(),
        "CREATE INDEX deckEntity_updatedAt ON deckEntity(updatedAtEpochMs)",
    )

    /** Every row of [sql] with [width] columns, each as SQLite gives it as text (a number as its digits), or null. */
    private fun SqlDriver.rows(sql: String, width: Int): List<List<String?>> = executeQuery(
        null, sql,
        { cursor ->
            val out = mutableListOf<List<String?>>()
            while (cursor.next().value) out += (0 until width).map { cursor.getString(it) }
            QueryResult.Value(out)
        },
        0,
    ).value

    private fun textArray(rows: List<List<String?>>) = buildJsonArray {
        rows.forEach { r -> add(buildJsonArray { r.forEach { add(JsonPrimitive(it)) } }) }
    }

    /** What a schema is: its objects with their text, each table's columns and each index's columns. */
    private fun schemaJson(driver: SqlDriver) = buildJsonObject {
        val objects = driver.rows("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name", 4)
        put("objects", textArray(objects))
        put("columns", buildJsonObject {
            objects.filter { it[0] == "table" }.forEach { o ->
                put(o[1]!!, textArray(driver.rows("SELECT cid, name, type, \"notnull\", dflt_value, pk FROM pragma_table_info('${o[1]}')", 6)))
            }
        })
        put("indexes", buildJsonObject {
            objects.filter { it[0] == "index" }.forEach { o ->
                put(o[1]!!, textArray(driver.rows("SELECT seqno, cid, name FROM pragma_index_info('${o[1]}')", 3)))
            }
        })
    }

    /** The schema at [at]: made new by `Schema.create`, or version 1 migrated by `Schema.migrate` up to [at]. */
    private fun schemaAt(at: String): JsonObject {
        val driver = JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties())
        if (at == "fresh") {
            MasterToolDatabase.Schema.create(driver)
        } else {
            version1.forEach { driver.execute(null, it, 0) }
            MasterToolDatabase.Schema.migrate(driver, 1L, at.toLong())
        }
        return schemaJson(driver)
    }

    /** A database opened new by the driver as the app opens one: made, and stamped with its version. */
    private fun openedNew() = buildJsonObject {
        val driver = JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema)
        put("userVersion", driver.rows("PRAGMA user_version", 1).single().single())
        put("schema", schemaJson(driver))
    }

    /** Cards for the pool, every field of the first different from every other. */
    private val pool = listOf(
        Card(
            id = CardId(70), name = "Made-up Dragon", type = "Fusion Monster", frameType = "fusion", description = "Words, and more.",
            race = "Dragon", attribute = Attribute.WIND, atk = 2500, def = 2100, level = 7, linkValue = 3,
            linkMarkers = listOf("Top", "Bottom-Left"), pendulumScale = 5, archetype = "Made-up", imageUrl = "u1", imageUrlSmall = "u2",
            tcgBanStatus = BanStatus.LIMITED, ocgBanStatus = BanStatus.SEMI_LIMITED, alternateIds = listOf(CardId(71), CardId(72)),
            konamiId = 4001, tcgDate = "2002-03-08", ocgDate = "1999-02-04", formats = listOf("TCG", "OCG"), genesysPoints = 9,
        ),
        Card(id = CardId(-3), name = "", type = "Spell Card", frameType = "spell", description = ""),
        Card(
            id = CardId(2147483647), name = "Made-up \u00e9t\u00e9 \ud83d\udc09", type = "Trap Card", frameType = "trap", description = "Line\nline",
            linkMarkers = listOf("a,b", " c "), formats = listOf(""), alternateIds = listOf(CardId(-1)),
        ),
        Card(id = CardId(5), name = "Made-up Five", type = "Effect Monster", frameType = "effect", description = "Five."),
    )

    /** `CardRepository.replaceAll`'s body: the pool written whole at [now]. It is private, reached in the app only after a fetch. */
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

    private fun database(): MasterToolDatabase =
        MasterToolDatabase(JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema))

    fun lane(): ParityLane = ParityLane(
        "store-rows",
        "com.kaiharimoto.mastertool.core.data: CardMapper (toDomain, joinIds, joinStrings, splitIds), DeckRepository over SQLite, the pool as CardRepository.replaceAll writes it; core.db: MasterToolDatabase.Schema (create, migrate)",
        buildList {
            rows.forEachIndexed { i, r ->
                add(ParityCase("card row ${i + 1}", buildJsonObject { put("op", "cardFromRow"); put("row", rowJson(r)) }, cardJson(CardMapper.toDomain(r))))
            }
            idLists.forEachIndexed { i, raw ->
                add(ParityCase(
                    "ids ${i + 1}", buildJsonObject { put("op", "ids"); put("raw", raw) },
                    buildJsonObject {
                        val split = CardMapper.splitIds(raw)
                        put("split", buildJsonArray { split.forEach { add(JsonPrimitive(it.value)) } })
                        put("joined", CardMapper.joinIds(split))
                    },
                ))
            }
            stringLists.forEachIndexed { i, list ->
                add(ParityCase(
                    "strings ${i + 1}", buildJsonObject { put("op", "strings"); put("list", buildJsonArray { list.forEach { add(JsonPrimitive(it)) } }) },
                    buildJsonObject { put("joined", CardMapper.joinStrings(list)) },
                ))
            }
            add(ParityCase(
                "decks saved", buildJsonObject { put("op", "deckSaves") },
                runBlocking {
                    var now = 1000L
                    val db = database()
                    val repository = DeckRepository(db, { now })
                    val json = Json { ignoreUnknownKeys = true }
                    saves.forEach { (id, deck, extended) ->
                        now += 10
                        repository.save(id, "Deck $id", deck, extended?.let { json.parseToJsonElement(it) as JsonObject }, notes = "n$id")
                    }
                    now += 10
                    repository.rename("b", "Renamed")
                    repository.delete("c")
                    buildJsonObject {
                        put("rows", buildJsonArray {
                            db.deckQueries.selectAll().executeAsList().forEach { r ->
                                add(buildJsonObject {
                                    put("id", r.id); put("name", r.name); put("main", r.main); put("extra", r.extra); put("side", r.side)
                                    put("notes", r.notes); put("extendedJson", r.extendedJson); put("created", r.createdAtEpochMs); put("updated", r.updatedAtEpochMs)
                                })
                            }
                        })
                        put("count", db.deckQueries.countAll().executeAsOne())
                    }
                },
            ))
            listOf("fresh", "1", "2", "3", "4").forEach { at ->
                add(ParityCase(
                    "schema $at", buildJsonObject {
                        put("op", "schema"); put("at", at)
                        put("version1", buildJsonArray { version1.forEach { add(JsonPrimitive(it)) } })
                    },
                    schemaAt(at),
                ))
            }
            add(ParityCase("opened new", buildJsonObject { put("op", "openedNew") }, openedNew()))
            add(ParityCase(
                "pool saved", buildJsonObject { put("op", "poolSaves") },
                run {
                    val driver = JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema)
                    val db = MasterToolDatabase(driver)
                    val empty = db.cardQueries.countAll().executeAsOne() to db.cardQueries.selectSyncState().executeAsOneOrNull()?.lastSyncEpochMs
                    replaceAll(db, listOf(Card(id = CardId(9), name = "Gone", type = "Spell Card", frameType = "spell", description = "")), 4000L)
                    replaceAll(db, pool, 5000L)
                    buildJsonObject {
                        put("emptyCount", empty.first); put("emptySaved", empty.second)
                        put("rows", textArray(driver.rows("SELECT * FROM cardEntity", 24)))
                        put("all", buildJsonArray { db.cardQueries.selectAll().executeAsList().forEach { add(cardJson(CardMapper.toDomain(it))) } })
                        put("count", db.cardQueries.countAll().executeAsOne())
                        put("saved", db.cardQueries.selectSyncState().executeAsOneOrNull()?.lastSyncEpochMs)
                    }
                },
            ))
            add(ParityCase(
                "decks read", buildJsonObject { put("op", "deckReads") },
                runBlocking {
                    val db = database()
                    written.forEachIndexed { i, r ->
                        db.deckQueries.upsert(r[0]!!, r[1]!!, r[2]!!, r[3]!!, r[4]!!, r[5]!!, r[6], 100L + i, 200L + i)
                    }
                    val repository = DeckRepository(db, { 0L })
                    buildJsonObject {
                        put("all", buildJsonArray {
                            repository.all().forEach { s ->
                                add(buildJsonObject {
                                    put("id", s.entry.id); put("name", s.entry.name); put("deck", deckJson(s.entry.deck)); put("notes", s.entry.notes)
                                    put("created", s.entry.createdAtEpochMs); put("updated", s.entry.updatedAtEpochMs)
                                    put("extended", s.extended?.let { JsonPrimitive(it.toString()) } ?: JsonNull)
                                })
                            }
                        })
                        put("missing", repository.byId("nope") == null)
                        put("hasAny", repository.hasAny())
                    }
                },
            ))
        },
    )
}
