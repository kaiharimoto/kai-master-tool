package com.kaiharimoto.mastertool.core.parity

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.CardMapper
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.db.CardEntity
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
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
 * pool), the lists packed in a column, and decks saved and read by the real `DeckRepository` over an in-memory SQLite.
 * Made-up cards and decks only.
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

    private fun database(): MasterToolDatabase =
        MasterToolDatabase(JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema))

    fun lane(): ParityLane = ParityLane(
        "store-rows",
        "com.kaiharimoto.mastertool.core.data: CardMapper (toDomain, joinIds, joinStrings, splitIds), DeckRepository over SQLite",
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
