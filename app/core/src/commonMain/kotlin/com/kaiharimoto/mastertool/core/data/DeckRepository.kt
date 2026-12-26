package com.kaiharimoto.mastertool.core.data

import com.kaiharimoto.mastertool.core.db.DeckEntity
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/** A saved deck together with the opaque YDKX payload it was imported with. */
data class StoredDeck(
    val entry: DeckEntry,
    val extended: JsonObject? = null,
) {
    fun toDocument(): YdkDocument = YdkDocument(entry.deck, createdBy = null, extended = extended)
}

/**
 * Persistence for saved decks.
 *
 * Ids are supplied by the caller rather than generated here so the same
 * repository works with a UUID on device and a fixed id in tests.
 */
class DeckRepository(
    private val database: MasterToolDatabase,
    private val clock: () -> Long,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val unread: Unread = Unread.NOWHERE,
) {
    private val patience = Patience()

    private val json = Json { ignoreUnknownKeys = true }

    suspend fun all(): List<StoredDeck> = withContext(ioDispatcher) {
        patience.read { database.deckQueries.selectAll().executeAsList() }.map(::toStored)
    }

    /** Whether the library holds any deck, without reading one: what opening asks of someone new. */
    suspend fun hasAny(): Boolean = withContext(ioDispatcher) {
        patience.read { database.deckQueries.countAll().executeAsOne() } > 0
    }

    suspend fun byId(id: String): StoredDeck? = withContext(ioDispatcher) {
        patience.read { database.deckQueries.selectById(id).executeAsOneOrNull() }?.let(::toStored)
    }

    /** The deck as it is now; its [notes] stay as they were where none are given (B1253). */
    suspend fun save(
        id: String,
        name: String,
        deck: Deck,
        extended: JsonObject? = null,
        notes: String? = null,
    ): StoredDeck = withContext(ioDispatcher) { patience.write { put(id, name, deck, extended, notes) } }

    /** One deck of several that are saved together. */
    class ToSave(val id: String, val name: String, val deck: Deck, val extended: JsonObject?, val notes: String)

    /** [decks] saved in one step of the library, all of them or none: a disk that is slow is waited for once, and not for each. */
    suspend fun saveAll(decks: List<ToSave>): List<StoredDeck> = saveAll(decks) { _, _ -> true }.filterNotNull()

    /** The same, but for those that [stands] no longer says so of as they are written, asked with what is here: null for each. */
    suspend fun saveAll(decks: List<ToSave>, stands: (ToSave, StoredDeck?) -> Boolean): List<StoredDeck?> = withContext(ioDispatcher) {
        patience.write {
            database.transactionWithResult {
                decks.map { d ->
                    val here = database.deckQueries.selectById(d.id).executeAsOneOrNull()?.let(::toStored)
                    if (stands(d, here)) put(d.id, d.name, d.deck, d.extended, d.notes) else null
                }
            }
        }
    }

    private fun put(id: String, name: String, deck: Deck, extended: JsonObject?, notes: String?): StoredDeck {
        val now = clock()
        val existing = database.deckQueries.selectById(id).executeAsOneOrNull()
        val createdAt = existing?.createdAtEpochMs ?: now
        val noted = notes ?: existing?.notes.orEmpty()
        database.deckQueries.upsert(
            id = id,
            name = name,
            main = CardMapper.joinIds(deck.main),
            extra = CardMapper.joinIds(deck.extra),
            side = CardMapper.joinIds(deck.side),
            notes = noted,
            extendedJson = stored(existing, extended),
            createdAtEpochMs = createdAt,
            updatedAtEpochMs = now,
        )
        return StoredDeck(DeckEntry(id, name, deck, createdAt, now, noted), extended)
    }

    /**
     * Deck [id]'s payload as [change] has it, read and written in one turn: a save that lands meanwhile keeps its cards, its name
     * and its notes (B1252). Whether there is such a deck.
     */
    suspend fun saveExtended(id: String, change: (JsonObject?) -> JsonObject?): Boolean = withContext(ioDispatcher) {
        val now = clock()
        patience.write {
            val row = database.deckQueries.selectById(id).executeAsOneOrNull() ?: return@write false
            val next = change(row.extendedJson?.let(::payload))
            database.deckQueries.upsert(
                id = id,
                name = row.name,
                main = row.main,
                extra = row.extra,
                side = row.side,
                notes = row.notes,
                extendedJson = stored(row, next),
                createdAtEpochMs = row.createdAtEpochMs,
                updatedAtEpochMs = now,
            )
            true
        }
    }

    /** [extended] as [row]'s next. What the row carries and does not read is kept first; where it cannot be, it stays, and the rest is saved beside it. */
    private fun stored(row: DeckEntity?, extended: JsonObject?): String? =
        row?.extendedJson?.takeIf { raw -> payload(raw) == null && raw.isNotBlank() && !unread.keep("deck-${row.id}", raw) }
            ?: extended?.let { json.encodeToString(JsonObject.serializer(), it) }

    /** Saves the result of importing a `.ydk` / `.ydkx` file. */
    suspend fun saveImported(id: String, name: String, document: YdkDocument): StoredDeck =
        save(id, name, document.deck, document.extended)

    suspend fun delete(id: String) = withContext(ioDispatcher) {
        patience.write { database.deckQueries.deleteById(id) }
    }

    suspend fun rename(id: String, name: String) = withContext(ioDispatcher) {
        patience.write { database.deckQueries.rename(name, clock(), id) }
    }

    /** Serialises a saved deck back out to file text for export or sharing. */
    suspend fun exportText(id: String): String? =
        byId(id)?.let { YdkCodec.write(it.toDocument()) }

    private fun payload(raw: String): JsonObject? = runCatching { json.parseToJsonElement(raw) as? JsonObject }.getOrNull()

    private fun toStored(row: DeckEntity): StoredDeck {
        val extended = row.extendedJson?.let { raw ->
            // A deck whose groups and siding do not read is shown without them, and they are kept (B643).
            payload(raw).also { if (it == null && raw.isNotBlank()) unread.keep("deck-${row.id}", raw) }
        }

        return StoredDeck(
            entry = DeckEntry(
                id = row.id,
                name = row.name,
                deck = Deck(
                    main = CardMapper.splitIds(row.main),
                    extra = CardMapper.splitIds(row.extra),
                    side = CardMapper.splitIds(row.side),
                ),
                createdAtEpochMs = row.createdAtEpochMs,
                updatedAtEpochMs = row.updatedAtEpochMs,
                notes = row.notes,
            ),
            extended = extended,
        )
    }
}
