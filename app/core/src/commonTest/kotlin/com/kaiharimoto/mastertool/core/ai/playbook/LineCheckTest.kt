package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.Cond
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.Event
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.On
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Trigger
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.duel.effects.Step as FxStep
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.CALLER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.ELDER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.FROG
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.NET
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.SAGE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.STONE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.WALL
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.WELL
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapLine
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import com.kaiharimoto.mastertool.core.duel.mapper.MapperLines
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A playbook line checked on the effects engine (wave 1, 2026-11, the engine bridge): on the goldfish's toy cards and the
 * step-1 reference cards, whose every line can be worked out by hand. Wrong verification is worse than none, so most of
 * these are the ways a line must not come out verified.
 */
class LineCheckTest {
    private val ref = setOf(FxRef.SCOUT, FxRef.LAMP, FxRef.CALL, FxRef.PALADIN)
    private fun kit(warned: Set<Int> = emptySet()): GoldfishKit = GoldfishFixtures.kit(
        GoldfishFixtures.trust(GoldfishFixtures.scripts + FxRef.book.cards.mapNotNull { FxRef.book.script(it) }.filter { it.card in ref }, warned),
    )

    private val kit = kit()
    private val pool = GoldfishFixtures.cards + FxRef.cards
    private val byName: (String) -> Int? = { n -> pool.firstOrNull { it.name.equals(n.trim(), ignoreCase = true) }?.id?.value }
    private fun name(c: Int) = kit.name(c)

    /** The toy deck: no script reads the Deck's order (no Pond Well), twenty-two blanks to deal beside a line's needs. */
    private val pond = GoldfishDeck(GoldfishFixtures.deck(CALLER to 3, NET to 3, SAGE to 3, FROG to 3, WALL to 3, STONE to 25), id = "pond")

    /** The reference cards: Scout searches on its summon, Call brings a monster from the Deck, Paladin is their Synchro. */
    private val example = GoldfishDeck(
        GoldfishFixtures.deck(FxRef.SCOUT to 3, FxRef.LAMP to 3, FxRef.CALL to 3, STONE to 31), listOf(FxRef.PALADIN), id = "example",
    )

    private fun line(needs: List<String>, steps: List<Pair<String, String>>, board: String, going: Play.Going = Play.Going.EITHER) =
        Play("line-1", Play.Kind.LINE, "a line", needs = needs, steps = steps.map { (c, a) -> Step(c, a) }, endBoard = board, going = going,
            sources = listOf(Source("test")))

    private fun check(p: Play, deck: GoldfishDeck = pond, k: GoldfishKit = kit, seed: Long = 1L) = LineCheck.run(p, deck, k, byName, seed)

    private val netCaller = line(
        listOf("Pond Net"),
        listOf("Pond Net" to "activate: add Pond Caller from the Deck", "Pond Caller" to "activate: Special Summon Pond Sage from the Deck"),
        "Pond Sage on the field",
    )

    @Test
    fun aTrueLineIsVerifiedTheSameEveryTimeAndSaysWhatThatMeans() {
        val v = assertIs<LineCheck.Verdict.Verified>(check(netCaller))
        assertEquals(v, check(netCaller), "the same verdict, every run")
        assertEquals(listOf(1L), v.seeds)
        assertTrue(v.first)
        assertTrue(NET in v.used && CALLER in v.used, "the scripts it used: ${v.used}")
        // Every fixture script is untested, as every script Ai writes is: the note says so.
        assertEquals(listOf(CALLER, NET).sorted(), v.untested)
        val c = LineCheck.check(netCaller, v, deck = "print", at = 5, name = ::name)
        assertEquals(Check.ENGINE, c.tool)
        assertEquals(LinePrint.of(netCaller), c.entry)
        assertEquals("print", c.deck)
        assertTrue("Untested scripts: " in c.note && "Pond Net" in c.note && "2 steps in order" in c.note, c.note)
        // Kept, the entry reads verified; an edit to its steps since would leave it unproven (step 0).
        val kept = LineCheck.apply(Playbook("pond", listOf(netCaller), next = 2), "line-1", LinePrint.of(netCaller), v, c)
        assertTrue(kept.changed)
        assertEquals(Play.Confidence.VERIFIED, kept.book.entry("line-1")!!.trust)
    }

    @Test
    fun anEntryEditedWhileItRanKeepsNothing() {
        val v = assertIs<LineCheck.Verdict.Verified>(check(netCaller))
        val edited = netCaller.copy(endBoard = "Pond Frog on the field")
        val out = LineCheck.apply(Playbook("pond", listOf(edited), next = 2), "line-1", LinePrint.of(netCaller), v, LineCheck.check(netCaller, v, "p", 1, ::name))
        assertTrue(!out.changed && "changed while it was checked" in out.words)
        assertNull(out.book.entry("line-1")!!.check)
    }

    @Test
    fun aStepThatCannotBeMadeStopsWhereItIs() {
        val p = line(
            listOf("Pond Caller"),
            listOf("Pond Caller" to "activate: Special Summon Pond Sage", "Pond Net" to "activate: add Pond Wall"),
            "Pond Sage on the field",
        )
        val v = assertIs<LineCheck.Verdict.Stopped>(check(p))
        assertEquals(1, v.at, "the second step: nothing puts Pond Net in the hand")
        assertTrue("step 2 (Pond Net" in LineCheck.words(p, v, ::name))
    }

    @Test
    fun aLineThatNeedsACardItNeverNamesIsNotMadeByALuckyHand() {
        // The hand holds its needs and blanks only: Pond Caller is in the Deck, never dealt beside Sage.
        val steps = listOf("Pond Sage" to "Normal Summon", "Pond Caller" to "activate: Special Summon Pond Frog")
        val short = line(listOf("Pond Sage"), steps, "Pond Sage, Pond Frog on the field")
        assertEquals(listOf(STONE, STONE, STONE, STONE), StarterTable.fodder(listOf(SAGE), pond.main, kit, first = true))
        assertEquals(1, assertIs<LineCheck.Verdict.Stopped>(check(short)).at)
        assertIs<LineCheck.Verdict.Verified>(check(short.copy(needs = listOf("Pond Sage", "Pond Caller"))))
    }

    @Test
    fun aCardNoScriptPlaysMakesTheLineUndecidableNeverWrong() {
        val summon = line(listOf("Dry Stone"), listOf("Dry Stone" to "Normal Summon"), "Dry Stone on the field")
        assertEquals(listOf(STONE), assertIs<LineCheck.Verdict.NotDecidable>(check(summon)).cards)
        val ends = line(listOf("Pond Caller"), listOf("Pond Caller" to "activate"), "Pond Sage on the field; Dry Stone in GY")
        assertEquals(listOf(STONE), assertIs<LineCheck.Verdict.NotDecidable>(check(ends)).cards)
    }

    /** "Fusion Summon" and "Ritual Summon" are steps only such a summon makes, of the card or by its effect. */
    @Test
    fun aFusionSummonIsMadeByOneAlone() {
        val kit = GoldfishFixtures.kit(
            GoldfishFixtures.trust(GoldfishFixtures.scripts + FxRef.book.cards.mapNotNull { FxRef.book.script(it) }.filter { it.card in setOf(FxRef.FUSION, FxRef.CHIMERA, FxRef.SCOUT, FxRef.LAMP) }),
        )
        val caller = listOf("Pond Caller")
        for (kind in listOf("Fusion Summon", "Ritual Summon")) {
            val activated = line(caller, listOf("Pond Caller" to kind), "Pond Sage on the field")
            assertEquals(0, assertIs<LineCheck.Verdict.Stopped>(check(activated), kind).at)
            val special = line(caller, listOf("Pond Caller" to "activate", "Pond Sage" to kind), "Pond Sage on the field")
            assertEquals(1, assertIs<LineCheck.Verdict.Stopped>(check(special), kind).at)
        }
        val fuses = GoldfishDeck(
            GoldfishFixtures.deck(FxRef.SCOUT to 3, FxRef.LAMP to 3, FxRef.FUSION to 3, STONE to 31), listOf(FxRef.CHIMERA), id = "fuses",
        )
        val needs = listOf("Example Fusion", "Example Scout", "Example Lamp")
        val board = "Example Chimera on the field"
        for (steps in listOf(
            listOf("Example Fusion" to "Fusion Summon Example Chimera"),
            listOf("Example Fusion" to "activate", "Example Chimera" to "Fusion Summon"), listOf("Example Fusion" to "activate", "Example Chimera" to "comes out"),
        )) assertIs<LineCheck.Verdict.Verified>(check(line(needs, steps, board), fuses, kit), "$steps")
        val ritual = line(needs, listOf("Example Fusion" to "activate", "Example Chimera" to "Ritual Summon"), board)
        assertEquals(1, assertIs<LineCheck.Verdict.Stopped>(check(ritual, fuses, kit)).at)
    }

    @Test
    fun aSetIsNoPlayOfAStepThatSaysNothing() {
        val said = line(listOf("Pond Sage"), listOf("Pond Sage" to "it"), "set Pond Sage")
        assertIs<LineCheck.Verdict.Stopped>(check(said))
        assertIs<LineCheck.Verdict.Verified>(check(said.copy(steps = listOf(Step("Pond Sage", "Set")))))
    }

    /** A cost paid in the End Phase is judged as one paid before it: any card would do, or luck. */
    @Test
    fun theTurnsEndSpendsASpareCardAsTheTurnDoes() {
        fun check(where: Filter): LineCheck.Verdict {
            val cost = Op.Discard(Pick(from = listOf(Spot(Rel.YOU, Area.HAND)), where = where))
            val out = Op.SpecialSummon(Pick(from = listOf(Spot(Rel.YOU, Area.DECK)), where = Filter.Name(SAGE)))
            val tide = CardScript(ELDER, name = "Pond Tide", effects = listOf(Effect(
                "e1", "Tide", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE), trigger = Trigger(On(Event.END_PHASE), self = false),
                cost = listOf(FxStep(cost)), does = listOf(FxStep(out)),
            )))
            val deck = GoldfishDeck(GoldfishFixtures.deck(ELDER to 3, SAGE to 3, NET to 34), id = "tide")
            val p = line(listOf(name(ELDER)), listOf(name(ELDER) to "Normal Summon"), "${name(ELDER)}, Pond Sage on the field")
            return check(p, deck, GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts.filter { it.card != ELDER && it.card != NET } + tide)))
        }
        assertEquals(1, assertIs<LineCheck.Verdict.Verified>(check(Filter.Any)).spare)
        assertIs<LineCheck.Verdict.Leans>(check(Filter.NameHas("Pond")))
    }

    @Test
    fun anUnreadClauseOrAnUnmetBoardSetsNoCheckAndTakesAnOldOneAway() {
        val unread = check(netCaller.copy(endBoard = "Pond Sage on the field; 2 negates"))
        assertTrue(assertIs<LineCheck.Verdict.Unread>(unread).words.any { "2 negates" in it }, "$unread")
        val more = line(listOf("Pond Caller"), listOf("Pond Caller" to "activate: Special Summon"), "Pond Sage and Pond Frog on the field")
        val v = assertIs<LineCheck.Verdict.Stopped>(check(more))
        assertEquals(1, v.at, "every step made, the board not met")
        // A run that finds it does not follow lets an earlier engine check go; one cut short changes nothing.
        val old = more.copy(confidence = Play.Confidence.VERIFIED, check = Check(Check.ENGINE, 1, 1, entry = LinePrint.of(more)))
        val book = Playbook("pond", listOf(old), next = 2)
        val after = LineCheck.apply(book, "line-1", LinePrint.of(more), v, null).book.entry("line-1")!!
        assertNull(after.check)
        assertEquals(Play.Confidence.INFERRED, after.trust)
        assertEquals(old, LineCheck.apply(book, "line-1", LinePrint.of(more), LineCheck.Verdict.Undecided(0, "cut"), null).book.entry("line-1"))
    }

    @Test
    fun aSearchCutShortIsUndecidedNeverStopped() {
        val v = LineCheck.run(netCaller, pond, kit, byName, budget = 2)
        assertIs<LineCheck.Verdict.Undecided>(v)
        assertIs<LineCheck.Verdict.Undecided>(LineCheck.run(netCaller, pond, kit, byName, cancelled = { true }))
    }

    @Test
    fun aBlankSpentWhereAKindOfCardIsAskedIsLuckNeverProof() {
        // Pond Caller as it would be with a cost: discard a card from the hand. The deck's only blank is Pond Elder, a Pond
        // card with no script: dealt beside Caller, it pays "discard 1 Pond card" — which a real hand may not hold.
        fun discarding(where: Filter) = CardScript(
            CALLER, name = "Pond Caller",
            effects = listOf(
                Effect(
                    "e1", "Call", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                    cost = listOf(FxStep(Op.Discard(Pick(from = listOf(Spot(Rel.YOU, Area.HAND)), where = where)))),
                    does = listOf(FxStep(Op.SpecialSummon(Pick(from = listOf(Spot(Rel.YOU, Area.DECK)), where = GoldfishFixtures.pondMonster)))),
                ),
            ),
        )
        fun kitWith(where: Filter) = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts.filter { it.card != CALLER } + discarding(where)))
        val deck = GoldfishDeck(GoldfishFixtures.deck(CALLER to 3, SAGE to 3, FROG to 3, ELDER to 31), id = "elder")
        val p = line(listOf("Pond Caller"), listOf("Pond Caller" to "activate: discard a card, Special Summon Pond Sage"), "Pond Sage on the field")
        assertIs<LineCheck.Verdict.Leans>(check(p, deck, kitWith(GoldfishFixtures.pond)))
        // Where any card would do, the blank is any card: verified, and the note says a card was spent.
        val v = assertIs<LineCheck.Verdict.Verified>(check(p, deck, kitWith(Filter.Any)))
        assertEquals(1, v.spare)
        assertTrue("discard 1 card" in LineCheck.note(v, ::name), LineCheck.note(v, ::name))
        // Counted, never chosen: "if you hold a Pond monster" is met by the blanks alone, and with the needs alone it is not.
        val counting = CardScript(
            CALLER, name = "Pond Caller",
            effects = listOf(
                Effect(
                    "e1", "Call", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                    condition = Cond.Count(listOf(Spot(Rel.YOU, Area.HAND)), GoldfishFixtures.pondMonster),
                    does = listOf(FxStep(Op.SpecialSummon(Pick(from = listOf(Spot(Rel.YOU, Area.DECK)), where = GoldfishFixtures.pondMonster)))),
                ),
            ),
        )
        val counted = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts.filter { it.card != CALLER } + counting))
        assertIs<LineCheck.Verdict.Leans>(check(p.copy(steps = listOf(Step("Pond Caller", "activate"))), deck, counted))
    }

    @Test
    fun aScriptWithAnOpenWarningProvesNothing() {
        assertEquals(listOf(CALLER), assertIs<LineCheck.Verdict.Warned>(check(netCaller, k = kit(warned = setOf(CALLER)))).cards)
    }

    @Test
    fun aDeckWhoseOrderMattersMustFollowOnEveryOrder() {
        // Pond Well draws: the Deck's order is read, so a line is followed on three orders.
        val deck = GoldfishDeck(GoldfishFixtures.deck(WELL to 3, CALLER to 3, SAGE to 3, STONE to 31), id = "well")
        val safe = line(
            listOf("Pond Well", "Pond Caller"),
            listOf("Pond Well" to "activate: draw 1", "Pond Caller" to "activate: Special Summon Pond Sage"),
            "Pond Sage on the field",
        )
        assertEquals(listOf(1L, 2L, 3L), assertIs<LineCheck.Verdict.Verified>(check(safe, deck)).seeds)
        // Drawing into Pond Caller: true on an order whose top card is a Caller, and not on the next. A seed where it is
        // the first of three, and one of the others is not, is never verified.
        val lucky = safe.copy(needs = listOf("Pond Well"))
        val fodder = StarterTable.fodder(listOf(WELL), deck.main, kit, true)
        fun top(seed: Long) = MapDeal(listOf(WELL), true, seed, fodder).order(deck.main)[5]
        val seed = (1L..200L).first { s -> top(s) == CALLER && (top(s + 1) != CALLER || top(s + 2) != CALLER) }
        val v = assertIs<LineCheck.Verdict.Stopped>(check(lucky, deck, seed = seed))
        assertTrue("deck order" in v.why, v.why)
    }

    @Test
    fun aSummonAndItsTriggerFollowWrittenAsOneStepOrTwo() {
        // Scout's trigger fires inside its Normal Summon (the engine's tags say so), so the second writing's step is made
        // inside the same move. A trigger that waits as a move of its own is not among these fixtures.
        val board = "Example Paladin on the field; Example Lamp in hand"
        val needs = listOf("Example Scout", "Example Call")
        val call = "Example Call" to "activate: Special Summon Example Lamp from the Deck"
        val synchro = "Example Paladin" to "Synchro Summon, using Scout and Lamp"
        val one = line(needs, listOf("Example Scout" to "Normal Summon it; its effect adds Example Lamp", call, synchro), board)
        val two = line(needs, listOf("Example Scout" to "Normal Summon", "Example Scout" to "activate its effect: add Example Lamp", call, synchro), board)
        assertIs<LineCheck.Verdict.Verified>(check(one, example))
        assertIs<LineCheck.Verdict.Verified>(check(two, example))
        // Written as a Link Summon, it is not the Synchro the engine makes.
        val link = line(needs, listOf("Example Scout" to "Normal Summon", call, "Example Paladin" to "Link Summon"), board)
        assertIs<LineCheck.Verdict.Stopped>(check(link, example))
    }

    @Test
    fun aLineTheMapperTaughtIsFollowedFromItsOwnWordsAndKeepsItsOwnProof() {
        // The Mapper's words for a line ("activate its effect", "Field: A · Set: B · GY: C") are read and followed: the two
        // proofs agree. Its own proof, its moves played again, is never replaced by a reading of its words.
        for (hand in listOf(listOf(NET), listOf(NET, WALL))) {
            val deal = MapDeal(hand)
            val end = MapSearch(kit).map(deal.table(pond.main, emptyList(), kit)).ends.first { SAGE in it.cards.monsters }
            val taught = MapLine.of(deal, end)
            val draft = assertIs<PlaybookEdits.Draft>(MapperLines.draft(BoardEntry(end.key, end.cards, end.traits, listOf(taught), run = 1), taught, ::name))
            val added = PlaybookEdits.add(Playbook("pond"), listOf(draft), now = 1)
            val play = added.book.entry(added.changed.single())!!
            if (WALL in hand) assertTrue("Set: Pond Wall" in play.endBoard, play.endBoard)
            val v = assertIs<LineCheck.Verdict.Verified>(check(play), "${play.steps} → ${play.endBoard}")
            val proven = play.copy(check = MapperLines.check(play, taught, "lib", at = 2))
            val book = Playbook("pond", listOf(proven), next = 2)
            val again = LineCheck.apply(book, proven.id, LinePrint.of(proven), v, LineCheck.check(proven, v, "p", 3, ::name))
            assertEquals(Check.MAPPER, again.book.entry(proven.id)!!.check!!.tool)
            assertEquals(proven, LineCheck.apply(book, proven.id, LinePrint.of(proven), LineCheck.Verdict.Stopped(0, "x"), null).book.entry(proven.id))
        }
    }

    @Test
    fun aNameTheDeckDoesNotHoldOrNoCardHasIsSaid() {
        val elsewhere = line(listOf("Example Scout"), listOf("Example Scout" to "Normal Summon"), "Example Scout on the field")
        assertEquals(-1, assertIs<LineCheck.Verdict.Stopped>(check(elsewhere)).at)
        val nickname = line(listOf("Sage"), listOf("Sage" to "Normal Summon"), "Pond Sage on the field")
        assertTrue(assertIs<LineCheck.Verdict.Unread>(check(nickname)).words.any { "Sage" in it })
        val decision = netCaller.copy(kind = Play.Kind.DECISION)
        assertIs<LineCheck.Verdict.Unread>(check(decision))
    }

    @Test
    fun theEndBoardIsReadClauseByClauseOrNotAtAll() {
        val names = mapOf(CALLER to "Pond Caller", NET to "Pond Net", SAGE to "Pond Sage", FROG to "Pond Frog", WALL to "Pond Wall")
        val monsters = setOf(SAGE, FROG)
        fun read(board: String) = LineRead.read(line(emptyList(), emptyList(), board), names, byName) { it in monsters }
        fun cards(board: String) = read(board).also { assertTrue(it.unread.isEmpty(), "$board: ${it.unread}") }.board.toSet()
        assertEquals(
            setOf(
                LineRead.BoardCard(SAGE, LineRead.Where.FIELD), LineRead.BoardCard(FROG, LineRead.Where.FIELD),
                LineRead.BoardCard(CALLER, LineRead.Where.GY), LineRead.BoardCard(WALL, LineRead.Where.SET),
            ),
            cards("Pond Sage, Pond Frog on the field; Pond Caller in GY; set Pond Wall"),
        )
        assertEquals(setOf(LineRead.BoardCard(SAGE, LineRead.Where.FIELD, 2)), cards("2 Pond Sage"))
        assertEquals(setOf(LineRead.BoardCard(SAGE, LineRead.Where.FIELD, 2)), cards("Pond Sage x2 on the field"))
        assertEquals(setOf(LineRead.BoardCard(CALLER, LineRead.Where.GY), LineRead.BoardCard(NET, LineRead.Where.GY)), cards("GY: Pond Caller, Pond Net"))
        assertEquals(setOf(LineRead.BoardCard(SAGE, LineRead.Where.FIELD), LineRead.BoardCard(WALL, LineRead.Where.SET)), cards("Pond Sage and set Pond Wall."))
        // The Mapper's own words for a board.
        assertEquals(
            setOf(LineRead.BoardCard(SAGE, LineRead.Where.FIELD), LineRead.BoardCard(WALL, LineRead.Where.SET), LineRead.BoardCard(CALLER, LineRead.Where.GY)),
            cards("Field: Pond Sage · Set: Pond Wall · GY: Pond Caller"),
        )
        // What it cannot hold the board to is never left out: the clause is not read.
        listOf("Pond Wall", "Pond Sage with 2 materials", "Pond Sage and a set card", "GY: Pond Caller, Pond Sage on the field", "3 interruptions")
            .forEach { assertTrue(read(it).unread.isNotEmpty(), "“$it” was read as ${read(it).board}") }
        // A step's verb only when its words say one plainly.
        assertEquals(LineRead.Verb.NORMAL_SUMMON, LineRead.verb("Normal Summon it"))
        assertEquals(LineRead.Verb.SYNCHRO, LineRead.verb("Synchro Summon Paladin using both"))
        assertEquals(LineRead.Verb.SET, LineRead.verb("Set"))
        assertNull(LineRead.verb("Special Summon it from the hand"))
        assertNull(LineRead.verb("Normal Summon, then Link Summon with it"))
        assertEquals(LineRead.Verb.ACTIVATE, LineRead.verb("activate its effect"))
        assertNull(LineRead.verb("Normal Summon it, then activate its effect"))
    }

    @Test
    fun aCardArrivingIsNeverItsEffectActivated() {
        // Pond Sage comes to the field by Caller's resolution; its effect, a negation, has nothing to answer on its own turn.
        val p = line(
            listOf("Pond Caller"),
            listOf("Pond Caller" to "activate: Special Summon Pond Sage", "Pond Sage" to "activate its effect: negate an activation"),
            "Pond Sage on the field",
        )
        assertEquals(1, assertIs<LineCheck.Verdict.Stopped>(check(p)).at)
        // Said as what happens to it, the same step is its arrival.
        assertIs<LineCheck.Verdict.Verified>(check(p.copy(steps = listOf(Step("Pond Caller", "activate"), Step("Pond Sage", "Special Summoned from the Deck")))))
    }
}
