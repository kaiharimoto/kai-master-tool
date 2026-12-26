package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.random.Random
import kotlin.test.Ignore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * B900 (`docs/rust/BUGS.md`): two devices that each send a change to the same thing before either sees the other's. Each has a copy
 * of the store of its own here, as a synced folder's program keeps one, and what one wrote reaches the others when it is carried.
 */
class SyncApartTest {
    private class Device(val name: String) : SyncStore, SyncLocal {
        override suspend fun settle() {}
        val items = LinkedHashMap<String, Pair<String, Long>>()
        val store = LinkedHashMap<String, ByteArray>()
        var state = SyncState(name.lowercase())
        val aside = ArrayList<String>()
        var now = 1_000L

        /** What came in a sync that ended early, which the app writes down as it comes (B551). */
        val taken = ArrayList<Taken>()
        private var undone = emptyMap<String, SyncTaken.Undone>()

        /** How many of the store's requests are answered before it goes away. */
        var left = Int.MAX_VALUE
        private fun asked() { if (left-- <= 0) throw SyncException("The store went away.") }

        override val label = "a folder"
        override suspend fun list(folder: String): List<String> { asked(); return store.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") } }
        override suspend fun read(name: String): ByteArray? { asked(); return store[name] }
        override suspend fun write(name: String, bytes: ByteArray) { asked(); store[name] = bytes }
        override suspend fun delete(name: String) { store.remove(name) }

        override suspend fun snapshot() = items.mapValues { (_, v) -> v.first.encodeToByteArray().let { b -> LocalItem(Sha256.hex(b), v.second) { b } } }
        /** The app ends as the next thing is deleted here: before it is, or after. */
        var falls: Boolean? = null
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            val after = falls.takeIf { bytes == null }
            if (after != false) put(path, bytes?.decodeToString())
            if (after != null) { falls = null; throw SyncException("The app was ended.") }
            return true
        }
        override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean { put("$path.${Sha256.hex(bytes).take(8)}", bytes.decodeToString()); return true }
        override suspend fun keepAside(path: String, bytes: ByteArray, from: String): Boolean { aside += "$from: ${bytes.decodeToString()}"; return true }

        override fun took(path: String, version: Version) { taken += Taken("", mapOf(path to version), state.lastSync) }
        override suspend fun deletes(path: String, version: Version, was: Was?) {
            taken += Taken("", mapOf(path to version), state.lastSync, was?.let { mapOf(path to it) }.orEmpty())
        }
        override fun undone(items: Map<String, Version>, snapshot: Map<String, LocalItem>) = SyncTaken.stands(items, undone, snapshot)

        /** The lists it put into its store since its state was last saved. */
        var sent = listOf<Long>()
        override fun publishes(at: Long) { sent += at }
        override fun published(at: Long) = at in sent

        fun put(path: String, text: String?) { if (text == null) items.remove(path) else items[path] = text to now }
        operator fun get(path: String) = items[path]?.first

        suspend fun sync(): SyncReport {
            now += 10
            val (next, report) = SyncEngine(this, this, name.lowercase(), name, { now }).run(SyncTaken.over(state, taken).also { undone = it.undone }.state)
            state = next
            taken.clear()
            sent = emptyList()
            return report
        }
    }

    private fun at(list: ByteArray) = Sync.json.decodeFromString(Manifest.serializer(), list.decodeToString()).at

    private fun carry(from: Device, to: Device, whether: (String) -> Boolean = { true }) {
        if (from === to) return
        for ((name, bytes) in from.store) {
            val held = to.store[name]
            if ((held == null || name.startsWith("devices/") && at(held) < at(bytes)) && whether(name)) to.store[name] = bytes
        }
    }

    private fun carried(devices: List<Device>) = devices.forEach { from -> devices.forEach { carry(from, it) } }

    /** Everything carried and synced until nobody has more to say. */
    private suspend fun settled(vararg devices: Device) {
        repeat(12) {
            carried(devices.toList())
            val quiet = devices.map { d -> d.sync().nothing.also { carried(devices.toList()) } }.all { it }
            if (quiet) {
                assertTrue(devices.all { d -> d.items.mapValues { it.value.first } == devices[0].items.mapValues { it.value.first } }, "they hold the same")
                return
            }
        }
        error("there is always more to say")
    }

    /** Each changes [path] from [was] and sends it, neither having seen the other's. */
    private suspend fun unseen(path: String, was: String, one: String?, other: String?): Pair<Device, Device> {
        val desk = Device("Desk")
        val tablet = Device("Tablet")
        desk.put(path, was)
        settled(desk, tablet)
        desk.now = 5_000
        tablet.now = 6_000
        desk.put(path, one)
        tablet.put(path, other)
        desk.sync()
        tablet.sync()
        settled(desk, tablet)
        return desk to tablet
    }

    @Test
    fun whatTwoDevicesEachSentUnseenIsAllThere() = runTest {
        val (desk, _) = unseen(MEMORY, "- one\n- two\n", "- one\n- two\n- desk\n", "- two\n- tablet\n")
        assertEquals(setOf("- two", "- desk", "- tablet"), desk[MEMORY]!!.lines().filter { it.isNotEmpty() }.toSet(), "what one took out stays out")
    }

    @Test
    fun twoVersionsOfADeckAreBothKeptAndOnce() = runTest {
        val (desk, _) = unseen(DECK, "a", "b", "c")
        assertEquals("c", desk[DECK])
        assertEquals(setOf("b", "c"), desk.items.values.map { it.first }.toSet())
        assertEquals(2, desk.items.size)
        for ((one, other) in listOf(null to "c", "c" to null)) assertEquals(listOf("c"), unseen(DECK, "a", one, other).second.items.values.map { it.first }, "an edit beats a deletion")
    }

    /**
     * B907: one device changes a file while another deletes it, and a third hears of the two in either order, its syncs ending early: the
     * change is there on all of them, as where nothing ends early.
     */
    @Test
    fun aChangeBeatsADeletionOnADeviceWhoseSyncsEndEarly() = runTest {
        val gone = ArrayList<String>()
        for ((path, was, new) in listOf(Triple(MEMORY, "- a\n", "- a\n- b\n"), Triple(DECK, "a", "b"))) for (first in 0..2) for (second in 0..2) for (one in 0..8) for (two in 0..8) for (editLater in listOf(false, true)) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            val phone = Device("Phone")
            desk.put(path, was)
            settled(desk, tablet, phone)
            (if (editLater) desk else phone).now += 500
            desk.put(path, new)
            phone.put(path, null)
            desk.sync()
            phone.sync()
            for ((from, left) in listOf(first to one, second to two)) {
                if (from != 1) carry(desk, tablet)
                if (from != 0) carry(phone, tablet)
                tablet.left = left
                runCatching { tablet.sync() }
                tablet.left = Int.MAX_VALUE
            }
            settled(desk, tablet, phone)
            if (desk[path] != new) gone += "$path $first $second $one $two $editLater"
        }
        assertEquals(emptyList(), gone)
    }

    /** B907: ended between the deletion here and what says that it came, on either side of it: a change that did not know of it stands. */
    @Test
    fun anAppEndedAsItDeletesWhatCameDeletedTakesNobodysChangeWithIt() = runTest {
        for ((path, was, new) in listOf(Triple(MEMORY, "- a\n", "- a\n- b\n"), Triple(DECK, "a", "b"))) for (after in listOf(false, true)) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            val phone = Device("Phone")
            desk.put(path, was)
            settled(desk, tablet, phone)
            phone.now += 500
            desk.put(path, new)
            phone.put(path, null)
            desk.sync()
            phone.sync()
            carry(desk, tablet)
            tablet.sync()
            carry(phone, tablet)
            tablet.falls = after
            assertTrue(runCatching { tablet.sync() }.isFailure)
            settled(desk, tablet, phone)
            assertEquals(new, phone[path], "$path, ended after it: $after")
        }
    }

    /**
     * B1285: ended before the deletion was done, it is done by the next sync, however often that ends there; and the other one, whose turn
     * had not come, with it. What the person changed here since stays, and so does what another device made of it meanwhile.
     */
    @Test
    fun aDeletionThatWasSaidAndNotDoneIsDoneByTheNextSync() = runTest {
        val other = "ai/USER.md"
        for ((path, was, new) in listOf(Triple(MEMORY, "- a\n", "- a\n- b\n"), Triple(DECK, "a", "b"))) for (times in 1..3) for (since in listOf("nothing", "here", "there")) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            desk.put(path, was)
            desk.put(other, "- other\n")
            settled(desk, tablet)
            desk.put(path, null)
            desk.put(other, null)
            desk.sync()
            carry(desk, tablet)
            repeat(times) {
                tablet.falls = false
                assertTrue(runCatching { tablet.sync() }.isFailure)
            }
            assertEquals(was to true, tablet[path] to (tablet[other] != null))
            tablet.now += 500
            desk.now = tablet.now
            if (since == "here") tablet.put(path, new)
            if (since == "there") desk.put(path, new)
            settled(desk, tablet)
            assertEquals(new.takeIf { since != "nothing" } to null, desk[path] to desk[other], "$path, $times: $since")
        }
    }

    /** B1285: what was deleted, and is here just as it was because the person put it back before the next sync, stays. */
    @Test
    fun whatWasDeletedAndPutBackAsItWasStays() = runTest {
        for ((path, was) in listOf(MEMORY to "- a\n", DECK to "a")) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            desk.put(path, was)
            settled(desk, tablet)
            desk.put(path, null)
            desk.sync()
            carry(desk, tablet)
            tablet.falls = true
            assertTrue(runCatching { tablet.sync() }.isFailure)
            assertEquals(null, tablet[path])
            tablet.now += 500
            tablet.put(path, was)
            settled(desk, tablet)
            assertEquals(was, desk[path])
        }
    }

    /** B1285: the same put back with the time it had, as a web of a backup is, after the sync went on from the deletion and then ended early. */
    @Test
    fun whatWasDeletedAndPutBackWithItsOwnTimeStays() = runTest {
        for ((path, was) in listOf("webs/w.json" to "a", MEMORY to "- a\n")) {
            var cut = 0
            for (answers in 0..11) {
                val desk = Device("Desk")
                val tablet = Device("Tablet")
                desk.put(path, was)
                settled(desk, tablet)
                desk.put(path, null)
                desk.sync()
                carry(desk, tablet)
                val before = tablet.items.getValue(path)
                tablet.left = answers
                val early = runCatching { tablet.sync() }.isFailure
                tablet.left = Int.MAX_VALUE
                if (!early || tablet[path] != null) continue
                cut++
                tablet.items[path] = before
                settled(desk, tablet)
                assertEquals(was, desk[path], "$path, after $answers")
            }
            assertTrue(cut > 0, path)
        }
    }

    /**
     * B907: the same where the deletion is the older, and the list of who made the change is away for that one sync. The change came in a
     * sync that ended early, before this device's own list said so.
     */
    @Test
    fun anOlderDeletionMetWhileTheListWithTheChangeIsAwayTakesItNowhere() = runTest {
        for ((path, was, new) in listOf(Triple(MEMORY, "- a\n", "- a\n- b\n"), Triple(DECK, "a", "b"))) for (ends in listOf(null, false, true)) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            val phone = Device("Phone")
            desk.put(path, was)
            settled(desk, tablet, phone)
            desk.now += 500
            desk.put(path, new)
            phone.put(path, null)
            desk.sync()
            phone.sync()
            carry(desk, tablet)
            // Ended as soon as the change is here.
            assertTrue((1..11).any { answers ->
                tablet.left = answers
                runCatching { tablet.sync() }.isFailure && tablet[path] == new
            })
            tablet.left = Int.MAX_VALUE
            carry(phone, tablet)
            tablet.store.remove("devices/desk.json")
            tablet.falls = ends
            assertEquals(ends != null, runCatching { tablet.sync() }.isFailure)
            assertEquals(ends != false, tablet[path] == null, "the older is taken")
            settled(desk, tablet, phone)
            assertEquals(new, desk[path], "$path, ended after it: $ends")
        }
    }

    @Test
    fun prepsGamesLoggedOnBothAreAllThere() = runTest {
        fun games(ids: String) = "{\"games\":[" + ids.split(' ').joinToString(",") { "{\"id\":\"$it\"}" } + "]}"
        assertEquals(games("a c desk tablet"), unseen("prefs/prep.json", games("a b c"), games("a b c desk"), games("a c tablet")).first["prefs/prep.json"])
    }

    @Test
    fun oneThatWentBackToWhatStoodBeforeIsHeard() = runTest {
        for (tabletFirst in listOf(true, false)) for ((path, x, y, w) in listOf(
            listOf(MEMORY, "- x\n", "- x\n- y\n", "- x\n- y\n- w\n"), listOf(DECK, "x", "y", "w"), listOf("ai/SOUL.md", "x", "y", "w"),
            listOf(SETTINGS, "{\"theme\":\"dark\",\"n\":1}", "{\"theme\":\"light\",\"n\":1}", "{\"theme\":\"light\",\"n\":2}"),
        )) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            desk.put(path, x)
            settled(desk, tablet)
            desk.put(path, y)
            settled(desk, tablet)
            desk.now = 5_000
            tablet.now = 6_000
            desk.put(path, w)
            tablet.put(path, x)
            desk.sync()
            tablet.sync()
            carried(listOf(desk, tablet))
            if (tabletFirst) tablet.sync()
            settled(desk, tablet)
            when (path) {
                MEMORY -> assertEquals(setOf("- x", "- w"), desk[path]!!.lines().filter { it.isNotEmpty() }.toSet())
                SETTINGS -> assertEquals("{\"theme\":\"dark\",\"n\":2}", desk[path])
                DECK -> assertEquals(setOf("x", "w"), desk.items.values.map { it.first }.toSet())
                else -> assertEquals(1, desk.aside.size + tablet.aside.size, "the other is aside")
            }
        }
    }

    @Test
    fun ofAFileThatIsOneThingTheOtherVersionIsPutAside() = runTest {
        val (desk, tablet) = unseen("ai/SOUL.md", "a", "b", "c")
        assertEquals("c", tablet["ai/SOUL.md"])
        assertEquals(listOf("Desk: b"), desk.aside, "whose version it was has it")
    }

    @Test
    fun oneThatWasAwayForLongGetsTheNewestAndNoCopy() = runTest {
        val devices = listOf(Device("Desk"), Device("Tablet"), Device("Phone"))
        val (desk, tablet, phone) = devices
        phone.put(DECK, "the phone's")
        settled(desk, tablet, phone)
        repeat(40) { n ->
            val d = if (n % 2 == 0) desk else tablet
            d.now = 10_000L + 1_000 * n
            d.put(DECK, "version $n")
            settled(desk, tablet)
        }
        settled(desk, tablet, phone)
        assertEquals(listOf("version 39"), phone.items.values.map { it.first })
    }

    @Test
    fun whateverTheOrderNothingThatWasWrittenIsGone() = runTest {
        for (seed in 1..120) {
            val r = Random(seed)
            val devices = listOf(Device("Desk"), Device("Tablet"), Device("Phone"))
            devices[0].put(MEMORY, "- first\n")
            devices[0].put(DECK, "first")
            settled(*devices.toTypedArray())
            val lines = mutableSetOf("- first")
            val out = mutableSetOf<String>()
            val decks = mutableSetOf<String>()
            val over = mutableSetOf<String>()
            repeat(r.nextInt(60)) { n ->
                val d = devices[r.nextInt(3)]
                d.now += r.nextInt(500)
                when (r.nextInt(10)) {
                    0, 1 -> { d.put(MEMORY, d[MEMORY] + "- line $n\n"); lines += "- line $n" }
                    2 -> d[MEMORY]!!.lines().filter { it.isNotEmpty() }.randomOrNull(r)?.let { gone -> d.put(MEMORY, d[MEMORY]!!.replace("$gone\n", "")); out += gone }
                    3, 4 -> { over += d[DECK]!!; d.put(DECK, "deck $n"); decks += "deck $n" }
                    5, 6, 7 -> {
                        // Now and then the store goes away in the middle.
                        if (r.nextInt(3) == 0) d.left = r.nextInt(12)
                        try { d.sync() } catch (e: SyncException) { /* Something it names has not come yet, or it went away. */ }
                        d.left = Int.MAX_VALUE
                    }
                    else -> carry(d, devices[r.nextInt(3)]) { r.nextInt(4) > 0 }
                }
            }
            settled(*devices.toTypedArray())
            val held = devices[0][MEMORY]!!.lines().toSet()
            assertTrue(held.containsAll(lines - out), "seed $seed: ${lines - out - held} gone")
            val there = devices[0].items.filterKeys { it.startsWith(DECK) }.values.map { it.first }.toSet()
            assertTrue(there.containsAll(decks - over), "seed $seed: ${decks - over - there} gone")
            assertTrue(devices[0][DECK] !in over, "seed $seed: an older one is back")
        }
    }

    private companion object {
        const val MEMORY = "ai/MEMORY.md"
        const val DECK = "decks/lanterns.json"
        const val SETTINGS = "prefs/neue.json"
    }

    /**
     * A device put back to an older copy of itself ("Before this Neue") that writes one more thing before it syncs again: what stands in
     * the newer list of its own was never taken out (r62-book's lost games). A sync that ended as its list went up still knows its edit.
     */
    @Test
    fun aDevicePutBackTakesNothingOut() = runTest {
        for ((path, was, since, back) in listOf(
            listOf("ai/MEMORY.md", "- One\n", "- One\n- Since\n", "- One\n- Back\n"),
            listOf("prefs/prep.json", """{"games":[{"id":"one"}]}""", """{"games":[{"id":"one"},{"id":"Since"}]}""", """{"games":[{"id":"one"},{"id":"Back"}]}"""),
        )) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            suspend fun rounds() = repeat(3) { for (d in listOf(desk, tablet)) { carry(desk, tablet); carry(tablet, desk); d.sync() } }
            desk.put(path, was)
            rounds()
            val (items, state) = LinkedHashMap(desk.items) to desk.state
            desk.put(path, since)
            rounds()
            desk.items.clear()
            desk.items.putAll(items)
            desk.state = state
            desk.put(path, back)
            rounds()
            for (d in listOf(desk, tablet)) for (word in listOf("Since", "Back")) assertTrue(word in d[path].orEmpty(), "$word of $path on ${d.name}: ${d[path]}")
        }
    }

    /** A guide's original is kept because it does not read, and every device has it. */
    @Test
    fun aGuidesDamagedOriginalReachesEveryDevice() = runTest {
        val desk = Device("Desk")
        val tablet = Device("Tablet")
        val (original, talk) = "ai/guide-recovery/fox.book.json/one.json" to "present/p.json"
        for (path in listOf(original, talk)) desk.put(path, "{\"title\"")
        repeat(3) { for (d in listOf(desk, tablet)) { carry(desk, tablet); carry(tablet, desk); d.sync() } }
        assertEquals("{\"title\"", tablet[original])
        assertEquals(null, tablet[talk], "a presentation that is not whole waits")
        assertEquals(listOf(talk) to emptyList<String>(), desk.sync().unread to tablet.sync().unread)
    }

    /** A list is written down before it goes up: a place that goes away as it is put there never holds one that is not known. */
    @Test
    fun aListIsWrittenDownBeforeItGoesUp() = runTest {
        for (left in 0..20) {
            val desk = Device("Desk")
            desk.put("ai/MEMORY.md", "- One\n")
            desk.left = left
            val ended = runCatching { desk.sync() }.isFailure
            val up = "devices/desk.json" in desk.store
            assertTrue(ended && !up, "the list went up, and had not been written down")
            if (desk.sent.isNotEmpty()) return@runTest
        }
        error("the place never went away")
    }

    /**
     * The theme there and back, seen everywhere; then, unseen by each other, one device changes `n`, and the other `m` and the theme
     * once more: that one stands (B901, reviewer B's play).
     */
    @Test
    fun aSettingPutBackAndTurnedAgainIsTurned() = runTest {
        val path = "prefs/neue.json"
        fun of(theme: String, m: Int, n: Int) = """{"theme":"$theme","m":$m,"n":$n}"""
        for (ways in 0 until 8) {
            val all = listOf("Desk", "Tablet", "Phone").take(if (ways and 4 != 0) 3 else 2).map(::Device)
            suspend fun rounds() = repeat(4) { for (d in all) { for (a in all) for (b in all) carry(a, b); d.sync() } }
            val turned = all[ways and 1]
            for (theme in listOf("light", "dark", "light")) {
                turned.put(path, of(theme, 0, 0))
                rounds()
            }
            val darkened = all[ways shr 1 and 1]
            for (d in all.take(2)) d.put(path, if (d === darkened) of("dark", 1, 0) else of("light", 0, 1))
            for (d in all.take(2)) d.sync()
            rounds()
            for (d in all) assertEquals(of("dark", 1, 1), d[path], "way $ways on ${d.name}")
        }
    }

    /**
     * A setting on, then off with something else changed, both seen by both; then one turns it on as the other changes a third thing: it
     * is on (B901, r62-book's play). So it is one level down, and in a list of things with ids.
     */
    @Test
    fun aSwitchTurnedOnAgainIsOn() = runTest {
        val path = "prefs/neue.json"
        val flat = { k: Int, n: Int, own: Int -> """{"k":$k,"n":$n,"own":$own}""" }
        val deep = { k: Int, n: Int, own: Int -> """{"duel":{"k":$k,"n":$n,"own":$own}}""" }
        val listed = { k: Int, n: Int, own: Int -> """{"games":[{"id":"a","k":$k,"n":$n},{"id":"b","own":$own}]}""" }
        for (of in listOf(flat, deep, listed)) for (deskFirst in listOf(true, false)) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            val order = if (deskFirst) listOf(desk, tablet) else listOf(tablet, desk)
            suspend fun rounds() = repeat(4) { for (d in order) { carry(desk, tablet); carry(tablet, desk); d.sync() } }
            for (was in listOf(of(0, 0, 0), of(1, 1, 0), of(0, 2, 0))) {
                desk.put(path, was)
                rounds()
            }
            desk.put(path, of(1, 2, 0))
            tablet.put(path, of(0, 2, 7))
            for (d in order) d.sync()
            rounds()
            for (d in order) assertEquals(Sync.json.parseToJsonElement(of(1, 2, 7)), Sync.json.parseToJsonElement(d[path]!!), "${d.name}, the desk first $deskFirst")
        }
    }

    /** Of a list of things with ids emptied on purpose, what another added is there. */
    @Test
    fun aListEmptiedLosesNothingAnotherAdded() = lists("a b", "", "a b here", "here")

    /** One of a list of things with ids taken out, and put back as it was, is there. */
    @Ignore // B901, for after the switch: which ancestor was made of which is not stored.
    @Test
    fun oneOfAListPutBackIsThere() = lists("b", "a b", "b here", "a b here")

    private fun lists(before: String, here: String, there: String, wanted: String) = runTest {
        val path = "prefs/prep.json"
        fun games(ids: String) = """{"games":[${ids.split(' ').filter { it.isNotEmpty() }.joinToString(",") { """{"id":"$it"}""" }}]}"""
        fun ids(text: String?) = Regex(""""id":"(\w+)"""").findAll(text.orEmpty()).map { it.groupValues[1] }.toSet()
        for (deskFirst in listOf(true, false)) {
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            val order = if (deskFirst) listOf(desk, tablet) else listOf(tablet, desk)
            suspend fun rounds() = repeat(4) { for (d in order) { carry(desk, tablet); carry(tablet, desk); d.sync() } }
            for (was in listOf("a b", before)) {
                desk.put(path, games(was))
                rounds()
            }
            desk.put(path, games(here))
            tablet.put(path, games(there))
            for (d in order) d.sync()
            rounds()
            for (d in order) assertEquals(wanted.split(' ').toSet(), ids(d[path]), "${d.name}, $before to $here, the desk first $deskFirst")
        }
    }

    /**
     * A value goes 0, 1, 2, each seen by both; then, unseen by each other, one device makes it 3 or takes the thing out, and the other,
     * the later, puts it back to 1 on purpose: that one stands. r62-book's plays, which a mend of B901 lost.
     */
    @Test
    fun onePutBackOnPurposeStands() = runTest {
        val without = """{"games":[{"id":"b"}]}"""
        val plays = listOf<Pair<String, (Int) -> String>>(
            "prefs/neue.json" to { k -> """{"k":$k}""" },
            "prefs/neue.json" to { k -> """{"duel":{"k":$k}}""" },
            // A list with no ids is one value.
            "prefs/neue.json" to { k -> if (k == 3) """{"k":[4]}""" else """{"k":[${(1..k + 1).joinToString(",")}]}""" },
            "prefs/prep.json" to { k -> """{"games":[{"id":"a","k":$k},{"id":"b"}]}""" },
            "prefs/prep.json" to { k -> """{"webs":[{"id":"w","shares":{"d":$k}}]}""" },
            "prefs/prep.json" to { k -> """{"webs":[{"id":"w","decks":[{"id":"d","share":$k}]}]}""" },
        )
        for ((n, play) in plays.withIndex()) for (way in 0 until if (n == 3) 3 else 1) for (deskFirst in listOf(true, false)) {
            val (path, of) = play
            val desk = Device("Desk")
            val tablet = Device("Tablet")
            val order = if (deskFirst) listOf(desk, tablet) else listOf(tablet, desk)
            suspend fun rounds() = repeat(4) { for (d in order) { carry(desk, tablet); carry(tablet, desk); d.sync() } }
            for (k in 0..2) {
                desk.put(path, of(k))
                rounds()
            }
            desk.now = 5_000
            tablet.now = 6_000
            desk.put(path, if (way == 0) of(3) else if (way == 1) without else of(1))
            tablet.put(path, if (way == 2) without else of(1))
            for (d in listOf(desk, tablet)) d.sync()
            rounds()
            for (d in order) assertEquals(Sync.json.parseToJsonElement(of(1)), Sync.json.parseToJsonElement(d[path]!!), "play $n, way $way, on ${d.name}, the desk first $deskFirst")
        }
    }
}
