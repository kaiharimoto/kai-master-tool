package com.kaiharimoto.neue.duel

import com.kaiharimoto.neue.effects.goldfishKit
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.search.Deciders
import kotlinx.coroutines.delay
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.effects.FxSource
import kotlinx.coroutines.async
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.CoroutineScope
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxPlayedUse
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples.U
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.input.DeskAction
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Shortcut at the table (Phase D §5½, §5¾, step 2): `U` and the verb strip use a written effect with the person's choices,
 * asked in the Shortcut window; Esc commits nothing; one undo takes the whole use back; the default, the right-click and
 * `Shift Q` are what they were with no written link; a networked table refuses it in words; the log says "(Shortcut)".
 */
class DuelEffectTableTest {

    private fun table(solo: Boolean = true, block: (Duels) -> Unit) = runBlocking {
        withContext(Dispatchers.Main) {
            val d = Duels(Files.createTempDirectory("duel").toFile())
            d.catalog = FxSamples.catalog
            d.writtenEffects = { FxSamples.written() }
            d.game = FxSamples.game(solo = solo)
            d.bottom = 0
            block(d)
        }
    }

    private fun question(d: Duels): Decision = assertNotNull(d.shortcutPart.question, "the window asks: ${d.problem}").decision

    @Test
    fun uAndTheStripUseAWrittenEffectWithThePersonsChoices() = table { d ->
        val before = d.game!!
        // The verb strip offers Shortcut on the card that has a written effect, after its default.
        val menu = assertNotNull(verbMenu(d, before.state, U.HERALD, playsBoth = true))
        assertEquals(DuelVerbs.offered(before.state, 0, U.HERALD, d.catalog).first(), menu.verbs.first(), "the default stays first")
        assertTrue(DuelVerb.SHORTCUT in menu.verbs)
        assertFalse(DuelVerb.SHORTCUT in assertNotNull(verbMenu(d, before.state, U.VELL_HAND, playsBoth = true)).verbs, "no written effect, no Shortcut")

        // U on Herald: which Shortcut first.
        assertTrue(d.verb(U.HERALD, DuelVerb.SHORTCUT))
        assertTrue(d.choosing)
        assertIs<Decision.Option>(question(d))
        // 1: Call. Then the picking strip: the GY's Vell, by its digit's place in the strip, then Enter.
        d.shortcutPart.key(DeskAction.SHORTCUT_1)
        val pick = assertIs<Decision.Cards>(question(d))
        d.shortcutPart.togglePick(pick.among.indexOf(U.VELL_GY))
        d.shortcutPart.key(DeskAction.SHORTCUT_CONFIRM)
        // The place step: Defense on its chip, then 4 puts it in M4 — and the position question that follows is answered by it.
        assertIs<Decision.Zone>(question(d))
        d.shortcutPart.key(DeskAction.SHORTCUT_DEFENSE)
        d.shortcutPart.key(DeskAction.SHORTCUT_4)
        assertFalse(d.choosing, "the use is made: ${d.shortcutPart.question}")
        val after = d.game!!
        assertEquals(Place.Zone(0, ZoneKind.MONSTER, 3), after.state.placeOf(U.VELL_GY))
        assertEquals(CardPosition.FACE_UP_DEF, after.state.cards.getValue(U.VELL_GY).pos)
        // One group, every entry the engine's own; the log says it was a Shortcut.
        val made = after.entries.subList(before.cursor, after.cursor)
        assertEquals(1, made.map { it.group }.distinct().size)
        assertTrue(made.all { it.fx != null }, "every entry tagged")
        val line = DuelWords.say(before.state, after.state, made.first(), 0, d.catalog, FxSamples.book)
        assertTrue("Gatekeeper Herald · Call (Shortcut, unverified)" in line, line)
        // One undo takes the whole use back.
        d.undo()
        assertEquals(before.state, d.game!!.state)
    }

    /** Call used by the line: recorded as one step, and played again from it, its entries tagged as they were. */
    @Test
    fun aComboWithAShortcutInItIsPlayedAgain() = runBlocking {
        withContext(Dispatchers.Main) {
            val d = Duels(Files.createTempDirectory("duel").toFile())
            d.catalog = FxSamples.catalog
            d.writtenEffects = { FxSamples.written() }
            d.game = FxSamples.game(solo = true)
            d.bottom = 0
            val before = d.game!!
            assertTrue(d.useShortcut(U.HERALD, "call"))
            d.shortcutPart.togglePick(assertIs<Decision.Cards>(question(d)).among.indexOf(U.VELL_HAND))
            d.shortcutPart.confirm()
            d.shortcutPart.key(DeskAction.SHORTCUT_4)
            val made = d.game!!
            val steps = ComboRecorder.steps(before.state, made.entries.subList(before.cursor, made.cursor), d.catalog, 0, before.header.seed)
            assertEquals(1, steps.size, "$steps")
            d.undo()
            val report = d.playOut(steps, 0, 0)
            assertEquals(1, report.done, report.text)
            assertEquals(made.state, d.game!!.state)
            assertEquals(made.played.map { it.fx }, d.game!!.played.map { it.fx })
        }
    }

    /** Over an open replay a turn is recorded from the replay, whose deck's combos the dialog shows. */
    @Test
    fun aTurnRecordedOverAReplayIsTheReplays() = table { d ->
        val live = d.game!!
        assertEquals(live, d.combosPart.recorded)
        val other = FxSamples.game(solo = true).let { g -> g.copy(header = g.header.copy(seats = g.header.seats.map { it.copy(deckId = "replayed") })) }
        d.openGame("A line", other)
        assertEquals("replayed", d.deckOf(0))
        assertEquals("replayed", d.combosPart.recorded!!.header.seats[0].deckId)
        assertEquals(d.shown, d.combosPart.recorded)
    }

    @Test
    fun aUseKeptIsPlayedByYouAndAnUndoTakesItBack() = table { d ->
        // Phase D step 4 (D.md §11): a Shortcut the person made and kept marks its card and script; undo lets it go, redo keeps it.
        val told = mutableListOf<Pair<List<FxPlayedUse>, Boolean>>()
        d.shortcutPart.onPlayed = { uses, kept -> told += uses to kept }
        assertTrue(d.useShortcut(U.HERALD, "call"))
        val pick = assertIs<Decision.Cards>(question(d))
        d.shortcutPart.togglePick(pick.among.indexOf(U.VELL_GY))
        d.shortcutPart.confirm()
        assertIs<Decision.Zone>(question(d))
        d.shortcutPart.key(DeskAction.SHORTCUT_DEFENSE)
        d.shortcutPart.key(DeskAction.SHORTCUT_4)
        assertFalse(d.choosing, "${d.shortcutPart.question}")
        val use = told.single()
        assertTrue(use.second)
        assertEquals(FxSamples.HERALD, use.first.single().card)
        assertEquals(FxSamples.book.hash(FxSamples.HERALD), use.first.single().script)
        d.undo()
        assertEquals(false, told.last().second, "undone: no longer played")
        d.redo()
        assertEquals(true, told.last().second, "redone: kept again")
        assertEquals(3, told.size)
    }

    @Test
    fun escCommitsNothing() = table { d ->
        val before = d.game!!
        assertTrue(d.useShortcut(U.HERALD, "call"))
        val pick = assertIs<Decision.Cards>(question(d))
        d.shortcutPart.togglePick(pick.among.indexOf(U.VELL_HAND))
        d.shortcutPart.confirm()
        assertIs<Decision.Zone>(question(d))
        // Esc: back to the pick; Ctrl Z is Esc here, back again — the whole use let go.
        assertTrue(dismiss(d))
        assertIs<Decision.Cards>(question(d))
        d.undo()
        assertFalse(d.choosing)
        assertEquals(before, d.game, "nothing was committed")
    }

    /** Esc on the Duel page, as `dismissDuel` takes it: the window's layer first. */
    private fun dismiss(d: Duels): Boolean {
        if (!d.choosing) return false
        d.shortcutPart.back()
        return true
    }

    @Test
    fun theDefaultAndTheRightClickAreUnchanged() = table { d ->
        val s = d.game!!.state
        for (uid in s.cards.keys) {
            val plain = DuelVerbs.offered(s, d.seatFor(uid), uid, d.catalog)
            val written = DuelVerbs.offered(s, d.seatFor(uid), uid, d.catalog, d.shortcuts())
            assertEquals(plain, written - DuelVerb.SHORTCUT, "$uid: nothing else moves")
            assertEquals(plain.firstOrNull(), written.firstOrNull(), "$uid: the default stays first")
        }
        // A right-click is the default verb: on Herald it does what it did, and never opens the window.
        d.verb(U.HERALD, DuelVerb.DEFAULT)
        assertFalse(d.choosing)
    }

    @Test
    fun aCardThatPlaysItselfOpensItsShortcutOnTheDefaultGesture() = table { d ->
        // Cards that play themselves (Phase D §5½ 4): on, a right-click on Herald (its default Activate) opens its Shortcut.
        d.autoPlays = { { _: Int -> true } }
        assertEquals(DuelVerb.SHORTCUT, d.defaultVerb(U.HERALD))
        val before = d.game!!
        d.verb(U.HERALD, DuelVerb.DEFAULT)
        assertTrue(d.choosing, "the window asks: ${d.problem}")
        d.shortcutPart.close()
        assertFalse(d.choosing)
        assertEquals(before.state, d.game!!.state, "let go, nothing is committed")
        // A card whose script does not play itself keeps its manual default: no window.
        d.autoPlays = { { _: Int -> false } }
        assertEquals(DuelVerbs.default(before.state, 0, U.HERALD, d.catalog), d.defaultVerb(U.HERALD))
        d.verb(U.HERALD, DuelVerb.DEFAULT)
        assertFalse(d.choosing)
    }

    @Test
    fun shiftQIsUnchangedWithNoWrittenLinkAndOffersBothWaysWithOne() = table(solo = false) { d ->
        // A link whose card has no written effect: Shift Q resolves the chain by hand, as before.
        assertTrue(d.act(listOf(DuelAction.ChainAdd(0, U.VELL_HAND)), 0))
        assertFalse(d.writtenLink(d.game!!.state))
        assertTrue(d.resolveAll())
        assertTrue(d.game!!.state.chain.isEmpty())
        assertFalse(d.shortcutPart.resolveStrip)

        // A written link (Toll on a two-seat table waits on the chain): Shift Q asks By hand or By Shortcut.
        assertTrue(d.useShortcut(U.TOLL))
        assertIs<Decision.Zone>(question(d))
        d.shortcutPart.key(DeskAction.SHORTCUT_S1)
        assertFalse(d.choosing, "${d.shortcutPart.question}")
        assertEquals(1, d.game!!.state.chain.size)
        assertTrue(d.writtenLink(d.game!!.state))
        assertFalse(d.resolveAll())
        assertTrue(d.shortcutPart.resolveStrip)
        // By Shortcut: the engine resolves it, asking which two to send.
        assertTrue(d.resolveByShortcut(all = true))
        val send = assertIs<Decision.Cards>(question(d))
        assertEquals(2, send.min)
        send.among.withIndex().filter { it.value == U.ECHO_DECK_1 || it.value == U.ECHO_DECK_2 }.forEach { d.shortcutPart.togglePick(it.index) }
        d.shortcutPart.confirm()
        // Both Echoes' "you can draw": Y, Y, then their order.
        assertIs<Decision.YesNo>(question(d))
        d.shortcutPart.key(DeskAction.SHORTCUT_YES)
        d.shortcutPart.key(DeskAction.SHORTCUT_YES)
        assertIs<Decision.Order>(question(d))
        d.shortcutPart.key(DeskAction.SHORTCUT_CONFIRM)
        assertFalse(d.choosing, "${d.shortcutPart.question}")
        assertEquals(PileKind.GY, (d.game!!.state.placeOf(U.ECHO_DECK_1) as Place.Pile).kind)
    }

    @Test
    fun aCardThePoolLacksIsNamedFromTheWrittenEffectsFacts() = table { d ->
        d.useIndex(com.kaiharimoto.mastertool.core.search.CardIndex.EMPTY)
        assertEquals("Gatekeeper Herald", d.catalog.info(FxSamples.HERALD)?.name)
    }

    @Test
    fun aNetworkedTableRefusesTheVerbInWords() = table { d ->
        d.role = Duels.NetRole.HOST
        try {
            assertFalse(d.useShortcut(U.HERALD))
            assertEquals(DuelHost.NO_SHORTCUTS, d.problem)
            assertFalse(d.choosing)
        } finally {
            d.role = null
        }
    }

    @Test
    fun theLineOpensTheWindowForWhatItLeavesOut() = table { d ->
        assertTrue(d.run("u m1 call pick=gy1"), d.problem.orEmpty())
        val zone = assertIs<Decision.Zone>(question(d), "the pick was given: the zone is asked")
        assertEquals(U.VELL_GY, zone.card)
        d.shortcutPart.close()
        assertNull(d.shortcutPart.question)
    }


    /** B614. A question half answered stood over whatever table came after it, and took its answer to that one. */
    @Test
    fun aQuestionGoesWithTheTableItWasAskedOn() = table { d ->
        fun begun() {
            assertTrue(d.useShortcut(U.HERALD, "call"), "${d.problem}")
            d.shortcutPart.togglePick(assertIs<Decision.Cards>(question(d)).among.indexOf(U.VELL_HAND))
        }
        begun()
        // Words change nothing it asks about.
        assertTrue(d.act(DuelAction.Chat(0, "a moment"), 0))
        assertEquals(1, d.shortcutPart.picks.size)
        // Any other move does.
        assertTrue(d.act(DuelAction.Lp(0, delta = -100), 0))
        assertFalse(d.choosing)
        assertTrue(d.problem.orEmpty().startsWith("The table moved on"), "${d.problem}")
        val was = d.game!!.cursor
        d.shortcutPart.confirm()
        assertEquals(was, d.game!!.cursor, "nothing is made of what was picked")
        // A replay opened over it.
        begun()
        d.openGame("A line", d.game!!)
        assertFalse(d.choosing)
        d.closeReplay()
        assertFalse(d.choosing, "and it is not there again")
        // The duel put away, and another in its place.
        begun()
        val game = d.game!!
        d.game = null
        assertFalse(d.choosing)
        d.game = game
        begun()
        d.game = game.copy(header = game.header.copy(id = "another"))
        assertFalse(d.choosing)
        // One move undone and another made in its place: a log as long, of another table.
        d.game = game
        assertTrue(d.act(DuelAction.Lp(0, delta = -100), 0))
        val one = d.game!!
        begun()
        d.game = game.act(listOf(DuelAction.Lp(0, delta = -200)), 0).game
        assertEquals(one.cursor, d.game!!.cursor)
        assertFalse(d.choosing)
    }

    /** B614, the choices put to the person inside the other seat's move. */
    @Test
    fun aChoiceInsideTheOtherSeatsMoveGoesWithItsTableToo() = runBlocking {
        withContext(Dispatchers.Main) {
            val d = Duels(Files.createTempDirectory("duel").toFile())
            d.catalog = FxSamples.catalog
            d.game = FxSamples.game(solo = false)
            val part = d.shortcutPart
            suspend fun asks(q: Decision) = async { withTimeout(5_000) { part.askFor(q, 0) } }.also { yield() }
            val cards = asks(Decision.Cards("one of them", listOf(U.VELL_HAND, U.ECHO_HAND), 1, 1))
            assertTrue(part.open)
            assertTrue(d.act(DuelAction.Lp(1, delta = -100), 1))
            assertNull(cards.await())
            assertFalse(part.open)
            assertNull(d.problem, "that seat asks again by itself")
            // The position chosen with the zone answers the question after it.
            val to = Place.Zone(0, ZoneKind.MONSTER, 2)
            val (atk, def) = CardPosition.FACE_UP_ATK to CardPosition.FACE_UP_DEF
            val zone = asks(Decision.Zone(listOf(to), U.VELL_HAND, listOf(atk, def)))
            assertTrue(part.choosePosition(def) && part.placeIn(0))
            assertEquals(listOf(0), zone.await())
            assertEquals(listOf(1), asks(Decision.Position(U.VELL_HAND, listOf(atk, def))).also { assertFalse(part.open) }.await())
            val alone = asks(Decision.Position(U.VELL_HAND, listOf(atk, def)))
            assertTrue(part.open, "once")
            part.back()
            assertNull(alone.await())
            // A zone it takes in one position only has no question after it, so its position is kept for none.
            val only = asks(Decision.Zone(listOf(to), U.VELL_HAND, listOf(atk)))
            assertTrue(part.placeIn(0))
            assertEquals(listOf(0), only.await())
            val asked = asks(Decision.Position(U.VELL_HAND, listOf(atk, def)))
            assertTrue(part.open, "no zone asked for it")
            part.back()
            assertNull(asked.await())
            // Nor is one whose move was let go before that question.
            val gone = asks(Decision.Zone(listOf(to), U.VELL_HAND, listOf(atk, def)))
            assertTrue(part.choosePosition(def) && part.placeIn(0))
            assertEquals(listOf(0), gone.await())
            part.moveOver()
            val after = asks(Decision.Position(U.VELL_HAND, listOf(atk, def)))
            assertTrue(part.open, "its move is over")
            part.back()
            assertNull(after.await())
            // Nor is it the answer to another effect's question of that card, nor to one asked once the table has moved.
            for (moved in listOf(false, true)) {
                val again = asks(Decision.Zone(listOf(to), U.VELL_HAND, listOf(atk, def)))
                assertTrue(part.choosePosition(def) && part.placeIn(0))
                assertEquals(listOf(0), again.await())
                if (moved) assertTrue(d.act(DuelAction.Lp(1, delta = -100), 1))
                val other = asks(Decision.Position(U.VELL_HAND, listOf(atk, def), if (moved) null else FxSource(U.VELL_HAND, "e2")))
                assertTrue(part.open, "the table moved: $moved")
                part.back()
                assertNull(other.await())
            }
        }
    }

    /**
     * The person's choices inside a move of the app's own player's are places in the lists of the table they were given on: the
     * table moved between two of them, the first is asked again.
     */
    @Test
    fun aChoiceGivenOnAnotherTableIsAskedAgain() = runBlocking {
        withContext(Dispatchers.Main) {
            val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
            val d = h.duel
            val kit = GoldfishKit.of(FxTrust(FxSamples.scripts.associate { it.card to FxEntry(it.card, compiled = FxRead.Script(it), report = FxReport(it.card, emptyList())) }), FxSamples.cards)
            val dealt = FxSamples.game(solo = false)
            // The person's effect on the chain, which that player resolves.
            val t = FxTable(dealt.state, FxFold.fold(dealt.header, dealt.played, kit.book, kit.facts, dealt.state), kit.book, kit.facts, dealt.header.seed)
            val begun = assertIs<FxPlay.Done>(FxEngine.play(t, 0, FxMove.Activate(U.HERALD, "e1")) { q -> Deciders.first(q) })
            d.game = dealt
            assertTrue(d.act(begun.actions, 0, fx = begun.tags), "${d.problem}")
            val part = d.shortcutPart
            suspend fun <T : Any> until(what: String, found: () -> T?): T = withTimeout(20_000) {
                while (found() == null) delay(5)
                found()!!
            }
            suspend fun pick() = until("the pick") { part.question?.decision as? Decision.Cards }
            suspend fun place() = until("the zone") { part.question?.decision as? Decision.Zone }
            val made = async { TableDoor(h, 1, CueKind.PLAY, kit, DuelBrief.SELF, "search-v0").engine(FxMove.Resolve) { q, _ -> Deciders.first(q) } }
            part.togglePick(pick().among.indexOf(U.VELL_HAND))
            assertTrue(part.confirm())
            assertEquals(U.VELL_HAND, place().card)
            assertTrue(d.act(DuelAction.Lp(0, delta = -100), 0))
            part.togglePick(pick().among.indexOf(U.VELL_GY))
            assertTrue(part.confirm())
            assertEquals(U.VELL_GY, place().card, "what is chosen now, not what was")
            made.cancel()
        }
    }

    /** A replay opened while the app's own player thinks ends its move, and closed, that move is waited for no longer: it is cued. */
    @Test
    fun aReplayOpenedWhileItThinksDoesNotLeaveItsTurnWaiting() = runBlocking {
        withContext(Dispatchers.Main) {
            val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true), duel = it.duel.copy(aiPlayer = DuelPrefs.SEARCH, aiPlays = true, aiSeat = 0, aiPace = 0, aiStrength = "fast")) }
            h.duel.game = FxSamples.game(solo = false)
            val was = h.duel.game!!.cursor
            suspend fun rests() = withTimeout(60_000) { delay(50); while (h.searchSeat.thinking) delay(20) }
            h.searchSeat.poke()
            h.duel.openGame("a made-up one", FxSamples.game(solo = false))
            rests()
            assertEquals(was, h.duel.game!!.cursor, "nothing is made under a replay")
            h.duel.closeReplay()
            h.searchSeat.poke()
            rests()
            assertTrue(h.duel.game!!.cursor > was, "back at the table it plays on: ${h.duel.problem}")
            h.searchSeat.stop()
        }
    }

    /** B614: what the app's own player had begun at one duel is not made at the next. */
    @Test
    fun aMoveBegunAtOneDuelIsNotMadeAtTheNext() = runBlocking {
        withContext(Dispatchers.Main) {
            val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
            h.duel.game = FxSamples.game(solo = false)
            val door = TableDoor(h, 1, CueKind.PLAY, h.goldfishKit(), DuelBrief.SELF, "search-v0")
            assertTrue("Another duel" !in door.ops("say here").first)
            h.duel.start(DuelHeader("next", 3, List(2) { SeatSetup("Seat ${it + 1}", List(40) { 900_000_001 }) }))
            val was = h.duel.game!!.cursor
            assertEquals("Another duel is on the table." to true, door.ops("say here", "lp -500"))
            assertEquals("Another duel is on the table.", door.engine(FxMove.Pass) { _, _ -> listOf(0) })
            assertFalse(door.settle())
            assertEquals(was, h.duel.game!!.cursor)
        }
    }
}
