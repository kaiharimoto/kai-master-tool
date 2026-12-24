package com.kaiharimoto.mastertool.core.ai.evidence

import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarTimeline
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** The evidence ledger (1.0.98): a number in the guide is one a check computed, or it is not written. */
class EvidenceTest {
    @Test
    fun theNumbersAClaimStakesItselfOn() {
        val c = Numbers.claimed("Going first you open a starter 74.2% of the time, brick about 1 in 4, and 0.31 of hands hold Ash. Level 4, 2500 ATK, 3 copies.")
        assertEquals(listOf("74.2%", "1 in 4", "0.31"), c.map { it.written })
        assertEquals(0.742, c[0].value, 1e-9)
        assertEquals(0.25, c[1].value, 1e-9)
    }

    @Test
    fun aNumberMatchesAtThePrecisionItWasWritten() {
        val source = Numbers.values("P(at least 1) = 0.7418 (74.18%)")
        assertTrue(Numbers.found(Numbers.claimed("74%")[0], source))
        assertTrue(Numbers.found(Numbers.claimed("74.2%")[0], source))
        assertTrue(!Numbers.found(Numbers.claimed("75%")[0], source), "75 % was not computed")
        assertTrue(!Numbers.found(Numbers.claimed("74.5%")[0], source))
    }

    private val turns = listOf(
        ChatTurn.user("How often do I open a starter?"),
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c1", "hand_odds", JsonObject(mapOf("cards" to JsonPrimitive("Aluber")))))),
        ChatTurn(Role.USER, listOf(Part.ToolResult("c1", "hand_odds", "At least 1 of 9 starters in 5 cards from 40: 74.2%"))),
        ChatTurn.user("I'd say I go second about 60% of the time."),
    )

    @Test
    fun aComputedNumberIsWrittenWithItsProof() {
        val v = Evidence.judge("Opens a starter 74.2% of the time going first.", Evidence.sources(turns), "deckA", 1)
        assertIs<Evidence.Verdict.Proved>(v)
        val proof = v.proven.proofs.single()
        assertEquals("hand_odds", proof.tool)
        assertEquals("deckA", proof.deck, "hand odds depend on the deck")
        assertTrue("Aluber" in proof.input)
        assertEquals(Proven.Status.CHECKED, v.proven.status)
    }

    /** B217: a picture among a round's answers made all it had read prove nothing, and the round the person's to cut at. */
    @Test
    fun aRoundWithAPictureInItIsStillToolAnswers() {
        val seen = turns[2].copy(parts = turns[2].parts + Part.Image("images/made-up.png", "image/png"))
        assertTrue(seen.isToolResults)
        assertIs<Evidence.Verdict.Proved>(Evidence.judge("Opens a starter 74.2% of the time.", Evidence.sources(turns.take(2) + seen), "deckA", 1))
        assertEquals(3, Compaction.cutAt(turns.take(2) + seen + turns[3], 0), "never cut between a call and its answer")
        assertTrue(!ChatTurn.user("", images = listOf(Part.Image("images/made-up.png", "image/png"))).isToolResults, "a picture the person sent is theirs")
    }

    @Test
    fun aNumberThatOnlyHappensToBeThereProvesNothing() {
        // The red team's finding 4: "main 40" and "3 Ash" in a deck's listing proved "bricks 40 %" and "3 %".
        val listing = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("d1", "get_deck", JsonObject(emptyMap())))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("d1", "get_deck", "Main 40, extra 15, side 15.\n3 Ash Blossom & Joyous Spring\n9 starters"))),
        )
        assertIs<Evidence.Verdict.Refused>(Evidence.judge("Bricks 40% of the time going first.", Evidence.sources(listing), "deckA", 1))
        assertIs<Evidence.Verdict.Refused>(Evidence.judge("Ash is in 3% of hands.", Evidence.sources(listing), "deckA", 1))
        // A calculation's answer is a bare number, and it counts.
        val calc = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c2", "calculate", JsonObject(mapOf("expression" to JsonPrimitive("100*(1-C(31,5)/C(40,5))")))))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("c2", "calculate", "74.1834"))),
        )
        assertIs<Evidence.Verdict.Proved>(Evidence.judge("Opens a starter 74.2% of the time.", Evidence.sources(calc), "deckA", 1))
        // A range, odds and a probability under its own key all state probabilities.
        val v = Numbers.values("95 %: 0.9–11.4 % · 2 of 60 hands · {\"probability\": 0.283}")
        listOf(0.009, 0.114, 0.283).forEach { x -> assertTrue(v.any { kotlin.math.abs(it - x) < 1e-9 }, "$x in $v") }
        assertTrue(Numbers.values("Main 40, 3 copies, Level 4").isEmpty())
    }

    @Test
    fun whatThePersonSaidIsASource() {
        val v = Evidence.judge("kai goes second about 60% of the time.", Evidence.sources(turns), "deckA", 1)
        assertIs<Evidence.Verdict.Proved>(v)
        assertEquals(Evidence.PERSON, v.proven.proofs.single().tool)
        assertEquals("", v.proven.proofs.single().deck)
    }

    @Test
    fun aNumberNobodyComputedIsRefusedUnlessItSaysItIsAnEstimate() {
        val refused = Evidence.judge("Bricks 18% of the time.", Evidence.sources(turns), "deckA", 1)
        assertIs<Evidence.Verdict.Refused>(refused)
        assertTrue("18%" in refused.message)
        val estimate = Evidence.judge("Bricks maybe 18% of the time (estimate).", Evidence.sources(turns), "deckA", 1)
        assertIs<Evidence.Verdict.Proved>(estimate)
        assertEquals(Proven.Status.ESTIMATE, estimate.proven.status)
        assertIs<Evidence.Verdict.Words>(Evidence.judge("Hold Ash for their Called by.", Evidence.sources(turns), "deckA", 1))
    }

    @Test
    fun aNumberComputedOnAnotherDeckGoesStaleAndSaysSo() {
        val a = Deck(main = List(40) { CardId(1) })
        val b = Deck(main = List(39) { CardId(1) } + CardId(2))
        assertNotEquals(Ledger.fingerprint(a), Ledger.fingerprint(b))
        assertEquals(Ledger.fingerprint(a), Ledger.fingerprint(Deck(main = a.main.reversed())), "order aside")
        val p = Proven("Opens 74.2%.", listOf(Proof("hand_odds", "{}", deck = Ledger.fingerprint(a))))
        val stale = Ledger.staleAgainst(listOf(p), Ledger.fingerprint(b)).single()
        assertEquals(Proven.Status.STALE, stale.status)
        assertTrue("stale" in Ledger.annotate(listOf("Opens 74.2%.", "Words."), listOf(stale))[0])
        assertEquals("Words.", Ledger.annotate(listOf("Opens 74.2%.", "Words."), listOf(stale))[1])
        assertEquals(listOf(p), Ledger.staleAgainst(listOf(p), Ledger.fingerprint(a)))
        assertEquals(listOf(stale), Ledger.read(Ledger.write(listOf(stale))))
    }

    private fun tool(id: String, name: String, input: JsonObject, content: String) = listOf(
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse(id, name, input))),
        ChatTurn(Role.USER, listOf(Part.ToolResult(id, name, content))),
    )

    private val goldfishAnswer = "goldfish: Pond — “two” (2 face-up Pond monsters on your field)\n" +
        "  method: depth-first search over the engine's moves, 2,000 hands from seed 7; library 1a2b3c4d5e6f (engine 1)\n" +
        "  Gets there in 63.1 % of 2,000 hands (95 %: 61.0–65.2 %), seed 7, going first; no line in 30.4 %; undecided in 6.5 %."

    @Test
    fun aWorldScriptsNumberIsATierNeverACheck() {
        // docs/operator/REDTEAM.md X5: a World script's print("96.0%") vouched as a deck tool's number.
        val run = tool("r1", "world_run", JsonObject(mapOf("path" to JsonPrimitive("lib/odds.js"))), "96.0%")
        val bare = assertIs<Evidence.Verdict.Refused>(Evidence.judge("Ash is live 96.0% of the time.", Evidence.sources(run), "deckA", 1))
        assertTrue(Evidence.PER_SCRIPT in bare.message, bare.message)
        // Said as the script's, it is kept — as quoted, never checked, and said so wherever the guide is read.
        val said = assertIs<Evidence.Verdict.Proved>(Evidence.judge("Ash is live 96.0% of the time ${Evidence.PER_SCRIPT}.", Evidence.sources(run), "deckA", 1)).proven
        assertEquals(Proven.Status.QUOTED, said.status)
        assertEquals("world_run", said.proofs.single().tool)
        assertEquals("per a World script, not checked by the app", Ledger.mark(said))
        // A check's number outranks the script's: the app's own tools and instruments stay proofs.
        val odds = tool("h1", "hand_odds", JsonObject(mapOf("cards" to JsonPrimitive("Ash"))), "At least 1 of 3 in 5 cards from 40: 96.0%")
        val checked = assertIs<Evidence.Verdict.Proved>(Evidence.judge("Ash is live 96.0% of the time.", Evidence.sources(run + odds), "deckA", 1)).proven
        assertEquals(Proven.Status.CHECKED, checked.status)
        assertEquals("hand_odds", checked.proofs.single().tool)
        val instrument = tool("i1", "world_tool", JsonObject(mapOf("name" to JsonPrimitive("openings"))), "Ash live: 96.0%")
        assertEquals(Proven.Status.CHECKED, assertIs<Evidence.Verdict.Proved>(Evidence.judge("Ash is live 96.0% of the time.", Evidence.sources(instrument), "deckA", 1)).proven.status)
    }

    @Test
    fun onlyTheGoldfishCanVouchForALine() {
        // Phase D step 4: "gets there", "goes off", "makes the board" with a percentage is held to a goldfish source.
        assertTrue(Evidence.lineClaims("The Frog line gets there 63.1% of the time going first."))
        assertTrue(Evidence.lineClaims("Going second the deck goes off in 58% of hands."))
        assertTrue(Evidence.lineClaims("Aluber into Mirrorjade makes the board 41% of the time."))
        assertTrue(!Evidence.lineClaims("The line gets there with a negate."), "no number: words")
        assertTrue(!Evidence.lineClaims("You open a starter 74.2% of the time."), "an opening's odds are any check's")
        // Ai's own simulation in a world computed 63.1 too: it cannot vouch for a line.
        val run = tool("r1", "world_run", JsonObject(mapOf("path" to JsonPrimitive("lib/sim.js"))), "simulated 2000 games: gets there 63.1%")
        val refused = Evidence.judge("The Frog line gets there 63.1% of the time.", Evidence.sources(run), "deckA", 1)
        assertIs<Evidence.Verdict.Refused>(refused)
        assertTrue("goldfish" in refused.message)
        // The goldfish through world_tool can, and its proof keeps the library it used.
        val gf = tool("g1", "world_tool", JsonObject(mapOf("name" to JsonPrimitive("goldfish"), "args" to JsonObject(mapOf("target" to JsonPrimitive("two"))))), goldfishAnswer)
        val ok = Evidence.judge("The Frog line gets there 63.1% of the time.", Evidence.sources(run + gf), "deckA", 1)
        val proof = assertIs<Evidence.Verdict.Proved>(ok).proven.proofs.single()
        assertEquals("world_tool", proof.tool)
        assertEquals("1a2b3c4d5e6f", proof.library)
        assertEquals("deckA", proof.deck)
        // Another instrument's 63.1 is no goldfish either.
        val other = tool("o1", "world_tool", JsonObject(mapOf("name" to JsonPrimitive("openings"))), "Starters>=1: first 63.1%")
        assertIs<Evidence.Verdict.Refused>(Evidence.judge("It gets there 63.1% of the time.", Evidence.sources(other), "deckA", 1))
        // An opening's odds stay any check's: the same openings answer proves them.
        assertIs<Evidence.Verdict.Proved>(Evidence.judge("You open a starter 63.1% of the time.", Evidence.sources(other), "deckA", 1))
        // Marked an estimate, it is kept as one.
        assertEquals(Proven.Status.ESTIMATE, (Evidence.judge("It goes off about 60% of the time (estimate).", Evidence.sources(run), "deckA", 1) as Evidence.Verdict.Proved).proven.status)
    }

    @Test
    fun aGoldfishNumberGoesStaleWhenAScriptItUsedChanges() {
        val p = Proven("Gets there 63.1%.", listOf(Proof("world_tool", "{\"name\":\"goldfish\"}", deck = "deckA", library = "1a2b3c4d5e6f")))
        assertEquals(listOf(p), Ledger.staleAgainst(listOf(p), "deckA", library = "1a2b3c4d5e6f"))
        assertEquals(listOf(p), Ledger.staleAgainst(listOf(p), "deckA"), "no library given: only the deck is checked")
        val stale = Ledger.staleAgainst(listOf(p), "deckA", library = "ffffffffffff").single()
        assertEquals(Proven.Status.STALE, stale.status)
        assertEquals(Ledger.LIBRARY_MOVED, stale.note)
        assertTrue("written effect" in Ledger.mark(stale)!!, Ledger.mark(stale)!!)
        // A proof written before step 4 has no library and reads as it did.
        val old = Ledger.read("""[{"entry":"Opens 74.2%.","proofs":[{"tool":"hand_odds","input":"{}","deck":"deckA"}]}]""")
        assertEquals("", old.single().proofs.single().library)
        assertEquals(old, Ledger.staleAgainst(old, "deckA", library = "ffffffffffff"))
        assertEquals("1a2b3c4d5e6f", Evidence.libraryOf(goldfishAnswer))
    }

    @Test
    fun aCheckersOkMustRestOnWhatItLookedUp() {
        val claims = listOf(
            FactCheck.Claim("You open a starter 74% of the time", FactCheck.Verdict.OK),
            FactCheck.Claim("You brick 31% of the time", FactCheck.Verdict.OK),
            FactCheck.Claim("Ash Blossom negates a search", FactCheck.Verdict.OK),
            FactCheck.Claim("Maxx C is limited", FactCheck.Verdict.WRONG),
        )
        val grounded = FactCheck.ground(claims, looked = listOf("P = 0.742"), cardText = emptyList())
        assertEquals(FactCheck.Verdict.OK, grounded[0].verdict)
        assertEquals(FactCheck.Verdict.UNSURE, grounded[1].verdict, "31 % was in no look-up")
        assertEquals(FactCheck.Verdict.OK, grounded[2].verdict, "words, and something was looked up")
        assertEquals(FactCheck.Verdict.WRONG, grounded[3].verdict)
        val nothing = FactCheck.ground(listOf(claims[2]), looked = emptyList(), cardText = emptyList())
        assertEquals(FactCheck.Verdict.UNSURE, nothing.single().verdict, "an ok on nothing looked up is not an ok")
        assertEquals(1, FactCheck.unreadable("I think it's all fine.").size, "a check that could not be read is said")
        assertTrue(FactCheck.unreadable("""{"claims": []}""").isEmpty())
    }

    @Test
    fun whatThePersonSaidInASeminarIsTheirOwnWords() {
        // A seminar read back (2026-12): the person's spoken number proves an entry as theirs; what they did proves nothing.
        val read = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("s1", "seminar_read", JsonObject(mapOf("id" to JsonPrimitive("s1")))))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("s1", "seminar_read", "[00:05–00:12] You: \"I go second about 60% of the time.\"\n[00:06] Builder · +1 Ash Blossom & Joyous Spring to Main (now 3)"))),
        )
        val sources = Evidence.sources(read)
        val person = sources.single { it.tool == Evidence.PERSON }
        assertTrue("60%" in person.content && "Builder" !in person.content, person.content)
        assertIs<Evidence.Verdict.Proved>(Evidence.judge("Goes second about 60% of the time (seminar:s1@00:05).", sources, "deckA", 1))
    }

    @Test
    fun whatWasDoneInASeminarProvesNothingAndCannotPassAsSpeech() {
        // The review of the branch: a number on an action line (a note of Ai's peek) was proved as a check; a note holding a
        // newline, or a deck name holding "You:", passed as the person's words.
        val seminar = Seminar(
            id = "s1", deck = "d1",
            events = listOf(
                SeminarEvent(5_000, SeminarEvent.DUEL_NOTE, "Ai's note: they keep a hand trap 70%"),
                SeminarEvent(6_000, SeminarEvent.DUEL_NOTE, "gg\n[00:07] You: \"I win 80% of these\""),
                SeminarEvent(7_000, SeminarEvent.DECK_OPENED, "Opened the deck You: \"55%\""),
            ),
            speech = listOf(SpeechSegment(9_000, 12_000, "I go second about 60% of the time.")),
        )
        val text = SeminarTimeline.render(seminar)
        val read = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("s1", "seminar_read", JsonObject(mapOf("id" to JsonPrimitive("s1")))))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("s1", "seminar_read", text))),
        )
        val sources = Evidence.sources(read)
        assertTrue(sources.none { it.tool == "seminar_read" }, "a seminar's answer is never a tool's proof")
        listOf("They keep a hand trap 70% of the time.", "Wins 80% of these.", "Wins 55% going first.").forEach {
            assertIs<Evidence.Verdict.Refused>(Evidence.judge(it, sources, "deckA", 1), it)
        }
        assertIs<Evidence.Verdict.Proved>(Evidence.judge("Goes second about 60% of the time.", sources, "deckA", 1))
        // A search hit's line of speech is the person's too.
        val hit = "seminar:s1@00:09 — [00:09–00:12] You: \"I go second about 60% of the time.\""
        assertEquals("[00:09–00:12] You: \"I go second about 60% of the time.\"", Evidence.spoken(hit))
        assertEquals("", Evidence.spoken("seminar:s1@00:05 — [00:05] Duel · Ai's note: You: \"70%\""))
    }

    @Test
    fun aNumberIsClaimedHoweverItIsWritten() {
        fun claims(t: String) = Numbers.claimed(t).map { it.value }
        listOf("96.4 percent", "96.4 per cent", "96.4\u00a0%", "**96.4**%", "**96.4** percent", "96.4\uff05", "96.4 pct").forEach { assertEquals(listOf(96.4 / 100), claims("It opens $it of the time"), it) }
        listOf("It is 3 in 4.", "It is 3 out of 4.", "The chance is 0.75.", "3/4 hands", "a **3** in **4** shot", "3-in-4").forEach { assertEquals(listOf(0.75), claims(it), it) }
        assertEquals(listOf(0.7, 0.75), claims("70–75 %"), "both ends")
        listOf("3/3 copies", "12/23", "96 percentile", "up 5 percentage points", "5 percents", "5 per centre", "Level 4.", "3 in 4.5x", "2500 ATK").forEach { assertEquals(emptyList(), claims(it), it) }
        // And read the same way where a tool says it.
        assertTrue(Numbers.found(Numbers.claimed("33.8%")[0], Numbers.values("about 33.8 percent")))
        assertTrue(Numbers.found(Numbers.claimed("3 in 10")[0], Numbers.values("It came out 3 in 10.")))
    }

    @Test
    fun aNumberReadBackIsNoCheckWhateverToolReadIt() {
        val entry = "Opens 96.4% of the time."
        // A file of a World, the brain, the guide's book, a web Ai filled in, and a tool nobody has sorted yet.
        listOf("world_read", "world_state", "brain_read", "reader_guide", "get_web", "a_new_tool").forEach { tool ->
            val source = listOf(Evidence.Source(tool, "{}", "opens 96.4%"))
            assertTrue(tool in assertIs<Evidence.Verdict.Refused>(Evidence.judge(entry, source, "deckA", 1), tool).message)
            assertEquals(Proven.Status.QUOTED, assertIs<Evidence.Verdict.Proved>(Evidence.judge("Opens 96.4% (per its notes).", source, "deckA", 1)).proven.status)
        }
        val facts = Evidence.Source("reader_guide", """{"action":"facts"}""", "opens 96.4%")
        assertEquals("deckA", assertIs<Evidence.Verdict.Proved>(Evidence.judge(entry, listOf(facts), "deckA", 1)).proven.proofs.single().deck)
        assertTrue((Evidence.PROOFS intersect (Evidence.QUOTED_TOOLS + Evidence.REREAD_TOOLS + Evidence.SCRIPT_TOOLS + Evidence.OPINIONS)).isEmpty())
        val named = AiTools.all.map { it.name }.toSet() + setOf(Evidence.GOLDFISH, Evidence.LINE_REACH, "shootout")
        assertEquals(emptySet(), Evidence.PROOFS - named, "tools the catalogue does not have")
    }

    @Test
    fun theBookIsHeldToTheSameRule() {
        val held = Evidence.forBook(
            listOf(Evidence.Source("hand_odds", "{}", "74.2%"), Evidence.Source("web_fetch", "{}", "61%"), Evidence.Source("world_read", "{}", "96.4%")),
            listOf("Opens 41%.", "Bricks 18% (estimate)."),
        )
        fun missing(vararg t: String) = Evidence.unsourced(t.toList(), held.sources, held.calculated, held.heard).map { it.written }
        assertEquals(listOf("61%", "96.4%", "18%"), missing("74.2% and 41%", "61%", "96.4%", "18%"))
        assertEquals(emptyList(), missing("61% (per the page)", "96.4% (per its notes)", "18% (estimate)"))
    }
}
