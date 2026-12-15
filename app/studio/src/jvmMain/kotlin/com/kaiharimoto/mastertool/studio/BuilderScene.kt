package com.kaiharimoto.mastertool.studio

import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.PoolRecord
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File

/**
 * The made-up builder scene (`tools/rust/builder_scene.py`, `docs/rust/R3.md`): the Rust rewrite's reference for the
 * builder. `--scene=<folder>` seeds the studio's database with the scene's `pool.json`, each picture the file beside it
 * by a `file:` address, and imports its `deck.ydkx`, so a shot of the builder draws nothing from YGOPRODeck and is the
 * same on every run.
 *
 * The pool is seeded as the emulator walk seeds one, with its sync state and its record beside it, so the builder takes
 * it for a pool fetched a moment ago and never fetches over it.
 */
internal object BuilderScene {
    /** Seeds the database at [databaseFile] with the scene in [scene], replacing any pool there. */
    fun seed(databaseFile: File, scene: File, now: Long) {
        val pool = Json.parseToJsonElement(File(scene, "pool.json").readText()).jsonObject["data"]?.jsonArray
            ?: error("the scene's pool.json has no data array")
        val database = DatabaseFactory.create(StudioDriverFactory(databaseFile.absolutePath))
        database.transaction {
            database.cardQueries.deleteAll()
            pool.forEach { element -> insert(database, element.jsonObject, scene) }
            database.cardQueries.upsertSyncState(now, pool.size.toLong())
        }
        val record = Json.encodeToString(PoolRecord.serializer(), PoolRecord(version = "made-up", bytes = 0, misc = true))
        database.preferenceQueries.upsert(PoolRecord.KEY, record)
    }

    private fun text(card: JsonObject, key: String): String? = card[key]?.jsonPrimitive?.content

    private fun number(card: JsonObject, key: String): Long? = card[key]?.jsonPrimitive?.intOrNull?.toLong()

    private fun insert(database: MasterToolDatabase, card: JsonObject, scene: File) {
        val id = card.getValue("id").jsonPrimitive.int
        val picture = card["card_images"]?.jsonArray?.firstOrNull()?.jsonObject?.let { text(it, "image_url_small") }
            ?.let { File(scene, it).absoluteFile.toURI().toString() }
        val markers = (card["linkmarkers"] as? JsonArray)?.map { it.jsonPrimitive.content }.orEmpty()
        database.cardQueries.insert(
            id = id.toLong(),
            name = text(card, "name") ?: error("a card of the scene has no name"),
            type = text(card, "type") ?: "",
            frameType = text(card, "frameType") ?: "",
            description = text(card, "desc") ?: "",
            race = text(card, "race"),
            attribute = text(card, "attribute") ?: "UNKNOWN",
            atk = number(card, "atk"),
            def = number(card, "def"),
            level = number(card, "level"),
            linkValue = number(card, "linkval"),
            linkMarkers = markers.joinToString(","),
            pendulumScale = number(card, "scale"),
            archetype = text(card, "archetype"),
            imageUrl = picture,
            imageUrlSmall = picture,
            tcgBanStatus = "UNLIMITED",
            ocgBanStatus = "UNLIMITED",
            alternateIds = "$id",
            konamiId = null,
            tcgDate = null,
            ocgDate = null,
            formats = "",
            genesysPoints = null,
        )
    }
}
