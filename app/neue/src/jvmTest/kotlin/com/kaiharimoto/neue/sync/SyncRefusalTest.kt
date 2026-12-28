package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.FolderNames
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import kotlin.coroutines.CoroutineContext
import org.junit.Assume.assumeTrue
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The app's own side of a sync against a made-up newer device (B198, B199): what this build cannot place or read is left alone. */
class SyncRefusalTest {
    /** One at a time, as the window's thread is: a deck's load is done with the builder before anything else is asked of it. */
    private val window = Dispatchers.Default.limitedParallelism(1)
    private val scope = CoroutineScope(SupervisorJob() + window)

    private class Store : SyncStore {
        override val label = "Test"
        val data = mutableMapOf<String, ByteArray>()
        override suspend fun list(folder: String) = data.keys.filter { it.startsWith("$folder/") }.map { it.substringAfter('/') }
        /** Done before the next read, or the next write, of a name it takes: what a person does in the midst of a sync. */
        var onRead: (suspend (String) -> Boolean)? = null
        var onWrite: (suspend (String) -> Boolean)? = null
        override suspend fun read(name: String): ByteArray? {
            if (onRead?.invoke(name) == true) onRead = null
            return data[name]?.copyOf()
        }
        override suspend fun write(name: String, bytes: ByteArray) {
            if (onWrite?.invoke(name) == true) onWrite = null
            data[name] = bytes.copyOf()
        }
        override suspend fun delete(name: String) { data -= name }
    }

    private var now = 10_000_000_000_000L

    /** The newer device: it places everything. */
    private inner class Newer(val store: SyncStore) : SyncLocal {
        val items = mutableMapOf<String, Pair<ByteArray, Long>>()
        var state = SyncState("newer")
        fun put(path: String, text: String) { items[path] = text.encodeToByteArray() to now++ }
        fun text(path: String) = items[path]?.first?.decodeToString()
        override suspend fun snapshot() = items.mapValues { LocalItem.of(it.value.first, it.value.second) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items -= path else items[path] = bytes to now++
            return true
        }
        suspend fun sync() { state = SyncEngine(store, this, "newer", "newer", { now++ }).run(state).first }
    }

    /** The library's own threads, a person's hand let in before the work that is [left] works away. */
    private class Interrupted : CoroutineDispatcher() {
        @Volatile var left = -1
        var first: () -> Unit = {}
        override fun dispatch(context: CoroutineContext, block: Runnable) {
            val now = left == 0
            if (left >= 0) left--
            Dispatchers.IO.dispatch(context, if (now) Runnable { first(); block.run() } else block)
        }
    }

    private inner class Here(val h: NeueHolders, val store: Store, val windows: Boolean = false, val folds: Boolean = false) {
        private val seen = SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { now++ }
        var state = SyncState("here")
        /** As `SyncCenter` runs one: what was agreed is written down once it is all on the disk. */
        suspend fun sync() {
            val next = SyncEngine(store, NeueSyncLocal(h, seen, windows = windows, names = FolderNames(folds)), "here", "here", { now++ }).run(state).first
            h.kept()
            state = next
        }
    }

    private suspend fun holders(library: CoroutineDispatcher = Dispatchers.IO, opened: (JdbcSqliteDriver) -> Unit = {}): NeueHolders {
        val h = TestHolders.make(scope, library = library, opened = opened)
        h.prep.load()
        withTimeout(10_000) { while (!h.webs.loaded || !h.prep.loaded) delay(10) }
        return h
    }

    /** Three rounds in each order: every one of [paths] stays on the newer device as it was. */
    private suspend fun stay(here: Here, newer: Newer, vararg paths: String) {
        val was = paths.associateWith { assertNotNull(newer.text(it)) }
        fun same() = was.forEach { (path, text) -> assertEquals(text, newer.text(path), path) }
        repeat(3) { here.sync(); newer.sync(); same() }
        repeat(3) { newer.sync(); here.sync(); same() }
        newer.sync()
        same()
    }

    private suspend fun stays(path: String, here: Here, newer: Newer) = stay(here, newer, path)

    /** This device with what it agreed on a disk of its own, and an app that may end as it deletes something: before that, or after. */
    private inner class Kept(val h: NeueHolders, val store: SyncStore) {
        private val dir = Files.createTempDirectory("sync").toFile()
        private var mark: String? = null
        private val library = object : SyncMemory.Library {
            override suspend fun mark() = mark
            override suspend fun mark(next: String) { mark = next }
        }
        private fun files(memory: SyncMemory) = NeueSyncLocal(h, SeenTimes(File(dir, "seen.json")) { now++ }, memory = memory)

        suspend fun sync(ends: String? = null, done: Boolean = false) {
            val memory = SyncMemory(dir, library) { emptyList() }
            val state = memory.read("there") { "here" }
            val files = files(memory)
            val local = object : SyncLocal by files {
                override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
                    val now = bytes == null && path == ends
                    if (now && !done) error("the app ended")
                    return files.apply(path, bytes).also { if (now) error("the app ended") }
                }
            }
            val next = try { SyncEngine(store, local, "here", "here", { now++ }).run(state).first } finally { files.close() }
            h.kept()
            memory.write(next, "there")
        }

        /** As `SyncCenter.began`. */
        suspend fun opens() = SyncMemory(dir, library) { emptyList() }.let { memory -> memory.began { files(memory).isHere(it) } }
    }

    /**
     * Decks changed, made and deleted by one device at a time, over syncs of this one that end anywhere, in a folder of this computer: what
     * was done last is what both have, and there is no copy, since nothing was edited twice unseen (B1239, B1281 and B1285 together).
     */
    @Test
    fun aSyncThatEndsAnywhereInAFolderHereKeepsTheLastWordAndMakesNoCopies() = runBlocking {
        var early = 0
        var ahead = 0
        var undone = 0
        for (seed in 0 until (System.getenv("NEUE_PLAYS")?.toInt() ?: 4)) {
            val dice = kotlin.random.Random(seed)
            var left = -1
            val base = Store()
            val cut = object : SyncStore by base {
                override val near = true
                fun there() { if (left == 0) throw SyncException("gone") else if (left > 0) left-- }
                override suspend fun list(folder: String) = there().let { base.list(folder) }
                override suspend fun read(name: String) = there().let { base.read(name) }
                override suspend fun write(name: String, bytes: ByteArray) = there().let { base.write(name, bytes) }
            }
            val here = Kept(holders(), cut)
            val newer = Newer(base)
            val library = here.h.deps.deckRepository
            val ids = listOf("a", "b", "c", "d", "e")
            val last = ids.associateWith { "$it first" }.toMutableMap<String, String?>()
            fun words(name: String) = SyncedDeck(name, listOf(900000001)).bytes().decodeToString()
            suspend fun ours() = library.all().associate { it.entry.id to it.entry.name }
            fun theirs() = newer.items.filterKeys { it.startsWith(SyncedDeck.FOLDER) }
                .entries.associate { (path, held) -> SyncedDeck.idOf(path)!! to SyncedDeck.read(held.first)!!.name }
            ids.forEach { newer.put(SyncedDeck.path(it), words("$it first")) }
            newer.sync()
            repeat(2) { here.sync(); newer.sync() }
            for (step in 0 until 12) {
                val mine = dice.nextBoolean()
                for (id in ids) {
                    val held = (if (mine) ours() else theirs())[id]
                    if (held != last[id] || dice.nextInt(3) == 0) continue
                    val name = "$id $seed $step".takeIf { held == null || dice.nextInt(3) > 0 }
                    last[id] = name
                    when {
                        mine && name == null -> library.delete(id)
                        mine -> library.save(id, name!!, Deck(main = listOf(CardId(900000002 + step))), null)
                        name == null -> newer.items -= SyncedDeck.path(id)
                        else -> newer.put(SyncedDeck.path(id), words(name))
                    }
                }
                repeat(2) { if (mine) here.sync() else newer.sync() }
                if (!mine) repeat(dice.nextInt(3)) {
                    val before = ours()
                    val going = ids.firstOrNull { last[it] == null && it in before }?.takeIf { dice.nextInt(3) > 0 }
                    left = if (going != null) -1 else dice.nextInt(14)
                    val ended = runCatching { here.sync(ends = going?.let(SyncedDeck::path), done = dice.nextBoolean()) }.isFailure
                    left = -1
                    if (ended) early++
                    if (ended && going != null) undone++
                    val now = ours()
                    if (ended && now != before) {
                        ahead++
                        // One that came, and was deleted here before the sync had come to an end.
                        for (id in ids) if (last[id] != null && now[id] == last[id] && before[id] != last[id] && dice.nextBoolean()) {
                            library.delete(id)
                            last[id] = null
                        }
                    }
                    if (dice.nextBoolean()) here.opens()
                }
                repeat(2) { here.sync(); newer.sync() }
                val whole = last.filterValues { it != null }
                assertEquals<Map<String, String?>>(whole, ours(), "seed $seed step $step: here")
                assertEquals<Map<String, String?>>(whole, theirs(), "seed $seed step $step: there")
            }
        }
        assertTrue(early > 0 && ahead > 0 && undone > 0)
    }

    /**
     * B1285, through the app's own side: the app ended as it was deleting a note and a web that are gone elsewhere. What was not done is
     * done by the next sync; and what the person put back once it had been, each with the time it had, stays.
     */
    @Test
    fun whatWasBeingDeletedAsTheAppEndedGoesAndWhatIsPutBackStays() = runBlocking {
        for (putBack in listOf(false, true)) {
            val store = Store()
            val here = Kept(holders(), store)
            val newer = Newer(store)
            val kept = DeckWeb(id = "w-$putBack", name = "A field", updatedAtEpochMs = 5)
            val web = NeueSyncLocal.webPath(kept.id)
            val note = "ai/decks/back-$putBack.md"
            val place = File(here.h.ai.files.root, "decks/back-$putBack.md")
            newer.put(web, Sync.json.encodeToString(DeckWeb.serializer(), kept))
            newer.put(note, "- Lead with it.")
            newer.sync()
            repeat(2) { here.sync(); newer.sync() }
            val time = place.lastModified()
            assertTrue(place.isFile && here.h.webs.library.byId(kept.id) != null)
            newer.items -= listOf(web, note)
            newer.sync()
            // The note goes first. Before anything went, or as the last of the two had gone.
            assertTrue(runCatching { here.sync(ends = if (putBack) web else note, done = putBack) }.isFailure)
            here.h.kept()
            assertEquals(!putBack, place.isFile)
            assertEquals(!putBack, here.h.webs.library.byId(kept.id) != null)
            here.opens()
            if (putBack) {
                withContext(window) { here.h.webs.adopt(kept) }
                place.writeText("- Lead with it.")
                assertTrue(place.setLastModified(time))
            }
            repeat(2) { here.sync(); newer.sync() }
            assertEquals(putBack, place.isFile)
            assertEquals(putBack, here.h.webs.library.byId(kept.id) != null)
            assertEquals(putBack to putBack, (newer.text(note) != null) to (newer.text(web) != null))
        }
    }

    @Test
    fun aPathThisBuildHasNoPlaceForIsNotDeletedOnTheNewerDevice() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val unknown = listOf(
            "seeds/one.json", "prefs/new.json", "decks/a/b.json", "webs/a.bin", "ai/courses/c/course.json", "deckversions/d/new.bin",
            "present/p/takes/t/camera.mkv", "world/w/.py/ygo.py", "world/w/half.tmp", "effects/cache/new.bin", "duel/current.json", "duel/logged.txt",
        ).filter { !NeueSyncLocal.known(it) }
        assertTrue(unknown.size >= 10, "$unknown")
        unknown.forEach { newer.put(it, "made up") }
        newer.sync()
        unknown.forEach { stays(it, here, newer) }
        assertTrue(here.state.items.keys.none { it in unknown })
    }

    /** What came and is only in memory was not taken: after a restart the older one here would go out over it. */
    @Test
    fun whatTheDiskRefusesIsNotTaken() = runBlocking {
        val store = Store()
        lateinit var disk: JdbcSqliteDriver
        val h = holders(opened = { disk = it })
        val repository = h.deps.preferencesRepository
        val newer = Newer(store)
        val here = Here(h, store)
        here.sync()
        for (path in listOf("webs/w.json", NeueSyncLocal.PREP, SyncedPrefs.PATH, SyncedPrefs.FORMAT_PATH)) {
            newer.sync()
            val text = when (path) {
                NeueSyncLocal.PREP -> PrepCodec.encode(PrepDoc(active = "theirs"))
                SyncedPrefs.PATH -> SyncedPrefs.extract(NeuePreferences(foil = "off")).decodeToString()
                SyncedPrefs.FORMAT_PATH -> SyncedPrefs.extractFormat(UiPreferences(searchEffects = false)).decodeToString()
                else -> Sync.json.encodeToString(DeckWeb.serializer(), DeckWeb("w", "Theirs", updatedAtEpochMs = now))
            }
            newer.put(path, text)
            newer.sync()
            disk.execute(null, "PRAGMA query_only = ON", 0)
            assertTrue(runCatching { here.sync() }.isFailure, path)
            assertTrue(here.state.items[path]?.hash != newer.state.items[path]?.hash, path)
            disk.execute(null, "PRAGMA query_only = OFF", 0)
            here.sync()
            // On the disk as the sync ends, not some seconds later.
            when (path) {
                NeueSyncLocal.PREP -> assertEquals("theirs", repository.loadPrep().active)
                SyncedPrefs.PATH -> assertEquals("off", repository.loadNeue().foil)
                SyncedPrefs.FORMAT_PATH -> assertEquals(false, repository.load().searchEffects)
                else -> assertEquals("Theirs", repository.loadWebs().byId("w")?.name)
            }
        }
    }

    /** B144: what the person changes here while its newer version is on its way is not written over, nor taken for that one. */
    @Test
    fun whatIsChangedHereWhileItsNewerVersionIsFetchedStays() = runBlocking {
        val h = holders()
        val replay = "duel/replays/r-${System.nanoTime()}.json"
        val file = File(Platform.dataDir, replay)
        fun web(name: String, at: Long) = DeckWeb("w", name, updatedAtEpochMs = at)
        /** Each kind: its path, theirs, a change made here, and what stands here. */
        class Kind(val path: String, val theirs: String, val change: () -> Unit, val own: String, val here: () -> String?)
        val kinds = listOf(
            Kind(replay, """{"by":"theirs"}""", { file.writeText("""{"by":"here"}""") }, """{"by":"here"}""") { file.takeIf { it.isFile }?.readText() },
            Kind("webs/w.json", Sync.json.encodeToString(DeckWeb.serializer(), web("Theirs", now)), { h.webs.adopt(web("Here", 7)) }, "Here") { h.webs.library.byId("w")?.name },
            Kind(NeueSyncLocal.PREP, PrepCodec.encode(PrepDoc(active = "theirs")), { h.prep.commit(PrepDoc(active = "here")) }, "here") { h.prep.doc.active },
            Kind(SyncedPrefs.PATH, SyncedPrefs.extract(NeuePreferences(foil = "off")).decodeToString(), { h.neue.update { it.copy(foil = "classic") } }, "classic") { h.neue.prefs.foil },
            Kind(SyncedPrefs.FORMAT_PATH, SyncedPrefs.extractFormat(UiPreferences(searchEffects = false)).decodeToString(), { h.setFormat(Format.OCG) }, "OCG") { h.layout.preferences.format.name },
        )
        file.parentFile.mkdirs()
        file.writeText("{}")
        h.webs.adopt(web("First", 5))
        try {
            for (kind in kinds) {
                val store = Store()
                val here = Here(h, store)
                val newer = Newer(store)
                here.sync()
                newer.sync()
                newer.put(kind.path, kind.theirs)
                newer.sync()
                store.onRead = { name -> name.startsWith("blobs/").also { fetched -> if (fetched) withContext(window) { kind.change() } } }
                here.sync()
                assertNull(store.onRead, "it was changed")
                assertEquals(kind.own, kind.here(), kind.path)
                assertTrue(here.state.items[kind.path]?.hash != newer.state.items[kind.path]?.hash, "not taken for the one that came: ${kind.path}")
                // Settled by the next, as two edits are; and once it stands, what comes is taken as ever.
                repeat(2) { here.sync(); newer.sync() }
                newer.put(kind.path, kind.theirs)
                newer.sync()
                here.sync()
                assertEquals(newer.state.items[kind.path]?.hash, here.state.items[kind.path]?.hash, kind.path)
            }
        } finally {
            file.delete()
        }
    }

    /** Rewritten with the length and the time it had, a file reads as unchanged until what came is refused; then it is read again. */
    @Test
    fun aFileRewrittenWithItsLengthAndTimeIsNotRefusedForGood() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val replay = "duel/replays/r-${System.nanoTime()}.json"
        val file = File(Platform.dataDir, replay)
        file.parentFile.mkdirs()
        try {
            file.writeText("""{"by":"one"}""")
            here.sync()
            newer.sync()
            val time = file.lastModified()
            file.writeText("""{"by":"two"}""")
            assertTrue(file.setLastModified(time))
            newer.put(replay, """{"by":"theirs"}""")
            newer.sync()
            here.sync()
            assertEquals("""{"by":"two"}""", file.readText())
            here.sync()
            newer.sync()
            assertEquals(file.readText(), newer.text(replay))
            assertEquals(newer.state.items[replay]?.hash, here.state.items[replay]?.hash)
        } finally {
            file.delete()
        }
    }

    /** B147: nor does this device's older deck go out over one in a shape it cannot read. */
    @Test
    fun anOlderDeckIsNotSentOverOneThatDoesNotRead() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        here.h.deps.deckRepository.save("fox", "Fox", Deck(main = listOf(CardId(900000001))))
        here.sync()
        newer.sync()
        newer.put("decks/fox.json", """{"name":{"text":"Fox"},"main":"new"}""")
        newer.sync()
        stays("decks/fox.json", here, newer)
        assertEquals("Fox", here.h.deps.deckRepository.byId("fox")?.entry?.name)
    }

    /** B572: written on a Mac, such a file stopped every sync on the PC; left out, it is no deletion, and the rest goes on. */
    @Test
    fun aFileWindowsHasNoNameForStopsNothingThereAndIsNotDeletedOnTheMac() = runBlocking {
        val odd = arrayOf("world/w/files/con.js", "ai/what?.md", "world/w/files/lpt1/x.js", "world/w/files/a.")
        for (windows in listOf(true, false)) {
            val store = Store()
            val here = Here(holders(), store, windows)
            val newer = Newer(store)
            odd.forEach { newer.put(it, "made up") }
            newer.put("decks/con.json", SyncedDeck("Moss", listOf(900000001), emptyList(), emptyList()).bytes().decodeToString())
            newer.sync()
            stay(here, newer, *odd)
            assertEquals(if (windows) 0 else odd.size, here.state.items.keys.count { it in odd }, "$windows")
            assertEquals("Moss", here.h.deps.deckRepository.byId("con")?.entry?.name, "a deck is no file")
        }
    }

    /** The files of the world [id] here, by the names the disk has. */
    private fun files(id: String): Map<String, String> = File(Platform.dataDir, "world/$id/files").let { at -> at.walkTopDown().filter { it.isFile }.associate { it.relativeTo(at).invariantSeparatorsPath to it.readText() } }

    private fun Newer.files(id: String) = items.keys.filter { it.startsWith("world/$id/files/") }.associate { it.removePrefix("world/$id/files/") to text(it) }

    /** As a disk that has one file for both, and as this one is where it tells capitals apart. */
    private val disks = File(Platform.dataDir, "Capitals").let { at ->
        at.writeText("")
        val one = File(Platform.dataDir, "CAPITALS").exists()
        at.delete()
        if (one) listOf(true) else listOf(true, false)
    }

    private fun world() = "case-" + java.util.UUID.randomUUID()

    /**
     * B1064: a PC has one file for `Readme.md` and `README.md`. One renamed so elsewhere was written over by its new name, deleted by its
     * old one, and then reported as deleted to every device. On a disk that has both, the rename goes through at once.
     */
    @Test
    fun aFileRenamedInItsCapitalsAloneIsOnBothDevices() = runBlocking {
        val ways = listOf("Readme.md" to "README.md", "README.md" to "readme.md", "Notes/a.md" to "notes/a.md", "notes/deep/a.md" to "Notes/deep/a.md")
        for (folds in disks) for ((was, now) in ways) for (hereFirst in listOf(true, false)) for (renamedHere in listOf(true, false)) {
            val id = world()
            val what = "$was to $now, folds $folds, here first $hereFirst, renamed here $renamedHere"
            val store = Store()
            val here = Here(holders(), store, folds = folds)
            val newer = Newer(store)
            suspend fun both() = if (hereFirst) { here.sync(); newer.sync() } else { newer.sync(); here.sync() }
            newer.put("world/$id/files/$was", "made up")
            repeat(3) { both() }
            assertEquals(mapOf(was to "made up"), files(id), what)
            if (renamedHere) {
                val at = File(Platform.dataDir, "world/$id/files")
                val (from, to) = was.substringBefore('/') to now.substringBefore('/')
                assertTrue(File(at, from).renameTo(File(at, to)))
            } else {
                newer.items.remove("world/$id/files/$was")
                newer.put("world/$id/files/$now", "made up")
            }
            repeat(if (folds) 3 else 2) { both() }
            repeat(2) {
                assertEquals(mapOf(now to "made up"), files(id), what)
                assertEquals<Map<String, String?>>(mapOf(now to "made up"), newer.files(id), what)
                both()
            }
            File(Platform.dataDir, "world/$id").deleteRecursively()
        }
    }

    /** B1064: of two such files a PC holds one; the other stays where it is, whichever came first, and the rest goes on. */
    @Test
    fun twoFilesThatDifferInCapitalsAloneStayWhereBothAre() = runBlocking {
        for (folds in disks) for ((one, other) in listOf("Notes.md" to "notes.md", "Notes/a.md" to "notes/b.md")) for (together in listOf(true, false)) {
            val id = world()
            val what = "$one and $other, folds $folds, together $together"
            val store = Store()
            val here = Here(holders(), store, folds = folds)
            val newer = Newer(store)
            val (first, second) = "world/$id/files/$one" to "world/$id/files/$other"
            newer.put(first, "one")
            if (!together) { newer.sync(); here.sync() }
            newer.put(second, "other")
            newer.put("world/$id/files/z.md", "after them")
            stay(here, newer, first, second, "world/$id/files/z.md")
            val all = mapOf(one to "one", other to "other", "z.md" to "after them")
            assertEquals(if (folds) all - other else all, files(id), what)
            // The one it holds goes on being itself, and once that is gone the other comes.
            newer.put(first, "one, edited")
            repeat(2) { newer.sync(); here.sync() }
            assertEquals("one, edited", files(id)[one], what)
            newer.items.remove(first)
            repeat(3) { newer.sync(); here.sync() }
            assertEquals(mapOf(other to "other", "z.md" to "after them"), files(id), what)
            File(Platform.dataDir, "world/$id").deleteRecursively()
        }
    }

    /** B1064: an app of before took both, wrote one over the other, and would have said at its next sync that the first is deleted. */
    @Test
    fun whatAnAppOfBeforeWroteOverIsNotDeletedElsewhere() = runBlocking {
        val id = world()
        val store = Store()
        val here = Here(holders(), store, folds = true)
        val newer = Newer(store)
        val both = listOf("world/$id/files/Notes.md", "world/$id/files/notes.md")
        both.forEach { newer.put(it, it.substringAfterLast('/')) }
        newer.sync()
        here.sync()
        here.state = here.state.copy(items = here.state.items + newer.state.items.filterKeys { it in both })
        val at = File(Platform.dataDir, "world/$id/files")
        File(at, "Notes.md").delete()
        File(at, "notes.md").writeText("notes.md")
        stay(here, newer, *both.toTypedArray())
        File(Platform.dataDir, "world/$id").deleteRecursively()
        Unit
    }

    /** B1081: a file takes the name of a folder whose files are gone, or a folder that of a file. It is on both devices, whoever is first. */
    @Test
    fun aFileMayTakeAFoldersNameAndAFolderAFiles() = runBlocking {
        val ways = listOf("notes/a.md" to "notes", "notes/deep/a.md" to "notes", "notes/deep/a.md" to "notes/deep", "notes" to "notes/a.md", "notes" to "notes/deep/a.md")
        for ((was, now) in ways) for (hereFirst in listOf(true, false)) {
            val id = world()
            val what = "$was to $now, here first $hereFirst"
            val store = Store()
            val here = Here(holders(), store)
            val newer = Newer(store)
            suspend fun both() = if (hereFirst) { here.sync(); newer.sync() } else { newer.sync(); here.sync() }
            newer.put("world/$id/files/$was", "made up")
            repeat(3) { both() }
            assertEquals(mapOf(was to "made up"), files(id), what)
            newer.items.remove("world/$id/files/$was")
            newer.put("world/$id/files/$now", "of another kind")
            // One more than any other change: a file waits where the folder's own files go in the same sync.
            repeat(3) { both() }
            repeat(2) {
                assertEquals(mapOf(now to "of another kind"), files(id), what)
                assertEquals<Map<String, String?>>(mapOf(now to "of another kind"), newer.files(id), what)
                both()
            }
            File(Platform.dataDir, "world/$id").deleteRecursively()
        }
    }

    /** B1081: where the folder holds a file made here since, neither is lost: the other waits, and the rest goes on. */
    @Test
    fun aFileWhoseNameIsAFoldersWithFilesWaits() = runBlocking {
        val id = world()
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val mine = File(Platform.dataDir, "world/$id/files/notes/mine.md")
        mine.parentFile.mkdirs()
        mine.writeText("made here")
        newer.put("world/$id/files/notes", "a file")
        newer.put("world/$id/files/z.md", "after it")
        stay(here, newer, "world/$id/files/notes", "world/$id/files/z.md")
        assertEquals(mapOf("notes/mine.md" to "made here", "z.md" to "after it"), files(id))
        mine.delete()
        repeat(3) { newer.sync(); here.sync() }
        assertEquals(mapOf("notes" to "a file", "z.md" to "after it"), files(id))
        File(Platform.dataDir, "world/$id").deleteRecursively()
        Unit
    }

    /**
     * B1081: a file here that nothing can take the place of, as one another program holds open on Windows. Neither its newer version nor
     * its deletion is taken for done, and the older one here does not go out over them. Asked where `chattr` may hold a file.
     */
    @Test
    fun aFileThatCannotBeReplacedHereIsNotSentOverTheNewerOne() = runBlocking {
        fun held(file: File, on: Boolean) = runCatching {
            ProcessBuilder("chattr", if (on) "+i" else "-i", file.path).redirectErrorStream(true).start().also { it.inputStream.readBytes() }.waitFor() == 0
        }.getOrDefault(false)
        val id = world()
        val path = "world/$id/files/a.md"
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        newer.put(path, "older")
        newer.sync()
        here.sync()
        val file = File(Platform.dataDir, path)
        assertEquals("older", file.readText())
        assumeTrue("no file can be held here", held(file, true))
        try {
            newer.put(path, "newer")
            stay(here, newer, path)
            assertEquals(mapOf("a.md" to "older"), files(id))
            assertEquals(listOf("a.md"), file.parentFile.list().orEmpty().toList())
            held(file, false)
            repeat(2) { here.sync(); newer.sync() }
            assertEquals("newer", file.readText())
            // Nor is it brought back where its deletion could not be made here.
            held(file, true)
            newer.items.remove(path)
            repeat(3) { newer.sync(); here.sync() }
            assertNull(newer.text(path))
            assertEquals("newer", file.readText())
        } finally {
            held(file, false)
        }
        repeat(2) { here.sync(); newer.sync() }
        assertTrue(!file.exists())
        File(Platform.dataDir, "world/$id").deleteRecursively()
        Unit
    }

    /** B1081: a link in a folder leads where no sync may go. The folder it is in keeps its name, and what the link leads to is whole. */
    @Test
    fun aFolderWithALinkInItKeepsItsName() = runBlocking {
        val id = world()
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val outside = Files.createTempDirectory("outside").toFile()
        File(outside, "empty").mkdirs()
        val folder = File(Platform.dataDir, "world/$id/files/notes").also { it.mkdirs() }
        val link = File(folder, "link")
        assumeTrue("this system makes no links", runCatching { Files.createSymbolicLink(link.toPath(), outside.toPath()) }.isSuccess)
        newer.put("world/$id/files/notes", "a file")
        newer.put("world/$id/files/z.md", "after it")
        stay(here, newer, "world/$id/files/notes", "world/$id/files/z.md")
        assertTrue(Files.isSymbolicLink(link.toPath()), "the link went")
        assertTrue(File(outside, "empty").isDirectory, "a folder outside the data folder was deleted")
        link.delete()
        File(Platform.dataDir, "world/$id").deleteRecursively()
        outside.deleteRecursively()
        Unit
    }

    /** B1064: whatever both do to one name before either hears of it, they come to rest, and what stood last on either is on one of them. */
    @Test
    fun whateverBothDoToOneNameNothingGoes() = runBlocking {
        for (folds in disks) for (hereFirst in listOf(true, false)) for (mine in listOf("Other.md", "README.md", "readme.md", "edit", "delete", "nothing")) for (theirs in listOf("README.md", "readme.md", "edit", "delete")) {
            val id = world()
            val what = "folds $folds, here first $hereFirst, here $mine, there $theirs"
            val store = Store()
            val here = Here(holders(), store, folds = folds)
            val newer = Newer(store)
            suspend fun both() = if (hereFirst) { here.sync(); newer.sync() } else { newer.sync(); here.sync() }
            val at = "world/$id/files"
            newer.put("$at/Readme.md", "made up")
            repeat(3) { both() }
            val file = File(Platform.dataDir, "$at/Readme.md")
            when (mine) {
                "edit" -> file.writeText("edited here")
                "delete" -> assertTrue(file.delete())
                "nothing" -> Unit
                else -> assertTrue(file.renameTo(File(file.parentFile, mine)))
            }
            when (theirs) {
                "edit" -> newer.put("$at/Readme.md", "edited there")
                "delete" -> newer.items.remove("$at/Readme.md")
                else -> { newer.items.remove("$at/Readme.md"); newer.put("$at/$theirs", "made up") }
            }
            repeat(4) { both() }
            val held = files(id) to newer.files(id)
            both()
            assertEquals(held, files(id) to newer.files(id), "$what: there is always more to say")
            fun last(does: String, where: String) = when (does) { "edit" -> "edited $where"; "delete", "nothing" -> null; else -> "made up" }
            val all = held.first.values + held.second.values
            // Of two edits of one file the later stands, and the other is put aside.
            if (mine == "edit" && theirs == "edit") assertTrue(all.any { it in listOf("edited here", "edited there") }, what)
            else for (text in listOfNotNull(last(mine, "here"), last(theirs, "there"))) assertTrue(text in all, "$what: $text is gone, $held")
            File(Platform.dataDir, "world/$id").deleteRecursively()
        }
    }

    @Test
    fun aDeckThatDoesNotReadIsNeitherAgreedNorDeleted() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        newer.put("decks/fox.json", """{"name":{"text":"Fox"},"main":"new"}""")
        newer.sync()
        stays("decks/fox.json", here, newer)
        assertNull(here.h.deps.deckRepository.byId("fox"))
        newer.items["decks/fox.json"] = SyncedDeck("Fox", listOf(900000001), emptyList(), emptyList()).bytes() to now++
        newer.sync()
        here.sync()
        assertEquals("Fox", here.h.deps.deckRepository.byId("fox")?.entry?.name)
    }

    @Test
    fun aWebThatDoesNotReadLeavesThePersonsAsItIs() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        here.h.webs.adopt(DeckWeb("w", "Mine", updatedAtEpochMs = 5))
        here.sync()
        newer.sync()
        newer.put("webs/w.json", """{"id":"w","name":["new"]}""")
        newer.sync()
        stays("webs/w.json", here, newer)
        assertEquals("Mine", here.h.webs.library.byId("w")?.name)
        // One that says it is another web is not that web's either.
        newer.put("webs/w.json", Sync.json.encodeToString(DeckWeb.serializer(), DeckWeb("other", "Other")))
        newer.sync()
        stays("webs/w.json", here, newer)
        assertNull(here.h.webs.library.byId("other"))
        newer.items -= "webs/w.json"
        newer.sync()
        here.sync()
        assertNull(here.h.webs.library.byId("w"), "a deletion is still a deletion")
    }

    @Test
    fun aPrepOrSettingsThatDoNotReadAreNeverSavedOverThePersons() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val mine = PrepDoc(active = "event")
        here.h.prep.commit(mine)
        here.h.neue.update { it.copy(theme = NeueTheme.INK) }
        here.sync()
        newer.sync()
        newer.put(NeueSyncLocal.PREP, """{"active":{"new":1}}""")
        newer.put(SyncedPrefs.PATH, """{"theme":{"new":1}}""")
        newer.sync()
        stay(here, newer, NeueSyncLocal.PREP, SyncedPrefs.PATH)
        assertEquals(mine, here.h.prep.doc)
        assertEquals(NeueTheme.INK, here.h.neue.prefs.theme)
        newer.put(NeueSyncLocal.PREP, PrepCodec.encode(PrepDoc(active = "theirs")))
        newer.sync()
        here.sync()
        assertEquals("theirs", here.h.prep.doc.active)
    }

    @Test
    fun theOpenDecksUnsavedEditsHoldTheOtherVersionUntilTheyAreSaved() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val h = here.h
        h.deps.deckRepository.save("fox", "Fox", Deck(main = listOf(CardId(900000001))))
        here.sync()
        newer.sync()
        h.builder.load("fox")
        withTimeout(10_000) { while (h.builder.deckId != "fox") delay(10) }
        withContext(window) { h.builder.rename("Fox, edited") }
        assertTrue(h.builder.dirty)
        newer.items["decks/fox.json"] = SyncedDeck("Theirs", listOf(900000002), emptyList(), emptyList()).bytes() to now++
        newer.sync()
        stays("decks/fox.json", here, newer)
        assertEquals(1, h.deps.deckRepository.all().size, "no copy a sync")
        withContext(window) { h.builder.save(quiet = true) }
        withTimeout(10_000) { while (h.builder.dirty) delay(10) }
        here.sync()
        newer.sync()
        val names = h.deps.deckRepository.all().map { it.entry.name }
        assertTrue(names.any { "Fox, edited" in it } && names.any { "Theirs" in it }, "both are kept: $names")
        assertFalse(newer.state.items.values.any { it.deleted })
    }

    private suspend fun saved(h: NeueHolders) {
        withContext(window) { h.builder.save(quiet = true) }
        withTimeout(10_000) { while (h.builder.dirty) delay(10) }
    }

    /** `fox` in the library, agreed by both devices and open here, and the other device's own version of it sent. */
    private suspend fun open(here: Here, newer: Newer, theirs: SyncedDeck) {
        val h = here.h
        h.deps.deckRepository.save("fox", "Fox", Deck(main = listOf(CardId(900000001))))
        here.sync()
        newer.sync()
        h.builder.load("fox")
        withTimeout(10_000) { while (h.builder.deckId != "fox") delay(10) }
        newer.items["decks/fox.json"] = theirs.bytes() to now++
        newer.sync()
    }

    /** B330: a deck that came is on the builder at once, so an edit made before the sync has ended is of it. */
    @Test
    fun anEditMadeBeforeTheSyncHasEndedIsOfTheDeckThatCame() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val h = here.h
        open(here, newer, SyncedDeck("Theirs", listOf(900000002, 900000003), emptyList(), emptyList()))
        store.onWrite = { name ->
            (name.startsWith("devices/")).also { ends ->
                if (ends) {
                    assertEquals("Theirs", h.builder.deckName, "it is on the builder before the sync has ended")
                    withContext(window) { h.builder.rename("Theirs, edited") }
                    saved(h)
                }
            }
        }
        here.sync()
        assertNull(store.onWrite, "it was edited")
        val kept = h.deps.deckRepository.all().single().entry
        assertEquals("Theirs, edited" to listOf(900000002, 900000003), kept.name to kept.deck.main.map { it.value })
    }

    /** B330: the open deck saved once the sync has begun is not written over; both are kept by the next. */
    @Test
    fun aDeckSavedSinceTheSyncBeganIsNotWrittenOver() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val h = here.h
        open(here, newer, SyncedDeck("Theirs", listOf(900000002), emptyList(), emptyList()))
        store.onRead = { name ->
            (name.startsWith("blobs/")).also { fetched ->
                if (fetched) {
                    withContext(window) { h.builder.rename("Fox, edited") }
                    saved(h)
                }
            }
        }
        here.sync()
        assertNull(store.onRead, "it was edited")
        assertEquals(listOf("Fox, edited"), h.deps.deckRepository.all().map { it.entry.name })
        repeat(3) { here.sync(); newer.sync() }
        val names = h.deps.deckRepository.all().map { it.entry.name }
        assertTrue(names.size == 2 && names.any { "Fox, edited" in it } && names.any { "Theirs" in it }, "both are kept: $names")
        assertTrue("Both are kept" in h.neue.note?.message.orEmpty(), "and the person is told")
    }

    /** B330: the open deck edited while what came is being written stays as the person has it, and what came is kept beside it. */
    private fun editedAsItIsWritten(andSaved: Boolean) = runBlocking {
        val store = Store()
        val library = Interrupted()
        val here = Here(holders(library), store)
        val newer = Newer(store)
        val h = here.h
        open(here, newer, SyncedDeck("Theirs", listOf(900000002), emptyList(), emptyList()))
        library.first = {
            runBlocking {
                withContext(window) { h.builder.rename("Fox, edited") }
                if (andSaved) saved(h)
            }
        }
        // The deck is read, and then written.
        store.onRead = { name -> name.startsWith("blobs/").also { if (it) library.left = 1 } }
        here.sync()
        assertEquals(-1, library.left, "it was edited")
        assertEquals("Fox, edited", h.builder.deckName)
        assertTrue("Both are kept" in h.neue.note?.message.orEmpty(), "and the person is told")
        saved(h)
        repeat(3) { here.sync(); newer.sync() }
        val names = h.deps.deckRepository.all().map { it.entry.name }
        assertTrue(names.size == 2 && names.any { "Fox, edited" in it } && names.any { "Theirs" in it }, "both are kept: $names")
    }

    @Test
    fun aDeckEditedWhileWhatCameIsWrittenStays() = editedAsItIsWritten(andSaved = false)

    @Test
    fun aDeckEditedAndSavedWhileWhatCameIsWrittenStays() = editedAsItIsWritten(andSaved = true)

    /** B330: a plan written here before is not the one there is once another device's has come. */
    @Test
    fun aPlanThatCameIsTheOneSiding() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val h = here.h
        fun plan(name: String) = DeckSiding(listOf(Matchup(id = "m", name = name)))
        val theirs = SyncedDeck("Fox", listOf(900000001), emptyList(), emptyList(), extended = SidingCodec.write(null, plan("Theirs")))
        h.deps.deckRepository.save("owl", "Owl", Deck())
        withContext(window) { h.webs.saveSiding("owl", plan("Mine"), h.builder) }
        withTimeout(10_000) { while (h.deps.deckRepository.byId("owl")?.extended == null) delay(10) }
        val before = assertNotNull(h.deps.deckRepository.byId("owl"))
        here.sync()
        newer.sync()
        newer.items["decks/owl.json"] = theirs.bytes() to now++
        newer.sync()
        here.sync()
        assertEquals("Theirs", h.webs.sidingOf(before, h.builder).matchups.single().name, "whatever copy was read before")
    }

    /** A deck the two devices never agreed on, open here with edits: the losing side's copy is made once, not at every sync. */
    @Test
    fun anOpenDeckMetForTheFirstTimeIsCopiedOnce() = runBlocking {
        val store = Store()
        val here = Here(holders(), store)
        val newer = Newer(store)
        val h = here.h
        h.deps.deckRepository.save("fox", "Fox", Deck())
        h.builder.load("fox")
        withTimeout(10_000) { while (h.builder.deckId != "fox") delay(10) }
        withContext(window) { h.builder.rename("Fox, edited") }
        newer.items["decks/fox.json"] = SyncedDeck("Theirs", emptyList(), emptyList(), emptyList()).bytes() to now++
        newer.sync()
        stays("decks/fox.json", here, newer)
        assertEquals(1, h.deps.deckRepository.all().size)
        withContext(window) { h.builder.save(quiet = true) }
        withTimeout(10_000) { while (h.builder.dirty) delay(10) }
        repeat(3) { here.sync(); newer.sync() }
        assertEquals(2, h.deps.deckRepository.all().size, "${h.deps.deckRepository.all().map { it.entry.name }}")
    }

    /** B1094: a seat's conversation that would not read just then was taken for a chat, and sent. */
    @Test
    fun aConversationThatDoesNotReadEndsTheSyncAndIsAskedAgain() = runBlocking<Unit> {
        val h = holders()
        val file = File(h.ai.files.root, "sessions/made-up-seat.json")
        file.parentFile.mkdirs()
        file.writeText("""{"id":"made-up-seat","mode":"${AiSession.MODE_MATCH}","turns":[]}""")
        val seen = SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { now++ }
        var fails = 1
        val local = NeueSyncLocal(h, seen, words = { f ->
            if (f.name == file.name && fails-- > 0) throw java.io.IOException("made up") else f.readText()
        })
        val said = assertFailsWith<SyncException> { local.snapshot() }
        assertTrue("made-up-seat.json" in said.message.orEmpty(), said.message)
        assertFalse(seen.knows("ai/sessions/made-up-seat.json"))
        assertFalse("ai/sessions/made-up-seat.json" in local.snapshot(), "a seat's own stays here")
        file.delete()
    }
}
