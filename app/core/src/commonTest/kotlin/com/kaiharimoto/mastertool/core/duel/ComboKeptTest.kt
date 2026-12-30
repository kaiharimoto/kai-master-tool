package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A line kept from the log as a combo is read back as it was made (B1078, B1079), and so is one kept before that. */
class ComboKeptTest {
    private val catalog = DuelCatalog { code ->
        when (code) {
            LANTERN -> DuelCardInfo("Paper Lantern", CardKind.MONSTER)
            KITE -> DuelCardInfo("Paper Kite", CardKind.MONSTER)
            BELL -> DuelCardInfo("Quiet Bell", CardKind.SPELL)
            else -> DuelCardInfo("Example Card $code", CardKind.TRAP)
        }
    }
    private val lantern = 1
    private val kite = 2
    private val bell = 3
    private val bell2 = 4

    /** The Lantern, the Kite and two Bells in the hand. */
    private val start: DuelGame = DuelGame.of(
        DuelRecord(DuelHeader("k", 42L, listOf(SeatSetup("Sam", listOf(LANTERN, KITE, BELL, BELL) + (10..45)), SeatSetup("Lamp", (10..49).toList())))),
    ).let { g -> listOf(lantern, kite, bell, bell2).fold(g) { at, u -> at.act(DuelAction.Move(u, Place.Pile(0, PileKind.HAND)), 0).game } }

    private fun DuelGame.does(uid: Int, verb: DuelVerb, zone: Place.Zone? = null): DuelGame {
        val r = DuelVerbs.actions(state, 0, uid, verb, catalog, zone)
        assertEquals(null, r.problem)
        return act(r.actions, 0).game
    }

    private fun steps(from: DuelGame, to: DuelGame) = ComboRecorder.steps(from.state, to.entries.subList(from.cursor, to.cursor), catalog, 0)

    private fun played(on: DuelGame, vararg steps: String): DuelState {
        val run = ComboRunner.plan(on.state, 0, steps.toList(), catalog)
        assertTrue(run.ok, run.problem)
        return run.steps.fold(on.state) { s, (_, made) -> DuelRules.applyAll(s, made, 0).first!! }
    }

    /** What [to] came to, written as a combo's steps and played from where it began. */
    private fun again(from: DuelGame, to: DuelGame, vararg wrote: String) {
        assertEquals(wrote.toList(), steps(from, to))
        val s = played(from, *wrote)
        assertEquals(to.state.seats, s.seats, "$wrote")
        assertEquals(to.state.chain.map { it.uid }, s.chain.map { it.uid }, "$wrote")
        assertEquals(to.state.cards.values.map { it.uid to it.pos }.toSet(), s.cards.values.map { it.uid to it.pos }.toSet(), "$wrote")
    }

    private fun m(n: Int) = Place.Zone(0, ZoneKind.MONSTER, n - 1)
    private fun s(n: Int) = Place.Zone(0, ZoneKind.SPELL, n - 1)

    @Test
    fun aSummonInDefencePositionIsReadBack() {
        val up = start.act(DuelAction.Move(lantern, m(5), CardPosition.FACE_UP_DEF, "special"), 0).game
        again(start, up, "ss Paper Lantern def from hand to m5")
        // As every release until B1078 wrote it.
        assertEquals(CardPosition.FACE_UP_DEF, played(start, "ss Paper Lantern from hand def to m5").cards.getValue(lantern).pos)
    }

    @Test
    fun aCardBanishedFaceDownFromTheGyIsReadBack() {
        val gone = start.does(lantern, DuelVerb.GRAVE)
        again(gone, gone.does(lantern, DuelVerb.BANISH_DOWN), "bfd Paper Lantern from graveyard")
        assertEquals(listOf(lantern), played(gone, "bfd Paper Lantern from gy").seats[0].banished)
    }

    @Test
    fun anActivatedSpellGoesOnTheChainOnce() {
        val on = start.does(bell, DuelVerb.ACTIVATE, s(3))
        again(start, on, "activate Quiet Bell from hand to s3")
        // Kept until B1079 with its link said again.
        assertEquals(1, played(start, "activate Quiet Bell from hand to s3", "link Quiet Bell").chain.size)
    }

    @Test
    fun itsNextEffectAndAnotherCopyStillGoOnTheChain() {
        val on = start.does(bell, DuelVerb.ACTIVATE, s(3))
        val twice = on.act(DuelAction.ChainAdd(0, bell), 0).game
        again(start, twice, "activate Quiet Bell from hand to s3", "chain Quiet Bell from field")
        // With no copy in the hand, as it was kept before: its second effect is its own.
        val one = start.act(DuelAction.Move(bell2, Place.Pile(0, PileKind.BANISHED)), 0).game
        assertEquals(listOf<Int?>(bell, bell), played(one, "activate Quiet Bell from hand to s3", "link Quiet Bell", "link Quiet Bell").chain.map { it.uid })
        assertEquals(2, played(start, "activate Quiet Bell from hand to s3", "link Quiet Bell", "link Quiet Bell").chain.size)
        // The other copy, activated after it, and one that stood there before.
        val both = on.does(bell2, DuelVerb.ACTIVATE, s(4))
        again(start, both, "activate Quiet Bell from hand to s3", "activate Quiet Bell from hand to s4")
        val old = played(start, "activate Quiet Bell from hand to s3", "link Quiet Bell", "activate Quiet Bell from hand to s4", "link Quiet Bell")
        assertEquals(2, old.chain.size)
        val placed = start.does(bell2, DuelVerb.PLACE, s(1))
        assertEquals(1, played(placed, "link Quiet Bell").chain.size)
        val beside = placed.does(bell, DuelVerb.ACTIVATE, s(3)).act(DuelAction.ChainAdd(0, bell2), 0).game
        assertEquals(listOf("activate Quiet Bell from hand to s3", "link s1"), steps(placed, beside))
        assertEquals(listOf<Int?>(bell, bell2), played(placed, "activate Quiet Bell from hand to s3", "link s1").chain.map { it.uid })
        // Something between them, or an activation that is not on the chain any more: the link is a link of its own.
        assertEquals(2, played(start, "activate Quiet Bell from hand to s3", "lp -100", "link Quiet Bell").chain.size)
        assertEquals(1, played(on, "clear chain", "link Quiet Bell").chain.size)
    }

    @Test
    fun aFlipSummonComesUpInAttack() {
        val set = start.does(lantern, DuelVerb.SET, m(2))
        val up = set.does(lantern, DuelVerb.SUMMON)
        assertEquals(CardPosition.FACE_UP_ATK, up.state.cards.getValue(lantern).pos)
        again(set, up, "summon Paper Lantern from field")
        // Turned up in Defence, as an effect does, and a Spell that was Set, are flipped.
        again(set, set.act(DuelAction.Position(lantern, CardPosition.FACE_UP_DEF), 0).game, "flip Paper Lantern")
        // Its other copy is in the hand.
        val laid = start.does(bell, DuelVerb.SET, s(2))
        again(laid, laid.does(bell, DuelVerb.ACTIVATE), "flip Quiet Bell", "chain Quiet Bell from field")
    }

    @Test
    fun aCardOfTheFieldIsNotTakenForItsCopy() {
        val on = start.does(bell, DuelVerb.PLACE, s(3)).act(DuelAction.Move(bell2, Place.Pile(0, PileKind.DECK, 0)), 0).game
        again(on, on.does(bell, DuelVerb.HAND), "Quiet Bell from field to hand")
        again(on, on.does(bell, DuelVerb.MOVE, s(1)), "move Quiet Bell from field to s1")
        again(on, on.does(bell, DuelVerb.GRAVE), "Quiet Bell from field to gy")
        // With no copy elsewhere it is said as ever.
        val one = start.does(lantern, DuelVerb.SUMMON, m(1))
        again(one, one.does(lantern, DuelVerb.HAND), "Paper Lantern to hand")
    }

    @Test
    fun aCardOfTheOtherSideIsSaidToBeTheirs() {
        val theirs = start.state.seats[1].deck.first()
        val name = catalog.nameOf(start.state.cards.getValue(theirs))
        val there = start.act(DuelAction.Move(theirs, Place.Zone(1, ZoneKind.MONSTER, 1), CardPosition.FACE_UP_ATK), 1).game
        again(there, there.act(DuelAction.Move(theirs, Place.Pile(1, PileKind.GY), how = "send"), 0).game, "their $name to gy")
        again(there, there.act(DuelAction.Move(theirs, Place.Zone(1, ZoneKind.MONSTER, 3), how = "move"), 0).game, "move their $name to om4")
        val gone = there.act(DuelAction.Move(theirs, Place.Pile(1, PileKind.GY)), 0).game
        again(gone, gone.act(DuelAction.Move(theirs, Place.Pile(1, PileKind.BANISHED), CardPosition.FACE_UP_ATK, "banish"), 0).game, "their $name from gy to banished")
    }

    @Test
    fun lifePointsAreSaidFromTheSideOfWhoKeepsThem() {
        val less = DuelAction.Lp(0, delta = -400)
        val set = DuelAction.Lp(0, set = 7600)
        fun kept(seat: Int, a: DuelAction) = start.act(a, seat).game.let { ComboRecorder.steps(start.state, it.entries.subList(start.cursor, it.cursor), catalog, seat) }
        fun lp(seat: Int, step: String): List<Int> {
            val run = ComboRunner.plan(start.state, seat, listOf(step), catalog)
            return DuelRules.applyAll(start.state, run.steps.single().second, seat).first!!.seats.map { it.lp }
        }
        // The first seat's are the words they were before B1242.
        assertEquals(listOf("lp -400"), kept(0, less))
        assertEquals(listOf("lp =7600"), kept(0, set))
        assertEquals(listOf("lp opp -400"), kept(0, less.copy(seat = 1)))
        assertEquals(listOf("lp opp =7600"), kept(0, set.copy(seat = 1)))
        // The second seat's: their own life points, and the first seat's as the other player's.
        assertEquals(listOf("lp -400"), kept(1, less.copy(seat = 1)))
        assertEquals(listOf("lp =7600"), kept(1, set.copy(seat = 1)))
        assertEquals(listOf("lp opp -400"), kept(1, less))
        assertEquals(listOf("lp opp =7600"), kept(1, set))
        for (seat in 0..1) for (at in 0..1) for (a in listOf(less.copy(seat = at), set.copy(seat = at))) {
            assertEquals(listOf(0, 1).map { if (it == at) 7600 else 8000 }, lp(seat, kept(seat, a).single()), "seat $seat, $a")
        }
    }

    @Test
    fun oneOfTwoCopiesSideBySideIsNamedByItsZone() {
        val two = start.does(bell, DuelVerb.PLACE, s(1)).does(bell2, DuelVerb.PLACE, s(3))
        again(two, two.does(bell2, DuelVerb.HAND), "s3 to hand")
        again(two, two.does(bell2, DuelVerb.GRAVE), "s3 to gy")
        again(two, two.does(bell2, DuelVerb.MOVE, s(5)), "move s3 to s5")
        again(two, two.does(bell2, DuelVerb.ACTIVATE), "link s3")
    }

    @Test
    fun aCardTurnedOverWhereItLiesIsReadBack() {
        val out = start.act(DuelAction.Move(lantern, Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_UP_ATK), 0).game
        val down = out.does(lantern, DuelVerb.FLIP)
        assertEquals(CardPosition.FACE_DOWN_DEF, down.state.cards.getValue(lantern).pos)
        again(out, down, "flip Paper Lantern from banished")
        again(down, down.does(lantern, DuelVerb.FLIP), "flip Paper Lantern from banished")
        // Beside a copy turned otherwise, by its place there.
        val mixed = out.act(DuelAction.Move(bell, Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_UP_ATK), 0).game.act(DuelAction.Move(bell2, Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_DOWN_DEF), 0).game
        val at = mixed.state.seats[0].banished
        again(mixed, mixed.does(bell, DuelVerb.FLIP), "flip ban${at.indexOf(bell) + 1}")
        again(mixed, mixed.does(bell2, DuelVerb.FLIP), "flip ban${at.indexOf(bell2) + 1}")
    }

    private companion object {
        const val LANTERN = 1
        const val KITE = 2
        const val BELL = 3
    }
}
