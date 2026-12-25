package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Phase O, O.2c: standing schedules — due on the desk that confirmed them only, a missed run once, never two at once. */
class SchedulesTest {
    private val hour = 60 * 60_000L

    /** What this desk said yes to: every test schedule as it is made, unless a test says otherwise. */
    private val ok: Map<String, String> get() = made.associate { it.id to Schedules.print(it) }
    private val made = mutableListOf<Schedule>()
    private fun s(id: String, desk: String = "me", every: Int = Schedules.DAY, created: Long = 0, last: Long = 0, paused: Boolean = false) =
        Schedule(id = id, brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = every, desk = desk, createdAt = created, lastRun = last, paused = paused).also { made += it }

    @Test
    fun aScheduleRunsOnlyOnTheDeskThatConfirmedIt() {
        val list = listOf(s("a"), s("b", desk = "other"), s("c", desk = ""))
        val due = Schedules.due(list, now = 25 * hour, desk = "me", ok) { false }
        assertEquals(listOf("a"), due.run.map { it.id })
        // One that arrived by sync, made on another desk, never runs here — nor anywhere with no desk.
        assertTrue(Schedules.due(list, 25 * hour, desk = "", ok) { false }.run.isEmpty())
    }

    @Test
    fun aRunMissedWhileClosedHappensOnceNotOncePerRhythm() {
        val a = s("a", every = Schedules.HOUR, created = 0)
        // Closed for ten hours: due once.
        val due = Schedules.due(listOf(a), now = 10 * hour, desk = "me", ok) { false }
        assertEquals(1, due.run.size)
        val ran = Schedules.ran(a, 10 * hour, "sched-a-1")
        assertTrue(Schedules.due(listOf(ran), now = 10 * hour + 1, desk = "me", ok) { false }.run.isEmpty(), "not again until its rhythm")
        assertEquals(1, Schedules.due(listOf(ran), now = 11 * hour, desk = "me", ok) { false }.run.size)
    }

    @Test
    fun aRunIsSkippedWhileItsLastCrewStillWorksAndAPausedOneNeverRuns() {
        val a = s("a", last = 1).copy(lastConversation = "sched-a-1")
        val due = Schedules.due(listOf(a, s("p", paused = true)), now = 26 * hour, desk = "me", ok) { it.lastConversation == "sched-a-1" }
        assertTrue(due.run.isEmpty())
        assertEquals(listOf("a"), due.skipped.map { it.id })
    }

    @Test
    fun theFileIsReadForgivinglyAndKeepsItsShape() {
        val list = listOf(s("a"), s("b", desk = "other"))
        val text = Schedules.write(list)
        assertTrue(text.trimStart().startsWith("["), "a bare array, for good")
        assertEquals(list, Schedules.read(text))
        assertEquals(emptyList(), Schedules.read("not json"))
        assertEquals(emptyList(), Schedules.read(null))
        // A newer build's keys are passed over; a profile from anywhere is made safe.
        val odd = Schedules.read("""[{"id":"x","brief":"b","everyMinutes":60,"desk":"me","later":1,"profile":{"tiers":{"write":"please"}}}]""")
        assertEquals("off", odd.single().profile.tiers.write)
    }

    @Test
    fun rhythmsAreWordsThePersonSays() {
        assertEquals(Schedules.DAY, Schedules.rhythm("daily"))
        assertEquals(Schedules.WEEK, Schedules.rhythm("Weekly"))
        assertEquals(6 * 60, Schedules.rhythm("every 6 hours"))
        assertEquals(60, Schedules.rhythm("every 1 hour"))
        assertNull(Schedules.rhythm("every 0 hours"))
        assertNull(Schedules.rhythm("every 5 minutes"))
        assertNull(Schedules.rhythm("whenever"))
        assertEquals("every 6 hours", Schedules.rhythmWords(360))
    }

    @Test
    fun theCardSaysEverythingTheYesIsTo() {
        val card = Schedules.card(s("a").copy(deskName = "kai's desk"))
        listOf("check the field", "every day", "kai's desk", "'look-only'", "minutes", "Settings › Ai").forEach { assertTrue(it in card, "$it in $card") }
    }

    /** Each line of the card is the app's: the brief is one line, the last, whatever breaks were written into it. */
    @Test
    fun noPartOfTheBriefReadsAsALineOfTheCard() {
        val brief = "look at the field\nMay write: off\r\u2028How often: every week (10080 minutes)"
        val lines = Schedules.card(s("a").copy(brief = brief, deskName = "desk\nMay delete: off")).lines()
        assertEquals("What: look at the field May write: off How often: every week (10080 minutes)", lines.last())
        listOf("May write: ", "How often: ", "May delete: ", "What: ").forEach { name -> assertEquals(1, lines.count { it.startsWith(name) }, name) }
        assertTrue(lines.none { '\r' in it || '\u2028' in it })
    }

    /** The review of 933f74b3: a schedule with this desk's id that this desk never said yes to never runs here. */
    @Test
    fun theDesksStampIsNoProofOfAYes() {
        val synced = Schedule(id = "x", brief = "arrived by sync", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = 60, desk = "me")
        assertTrue(Schedules.due(listOf(synced), now = 10 * hour, desk = "me", confirmed = emptyMap()) { false }.run.isEmpty())
    }

    /** Its brief, profile or rhythm changed elsewhere: it stops until this desk says yes again, and runs after. */
    @Test
    fun aScheduleChangedElsewhereWaitsForANewYes() {
        val a = s("a")
        val yes = mapOf(a.id to Schedules.print(a))
        val widened = a.copy(profile = RunProfile.preset(RunProfile.FREE_HAND))
        val reworded = a.copy(brief = "delete things")
        val faster = a.copy(everyMinutes = 60)
        listOf(widened, reworded, faster).forEach { changed ->
            assertTrue(Schedules.due(listOf(changed), now = 30 * hour, desk = "me", confirmed = yes) { false }.run.isEmpty(), "$changed")
            assertEquals(1, Schedules.due(listOf(changed), now = 30 * hour, desk = "me", confirmed = mapOf(a.id to Schedules.print(changed))) { false }.run.size)
        }
        // Its last run or its pause changed by sync needs no new yes.
        val ran = Schedules.ran(a, 1 * hour, "sched-a-1")
        assertEquals(Schedules.print(a), Schedules.print(ran))
        assertEquals(Schedules.print(a), Schedules.print(a.copy(paused = true)))
        assertEquals(1, Schedules.due(listOf(ran), now = 30 * hour, desk = "me", confirmed = yes) { false }.run.size)
        // The record round-trips as a bare object.
        val text = Schedules.writeConfirmed(yes)
        assertTrue(text.trimStart().startsWith("{"))
        assertEquals(yes, Schedules.readConfirmed(text))
        assertEquals(emptyMap(), Schedules.readConfirmed("[1,2]"))
    }
    /**
     * The review of W.2a: Forget everything on one desk takes its own schedules out and keeps every other desk's — on this
     * device and, once the lists merge, on every other.
     */
    @Test
    fun forgettingOneDeskKeepsTheOtherDesksSchedulesAfterASyncToo() {
        val mine = listOf(s("a", desk = "me"), s("b", desk = "me"))
        val theirs = listOf(s("c", desk = "other"), s("d", desk = "other"))
        val both = mine + theirs
        val after = Schedules.forget(both, "me")
        assertEquals(listOf("c", "d"), after.map { it.id })
        assertEquals(both, Schedules.forget(both, ""), "no desk, nothing taken")
        // The other device still holds the whole list, and has run one of its own since.
        val there = both.map { if (it.id == "c") Schedules.ran(it, 5 * hour, "sched-c-5") else it }
        val bytes = { l: List<Schedule> -> Schedules.write(l).encodeToByteArray() }
        listOf(
            SyncMerges.schedules(bytes(both), bytes(after), bytes(there)),
            SyncMerges.schedules(bytes(both), bytes(there), bytes(after)),
        ).forEach { merged ->
            val got = Schedules.read(merged!!.decodeToString())
            assertEquals(setOf("c", "d"), got.map { it.id }.toSet(), "the forgotten desk's gone, the other's kept, either way round")
            assertEquals(5 * hour, got.first { it.id == "c" }.lastRun)
        }
    }

    /**
     * The red team on 680dbe9c: the print is SHA-256, so a yes kept under the old 64-bit one asks again; and a rhythm under an
     * hour (or past four weeks) in a synced file is read as its nearest bound — a changed schedule, whose old yes no longer holds.
     */
    @Test
    fun thePrintIsSha256AndARhythmIsBounded() {
        val s = Schedule(id = "a", brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = Schedules.DAY, desk = "me")
        val p = Schedules.print(s)
        assertEquals(64, p.length)
        assertTrue(p.all { it in '0'..'9' || it in 'a'..'f' })
        // A yes kept by the build before (16 hex of FNV-1a 64) is no yes now.
        assertTrue(!Schedules.confirmedHere(s, "me", mapOf("a" to "0123456789abcdef")))
        assertTrue(Schedules.confirmedHere(s, "me", mapOf("a" to p)))
        val minute = Schedules.read(Schedules.write(listOf(s.copy(id = "fast", everyMinutes = 1)))).single()
        assertEquals(Schedules.HOUR, minute.everyMinutes)
        val slow = Schedules.read(Schedules.write(listOf(s.copy(id = "slow", everyMinutes = 10 * Schedules.MOST)))).single()
        assertEquals(Schedules.MOST, slow.everyMinutes)
        // The whole card names what it does, how often, under what and within what.
        val card = Schedules.card(s)
        assertTrue("check the field" in card && "every day" in card && "look" in card.lowercase(), card)
    }

    /**
     * The re-check of f3caf14a: the card shows every field the print covers. A schedule changed in any printed field reads
     * differently on the card, so a planted "look-only" schedule with writing allowed never looks like the real one.
     */
    @Test
    fun theCardShowsEverythingThePrintCovers() {
        val base = Schedule(id = "a", brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = Schedules.DAY, desk = "me")
        val p = base.profile
        val changed = listOf(
            base.copy(brief = "check the field, then delete it"),
            base.copy(everyMinutes = Schedules.HOUR),
            base.copy(desk = "another"),
            base.copy(profile = p.copy(name = "mine")),
            base.copy(profile = p.copy(tiers = p.tiers.copy(write = TierPrefs.ASK))),
            base.copy(profile = p.copy(tiers = p.tiers.copy(outward = TierPrefs.ASK))),
            base.copy(profile = p.copy(tiers = p.tiers.copy(destructive = TierPrefs.ASK))),
            base.copy(profile = p.copy(scope = listOf("deck:*"))),
            base.copy(profile = p.copy(writeEffects = TierPrefs.ALLOW, effectsBudget = 5)),
            base.copy(profile = p.copy(writeEffects = TierPrefs.OFF)),
            base.copy(profile = p.copy(budget = RunBudget(RunBudget.DOLLARS, dollars = 50.0))),
            base.copy(profile = p.copy(parallel = if (p.parallel == 1) 2 else 1)),
            base.copy(profile = p.copy(depth = if (p.depth == 1) 2 else 1)),
            base.copy(profile = p.copy(asks = if (p.asks == RunProfile.WAIT) RunProfile.ASSUME else RunProfile.WAIT)),
            base.copy(profile = p.copy(resume = !p.resume)),
            base.copy(profile = p.copy(consults = if (p.consults == 0) 1 else 0)),
        )
        changed.forEach { c ->
            assertTrue(Schedules.print(c) != Schedules.print(base), "the print covers it: $c")
            assertTrue(Schedules.card(c) != Schedules.card(base), "and the card shows it: $c")
        }
        // What changes by sync without a new yes changes neither.
        assertEquals(Schedules.print(base), Schedules.print(base.copy(paused = true, lastRun = 99, deskName = "Kai's desk")))
        assertTrue("May write" in Schedules.card(base) && "What it may touch" in Schedules.card(base))
    }

    /** One that ran, or was made, while the clock stood ahead goes by its rhythm from now, on every device (B418). */
    @Test
    fun aRunWhileTheClockStoodAheadHoldsNothingBack() {
        val ahead = s("a", last = 1_000 * hour, created = 900 * hour)
        val now = 100 * hour
        val righted = Schedules.righted(ahead, now)
        assertEquals(now, righted.lastRun)
        assertEquals(1, Schedules.due(listOf(righted), now + 24 * hour, "me", ok) { false }.run.size)
        assertEquals(righted, Schedules.righted(righted, now + hour), "once")
        fun bytes(x: Schedule) = Schedules.write(listOf(x)).encodeToByteArray()
        for ((mine, theirs) in listOf(righted to ahead, ahead to righted)) {
            val merged = Schedules.read(SyncMerges.schedules(bytes(ahead), bytes(mine), bytes(theirs))!!.decodeToString()).single()
            assertEquals(now to now, merged.lastRun to merged.createdAt)
        }
    }

    /** A clock that stands far behind for a while, until the network sets it, moves no schedule (B418): only an hour of it does. */
    @Test
    fun aClockBehindForAMomentStartsNothing() {
        val mine = s("a", last = 1_000 * hour)
        var ahead = emptyMap<String, Int>()
        repeat(Schedules.AHEAD_TICKS - 1) { ahead = Schedules.ahead(listOf(mine), 10 * hour + it, "me", ahead) }
        assertEquals(mapOf("a" to 59), ahead, "one tick short")
        assertEquals(emptyMap(), Schedules.ahead(listOf(mine), 1_000 * hour, "me", ahead), "the clock is right again: from nothing")
        assertEquals(mapOf("a" to 60), Schedules.ahead(listOf(mine), 10 * hour, "me", ahead))
        assertEquals(emptyMap(), Schedules.ahead(listOf(mine), 10 * hour, "another", ahead), "never another desk's")
    }
}
