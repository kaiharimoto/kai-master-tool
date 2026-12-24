package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypotheses
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypothesis
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.ReviewCodec
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxCheck
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishResult
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandEnd
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandOutcome
import com.kaiharimoto.mastertool.core.duel.mapper.BoardCards
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the tools over a deck's brain are asked: how each thing Ai knows is known, checked by running it, and what counting finds. */
object BrainToolScenes {
    private val mine = Deck(codes(1, 1, 1, 2, 2, 3, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4))
    private val decks = listOf(
        Kept("deck-lanterns", "Lanterns", mine, null, BEGAN),
        Kept("deck-field", "Embers of the field", Deck(codes(4, 4, 4, 1, 2, 7, 7, 7, 13, 5), codes(9), emptyList()), null, BEGAN + DAY),
    )
    private val pool: Map<CardId, Card> = DeckToolScenes.cards.flatMap { c -> (c.alternateIds + c.id).map { it to c } }.toMap()
    private val print = Ledger.fingerprint(mine, pool::get)

    // ---- cards whose own effects are said to be nothing more, every warning on them accepted ------------------------------

    private val scripts = listOf(1 to "Lantern Warden", 2 to "Lantern Keeper", 7 to "Snare of Echoes", 14 to "Ash of Lanterns").map { (n, name) -> CardScript(id(n).value, name = name) }
    private val entries = scripts.associate { s ->
        val report = FxCheck.full(s, pool[CardId(s.card)])
        s.card to FxEntry(s.card, compiled = FxRead.Script(s), report = report, review = FxReview(card = s.card, accepted = report.findings.map { FxReview.Accepted(it.key, "Made up.", BEGAN) }))
    }
    private val written = scripts.associate { "effects/${it.card}.json" to FxCodec.encode(it) }
    private val accepted = entries.values.associate { "effects/${it.card}.review.json" to FxReviews.encode(it.review!!) }
    private val library = FxTrust(entries).library((mine.main + mine.extra).map { it.value })

    // ---- what is known ------------------------------------------------------------------------------------------------

    private val from = listOf(Source("course:harbour ch. 1", "said twice"))
    private fun line(n: Int, title: String, needs: List<Int>, steps: List<Pair<Int, String>>, board: String, body: String = "", going: Play.Going = Play.Going.EITHER) = Play(
        "line-$n", Play.Kind.LINE, title, body, needs = needs.map { pool.getValue(id(it)).name }, steps = steps.map { (c, does) -> Step(pool.getValue(id(c)).name, does) }, endBoard = board, going = going, sources = from, updatedAt = BEGAN + n,
    )
    private val summon = line(1, "Warden alone", listOf(1, 7), listOf(1 to "Normal Summon", 7 to "Set"), "Lantern Warden and a Set Snare of Echoes")
    private fun card(n: Int, title: String, body: String, vararg cards: String) = Play("card-$n", Play.Kind.CARD, title, body, cards.toList(), sources = from, updatedAt = BEGAN + n)
    private val plays = listOf(
        summon,
        line(2, "Twice", listOf(2, 14), listOf(2 to "Normal Summon", 14 to "Normal Summon"), "Lantern Keeper and Ash of Lanterns on the field"),
        line(3, "Unwritten", listOf(6), listOf(6 to "activate", 1 to "Normal Summon"), "Quiet Harbour on the field"),
        line(4, "Nearly always", listOf(2, 7), listOf(2 to "Normal Summon", 7 to "Set"), "Lantern Keeper and a Set Snare of Echoes", "It gets there 29% of the time.", Play.Going.SECOND),
        line(5, "Checked", listOf(14, 7), listOf(14 to "Normal Summon", 7 to "Set"), "Ash of Lanterns and a Set Snare of Echoes").let { it.copy(confidence = Play.Confidence.VERIFIED, check = Check(Check.ENGINE, BEGAN, seed = 1, note = "Followed.", entry = LinePrint.of(it), deck = print, first = true, cards = codes(14, 7).map { c -> c.value })) },
        card(6, "Lantern Warden", "Our best starter: it finds the Keeper.", "Lantern Warden"), card(7, "Lantern Keeper", "It is a brick alone.", "Lantern Keeper"), card(8, "Ash of Lanterns", "It gains a little.", "Ash of Lanterns"),
        card(9, "Star Pike", "It is not here any more.", "Star Pike"), card(10, "Nobody's card", "Nobody printed it.", "The Lamp Nobody Printed"), card(11, "Quiet Harbour", "An extender.", "Quiet Harbour").copy(going = Play.Going.SECOND),
        Play("matchup-12", Play.Kind.MATCHUP, "Against Embers", "Side the snares; we win 90% of these.", listOf("Snare of Echoes"), against = "Embers of the field", againstId = "deck-field", sources = from, updatedAt = BEGAN + 12),
        Play("matchup-13", Play.Kind.MATCHUP, "Against nobody", "Nobody plays it.", against = "Nobody", sources = from, updatedAt = BEGAN + 13),
        Play("decision-14", Play.Kind.DECISION, "End it", situation = "Nothing to do.", choice = "ep", why = "Always end there.", sources = from, updatedAt = BEGAN + 14),
        Play("decision-15", Play.Kind.DECISION, "Wait", cards = listOf("Lantern Warden"), situation = "They have two.", choice = "hold everything", why = "It is better.", sources = from + Source("person"), updatedAt = BEGAN + 15),
        Play("ruling-16", Play.Kind.RULING, "A Set snare", "Not in the turn it was Set.", listOf("Snare of Echoes"), sources = listOf(Source("https://db.ygorganization.com/qa#1")), updatedAt = BEGAN + 16),
        Play("ruling-17", Play.Kind.RULING, "Two on the field", "Both may stand.", needs = listOf("Lantern Warden", "Snare of Echoes"), steps = summon.steps, endBoard = summon.endBoard, sources = listOf(Source("https://yugipedia.com/wiki/Two")), updatedAt = BEGAN + 17),
        Play("principle-18", Play.Kind.PRINCIPLE, "Never both", "Never play both Harbours.", sources = from, updatedAt = BEGAN + 18),
    )
    private fun book(deck: String, all: List<Play>) = "ai/playbooks/$deck.json" to PlaybookCodec.write(Playbook(deck, all, 40))
    private const val GUIDE = "# How Lanterns plays\n\n- [identity] Lanterns: a slow deck that wins by its second turn.\n- It opens a Warden 54.6% of the time.\n- It wins 90% of its games (estimate).\n- Hold Tidecaller Nix."
    private val checks = BrainChecks.write(listOf(
        BrainCheck("p:line-2", "line", LinePrint.of(plays[1]), print, "measured", "followed in 9 of 10 hands", BEGAN, 5, 9, 10), BrainCheck("p:card-8", "card", LinePrint.of(plays[7]), "another print", "contradicted", "it was not so", BEGAN),
        BrainCheck("p:matchup-12", "matchup", LinePrint.of(plays[11]), "", "contradicted", "claims 90 %, but won 1 of 9", BEGAN), BrainCheck("p:line-1", "line", "an older print", print, "measured", "older words", BEGAN),
    ))
    private val known = mapOf(
        book("deck-lanterns", plays), "ai/guides/deck-lanterns.md" to GUIDE, "ai/brain/deck-lanterns.checks.json" to checks,
        "ai/${Ledger.path("deck-lanterns")}" to Ledger.write(listOf(Proven("It opens a Warden 54.6% of the time.", listOf(Proof("hand_odds", "{}", "54.6%", BEGAN)), checkedAt = BEGAN))),
    )

    private val reading = Scene(
        "a brain read", decks, "deck-lanterns", session = chat(), files = known + written + accepted,
        calls = badly("brain_state", "deck_id" to 4) + badly("brain_search", "query" to 4) + badly("brain_read", "ids" to 4) + badly("brain_measure", "deck_id" to 4) + listOf(
            call("brain_state", "deck_id" to "open"), call("brain_state", "deck_id" to "deck-field"), call("brain_search", "state" to "said"), call("brain_search", "state" to "nonsense", "layer" to "guide"), call("brain_search", "state" to "checked"), call("brain_search", "state" to "uncheckable"),
            call("brain_search", "query" to "warden"), call("brain_search", "query" to "warden", "from" to 3), call("brain_search", "from" to 90), call("brain_search", "from" to -4, "card" to "snare of echoes"), call("brain_search", "query" to "zzzz"), call("brain_search", "layer" to "course"),
            call("brain_read", "ids" to listOf("p:line-1", " p:line-5 ", "p:none")), call("brain_read", "ids" to listOf("p:matchup-12", "p:decision-15", "p:card-8")), call("brain_read", "ids" to emptyList<String>()), call("brain_candidates"), call("brain_hypothesis", "candidate" to "c", "statement" to "s", "shows" to "t"),
        ),
    )
    private val long = Scene(
        "a long brain", decks, "deck-lanterns", session = chat(), files = mapOf(book("deck-lanterns", (1..34).map { card(it, "Entry $it", "Words.", "Lantern Warden") })),
        calls = listOf(call("brain_search"), call("brain_search", "from" to 31), call("brain_read", "ids" to (1..24).map { "p:card-$it" })),
    )
    private val none = Scene(
        "no brain at all", decks, "deck-lanterns", session = null,
        calls = listOf("brain_state", "brain_search", "brain_read", "brain_check", "brain_measure", "brain_candidates", "brain_hypothesis").flatMap { badly(it) } + listOf(call("brain_check", "ids" to listOf("p:line-1")), call("brain_check", "ids" to (1..6).map { "line-$it" })),
    )
    private val unsaved = Scene("no deck saved", decks, session = chat(), calls = listOf(call("brain_state"), call("brain_state", "deck_id" to "deck-field"), call("brain_measure", "deck_id" to "deck-gone"), call("brain_check", "ids" to listOf("x"))))
    private val torn = Scene("a brain that cannot be read", decks, "deck-lanterns", session = chat(), files = mapOf("ai/playbooks/deck-lanterns.json" to "{"), calls = listOf(call("brain_state"), call("brain_check", "ids" to listOf("line-1")), call("brain_measure")))

    // ---- checked by running it: outside a conversation, since on the desk one runs it as a task of its crew ------------------

    private fun seat(name: String, deck: Kept) = SeatSetup(name, deck.deck.main.map { it.value }, deck.deck.extra.map { it.value }, deck.id, deck.name)
    private fun replay(n: Int): Pair<String, String> {
        val dealt = DuelGame.start(DuelHeader("duel-$n", n.toLong(), listOf(seat("The person", decks[0]), seat("Another", decks[1])), first = 0, created = BEGAN + n), BEGAN + n)
        val ended = dealt.act(listOf(DuelAction.Phase(DuelPhase.END)), 0, by = Provenance(Provenance.PERSON)).also { check(it.ok) }.game
        return "duel/replays/r$n.json" to DuelCodec.encode(ended.record().copy(name = "Kept $n", saved = BEGAN + n))
    }
    private val replays = (1..4).associate(::replay)
    private fun games(against: String?, name: String, of: Int, won: Int, card: Int? = null, at: Long = BEGAN) = (1..of).map { n ->
        TestGame("g-$name-$n", at + n * DAY, "deck-lanterns", against ?: name, name, if (n % 2 == 0) "first" else "second", result = if (n <= won) "W" else "L", keyCards = listOfNotNull(card?.let { id(it).value }))
    }
    private val prep = PrepDoc(games = games("deck-field", "Embers of the field", 12, 3, 14) + games(null, "Somebody else", 10, 8, 1))
    private fun starters(first: Boolean, deck: String = print, rows: List<StarterTable.Row>) =
        "effects/${MapperPaths.starters("deck-lanterns", first)}" to StarterRun(deckId = "deck-lanterns", deck = deck, library = library, first = first, rows = rows).encode()
    private fun row(card: Int, ends: List<String>, odds: Double) = StarterTable.Row(listOf(id(card).value), ends, odds = odds)
    private val rows = listOf(row(1, listOf("a", "b"), 0.6), row(2, listOf("a"), 0.4), row(14, emptyList(), 0.5))
    private val mapped = mapOf(
        "effects/${MapperPaths.library("deck-lanterns", true)}" to BoardLibrary(
            deckId = "deck-lanterns", deck = print, library = library,
            boards = listOf(BoardEntry("k1", BoardCards(monsters = listOf(id(1).value), set = listOf(id(7).value)), BoardTraits(), starters = listOf(listOf(id(1).value, id(7).value), listOf(id(1).value, id(7).value, id(14).value)))),
        ).encode(),
        starters(true, rows = rows),
    )
    private fun check(vararg ids: String, more: List<Pair<String, Any?>> = emptyList()) = call("brain_check", "ids" to ids.toList(), *more.toTypedArray())
    private val checking = Scene(
        "a brain checked", decks, "deck-lanterns", prep = prep, files = known + written + accepted + mapped + replays,
        // The cards the replays are read with are the table's, which only a tool of the table or its page gives it.
        calls = listOf(
            call("duel_state"), check("p:line-1"), check("line-2", "p:line-3"), check("p:line-4", "p:line-5"), check("p:line-1", "p:line-1", " "), check("p:card-6", "p:card-7", "p:card-8", "p:card-9", "p:card-10"), check("p:card-11", "p:principle-18", "p:nothing", "P:LINE-1", "line-1"),
            check("p:matchup-12", "p:matchup-13"), check("p:decision-14", "p:decision-15"), check("p:ruling-16", "p:ruling-17"), check("p:ruling-17", "p:line-1", "p:matchup-12", "p:card-6", "p:decision-14"),
            call("brain_state"), call("brain_search", "state" to "measured"), call("brain_search", "state" to "contradicted"), call("brain_read", "ids" to listOf("p:line-1", "p:card-6")),
        ),
    )
    private val bare = Scene(
        "a brain checked with nothing mapped or written", decks, "deck-lanterns", files = known + listOf(starters(true, "an older deck", rows), book("deck-gone", plays)),
        calls = listOf(check("p:card-6", "p:card-8", "p:line-1", "p:decision-14", "p:matchup-12"), check("p:line-1", "p:card-6", "p:ruling-17", "p:decision-14", more = listOf("deck_id" to "deck-gone")), check("p:ruling-17", more = listOf("deck_id" to "deck-gone")), call("brain_state", "deck_id" to "deck-gone")),
    )
    private val stale = Scene("a starter table of another version", decks, "deck-lanterns", files = known + written + accepted + starters(true, "an older deck", rows), calls = listOf(check("p:card-6", "p:card-7")))

    // ---- its measures --------------------------------------------------------------------------------------------------

    private fun sat(at: Long, right: Int, control: Boolean = false) = ExamRun(BEGAN + at, "deck-lanterns", "The Harbour Course", "example-large", playbook = 18, guide = 3, control = control, answers = (1..6).map { ExamAnswer("a-$it", it, 1, 1, listOf("Lantern Warden"), listOf("Lantern Warden"), it <= right, if (it <= right) 1.0 else 0.25, 0.5) })
    private val measures = Scene(
        "a brain measured", decks, "deck-lanterns", session = chat(), prep = prep,
        files = known + mapOf(
            "ai/${ExamLog.path("deck-lanterns")}" to ExamLog.write(listOf(sat(1, 3), sat(2, 5), sat(3, 2, control = true))),
            "ai/${ReportLog.path("deck-lanterns")}" to ReportLog.write(listOf(SessionReport("deck-lanterns", "Lanterns", BEGAN, AiSession.MODE_TUNE, understanding = 40, playing = 30, mirror = 20), SessionReport("deck-lanterns", "Lanterns", BEGAN + 9, AiSession.MODE_TUNE, understanding = 60, playing = 55, mirror = 45))),
        ),
        calls = listOf(call("brain_measure"), call("brain_measure", "deck_id" to "deck-field")),
    )

    // ---- what counting finds -------------------------------------------------------------------------------------------

    private fun judged(at: Int, mark: Mark?, phase: String = "Main 1", by: String = Provenance.PERSON, why: String? = null) = Judged(at, 0, by, played = "End the turn", drop = if (mark == null) 0.0 else 38.6, mark = mark?.name, worlds = 8, turn = 3, phase = phase, why = why)
    private val target = EndBoard("t-1", "Any board", "deck-lanterns")
    private val gold = GoldfishDoc(
        deck = "deck-lanterns", targets = listOf(target),
        results = listOf(GoldfishResult(deck = print, library = library, target = target, first = true, hands = 40, seed = 9, budget = 100, reached = 20, noLine = 16, undecided = 4, outcomes = (0 until 40).map {
            HandOutcome(it, listOf(if (it % 2 == 0) id(6).value else id(1).value, id(14).value), end = if (it % 10 == 9) HandEnd.UNDECIDED else if (it % 2 == 0 && it > 3) HandEnd.NO_LINE else HandEnd.REACHED)
        })),
    )
    private val finding = Scene(
        "patterns looked for", decks, "deck-lanterns", session = chat(), prep = prep, settings = ai { it.copy(brainInsights = true) },
        files = known + replays + mapOf(
            "effects/${GoldfishCodec.path("deck-lanterns")}" to GoldfishCodec.encode(gold),
            "duel/coach/r1.json" to ReviewCodec.encode(ReviewBook("r1", at = BEGAN, decisions = (1..6).map { judged(it, if (it % 2 == 0) Mark.BLUNDER else Mark.MISTAKE) } + (10..14).map { judged(it, null, "Battle") } + judged(7, null) + judged(8, Mark.BLUNDER, by = Provenance.AI) + judged(9, Mark.BLUNDER, why = "not judged"))),
            "duel/coach/gone.json" to ReviewCodec.encode(ReviewBook("gone", at = BEGAN, decisions = (1..6).map { judged(it, Mark.BLUNDER, "Battle") })),
        ),
        calls = badly("brain_candidates", "deck_id" to 4) + badly("brain_hypothesis", "candidate" to 4) + listOf(
            call("brain_hypothesis", "candidate" to "nothing", "statement" to "Words.", "shows" to "More."), call("brain_hypothesis", "candidate" to CANDIDATE, "statement" to " ", "shows" to "More."),
            call("brain_hypothesis", "candidate" to " $CANDIDATE ", "statement" to "Ash of Lanterns loses us games.", "shows" to "A higher loss rate with it."), call("brain_hypothesis", "candidate" to CANDIDATE, "statement" to "Again.", "shows" to "Again."), call("brain_candidates"),
            call("brain_candidates", "deck_id" to "deck-field"), call("brain_state"),
        ),
    )
    private val old = Hypothesis("h1", CANDIDATE, "Ash of Lanterns loses us games.", "A higher loss rate with it.", card = id(14).value, registeredAt = BEGAN - DAY, alpha = 0.025, need = 5)
    private val decided = Scene(
        "a hypothesis judged", decks, "deck-lanterns", session = chat(), settings = ai { it.copy(brainInsights = true) }, prep = PrepDoc(games = games("deck-field", "Embers of the field", 24, 2, 14) + games(null, "Somebody else", 24, 22, 1)),
        files = mapOf("ai/${Hypotheses.path("deck-lanterns")}" to Hypotheses.write(listOf(old, old.copy(id = "h2", candidate = "another", card = id(3).value, registeredAt = BEGAN + 5_000 * DAY)))),
        calls = listOf(call("brain_candidates"), call("brain_candidates"), call("brain_hypothesis", "candidate" to CANDIDATE, "statement" to "Again.", "shows" to "Again.")),
    )

    val scenes = listOf(reading, long, none, unsaved, torn, checking, bare, stale, measures, finding, decided)
}

/** The losses with Ash of Lanterns, as the miners name them. */
private const val CANDIDATE = "loss:900000014"
