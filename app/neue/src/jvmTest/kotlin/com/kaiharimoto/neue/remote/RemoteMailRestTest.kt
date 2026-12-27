package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.ManifestCache
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.sync.SyncChecks
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** B1190: with a phone paired, the desk writes what its phones are shown only where that says something else, so that sync comes to rest. */
class RemoteMailRestTest {
    private val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
    private val files = h.ai.files
    private val feed = files.file(RemoteMail.FEED)

    /** A place as Google Drive is one: it says of each file what is in it, by a mark. */
    private class Place : SyncStore {
        val files = HashMap<String, ByteArray>()
        override val label = "made up"
        override suspend fun list(folder: String) = files.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") }
        override suspend fun stamps(folder: String) = list(folder).associateWith { Sha256.hex(files.getValue("$folder/$it")) }
        override suspend fun read(name: String) = files[name]
        override suspend fun write(name: String, bytes: ByteArray) { files[name] = bytes }
        override suspend fun delete(name: String) { files.remove(name) }
    }

    /** A device that looks every twenty seconds, as the app does with Drive ([SyncChecks]); [folder] is its mail. */
    private class Device(val id: String, val folder: File, val place: Place) : SyncLocal {
        val checks = SyncChecks()
        val known = ManifestCache()
        var state = SyncState(id)
        var syncs = 0
        override suspend fun snapshot() = folder.walk().filter { it.isFile && !it.name.startsWith(".") }
            .associate { f -> "ai/mail/" + f.relativeTo(folder).invariantSeparatorsPath to LocalItem.of(f.readBytes(), f.lastModified()) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            val f = File(folder, path.removePrefix("ai/mail/"))
            if (bytes == null) f.delete() else { f.parentFile.mkdirs(); f.writeBytes(bytes) }
            return true
        }

        /** Whether another took what this one last sent of the feed. */
        private fun took() = state.items["ai/${RemoteMail.FEED}"]?.content?.let { known.tookElsewhere(id, "ai/${RemoteMail.FEED}", it) } ?: false

        /** Whether it synced whole. A desk [tells] its phones before a look, and before a sync all it has to say. */
        suspend fun looks(now: Long, tells: suspend (Boolean) -> Unit = {}): Boolean {
            suspend fun others() = place.stamps(Sync.DEVICES) - "$id.json"
            if (checks.canProbe(now)) {
                tells(took())
                val waits = snapshot().any { (path, item) -> state.items[path]?.content != item.hash }
                if (!waits && checks.unchanged(others())) return false
            }
            tells(true)
            state = SyncEngine(place, this, id, id, { now }, known).run(state).first
            syncs++
            checks.complete(now, others())
            return true
        }
    }

    private fun pair(): String {
        files.file("mail").deleteRecursively()
        files.write(RemoteDevices.PATH, RemoteDevices.write(listOf(RemoteDevice("A made-up phone", "ab".repeat(32), "key", 0))))
        return RemoteServer.identity(SecretStore::get, SecretStore::put, "Neue Master Tool").fingerprint
    }

    private suspend fun open(name: String) {
        h.deps.deckRepository.save("b1190", name, Deck())
        h.builder.load("b1190")
        withTimeout(10_000) { while (h.builder.deckId != "b1190") delay(20) }
    }

    /**
     * An hour of a crew that says something else every ten seconds: with its phone shut that calls no sync, though an end does at once;
     * with the phone open it is shown as it goes. It was 180 whole syncs with the phone shut.
     */
    @Test
    fun aCrewAtWorkCallsNoSyncUnlessAPhoneLooks() = runBlocking {
        val print = pair()
        val place = Place()
        val desk = Device("d1desk", files.file("mail"), place)
        val phone = Device("d2phone", kotlin.io.path.createTempDirectory("mail").toFile(), place)
        val began = System.currentTimeMillis()
        fun said(folder: File) = MailSeal.open(File(folder, "desk/feed.json").takeIf { it.isFile }?.readText(), RemoteMail.FEED, print)
            ?.let(RemoteFeed::decode)?.crews?.firstOrNull()?.tasks?.firstOrNull()
        suspend fun hour(first: Int, open: Boolean, each: (Int, Boolean) -> Unit): Int {
            val before = desk.syncs
            for (tick in first until first + 180) {
                val now = began + tick * 20_000L
                val state = if (tick % 100 < 50) TaskState.RUNNING else TaskState.DONE
                h.ai.crews.shown["s1"] = CrewSnapshot(listOf(TaskView("t1", "", "worker", "A brief", 5, state, progress = "Step $tick")))
                if (desk.looks(now) { h.ai.remoteTells(it, now) }) h.ai.remoteMailDesk(now)
                if (open) phone.looks(now + 10_000)
                each(tick, tick % 50 == 0)
            }
            return desk.syncs - before
        }
        try {
            // The phone took the desk's feed once, and was shut.
            h.ai.remoteTells(true, began)
            desk.looks(began); phone.looks(began); desk.looks(began + 1)
            val kept = Place()
            val shut = hour(1, open = false) { tick, news ->
                if (news) {
                    kept.files.putAll(place.files)
                    val there = kotlin.io.path.createTempDirectory("mail").toFile()
                    runBlocking { Device("d3look", there, kept).looks(began) }
                    assertEquals(if (tick % 100 < 50) "running" else "done", said(there)?.state, "$tick: at once")
                    there.deleteRecursively()
                }
            }
            assertTrue(shut in 18..28, "$shut whole syncs with the phone shut")
            var late = 0
            val open = hour(181, open = true) { tick, _ -> if (tick > 185 && said(phone.folder)?.progress != "Step $tick") late++ }
            assertEquals(0, late, "looks at which an open phone was behind")
            println("whole syncs in an hour of a crew: $shut with the phone shut, $open with it open")
        } finally {
            h.ai.crews.shown.remove("s1")
            phone.folder.deleteRecursively()
        }
        Unit
    }

    @AfterTest
    fun unpaired() {
        files.file("mail").deleteRecursively()
        files.file(RemoteDevices.PATH).delete()
    }

    @Test
    fun anHourWithAPhonePairedAndNothingChangedIsQuiet() = runBlocking {
        pair()
        val place = Place()
        val desk = Device("d1desk", files.file("mail"), place)
        val phone = Device("d2phone", kotlin.io.path.createTempDirectory("mail").toFile(), place)
        val began = System.currentTimeMillis()
        for (tick in 0 until 180) {
            val now = began + tick * 20_000L
            if (desk.looks(now) { h.ai.remoteTells(it, now) }) h.ai.remoteMailDesk(now)
            phone.looks(now + 10_000)
        }
        assertTrue(desk.syncs in 20..25 && phone.syncs in 20..25, "${desk.syncs} and ${phone.syncs} whole syncs")
        assertTrue(place.files.size <= 4, "${place.files.size} files in the place")
        assertEquals(feed.readText(), File(phone.folder, "desk/feed.json").readText(), "and the phone has it")
        phone.folder.deleteRecursively()
        Unit
    }

    /** At rest nothing but the desk itself says that a question waits: its phone has it at its next look all the same. */
    @Test
    fun whatIsNewAtAQuietMomentIsOnThePhoneWithinAMinute() = runBlocking {
        val print = pair()
        open("Deck")
        val place = Place()
        val desk = Device("d1desk", files.file("mail"), place)
        val phone = Device("d2phone", kotlin.io.path.createTempDirectory("mail").toFile(), place)
        val began = System.currentTimeMillis()
        val slow = mutableListOf<Int>()
        for (tick in 0 until 90) {
            val now = began + tick * 20_000L
            val deck = "Deck ${tick / 9}"
            if (tick % 9 == 7) h.builder.rename(deck)
            if (desk.looks(now) { h.ai.remoteTells(it, now) }) h.ai.remoteMailDesk(now)
            phone.looks(now + 10_000)
            val there = File(phone.folder, "desk/feed.json").takeIf { it.isFile }?.readText()
            val said = MailSeal.open(there, RemoteMail.FEED, print)?.let(RemoteFeed::decode)?.deckName
            if (tick % 9 == 7 && said != deck) slow += tick
        }
        assertEquals(emptyList(), slow, "within half a minute each time")
        phone.folder.deleteRecursively()
        Unit
    }

    @Test
    fun whatChangedIsWrittenAndWhatIsNotTheDesksIsPutRight() = runBlocking {
        val print = pair()
        fun shown() = RemoteFeed.decode(assertNotNull(MailSeal.open(feed.readText(), RemoteMail.FEED, print)))!!
        h.ai.remoteMailDesk()
        val first = feed.readText()
        h.ai.remoteMailDesk(System.currentTimeMillis() + 86_400_000)
        assertEquals(first, feed.readText(), "nothing is another")
        open("Fern")
        h.ai.remoteMailDesk()
        assertEquals("Fern", shown().deckName)
        // Somebody else's in its place, or half of it.
        val second = feed.readText()
        for (other in listOf("{}", second.take(second.length / 2), second.replace("Fern", "Moss"))) {
            assertNotEquals(second, other)
            feed.writeText(other)
            h.ai.remoteMailDesk()
            assertEquals("Fern", shown().deckName)
        }
        // The very words the desk would write, sealed by another's key, and under the desk's own certificate: its phones refuse both.
        val words = assertNotNull(MailSeal.open(feed.readText(), RemoteMail.FEED, print))
        val own = assertNotNull(RemoteMail.readSealed(feed.readText()))
        val forged = MailSeal.seal(DeskCertificate.make("Another"), RemoteMail.FEED, words)
        for (other in listOf(forged, RemoteMail.writeSealed(assertNotNull(RemoteMail.readSealed(forged)).copy(cert = own.cert)))) {
            feed.writeText(other)
            h.ai.remoteMailDesk()
            assertNotEquals(other, feed.readText(), "written over")
            assertEquals("Fern", shown().deckName)
        }
    }
}
