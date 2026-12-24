package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.proposals.Expect
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalBook
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.duel.match.series.OpponentRun
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesCodec
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesGame
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesMatch
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesRun
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** Every way a deck is changed by Ai's tools, a call an edit, and what comes of a change it proposed. */
object EditToolScenes {
    private val pool: Map<CardId, Card> = DeckToolScenes.cards.flatMap { c -> (c.alternateIds + c.id).map { it to c } }.toMap()
    private val mine = Deck(codes(1, 1, 1, 2, 2, 3, 103, 4, 6, 6, 7, 14, 14, 14), codes(8, 9, 10), codes(7, 7, 4))
    private val full = Deck(codes(1, 2, 6, 12), List(15) { id(if (it % 2 == 0) 8 else 9) }, List(15) { id(14) })
    private val grouped = DeckGroupsCodec.write(
        null,
        StoredGroups(
            DeckGroups(listOf(DeckGroup("g-start", "Starters", 2, 0), DeckGroup("g-wall", "Walls", 0, 1)), mapOf(id(1) to "g-start", id(2) to "g-start", id(6) to "g-wall"), listOf(id(2), id(1), id(6))),
            Lens.DECK,
        ),
    )
    private val decks = listOf(
        Kept("deck-lanterns", "Lanterns", mine, grouped, BEGAN), Kept("deck-full", "Full", full, null, BEGAN + DAY), Kept("deck-field", "Embers of the field", Deck(codes(3, 3, 3, 2), emptyList(), emptyList()), null, BEGAN + 2 * DAY),
    )
    private val hidden = NeuePreferences(poolVisible = false)

    private fun op(op: String, card: String, vararg more: Pair<String, Any?>) = input("op" to op, "card" to card, *more)
    private fun edit(vararg ops: Any?) = call("edit_deck", "ops" to ops.toList())

    private val editing = Scene(
        "an edit at a time", decks, "deck-lanterns", session = chat(), page = Page.DECKS,
        calls = listOf(
            edit(op("add", "Lantern Warden")), edit(op("add", "Quiet Harbour")), call("navigate", "page" to "DECKS"), edit(op("add", "Quiet Harbour")), edit(op("add", "2 Lantern Keeper")), call("undo"), edit(op("add", "Lantern Keeper", "count" to 9)), call("undo"), edit(op("add", "Lantern Keeper", "count" to 0)), call("undo"),
            edit(op("add", "Colossus")), edit(op("add", "Tidecaller", "section" to "side")), edit(op("add", "Colossus Prime")), edit(op("add", "Lantern")),
            edit(op("remove", "Ash of Lanterns")), call("undo"), edit(op("remove", "2 Ash of Lanterns")), edit(op("remove", "Ash of Lanterns", "count" to 9)), edit(op("remove", "Ash of Lanterns")), call("undo", "steps" to 2), edit(op("remove", "Quiet Harbour", "count" to 0)), edit(op("remove", "Snare of Echoes", "section" to "side", "count" to 1)), edit(op("remove", "Snare of Echoes", "section" to "extra")),
            edit(op("set", "Ash of Lanterns")), edit(op("set", "Ash of Lanterns", "count" to 3)), edit(op("set", "Ash of Lanterns", "count" to 9)), edit(op("set", "Ash of Lanterns", "count" to 0)), edit(op("set", "Ash of Lanterns", "count" to -2)), edit(op("set", "2 Ash of Lanterns")), edit(op("set", "Hollow Archive")), edit(op("set", "Dawn Token")),
            edit(op("move", "Ash of Lanterns", "to_section" to "side")), edit(op("move", "Ash of Lanterns", "to_section" to "side", "section" to "main", "count" to 3)), edit(op("move", "Ash of Lanterns", "to_section" to "main", "count" to 9)), edit(op("move", "Ash of Lanterns", "to_section" to "main", "section" to "main")), edit(op("move", "Snare of Echoes", "to_section" to "main", "section" to "side", "count" to 0)), edit(op("move", "Gate Runner", "to_section" to "main")), edit(op("move", "Gate Runner", "to_section" to "side", "section" to "side")),
            edit(op("add", "Lantern Keeper"), op("remove", "Ash of Lanterns", "count" to 1), op("remove", "Gate Runner"), op("set", "Quiet Harbour", "count" to 1)), edit(op("add", "Ash of Lanterns"), op("add", "Gate Runner"), op("remove", "Lantern Keeper", "count" to 1)), edit(op("add", "zzzz"), op("shuffle", "Gate Runner")), edit(op("add", "Lantern Keeper"), op("add", "zzzz")), edit(op("remove", "Lantern Keeper", "count" to 1), input("card" to "Lantern Keeper"), input("op" to "add")),
        ),
    )
    private val crowded = Scene(
        "sections that are full", decks, "deck-full", session = chat(),
        calls = listOf(
            edit(op("add", "Star Pike")), edit(op("add", "Snare of Echoes", "section" to "side")), edit(op("move", "Quiet Harbour", "to_section" to "side")), edit(op("set", "Star Pike", "count" to 1)), edit(op("remove", "Lantern Colossus", "count" to 1), op("add", "Star Pike", "count" to 2)),
            edit(*(listOf("Lantern Warden", "Lantern Keeper", "Quiet Harbour", "Snare of Echoes", "Ash of Lanterns", "Tidecaller Nix", "Lantern Ward", "Ember, the First Light").map { op("add", it, "section" to "main") }).toTypedArray()),
        ),
    )
    private val stepping = Scene(
        "steps taken back", decks, "deck-lanterns", session = chat(),
        calls = listOf(call("undo"), call("undo", "redo" to true)) + (1..3).map { edit(op("remove", "Ash of Lanterns", "count" to 1)) } + listOf(
            call("undo"), call("undo", "steps" to 0), call("undo", "steps" to 9), call("undo", "redo" to true), call("undo", "redo" to true, "steps" to 9), call("undo", "steps" to 60),
            call("open_deck", "deck_id" to "deck-full"), edit(op("remove", "Lantern Keeper")), call("undo", "steps" to 3), call("undo", "redo" to true, "steps" to 3),
        ) + (1..53).map { call("rename_deck", "name" to "Name $it") }.take(1),
    )
    private val many = Scene("more steps than are taken back at once", decks, "deck-lanterns", session = chat(), calls = (1..52).map { n -> edit(op("set", "Quiet Harbour", "count" to if (n % 2 == 0) 2 else 1)) } + call("undo", "steps" to 60) + call("undo", "steps" to 60) + call("undo", "redo" to true, "steps" to 51))

    // ---- decks made, opened and brought in -------------------------------------------------------------------------------

    private val making = Scene(
        "decks made and brought in", decks, "deck-lanterns", session = chat(), page = Page.DECKS, settings = hidden,
        calls = listOf(
            edit(op("remove", "Ash of Lanterns")), call("navigate", "page" to "DECKS"), call("new_deck", "name" to "Made", "main" to listOf("Colossus", "2 Lantern Keeper", "9 Quiet Harbour", "0 Ash of Lanterns", "Snare of Echoes", "Lantern"), "extra" to listOf("Gate Runner"), "side" to listOf("Lantern Colossus", "Tidecaller")), call("list_decks"),
            call("new_deck", "name" to "Empty"), call("rename_deck", "name" to "Empty"), call("rename_deck", "name" to "Emptied"), call("save_deck"), call("navigate", "page" to "DECKS"), call("import_deck", "text" to "3 Lantern Warden\nExtra:\nGate Runner\nSide:\n2 Snare of Echoes"), call("navigate", "page" to "DECKS"),
            call("import_deck", "text" to "Main\nnobody one\nnobody two\nnobody three\nnobody four\nnobody five\nnobody six\nnobody seven"), call("import_deck", "text" to ""), call("import_deck", "text" to " \n"), call("open_deck", "deck_id" to "deck-lanterns"), call("rename_deck", "name" to "Lanterns two"), call("open_deck", "deck_id" to "deck-field"), call("list_decks"), call("open_deck", "deck_id" to "deck-field"),
            call("rename_deck", "name" to "Not kept"), call("import_deck", "text" to "2 Lantern Warden", "name" to "After"), call("list_decks"), call("export_deck", "format" to "PDF"),
        ),
    )
    private val unsaved = Scene(
        "a deck not kept yet", decks, session = chat(),
        calls = listOf(call("rename_deck", "name" to "Only a name"), call("open_deck", "deck_id" to "deck-field"), call("list_decks"), call("deck_propose", "ops" to listOf(op("add", "Lantern Keeper")), "why" to "x (judgment)"), call("undo", "steps" to 9)),
    )
    private val begun = Scene("a deck begun and not kept", decks, session = chat(), calls = listOf(call("deck_propose", "ops" to listOf(op("add", "Lantern Keeper")), "why" to "x (judgment)"), edit(op("add", "Lantern Keeper")), call("open_deck", "deck_id" to "deck-field"), call("list_decks")))
    private val showing = Scene(
        "the pool searched", decks, "deck-lanterns", session = chat(), page = Page.DECKS, settings = hidden,
        calls = listOf(call("show_in_pool"), call("show_in_pool", "query" to "lantern"), call("navigate", "page" to "DECKS"), call("show_in_pool", "clear" to true), call("show_in_pool", "clear" to false, "query" to "nix"), call("show_in_pool", "clear" to "yes", "query" to "nix")),
    )

    // ---- groups ----------------------------------------------------------------------------------------------------------

    private fun groups(vararg of: Any?, replace: Boolean? = null, show: Boolean? = null) = call("set_groups", "groups" to of.toList(), *listOfNotNull(replace?.let { "replace" to it }, show?.let { "show" to it }).toTypedArray())
    private val grouping = Scene(
        "groups made", decks, "deck-lanterns", session = chat(), page = Page.DECKS,
        calls = listOf(
            groups(input("name" to "Third")), groups(input("name" to "Fourth", "cards" to listOf("Ember, the First Light"))), groups(input("name" to "Fifth", "cards" to "Tidecaller Nix")), groups(input("name" to "Sixth"), input("name" to "Seventh"), input("name" to "Eighth"), input("name" to "Ninth")),
            groups(input("name" to "WALLS", "cards" to listOf("Snare of Echoes"))), groups(input("name" to "walls", "color" to 4)), groups(input("name" to "Starters", "cards" to listOf("Lantern Warden", "Quiet Harbour", "Far Lantern"))), call("navigate", "page" to "DECKS"), groups(replace = true, show = false), groups(input("name" to "First"), replace = true), groups(input("cards" to listOf("Quiet Harbour"))), groups(input("name" to "A long name, ".repeat(12))),
        ),
    )

    // ---- a cut that breaks lines, and changes proposed -------------------------------------------------------------------

    private val lines = mapOf(
        "duel/combos/deck-lanterns.json" to """{"combos":[{"name":"First light","needs":["Tidecaller Nix"],"steps":["draw"]},{"name":"Second light","needs":[],"steps":["s Snare of Echoes m1"]},{"name":"Untouched","needs":["Quiet Harbour"],"steps":[]}]}""",
        "ai/playbooks/deck-lanterns.json" to PlaybookCodec.write(
            Playbook(
                "deck-lanterns",
                listOf(
                    Play("line-1", Play.Kind.LINE, "Nix first", needs = listOf("Tidecaller Nix"), steps = listOf(Step("Tidecaller Nix", "Discard"))), Play("card-2", Play.Kind.CARD, "The Nix", cards = listOf("Tidecaller Nix")), Play("line-3", Play.Kind.LINE, "Through the Runner", steps = listOf(Step("Gate Runner", "Link Summon"))),
                    Play("card-4", Play.Kind.CARD, "The Harbour", cards = listOf("Quiet Harbour")),
                ),
                9,
            ),
        ),
    )
    private val breaking = Scene(
        "what a cut breaks", decks, "deck-lanterns", session = chat(), files = lines,
        calls = listOf(edit(op("remove", "Tidecaller Nix")), edit(op("remove", "Tidecaller Nix", "section" to "side")), edit(op("remove", "Gate Runner")), edit(op("remove", "Snare of Echoes"), op("remove", "Snare of Echoes", "section" to "side")), edit(op("remove", "Quiet Harbour", "count" to 1)), edit(op("remove", "Gate Runner"), op("add", "Lantern Keeper"))),
    )

    private val change = listOf(op("add", "Lantern Keeper"), op("remove", "Ash of Lanterns", "count" to 1))
    private val changed = mine.copy(main = codes(1, 1, 1, 2, 2, 3, 103, 4, 6, 6, 7, 14, 14) + id(2))
    private fun print(d: Deck) = Ledger.fingerprint(d, pool::get)
    private fun match(seed: Long, opener: Int, winner: Int) = SeriesMatch(seed, opener, listOf(SeriesGame(opener, winner)), winner)
    private val run = SeriesRun(
        "run-1", "deck-lanterns", "A third Keeper", "Lanterns", "With a Keeper", print(mine), print(changed), 6, "search-v0", "Fast",
        opponents = listOf(OpponentRun("deck-field", "Embers of the field", 1.0, a = (0L..5L).flatMap { listOf(match(it, 0, 1), match(it, 1, (it % 2).toInt())) }, b = (0L..5L).flatMap { listOf(match(it, 0, 0), match(it, 1, 0)) })), at = BEGAN, complete = true,
    )
    private val runs = listOf(run, run.copy(id = "run-2", deck = "deck-field"), run.copy(id = "run-3", complete = false), run.copy(id = "run-4", printB = "another")).associate { "duel/${SeriesCodec.FOLDER}/${it.id}.json" to SeriesCodec.encode(it) } + ("duel/${SeriesCodec.FOLDER}/torn.json" to "{")
    private fun propose(vararg more: Pair<String, Any?>) = call("deck_propose", "ops" to change, *more)
    private fun measured(run: String) = propose("why" to "It was played.", "expect" to listOf(input("metric" to "Match win", "measured_by" to "series", "run" to run)))
    private val proposing = Scene(
        "changes proposed", decks, "deck-lanterns", session = chat(said = "It opens 62% of the time, and 70% with the Keeper; between 60% and 75%, or 3 more hands."), files = lines + runs, page = Page.DECKS,
        calls = listOf(
            measured("run-1"), measured("run-2"), measured("run-3"), measured("run-4"), measured("run-9"), measured("torn"), propose("why" to "x", "expect" to listOf(input("metric" to "Match win", "measured_by" to "series"))),
            propose("why" to "It opens better.", "expect" to listOf(input("metric" to "Opens", "before" to 62, "after" to 70, "low" to 60, "high" to 75, "measured_by" to "games"))), propose("why" to "It opens better.", "expect" to listOf(input("metric" to "Hands", "after" to 3, "unit" to " hands", "measured_by" to "guesswork"))), propose("why" to "It opens better.", "expect" to listOf(input("metric" to "Opens", "after" to 71))),
            propose("why" to "It opens better.", "expect" to listOf(input())), propose("title" to " ", "why" to "Better (JUDGMENT)."), propose("title" to "A third Keeper", "why" to "Better (judgment).", "evidence" to listOf("one", "two")), propose("why" to "Better."), propose(),
            call("deck_propose", "why" to "Better (judgment).", "ops" to listOf(op("move", "Quiet Harbour", "section" to "main", "to_section" to "side", "count" to 1), op("add", "Snare of Echoes", "section" to "side"), op("remove", "Tidecaller Nix"), op("remove", "Tidecaller Nix", "section" to "side"), op("add", "zzzz"))),
            call("deck_propose", "why" to "Better (judgment).", "ops" to listOf(op("add", "Hollow Archive"), op("add", "zzzz"))), call("deck_propose", "why" to "Better (judgment).", "ops" to listOf(op("move", "Ash of Lanterns", "section" to "main", "to_section" to "main"))), call("deck_propose", "deck_id" to "deck-field", "why" to "Better (judgment).", "ops" to listOf(op("remove", "Lantern Keeper"))), call("deck_propose", "why" to "Better (judgment).", "ops" to listOf(input("op" to "add"), op("add", "Lantern Keeper"))),
        ),
    )

    private fun proposal(n: Int, deck: String, vararg ops: ProposalOp, state: String = Proposal.OPEN, title: String = "Change $n") = Proposal("prop-$n", deck, title, ops.toList(), "Better (judgment).", at = BEGAN + n, state = state)
    private fun kept(deck: String, vararg of: Proposal) = "ai/proposals/$deck.json" to ProposalCodec.encode(ProposalBook(deck, of.toList()))
    private val proposals = mapOf(
        kept(
            "deck-lanterns", proposal(1, "deck-lanterns", ProposalOp("add", "Lantern Keeper", 1), ProposalOp("move", "Quiet Harbour", 1, "main", "side"), ProposalOp("remove", "Ash of Lanterns", 2, "main"), ProposalOp("add", "zzzz"), ProposalOp("set", "Snare of Echoes", 2)),
            proposal(2, "deck-lanterns", ProposalOp("add", "zzzz"), ProposalOp("add", "Hollow Archive")), proposal(3, "deck-lanterns", ProposalOp("remove", "Gate Runner")),
        ),
        kept("deck-field", proposal(4, "deck-field", ProposalOp("remove", "Lantern Keeper")), proposal(5, "deck-field", ProposalOp("add", "Lantern Keeper", 2))), kept("deck-gone", proposal(6, "deck-gone", ProposalOp("add", "Lantern Keeper"))),
    )
    /** The person's Apply on the card of a proposal kept (`AiHost.applyProposal`): no tool, asked as one. */
    private fun apply(deck: String, id: String) = Call(APPLY, input("deck_id" to deck, "id" to id))
    private val applying = Scene(
        "changes applied by the person", decks, "deck-lanterns", session = chat(), files = proposals, page = Page.DECKS,
        calls = listOf(apply("deck-gone", "prop-6"), apply("deck-lanterns", "prop-2"), apply("deck-field", "prop-4"), apply("deck-lanterns", "prop-1"), call("save_deck"), apply("deck-lanterns", "prop-1"), call("undo"), call("save_deck"), apply("deck-field", "prop-5"), apply("deck-field", "prop-4"), apply("deck-lanterns", "prop-3"), call("proposals_scored")),
    )

    private fun game(n: Int, deck: String, print: Deck, won: Boolean) = TestGame("game-$n", BEGAN + n * DAY, deck, "deck-field", "Embers of the field", if (n % 2 == 0) "first" else "second", result = if (won) "W" else "L", deckPrint = print(print))
    private val done = Proposal(
        "prop-1", "deck-lanterns", "A third Keeper", listOf(ProposalOp("add", "Lantern Keeper")), "Measured.", expect = listOf(Expect("Match win", 40.0, 60.0, 50.0, 70.0)), at = BEGAN, state = Proposal.APPLIED, decidedAt = BEGAN + 20 * DAY,
        fromPrint = print(mine), toPrint = print(changed),
    )
    private val scored = Scene(
        "changes held to the games since", decks, "deck-lanterns", session = chat(),
        prep = PrepDoc(games = (1..15).map { game(it, "deck-lanterns", mine, it % 3 == 0) } + (21..40).map { game(it, "deck-lanterns", changed, it % 3 != 0) } + (41..52).map { game(it, "deck-field", mine, true) }),
        // One deck's alone are told: a folder's files come in an order of the disk's own.
        files = mapOf(kept("deck-lanterns", done, done.copy(id = "prop-2", title = "The same again"), done.copy(id = "prop-3", state = Proposal.DECLINED)), kept("deck-field", done.copy(id = "prop-7", deckId = "deck-field", title = "Theirs", expect = emptyList())), kept("deck-gone", done.copy(id = "prop-8", deckId = "deck-full", state = Proposal.OPEN))),
        calls = listOf(call("proposals_scored"), call("proposals_scored", "nonsense" to 1)),
    )

    val scenes = listOf(editing, crowded, stepping, many, making, unsaved, begun, showing, grouping, breaking, proposing, applying, scored)
}
