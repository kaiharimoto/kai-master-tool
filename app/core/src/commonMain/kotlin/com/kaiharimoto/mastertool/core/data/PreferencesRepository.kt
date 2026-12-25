package com.kaiharimoto.mastertool.core.data

import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.web.WebLibrary
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json

/**
 * Persistence for layout settings.
 *
 * Stored in the same SQLite database as everything else rather than reaching for
 * DataStore or a settings library: DataStore is Android-only and would need a
 * separate desktop path, and `:core` deliberately carries no platform code. One
 * row in a table the database already has costs nothing and works everywhere.
 *
 * A settings file that cannot be read is never a reason to fail — the defaults
 * are always a usable answer. The document itself is kept first ([Unread]), and
 * one that could not be kept is never written over.
 */
class PreferencesRepository(
    private val database: MasterToolDatabase,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.Default,
    private val unread: Unread = Unread.NOWHERE,
) {
    private val patience = Patience()

    /** The rows that hold a document which neither read nor could be kept elsewhere: nothing is written over them. */
    private val held = MutableStateFlow(emptySet<String>())

    /** The rows looked at since the app was opened: one written before it was ever read is looked at first. */
    private val seen = MutableStateFlow(emptySet<String>())

    /** What the row [key] holds as [read] reads it; null where there is none, or none that reads, and that one is kept first. */
    private suspend fun <T : Any> stored(key: String, read: (String) -> T?): T? =
        look(key, patience.read { row(key) }, read)

    private fun row(key: String) = database.preferenceQueries.selectByKey(key).executeAsOneOrNull()

    private fun <T : Any> look(key: String, text: String?, read: (String) -> T?): T? {
        val out = text?.takeIf { it.isNotBlank() }?.let(read)
        val safe = out != null || text.isNullOrBlank() || unread.keep(key, text)
        held.update { if (safe) it - key else it + key }
        seen.update { it + key }
        return out
    }

    private suspend fun <T : Any> write(key: String, read: (String) -> T?, text: String) = patience.write {
        if (key !in seen.value) look(key, row(key), read)
        if (key !in held.value) database.preferenceQueries.upsert(prefKey = key, prefValue = text)
    }

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private fun <T : Any> reading(of: KSerializer<T>): (String) -> T? = { runCatching { json.decodeFromString(of, it) }.getOrNull() }

    private val classic = reading(UiPreferences.serializer())
    private val neue = reading(NeuePreferences.serializer())
    private val webs = reading(WebLibrary.serializer())

    suspend fun load(): UiPreferences = withContext(ioDispatcher) {
        (stored(KEY, classic) ?: UiPreferences.DEFAULT).sanitised()
    }

    suspend fun save(preferences: UiPreferences) {
        withContext(ioDispatcher) {
            write(KEY, classic, json.encodeToString(UiPreferences.serializer(), preferences.sanitised()))
        }
    }

    /**
     * The desktop builder's own document, under its own key in the same table —
     * a new row, not a new schema. Unreadable reads as the defaults, as above.
     */
    suspend fun loadNeue(): NeuePreferences = withContext(ioDispatcher) {
        (stored(NeuePreferences.KEY, neue) ?: NeuePreferences.DEFAULT)
            .sanitised()
    }

    suspend fun saveNeue(preferences: NeuePreferences) {
        withContext(ioDispatcher) {
            write(NeuePreferences.KEY, neue, json.encodeToString(NeuePreferences.serializer(), preferences.sanitised()))
        }
    }

    /**
     * Every web of decks (Format, 1.0.33), one document under its own key: a new
     * row in the same table, never a schema change. Unreadable reads as none —
     * the decks themselves are safe in the deck table, and show in the library.
     */
    suspend fun loadWebs(): WebLibrary = withContext(ioDispatcher) {
        stored(WebLibrary.KEY, webs) ?: WebLibrary.EMPTY
    }

    suspend fun saveWebs(library: WebLibrary) {
        withContext(ioDispatcher) {
            write(WebLibrary.KEY, webs, json.encodeToString(WebLibrary.serializer(), library))
        }
    }

    /**
     * Tournament prep (1.0.50): events, the test games log, drills and the decklist's
     * details, one document under its own key — a row, never a schema change. It reads
     * forgivingly ([PrepCodec]): a broken row opens an empty page, not a crash.
     */
    suspend fun loadPrep(): PrepDoc = withContext(ioDispatcher) {
        stored(PrepDoc.KEY, PrepCodec::read) ?: PrepDoc.EMPTY
    }

    suspend fun savePrep(doc: PrepDoc) {
        withContext(ioDispatcher) {
            write(PrepDoc.KEY, PrepCodec::read, PrepCodec.encode(doc))
        }
    }

    /**
     * The mark that says which library sync's last agreement was made with (B183, `SyncMemory`): random, a new one with each
     * agreement, and never in a backup or on another device. The Rust app keeps it in the same row.
     */
    suspend fun syncMark(): String? = withContext(ioDispatcher) { patience.read { row(SYNC_MARK) } }

    suspend fun syncMark(next: String) {
        withContext(ioDispatcher) { patience.write { database.preferenceQueries.upsert(prefKey = SYNC_MARK, prefValue = next) } }
    }

    /**
     * What the row [key] holds, as it is stored, where this version cannot read it; null where it reads, or there is none. A
     * backup carries it so: as this version has it, it would be the defaults (B514).
     */
    suspend fun unread(key: String): String? = withContext(ioDispatcher) {
        val read: (String) -> Any? = when (key) {
            KEY -> classic
            NeuePreferences.KEY -> neue
            WebLibrary.KEY -> webs
            else -> PrepCodec::read
        }
        patience.read { row(key) }?.takeIf { it.isNotBlank() && read(it) == null }
    }

    companion object {
        const val KEY = "deckbuilder.ui"

        /** `neue_pages::sync::memory::ROW`. */
        const val SYNC_MARK = "neue.sync.library"
    }
}
