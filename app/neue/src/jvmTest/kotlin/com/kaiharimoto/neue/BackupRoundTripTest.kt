package com.kaiharimoto.neue

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.world.WorldPrefs
import com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs
import com.kaiharimoto.mastertool.core.duel.mapper.train.MapperTrainPrefs
import com.kaiharimoto.mastertool.core.backup.BackupManifest
import com.kaiharimoto.mastertool.core.backup.BackupRoom
import com.kaiharimoto.mastertool.core.backup.Backups
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.neue.backup.BackupCenter
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.platform.FolderNames
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.UUID
import java.util.zip.ZipFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The `.nmtbackup` written and read back (Phase I, I.4; `docs/formats/NMTBACKUP.md`): a backup made by hand, the work
 * changed, the backup restored — the deck back as it was, its payload's unknown keys byte for byte; Ai's notes, the duel's
 * replays and Shootout's trials back; the settings back but this device's own; the keys never in the file.
 */
class BackupRoundTripTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private fun waitFor(what: String, ms: Long = 30_000, done: () -> Boolean) = runBlocking {
        withTimeout(ms) { while (!done()) delay(25) }
        assertTrue(done(), what)
    }

    /**
     * Only in the tests' own folder (`neue/build.gradle.kts` points the data folder there): a backup keeps ten, so a run on
     * the person's real folder would let one of their backups go.
     */
    private fun inTestsFolder(): Boolean = Platform.dataDir.invariantSeparatorsPath.contains("/build/test-home/").also {
        if (!it) println("BackupRoundTripTest: not run, the data folder ${Platform.dataDir} is not the tests' own")
    }

    @Test
    fun aBackupRestoresTheWorkAsItWasAndNeverCarriesTheKeys() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "backup-" + UUID.randomUUID()
        val extended = buildJsonObject {
            put("groups", JsonPrimitive("kept as written"))
            put("aFutureKey", buildJsonObject { put("n", 1) })
        }
        val deck = Deck(listOf(14558127, 14558127, 27204311).map(::CardId), listOf(86066372).map(::CardId), listOf(10045474).map(::CardId))
        runBlocking { h.deps.deckRepository.save(id, "Round trip", deck, extended, notes = "kept notes") }
        val stamp = UUID.randomUUID().toString()
        val memory = File(h.ai.files.root, "MEMORY.md")
        val memoryWas = memory.takeIf { it.isFile }?.readText()
        memory.apply { parentFile.mkdirs(); writeText("- $stamp\n") }
        val replay = File(Platform.dataDir, "duel/replays/rt-$stamp.json").apply { parentFile.mkdirs(); writeText("""{"stamp":"$stamp"}""") }
        val trials = File(Platform.dataDir, "shootout/$id/alone.json").apply { parentFile.mkdirs(); writeText("""{"stamp":"$stamp"}""") }
        // This device's secrets, the command-line apps' folder and the keys' old place in Ai's folder: never in a backup.
        val secret = File(Platform.dataDir, "secrets/rt-$stamp.bin").apply { parentFile.mkdirs(); writeText("key") }
        val cli = File(Platform.dataDir, "cli-run/rt-$stamp.txt").apply { parentFile.mkdirs(); writeText("run") }
        val oldKey = File(h.ai.files.root, "credentials.rt-$stamp").apply { writeText("key") }
        // Heavy Swarm on when the backup was made: its three switches are this device's, never brought back by a restore.
        // So was Claude at your desk, its door open: a restore never turns it on (Phase K, law 1).
        h.neue.update {
            it.copy(
                foil = "rt-$stamp", ai = it.ai.copy(
                    heavySwarm = true, swarmKeepAwake = true, swarmLoginStart = true,
                    // A way to reach Ai, the study's browser and a yes to everything: this device's too.
                    connections = listOf(AiConnection(id = "rt", provider = "openai", program = "/rt/app")), active = "rt", courseBrowser = "/rt/browser", alwaysAllow = true,
                ),
                operator = OperatorPrefs(on = true, door = true, onlyClaude = false, port = 48000),
                // And Python allowed, the Lounge open to the house, Mapper training on: none comes back with a restore.
                world = it.world.copy(python = true, pythonPath = "/rt/python"), lounge = it.lounge.copy(lan = true, port = 48001),
                mapperTrain = it.mapperTrain.copy(on = true, python = "/rt/python"),
            )
        }
        val before = b.list().size

        b.backUpNow()
        waitFor("a backup was made") { b.list().size > before && b.working == null }
        val made = b.list().first()
        val names = ZipFile(made.file).use { z -> z.entries().toList().map { it.name } }
        assertTrue(names.last() == BackupManifest.NAME, "the manifest is the last entry, found through the zip's directory")
        assertTrue("decks/$id.json" in names, names.toString())
        assertTrue(names.none { it.startsWith("secrets/") || it.startsWith("cli-run/") || it.contains("credentials.rt-") }, "no key in the backup: $names")
        assertEquals("By hand", made.manifest.reason)

        // The work changed after the backup: the deck gone, the files rewritten, a setting moved.
        runBlocking { h.deps.deckRepository.delete(id) }
        memory.writeText("- changed\n")
        replay.delete()
        trials.writeText("{}")
        h.neue.update {
            it.copy(
                foil = "changed", start = StartPrefs(seen = "after-$stamp"), ai = it.ai.copy(
                    heavySwarm = false, swarmKeepAwake = false, swarmLoginStart = false,
                    connections = emptyList(), active = null, courseBrowser = "", alwaysAllow = false,
                ),
                operator = OperatorPrefs(), world = WorldPrefs(), lounge = LoungePrefs(), mapperTrain = MapperTrainPrefs(),
            )
        }

        b.restore(made)
        waitFor("the backup was restored") { runBlocking { h.deps.deckRepository.byId(id) } != null && b.working == null }
        val back = assertNotNull(runBlocking { h.deps.deckRepository.byId(id) })
        assertEquals("Round trip", back.entry.name)
        assertEquals(deck, back.entry.deck)
        assertEquals("kept notes", back.entry.notes)
        assertEquals(extended, back.extended, "the payload's keys, the app's and one it does not know, as they were")
        assertEquals("- $stamp\n", memory.readText())
        assertEquals("""{"stamp":"$stamp"}""", replay.readText())
        assertEquals("""{"stamp":"$stamp"}""", trials.readText())
        waitFor("the settings were restored") { h.neue.prefs.foil == "rt-$stamp" }
        assertEquals("after-$stamp", h.neue.prefs.start.seen, "this device's own setup is never taken from a backup")
        assertFalse(h.neue.prefs.ai.heavySwarm, "a backup never turns Heavy Swarm on")
        assertFalse(h.neue.prefs.ai.swarmKeepAwake)
        assertFalse(h.neue.prefs.ai.swarmLoginStart, "nor claims a login entry this device does not have")
        assertTrue(h.neue.prefs.ai.connections.isEmpty() && h.neue.prefs.ai.active == null, "a backup never says how this device reaches Ai")
        assertEquals("", h.neue.prefs.ai.courseBrowser, "nor which program a study opens")
        assertFalse(h.neue.prefs.ai.alwaysAllow, "nor lets Ai do anything unasked")
        assertTrue("Connect Ai again" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
        assertEquals(OperatorPrefs(), h.neue.prefs.operator, "a backup never turns Claude at your desk on, nor opens its door")
        assertEquals(WorldPrefs(), h.neue.prefs.world, "a backup never allows Python")
        assertEquals(LoungePrefs(), h.neue.prefs.lounge, "nor opens the Lounge")
        assertEquals(MapperTrainPrefs(), h.neue.prefs.mapperTrain, "nor turns Mapper training on")
        // Restoring made a backup of the work as it stood first, so a restore can be undone.
        assertTrue(b.list().any { it.manifest.reason == "Before restoring" })
        assertFalse(names.any { it.endsWith(".tmp") })

        listOf(secret, cli, oldKey, replay).forEach { it.delete() }
        if (memoryWas != null) memory.writeText(memoryWas) else memory.delete()
        trials.parentFile.deleteRecursively()
        b.list().filter { it.file.lastModified() >= made.file.lastModified() }.forEach { it.file.delete() }
    }

    /**
     * The deck on the builder has edits not saved yet as its backup is restored: they stayed there and went over it at the next
     * save, while it was said to be restored, and no backup had them. They are saved first now, for the one made before.
     */
    @Test
    fun theOpenDeckIsTheOneRestoredAndItsEditsAreInTheBackupBefore() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        b.list().forEach { it.file.delete() }
        val id = "open-" + UUID.randomUUID()
        val deck = Deck(List(3) { CardId(14558127) }, emptyList(), emptyList())
        runBlocking { h.deps.deckRepository.save(id, "As it was", deck) }
        b.backUpNow()
        waitFor("a backup was made") { b.list().size == 1 && b.working == null }
        runBlocking {
            h.builder.opened(id)
            withContext(Dispatchers.Main) { h.builder.setCards(Deck(listOf(CardId(27204311)), emptyList(), emptyList()), "Edited") }
        }
        assertTrue(h.builder.dirty)
        b.restore(b.list().single())
        waitFor("restored") { h.neue.note?.message.orEmpty().startsWith("Restored ") && b.working == null }
        waitFor("the restored one is on the builder") { h.builder.deck == deck && !h.builder.dirty }
        assertEquals(deck, runBlocking { h.deps.deckRepository.byId(id) }!!.entry.deck)
        val before = b.list().single { it.manifest.reason == "Before restoring" }
        assertTrue("27204311" in ZipFile(before.file).use { z -> z.getInputStream(z.getEntry("decks/$id.json")).readBytes().decodeToString() })
        b.list().forEach { it.file.delete() }
    }

    /** An edit made while the backup is put back: the restored deck is what stands there, and the edit is a step of Undo. */
    @Test
    fun anEditMadeWhileItIsPutBackIsAStepOfUndo() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        b.list().forEach { it.file.delete() }
        val id = "meanwhile-" + UUID.randomUUID()
        val (asItWas, before, edited) = listOf(14558127, 27204311, 10045474).map { Deck(listOf(CardId(it)), emptyList(), emptyList()) }
        runBlocking { h.deps.deckRepository.save(id, "As it was", asItWas) }
        b.backUpNow()
        waitFor("a backup was made") { b.list().size == 1 && b.working == null }
        runBlocking {
            h.deps.deckRepository.save(id, "Since", before)
            h.builder.opened(id)
        }
        val edits = scope.launch(Dispatchers.Main) {
            while (!b.restoring) delay(1)
            h.builder.setCards(edited, "Edited")
        }
        b.restore(b.list().single())
        waitFor("restored") { h.neue.note?.message.orEmpty().startsWith("Restored ") && b.working == null }
        waitFor("edited") { edits.isCompleted }
        waitFor("shown") { h.builder.deck == asItWas && h.builder.deckName == "As it was" }
        assertFalse(h.builder.dirty)
        assertTrue("Undo brings that back" in h.neue.note!!.message, h.neue.note!!.message)
        runBlocking(Dispatchers.Main) { h.builder.undo() }
        assertEquals(edited to "Since", h.builder.deck to h.builder.deckName)
        b.list().forEach { it.file.delete() }
    }

    /** B1370: a deck opened and changed while a backup was put back lay over the restored one at the next save, and one left for another was saved over it. */
    @Test
    fun aDeckOpenedWhileABackupIsPutBackIsTheOneRestored() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        b.list().forEach { it.file.delete() }
        val (id, other) = List(2) { "opened-meanwhile-" + UUID.randomUUID() }
        val (asItWas, before, edited) = listOf(14558127, 27204311, 10045474).map { Deck(listOf(CardId(it)), emptyList(), emptyList()) }
        runBlocking { h.deps.deckRepository.save(id, "As it was", asItWas) }
        b.backUpNow()
        waitFor("a backup was made") { b.list().size == 1 && b.working == null }
        runBlocking {
            h.deps.deckRepository.save(id, "Since", before)
            h.deps.deckRepository.save(other, "Another", before)
            h.builder.opened(other)
        }
        var stayed: Boolean? = null
        val edits = scope.launch(Dispatchers.Main) {
            while (!b.restoring) delay(1)
            h.builder.opened(id)
            h.builder.setCards(edited, "Edited")
            stayed = !h.builder.keepStanding()
            h.builder.save()
        }
        b.restore(b.list().single())
        waitFor("restored") { h.neue.note?.message.orEmpty().startsWith("Restored ") && b.working == null }
        waitFor("edited") { edits.isCompleted }
        assertEquals(true, stayed)
        waitFor("shown") { h.builder.deck == asItWas && h.builder.deckName == "As it was" }
        assertFalse(h.builder.dirty)
        assertTrue("Undo brings that back" in h.neue.note!!.message, h.neue.note!!.message)
        assertEquals(asItWas, runBlocking { h.deps.deckRepository.byId(id) }?.entry?.deck)
        b.list().forEach { it.file.delete() }
    }

    /** B184: what is put back counts as changed now, so it goes to the other devices: said before it is, and only where they are. */
    @Test
    fun whoSyncsIsToldThatTheOtherDevicesGetItToo() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        fun sync(service: String) = h.neue.update { it.copy(sync = it.sync.copy(service = service)) }
        val before = h.neue.prefs.sync.service
        try {
            sync(SyncPrefs.OFF)
            assertTrue(h.backups.restores.endsWith("backed up first."), h.backups.restores)
            sync(SyncPrefs.FOLDER)
            assertTrue("your other devices get what is put back too" in h.backups.restores, h.backups.restores)
        } finally {
            sync(before)
        }
    }

    /** B514: a document this version cannot read went into a backup as an empty one, and an unreadable Prep was put back over a good one. */
    @Test
    fun aDocumentThatDoesNotReadGoesInAsItIsStoredAndTakesNobodysPlace() {
        if (!inTestsFolder()) return
        val keys = listOf(NeuePreferences.KEY to "prefs/neue.ui.json", WebLibrary.KEY to "prefs/neue.webs.json", PrepDoc.KEY to "prefs/neue.prep.json", PreferencesRepository.KEY to "prefs/deckbuilder.ui.json")
        val stored = keys.associate { (key, _) -> key to """{"of":"$key","cut" """ }
        val h = TestHolders.make(scope, stored = stored)
        val b = h.backups
        // Another test's of this minute may stand before it.
        val before = b.list().map { it.file }.toSet()
        b.backUpNow()
        waitFor("a backup was made") { b.list().size > before.size && b.working == null }
        val made = b.list().single { it.file !in before }
        ZipFile(made.file).use { zip -> keys.forEach { (key, name) -> assertEquals(stored[key], zip.getInputStream(zip.getEntry(name)).readBytes().decodeToString(), name) } }

        // Put back over good ones, none of them takes their place, and that is said.
        val good = TestHolders.make(scope)
        good.neue.update { it.copy(foil = "mine") }
        good.webs.restore(WebLibrary(listOf(DeckWeb("w", "Mine"))))
        good.prep.commit(PrepDoc(active = "mine"))
        waitFor("prep written") { runBlocking { good.deps.preferencesRepository.loadPrep() }.active == "mine" }
        good.neue.note = null
        good.backups.restore(made)
        waitFor("restored") { good.neue.note?.message.orEmpty().startsWith("Restored ") }
        assertEquals("mine", good.prep.doc.active)
        assertEquals("mine", good.neue.prefs.foil)
        assertEquals(listOf("w"), good.webs.library.webs.map { it.id })
        assertTrue("Its settings and webs and events and games could not be read, so yours stay as they were" in good.neue.note?.message.orEmpty(), good.neue.note?.message)
        b.list().filter { it.file.lastModified() >= made.file.lastModified() }.forEach { it.file.delete() }
    }

    /** B1244: the webs were read from the library, so one on its way there, or refused by the disk, was in no backup. */
    @Test
    fun aWebNotWrittenYetIsInTheBackup() {
        if (!inTestsFolder()) return
        lateinit var disk: JdbcSqliteDriver
        val h = TestHolders.make(scope, opened = { disk = it })
        val b = h.backups
        val before = b.list().map { it.file }.toSet()
        disk.execute(null, "PRAGMA query_only = ON", 0)
        try {
            h.webs.restore(WebLibrary(listOf(DeckWeb("w", "Just made"))))
            b.backUpNow()
            waitFor("a backup was made") { b.working == null && b.list().any { it.file !in before } }
            val made = b.list().single { it.file !in before }.file
            val kept = ZipFile(made).use { zip -> zip.getInputStream(zip.getEntry("prefs/neue.webs.json")).readBytes().decodeToString() }
            made.delete()
            assertTrue("Just made" in kept, kept)
        } finally {
            disk.execute(null, "PRAGMA query_only = OFF", 0)
        }
    }

    /** B318: put back in the middle of a duel, a backup would take the table away while the other device plays on. */
    @Test
    fun aBackupIsNotPutBackWhileADuelIsOpenToAnotherDevice() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "table-" + UUID.randomUUID()
        runBlocking { h.deps.deckRepository.save(id, "As it was", Deck(listOf(CardId(14558127))), null) }
        val before = b.list().size
        b.backUpNow()
        waitFor("a backup was made") { b.list().size > before && b.working == null }
        val made = b.list().first()
        runBlocking { h.deps.deckRepository.delete(id) }
        h.duel.network.role = Duels.NetRole.HOST
        h.neue.note = null
        b.restore(made)
        waitFor("the person is told") { h.neue.note != null }
        assertEquals("Leave the table first: a backup is not put back while a duel is open to another device", h.neue.note?.message)
        assertEquals(null, b.working)
        assertEquals(null, runBlocking { h.deps.deckRepository.byId(id) }, "nothing was put back")
        h.duel.network.role = null
        b.restore(made)
        waitFor("it is put back once the table is left") { runBlocking { h.deps.deckRepository.byId(id) } != null && b.working == null }
        b.list().filter { it.file.lastModified() >= made.file.lastModified() }.forEach { it.file.delete() }
    }

    /**
     * A backup as 1.0.69 wrote one (a manifest without the device or the count of files, a deck without its Side Deck or
     * notes) restores; a name that is no backup's, that climbs out of the folder, or that is a key, a planted setting, a take
     * or a device's own cache is never written; an entry no build knows is passed over.
     */
    @Test
    fun anOldBackupRestoresAndNoUnsafeNameIsWritten() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "old-" + UUID.randomUUID()
        val zip = File(b.dir.apply { mkdirs() }, "hand-built-$id.nmtbackup")
        val unsafe = listOf("../outside-$id", "secrets/k-$id", "ai/credentials.json", ".claude/settings.json", "present/p-$id/takes/a.mkv", "fxcache/v-$id.json")
        java.util.zip.ZipOutputStream(zip.outputStream()).use { out ->
            fun add(name: String, text: String) { out.putNextEntry(java.util.zip.ZipEntry(name)); out.write(text.encodeToByteArray()); out.closeEntry() }
            add("decks/$id.json", """{"id":"$id","name":"Old shape","main":[14558127,27204311],"extra":[86066372]}""")
            unsafe.forEach { add(it, "planted") }
            add("from-a-newer-build.json", "{}")
            add(BackupManifest.NAME, """{"version":"1.0.69","at":1760000000000,"reason":"By hand","decks":1}""")
        }
        b.restore(BackupCenter.Entry(zip, BackupManifest()))
        waitFor("the old backup was restored") { runBlocking { h.deps.deckRepository.byId(id) } != null && b.working == null }
        val back = assertNotNull(runBlocking { h.deps.deckRepository.byId(id) })
        assertEquals("Old shape", back.entry.name)
        assertEquals(listOf(14558127, 27204311), back.entry.deck.main.map { it.value })
        assertTrue(back.entry.deck.side.isEmpty())
        assertEquals("", back.entry.notes)
        assertFalse(File(Platform.dataDir.parentFile, "outside-$id").exists(), "nothing climbs out of the folder")
        assertFalse(File(Platform.dataDir, "secrets/k-$id").exists(), "no key is planted")
        assertFalse(File(h.ai.files.root, "credentials.json").readTextOrNull() == "planted", "no key is planted in Ai's folder")
        assertFalse(File(Platform.dataDir, ".claude/settings.json").readTextOrNull() == "planted", "no setting a command-line app reads is planted")
        assertFalse(File(Platform.dataDir, "present/p-$id/takes/a.mkv").exists(), "a take is this device's own")
        assertFalse(File(Platform.dataDir, "fxcache/v-$id.json").exists(), "a device's cache is its own")
        assertFalse(File(Platform.dataDir, "from-a-newer-build.json").exists())
        runBlocking { h.deps.deckRepository.delete(id) }
        zip.delete()
    }

    /** B572: a restore on a PC of a backup made on a Mac stopped at the first file Windows has no name for, and nothing after it came. */
    @Test
    fun aFileWindowsHasNoNameForIsLeftOutAndTheRestComesBack() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups.apply { windows = true }
        val id = "odd-" + UUID.randomUUID()
        val zip = File(b.dir.apply { mkdirs() }, "hand-built-$id.nmtbackup")
        fun file(name: String) = File(Platform.dataDir, "world/$id/files/$name")
        for ((odd, said) in listOf(listOf("con.js") to "One file was left out: Windows has no files of its name", listOf("con.js", "lpt1/x.js") to "2 files were left out: Windows has no files of their names")) {
            java.util.zip.ZipOutputStream(zip.outputStream()).use { out ->
                fun add(name: String, text: String) { out.putNextEntry(java.util.zip.ZipEntry(name)); out.write(text.encodeToByteArray()); out.closeEntry() }
                odd.forEach { add("world/$id/files/$it", "made up") }
                // One that no system takes is not told of.
                add("secrets/con", "planted")
                add("world/$id/files/after.js", "kept")
                add(BackupManifest.NAME, """{"version":"1.0.69","at":1760000000000,"reason":"By hand","decks":0}""")
            }
            h.neue.note = null
            b.restore(BackupCenter.Entry(zip, BackupManifest()))
            waitFor("the backup was restored") { b.working == null && h.neue.note?.message?.startsWith("Restored") == true }
            assertTrue(said in assertNotNull(h.neue.note).message, h.neue.note?.message)
            assertEquals("kept", file("after.js").readText())
            odd.forEach { assertFalse(file(it).exists(), it) }
        }
        File(Platform.dataDir, "world/$id").deleteRecursively()
        zip.delete()
    }

    /** B1064: of two files whose names differ only in capitals a PC holds one: the second is left out by name, and none is written over. */
    @Test
    fun aFileThatDiffersInCapitalsAloneIsLeftOutByName() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val probe = File(Platform.dataDir, "Capitals").apply { writeText("") }
        val one = File(Platform.dataDir, "CAPITALS").exists()
        probe.delete()
        for (folds in if (one) listOf(true) else listOf(true, false)) {
            val b = h.backups.apply { names = { FolderNames(folds) } }
            val id = "case-" + UUID.randomUUID()
            val zip = File(b.dir.apply { mkdirs() }, "hand-built-$id.nmtbackup")
            val at = "world/$id/files"
            File(Platform.dataDir, at).mkdirs()
            File(Platform.dataDir, "$at/Here.md").writeText("written since")
            val all = listOf("Notes.md", "notes.md", "here.md", "after.md")
            java.util.zip.ZipOutputStream(zip.outputStream()).use { out ->
                fun add(name: String, text: String) { out.putNextEntry(java.util.zip.ZipEntry(name)); out.write(text.encodeToByteArray()); out.closeEntry() }
                all.forEach { add("$at/$it", "of $it") }
                add(BackupManifest.NAME, """{"version":"1.0.69","at":1760000000000,"reason":"By hand","decks":0}""")
            }
            h.neue.note = null
            b.restore(BackupCenter.Entry(zip, BackupManifest()))
            waitFor("the backup was restored") { b.working == null && h.neue.note?.message?.startsWith("Restored") == true }
            val said = "2 files were left out, each differing from one here only in capitals: $at/notes.md, $at/here.md"
            assertEquals(folds, said in assertNotNull(h.neue.note).message, h.neue.note?.message)
            val held = File(Platform.dataDir, at).listFiles().orEmpty().associate { it.name to it.readText() }
            val came = (if (folds) all - listOf("notes.md", "here.md") else all).associateWith { "of $it" }
            assertEquals(came + ("Here.md" to "written since"), held)
            File(Platform.dataDir, "world/$id").deleteRecursively()
            zip.delete()
        }
    }

    /** A file that would open into far more than one of its size holds is refused as it is read, and nothing of it is put back. */
    @Test
    fun aBackupOutOfProportionIsRefused() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "large-" + UUID.randomUUID()
        val zip = File(b.dir.apply { mkdirs() }, "hand-built-$id.nmtbackup")
        java.util.zip.ZipOutputStream(zip.outputStream()).use { out ->
            fun add(name: String, text: ByteArray) { out.putNextEntry(java.util.zip.ZipEntry(name)); out.write(text); out.closeEntry() }
            add("decks/$id.json", """{"id":"$id","name":"Large"}""".encodeToByteArray())
            val nothing = ByteArray(16 * 1024 * 1024)
            repeat(20) { add("duel/replays/$id-$it.json", nothing) }
            add(BackupManifest.NAME, """{"version":"1.0.69"}""".encodeToByteArray())
        }
        b.restore(BackupCenter.Entry(zip, BackupManifest()))
        waitFor("it was refused") { BackupRoom.TOO_MUCH in h.neue.note?.message.orEmpty() && b.working == null }
        assertEquals(null, runBlocking { h.deps.deckRepository.byId(id) })
        assertFalse(File(Platform.dataDir, "duel/replays/$id-0.json").exists())
        zip.delete()
    }

    /**
     * A backup for the Rust preview to restore (`docs/rust/R2.md`, §3's third condition): made-up work, backed up by hand
     * through the real `BackupCenter`, and the file copied to `NEUE_BACKUP_OUT`. Run alone on an empty test home, so
     * nothing of another test rides in it; `fixtures/backups/` keeps one from each version, and the preview's tests
     * restore every one.
     */
    @Test
    fun aBackupForTheRustPreview() {
        val out = System.getenv("NEUE_BACKUP_OUT").orEmpty()
        if (out.isEmpty() || !inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val payload = buildJsonObject {
            put("groups", buildJsonObject { put("made-up", 1) })
            put("aFutureKey", JsonPrimitive("kept as written"))
        }
        runBlocking {
            h.deps.deckRepository.save("rs-d1", "Made-up One", Deck(listOf(900000001, 900000001, 900000002).map(::CardId), listOf(900000003).map(::CardId), emptyList()), payload, notes = "made-up notes")
            h.deps.deckRepository.save("rs-d2", "Made-up Two \u00e9", Deck(listOf(900000004).map(::CardId), emptyList(), listOf(900000005).map(::CardId)), null, notes = "")
        }
        File(h.ai.files.root, "decks/rs-d1.md").apply { parentFile.mkdirs(); writeText("- made-up note\n") }
        File(Platform.dataDir, "duel/replays/rs-r1.json").apply { parentFile.mkdirs(); writeText("""{"made":"up"}""") }
        File(Platform.dataDir, "shootout/rs-d1/alone.json").apply { parentFile.mkdirs(); writeText("""{"trials":[]}""") }
        File(Platform.dataDir, "deckversions/rs-d1/p1.json").apply { parentFile.mkdirs(); writeText("""{"deckId":"rs-d1"}""") }
        File(Platform.dataDir, "effects/900000001.js").apply { parentFile.mkdirs(); writeText("// made-up\n") }
        h.neue.update { it.copy(foil = "made-up", scale = 1.25f, ai = it.ai.copy(name = "Made-up Ai")) }
        val before = b.list().size
        b.backUpNow()
        waitFor("a backup was made") { b.list().size > before && b.working == null }
        val made = b.list().first()
        val target = File(out).apply { mkdirs() }
        made.file.copyTo(File(target, "neue-${made.manifest.version}.nmtbackup"), overwrite = true)
        println("BackupRoundTripTest: wrote ${File(target, "neue-${made.manifest.version}.nmtbackup")}")
    }

    /**
     * The other way (`docs/rust/R2.md`, §3's second condition for backups): the file at `NEUE_BACKUP_IN`, which the Rust
     * preview wrote (`cargo xtask backup-out`; `tools/rewrite/backup.sh` runs both) after restoring `fixtures/backups/kotlin-2026-12-15.nmtbackup`, restored by
     * the real `BackupCenter` and held to that backup's own expectations. Run alone on an empty test home.
     */
    @Test
    fun aBackupTheRustPreviewMade() {
        val given = System.getenv("NEUE_BACKUP_IN").orEmpty()
        if (given.isEmpty() || !inTestsFolder()) return
        val expect = Json.parseToJsonElement(File("../../fixtures/backups/kotlin-2026-12-15.json").readText()).jsonObject
        val h = TestHolders.make(scope)
        val b = h.backups
        val decks = expect.getValue("decks").jsonArray.map { it.jsonObject }
        // What an earlier run left is not taken for what this one puts back.
        runBlocking { decks.forEach { h.deps.deckRepository.delete(it.getValue("id").jsonPrimitive.content) } }
        fun place(name: String) = if (name.startsWith("ai/")) File(h.ai.files.root, name.removePrefix("ai/")) else File(Platform.dataDir, name)
        val campaign = listOf("campaign.json", "log.jsonl", "journal.jsonl").map { place("ai/swarm/desk-made-up/$it") }
        (expect.getValue("files").jsonObject.keys.map(::place) + campaign).forEach { it.delete() }
        b.restore(BackupCenter.Entry(File(given), BackupManifest()))
        waitFor("the preview's backup was restored") {
            decks.all { d -> runBlocking { h.deps.deckRepository.byId(d.getValue("id").jsonPrimitive.content) } != null } && b.working == null
        }
        fun ids(d: JsonObject, key: String) = d.getValue(key).jsonArray.map { it.jsonPrimitive.int }
        decks.forEach { d ->
            val id = d.getValue("id").jsonPrimitive.content
            val back = assertNotNull(runBlocking { h.deps.deckRepository.byId(id) }, id)
            assertEquals(d.getValue("name").jsonPrimitive.content, back.entry.name, id)
            assertEquals(ids(d, "main"), back.entry.deck.main.map { it.value }, id)
            assertEquals(ids(d, "extra"), back.entry.deck.extra.map { it.value }, id)
            assertEquals(ids(d, "side"), back.entry.deck.side.map { it.value }, id)
            assertEquals(d.getValue("notes").jsonPrimitive.content, back.entry.notes, id)
            val payload = d.getValue("extended").takeIf { it != JsonNull }
            assertEquals(payload, back.extended, "$id's payload")
        }
        val settings = expect.getValue("settings").jsonObject
        waitFor("the settings were restored") { h.neue.prefs.foil == settings.getValue("foil").jsonPrimitive.content }
        assertEquals(settings.getValue("scale").jsonPrimitive.content, h.neue.prefs.scale.toString())
        assertEquals(settings.getValue("aiName").jsonPrimitive.content, h.neue.prefs.ai.name)
        expect.getValue("files").jsonObject.forEach { (name, text) ->
            assertEquals(text.jsonPrimitive.content, place(name).readTextOrNull(), name)
        }
        // A Heavy Swarm campaign that was at work comes back with its record, and waits for the person's Go on (`copy_check.rs`).
        assertTrue(campaign.all { it.isFile }, campaign.toString())
        val log = CampaignLog.read(campaign[1].readText())
        assertEquals(listOf(4 to CampaignKinds.RESUMED, 5 to CampaignKinds.PAUSED), log.map { it.n to it.kind })
        val said = "the Rust app's backup restored as expected: ${decks.size} decks, ${expect.getValue("files").jsonObject.size} files and a campaign, paused"
        println("BackupRoundTripTest: $said")
        // For `tools/rewrite/backup.sh`, which must know that this ran.
        System.getenv("NEUE_BACKUP_SAID")?.let { File(it).writeText("backup: $said\n") }
    }

    /** B116: it failed without a word, and the version was marked as backed up, so it was never tried again. */
    @Test
    fun aBackupThatCannotBeMadeBeforeANewVersionSaysSoAndIsTriedAgain() {
        if (!inTestsFolder()) return
        // A day of its own, before every other backup in this folder, so it takes none of their places.
        val at = 86_400_000L * 400
        val h = TestHolders.make(scope, clock = { at })
        val b = h.backups
        runBlocking { h.deps.deckRepository.save("b116-" + UUID.randomUUID(), "Kept", Deck(listOf(14558127).map(::CardId), emptyList(), emptyList()), null, notes = "") }
        b.dir.mkdirs()
        val marker = File(b.dir, "last-version.txt").apply { writeText("0.0.1") }
        val owed = File(b.dir, "owed.txt").apply { delete() }
        val stamp = DateTimeFormatter.ofPattern("yyyy-MM-dd HHmm").format(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()))
        // A folder with something in it stands where the backup goes, which no system lets a file replace.
        val inTheWay = File(b.dir, Backups.fileName(stamp, "Before ${Platform.version} (from 0.0.1)"))
        File(inTheWay, "held").apply { parentFile.mkdirs(); writeText("x") }
        try {
            b.onOpen()
            waitFor("it said so") { h.neue.note?.message.orEmpty().startsWith("A backup could not be made: ") }
            waitFor("it is done") { b.working == null }
            assertTrue(h.neue.note?.message.orEmpty().endsWith(". Neue tries again when it next opens"), h.neue.note?.message)
            // Who was here is written all the same, since the Rust app's start goes by it; what is owed is beside it.
            assertEquals(Platform.version, marker.readText())
            assertEquals("0.0.1", owed.readText())
            assertTrue(b.dir.list().orEmpty().none { it.endsWith(".tmp") }, "nothing half made is left")

            inTheWay.deleteRecursively()
            b.onOpen()
            waitFor("nothing is owed") { !owed.exists() }
            assertTrue(inTheWay.isFile, "after the backup was made")
        } finally {
            inTheWay.deleteRecursively()
        }
    }

    private fun File.readTextOrNull(): String? = takeIf { it.isFile }?.readText()

    /** B109: the second took the first one's name and its place. */
    @Test
    fun twoBackupsForOneReasonInOneMinuteAreBothKept() {
        if (!inTestsFolder()) return
        // The oldest of all in this folder, so two others may have to go for them: a folder of its own ten years on.
        val at = 86_400_000L * 36_500
        val b = TestHolders.make(scope, clock = { at }).backups
        val stamp = DateTimeFormatter.ofPattern("yyyy-MM-dd HHmm").format(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()))
        fun made() = b.dir.listFiles().orEmpty().filter { it.name.startsWith(stamp) }.sortedBy { it.name }
        try {
            b.backUpNow()
            waitFor("the first") { made().size == 1 && b.working == null }
            val first = made().single().readBytes()
            b.backUpNow()
            waitFor("the second") { made().size == 2 && b.working == null }
            assertEquals(listOf("$stamp By hand.nmtbackup", "$stamp By hand_2.nmtbackup"), made().map { it.name })
            assertTrue(first.contentEquals(made().first().readBytes()), "the first is as it was")
            assertEquals(listOf("By hand", "By hand"), b.list().filter { it.file.name.startsWith(stamp) }.map { it.manifest.reason })
        } finally {
            made().forEach(File::delete)
        }
    }

    /** A file in the backups' folder holding [entries], as a backup is one. */
    private fun made(b: BackupCenter, name: String, vararg entries: Pair<String, String>): File = File(b.dir.apply { mkdirs() }, name).also { f ->
        java.util.zip.ZipOutputStream(f.outputStream()).use { out -> entries.forEach { (n, text) -> out.putNextEntry(java.util.zip.ZipEntry(n)); out.write(text.encodeToByteArray()); out.closeEntry() } }
    }

    private val manifest = BackupManifest.NAME to """{"version":"1.0.69","at":1760000000000,"reason":"By hand"}"""

    /** B1000: the backup of how things are makes eleven, and the oldest of them was let go of though it was the one going back. */
    @Test
    fun theOneBeingRestoredIsNeverLetGoOf() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        b.list().forEach { it.file.delete() }
        val id = "oldest-" + UUID.randomUUID()
        val ten = (0..9).map { made(b, "2026-01-0$it 1000 By hand.nmtbackup", "decks/$id.json" to """{"id":"$id","name":"State $it"}""", manifest) }
        b.restore(b.list().last())
        waitFor("restored") { h.neue.note?.message.orEmpty().startsWith("Restored ") && b.working == null }
        assertEquals("State 0", runBlocking { h.deps.deckRepository.byId(id) }?.entry?.name)
        assertEquals(ten.map { it.name }.reversed(), b.list().map { it.file.name }.filter { "Before" !in it }, "it is there still, and no other went in its place")
        // The next one made lets the oldest go again, as ever, and not the one that was put back.
        b.backUpNow()
        waitFor("backed up") { h.neue.note?.message == "Backed up" && b.working == null }
        assertEquals((ten.drop(3).reversed() + ten[0]).map { it.name }, b.list().map { it.file.name }.drop(2))
        b.list().forEach { it.file.delete() }
    }

    /** B1000: a clock that was ahead gave the ten later names, so the new one was the oldest by its own and was let go of as it was made. */
    @Test
    fun aBackupNeverLetsGoOfItself() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        b.list().forEach { it.file.delete() }
        val ten = (0..9).map { made(b, "2099-01-0$it 1000 By hand.nmtbackup", manifest).name }
        b.restore(b.list().first())
        waitFor("restored") { h.neue.note?.message.orEmpty().startsWith("Restored ") && b.working == null }
        assertEquals(ten.reversed(), b.list().map { it.file.name }.dropLast(1))
        assertTrue(b.list().last().file.name.endsWith(" Before restoring.nmtbackup"), "what the restore is undone by")
        b.backUpNow()
        waitFor("backed up") { h.neue.note?.message == "Backed up" && b.working == null }
        assertEquals(10, b.list().size)
        assertTrue(b.list().last().file.name.endsWith(" By hand.nmtbackup"), "said to be made, and there")
        b.list().forEach { it.file.delete() }
    }

    /** B1000: whoever looks for the good one from the newest back lost the oldest, one a restore, before coming to it. */
    @Test
    fun looksForTheGoodOneAndLosesNone() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        b.list().forEach { it.file.delete() }
        val ten = (0..9).map { made(b, "2026-01-0$it 1000 By hand.nmtbackup", manifest) }
        for (one in ten.takeLast(3).reversed()) {
            h.neue.note = null
            b.restore(BackupCenter.Entry(one, BackupManifest()))
            waitFor("restored") { h.neue.note?.message.orEmpty().startsWith("Restored ") && b.working == null }
        }
        assertEquals(ten.map { it.name }.reversed(), b.list().map { it.file.name }.drop(3))
        // The next one made brings them back to ten, and keeps the one last put back.
        b.backUpNow()
        waitFor("backed up") { h.neue.note?.message == "Backed up" && b.working == null }
        val left = b.list().map { it.file.name }
        assertEquals(10 to true, left.size to (ten[7].name in left))
        b.list().forEach { it.file.delete() }
    }

    /** B1003: a deck of a shape this version does not read was left out, and the note told of the others alone. */
    @Test
    fun aDeckThatIsNotPutBackIsSaid() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val good = "decks/g1.json" to """{"id":"g1","name":"Good","main":[900000001]}"""
        val newer = "decks/n1.json" to """{"id":"n1","name":"Newer","main":[{"id":900000001,"art":2}]}"""
        fun said(vararg entries: Pair<String, String>): String {
            h.neue.note = null
            val f = made(b, "2026-01-01 1000 By hand.nmtbackup", *entries, manifest)
            b.restore(BackupCenter.Entry(f, BackupManifest()))
            waitFor("restored") { h.neue.note != null && b.working == null }
            return h.neue.note?.message.orEmpty()
        }
        assertTrue(said(newer, good).endsWith(". One of its decks could not be read, and was left out"), h.neue.note?.message)
        assertEquals("Good", runBlocking { h.deps.deckRepository.byId("g1") }?.entry?.name)
        assertTrue(said(newer, good, "decks/n2.json" to "{}").endsWith(". 2 of its decks could not be read, and were left out"), h.neue.note?.message)
        b.list().forEach { it.file.delete() }
    }

    /** B1001, B1002: a folder where a file goes, or a file where its folder goes, stopped a restore half-way, the settings with it. */
    @Test
    fun aFileThatCannotBeWrittenIsLeftOutAndTheRestComesBack() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "way-" + UUID.randomUUID()
        val files = File(Platform.dataDir, "world/$id/files")
        File(files, "a.js").mkdirs()
        File(files, "a.js/here.txt").writeText("here before")
        File(files, "b").writeText("a file of this device")
        val f = made(
            b, "2026-01-01 1000 By hand.nmtbackup",
            "world/$id/files/a.js" to "made up", "world/$id/files/b/c.js" to "made up", "world/$id/files/d.js" to "kept",
            "decks/$id.json" to """{"id":"$id","name":"After them","main":[900000001]}""", manifest,
        )
        h.neue.note = null
        b.restore(BackupCenter.Entry(f, BackupManifest()))
        waitFor("restored") { h.neue.note != null && b.working == null }
        assertTrue(h.neue.note?.message.orEmpty().endsWith(". 2 files could not be written, and were left out (a.js, c.js)"), h.neue.note?.message)
        assertEquals("After them", runBlocking { h.deps.deckRepository.byId(id) }?.entry?.name)
        assertEquals("kept", File(files, "d.js").readText())
        assertEquals("here before", File(files, "a.js/here.txt").readText())
        assertEquals("a file of this device", File(files, "b").readText())
        assertEquals(setOf("a.js", "b", "d.js"), files.list().orEmpty().toSet(), "nothing half-written stays")
        File(Platform.dataDir, "world/$id").deleteRecursively()
        b.list().forEach { it.file.delete() }
    }

    /** What the system said of a file cut short was put before the person. Nothing here is changed by one. */
    @Test
    fun aDamagedBackupIsSaidInWords() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "cut-" + UUID.randomUUID()
        val words = (1..4000).joinToString(" ") { (it * 7919 % 10007).toString() }
        val f = made(b, "2026-01-01 1000 By hand.nmtbackup", "decks/$id.json" to """{"id":"$id","name":"Cut"}""", "ai/$id.md" to words, manifest)
        f.writeBytes(f.readBytes().let { it.copyOf(it.size / 2) })
        h.neue.note = null
        b.restore(BackupCenter.Entry(f, BackupManifest()))
        waitFor("refused") { h.neue.note != null && b.working == null }
        assertEquals("The backup could not be restored: the file is damaged", h.neue.note?.message)
        assertEquals(null, runBlocking { h.deps.deckRepository.byId(id) })
        assertEquals(listOf(f.name), b.list().map { it.file.name }, "and none is made for it")
        b.list().forEach { it.file.delete() }
    }

    /** B1001: with no room for one file there is none for the next: it stops there, says so, and what did come back is read again. */
    @Test
    fun aFullDiskStopsARestoreAndSaysSo() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "full-" + UUID.randomUUID()
        val swarm = "ai/swarm/$id"
        val tried = mutableListOf<String>()
        val write = b.writes
        b.writes = { file, data ->
            tried += file.name
            if (file.name == "a.js") throw java.io.IOException("No space left on device")
            write(file, data)
        }
        val reads = h.decksReload
        val f = made(
            b, "2026-01-01 1000 By hand.nmtbackup",
            "decks/$id.json" to """{"id":"$id","name":"Before it"}""", "world/$id/files/a.js" to "made up", "world/$id/files/b.js" to "made up",
            "decks/$id-2.json" to """{"id":"$id-2","name":"After it"}""", "$swarm/campaign.json" to "{}",
            "$swarm/log.jsonl" to """{"n":4,"at":5,"kind":"started"}""", "prefs/neue.ui.json" to """{"theme":"made up"}""", manifest,
        )
        val theme = h.neue.prefs.theme
        h.neue.note = null
        b.restore(BackupCenter.Entry(f, BackupManifest()))
        waitFor("stopped") { h.neue.note != null && b.working == null }
        assertEquals(
            "The disk is full, so the restore stopped before its end: 2 decks are back, and your settings stay as they were. Make room and restore it again",
            h.neue.note?.message,
        )
        assertEquals(listOf("log.jsonl", "a.js"), tried, "the log first, and nothing after the one that did not fit")
        assertEquals(theme, h.neue.prefs.theme)
        assertTrue(h.decksReload > reads, "the decks that are back are seen")
        // The decks go in one step of the library, before the files.
        assertEquals("After it", runBlocking { h.deps.deckRepository.byId("$id-2") }?.entry?.name)
        val log = CampaignLog.read(File(h.ai.files.root, "swarm/$id/log.jsonl").readText())
        assertEquals(listOf(4 to "started", 5 to CampaignKinds.PAUSED), log.map { it.n to it.kind })
        File(Platform.dataDir, "world/$id").deleteRecursively()
        File(h.ai.files.root, "swarm/$id").deleteRecursively()
        b.list().forEach { it.file.delete() }
    }

    /** B1070: the newest was dated ahead of the clock, and none was made weekly until that day came. */
    @Test
    fun theWeeklyOneIsMadeWhateverIsDatedAhead() {
        if (!inTestsFolder()) return
        var now = System.currentTimeMillis()
        val h = TestHolders.make(scope, clock = { now })
        val b = h.backups
        b.list().forEach { it.file.delete() }
        runBlocking { h.deps.deckRepository.save("b1070-" + UUID.randomUUID(), "Kept", Deck(listOf(900000001).map(::CardId), emptyList(), emptyList()), null, notes = "") }
        File(b.dir.apply { mkdirs() }, "last-version.txt").writeText(Platform.version)
        File(b.dir, "owed.txt").delete()
        made(b, "2099-01-01 1000 By hand.nmtbackup", BackupManifest.NAME to """{"at":${now + 90 * DAY},"reason":"By hand"}""")
        made(b, "2026-01-01 1000 By hand.nmtbackup", BackupManifest.NAME to """{"at":${now - 8 * DAY},"reason":"By hand"}""")
        fun weekly() = b.list().count { it.manifest.reason == "Weekly" }
        b.onOpen()
        waitFor("the weekly one", 5_000) { weekly() == 1 && b.working == null }
        // And not at every opening from then on.
        now += DAY
        b.onOpen()
        now += 7 * DAY
        b.onOpen()
        waitFor("the next week's") { weekly() == 2 && b.working == null }
        b.list().forEach { it.file.delete() }
    }

    /** B1000: which was last put back is known when the app opens again, so the weekly one does not let go of it either. */
    @Test
    fun theOnePutBackIsKeptWhenTheAppOpensAgain() {
        if (!inTestsFolder()) return
        val first = TestHolders.make(scope)
        first.backups.list().forEach { it.file.delete() }
        val ten = (0..9).map { made(first.backups, "2026-01-0$it 1000 By hand.nmtbackup", manifest).name }
        first.backups.restore(first.backups.list().last())
        waitFor("restored") { first.neue.note?.message.orEmpty().startsWith("Restored ") && first.backups.working == null }
        val then = System.currentTimeMillis() + 8 * DAY
        val h = TestHolders.make(scope, clock = { then })
        runBlocking { h.deps.deckRepository.save("again-" + UUID.randomUUID(), "Kept", Deck(listOf(900000001).map(::CardId), emptyList(), emptyList()), null, notes = "") }
        val b = h.backups
        File(b.dir, "last-version.txt").writeText(Platform.version)
        b.onOpen()
        waitFor("the weekly one") { b.list().any { it.manifest.reason == "Weekly" } && b.list().size == 10 && b.working == null }
        assertEquals(ten[0], b.list().last().file.name)
        b.list().forEach { it.file.delete() }
    }

    /** A campaign with no log runs, and spends: where its log is not put back, or was not in the backup, it does not come back running. */
    @Test
    fun aCampaignNeverComesBackWithoutThePauseInItsLog() {
        if (!inTestsFolder()) return
        val h = TestHolders.make(scope)
        val b = h.backups
        val id = "c-" + UUID.randomUUID()
        val root = File(h.ai.files.root, "swarm")
        val write = b.writes
        b.writes = { file, data ->
            if (file.name == "log.jsonl" && file.parentFile.name == "$id-1") throw java.io.IOException("Access is denied")
            write(file, data)
        }
        val log = """{"n":4,"at":5,"kind":"started"}"""
        File(root, "$id-3/log.jsonl").mkdirs()
        val f = made(
            b, "2026-01-01 1000 By hand.nmtbackup",
            "ai/swarm/$id-1/campaign.json" to "{}", "ai/swarm/$id-1/journal.jsonl" to "{}", "ai/swarm/$id-1/log.jsonl" to log,
            "ai/swarm/$id-2/campaign.json" to "{}",
            "ai/swarm/$id-3/campaign.json" to "{}", "ai/swarm/$id-3/log.jsonl" to log,
            "ai/swarm/gates-$id/gates.jsonl" to "{}", manifest,
        )
        h.neue.note = null
        b.restore(BackupCenter.Entry(f, BackupManifest()))
        waitFor("restored") { h.neue.note != null && b.working == null }
        assertTrue(". 5 files could not be written, and were left out (" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
        assertEquals(emptyList(), File(root, "$id-1").list().orEmpty().toList())
        assertEquals(listOf("log.jsonl"), File(root, "$id-3").list().orEmpty().toList(), "what stood there, and no more")
        assertEquals(listOf(CampaignKinds.PAUSED), CampaignLog.read(File(root, "$id-2/log.jsonl").readText()).map { it.kind }, "none in the backup, so it is given one")
        assertTrue(File(root, "$id-2/campaign.json").isFile && File(root, "gates-$id/gates.jsonl").isFile)
        assertFalse(File(root, "gates-$id/log.jsonl").exists(), "a deck's gates are no campaign")
        root.listFiles().orEmpty().filter { id in it.name }.forEach { it.deleteRecursively() }
        b.list().forEach { it.file.delete() }
    }

    private companion object {
        const val DAY = 86_400_000L
    }
}
