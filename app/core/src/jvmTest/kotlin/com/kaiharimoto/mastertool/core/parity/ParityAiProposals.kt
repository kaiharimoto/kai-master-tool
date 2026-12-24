package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.meta.FieldShares
import com.kaiharimoto.mastertool.core.ai.proposals.Expect
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalBook
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalScore
import com.kaiharimoto.mastertool.core.ai.proposals.Proposals
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.prep.TestStats
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/*
 * R6.4a, `ai-proposals`: a change Ai proposes to a deck. Its stored shape read and written (every shape an older build
 * wrote), its words and the claims the evidence ledger judges, and an applied one held to the games played since.
 */
internal object ParityAiProposals {
    private val plain = Json { }

    private val swap = listOf(ProposalOp("remove", "Snare Lover", 1), ProposalOp("add", "Ember Fox", 1, "main"))
    private val win = Expect("Match win against the field", 48.25, 53.15, 49.0, 57.4, kind = Expect.SERIES, run = "s17", n = 12)
    private val opens = Expect("Opens going first", 71.24, 76.36, 73.0, 79.55, kind = Expect.GOLDFISH, n = 2_000)
    private val full = Proposal(
        "p1", "deck-1", "One more Fox", swap, "The Fox opens more.", listOf("hand_odds: 71.2% \u2192 76.4%"), listOf(win, opens), 1_700_000_000_000, Proposal.APPLIED, 1_700_000_100_000, "print-a", "print-b",
    )
    private val expects = listOf(
        win, opens, Expect("Plain"), Expect("Only before", before = 1.0), Expect("Only after", after = 2.25), Expect("Low alone", 1.0, 2.0, low = 1.5), Expect("High alone", 1.0, 2.0, high = 1.5),
        Expect("Cards", 3.0, 4.0, 3.5, 4.5, unit = " cards", kind = Expect.SHOOTOUT), Expect("Judged", 3.0, 4.0, kind = Expect.SHOOTOUT, n = 40), Expect("Games", 0.05, -0.05, -0.04, 0.25, kind = Expect.GAMES, n = 9),
        Expect("Games", 0.0, 1.0, kind = Expect.GAMES), Expect("Exact", 12.35, 12.45, kind = Expect.EXACT, n = 3), Expect("Fish", 1e9, 1.23456789e10, kind = Expect.GOLDFISH), Expect("Later", 99.95, 100.04, kind = "later"), Expect("", unit = ""),
        Expect("Matches", 1.0, 2.0, kind = Expect.SERIES), Expect("Matches", 1.0, 2.0, kind = Expect.SERIES, n = 0),
    )

    private fun game(i: Int, print: String?, result: String, source: String? = null, by: String? = null) =
        TestGame("g$i", i.toLong(), "deck-1", "web-2", "Tidal Glass", TestGame.FIRST, result = result, deckPrint = print, source = source, by = by)

    private fun games(print: String, wins: Int, losses: Int) =
        List(wins) { game(it, print, TestGame.WIN) } + List(losses) { game(100 + it, print, TestGame.LOSS, TestGame.SOURCE_PERSON) }

    private fun games(l: List<TestGame>) = plain.encodeToJsonElement(ListSerializer(TestGame.serializer()), l)
    private fun rate(r: TestStats.Rate) = listOf(r.wins, r.games)
    private fun p(l: List<Proposal>) = l.map { plain.encodeToString(Proposal.serializer(), it) }
    private fun difference(d: MatchupLedger.Difference?) = d?.let { listOf(it.points, it.low, it.high, it.clear, MatchupLedger.differenceWords(it)) }

    private fun stored(a: Asking) {
        val old = listOf(
            ProposalCodec.encode(ProposalBook("deck-1", listOf(full, Proposal("p2"), full.copy(id = "p3", state = Proposal.DECLINED, expect = expects)))),
            // As G.9 wrote it, with a newer build's key, and as before G2.2 (no kind, no run).
            """{"deckId":"d1","proposals":[{"id":"p1","ops":[{"op":"remove","card":"Snare Lover","count":1}],"later":true}]}""",
            """{"deckId":"d","proposals":[{"id":"p1","deckId":"d","expect":[{"metric":"Match win against the field","before":48.2,"after":53.1,"low":49.0,"high":57.4,"unit":"%","kind":"series","run":"s17","n":12,"later":1}],"more":2}]}""",
            """{"deckId":"d","proposals":[{"id":"p0","expect":[{"metric":"Opens going first","before":71.2,"after":76.4}]}]}""",
            // Lenient, and a null where a default stands.
            """{deckId:d,proposals:[{id:p1,title:null,at:null,state:null,version:2,ops:null,expect:[{metric:m,unit:null,before:"1.5"}]}]}""",
            """{"proposals":[]}""", "{}", "{broken", "", " ", "[]", "null",
            """{"proposals":[{"title":"no id"}]}""", """{"proposals":[{"id":"p","ops":[{"op":"add"}]}]}""", """{"proposals":[{"id":"p","expect":[{"before":1}]}]}""", """{"proposals":[{"id":"p","at":"soon"}]}""",
        )
        for (t in old + ParityStir.documents("proposals", old)) a.ask("read", "read", "text" to t) { ProposalCodec.decode(t).let { listOf(ProposalCodec.encode(it), it.proposals.size) } }
        for (t in old) a.ask("known", "known", "text" to t) { ProposalCodec.read(t)?.proposals?.size }
        a.ask("read nothing", "read", "text" to null) { ProposalCodec.decode(null).let { listOf(ProposalCodec.encode(it), it.proposals.size) } }
        val ids = listOf("deck-1", "", "  ", "a/b\\c", "..", "D\u00e9ck 1", "x".repeat(200))
        a.ask("paths", "paths", "ids" to ids) { listOf(ProposalPaths.FOLDER) + ids.map(ProposalPaths::of) }
        val book = ProposalBook("deck-1", listOf(full, Proposal("p2"), Proposal("p2", title = "again")))
        val put = listOf(Proposal("p1", title = "new"), Proposal("p2"), Proposal("p9"))
        a.ask("put", "put", "book" to ProposalCodec.encode(book), "put" to p(put), "ids" to listOf("p1", "p2", "P1", "none")) {
            put.map { x -> book.put(x).proposals.map { it.id to it.title } } + listOf(listOf("p1", "p2", "P1", "none").map { book.byId(it)?.title })
        }
    }

    private fun carried(a: Asking) {
        a.ask("embed", "embed", "proposals" to p(listOf(full, Proposal("p2", why = "two\nlines")))) { listOf(full, Proposal("p2", why = "two\nlines")).map { Proposals.embed(it) } }
        val two = Proposals.embed(Proposal("p1")) + "\nmore\r\n" + Proposals.embed(Proposal("p2")) + "\nlast"
        val results = listOf(
            two, "nothing", "", " " + Proposals.embed(full), Proposals.MARK, Proposals.MARK + "{broken", Proposals.embed(full) + "\n" + Proposals.MARK + "{broken",
            "Proposed.\r" + Proposals.embed(full), Proposals.MARK + """{"id":"p7","later":[1]}""", Proposals.MARK + """{"title":"x"}""",
        )
        for (t in results) a.ask("read a result", "carried", "text" to t) { Proposals.read(t)?.let { plain.encodeToString(Proposal.serializer(), it) } }
    }

    private fun words(a: Asking) {
        val ops = listOf(
            swap, emptyList(), listOf(ProposalOp("add", "Ember Fox"), ProposalOp("remove", "Ember Fox", 3, "SIDE"), ProposalOp("set", "Ember Fox", 0, "Extra"), ProposalOp("set", "Ember Fox", 2, "MAIN")),
            listOf(ProposalOp("move", "Ember Fox", toSection = "Side"), ProposalOp("move", "Ember Fox", 1, "main"), ProposalOp("swap", "Ember Fox", 1, "side"), ProposalOp("add", "", 1, " "), ProposalOp("move", "x", toSection = "")),
        )
        for (o in ops) a.ask("ops in words", "opsWords", "proposal" to p(listOf(Proposal("p", ops = o)))[0]) { Proposals.opsWords(o) }
        a.ask("expectations", "expects", "proposal" to p(listOf(Proposal("p", expect = expects)))[0]) { expects.map { listOf(Proposals.expectWords(it), Proposals.expectClaims(it), ProposalScore.scorable(it)) } }
        for (x in listOf(full, Proposal("p"), Proposal("p", why = " "), Proposal("p", why = "Why\nso", expect = expects.take(4)))) a.ask("claims", "claims", "proposal" to p(listOf(x))[0]) { Proposals.claims(x) }
        val scorables = listOf(win, win.copy(kind = null), win.copy(kind = null, metric = "WINS going second"), win.copy(kind = null, metric = "Opens"), win.copy(kind = Expect.GAMES, metric = "Opens"), win.copy(unit = "points"), win.copy(low = null), win.copy(high = null), win.copy(before = null), win.copy(after = null))
        a.ask("scorable", "expects", "proposal" to p(listOf(Proposal("p", expect = scorables)))[0]) { scorables.map { listOf(Proposals.expectWords(it), Proposals.expectClaims(it), ProposalScore.scorable(it)) } }
        a.ask("words fixed", "fixed") { listOf(Proposal.VERSION, Proposal.OPEN, Proposal.APPLIED, Proposal.DECLINED, Expect.KINDS, ProposalScore.MIN_GAMES, ProposalScore.ENOUGH, ProposalScore.OWN_GAMES, Proposals.MARK, listOf(TestGame.WIN, TestGame.DRAW, TestGame.SOURCE_PERSON, TestGame.SOURCE_LOUNGE, TestGame.BY_AI)) }
    }

    private fun rates(a: Asking) {
        val rs = listOf(0 to 0, 0 to 1, 1 to 1, 1 to 2, 5 to 8, 8 to 8, 0 to 9, 7 to 11, 13 to 21, 205 to 400, 1 to 8, 3 to 200).map { (w, g) -> TestStats.Rate(w, g) }
        a.ask("rates", "rates", "rates" to rs.map(::rate)) { rs.map { r -> listOf(r.pct, r.wilson().first, r.wilson().second, r.wilson(1.28).first, r.wilson(1.28).second, MatchupLedger.rateWords(r)) } }
        val pairs = rs.flatMap { x -> listOf(rs[0], rs[2], rs[5], rs[8], rs[9]).map { x to it } }
        a.ask("differences", "differences", "pairs" to pairs.map { (x, y) -> listOf(rate(x), rate(y)) }) {
            pairs.map { (x, y) -> listOf(difference(MatchupLedger.difference(x, y)), FieldShares.newcombe(x.wins, x.games, y.wins, y.games, 1.0)) }
        }
        val some = listOf(null, TestGame.SOURCE_PERSON, TestGame.SOURCE_LOUNGE, TestGame.SOURCE_AI, TestGame.SOURCE_SELF, TestGame.SOURCE_AI_VS_AI, "PERSON").flatMap { s -> listOf(null, TestGame.BY_AI, "you").map { game(1, "print-a", "W", s, it) } }
        a.ask("whose games", "marks", "games" to games(some)) { some.map { listOf(MatchupLedger.people(it), Proposals.marks(it)) } }
    }

    private fun held(a: Asking) {
        val before = games("print-a", 5, 7)
        val drawn = listOf(game(300, "print-b", TestGame.DRAW), game(301, "print-b", "W", TestGame.SOURCE_AI), game(302, "print-b", "W", by = TestGame.BY_AI), game(303, null, "W"), game(304, "print-c", "W"), game(305, "print-a", TestGame.DRAW))
        val fields = listOf(
            "both" to before + games("print-b", 9, 4) + drawn, "none" to drawn, "before only" to before, "after only" to games("print-b", 1, 0), "seven after" to before + games("print-b", 6, 1), "eight after" to before + games("print-b", 7, 1),
            "worse" to before + games("print-b", 2, 9), "same" to before + games("print-b", 5, 7), "seven before" to games("print-a", 3, 4) + games("print-b", 5, 5), "clear" to games("print-a", 1, 19) + games("print-b", 18, 2),
        )
        val ps = listOf(
            full, full.copy(id = "open", state = Proposal.OPEN), full.copy(id = "none", fromPrint = null), full.copy(id = "to", toPrint = null), full.copy(id = "second", title = "Second", expect = listOf(opens, win.copy(kind = null, metric = "Win rate", before = 50.0, after = 70.0, low = 60.0, high = 80.0))),
            full.copy(id = "sure", title = "Sure", expect = listOf(win.copy(before = 50.0, after = 60.0, low = 60.0, high = 60.0))), full.copy(id = "worse", title = "Worse", expect = listOf(win.copy(before = 50.0, after = 40.0, low = 40.0, high = 40.0))),
            full.copy(id = "flat", title = "Flat", expect = listOf(win.copy(before = 50.0, after = 50.0, low = 50.0, high = 50.0))), full.copy(id = "down", title = "Down", expect = listOf(win.copy(before = 50.0, after = 45.5, low = 20.0, high = 51.5))),
            full.copy(id = "unsaid", expect = listOf(opens)), full.copy(id = "wide", title = "Wide", expect = listOf(win.copy(before = 0.0, after = 0.5, low = -100.0, high = 100.0))), full.copy(id = "back", title = "Backwards", expect = listOf(win.copy(before = 50.0, after = 55.0, low = 60.0, high = 40.0))),
        )
        for ((n, g) in fields) {
            a.ask("outcome: $n", "outcome", "proposals" to p(ps.take(4)), "games" to games(g)) {
                ps.take(4).map { x -> Proposals.outcome(x, g)?.let { listOf(rate(it.before), rate(it.after), difference(it.difference), Proposals.outcomeWords(it)) } }
            }
            for ((what, some) in listOf("one" to ps.take(1), "two" to listOf(ps[0], ps[8]), "all" to ps)) a.ask("score $what: $n", "score", "proposals" to p(some), "games" to games(g)) {
                val s = ProposalScore.score(some, g)
                mapOf(
                    "scored" to s.scored.map { listOf(it.proposal.id, it.expect.metric, it.predicted, it.low, it.high, it.seen, it.seenLow, it.seenHigh, rate(it.before), rate(it.after), it.held, Near(it.helps), it.helped, Near(it.brier)) },
                    "waiting" to s.waiting.map { it.id }, "held" to s.held, "brier" to s.brier?.let(::Near), "words" to ProposalScore.words(s),
                )
            }
        }
        // How many suggestions are enough to judge Ai by.
        val played = fields.first { (_, g) -> ProposalScore.score(ps.take(1), g).scored.isNotEmpty() }.second
        for (n in listOf(4, 5)) {
            val same = List(n) { ps[0].copy(id = "same-$it") }
            a.ask("score $n alike", "scoreWords", "proposals" to p(same), "games" to games(played)) { ProposalScore.words(ProposalScore.score(same, played)) }
        }
    }

    fun lane(): ParityLane {
        val a = Asking()
        stored(a)
        carried(a)
        words(a)
        rates(a)
        held(a)
        return ParityLane("ai-proposals", "com.kaiharimoto.mastertool.core.ai.proposals: Proposal, ProposalCodec, ProposalPaths, Proposals, ProposalScore; core.prep.TestStats.Rate, core.prep.MatchupLedger's rates and differences, core.ai.meta.FieldShares.newcombe", a.cases)
    }
}
