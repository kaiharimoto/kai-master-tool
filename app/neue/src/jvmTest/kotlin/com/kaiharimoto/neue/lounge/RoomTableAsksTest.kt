package com.kaiharimoto.neue.lounge

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.width
import kotlin.test.assertTrue
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.Opening
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Proposal
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.Lounge
import com.kaiharimoto.mastertool.core.duel.lounge.MatchScore
import com.kaiharimoto.mastertool.core.duel.lounge.Member
import com.kaiharimoto.mastertool.core.duel.lounge.Room
import com.kaiharimoto.mastertool.core.duel.lounge.Seat
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.net.Asked
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.MemoryDuelStore
import com.kaiharimoto.neue.duel.TableAi
import com.kaiharimoto.neue.duel.TableHost
import com.kaiharimoto.neue.duel.TableVoice
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull

/** A friend in a browser is asked what the table waits on them for, as anyone is (B216); a watcher is asked nothing. */
@OptIn(ExperimentalTestApi::class)
class RoomTableAsksTest {
    /** What the browser's page gives the table (`GuestHost`): the duel and the cards, and nothing of the app's own. */
    private class Browser(override val duelPrefs: DuelPrefs = DuelPrefs()) : TableHost {
        override val duel = Duels(MemoryDuelStore())
        override val cards = CardIndex.EMPTY
        override val foil = "off"
        override fun updateDuelPrefs(change: (DuelPrefs) -> DuelPrefs) = Unit
        override fun note(text: String) = Unit
        override fun menu(spec: MenuSpec) = Unit
        override val keysHere = true
        override val ai: TableAi? = null
        override val voice: TableVoice? = null
        override val cardExtra: (@Composable (Card) -> Unit)? = null
    }

    private val catalog = DuelCatalog { DuelCardInfo("Made-up $it", CardKind.MONSTER) }
    private val table = RoomTable.start(
        DuelHeader("d", 1, listOf(SeatSetup("Ash", List(40) { 900000001 }), SeatSetup("Mira", List(40) { 900000002 }))), 0L,
    )
    private val sent = ArrayList<LoungeWire>()

    /** The room's table drawn for [seat] (null watching), once it has been told [what]. */
    private fun ComposeUiTest.shows(
        seat: Int?, form: FormFactor, wide: Dp = 412.dp, letters: Float = 1f, gone: String? = null, of: RoomTable = table, prefs: DuelPrefs = DuelPrefs(),
        what: Wire.Update.() -> Wire.Update,
    ): Browser {
        val browser = Browser(prefs)
        val net = LoungeTableNet(browser.duel, seat, { sent += it }) { gone }
        net.peer = "Locals"
        browser.duel.network = net
        val viewer = if (seat == null) Viewer.Watcher(publicOnly = false) else Viewer.Seat(seat)
        net.hear(of.update(viewer, 0, catalog).what())
        val (w, h) = if (form.isPhone) wide to 800.dp else 1280.dp to 752.dp
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalPhone provides form.isPhone, LocalTouchFirst provides form.isPhone, LocalDensity provides Density(1f, letters)) {
                    Box(Modifier.requiredSize(w, h)) { RoomTableArea(browser, browser.duel, browser.duel.shown!!, form) }
                }
            }
        }
        return browser
    }

    private fun ComposeUiTest.count(words: String) = onAllNodesWithText(words, substring = true).fetchSemanticsNodes().size

    @Test
    fun aTakeBackIsAskedAndAllowed() = listOf(FormFactor.DESK, FormFactor.PHONE).forEach { form ->
        sent.clear()
        runComposeUiTest {
            shows(1, form) { copy(takeBackFrom = 0) }
            onNodeWithText("Ash asks to take back their last move").assertExists()
            onNodeWithText("Allow").performClick()
            waitForIdle()
            assertEquals(listOf<LoungeWire>(LoungeWire.Table(Wire.TakeBack(ask = false, yes = true))), sent.toList(), "$form")
            assertEquals(0, count("asks to take back"), "answered, it is asked no more")
        }
    }

    /** The other player's line dropped is said at the table, and in place of waiting for an answer that cannot come. */
    @Test
    fun aPlayerWhoIsAwayIsSaidToBe() = listOf(FormFactor.DESK, FormFactor.PHONE).forEach { form ->
        for (waits in listOf(null, 0)) runComposeUiTest {
            shows(1, form, gone = "Ash ${Room.AWAY}") { copy(waitingFor = waits) }
            onNodeWithText("Ash is away: the seat waits for them").assertIsDisplayed()
            assertEquals(0, count("Waiting for"))
            assertEquals(if (waits == null) 0 else 1, count("Go on anyway"))
        }
    }

    /** Nothing is lost by leaving a duel that is over, so nothing is asked, and nobody is said to be away from it. */
    @Test
    fun aDuelThatIsOverIsLeftWithoutAQuestion() {
        val duels = Browser().duel
        val client = LoungeClient(duels, { sent += it }) { duels.network }
        client.hear(LoungeWire.Welcome("mira", "t"))
        val seats = listOf(Seat("ash", heldUntil = 9L), Seat("mira"))
        client.hear(LoungeWire.State(Lounge(
            members = listOf(Member("ash", "Ash", room = "r"), Member("mira", "Mira", room = "r")),
            rooms = listOf(Room("r", "Locals", seats, playing = true)),
        )))
        client.hear(LoungeWire.Seated("r", 1))
        val on = table.update(Viewer.Seat(1), 0, catalog)
        client.hear(LoungeWire.Table(on))
        assertTrue(client.asksFirst != null)
        assertEquals("Ash is away: the seat waits for them", client.tableNet?.absent)
        // Lee sat down where Ash had left, and it is Lee's line that dropped.
        val room = client.lounge.rooms.single()
        client.hear(LoungeWire.State(client.lounge.copy(
            members = client.lounge.members + Member("lee", "Lee", room = "r"),
            rooms = listOf(room.copy(seats = listOf(Seat("lee", heldUntil = 9L), Seat("mira")))),
        )))
        assertEquals("Lee is away: the seat waits for them", client.tableNet?.absent)
        // An empty seat has no name: the table's is of whoever it was dealt to, who may have changed seats since.
        client.hear(LoungeWire.State(client.lounge.copy(rooms = listOf(room.copy(seats = listOf(Seat("mira"), Seat()))))))
        assertEquals("The other player has left: the seat is free", client.tableNet?.absent)
        // One game of a match over is not the match: leaving still loses it.
        client.hear(LoungeWire.Table(on.copy(view = on.view.copy(conceded = 1))))
        client.hear(LoungeWire.State(client.lounge.copy(rooms = listOf(room.copy(match = MatchScore(bestOf = 3))))))
        assertTrue(client.asksFirst != null)
        client.hear(LoungeWire.State(client.lounge.copy(rooms = listOf(room))))
        assertEquals(null to null, client.asksFirst to client.tableNet?.absent)
    }

    /** B1289: the room is told how much waits as one sits down, the usual too, once, and again on another line. */
    @Test
    fun theRoomIsToldHowMuchWaitsAsOneSitsDown() {
        val told = { sent.map { ((it as LoungeWire.Table).wire as Wire.SetWindows).windows } }
        sent.clear()
        val net = LoungeTableNet(Browser().duel, 1, { sent += it })
        repeat(2) { net.myWindows = Windows.ACTIVATIONS }
        assertEquals(listOf(Windows.ACTIVATIONS), told())
        repeat(2) { net.myWindows = Windows.OFF }
        assertEquals(listOf(Windows.ACTIVATIONS, Windows.OFF), told())
        net.again()
        assertEquals(Windows.OFF, told().last())
        assertEquals(3, sent.size)
        sent.clear()
        LoungeTableNet(Browser().duel, null, { sent += it }).myWindows = Windows.OFF
        assertEquals(emptyList<LoungeWire>(), sent.toList(), "a watcher is asked nothing")
    }

    /** B1291: refused where no duel is on, a Deck laid open was never told of in the next duel, and a line that waited was made there. */
    @Test
    fun aDeckAskedForBetweenTwoDuelsIsAskedForAgainInTheNext() {
        sent.clear()
        val duels = Browser().duel
        val names = DuelCatalog { DuelCardInfo("Rival Card", CardKind.MONSTER) }
        duels.catalog = names
        val net = LoungeTableNet(duels, 1, { sent += it })
        duels.network = net
        val on = table.copy(game = table.game.copy(state = table.game.state.copy(opening = null)))
        net.hear(on.update(Viewer.Seat(1), 0, names))
        assertTrue(duels.runLine("add rival card").ok)
        net.hear(Wire.Refused(0, "No duel is on"))
        assertFalse(duels.lineAsks, "the line is let go")
        duels.openPile(1, PileKind.DECK)
        net.hear(Wire.Refused(0, "No duel is on"))
        sent.clear()
        net.hear(on.update(Viewer.Seat(1), 0, names))
        assertEquals(listOf<LoungeWire>(LoungeWire.Table(Wire.Look(true))), sent.toList(), "asked again, once")
        net.hear(on.update(Viewer.Seat(1), 0, names))
        assertEquals(1, sent.size)
        net.hear(on.update(Viewer.Seat(1), 0, names, open = true))
        assertTrue(duels.network.deckTold)
        assertEquals(1, sent.size, "and the line is made in no duel")
    }

    /** B1279: a line that waited in one room to be told what is in a Deck was made in the next, once that one told. */
    @Test
    fun aLineThatWaitedInARoomIsMadeInNoOther() {
        sent.clear()
        val duels = Browser().duel
        val names = DuelCatalog { DuelCardInfo("Rival Card", CardKind.MONSTER) }
        duels.catalog = names
        val client = LoungeClient(duels, { sent += it }) { duels.network }
        client.hear(LoungeWire.Welcome("mira", "t"))
        val on = table.copy(game = table.game.copy(state = table.game.state.copy(opening = null)))
        client.hear(LoungeWire.Seated("r", 1))
        client.hear(LoungeWire.Table(on.update(Viewer.Seat(1), 0, names)))
        assertTrue(duels.runLine("add rival card").ok)
        assertTrue(LoungeWire.Table(Wire.Look(true)) in sent, "it waits")
        client.hear(LoungeWire.Seated("s", 1))
        assertFalse(duels.lineAsks)
        client.hear(LoungeWire.Table(on.update(Viewer.Seat(1), 0, names)))
        duels.openPile(1, PileKind.DECK)
        client.hear(LoungeWire.Table(on.update(Viewer.Seat(1), 0, names, open = true)))
        assertTrue(duels.network.deckTold)
        assertEquals(emptyList(), sent.filterIsInstance<LoungeWire.Table>().map { it.wire }.filterIsInstance<Wire.Intent>())
    }

    /** The last answers had no width on a phone, with its letters large or a name longer than a word (B960). */
    @Test
    fun everyAnswerIsWholeOnAPhone() {
        for ((words, what) in listOf<Pair<List<String>, Wire.Update.() -> Wire.Update>>(
            listOf("No", "Allow") to { copy(takeBackFrom = 0) },
            listOf("Respond", "Pass") to { copy(waitingFor = 1) },
            listOf("Go on anyway") to { copy(waitingFor = 0) },
        )) for (letters in listOf(1f, 1.3f)) for (wide in listOf(360.dp, 412.dp)) runComposeUiTest {
            shows(1, FormFactor.PHONE, wide, letters, what = what)
            for (word in words) {
                val at = onNodeWithText(word).assertIsDisplayed().getUnclippedBoundsInRoot()
                assertTrue(at.width > (word.length * 5).dp && at.right <= wide, "$word at $wide, letters $letters: $at")
            }
        }
    }

    /** A duel is left by a second press, and a question nobody answered goes with the duel it was about. */
    @Test
    fun leavingADuelAsksFirstAndIsNotAskedOfTheNext() {
        sent.clear()
        var asks: String? = "Leave?"
        val net = LoungeTableNet(Browser().duel, 1, { sent += it }, { asks })
        net.leave()
        assertEquals("Leave?", net.leaving)
        net.answerLeaving(false)
        assertEquals(null, net.leaving)
        assertEquals(emptyList<LoungeWire>(), sent.toList())
        net.leave()
        asks = null
        net.roomChanged()
        asks = "Leave?"
        net.roomChanged()
        assertEquals(null, net.leaving)
        net.leave()
        net.answerLeaving(true)
        assertEquals(listOf<LoungeWire>(LoungeWire.Enter(null)), sent.toList())
    }

    @Test
    fun aMoveThatWaitsIsRespondedToOrPassed() = listOf(FormFactor.DESK, FormFactor.PHONE).forEach { form ->
        sent.clear()
        runComposeUiTest {
            shows(1, form) { copy(waitingFor = 1) }
            onNodeWithText("Ash waits: respond, or pass").assertExists()
            onNodeWithText("Pass").performClick()
            waitForIdle()
            val said = sent.filterIsInstance<LoungeWire.Table>().map { it.wire }.filterIsInstance<Wire.Intent>().single()
            assertEquals(listOf<DuelAction>(DuelAction.Answer(1, false)), said.actions, "$form")
        }
    }

    @Test
    fun nothingIsAskedOfWhoeverWatchesOrAskedThemselves() {
        for (what in listOf<Wire.Update.() -> Wire.Update>({ copy(takeBackFrom = 1) }, { copy(waitingFor = 0) })) {
            runComposeUiTest {
                shows(null, FormFactor.DESK, what = what)
                assertEquals(0, count("asks to take back") + count("waits: respond") + count("Respond"))
            }
        }
        runComposeUiTest {
            shows(1, FormFactor.DESK) { copy(takeBackFrom = 1) }
            assertEquals(0, count("asks to take back"))
        }
    }

    /** B1145: the dice, the phases, the life points and a card's moves are the players'; whoever watches still reads the cards. */
    @Test
    fun aWatcherIsOfferedNothingOfThePlayers() = listOf(FormFactor.DESK, FormFactor.PHONE).forEach { form ->
        val before = table.copy(game = table.game.copy(state = table.game.state.copy(opening = Opening())))
        for ((seat, there) in listOf(1 to 1, null to 0)) runComposeUiTest {
            shows(seat, form, of = before) { this }
            assertEquals(there, count("Drag to throw"), "$form, $seat")
            assertEquals(there, count("Throw with a"), "$form, $seat")
        }
        for (seat in listOf(1, null)) runComposeUiTest {
            val h = shows(seat, form) { this }
            h.duel.inspected = h.duel.shown!!.state.seats[1].hand[0]
            h.duel.verbStrip = true
            waitForIdle()
            val plays = seat != null
            assertEquals(if (plays) 1 else 0, count("Point at it"), "$form, $seat")
            assertEquals(if (form.isPhone) 1 else 0, count("Read it"), "$form, $seat")
            // What one player asks the other is theirs to answer, though the table is drawn from that seat.
            val asked = h.duel.network.remote!!.let { g -> g.copy(state = g.state.copy(active = 0, proposal = Proposal(1, end = true))) }
            h.duel.network.remote = asked
            waitForIdle()
            assertEquals(1, count("Waiting for Ash to answer: end the turn"), "$form, $seat")
            assertEquals(0, count("Go on") + count("Not yet"), "$form, $seat")
            val end = onAllNodes(hasText("End turn") and hasClickAction()).fetchSemanticsNodes().size
            assertEquals(if (plays) 1 else 0, end, "$form, $seat")
        }
    }

    /** B1148: the words that say who won lay over the first of a card's moves, on a phone the only way to read it. */
    @Test
    fun aCardIsReadOnAPhoneOnceTheDuelIsOver() = runComposeUiTest {
        val over = table.copy(game = table.game.copy(state = table.game.state.copy(conceded = 0)))
        val h = shows(1, FormFactor.PHONE, of = over) { this }
        assertEquals(1, count("wins the duel"))
        h.duel.inspected = h.duel.shown!!.state.seats[1].hand[0]
        h.duel.verbStrip = true
        waitForIdle()
        assertEquals(0, count("wins the duel"))
        onNodeWithText("Read it").performClick()
        waitForIdle()
        assertEquals("card", h.duel.drawer)
        assertEquals(1, count("wins the duel"), "it is said again")
    }

    /** A move made into a line that died as a phone slept was refused as on its way ever after, and nothing said that it was lost. */
    @Test
    fun aMoveLostWithTheLineIsSaidToBeAndCanBeMadeAgain() = runComposeUiTest {
        val h = shows(1, FormFactor.PHONE) { copy(heard = 1) }
        val net = h.duel.network as LoungeTableNet
        val draw = listOf(DuelAction.Draw(1))
        fun comes(heard: Int?) = net.hear(table.update(Viewer.Seat(1), 0, catalog).copy(heard = heard))
        assertTrue(net.ask(draw))
        assertFalse(net.ask(draw), "it is on its way")
        h.duel.problem = null
        net.again()
        comes(heard = 1)
        assertEquals(Asked.LOST, h.duel.problem)
        assertTrue(net.ask(draw), "and can be made again")
        h.duel.problem = null
        net.again()
        comes(heard = 3)
        assertNull(h.duel.problem, "that one was made")
        assertTrue(net.ask(draw))
        // A host that forgets who comes back can only be asked to be looked at.
        net.again()
        comes(heard = 0)
        assertEquals(Asked.LOOK, h.duel.problem)
    }

    /**
     * A window that passes by itself: a Respond on its way over a slow line is the answer, and a second window told of with the end of
     * the first has all of its own time.
     */
    @Test
    fun aSlowLineCostsNobodyTheirTimeToRespond() = runComposeUiTest {
        mainClock.autoAdvance = false
        sent.clear()
        val h = shows(1, FormFactor.DESK, prefs = DuelPrefs(autoPass = 5)) { copy(waitingFor = 1, heard = 0) }
        val net = h.duel.network as LoungeTableNet
        fun answers() = sent.mapNotNull { ((it as? LoungeWire.Table)?.wire as? Wire.Intent)?.actions?.single() as? DuelAction.Answer }.map { it.respond }
        fun comes(waits: Int?, heard: Int) = net.hear(table.update(Viewer.Seat(1), 0, catalog).copy(waitingFor = waits, heard = heard))
        mainClock.advanceTimeBy(4_800)
        h.duel.answerWindow(respond = true)
        mainClock.advanceTimeBy(3_000)
        assertEquals(listOf(true), answers())
        comes(null, 1)
        comes(1, 1)
        mainClock.advanceTimeBy(4_000)
        comes(null, 1)
        comes(1, 1)
        mainClock.advanceTimeBy(4_000)
        assertEquals(listOf(true), answers())
        mainClock.advanceTimeBy(1_500)
        assertEquals(listOf(true, false), answers())
    }

    /** One that did arrive and was refused, the refusal lost with the line: it was not made, and nothing said so. */
    @Test
    fun aRefusalLostWithTheLineIsSaidOnce() = runComposeUiTest {
        val h = shows(1, FormFactor.PHONE) { copy(heard = 1) }
        val net = h.duel.network as LoungeTableNet
        fun comes(heard: Int?) = net.hear(table.update(Viewer.Seat(1), 0, catalog).copy(heard = heard, unmade = "It is not your turn"))
        assertTrue(net.ask(listOf(DuelAction.Draw(1))))
        h.duel.problem = null
        net.again()
        comes(heard = 2)
        assertEquals("It is not your turn", h.duel.problem)
        h.duel.problem = null
        net.again()
        comes(heard = 2)
        assertNull(h.duel.problem, "said once")
    }
}
