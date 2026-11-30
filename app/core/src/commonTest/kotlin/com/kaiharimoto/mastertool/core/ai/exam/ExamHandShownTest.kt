package com.kaiharimoto.mastertool.core.ai.exam

import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Wave 1 (2026-11), the exam's fixes: the position shows the author's hand as far as the record does, graded on the first
 * play, the order and what was kept; sittings of two versions never mix; the control; and changes tested, not read off.
 */
class ExamHandShownTest {
    // Joe's cards are 1000…1039 and his Extra Deck 1040…1054; Ann's 2000… and 2040…. Ann goes first.
    private val replay = """
        {"player1":{"username":"Joe","start":1000,"main_total":40,"extra_total":15},
         "player2":{"username":"Ann","start":2000,"main_total":40,"extra_total":15},
         "plays":[
          {"play":"Start turn","username":"Ann"},
          {"play":"Enter M1","username":"Ann"},
          {"play":"Set ST","username":"Ann","id":2005,"zone":"S-2","card":{"name":"Infinite Impermanence"},"log":{"public_log":"Set a card in S-2","private_log":"Set \"Infinite Impermanence\" in S-2"}},
          {"play":"Normal Summon","username":"Ann","id":2001,"zone":"M-3","card":{"name":"Snake-Eye Ash"},"log":{"public_log":"Normal Summoned \"Snake-Eye Ash\""}},
          {"play":"End turn","username":"Ann"},
          {"play":"Start turn","username":"Joe"},
          {"play":"Enter DP","username":"Joe"},
          {"play":"Draw card","username":"Joe","id":1010,"card":{"name":"Branded Fusion"},"log":{"public_log":"Drew a card","private_log":"Drew \"Branded Fusion\""}},
          {"play":"Enter M1","username":"Joe"},
          {"play":"Duel message","username":"Joe","message":"Imperm is likely, so I bait it first"},
          {"play":"Normal Summon","username":"Joe","id":1003,"zone":"M-1","card":{"name":"Aluber the Jester of Despia"},"log":{"public_log":"Normal Summoned \"Aluber the Jester of Despia\""}},
          {"play":"Activate ST","username":"Joe","id":1010,"zone":"S-1","card":{"name":"Branded Fusion"},"log":{"public_log":"Activated \"Branded Fusion\""}},
          {"play":"End turn","username":"Joe"},
          {"play":"Start turn","username":"Ann"},
          {"play":"Enter DP","username":"Ann"},
          {"play":"Draw card","username":"Ann","id":2011,"log":{"public_log":"Drew a card"}},
          {"play":"End turn","username":"Ann"},
          {"play":"Start turn","username":"Joe"},
          {"play":"Enter DP","username":"Joe"},
          {"play":"Draw card","username":"Joe","id":1011,"log":{"public_log":"Drew a card"}},
          {"play":"Enter M1","username":"Joe"},
          {"play":"Normal Summon","username":"Joe","id":1004,"zone":"M-2","card":{"name":"Fallen of Albaz"},"log":{"public_log":"Normal Summoned \"Fallen of Albaz\""}},
          {"play":"To GY","username":"Joe","id":1020,"card":{"name":"Fusion Deployment"}},
          {"play":"End turn","username":"Joe"}
         ]}
    """.trimIndent()

    private fun points() = AuthorExam.points(3, assertNotNull(DbReplays.parse(replay)), "Joe", replay)

    @Test
    fun thePositionShowsTheHandTheRecordIsSureOfAndNothingHidden() {
        val ps = points()
        assertEquals(listOf("r3-g1-t2", "r3-g1-t4"), ps.map { it.id })
        val p = ps.first()
        // The hand as the first play is made: the two dealt cards the record shows played from it, the card drawn, and the
        // rest counted. Fusion Deployment was dealt only to fill the hand out (first seen sent to the GY with no words): the
        // record names it later but never says it was held, so it is counted, never named.
        val hand = assertNotNull(p.hand)
        assertEquals(setOf("Aluber the Jester of Despia", "Fallen of Albaz", "Branded Fusion"), hand.named.toSet())
        assertEquals(3, hand.unshown)
        assertTrue("Your hand: " in p.context && "3 cards the record never shows" in p.context, p.context)
        assertTrue("Aluber the Jester of Despia" in p.context, p.context)
        assertFalse("Fusion Deployment" in p.context, p.context)
        // The other player's Set card is "a set card", whatever the record names with hindsight; their face-up monster is
        // named; their hand is a count.
        assertFalse("Infinite Impermanence" in p.context, p.context)
        assertTrue("a set card in S2" in p.context, p.context)
        assertTrue("Snake-Eye Ash in M3" in p.context, p.context)
        assertTrue("Ann holds 3 cards" in p.context, p.context)
        assertTrue("Life points: you 8000, Ann 8000" in p.context, p.context)
        // The table stands at the end, where a long duel's cut never reaches; the turn's own plays are not in it.
        assertTrue(p.context.trimEnd().endsWith("What do you play?"), p.context)
        assertFalse("Normal Summoned \"Aluber" in p.context, p.context)
        // Every card of the turn is kept for what was held back, not only the answer key's.
        assertEquals(listOf("Aluber the Jester of Despia", "Branded Fusion"), p.played)
        // Two turns on: the card drawn with no face shown is counted; the filler still is.
        val later = ps[1]
        assertEquals(listOf("Fallen of Albaz"), assertNotNull(later.hand).named)
        assertEquals(4, later.hand!!.unshown)
        assertTrue("Aluber the Jester of Despia in M1" in later.context, later.context)
        assertTrue("Ann holds 4 cards" in later.context, later.context)
    }

    @Test
    fun aLaterGameIsReadOnItsOwnDeal() {
        // Game 2 is dealt from the numbers "Begin next duel" carries: its position's hand is that game's, never game 1's.
        val more = """
            {"play":"Begin next duel","username":"Ann","player1":{"username":"Joe","start":3000,"main_total":40,"extra_total":15},
             "player2":{"username":"Ann","start":4000,"main_total":40,"extra_total":15}},
            {"play":"Start turn","username":"Joe"},
            {"play":"Enter M1","username":"Joe"},
            {"play":"Normal Summon","username":"Joe","id":3007,"zone":"M-1","card":{"name":"Tri-Brigade Kerass"},"log":{"public_log":"Normal Summoned \"Tri-Brigade Kerass\""}},
            {"play":"End turn","username":"Joe"}
        """.trimIndent()
        val two = replay.trimEnd().removeSuffix("]}").trimEnd() + ",\n" + more + "\n]}"
        assertNotNull(DbReplays.parse(two))
        val ps = AuthorExam.points(3, assertNotNull(DbReplays.parse(two)), "Joe", two)
        assertEquals(listOf("r3-g1-t2", "r3-g1-t4", "r3-g2-t1"), ps.map { it.id })
        val p = ps.last()
        val hand = assertNotNull(p.hand)
        assertEquals(listOf("Tri-Brigade Kerass"), hand.named)
        assertEquals(4, hand.unshown)
        assertFalse("Aluber the Jester of Despia" in p.context.substringAfter("Now:"), p.context)
        assertTrue("Ann holds 5 cards" in p.context, p.context)
        assertTrue("Your field: nothing." in p.context, p.context)
    }

    @Test
    fun aRecordThatCannotSayShowsNoHandAndSaysSo() {
        // Without the document, or without DuelingBook's card numbers, there is no hand to read: said, never guessed.
        val r = assertNotNull(DbReplays.parse(replay))
        val bare = AuthorExam.points(3, r, "Joe").first()
        assertNull(bare.hand)
        assertTrue("Your hand: the record does not show it" in bare.context, bare.context)
        val unnumbered = replay.replace(""","start":1000,"main_total":40,"extra_total":15""", "").replace(""","start":2000,"main_total":40,"extra_total":15""", "")
        assertNull(AuthorExam.points(3, assertNotNull(DbReplays.parse(unnumbered)), "Joe", unnumbered).first().hand)
        // A play read from the duel's logs has no place in the document.
        assertNull(ExamTable.of(replay, "Joe")!!.at(-1))
    }

    @Test
    fun gradedOnTheFirstPlayTheOrderAndWhatWasKept() {
        val p = points().first()
        val hand = p.hand!!.named
        // The author's own turn: first play, order and every card kept.
        val same = AuthorExam.grade(p.cards, listOf("Aluber the Jester of Despia", "Branded Fusion"), hand, p.played)
        assertTrue(same.first)
        assertEquals(1.0, same.order)
        assertEquals(1.0, same.heldBack)
        // Listing the whole hand holds every card the author played (recall 1) — and is caught: the order and what was kept.
        val dump = AuthorExam.grade(p.cards, listOf("Branded Fusion", "Aluber the Jester of Despia", "Fallen of Albaz"), hand, p.played)
        assertFalse(dump.first)
        assertEquals(1.0, dump.recall)
        assertEquals(0.0, dump.order)
        assertEquals(0.0, dump.heldBack)
        // One card in common has no order to agree on; a hand not shown has nothing to keep; an answer naming no card keeps
        // everything by playing nothing, and is not counted as keeping well.
        assertNull(AuthorExam.grade(p.cards, listOf("Aluber the Jester of Despia"), hand, p.played).order)
        assertNull(AuthorExam.grade(p.cards, listOf("Aluber the Jester of Despia"), null, p.played).heldBack)
        assertNull(AuthorExam.grade(p.cards, emptyList(), hand, p.played).heldBack)
        // A card played after the answer key's six was not kept: playing it is never charged.
        val six = listOf("A", "B", "C", "D", "E", "F")
        assertEquals(1.0, AuthorExam.grade(six, listOf("A", "X"), listOf("A", "X", "Y"), six + "X").heldBack)
        assertEquals(0.5, AuthorExam.grade(six, listOf("A", "X"), listOf("A", "X", "Y")).heldBack)
        // Kendall's concordance over the cards both played.
        assertEquals(2.0 / 3, AuthorExam.order(listOf("A", "B", "C"), listOf("a", "C", "b"))!!, 1e-9)
        // The old grade reads as it did.
        val old = AuthorExam.grade(p.cards, listOf("aluber the jester of despia", "Branded Fusion", "Albion"))
        assertTrue(old.first)
        assertEquals(2.0 / 3, old.precision, 1e-9)
    }

    private fun answer(id: String, first: Boolean, missed: Boolean = false) =
        ExamAnswer(id, 1, 1, 1, listOf("A"), if (missed) emptyList() else listOf(if (first) "A" else "B"), first = first, missed = missed)

    @Test
    fun aChangeIsCalledOnlyPastNoise() {
        val ids = (1..10).map { "r$it-g1-t1" }
        val then = ExamRun(1, "d1", course = "c1", version = ExamRun.VERSION, answers = ids.mapIndexed { i, id -> answer(id, i < 3) })
        val now = ExamRun(2, "d1", course = "c1", version = ExamRun.VERSION, answers = ids.map { answer(it, true) })
        val pair = ExamPairs.of(then, now)
        assertEquals(10, pair.shared)
        assertEquals(3, pair.both)
        assertEquals(7, pair.onlyB)
        assertEquals(0, pair.onlyA)
        assertEquals(PairedMath.mcnemar(0, 7), pair.p, 1e-12)
        assertEquals(2.0 / 128, pair.p, 1e-12)
        assertFalse(pair.withinNoise)
        assertTrue(pair.call().startsWith("better beyond noise"), pair.call())
        // Three better and one worse is chance as often as not.
        val small = ExamPairs.of(
            ExamRun(1, "d1", version = 2, answers = ids.take(4).mapIndexed { i, id -> answer(id, i == 0) }),
            ExamRun(2, "d1", version = 2, answers = ids.take(4).mapIndexed { i, id -> answer(id, i != 0) }),
        )
        assertEquals(0.625, small.p, 1e-12)
        assertTrue(small.withinNoise && small.call().startsWith("within noise"), small.call())
        // A missed answer counts as wrong, whatever it holds.
        val missed = ExamPairs.of(ExamRun(1, "d1", answers = listOf(answer("x", true))), ExamRun(2, "d1", answers = listOf(answer("x", true, missed = true))))
        assertEquals(1, missed.onlyA)
        // Said in the comparison, with the percentages as before.
        val words = ExamLog.compare(now, then)
        assertTrue("On the 10 positions both asked: 100% now, 30% last time" in words && "better beyond noise" in words, words)
        assertTrue("no position changed" in ExamLog.compare(now, now), ExamLog.compare(now, now))
    }

    @Test
    fun sittingsOfTwoVersionsNeverMix() {
        val old = ExamRun(1, "d1", course = "c1", model = "m", effort = "high", playbook = 3, guide = 900, answers = listOf(answer("r1-g1-t2", true)))
        assertEquals(ExamRun.FIRST, old.version)
        // A sitting of the first exam is never gone on from by this one: said in words, and begun again.
        assertTrue(ExamLog.resume(old, "d1", "m", "high", listOf("r1-g1-t2"), "c1", 3, 900, ExamRun.VERSION, false).isEmpty())
        val why = assertNotNull(ExamLog.afresh(old, "d1", "m", "high", "c1", 3, 900, ExamRun.VERSION, false))
        assertTrue("never showed the hand" in why, why)
        val now = old.copy(version = ExamRun.VERSION)
        assertEquals(1, ExamLog.resume(now, "d1", "m", "high", listOf("r1-g1-t2"), "c1", 3, 900, ExamRun.VERSION, false).size)
        assertNull(ExamLog.afresh(now, "d1", "m", "high", "c1", 3, 900, ExamRun.VERSION, false))
        // Nor compared: two versions asked different questions.
        val words = ExamLog.compare(now, old)
        assertTrue("do not compare" in words && "never showed the hand" in words, words)
        assertFalse("now," in words, words)
        // Read back as written, the version kept; the first exam's words as they were.
        assertEquals(now, ExamLog.read(ExamLog.write(listOf(now))).single())
        assertTrue(old.words().startsWith("Played the author's first play in 1 of 1 turns"), old.words())
    }

    @Test
    fun theControlSitsApartAndTheLearnedSittingIsHeldAgainstIt() {
        // Its own sitting file, nothing learned in its brief, the cards and the rules alone.
        assertEquals("exams/d1.c1.control.sitting.json", ExamLog.sitting("d1", "c1", control = true))
        assertEquals("exams/d1.c1.sitting.json", ExamLog.sitting("d1", "c1"))
        assertEquals(setOf("card_info", "rulings"), ExamBrief.toolsFor(control = true))
        assertTrue("playbook_search" in ExamBrief.toolsFor(control = false))
        val brief = ExamBrief.system("Ai", "soul", "Despia", "- secret line of the guide", control = true)
        assertFalse("secret line" in brief || "playbook_search" in brief, brief)
        assertTrue("control" in brief, brief)
        assertTrue("secret line" in ExamBrief.system("Ai", "soul", "Despia", "- secret line of the guide"))
        // A learned sitting never goes on from a control's answers, nor the control from a learned one's.
        val control = ExamRun(1, "d1", course = "c1", model = "m", effort = "high", version = ExamRun.VERSION, control = true, answers = listOf(answer("a", false), answer("b", false)))
        assertTrue(ExamLog.resume(control, "d1", "m", "high", listOf("a"), "c1", 0, 0, ExamRun.VERSION, control = false).isEmpty())
        assertEquals(1, ExamLog.resume(control, "d1", "m", "high", listOf("a"), "c1", 0, 0, ExamRun.VERSION, control = true).size)
        // The comparison says what was learned against nothing learned, on the positions both asked.
        val learned = ExamRun(2, "d1", course = "c1", model = "m", effort = "high", playbook = 40, guide = 9000, version = ExamRun.VERSION, answers = listOf(answer("a", true), answer("b", false), answer("c", true)))
        val words = ExamLog.compare(learned, null, control)
        assertTrue("Against the control on the 2 positions both asked: 50% with what it learned, 0% with nothing — within noise" in words, words)
        assertTrue(control.words().startsWith("With nothing learned (the control)"), control.words())
        // Every sitting of this exam says how many of its positions the record showed the hand for: never silent.
        assertTrue("the record showed the hand in 0 of 2" in control.words(), control.words())
        val shown = learned.copy(answers = learned.answers.mapIndexed { i, a -> if (i == 0) a.copy(hand = listOf("A", "D"), heldBack = 1.0) else a })
        assertEquals(1, shown.handShown)
        assertTrue("the record showed the hand in 1 of 3" in shown.words() && "kept 100% of the cards the author kept in hand (1 turn)" in shown.words(), shown.words())
        // From the control's side, the same reading.
        assertTrue("Against the control on the 2 positions both asked" in ExamLog.compare(control, null, learned))
        // A control of the other version is said not to compare.
        assertTrue("do not compare" in ExamLog.compare(learned, null, control.copy(version = ExamRun.FIRST)))
    }
}
