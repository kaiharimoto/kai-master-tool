package com.kaiharimoto.neue.field

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.meta.FieldArchive
import com.kaiharimoto.mastertool.core.ai.meta.FieldBuilder
import com.kaiharimoto.mastertool.core.ai.meta.FieldCluster
import com.kaiharimoto.mastertool.core.ai.meta.FieldProfile
import com.kaiharimoto.mastertool.core.ai.meta.FieldProfiles
import com.kaiharimoto.mastertool.core.ai.meta.FieldShares
import com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot
import com.kaiharimoto.mastertool.core.ai.meta.StrategyRatios
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.mastertool.core.ai.meta.FieldLegality
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import com.kaiharimoto.mastertool.core.remote.DeckFormat
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.TournamentDeck
import com.kaiharimoto.mastertool.core.remote.YgoProDeckDecks
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/**
 * The field as last read (Phase G, G.5): the tournament lists a field tool last fetched, kept in `<data>/field/latest.json`
 * on this device alone (a cache: never synced or backed up), with what is read from them off the frame thread — the
 * strategies, the field's interaction, and the open deck against its own strategy for the inspector's field line.
 */
class FieldCache(private val dir: File, private val h: NeueHolders) {
    private val scope = Background.scope("the field", Dispatchers.Main)

    var snapshot by mutableStateOf<FieldSnapshot?>(null)
        private set

    /** The strategies and the field's interaction, read from [snapshot] by the honest weighting. */
    var read by mutableStateOf<Read?>(null)
        private set

    class Read(val snapshot: FieldSnapshot, val clusters: List<FieldCluster>, val profile: FieldProfile)

    /** The open deck against the strategy most like it: the deck it was read for, and the ratios and how alike (null: none). */
    var ratios by mutableStateOf<Ratios?>(null)
        private set

    class Ratios(val deck: Deck, val read: Read, val ratios: StrategyRatios?, val alike: Double)

    private var loaded = false

    /** Reads the kept snapshot once, the first time anything asks. */
    fun load() {
        if (loaded) return
        loaded = true
        scope.launch {
            val kept = withContext(Dispatchers.IO) { runCatching { File(dir, FILE).takeIf { it.isFile }?.readText()?.let(FieldSnapshot::decode) }.getOrNull() }
            if (kept != null && snapshot == null) adopt(kept)
        }
    }

    /**
     * A field read for any day, kept by its day in `archive/` (G2.3): a past format reads the same lists again, offline. The
     * latest is [keep]'s; a past day's is only archived.
     */
    fun archive(s: FieldSnapshot) {
        scope.launch(Dispatchers.IO) {
            runCatching {
                val d = File(dir, FieldArchive.FOLDER).also { it.mkdirs() }
                val target = File(d, FieldArchive.name(s))
                val tmp = File(d, ".${target.name}.tmp")
                tmp.writeText(FieldSnapshot.encode(s))
                tmp.renameTo(target) || run { target.delete(); tmp.renameTo(target) }
            }
        }
    }

    /** The fields kept by day: their files' names, in their order, since a disk lists them in any and two may be of one day. */
    suspend fun archived(): List<String> =
        withContext(Dispatchers.IO) { File(dir, FieldArchive.FOLDER).list()?.filter { !it.startsWith(".") }?.sorted().orEmpty() }

    /** A kept field read back; null when it does not read. */
    suspend fun archived(key: FieldArchive.Key): FieldSnapshot? = withContext(Dispatchers.IO) {
        runCatching { File(File(dir, FieldArchive.FOLDER), FieldArchive.name(key.day, key.format, key.tier, key.days)).readText().let(FieldSnapshot::decode) }.getOrNull()
    }

    /**
     * A field just read: [s] (its legal lists) kept on disk as the latest and read again, and archived by its day with every
     * list [read] found, legal or not (R12: the filter is applied as the archive is read back, so it says what it left out).
     */
    fun keep(s: FieldSnapshot, read: List<TournamentDeck>? = null) {
        loaded = true
        archive(read?.let { FieldArchive.whole(s, it) } ?: s)
        scope.launch {
            adopt(s)
            withContext(Dispatchers.IO) {
                runCatching {
                    dir.mkdirs()
                    val tmp = File(dir, "$FILE.tmp")
                    tmp.writeText(FieldSnapshot.encode(s))
                    tmp.renameTo(File(dir, FILE)) || run { File(dir, FILE).delete(); tmp.renameTo(File(dir, FILE)) }
                }
            }
        }
    }

    private suspend fun adopt(s: FieldSnapshot) {
        snapshot = s
        ratios = null
        val index = h.builder.index
        read = withContext(Dispatchers.Default) {
            val decks = s.decks()
            val weigh = FieldShares.weigher(decks, FieldShares.Weighting.BUDGET)
            val clusters = FieldBuilder.build(decks, TOP, index::byId, weigh)
            Read(s, clusters, FieldProfiles.of(clusters, index::byId, weigh))
        }
    }

    /** A read under way, and why the last one failed (null: it did not). */
    var reading by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
        private set

    private val source by lazy {
        YgoProDeckDecks(HttpClientFactory.create(), userAgent = "NeueMasterTool/${Platform.version}", clock = System::currentTimeMillis)
    }

    /**
     * Reads the field from YGOPRODeck as `ygopro_field_snapshot` does — tier [tier] and up over [days] days, the lists the
     * banlist does not allow left out — and keeps it: Format's "Read the field", for the person without Ai.
     */
    fun fetch(format: DeckFormat, tier: Int = 2, days: Int = 45) {
        if (reading) return
        reading = true
        problem = null
        scope.launch {
            try {
                val read = source.recent(tier, days, format, maxPages = 6)
                if (read.decks.isEmpty()) {
                    problem = if (read.problems.isNotEmpty()) "YGOPRODeck could not be read: ${read.problems.first()}" else "No ${format.name} results at tier $tier+ in the last $days days."
                    return@launch
                }
                val index = h.builder.index
                val kept = withContext(Dispatchers.Default) {
                    FieldLegality.formatOf(format)?.let { f -> FieldLegality.check(read.decks, index::byId, f).kept } ?: read.decks
                }
                val now = System.currentTimeMillis()
                // Every list read is archived by its day, legal or not (R12); the legal ones are the field.
                if (kept.isEmpty()) {
                    archive(FieldSnapshot.of(now, format, tier, days, null, read.decks))
                    problem = "Every list read is illegal under today's ${format.name} list."
                } else keep(FieldSnapshot.of(now, format, tier, days, null, kept), read = read.decks)
            } catch (e: Exception) {
                problem = Unreachable.of(YgoProDeckDecks.SITE, e)
            } finally {
                reading = false
            }
        }
    }

    /** [deck] against the strategy most like it, read off the frame thread when it is not already. */
    fun ask(deck: Deck) {
        load()
        val r = read ?: return
        if (ratios?.deck == deck && ratios?.read === r) return
        if (deck.main.isEmpty()) return
        val index = h.builder.index
        scope.launch {
            val got = withContext(Dispatchers.Default) {
                val decks = r.clusters.flatMap { it.decks }
                val weigh = FieldShares.weigher(decks, FieldShares.Weighting.BUDGET)
                val closest = StrategyRatios.closest(r.clusters, deck, index::byId)
                if (closest == null) Ratios(deck, r, null, 0.0)
                else Ratios(deck, r, StrategyRatios.of(closest.first.name, closest.first.decks, deck, index::byId, weigh), closest.second)
            }
            if (read === r) ratios = got
        }
    }

    companion object {
        const val FILE = "latest.json"

        /** Strategies read from the kept lists. */
        const val TOP = 12

        /** A deck at least this alike to a strategy is "like" its lists: the inspector speaks of them. */
        const val ALIKE = 0.3
    }
}
