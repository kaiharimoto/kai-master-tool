package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.brain.CardCheck
import com.kaiharimoto.mastertool.core.ai.brain.DecisionCheck
import com.kaiharimoto.mastertool.core.ai.brain.MatchupCheck
import com.kaiharimoto.mastertool.core.ai.brain.RulingCheck
import com.kaiharimoto.mastertool.core.ai.brain.StarterRole
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck.Verdict
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach.Reading.Ran
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/*
 * R6.4a, `ai-line-check`: what the app's own checks say of an entry and do to it, by kind: a line followed on the engine
 * (its verdict in words, the check it sets, what lets one go) and run on many hands, a card's names and role, a matchup's
 * games, a ruling's source and position, a decision's moments. The runs themselves are the harness's (R6.6).
 */
internal object ParityAiLineCheck {
    private val plain = Json { }
    private val names = mapOf(900000001 to "Ember Fox", 900000002 to "Pale Conjurer", 900000003 to "Tide Herald", 900000004 to "Snare Lover")
    private val name = { c: Int -> names[c] ?: "#$c" }
    private const val NOW = 50L

    private fun book(vararg p: Play) = ParityAiPlaybook.text(Playbook("d", p.toList()))
    private fun book(p: List<Play>) = book(*p.toTypedArray())

    /** A verdict as a question hands it over. */
    private fun told(v: Verdict): Map<String, Any?> = when (v) {
        is Verdict.Verified -> mapOf("is" to "verified", "seeds" to v.seeds, "first" to v.first, "steps" to v.steps, "used" to v.used, "untested" to v.untested, "library" to v.library, "moves" to v.moves, "spare" to v.spare, "extra" to v.extra)
        is Verdict.Stopped -> mapOf("is" to "stopped", "at" to v.at, "why" to v.why)
        is Verdict.Undecided -> mapOf("is" to "undecided", "at" to v.at, "why" to v.why)
        is Verdict.NotDecidable -> mapOf("is" to "notDecidable", "cards" to v.cards)
        is Verdict.Unread -> mapOf("is" to "unread", "words" to v.words)
        is Verdict.Warned -> mapOf("is" to "warned", "cards" to v.cards)
        is Verdict.Leans -> mapOf("is" to "leans", "why" to v.why)
    }

    fun lane(): ParityLane {
        val a = Asking()
        checked(a)
        reached(a)
        cards(a)
        matchups(a)
        rulings(a)
        decisions(a)
        return ParityLane("ai-line-check", "com.kaiharimoto.mastertool.core.ai.playbook: LineCheck (words, note, check, apply), LineReach (all but run); core.ai.brain: CardCheck, MatchupCheck, RulingCheck, StarterRole, DecisionCheck (always, verdict)", a.cases)
    }

    private fun checked(a: Asking) {
        val fox = ParityAiPlaybook.fox.copy(title = "Ember Fox " + "x".repeat(90), endBoard = "Tide Herald " + "y".repeat(210), steps = ParityAiPlaybook.fox.steps + Step("Pale Conjurer", "Link Summon " + "z".repeat(90)))
        val plainly = Verdict.Verified(listOf(77L), true, 2, listOf(900000002, 900000001), emptyList(), "lib-1", 40)
        val verdicts = listOf(
            plainly, plainly.copy(seeds = listOf(1L, 2L, 3L), first = false, steps = 1, spare = 1, extra = listOf(900000003), untested = listOf(900000001)), plainly.copy(spare = 2, extra = listOf(900000003, 900000009), untested = listOf(900000001, 900000004), used = listOf(900000001, 900000001, 900000004)),
            Verdict.Stopped(-1, "the hand cannot be dealt"), Verdict.Stopped(0, "no way"), Verdict.Stopped(1, "no way"), Verdict.Stopped(2, "no way"), Verdict.Stopped(3, "the board is not met"), Verdict.Undecided(1, "out of time"), Verdict.Undecided(3, "out of time"), Verdict.Undecided(-1, "out of time"),
            Verdict.NotDecidable(listOf(900000001)), Verdict.NotDecidable(listOf(900000001, 900000002)), Verdict.Unread(listOf("one", "two")), Verdict.Warned(listOf(900000003, 900000004)), Verdict.Leans("it spends a Fox"),
        )
        a.ask("verdicts in words", "words", "book" to book(fox), "verdicts" to verdicts.map(::told), "names" to names) { verdicts.map { LineCheck.words(fox, it, name) } }
        val verified = verdicts.filterIsInstance<Verdict.Verified>()
        a.ask("the check a run sets", "check", "book" to book(fox), "verdicts" to verified.map(::told), "names" to names, "deck" to "deck-print", "at" to NOW) {
            verified.map { plain.encodeToJsonElement(Check.serializer(), LineCheck.check(fox, it, "deck-print", NOW, name)) }
        }
        a.ask("limits", "limits") { listOf(LineCheck.MOST, LineCheck.SECONDS, LineCheck.SEEDS, LineReach.HANDS, LineReach.CLAIMED, MatchupCheck.FEWEST, DecisionCheck.MOST, DecisionCheck.FEWEST) }
        // What a verdict does to the entry it was run for: with no check, the engine's, one gone stale, the Mapper's, and the Mapper's gone stale.
        val base = ParityAiPlaybook.fox
        val print = LinePrint.of(base)
        val held = listOf(
            base, base.copy(updatedAt = 90, check = Check(Check.ENGINE, 9, entry = print), confidence = Play.Confidence.VERIFIED), base.copy(check = Check(Check.ENGINE, 9, entry = "old")), base.copy(check = Check(Check.MAPPER, 9, entry = print)), base.copy(check = Check(Check.MAPPER, 9, entry = "old")),
        ).mapIndexed { i, p -> p.copy(id = "line-${i + 1}") }
        val all = Playbook("d", held, next = 9)
        val check = Check(Check.ENGINE, NOW, 77, "followed", print, "deck-print", "lib-1", true, listOf(900000001))
        val asked = held.map { Triple(it.id, print, true) } + listOf(Triple("LINE-1", print, true), Triple("line-1", "another print", true), Triple("line-9", print, true), Triple("line-1", print, false), Triple("line-2", print, false))
        for (v in listOf(plainly, Verdict.Stopped(1, "no way"), Verdict.Undecided(1, "out of time"), Verdict.Unread(listOf("x")), Verdict.NotDecidable(listOf(1)))) {
            a.ask("a verdict kept", "apply", "book" to ParityAiPlaybook.text(all), "asked" to asked.map { (id, ran, c) -> listOf(id, ran, c) }, "verdict" to told(v), "check" to plain.encodeToJsonElement(Check.serializer(), check), "now" to NOW) {
                asked.map { (id, ran, c) -> LineCheck.apply(all, id, ran, v, check.takeIf { c }, NOW).let { listOf(it.words, it.changed) + ParityAiPlaybook.after(all, it.book) } }
            }
        }
    }

    private fun ran(r: Ran) = listOf(r.hands, r.followed, r.failed, r.undecided, r.failing, r.first)

    private fun reached(a: Asking) {
        val runs = listOf(Ran(40, 40, 0, 0, emptyList(), true), Ran(40, 30, 10, 0, listOf(5L, -6L), true), Ran(40, 20, 20, 0, emptyList(), false), Ran(40, 19, 21, 0, emptyList(), true), Ran(40, 0, 40, 0, emptyList(), true), Ran(40, 19, 0, 21, emptyList(), true), Ran(40, 20, 0, 20, emptyList(), true), Ran(40, 0, 0, 40, emptyList(), true), Ran(0, 0, 0, 0, emptyList(), true), Ran(200, 131, 60, 9, emptyList(), true), Ran(40, 1, 0, 0, emptyList(), true))
        val claims = listOf(0.0, 0.5, 0.7, 0.75, 1.0)
        a.ask("runs", "runs", "runs" to runs.map(::ran), "claims" to claims) {
            runs.map { r -> listOf(r.decided, r.range, LineReach.verdict(r, false), LineReach.verdict(r, true), LineReach.words(r, false), LineReach.words(r, true), claims.map { LineReach.judgeClaim(r, it) }) }
        }
        val line = ParityAiPlaybook.fox
        val said = listOf(
            line, line.copy(title = "It gets there about 70 % of the time"), line.copy(body = "in 1 in 4 hands"), line.copy(body = "at 0.62"), line.copy(body = "150 % sure"), line.copy(title = "150%", body = "and 40%"), line.copy(body = "reach 4 cards"), line.copy(body = "If they pass"), line.copy(title = "Only with a Fox"),
            line.copy(endBoard = "unless stopped"), line.copy(steps = listOf(Step("Ember Fox", "attack", "Assuming nothing"))), line.copy(steps = listOf(Step("Needs", "attack"))), line.copy(body = "iffy, whenever, needless"), line.copy(body = "it needs one"), line.copy(body = "depending on them"), line.copy(body = "provided"), line.copy(steps = listOf(Step("x", "when it is sent"))), line.copy(situation = "if", why = "when"),
        )
        a.ask("what a line claims", "claims", "book" to book(said)) { said.map { listOf(LineReach.claim(it), LineReach.handsFor(it), LineReach.conditional(it)) } }
        val items = listOf("deck-print" to "p:line-1", "" to "", "a|b" to "c", "a" to "b|c", "\u00e9\ud83c\udccf" to "x")
        a.ask("seeds", "seeds", "items" to items) { items.map { (d, i) -> LineReach.seed(d, i) } }
        val counts = listOf(0 to 0, 0 to 1, 1 to 1, 5 to 8, 8 to 8, 0 to 8, 100 to 200, 199 to 200)
        a.ask("wilson", "wilson", "counts" to counts) { counts.map { (k, n) -> LineReach.wilson(k, n) } }
    }

    private fun cards(a: Asking) {
        val card = Play("card-1", Play.Kind.CARD, "The Fox", cards = listOf("Ember Fox", "Tide Herald"))
        val entries = listOf(card, card.copy(cards = emptyList()), card.copy(cards = listOf("Ember Fox", "Nobody", "None")), card.copy(cards = listOf("Pale Conjurer", "Snare Lover")), card.copy(cards = listOf("Nobody", "Snare Lover")), card.copy(needs = listOf("Snare Lover"), steps = listOf(Step("Tide Herald", ""))), card.copy(kind = Play.Kind.RULING))
        val holds = setOf("Ember Fox", "Tide Herald")
        a.ask("card entries", "cards", "book" to book(entries), "known" to names.values, "holds" to holds) { entries.map { p -> CardCheck.read(p, { it in names.values }, { it in holds })?.let { listOf(it.state.word, it.why) } } }
        val claims = listOf(
            "our best starter", "best one-card starter", "best one card starter", "the best  starter", "a STARTER", "starters", "a one-card combo", "starts the deck", "starts our combo", "restarter", "an extender", "extenders and a starter", "a brick", "bricks", "bricked", "dead alone, best starter", "not a starter", "never starts", "does nothing alone", "a card", "",
        )
        val said = claims.map { Play("c", Play.Kind.CARD, "t", body = it) } + Play("c", Play.Kind.CARD, "Best", body = "starter")
        a.ask("roles claimed", "claimed", "book" to book(said)) { said.map { StarterRole.claimed(it) } }
        a.ask("the roles' words", "roleWords") { StarterRole.Role.entries.map { it.word } }
        fun row(cards: List<Int>, ends: Int, complete: Boolean = true, odds: Double = 0.337, together: Int = 0) =
            StarterTable.Row(cards, List(ends) { "b$it" }, complete, odds = odds, together = List(together) { "t$it" })
        val (f, p, t, s) = listOf(900000001, 900000002, 900000003, 900000004)
        val u = 900000005
        val ones = listOf(row(listOf(f), 3), row(listOf(p), 0), row(listOf(t), 3, odds = 1.0), row(listOf(s), 1), row(listOf(u), 0))
        val pairs = listOf(row(listOf(f, p), 4, together = 1), row(listOf(f, f), 3, together = 2), row(listOf(p, t), 5, together = 2), row(listOf(p, p), 0), row(listOf(p, s), 1, together = 1), row(listOf(p, u), 1, together = 3), row(listOf(f, t), 3), row(listOf(s, u), 1, complete = false))
        val tables = listOf(
            StarterRun(rows = ones + pairs), StarterRun(rows = ones, pairs = false), StarterRun(rows = ones + pairs, stopped = true), StarterRun(rows = ones.map { it.copy(complete = it.ends.isNotEmpty()) } + pairs), StarterRun(rows = ones.map { it.copy(ends = emptyList()) } + pairs.map { it.copy(together = emptyList(), complete = true) }),
            StarterRun(rows = listOf(ones[0].copy(ends = listOf("b0"))) + ones.drop(1).map { it.copy(ends = emptyList()) } + pairs.take(2)), StarterRun(rows = emptyList(), stopped = true), StarterRun(),
        )
        for (table in tables) for (unwritten in listOf(emptyList(), listOf("Ode"), listOf("Ode", "Ash", "Glass", "Moon"))) {
            if (unwritten.isNotEmpty() && table !== tables[0] && table !== tables[4]) continue
            a.ask("roles measured", "roles", "rows" to table.rows.map { listOf(it.cards, it.ends.size, it.complete, it.odds, it.together.size) }, "stopped" to table.stopped, "pairs" to table.pairs, "names" to names, "unwritten" to unwritten) {
                listOf(f, p, t, s, u, 900000009).map { c -> StarterRole.Role.entries.map { r -> StarterRole.measure(c, r, table, name, unwritten)?.let { listOf(it.state.word, it.why) } } }
            }
        }
    }

    private fun matchups(a: Asking) {
        val m = Play("matchup-1", Play.Kind.MATCHUP, "Against Tidal Glass", against = "Tidal Glass!", againstId = "deck-g")
        fun games(n: Int, result: String, id: String = "deck-g", called: String = "", source: String? = null) = List(n) { TestGame("g$it", it.toLong(), "deck-1", id, called, TestGame.FIRST, result = result, source = source) }
        val sets = listOf(
            emptyList(), games(1, TestGame.WIN), games(4, TestGame.WIN) + games(3, TestGame.LOSS) + games(1, TestGame.DRAW), games(5, TestGame.WIN) + games(3, TestGame.LOSS),
            games(4, TestGame.WIN, "deck-x", "TIDAL glass") + games(4, TestGame.LOSS, "tidalglass") + games(9, TestGame.WIN, "deck-x", "Paper Moon"), games(8, TestGame.WIN, source = "ai-vs-ai") + games(4, TestGame.WIN, source = TestGame.SOURCE_LOUNGE) + games(4, TestGame.LOSS, source = TestGame.SOURCE_PERSON),
            games(16, TestGame.WIN) + games(4, TestGame.LOSS), games(8, TestGame.LOSS), games(9, TestGame.WIN, "", ""),
        )
        val entries = listOf(m, m.copy(body = "We win about 60 % here"), m.copy(title = "10% at best", body = "or 90%"), m.copy(why = "100 % sure"), m.copy(body = "999 %, then 50 %"), m.copy(body = "1234%"), m.copy(againstId = " "), m.copy(against = "!"), m.copy(against = "", againstId = ""), m.copy(kind = Play.Kind.CARD))
        for (g in sets) a.ask("matchups over ${g.size} games", "matchups", "book" to book(entries), "games" to plain.encodeToJsonElement(ListSerializer(TestGame.serializer()), g)) {
            entries.map { p -> MatchupCheck.read(p, g)?.let { listOf(it.state.word, it.why, it.wins, it.games) } }
        }
        a.ask("rates claimed", "matchupClaims", "book" to book(entries)) { entries.map(MatchupCheck::claim) }
    }

    private fun rulings(a: Asking) {
        val r = Play("ruling-1", Play.Kind.RULING, "The Gate's cost", steps = listOf(Step("Gate", "activate")), endBoard = "Gate in GY")
        val sources = listOf(emptyList(), listOf(Source("YGOrganization Q&A 12")), listOf(Source("db.ygorg 12"), Source("Yugipedia")), listOf(Source("ch. 4"), Source("YUGIPEDIA: Gate")), listOf(Source("the person")))
        val runs = listOf<LineReach.Reading?>(null, LineReach.Reading.Uncheckable("no effect", listOf(1)), Ran(40, 40, 0, 0, emptyList(), true), Ran(40, 39, 1, 0, emptyList(), true), Ran(40, 0, 0, 40, emptyList(), true), Ran(40, 3, 0, 37, emptyList(), true), Ran(40, 19, 0, 21, emptyList(), true), Ran(40, 20, 0, 20, emptyList(), true), Ran(40, 1, 2, 37, emptyList(), true))
        val entries = sources.map { r.copy(sources = it) }
        a.ask("rulings", "rulings", "book" to book(entries), "runs" to runs.map { if (it is Ran) ran(it) else (it as? LineReach.Reading.Uncheckable)?.why }) {
            entries.map { p -> listOf(RulingCheck.source(p)) + runs.map { ran -> RulingCheck.read(p, ran).let { listOf(it.state.word, it.why) } } }
        }
        val placed = listOf(r, r.copy(steps = emptyList()), r.copy(endBoard = " "))
        a.ask("positions", "positions", "book" to book(placed)) { placed.map(RulingCheck::hasPosition) }
    }

    private fun decisions(a: Asking) {
        val d = Play("decision-1", Play.Kind.DECISION, "The Fox")
        val said = listOf(d, d.copy(title = "ALWAYS chain"), d.copy(body = "never"), d.copy(choice = "every time"), d.copy(why = "it is always so"), d.copy(situation = "always"), d.copy(body = "alwaysish nevermore every  time"), d.copy(title = "every", body = "time"))
        a.ask("always", "always", "book" to book(said)) { said.map(DecisionCheck::always) }
        val at = DecisionCheck.Moment("r", 1, 0)
        fun outcomes(marks: String) = marks.map { DecisionCheck.Outcome(at, within = it == 'w', missed = it == 'm') }
        val judged = listOf(0 to "", 1 to "w", 2 to "ww", 3 to "ww-", 3 to "www", 3 to "wwm", 3 to "wmm", 4 to "wwmm", 5 to "mmm--", 8 to "wwwwmmmm", 8 to "wwwwwmmm", 8 to "--------", 8 to "wwwwwwww")
        a.ask("verdicts", "decisions", "judged" to judged) { judged.map { (n, o) -> listOf(false, true).map { always -> DecisionCheck.verdict(always, n, outcomes(o)).let { listOf(it.state.word, it.why, it.found, it.judged, it.within) } } } }
    }
}
