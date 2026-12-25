package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewStatus
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideSyncTest {
    private val book = "ai/guides/demo.book.json"
    private val notes = "ai/guides/demo.notes.json"
    private val suggestions = "ai/guides/demo.suggestions.json"
    private val store = MemoryStore()
    private var time = 100L
    private val clock = { time++ }
    private val first = """{"title":"First","chapters":[{"title":"Plan","id":"plan","sections":[{"title":"Open","id":"s","blocks":[
        {"id":"a","type":"text","text":"One"},{"id":"b","type":"text","text":"Two"}]}]}]}"""
    private val changed = first.replace("One", "Changed here")

    private inner class Device(val id: String) {
        val local = MemoryLocal(clock)
        var state = SyncState(id)
        suspend fun sync(target: SyncStore = store): SyncReport {
            val (next, report) = SyncEngine(target, local, id, id, clock).run(state)
            state = next
            return report
        }
    }

    private val desk = Device("desk")
    private val phone = Device("phone")
    private suspend fun shared() {
        desk.local.put(book, first)
        desk.sync()
        phone.sync()
    }

    private fun merge(base: String?, mine: String, theirs: String, rule: ConflictRule = ConflictRule.GUIDE_BOOK) =
        SyncMerges.guide(rule, base?.encodeToByteArray(), mine.encodeToByteArray(), theirs.encodeToByteArray(), mineNewer = true)

    @Test
    fun guidesAndReaderMarksHaveSeparateRules() {
        assertEquals(ConflictRule.GUIDE_BOOK, Sync.rule(book))
        assertEquals(ConflictRule.GUIDE_NOTES, Sync.rule(notes))
        assertEquals(ConflictRule.SUGGESTIONS, Sync.rule(suggestions))
        assertEquals(ConflictRule.NEWER, Sync.rule("ai/guide-recovery/demo.book.json/key.json"))
        assertEquals(ConflictRule.NEWER, Sync.rule("ai/guides/backups/demo.book.json"))
        assertNull(Sync.json.decodeFromString(Version.serializer(), """{"hash":"a","at":100,"device":"desk"}""").guide)
    }

    @Test
    fun stableIdsCombineHeadingsBlockFieldsInsertionsMetadataAndNewerBlocks() {
        val left = changed.replace("\"title\":\"First\"", """"title":"New title","cardAliases":{"A":"Card A"},"updatedAt":4""")
            .replace("\"id\":\"b\"", """"id":"c","type":"future","extra":{"x":1}},{"id":"b"""")
        val right = first.replace("\"title\":\"First\"", """"title":"First","cardAliases":{"B":"Card B"},"archetypes":{"Group":"Brief"},"updatedAt":7""")
            .replace("\"id\":\"a\"", """"id":"a","label":"Why","futureField":7""").replace("Open", "Lead")
            .replace("\"title\":\"Plan\"", """"title":"New chapter","id":"new"},{"title":"Plan"""")
        val result = merge(first, left, right)
        assertFalse(result.recover)
        val text = result.bytes.decodeToString()
        val out = assertNotNull(GuideBook.read(text))
        assertEquals("New title", out.title)
        assertEquals(7L, out.updatedAt)
        assertEquals(listOf("new", "plan"), out.chapters.map { it.id })
        assertEquals(mapOf("A" to "Card A", "B" to "Card B"), out.cardAliases)
        assertEquals(mapOf("Group" to "Brief"), out.archetypes)
        val section = out.chapters.last().sections.single()
        assertEquals("Lead", section.title)
        assertEquals(listOf("a", "c", "b"), section.blocks.map { it.id })
        assertEquals("Changed here", (section.blocks.first() as Block.Text).text)
        assertEquals("Why", (section.blocks.first() as Block.Text).label)
        assertTrue(section.blocks[1] is Block.Unknown)
        val raw = Sync.json.parseToJsonElement(text).jsonObject["chapters"]!!.jsonArray.last().jsonObject
        val blocks = raw["sections"]!!.jsonArray.single().jsonObject["blocks"]!!.jsonArray
        assertEquals(JsonPrimitive(7), blocks.first().jsonObject["futureField"])
        assertEquals(JsonPrimitive(1), blocks[1].jsonObject["extra"]!!.jsonObject["x"])
    }

    @Test
    fun concurrentRemovalAndEditKeepsTheEditAndRequestsOriginals() {
        val removed = """{"title":"First"}"""
        val conflict = merge(first, removed, changed)
        assertTrue(conflict.recover)
        assertTrue("Changed here" in conflict.bytes.decodeToString())
        val safe = merge(first, removed, first.replace("First", "Renamed"))
        assertFalse(safe.recover)
        assertTrue(assertNotNull(GuideBook.read(safe.bytes.decodeToString())).chapters.isEmpty())
        val renamed = merge(null, """{"title":"T","cardAliases":{"Jack’s":"Name"}}""", """{"title":"T","cardAliases":{"jack's":"Other"}}""")
        assertTrue(renamed.recover)
        assertEquals(mapOf("Jack’s" to "Name"), GuideBook.read(renamed.bytes.decodeToString())?.cardAliases)
    }

    @Test
    fun marksKeepSeparateFieldsAndUnreadEntriesWithoutConflictingGrades() {
        val base = """{"version":1,"marks":[{"block":"a","note":"Old","at":3},{"block":"b","highlight":true}]}"""
        val mine = """{"version":1,"marks":[{"block":"a","note":"New","ticks":[1],"got":[2],"at":5},{"future":true}]}"""
        val theirs = """{"version":1,"marks":[{"block":"a","note":"Old","highlight":true,"ticks":[2],"missed":[3],"at":7},
            {"block":"b","highlight":true},{"block":"c","note":"Third"}]}"""
        val result = merge(base, mine, theirs, ConflictRule.GUIDE_NOTES)
        assertFalse(result.recover)
        val marks = BookNotes.read(result.bytes.decodeToString())
        val a = assertNotNull(marks.of("a"))
        assertEquals("New", a.note)
        assertTrue(a.highlight)
        assertEquals(7L, a.at)
        assertEquals(setOf(1, 2), a.ticks.toSet())
        assertEquals(true, a.graded(2))
        assertEquals(false, a.graded(3))
        assertNull(marks.of("b"))
        assertEquals("Third", marks.of("c")?.note)
        assertEquals(1, marks.unread.size)
        val both = merge(base, mine, theirs.replace("[3]", "[2]"), ConflictRule.GUIDE_NOTES)
        assertTrue(both.recover)
        val grade = assertNotNull(BookNotes.read(both.bytes.decodeToString()).of("a"))
        assertTrue(2 in grade.got && 2 !in grade.missed)
    }

    @Test
    fun separateReviewEditsAndMarksMergeByKeyEvenOnFirstSync() {
        val row = ReviewRecord("v1", ReviewStatus.AUTHOR)
        val base = BookNotes(reviewScope = "TCG", reviews = mapOf("a" to row))
        val mine = base.note("block", "keep this", 7).copy(reviews = mapOf("a" to row.copy(status = ReviewStatus.CORRECTED)))
        val theirs = base.copy(reviews = base.reviews + ("b" to row))
        for (original in listOf(null, BookNotes.write(base))) {
            val right = if (original == null) theirs.copy(reviews = mapOf("b" to row)) else theirs
            val result = merge(original, BookNotes.write(mine), BookNotes.write(right), ConflictRule.GUIDE_NOTES)
            assertFalse(result.recover)
            assertEquals(mine.copy(reviews = mine.reviews + ("b" to row)), BookNotes.read(result.bytes.decodeToString()))
        }
    }

    @Test
    fun legacyWriterWithoutReviewFieldsCannotEraseAnExistingLedgerDuringMerge() {
        val original = BookNotes(reviewScope = "TCG", reviews = mapOf("a" to ReviewRecord("v1", ReviewStatus.AUTHOR)))
        val legacy = """{"version":1,"marks":[{"block":"b","note":"from legacy"}]}"""
        val current = original.highlight("a", true, 9)
        val result = merge(BookNotes.write(original), legacy, BookNotes.write(current), ConflictRule.GUIDE_NOTES)
        assertFalse(result.recover)
        val notes = BookNotes.read(result.bytes.decodeToString())
        assertEquals(original.reviews, notes.reviews)
        assertEquals(original.reviewScope, notes.reviewScope)
        assertEquals("from legacy", notes.of("b")?.note)
        assertTrue(notes.of("a")!!.highlight)
    }

    @Test
    fun differentScopesAndFirstSyncReviewCollisionsRequireNewDecisions() {
        val row = ReviewRecord("v1", ReviewStatus.VERIFIED)
        val mine = BookNotes(reviewScope = "TCG", reviews = mapOf("a" to row))
        for (theirs in listOf(mine.copy(reviewScope = "OCG"), mine.copy(reviews = mapOf("a" to row.copy(evidence = "other"))))) {
            val result = merge(null, BookNotes.write(mine), BookNotes.write(theirs), ConflictRule.GUIDE_NOTES)
            assertTrue(result.recover)
            val reopened = BookNotes.read(result.bytes.decodeToString())
            assertTrue(reopened.reviews.isEmpty())
            assertEquals(if (mine.reviewScope == theirs.reviewScope) "TCG" else "", reopened.reviewScope)
        }
    }

    @Test
    fun clearingAReviewNeverResurrectsItOnAConcurrentEdit() {
        val row = ReviewRecord("v1", ReviewStatus.AUTHOR)
        val original = BookNotes(reviews = mapOf("a" to row))
        val cleared = BookNotes.write(original.copy(reviews = emptyMap()))
        val other = original.note("block", "survives", 5)
        for (change in listOf(false, true)) {
            val latest = if (change) other.copy(reviews = mapOf("a" to row.copy(status = ReviewStatus.VERIFIED))) else other
            val result = merge(BookNotes.write(original), cleared, BookNotes.write(latest), ConflictRule.GUIDE_NOTES)
            assertEquals(change, result.recover)
            assertEquals(other.copy(reviews = emptyMap()), BookNotes.read(result.bytes.decodeToString()))
        }
    }

    @Test
    fun concurrentReviewerAndDecisionChangesReopenOnlyThatUnitAndKeepBothOriginals() = runTest {
        val row = ReviewRecord("v1", ReviewStatus.EXTERNAL, reviewer = "author")
        val original = BookNotes(reviewScope = "TCG", reviews = mapOf("a" to row, "b" to row))
        desk.local.put(notes, BookNotes.write(original))
        shared()
        val mine = BookNotes.write(original.copy(reviews = original.reviews + ("a" to row.copy(status = ReviewStatus.VERIFIED))))
        val theirs = BookNotes.write(original.copy(reviews = original.reviews + ("a" to row.copy(independent = "judge"))))
        desk.local.put(notes, mine)
        phone.local.put(notes, theirs)
        phone.sync()
        val report = desk.sync()
        assertEquals(setOf(mine, theirs), report.recoveries.map { desk.local.text(it) }.toSet())
        assertEquals(original.copy(reviews = mapOf("b" to row)), BookNotes.read(desk.local.text(notes)))
        phone.sync()
        assertEquals(desk.local.text(notes), phone.local.text(notes))
        assertTrue(desk.sync().nothing && phone.sync().nothing)
    }

    @Test
    fun sameFieldConflictKeepsBothExactOriginalsThenSettles() = runTest {
        shared()
        val remote = first.replace("One", "Changed there").replace("Two", "An independent change")
        phone.local.put(book, remote)
        desk.local.put(book, changed)
        phone.sync()
        val report = desk.sync()
        assertEquals(1, report.merged)
        assertEquals(setOf(changed, remote), report.recoveries.map { desk.local.text(it) }.toSet())
        for (path in report.recoveries) {
            assertTrue(path.startsWith("ai/guide-recovery/demo.book.json/"))
            assertEquals(path, InboundPath.safe(path))
            assertEquals(Sha256.hex(desk.local.text(path)!!), desk.state.items[path]?.hash)
        }
        val out = desk.local.text(book)!!
        assertTrue("Changed here" in out && "An independent change" in out)
        assertEquals(emptyList(), report.guidePeers[book])
        phone.sync()
        assertEquals(out, phone.local.text(book))
        assertTrue(report.recoveries.all { phone.local.text(it) == desk.local.text(it) })
        assertEquals(listOf("phone"), desk.sync().guidePeers[book])
        assertTrue(phone.sync().nothing && desk.sync().nothing)
    }

    @Test
    fun twoDevicesCanPublishFromTheSameBaseBeforeTheySeeOneAnother() = runTest {
        shared()
        val isolated = MemoryStore().also { it.files.putAll(store.files) }
        phone.local.put(book, changed)
        desk.local.put(book, first.replace("Two", "Changed there"))
        phone.sync(isolated)
        desk.sync()
        // Exchange the manifests only after both publications have succeeded.
        store.files.putAll(isolated.files.filterKeys { it != "devices/desk.json" })
        val report = desk.sync()
        assertEquals(1, report.merged)
        assertTrue(report.recoveries.isEmpty())
        val combined = desk.local.text(book)!!
        assertTrue("Changed here" in combined && "Changed there" in combined)
        phone.sync()
        assertEquals(combined, phone.local.text(book))
        assertTrue(desk.sync().nothing && phone.sync().nothing)
    }

    @Test
    fun aPublishedEditIsNotMergedBackAfterALocalStateSaveFailure() = runTest {
        shared()
        val previous = desk.state
        desk.local.put(book, changed)
        desk.sync()
        desk.state = previous
        desk.local.unsaved = desk.local.listed
        // The person then restored the first paragraph and changed only the second.
        val revised = first.replace("Two", "Edited later")
        desk.local.put(book, revised)
        assertEquals(0, desk.sync().conflicts)
        phone.sync()
        assertEquals(revised, phone.local.text(book))
    }

    @Test
    fun theEditorCanChangeTheBookWhileARemoteVersionIsDownloading() = runTest {
        shared()
        phone.local.put(book, changed)
        phone.sync()
        val live = first.replace("Two", "Changed during fetch")
        val delayed = object : SyncStore by store {
            override suspend fun read(name: String): ByteArray? {
                if (name == "blobs/${Sha256.hex(changed)}") desk.local.put(book, live)
                return store.read(name)
            }
        }
        val previous = desk.state
        assertFailsWith<SyncException> { desk.sync(delayed) }
        assertEquals(previous, desk.state)
        assertEquals(live, desk.local.text(book))
        assertEquals(1, desk.sync().merged)
        val combined = desk.local.text(book)!!
        assertTrue("Changed during fetch" in combined && "Changed here" in combined)
    }

    @Test
    fun slowerClockEditsBeatAConcurrentTombstoneAndAreNotReverted() = runTest {
        shared()
        desk.local.put(book, changed)
        time += 100_000
        phone.local.items.remove(book)
        phone.sync()
        val deleted = phone.state.items.getValue(book)
        assertTrue(deleted.deleted)
        time = 1
        desk.sync()
        assertTrue(desk.state.items.getValue(book).newerThan(deleted))
        phone.sync()
        assertEquals(changed, phone.local.text(book))
        assertTrue(desk.sync().nothing)
    }

    @Test
    fun peerAcknowledgementIncludesTheMarksAndSuggestionsAndRepairsAStoreGap() = runTest {
        shared()
        for ((path, text) in listOf(notes to """{"version":1,"marks":[]}""", suggestions to """{"passes":[]}""")) {
            desk.local.put(path, text)
            assertEquals(emptyList(), desk.sync().guidePeers[book])
            phone.sync()
            assertEquals(listOf("phone"), desk.sync().guidePeers[book])
        }
        val original = desk.state.items
        val files = original.values.map { "blobs/${it.hash}" }
        files.forEach { store.files.remove(it) }
        assertEquals(files.size, desk.sync().sent)
        assertEquals(original, desk.state.items)
        assertTrue(files.all { it in store.files })
        assertTrue(desk.sync().nothing)
    }

    @Test
    fun malformedRemoteFilesCannotReplaceReadableBooks() = runTest {
        shared()
        val broken = """{"title":"Oops","chapters":[{"title":"Chapter","sections":[{"title":"Section","blocks":"lost"}]}]}"""
        fun publish(v: Version) {
            val manifest = Manifest("phone", "phone", time++, mapOf(book to v))
            store.files["devices/phone.json"] = Sync.json.encodeToString(Manifest.serializer(), manifest).encodeToByteArray()
        }
        val v = Version(Sha256.hex(broken), time++, "phone")
        store.files["blobs/${v.hash}"] = broken.encodeToByteArray()
        publish(v)
        val report = desk.sync()
        assertEquals(first, desk.local.text(book))
        assertEquals(broken, desk.local.text(report.recoveries.single()))
        val safe = desk.state
        publish(Version("", time++, "phone"))
        assertFailsWith<SyncException> { desk.sync() }
        assertEquals(safe, desk.state)
        assertEquals(first, desk.local.text(book))
    }

    /** What a device sees of the store as it was when it looked: what it writes, the other sees at its next look. */
    private class AtOnce(private val of: MemoryStore) : SyncStore {
        val seen = MemoryStore().apply { files += of.files }
        private val wrote = LinkedHashMap<String, ByteArray>()
        override val label = "at once"
        override suspend fun list(folder: String) = seen.list(folder)
        override suspend fun read(name: String) = seen.read(name)
        override suspend fun write(name: String, bytes: ByteArray) { seen.write(name, bytes); wrote[name] = bytes }
        override suspend fun delete(name: String) = error("nothing is deleted here")
        fun over() { of.files += wrote }
    }

    /** B148: two devices that edit one guide and then always look at the very same moment settle on one version of it. */
    @Test
    fun twoDevicesThatLookAtTheSameMomentSettle() = runTest {
        shared()
        desk.local.put(book, changed.replace("\"title\":\"First\"", """"title":"First","sources":["a"],"desk":1"""))
        phone.local.put(book, first.replace("Two", "Changed there").replace("\"title\":\"First\"", """"title":"First","phone":2,"sources":["b"]"""))
        suspend fun look() {
            val both = listOf(desk, phone).map { it to AtOnce(store) }
            both.forEach { (device, at) -> device.sync(at) }
            both.forEach { (_, at) -> at.over() }
        }
        repeat(4) { look() }
        val settled = desk.local.text(book)
        assertEquals(settled, phone.local.text(book))
        assertTrue("Changed here" in settled!! && "Changed there" in settled && "\"desk\":1" in settled && "\"phone\":2" in settled, settled)
        val manifests = store.files.filterKeys { it.startsWith("devices/") }.mapValues { it.value.decodeToString() }
        look()
        assertEquals(settled, desk.local.text(book))
        assertEquals(manifests, store.files.filterKeys { it.startsWith("devices/") }.mapValues { it.value.decodeToString() }, "nothing more to say")
    }

    @Test
    fun aMergeIsTheSameFileOnBothDevices() {
        val left = changed.replace("\"title\":\"First\"", """"title":"First","desk":1""")
        val right = first.replace("\"title\":\"First\"", """"title":"First","phone":2""")
        fun one(mine: String, theirs: String, newer: Boolean) =
            SyncMerges.guide(ConflictRule.GUIDE_BOOK, first.encodeToByteArray(), mine.encodeToByteArray(), theirs.encodeToByteArray(), newer).bytes.decodeToString()
        assertEquals(one(left, right, true), one(right, left, false))
        // One guide written in two orders: the newer's own bytes, whichever device asks.
        val turned = """{"chapters":[],"title":"First"}"""
        val plain = """{"title":"First","chapters":[]}"""
        assertEquals(listOf(plain, plain), listOf(one(plain, turned, true), one(turned, plain, false)))
    }
}
