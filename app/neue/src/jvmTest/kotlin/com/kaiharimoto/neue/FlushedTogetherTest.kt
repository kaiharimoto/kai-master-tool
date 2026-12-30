package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.Manifest
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.util.zip.ZipFile
import com.kaiharimoto.neue.sync.SeenTimes
import com.kaiharimoto.neue.sync.NeueSyncLocal
import java.io.IOException
import java.nio.file.Files
import java.util.Collections
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A restore and a first sync wait for the disk some files at a time, and say nothing before it has them. */
class FlushedTogetherTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val wasPlace = WholeFiles.place
    private val wasFlush = WholeFiles.flush
    private val wasSettle = WholeFiles.settle
    private val stamp = "ft-" + UUID.randomUUID().toString().take(8)
    private val made = mutableListOf<File>()
    private lateinit var backup: File

    @AfterTest
    fun clean() {
        WholeFiles.place = wasPlace
        WholeFiles.flush = wasFlush
        WholeFiles.settle = wasSettle
        scope.cancel()
        made.forEach { it.deleteRecursively() }
    }

    private fun file(path: String) = File(Platform.dataDir, path).also { made += it }

    private suspend fun until(so: suspend () -> Boolean) = withTimeout(30_000) { while (!so()) delay(5) }

    private fun deck(n: Int) = Deck(listOf(CardId(14558127), CardId(27204311 + n)), emptyList(), emptyList())

    private val replays = (0 until 40).map { "duel/replays/$stamp-$it.json" }

    private fun left() = Platform.dataDir.walkTopDown().filter { it.name.endsWith(".ahead.tmp") }.map { it.name }.toList()

    /** A backup of forty replays and ten decks, and all of them changed since. */
    private suspend fun backedUp(): NeueHolders {
        check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath)
        val h = TestHolders.make(scope)
        replays.forEach { file(it).apply { parentFile.mkdirs() }.writeText("""{"was":"$it"}""") }
        repeat(10) { h.deps.deckRepository.save("$stamp-$it", "Deck $it", deck(it)) }
        val before = h.backups.list().map { it.file.name }.toSet()
        h.backups.backUpNow()
        until { h.backups.working == null && h.backups.list().any { it.file.name !in before } }
        backup = h.backups.list().first { it.file.name !in before }.file.also { made += it }
        change(h)
        return h
    }

    private suspend fun change(h: NeueHolders) {
        replays.forEach { file(it).writeText("changed") }
        repeat(10) { h.deps.deckRepository.save("$stamp-$it", "Changed", deck(99)) }
        h.neue.note = null
    }

    private suspend fun restores(h: NeueHolders) {
        // It says that it is at nothing for a moment between the backup it makes first and the restore.
        val was = h.backups.revision
        h.backups.restore(h.backups.list().first { it.file == backup })
        until { h.backups.revision >= was + 2 && h.backups.working == null }
        made += h.backups.list().filter { it.file.lastModified() >= backup.lastModified() && it.file !in made }.map { it.file }
    }

    /** What a sync, a restore or a save of either app leaves beside a file's place where the app is ended is nobody's: neither sent nor backed up. */
    @Test
    fun whatAnEndedAppLeftHalfWrittenIsNeitherSentNorBackedUp() = runBlocking {
        val h = TestHolders.make(scope)
        h.prep.load()
        until { h.webs.loaded && h.prep.loaded }
        val folders = listOf("ai/decks", "ai/sessions", "duel/replays", "shootout/$stamp", "world/$stamp", "effects/goldfish", "present/$stamp", "deckversions/$stamp", "art/custom/$stamp")
        val whole = folders.map { file("$it/$stamp.json").apply { parentFile.mkdirs() }.also { f -> f.writeText("{}") } }
        val mine = whole.map { File(it.parentFile, ".${it.name}.0a1b2c3d.ahead.tmp") }
        val others = whole.flatMap { listOf(File(it.parentFile, ".${it.name}.tmp"), File(it.parentFile, "${it.name}.writing-1-2.tmp")) }
        (mine + others).forEach { made += it; it.writeText("half of it") }
        made += folders.filter { stamp in it }.map { File(Platform.dataDir, it) }
        val sent = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L }).snapshot().keys
        assertTrue("duel/replays/$stamp.json" in sent && "ai/decks/$stamp.json" in sent, "$sent")
        assertEquals(emptyList(), sent.filter { it.endsWith(".tmp") })
        // The sync's own are taken away as it looks; written anew, a backup has none either.
        assertEquals(emptyList(), mine.filter { it.exists() && "/art/" !in it.invariantSeparatorsPath }.map { it.path })
        mine.forEach { it.writeText("half of it") }
        val before = h.backups.list().map { it.file.name }.toSet()
        h.backups.backUpNow()
        until { h.backups.working == null && h.backups.list().any { it.file.name !in before } }
        val names = ZipFile(h.backups.list().first { it.file.name !in before }.file.also { made += it }).use { zip -> zip.entries().toList().map { it.name } }
        assertTrue("duel/replays/$stamp.json" in names && "ai/decks/$stamp.json" in names, "$names")
        assertEquals(emptyList(), names.filter { it.endsWith(".tmp") })
    }

    @Test
    fun aRestoreHasEachFileOnTheDiskBeforeItTakesItsPlaceAndAllOfThemBeforeItSaysSo() = runBlocking {
        val h = backedUp()
        val flushed = Collections.synchronizedSet(HashSet<String>())
        val early = Collections.synchronizedList(ArrayList<String>())
        val now = AtomicInteger()
        val most = AtomicInteger()
        WholeFiles.flush = { out, file ->
            most.accumulateAndGet(now.incrementAndGet(), ::maxOf)
            Thread.sleep(5)
            wasFlush(out, file)
            flushed += file.path
            now.decrementAndGet()
        }
        WholeFiles.place = { from, to ->
            if (to.extension in setOf("json", "nmtbackup") && to.path !in flushed) early += to.name
            if (h.neue.note?.message.orEmpty().startsWith("Restored")) early += "said before ${to.name}"
            wasPlace(from, to)
        }
        restores(h)
        assertEquals(emptyList<String>(), early.toList())
        assertTrue(flushed.any { "Before restoring" in it }, "the way back is on the disk before it has its name")
        assertTrue(flushed.none { "/prefs/" in it }, "the settings lie in no file here")
        assertEquals(4, most.get(), "four at once, and no more")
        assertTrue(h.neue.note!!.message.startsWith("Restored "), h.neue.note!!.message)
        replays.forEach { assertEquals("""{"was":"$it"}""", file(it).readText()) }
        repeat(10) { assertEquals("Deck $it", h.deps.deckRepository.byId("$stamp-$it")!!.entry.name) }
        assertEquals(emptyList(), left())
    }

    /** The program ended between two files, or the disk is full: each file is whole, the old or the new, and the same restore puts the rest back. */
    @Test
    fun aRestoreCutShortLeavesEveryFileWhole() = runBlocking {
        val h = backedUp()
        for (full in listOf(false, true)) {
            change(h)
            val done = AtomicInteger()
            if (full) WholeFiles.flush = { out, file ->
                if (stamp in file.path && done.incrementAndGet() > 15) throw IOException("No space left on device")
                wasFlush(out, file)
            } else WholeFiles.place = { from, to ->
                if (stamp in to.path && done.incrementAndGet() > 15) throw object : Error("ended") {}
                wasPlace(from, to)
            }
            restores(h)
            WholeFiles.flush = wasFlush
            WholeFiles.place = wasPlace
            val texts = replays.map { it to file(it).readText() }
            assertTrue(texts.all { (path, text) -> text == "changed" || text == """{"was":"$path"}""" }, "$texts")
            assertTrue(texts.any { it.second == "changed" })
            val said = h.neue.note?.message.orEmpty()
            assertTrue(if (full) said.startsWith("The disk is full, so the restore stopped before its end: 10 decks are back") else !said.startsWith("Restored"), said)
            assertEquals(emptyList(), left())
            restores(h)
            assertTrue(replays.all { file(it).readText() == """{"was":"$it"}""" })
        }
    }

    @Test
    fun aFirstSyncHasWhatItSpeaksOfOnTheDiskBeforeItSpeaks() = runBlocking {
        check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath)
        val h = TestHolders.make(scope)
        withContext(Dispatchers.Main) { h.webs.load(); h.prep.load(); h.neue.start() }
        until { h.neue.ready && h.webs.loaded && h.prep.loaded }
        val place = Files.createTempDirectory("place").toFile().also { made += it }
        val talks = (0 until 40).map { "$stamp-$it" }
        // Another device put forty conversations there.
        val root = File(place, "NeueMasterTool")
        val items = talks.associate { id ->
            val text = Sync.json.encodeToString(AiSession.serializer(), AiSession(id, turns = listOf(ChatTurn.user("How many lanterns in $id?"))))
            val hash = Sha256.hex(text.encodeToByteArray())
            File(root, "blobs/$hash").apply { parentFile.mkdirs() }.writeText(text)
            "ai/sessions/$id.json" to Version(hash, 10, "tablet")
        } + (0 until 12).associate { n ->
            val bytes = SyncedDeck("Sent $n", main = listOf(14558127, 27204311 + n)).bytes()
            File(root, "blobs/${Sha256.hex(bytes)}").writeBytes(bytes)
            SyncedDeck.path("$stamp-$n") to Version(Sha256.hex(bytes), 10, "tablet")
        }
        File(root, "devices/tablet.json").apply { parentFile.mkdirs() }.writeText(Sync.json.encodeToString(Manifest.serializer(), Manifest("tablet", "Tablet", 10, items)))
        talks.forEach { file("ai/sessions/$it.json"); file("ai/crews/$it") }
        replays.forEach { file(it).apply { parentFile.mkdirs() }.writeText("""{"mine":"$it"}""") }

        val flushed = Collections.synchronizedSet(HashSet<String>())
        val wrong = Collections.synchronizedList(ArrayList<String>())
        val order = Collections.synchronizedList(ArrayList<String>())
        WholeFiles.flush = { out, file -> wasFlush(out, file); flushed += file.path }
        val settled = Collections.synchronizedSet(HashSet<String>())
        WholeFiles.settle = { folder -> wasSettle(folder); settled += folder.path }
        WholeFiles.place = { from, to ->
            if (to.path !in flushed) wrong += "${to.name} was not on the disk"
            val talk = to.name.removeSuffix(".json")
            if (talk in talks && !File(h.ai.files.root, "crews/$talk/outside.json").isFile) wrong += "$talk was not marked as come from elsewhere"
            if (to.startsWith(root)) order += to.parentFile.name
            // Told of before their names are kept, they would read as deleted here after a power cut, and be deleted elsewhere (B1266).
            if (to.parentFile.name == "devices") listOf(File(root, "blobs"), h.ai.files.file("sessions"), Platform.dataDir).forEach { if (it.path !in settled) wrong += "$it was not waited for" }
            wasPlace(from, to)
        }
        withContext(Dispatchers.Main) {
            h.sync.update { SyncPrefs(service = SyncPrefs.FOLDER, folder = place.path, deviceName = "Desk", auto = false) }
            h.sync.syncNow()
        }
        until { h.sync.last != null || h.sync.problem != null }
        until { !h.sync.running }
        assertEquals(null, h.sync.problem)
        assertEquals(emptyList<String>(), wrong.toList())
        assertTrue(talks.all { file("ai/sessions/$it.json").isFile })
        val decks = h.deps.deckRepository.all().filter { it.entry.id.startsWith(stamp) }
        assertEquals((0 until 12).map { "Sent $it" }.toSet(), decks.map { it.entry.name }.toSet())
        assertEquals(12, decks.size)
        assertEquals(listOf("devices"), order.dropWhile { it == "blobs" }, "this device's list goes last")
        assertTrue(order.size > 40)
        assertEquals(emptyList(), left())
        assertEquals(emptyList(), root.walkTopDown().filter { it.name.endsWith(".tmp") }.map { it.name }.toList())

        // Agreed with it now, this device writes down what comes: once the folder of each thing is waited for, and before its list.
        val later = "duel/replays/$stamp-later.json"
        val bytes = """{"sent":"later"}""".encodeToByteArray()
        File(root, "blobs/${Sha256.hex(bytes)}").writeBytes(bytes)
        val more = Manifest("tablet", "Tablet", 20, items + (later to Version(Sha256.hex(bytes), 20, "tablet")))
        File(root, "devices/tablet.json").writeText(Sync.json.encodeToString(Manifest.serializer(), more))
        val told = { later in runCatching { File(Platform.dataDir, "sync/taken.jsonl").readText() }.getOrDefault("") }
        val happened = Collections.synchronizedList(ArrayList<String>())
        WholeFiles.settle = { folder ->
            wasSettle(folder)
            if (folder == file(later).parentFile && file(later).isFile) happened += if (told()) "waited for after it was told of" else "waited for"
        }
        WholeFiles.place = { from, to ->
            if (to.parentFile == File(root, "devices")) happened += if (told()) "told of before the list" else "not told of"
            wasPlace(from, to)
        }
        withContext(Dispatchers.Main) { h.sync.syncNow() }
        until { file(later).isFile && !h.sync.running }
        assertEquals(null, h.sync.problem)
        assertEquals(listOf("waited for", "told of before the list"), happened.toList())
    }

    /** One without the pause in its log runs, and spends: the log's name is on the disk before anything else of the campaign has its own. */
    @Test
    fun aCampaignsPausedLogIsWaitedForBeforeTheRestOfIt() = runBlocking {
        check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath)
        val h = TestHolders.make(scope)
        val folder = File(h.ai.files.root, "swarm/$stamp").also { made += it }
        folder.mkdirs()
        File(folder, "campaign.json").writeText("{}")
        File(folder, "log.jsonl").writeText("")
        val before = h.backups.list().map { it.file.name }.toSet()
        h.backups.backUpNow()
        until { h.backups.working == null && h.backups.list().any { it.file.name !in before } }
        backup = h.backups.list().first { it.file.name !in before }.file.also { made += it }
        folder.deleteRecursively()
        val happened = Collections.synchronizedList(ArrayList<String>())
        WholeFiles.settle = { of -> wasSettle(of); if (of == folder) happened += "waited" }
        WholeFiles.place = { from, to -> wasPlace(from, to); if (to.parentFile == folder) happened += to.name }
        restores(h)
        assertEquals(listOf("log.jsonl", "waited", "campaign.json"), happened.toList().take(3))
    }

    /** The version put aside is the only one there is once the other has the file's place. */
    @Test
    fun whatASyncPutsAsideIsOnTheDiskWithItsName() {
        val flushed = ArrayList<String>()
        val settled = ArrayList<File>()
        WholeFiles.flush = { out, of -> wasFlush(out, of); flushed += of.name }
        WholeFiles.settle = { of -> wasSettle(of); settled += of }
        com.kaiharimoto.neue.sync.KeptAside.keep("effects/$stamp/1.js", "// mine".encodeToByteArray(), "Desk", "abc")
        val folder = file("sync/kept/effects/$stamp")
        assertEquals("// mine", File(folder, "1 (from Desk) abc.js").readText())
        assertEquals(listOf("1 (from Desk) abc.js"), flushed)
        assertTrue(folder in settled && folder.parentFile in settled, "$settled")
    }
}
