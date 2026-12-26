package com.kaiharimoto.mastertool.core.duel.lounge

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.test.fail

class LoungeRulesTest {

    private fun Lounge.then(ask: LoungeAsk): Lounge = when (val r = LoungeRules.apply(this, ask)) {
        is LoungeResult.Ok -> r.lounge
        is LoungeResult.No -> fail("refused: ${r.why} ($ask)")
    }

    private fun Lounge.refuses(ask: LoungeAsk): String = when (val r = LoungeRules.apply(this, ask)) {
        is LoungeResult.Ok -> fail("allowed: $ask")
        is LoungeResult.No -> r.why
    }

    /** kai, Ash and Mira, in a room Ash made. */
    private fun three(): Lounge = Lounge()
        .then(LoungeAsk.Join("kai", "kai", host = true))
        .then(LoungeAsk.Join("ash", "Ash"))
        .then(LoungeAsk.Join("mira", "Mira"))
        .then(LoungeAsk.Create("ash", "r1", "Locals"))
        .then(LoungeAsk.Enter("kai", "r1"))
        .then(LoungeAsk.Enter("mira", "r1"))

    /** A name is one plain line, and never one that shows nothing or is the table's own; a guest kept under such a one still comes in. */
    @Test
    fun aNameIsWhatIsSeenOfIt() {
        assertEquals("One Two", LoungeWords.plain(" \u202eOne\n\u200b\u0007 Two\u3164 "))
        for (none in listOf("", "\u3164", "\u200d", " \u2060\ufe0f")) assertEquals("", LoungeWords.plain(none))
        assertEquals("\ud83d\ude00\u200d\ud83d\ude00", LoungeWords.plain("\ud83d\ude00\u200d\ud83d\ude00"))
        val l = Lounge()
        assertTrue("table's own" in l.refuses(LoungeAsk.Join("a", "the TABLE")))
        assertTrue("nickname" in l.refuses(LoungeAsk.Join("a", "\u3164")))
        assertEquals("The table 2", LoungeRules.again(l, "a", "The table"))
        assertEquals("The table 3", LoungeRules.again(l.then(LoungeAsk.Join("b", "the table 2")), "a", "The table"))
        assertEquals("Guest 2", LoungeRules.again(l, "a", "\u3164"))
        assertEquals("Ash", LoungeRules.again(l, "a", "Ash"))
    }

    @Test
    fun nicknamesAreShortPlainAndOneEach() {
        assertEquals("Ash K", LoungeRules.nick("  Ash   K "))
        assertNull(LoungeRules.nick(""))
        assertNull(LoungeRules.nick("a".repeat(21)))
        assertNull(LoungeRules.nick("<script>"))
        val l = Lounge().then(LoungeAsk.Join("a", "Ash"))
        assertTrue("already" in l.refuses(LoungeAsk.Join("b", "ash")))
        // The same member coming back keeps the name.
        assertEquals("Ash", l.then(LoungeAsk.Join("a", "Ash")).member("a")?.nick)
    }

    @Test
    fun aRoomIsMadeEnteredAndClosedByItsMakerOrKai() {
        val l = three()
        assertEquals("r1", l.member("ash")?.room)
        assertTrue("maker" in l.refuses(LoungeAsk.Close("mira", "r1")))
        val closed = l.then(LoungeAsk.Close("kai", "r1"))
        assertTrue(closed.rooms.isEmpty())
        assertTrue(closed.members.all { it.room == null })
    }

    @Test
    fun twoSitAndAThirdWatches() {
        val l = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0))
        val r = l.room("r1")!!
        assertEquals("ash", r.seats[0].member)
        assertEquals("mira", r.seats[1].member)
        assertTrue("sits there" in l.refuses(LoungeAsk.Sit("kai", 0, 0)))
        // Moving to the other seat before the duel is just sitting there.
        val moved = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("ash", 1, 0))
        assertEquals(listOf(null, "ash"), moved.room("r1")!!.seats.map { it.member })
    }

    @Test
    fun theDuelBeginsWhenBothAreReady() {
        var l = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0))
        assertFalse(l.room("r1")!!.canStart)
        l = l.then(LoungeAsk.Ready("ash", "d1", "Labrynth")).then(LoungeAsk.Ready("mira", "d2", "Snake-Eye"))
        assertTrue(l.room("r1")!!.canStart)
        l = l.then(LoungeAsk.Playing("r1", true))
        assertFalse(l.room("r1")!!.canStart)
        assertTrue("dealt" in l.refuses(LoungeAsk.Ready("ash", "d3", "Other")))
        // Walking across the table mid-duel is a swap, never a sit.
        l = l.then(LoungeAsk.Stand("mira"))
        assertTrue("swap" in l.refuses(LoungeAsk.Sit("ash", 1, 0)))
        // The duel over, both are asked to choose again.
        l = l.then(LoungeAsk.Playing("r1", false))
        assertTrue(l.room("r1")!!.seats.none { it.ready })
    }

    @Test
    fun aSwapIsAskedAndAnswered() {
        var l = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true))
        l = l.then(LoungeAsk.AskSwap("ash"))
        assertEquals("ash", l.room("r1")!!.swapAsk)
        assertTrue("other player answers" in l.refuses(LoungeAsk.AnswerSwap("ash", true)))
        val no = l.then(LoungeAsk.AnswerSwap("mira", false))
        assertEquals(listOf("ash", "mira"), no.room("r1")!!.seats.map { it.member })
        val yes = l.then(LoungeAsk.AnswerSwap("mira", true))
        assertEquals(listOf("mira", "ash"), yes.room("r1")!!.seats.map { it.member })
        assertNull(yes.room("r1")!!.swapAsk)
    }

    /** kai, 2026-12-24: who leaves a duel and has watched it since with both hands in view does not sit down in it; nor does any other watcher. */
    @Test
    fun whoSawBothHandsOfADuelTakesNoSeatInIt() {
        val on = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true))
        assertTrue("cannot be undone" in on.room("r1")!!.leaving("mira")!!)
        assertNull(on.room("r1")!!.leaving("kai"))
        // Standing up in the room is watching at once; from the lobby, once they are back in it.
        val stood = on.then(LoungeAsk.Stand("mira"))
        assertEquals(Room.SEEN, stood.refuses(LoungeAsk.Sit("mira", 1, 0)))
        val lobby = on.then(LoungeAsk.Enter("mira", null))
        assertFalse(lobby.room("r1")!!.barred("mira"))
        assertEquals(Room.SEEN, lobby.then(LoungeAsk.Enter("mira", "r1")).refuses(LoungeAsk.Sit("mira", 1, 0)))
        // Whoever watched from the start alike; and by no way round: another room, the other seat, Ai sat down in their place.
        assertEquals(Room.SEEN, stood.refuses(LoungeAsk.Sit("kai", 1, 0)))
        val round = on.then(LoungeAsk.SetRoom("kai", "r1", ai = true)).then(LoungeAsk.Enter("kai", null)).then(LoungeAsk.Create("kai", "r2", "Elsewhere"))
            .then(LoungeAsk.Enter("mira", "r2")).then(LoungeAsk.Enter("mira", "r1")).then(LoungeAsk.Stand("ash"))
        listOf(0, 1).forEach { seat ->
            assertEquals(Room.SEEN, round.refuses(LoungeAsk.Sit("mira", seat, 0)))
            assertEquals(Room.SEEN, round.then(LoungeAsk.Enter("mira", null)).refuses(LoungeAsk.Sit("mira", seat, 0, "r1")))
            assertTrue("before it starts" in round.refuses(LoungeAsk.SeatAi("mira", seat, true, "d1")))
        }
        // Not for having gone out of the Lounge and come back as themselves.
        val again = stood.then(LoungeAsk.Leave("mira")).then(LoungeAsk.Join("mira", "Mira")).then(LoungeAsk.Enter("mira", "r1"))
        assertEquals(Room.SEEN, again.refuses(LoungeAsk.Sit("mira", 1, 0)))
        // It ends with the duel.
        assertEquals("mira", stood.then(LoungeAsk.Playing("r1", false)).then(LoungeAsk.Sit("mira", 1, 0)).room("r1")!!.seats[1].member)
    }

    /**
     * Cut off for longer than the seat is held, they have lost it and seen nothing: back in the lobby, they may take it again
     * while it is empty, unless they go in to watch. Back within it, the seat is theirs.
     */
    @Test
    fun aPlayerCutOffPastTheirTimeIsInTheLobby() {
        val cut = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true)).then(LoungeAsk.Drop("mira", 1_000))
        val inTime = cut.then(LoungeAsk.Tick(LoungeRules.HOLD_MS)).then(LoungeAsk.Join("mira", "Mira"))
        assertEquals("mira", inTime.room("r1")!!.seats[1].member)
        assertFalse(inTime.room("r1")!!.barred("mira"))
        val late = cut.then(LoungeAsk.Tick(1_000 + LoungeRules.HOLD_MS)).then(LoungeAsk.Join("mira", "Mira"))
        assertNull(late.member("mira")!!.room)
        assertEquals(1, late.room("r1")!!.open("mira"))
        assertEquals("mira", late.then(LoungeAsk.Sit("mira", 1, 0, "r1")).room("r1")!!.seats[1].member)
        assertEquals(Room.SEEN, late.then(LoungeAsk.Enter("mira", "r1")).refuses(LoungeAsk.Sit("mira", 1, 0)))
        // The same for one who left by their own press.
        val left = cut.then(LoungeAsk.Join("mira", "Mira")).then(LoungeAsk.Enter("mira", null))
        assertEquals("mira", left.then(LoungeAsk.Sit("mira", 1, 0, "r1")).room("r1")!!.seats[1].member)
        assertEquals(Room.SEEN, left.then(LoungeAsk.Enter("mira", "r1")).refuses(LoungeAsk.Sit("mira", 1, 0)))
        // Where watchers see only what is face-up, they are where they were.
        val open = three().then(LoungeAsk.SetRoom("kai", "r1", publicOnly = true)).then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0))
            .then(LoungeAsk.Playing("r1", true)).then(LoungeAsk.Drop("mira", 1_000)).then(LoungeAsk.Tick(1_000 + LoungeRules.HOLD_MS))
        assertEquals("r1", open.member("mira")!!.room)
    }

    /** A newcomer takes the empty seat from the lobby, in and down at once: going in to watch would be seeing both hands. */
    @Test
    fun aNewcomerSitsDownFromTheLobby() {
        val on = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true)).then(LoungeAsk.Join("rin", "Rin"))
        assertNull(on.room("r1")!!.open("rin"))
        val empty = on.then(LoungeAsk.Enter("mira", null))
        assertEquals(1, empty.room("r1")!!.open("rin"))
        assertNull(empty.room("r1")!!.open("kai"))
        val sat = empty.then(LoungeAsk.Sit("rin", 1, 0, "r1"))
        assertEquals("rin", sat.room("r1")!!.seats[1].member)
        assertEquals("r1", sat.member("rin")!!.room)
        // Refused, they stay where they were and have seen nothing.
        val refused = sat.then(LoungeAsk.Join("lee", "Lee"))
        assertTrue("sits there" in refused.refuses(LoungeAsk.Sit("lee", 1, 0, "r1")))
        assertFalse(refused.room("r1")!!.barred("lee"))
    }

    /** The table says whose line dropped and who got up, to everybody but them. */
    @Test
    fun aPlayerWhoIsNotAtTheirSeatIsAbsent() {
        val on = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true))
        assertNull(on.room("r1")!!.absent("mira"))
        val gone = on.then(LoungeAsk.Drop("ash", 5)).room("r1")!!
        assertEquals(listOf(0 to Room.AWAY, 0 to Room.AWAY, null), listOf("mira", "kai", "ash").map(gone::absent))
        assertEquals(1 to Room.LEFT, on.then(LoungeAsk.Enter("mira", null)).room("r1")!!.absent("ash"))
        assertNull(on.then(LoungeAsk.Enter("mira", null)).then(LoungeAsk.Playing("r1", false)).room("r1")!!.absent("ash"))
    }

    @Test
    fun whereWatchersSeeOnlyWhatIsFaceUpAnybodySitsDown() {
        val faceUp = three().then(LoungeAsk.SetRoom("kai", "r1", publicOnly = true)).then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true))
        assertFalse("undone" in faceUp.room("r1")!!.leaving("mira")!!)
        val stood = faceUp.then(LoungeAsk.Stand("mira"))
        listOf("mira", "kai").forEach { assertEquals(it, stood.then(LoungeAsk.Sit(it, 1, 0)).room("r1")!!.seats[1].member) }
        // The room opened to both hands while they watch: now they have seen them.
        val opened = stood.then(LoungeAsk.SetRoom("kai", "r1", publicOnly = false))
        listOf("mira", "kai").forEach { assertEquals(Room.SEEN, opened.refuses(LoungeAsk.Sit(it, 1, 0))) }
    }

    @Test
    fun aDroppedPlayersSeatWaitsThenIsAnyonesWithItsHand() {
        // Where watchers see only what is face-up: whoever has seen both hands takes no seat.
        var l = three().then(LoungeAsk.SetRoom("kai", "r1", publicOnly = true)).then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Sit("mira", 1, 0)).then(LoungeAsk.Playing("r1", true))
        l = l.then(LoungeAsk.Drop("mira", now = 1_000))
        assertEquals(false, l.member("mira")?.online)
        assertTrue("waits for Mira" in l.refuses(LoungeAsk.Sit("kai", 1, 2_000)))
        // Back in time: the seat is theirs, held no longer.
        val back = l.then(LoungeAsk.Join("mira", "Mira"))
        assertNull(back.room("r1")!!.seats[1].heldUntil)
        assertEquals("mira", back.room("r1")!!.seats[1].member)
        // Not back: the hold runs out and kai takes the seat — and the duel's hand with it.
        val late = 1_000 + LoungeRules.HOLD_MS
        assertEquals("kai", l.then(LoungeAsk.Sit("kai", 1, late)).room("r1")!!.seats[1].member)
        assertTrue(l.then(LoungeAsk.Tick(late)).room("r1")!!.seats[1].empty)
    }

    @Test
    fun outOfADuelADropFreesTheSeatAtOnce() {
        val l = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Drop("ash", 5))
        assertTrue(l.room("r1")!!.seats[0].empty)
    }

    @Test
    fun aiSitsOnlyWhereKaiAllowsIt() {
        var l = three()
        assertTrue("kai turns it on" in l.refuses(LoungeAsk.SeatAi("ash", 1, true)))
        assertTrue("Only kai" in l.refuses(LoungeAsk.SetRoom("ash", "r1", ai = true)))
        l = l.then(LoungeAsk.SetRoom("kai", "r1", ai = true))
        assertTrue("deck" in l.refuses(LoungeAsk.SeatAi("ash", 1, true)))
        l = l.then(LoungeAsk.SeatAi("ash", 1, true, deck = "d1", deckName = "Ash's Labrynth"))
        assertEquals("ash", l.room("r1")!!.seats[1].aiDeckOf)
        assertTrue(l.room("r1")!!.seats[1].ai)
        assertTrue("Ai sits there" in l.refuses(LoungeAsk.Sit("mira", 1, 0)))
        // Ai is always ready: one person ready is enough.
        l = l.then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Ready("ash", "d1", "Labrynth"))
        assertTrue(l.room("r1")!!.canStart)
        // Turned off, Ai stands up.
        assertTrue(l.then(LoungeAsk.SetRoom("kai", "r1", ai = false)).room("r1")!!.seats[1].empty)
    }

    @Test
    fun walkingOutGivesUpTheSeat() {
        val l = three().then(LoungeAsk.Sit("ash", 0, 0)).then(LoungeAsk.Enter("ash", null))
        assertNull(l.member("ash")?.room)
        assertTrue(l.room("r1")!!.seats[0].empty)
    }

    @Test
    fun onlyKaiSendsPeopleAway() {
        val l = three().then(LoungeAsk.Sit("mira", 0, 0))
        assertTrue("Only kai" in l.refuses(LoungeAsk.Kick("ash", "mira")))
        val gone = l.then(LoungeAsk.Kick("kai", "mira"))
        assertNull(gone.member("mira"))
        assertTrue(gone.room("r1")!!.seats[0].empty)
    }

    @Test
    fun theLoungeHasLimits() {
        var l = Lounge().then(LoungeAsk.Join("k", "kai", host = true))
        repeat(LoungeRules.MAX_ROOMS) { l = l.then(LoungeAsk.Create("k", "r$it", "Room $it")) }
        assertTrue("close one" in l.refuses(LoungeAsk.Create("k", "rx", "One more")))
        var m = Lounge()
        repeat(LoungeRules.MAX_MEMBERS) { m = m.then(LoungeAsk.Join("m$it", "Member $it")) }
        assertNotNull(m.refuses(LoungeAsk.Join("late", "Late")))
    }
}
