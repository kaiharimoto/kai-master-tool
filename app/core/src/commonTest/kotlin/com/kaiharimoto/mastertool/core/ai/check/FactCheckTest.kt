package com.kaiharimoto.mastertool.core.ai.check

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.check.FactCheck.Verdict
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The fact-check pass (1.0.58): what is worth checking, what the checker is told, what it said. */
class FactCheckTest {
    @Test
    fun answersWithCardsOrRulingsAreChecked() {
        assertFalse(FactCheck.worthChecking("Sure, done."))
        assertTrue(FactCheck.worthChecking("Side in [[Infinite Impermanence]] going second: it negates their first effect monster, and it can be activated from the hand if you control no cards."))
        assertTrue(FactCheck.worthChecking("You can chain it in response to their Special Summon, but it misses the timing if it is an 'if' effect that resolves earlier in the chain."))
        assertFalse(FactCheck.worthChecking("I think the deck looks fun and you should enjoy playing it at your locals this weekend, whatever happens there."))
    }

    /** B1397: under a plan's app the answers a check would have been made of say that none was. */
    @Test
    fun anAnswerNothingCheckedSaysSo() {
        val claims = "Side in [[Paper Lantern]] going second: it answers their first monster, and it can be used from the hand if you control no cards of your own."
        val turns = listOf(
            ChatTurn.user("What do I side?"), ChatTurn.assistant("I will look at [[Paper Lantern]]. $claims"), ChatTurn.assistant(claims),
            ChatTurn.user("Thanks."), ChatTurn.assistant("Any time."),
            ChatTurn.user("And going first?"), ChatTurn.assistant(claims),
        )
        assertEquals(listOf(2, 6), FactCheck.notRun(turns, emptyList(), running = false, table = false).map { it.turn })
        assertEquals(listOf(2), FactCheck.notRun(turns, emptyList(), running = true, table = false).map { it.turn }, "one still written is no answer yet")
        val kept = FactCheck.Check(2, listOf(FactCheck.Claim("It answers it", Verdict.OK)))
        assertEquals(listOf(6), FactCheck.notRun(turns, listOf(kept), running = false, table = false).map { it.turn })
        val none = FactCheck.notRun(turns, emptyList(), running = false, table = false).first()
        assertTrue(none.notRun && !kept.notRun)
        assertEquals(FactCheck.NOT_RUN, FactCheck.summary(none))
        // At the table a button's cue is no question of the person's, so its answer is Ai's play.
        val coach = "You should attack first here: it is the better play, since they cannot respond to it, and the other way loses the chance of lethal this turn."
        val table = listOf(ChatTurn.user("Your move.").copy(by = "app:cue"), ChatTurn.assistant(coach), ChatTurn.user("What would you do?"), ChatTurn.assistant(coach))
        assertEquals(listOf(3), FactCheck.notRun(table, emptyList(), running = false, table = true).map { it.turn })
    }

    @Test
    fun theCheckerSeesTheCardsText() {
        val brief = FactCheck.brief("Ash negates searches.", listOf("Ash Blossom & Joyous Spring" to "When a card or effect is activated that includes...\nQuick"))
        assertTrue("<answer>\nAsh negates searches.\n</answer>" in brief)
        assertTrue("- Ash Blossom & Joyous Spring: When a card or effect is activated that includes... Quick" in brief)
    }

    @Test
    fun theCheckersAnswerIsReadForgivingly() {
        val said = """
            Here is my check:
            ```json
            {"claims": [
              {"claim": "Ash negates searches", "verdict": "ok", "source": "card_info"},
              {"claim": "Impermanence can be activated from the hand at any time", "verdict": "Wrong", "correction": "only if you control no cards", "source": "card text"},
              {"claim": "Nibiru needs five summons", "verdict": "maybe"},
              {"verdict": "ok"}
            ]}
            ```
        """.trimIndent()
        val claims = FactCheck.parse(said)
        assertEquals(listOf(Verdict.OK, Verdict.WRONG, Verdict.UNSURE), claims.map { it.verdict })
        assertEquals("only if you control no cards", claims[1].correction)
        assertTrue(FactCheck.parse("no json here").isEmpty())
        assertTrue(FactCheck.parse("{broken").isEmpty())
    }

    @Test
    fun theLineUnderTheAnswerSaysWhatTheCheckFound() {
        val ok = FactCheck.Check(3, listOf(FactCheck.Claim("a", Verdict.OK), FactCheck.Claim("b", Verdict.OK)))
        assertEquals("Checked 2 claims against the card text", FactCheck.summary(ok))
        val unsure = ok.copy(claims = ok.claims + FactCheck.Claim("c", Verdict.UNSURE))
        assertEquals("Checked 3 claims against the card text · 1 could not be confirmed", FactCheck.summary(unsure))
        val wrong = ok.copy(claims = listOf(FactCheck.Claim("Impermanence from hand any time", Verdict.WRONG, "only with no cards", "card text")))
        assertEquals("1 of 1 claim was wrong — corrected below", FactCheck.summary(wrong))
        assertEquals("1 of 2 claims was wrong — corrected below", FactCheck.summary(wrong.copy(claims = wrong.claims + FactCheck.Claim("b", Verdict.OK))))
        val correction = FactCheck.correction(wrong)
        assertTrue("Impermanence from hand any time — in fact: only with no cards (card text)" in correction)
        assertTrue("**Correction:**" in correction)
    }

    @Test
    fun checksTravelWithTheConversationAndOldOnesReadWithout() {
        val s = AiSession("s", checks = listOf(FactCheck.Check(1, listOf(FactCheck.Claim("x", Verdict.OK)))))
        val json = Json { ignoreUnknownKeys = true }
        val back = json.decodeFromString(AiSession.serializer(), json.encodeToString(AiSession.serializer(), s))
        assertEquals(s.checks, back.checks)
        assertTrue(json.decodeFromString(AiSession.serializer(), """{"id":"old"}""").checks.isEmpty())
    }

    @Test
    fun coachingAtTheTableIsCheckedAndAnOpinionIsNeverOk() {
        assertTrue(FactCheck.worthCheckingCoach("You should have attacked with the Knight first: it was lethal, and their set card could not negate an attack, so the better line was the Battle Phase before Main Phase 2."))
        assertFalse(FactCheck.worthCheckingCoach("Nice game!"))
        val said = """{"claims": [
            {"claim": "Attacking first was lethal", "verdict": "ok", "kind": "fact", "source": "duel_search"},
            {"claim": "They are likely holding a hand trap", "verdict": "ok", "kind": "opinion"},
            {"claim": "Knight can attack twice", "verdict": "wrong", "correction": "once", "source": "card_info"}
        ]}"""
        val claims = FactCheck.parse(said)
        assertEquals(FactCheck.OPINION, claims[1].kind)
        assertEquals(Verdict.UNSURE, claims[1].verdict)
        // Grounding leaves an opinion as it is, and holds the fact to what was looked up.
        val grounded = FactCheck.ground(claims, looked = listOf("Battle Phase: lethal"), cardText = emptyList())
        assertEquals(Verdict.OK, grounded[0].verdict)
        assertTrue(grounded[1].opinion)
        val check = FactCheck.Check(3, grounded)
        assertEquals(1, check.opinions.size)
        assertTrue(check.unsure.isEmpty())
        assertEquals(
            "1 of 2 claims was wrong — corrected below · 1 is opinion, unchecked",
            FactCheck.summary(check, FactCheck.AGAINST_TABLE),
        )
        assertEquals(
            "Checked 1 claim against the table, the rules and the search · 1 is opinion, unchecked",
            FactCheck.summary(FactCheck.Check(3, grounded.take(2)), FactCheck.AGAINST_TABLE),
        )
        assertEquals("Nothing in it could be checked · 1 is opinion, unchecked", FactCheck.summary(FactCheck.Check(3, listOf(grounded[1]))))
        assertTrue("Move nothing on the table" in FactCheck.correction(check, table = true))
        assertFalse("Move nothing" in FactCheck.correction(check))
        // A check written before F.2 has no kind: every claim a fact.
        val old = Json { ignoreUnknownKeys = true }.decodeFromString(FactCheck.Check.serializer(), """{"turn":1,"claims":[{"claim":"a","verdict":"OK"}]}""")
        assertTrue(!old.claims.single().opinion)
    }

    @Test
    fun aPassThatRanOutOfStepsListsWhatItNeverReachedAndOksNoneOfIt() {
        val reply = "Open [[Pot of Greed]] first.\n\n- With 3 copies you see one in five cards about 34% of the time.\n" +
            "| Card | Odds |\n|---|---|\n| [[Raigeki]] | 18% |\nPlay it before you set anything. Have fun!"
        // It finished one claim before its steps ran out: that verdict stands.
        val done = FactCheck.Claim("one in five cards about 34% of the time", Verdict.OK, source = "hand_odds")
        val claims = FactCheck.unfinished(reply, listOf(done))
        assertEquals(done, claims.first())
        val unchecked = claims.drop(1)
        assertTrue(unchecked.isNotEmpty() && unchecked.all { !it.checked && it.verdict == Verdict.UNSURE && it.source == FactCheck.UNCHECKED }, claims.toString())
        // Every other sentence with a card or a number is listed; the covered one, the table's rule and plain words are not.
        assertTrue(unchecked.any { it.claim == "Open [[Pot of Greed]] first." }, unchecked.toString())
        assertTrue(unchecked.any { "[[Raigeki]]" in it.claim && "18%" in it.claim }, unchecked.toString())
        assertTrue(unchecked.none { "34%" in it.claim || "Have fun" in it.claim || it.claim.startsWith("---") }, unchecked.toString())

        val check = FactCheck.Check(3, claims, complete = false)
        assertEquals(unchecked.size, check.unchecked.size)
        assertTrue(check.unsure.isEmpty(), "an unchecked claim is not one that could not be confirmed")
        assertEquals("Checked 1 claim against the card text · the check ran out of steps: ${unchecked.size} unchecked", FactCheck.summary(check))

        // Nothing finished and nothing to list: the rest of the answer is said unchecked, never silence.
        val none = FactCheck.Check(3, FactCheck.unfinished("Sounds good, enjoy the event this weekend!", emptyList()), complete = false)
        assertEquals("The check ran out of steps before it checked anything · the rest unchecked", FactCheck.summary(none))
        // A long answer lists at most UNCHECKED_MAX, and counts the rest.
        val long = (1..20).joinToString(" ") { "Draw [[Card $it]] on turn $it." }
        val many = FactCheck.unfinished(long, emptyList())
        assertEquals(FactCheck.UNCHECKED_MAX + 1, many.size)
        assertEquals("8 more sentences of the answer", many.last().claim)
        // A complete pass reads as it always did.
        assertEquals("Checked 1 claim against the card text", FactCheck.summary(FactCheck.Check(3, listOf(done))))
    }
}
