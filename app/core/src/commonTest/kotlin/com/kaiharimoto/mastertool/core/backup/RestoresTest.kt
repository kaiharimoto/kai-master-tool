package com.kaiharimoto.mastertool.core.backup

import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** What a restore leaves as it is on this device, and how much a backup may hold. */
class RestoresTest {
    private fun settings(text: String) = Backups.json.decodeFromString(NeuePreferences.serializer(), text)
    private fun fields(p: AiPrefs) = Backups.json.encodeToJsonElement(AiPrefs.serializer(), p).jsonObject

    /** Every field of Ai's another than it is by default. */
    private val from = settings(
        """{"scale":1.25,"foil":"backed","renderer":"software","restGiveBack":false,"ai":{"enabled":false,"name":"Backed","connections":[{"id":"b","provider":"q","baseUrl":"https://example.org","program":"/x"}],
            "active":"b","effort":"high","alwaysAllow":true,"panelOpen":true,"panelWidth":500.0,"introSeen":true,"voiceModel":"small","uses":4,"takeover":"seen",
            "courseBrowser":"/y","sleepConnection":"b","routeConnections":{"scout":"b"},"heavySwarm":true,"swarmKeepAwake":true,"swarmLoginStart":true,
            "tiers":{"write":"allow","outward":"allow","destructive":"allow"}},
            "lab":{"allowed":true,"runCents":9000}}""",
    )

    @Test
    fun whatIsThisDevicesStays() {
        val here = settings("""{"ai":{"name":"Here","connections":[{"id":"a","provider":"p"}],"active":"a","tiers":{"write":"ask","outward":"off","destructive":"ask"}}}""")
        val back = Restores.settings(from, here)
        assertEquals("backed", back.foil, "the rest is the backup's")
        assertEquals("Backed", back.ai.name)
        assertEquals("high", back.ai.effort)
        assertFalse(back.ai.enabled)
        assertNotEquals(from.lab, here.lab)
        assertEquals(here.lab, back.lab)
        assertNotEquals(from.renderer, here.renderer)
        assertEquals(here.renderer to here.restGiveBack, back.renderer to back.restGiveBack)
        val (was, now, theirs) = listOf(here.ai, back.ai, from.ai).map(::fields)
        // Sync's own list of this device's, so a field added there is kept by a restore too.
        for (field in SyncedPrefs.AI_DEVICE + Restores.GUARDS) {
            assertNotEquals(theirs[field], was[field], "$field: the backup's is another, or this proves nothing")
            assertEquals(was[field], now[field], field)
        }
        for (field in SyncedPrefs.AI_SYNCED - Restores.GUARDS) assertEquals(theirs[field], now[field], field)
        assertFalse(Restores.toConnect(from, here))
    }

    /** Two gigabytes agreed to on one device are not agreed to on another, and none under way is stopped by a file. */
    @Test
    fun theCardPicturesAreAskedAboutOnEachDevice() {
        for (here in listOf(true, false)) for (there in listOf(true, false)) {
            assertEquals(here, Restores.settings(NeuePreferences(hdArt = there), NeuePreferences(hdArt = here)).hdArt)
        }
    }

    @Test
    fun aComputerWhereAiWasNeverSetUpStaysSo() {
        val back = Restores.settings(from, NeuePreferences())
        assertTrue(back.ai.connections.isEmpty() && back.ai.active == null && !back.ai.alwaysAllow)
        assertTrue(Restores.toConnect(from, NeuePreferences()))
        assertFalse(Restores.toConnect(NeuePreferences(), NeuePreferences()))
        assertFalse(Restores.toConnect(null, NeuePreferences()))
    }

    @Test
    fun whatAiMayDoIsTheStricterOfBoth() {
        fun may(tiers: String, always: Boolean) = settings("""{"ai":{"alwaysAllow":$always,"tiers":$tiers}}""")
        val strict = may("""{"write":"ask","outward":"off","destructive":"off"}""", false)
        val loose = may("""{"write":"allow","outward":"allow","destructive":"ask"}""", true)
        // A new computer keeps what the person turned off before, and a file never loosens this one.
        for (back in listOf(Restores.settings(strict, loose), Restores.settings(loose, strict))) {
            assertEquals(strict.ai.tiers, back.ai.tiers)
            assertFalse(back.ai.alwaysAllow)
        }
        assertEquals(strict.ai.tiers, Restores.settings(strict, NeuePreferences()).ai.tiers)
        assertTrue(Restores.settings(loose, loose).ai.alwaysAllow, "said on both")
        val each = Restores.settings(may("""{"write":"off","outward":"allow"}""", false), may("""{"write":"allow","outward":"ask"}""", false))
        assertEquals(listOf("off", "ask"), listOf(each.ai.tiers.write, each.ai.tiers.outward), "each by itself")
    }

    @Test
    fun aCourseBeingStudiedWaits() {
        val course = Course(id = "c", start = "https://example.org/course", title = "Made up")
        fun put(name: String, state: Course.State) = CourseCodec.read(Restores.file(name, CourseCodec.write(course.copy(state = state)).encodeToByteArray()).decodeToString())
        assertEquals(Course.State.PAUSED, put("ai/courses/c/course.json", Course.State.STUDYING)?.state)
        assertEquals("Made up", put("ai/courses/c/course.json", Course.State.STUDYING)?.title)
        assertEquals(Course.State.DONE, put("ai/courses/c/course.json", Course.State.DONE)?.state)
        for (name in listOf("ai/courses/c/course.json", "ai/MEMORY.md", "duel/replays/r.json")) {
            val odd = "not a course".encodeToByteArray()
            assertContentEquals(odd, Restores.file(name, odd), name)
        }
    }

    @Test
    fun aBackupHasRoomForItsSizeAndNoMore() {
        val room = BackupRoom(size = 2, entry = 100, entries = 3, spare = 30)
        assertEquals(100, room.next)
        room.take(100)
        assertEquals(50, room.next, "sixty times two and thirty, less what was taken")
        assertFailsWith<IllegalStateException> { room.take(51) }
        assertFailsWith<IllegalStateException> { BackupRoom(size = 2, entry = 100, spare = 30).take(101) }
        val few = BackupRoom(size = 2, entries = 1)
        few.take(0)
        assertFailsWith<IllegalStateException> { few.take(0) }
        // A heavy user's: 400 MB packed to 100, some of it a guide of 60 MB, in 30,000 files.
        val heavy = BackupRoom(size = 100L * 1024 * 1024)
        repeat(30_000) { heavy.take(14_000) }
        heavy.take(60L * 1024 * 1024)
        assertEquals(BackupRoom.ENTRY, BackupRoom(Long.MAX_VALUE / 100).next)
    }

    @Test
    fun whatWasLeftOutIsSaidByName() {
        assertEquals("", Restores.leftOut(emptyList(), emptyList()))
        assertEquals(". One file was left out: Windows has no files of its name (con.js)", Restores.leftOut(listOf("world/w/files/con.js"), emptyList()))
        assertEquals(". One file could not be written, and was left out (MEMORY.md)", Restores.leftOut(emptyList(), listOf("ai/MEMORY.md")))
        assertEquals(
            ". 2 files were left out: Windows has no files of their names (con, nul). 5 files could not be written, and were left out (1, 2, 3 and 2 more)",
            Restores.leftOut(listOf("ai/con", "ai/nul"), (1..5).map { "ai/$it" }),
        )
        assertEquals(". One file could not be written, and was left out (${"a".repeat(39)}…)", Restores.leftOut(emptyList(), listOf("ai/" + "a".repeat(41))))
        assertEquals(". One file could not be written, and was left out (${"a".repeat(38)}…)", Restores.leftOut(emptyList(), listOf("ai/" + "a".repeat(38) + "\uD83D\uDE00aa")))
    }
}
