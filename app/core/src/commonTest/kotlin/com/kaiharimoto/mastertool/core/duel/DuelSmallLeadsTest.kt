package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.bare
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.catalog
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.header
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.ok
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.Respond
import com.kaiharimoto.mastertool.core.duel.effects.ScriptBook
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Side
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Slot
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.MapperRun
import com.kaiharimoto.mastertool.core.duel.mapper.RunPart
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Small leads of the duel, each held shut: what its words give away, and what they come to on odd input. */
class DuelSmallLeadsTest {
    @Test
    fun theNamesOfferedDoNotTellTheDecksOrder() {
        val h = header()
        fun table(main: List<Int>) = DuelSetup.initial(h.copy(seats = listOf(h.seats[0].copy(main = main), h.seats[1])))
        for (q in listOf("p", "l", "poot of prospirity", "pt", "caled")) {
            // Which copy a name finds is a number no one is shown: what is said is the card's name.
            fun said(main: List<Int>): String = table(main).let { s ->
                DuelCommand.lookup(q, s, 0, catalog).let { l -> if (l is DuelCommand.Lookup.One) catalog.nameOf(s.cards.getValue(l.uid)) else l.toString() }
            }
            assertEquals(said(h.seats[0].main), said(h.seats[0].main.reversed()), q)
        }
        assertEquals(listOf("Pendulum Pal", "Pot of Prosperity"), assertIs<DuelCommand.Lookup.Many>(DuelCommand.lookup("p", bare(), 0, catalog)).names)
    }

    @Test
    fun aLetterThatIsTwoInLowerCaseMovesNothing() {
        val s = ok(bare(), DuelAction.Draw(0, 5))
        for (n in 1..30) for (line in listOf("attack ${"İ".repeat(n)} with drollop bird", "target ${"İ".repeat(n)} to drol lock brid", "${"İ".repeat(n)} drrol")) {
            val p = DuelCommand.preview(line, s, 0, catalog)
            p.fixes.forEach { assertTrue("İ".repeat(n) in it || !it.contains('İ'), "$line: $it") }
        }
    }

    @Test
    fun anAskForNoPhaseIsSaidInWords() {
        val s = bare()
        val ask = DuelEntry(0, seat = 1, action = DuelAction.Propose(1))
        assertEquals("Rival asks to go to another phase", DuelWords.say(s, s, ask, null, catalog))
    }

    /** What is put face-down in a Monster Zone is counted the same whatever it is, or the count would tell. */
    @Test
    fun theCountDoesNotTellAFaceDownCardFromAnother() {
        fun count(n: Int, how: String?, hand: Boolean): List<Int> {
            val g = DuelGame.start(header().copy(handSize = 0))
            val uid = DuelFixtures.uid(0, n)
            val moves = listOfNotNull(DuelAction.Move(uid, Place.Pile(0, PileKind.HAND)).takeIf { hand }, DuelAction.Move(uid, Place.Zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_DOWN_DEF, how))
            val t = DuelTally.of(g.act(moves, 0).game, catalog, viewer = 1)
            return listOf(t.normal[0], t.special[0])
        }
        // Ash is a monster, Pot a Spell, the filler a Trap.
        for (how in listOf(null, "set", "special", "place")) for (hand in listOf(true, false)) {
            assertEquals(setOf(count(0, how, hand)), setOf(count(2, how, hand), count(5, how, hand)), "$how $hand")
        }
        assertEquals(listOf(1, 0), count(2, null, hand = true))
        assertEquals(listOf(0, 1), count(2, "special", hand = false))
    }

    @Test
    fun aFilterThatIsNoObjectIsWrittenBackAsItWas() {
        val plain = Effect("e1", "E", Kind.IGNITION, does = listOf(Step(Op.Send(Pick(where = Filter.NameHas("Made-up"))))))
        val written = FxCodec.encode(CardScript(1, name = "Made-up", effects = listOf(plain)))
        val where = Regex("\"where\":\\{[^}]*\\}").find(written)!!.value
        for (odd in listOf("\"later\"", "7", "[1,2]", "true", """{"t":"later","n":1}""", """{"raw":{"t":"later"}}""")) {
            val text = written.replace(where, "\"where\":$odd")
            val once = FxCodec.encode(assertIs<FxRead.Script>(FxCodec.read(text)).script)
            assertTrue("\"where\":$odd" in once, once)
            assertEquals(once, FxCodec.encode(assertIs<FxRead.Script>(FxCodec.read(once)).script))
        }
    }

    /** A link made by hand is answered by a Counter Trap; only one that asks what the link's effect includes cannot be told. */
    @Test
    fun aCounterTrapAnswersALinkMadeByHand() {
        fun refusal(respond: Respond?): String? {
            val counter = CardScript(FxRef.DENIAL, name = "Example Denial", effects = listOf(Effect("e1", "Negate", Kind.ACTIVATION, from = setOf(Where.SPELL_ZONE), respond = respond)))
            val book = ScriptBook.all(listOf(counter))
            val (g, t) = FxRef.game(Side(field = listOf(Slot(FxRef.DENIAL, 0, CardPosition.FACE_DOWN_DEF, ZoneKind.SPELL))), Side(hand = listOf(FxRef.RALLY)))
            val theirs = t.state.seats[1].hand.single()
            val chained = g.act(DuelAction.ChainAdd(1, theirs), 1).game
            val table = FxTable(chained.state, FxFold.fold(chained.header, chained.played, book, FxRef.facts, chained.state), book, FxRef.facts)
            return FxEngine.refusal(table, 0, t.state.seats[0].spells[0]!!, "e1")
        }
        assertNull(refusal(null))
        assertNull(refusal(Respond()))
        assertNull(refusal(Respond(about = Filter.Any)))
        assertEquals("The engine cannot tell what that link includes.", refusal(Respond(includes = listOf(com.kaiharimoto.mastertool.core.duel.effects.Includes.SEARCH))))
    }

    /** An opening kept with fewer places than seats, which only a damaged file holds, is thrown for and settled. */
    @Test
    fun anOpeningWithNoPlaceForItsDiceSettles() {
        for (dice in listOf(emptyList(), listOf(emptyList<Int>()))) {
            var s = DuelSetup.initial(header()).copy(opening = Opening(dice = dice, throws = emptyList()))
            for ((seat, v) in listOf(0 to listOf(6, 5), 1 to listOf(1, 2))) s = assertIs<Outcome.Ok>(DuelRules.apply(s, DuelAction.OpeningRoll(seat, v), seat)).state
            assertEquals(0, s.opening?.winner, "$dice")
        }
    }

    /** A run's file whose hands name a board it does not hold is counted without it. */
    @Test
    fun aMappersRunThatNamesABoardItLacksIsCounted() {
        val run = MapperRun(hands = 3, traits = listOf(BoardTraits(interruptions = 1)), parts = listOf(RunPart(listOf(1), hands = 2, ends = listOf(7, 0)), RunPart(listOf(2), ends = listOf(-1))))
        assertEquals(2, run.reaching { it.interruptions > 0 })
    }
}
