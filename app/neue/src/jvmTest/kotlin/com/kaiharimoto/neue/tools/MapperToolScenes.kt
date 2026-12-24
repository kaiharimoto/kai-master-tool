package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.effects.FxCheck
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.BoardGoal
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzles
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSet
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSuite
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat

/** What the Mapper's tools are asked, on the engine's own reference cards: some of them written, the rest blanks to the search. */
object MapperToolScenes {
    val cards = FxRef.cards
    private val r = FxRef
    private fun codes(vararg of: Pair<Int, Int>) = of.flatMap { (code, n) -> List(n) { CardId(code) } }
    private val blanks = arrayOf(r.WARDEN to 3, r.ECHO to 3, r.MANDATE to 3, r.EMBER to 3)
    private val small = Deck(codes(r.SCOUT to 2, r.LAMP to 1, *blanks), codes(r.BRIDGE to 1), codes(r.VEIL to 2))
    private val decks = listOf(
        Kept("deck-ref", "Reference", small, null, BEGAN),
        Kept("deck-more", "More of them", Deck(codes(r.SCOUT to 1, r.LAMP to 2, *blanks), codes(r.BRIDGE to 1), emptyList()), null, BEGAN + 1),
        Kept("deck-plain", "Nothing written", Deck(codes(*blanks), emptyList(), emptyList()), null, BEGAN + 2),
    )

    /** The cards of [codes] written, each with what its check still asks accepted. */
    private fun written(vararg codes: Int): Map<String, String> = codes.toList().associate { "effects/$it.json" to FxCodec.encode(FxRef.script(it)) } + codes.toList().associate { code ->
        val report = FxCheck.full(FxRef.script(code), FxRef.card(code))
        "effects/$code.review.json" to FxReviews.encode(FxReview(card = code, accepted = report.findings.map { FxReview.Accepted(it.key, "Made up.", BEGAN) }))
    }
    private val library = written(r.SCOUT, r.LAMP, r.BRIDGE, r.VEIL)
    private val every = arrayOf("mapper_library", "mapper_starters", "mapper_map", "mapper_preset", "deck_compare", "mapper_ablate", "mapper_stress", "deck_ratios", "mapper_solve")

    private fun on(name: String, open: String? = "deck-ref", files: Map<String, String> = library, calls: List<Call>) =
        Scene(name, decks, open, session = chat(), banlists = DeckToolScenes.banlists, files = files, calls = calls)

    private val odd = on("words that are none", calls = misshapen(*every))
    private val unsaved = on("no deck saved", null, calls = every.flatMap { badly(it) } + listOf(
        call("mapper_ablate", "card" to "engine"), call("mapper_library", "deck_id" to "deck-ref"), call("mapper_starters", "deck_id" to "deck-ref"), call("mapper_starters", "deck_id" to "deck-ref", "run" to true), call("mapper_library", "deck_id" to "open"),
    ))
    // A run of the default size takes a debug build a while: only its refusal is asked beside the small ones.
    private val mapping = on("a deck mapped", calls = every.filterNot { it == "mapper_map" }.flatMap { badly(it) } + badly("mapper_map").drop(1) + listOf(
        call("mapper_starters"), call("mapper_starters", "second" to true), call("mapper_starters", "card" to "Nobody"), call("mapper_starters", "deck_id" to "deck-more", "run" to true),
        call("mapper_starters", "run" to true, "pairs" to false), call("mapper_library"), call("mapper_library", "second" to true), call("mapper_starters", "card" to "Example Scout"), call("mapper_starters", "run" to true, "second" to true),
        call("mapper_library", "limit" to 1), call("mapper_library", "limit" to 99, "weights" to input("bodies" to 2, "nothing" to 1)), call("mapper_library", "filters" to listOf(input("head" to "bodies", "min" to 1), input("head" to "luck", "min" to 1))),
        call("mapper_library", "uses" to listOf("Example Lamp"), "avoids" to listOf("Nobody")), call("mapper_library", "preset" to "nothing"), call("mapper_library", "preset" to "interruptions"), call("mapper_library", "board" to "none such"),
        call("mapper_map", "cards" to listOf("Example Scout", "Example Lamp")), call("mapper_map", "cards" to listOf("Example Warden")), call("mapper_map", "cards" to listOf("Example Scout", "Nobody")), call("mapper_map", "cards" to listOf("Example Scout", "Example Echo"), "second" to true, "seed" to 5),
        call("mapper_map", "deck_id" to "deck-more"), call("mapper_map", "hands" to 20, "seed" to 3), call("mapper_library"), call("mapper_map", "deck_id" to "deck-ref", "hands" to 12, "second" to true),
    ))
    private val presets = on("presets kept", files = library + ("effects/${MapperPaths.presets("deck-ref")}" to """{"presets":[{"id":"p1","name":"Mine","weights":{"bodies":1.0}}]}"""), calls = listOf(
        call("mapper_preset", "name" to "Wide", "weights" to input("bodies" to 2), "filters" to listOf(input("head" to "bodies", "min" to 1)), "why" to "It fills the field"), call("mapper_preset", "name" to "wide", "weights" to input("hand" to 1)),
        call("mapper_preset", "name" to "mine", "weights" to input("hand" to 1)), call("mapper_preset", "remove" to "Mine"), call("mapper_preset", "remove" to "nobody's"), call("mapper_library", "preset" to "Wide"), call("mapper_library", "preset" to "p1"),
        call("mapper_preset", "name" to "Odd", "filters" to listOf(input("head" to "luck")), "uses" to listOf("Nobody")), call("mapper_preset", "remove" to "WIDE"), call("mapper_preset", "remove" to "wide"),
    ))
    private val versions = on("two versions", calls = listOf(
        call("deck_compare", "changes" to listOf(input("out" to "Example Lamp", "into" to "Example Scout")), "hands" to 100, "interruptions" to 1), call("deck_compare", "changes" to listOf(input("out" to "Example Lamp")), "hands" to 100, "filters" to listOf(input("head" to "bodies", "min" to 1)), "seed" to 4, "second" to true),
        call("deck_compare", "changes" to listOf(input("out" to "Example Lamp", "copies" to 3))), call("deck_compare", "changes" to listOf(input("copies" to 1))), call("deck_compare", "changes" to listOf(input("out" to "Nobody"))), call("deck_compare", "changes" to listOf(input("into" to "Nobody"))),
        call("deck_compare", "changes" to emptyList<Any>()), call("deck_compare", "variant_deck_id" to "deck-none"), call("deck_compare", "variant_deck_id" to "deck-more", "hands" to 100, "filters" to listOf(input("head" to "bodies", "min" to 1), input("head" to "luck"))),
        call("deck_compare", "changes" to listOf(input("out" to "Example Scout", "into" to "Example Knight")), "hands" to 100),
        call("mapper_ablate", "card" to "Example Lamp", "hands" to 50, "interruptions" to 2, "seed" to 9), call("mapper_ablate", "card" to "Example Scout", "hands" to 50, "copies" to "all", "second" to true), call("mapper_ablate", "card" to "Example Scout", "hands" to 50, "copies" to "all"), call("mapper_ablate", "card" to "Example Paladin"), call("mapper_ablate", "card" to "Nobody"),
        call("mapper_ablate", "card" to " ENGINE ", "hands" to 50, "interruptions" to 9, "second" to true), call("mapper_ablate", "card" to "engine", "hands" to 50, "copies" to "all"),
    ))
    private val searched = on("the ratios searched", calls = listOf(
        call("deck_ratios"), call("deck_ratios", "run" to true, "hands" to 100, "swaps" to listOf(input("add" to "Example Scout", "cut" to "Example Lamp"), input("add" to "Example Warden", "cut" to "Example Lamp"))), call("deck_ratios"),
        call("deck_ratios", "run" to true, "swaps" to listOf(input("add" to "Example Warden", "cut" to "Example Echo"))), call("deck_ratios", "run" to true, "swaps" to listOf(input("add" to "Example Scout", "cut" to "Example Scout"))), call("deck_ratios", "run" to true, "swaps" to listOf(input("add" to "Example Scout"))),
        call("deck_ratios", "run" to true, "swaps" to listOf(input("add" to "Nobody", "cut" to "Example Lamp"))), call("deck_ratios", "run" to true, "hands" to 100, "most" to 1, "field" to false, "second" to true),
        call("mapper_stress", "cards" to listOf("Example Veil"), "propose" to true, "why" to "They may hold it"), call("deck_ratios", "run" to true, "hands" to 100, "most" to 1),
        call("edit_deck", "ops" to listOf(input("op" to "remove", "card" to "Example Lamp"))), call("deck_ratios"),
    ))
    private val stressed = on("stress tested", files = library + ("effects/${MapperPaths.suite("deck-ref")}" to StressSuite(sets = listOf(StressSet(listOf(r.WARD), at = BEGAN))).encode()), calls = listOf(
        call("mapper_stress"), call("mapper_stress", "cards" to listOf("Example Veil")), call("mapper_starters", "run" to true, "pairs" to false), call("mapper_stress", "cards" to listOf("Example Veil"), "boards" to 3), call("mapper_stress"), call("mapper_stress", "cards" to listOf("Example Veil"), "propose" to true),
        call("mapper_stress", "cards" to listOf("Example Ward")), call("mapper_stress", "cards" to listOf("Nobody")), call("mapper_stress", "cards" to listOf("Example Veil"), "boards" to 1, "card" to "Example Scout"), call("mapper_stress", "cards" to listOf("Example Veil"), "boards" to 1, "card" to "Nobody"),
        call("mapper_stress", "cards" to listOf("Example Veil", "Example Veil"), "second" to true), call("mapper_library"), call("mapper_stress", "cards" to listOf("Example Echo"), "propose" to true), call("mapper_stress", "second" to true),
    ))
    private val bare = on("nothing it can play", "deck-plain", calls = listOf(
        call("mapper_starters", "run" to true), call("mapper_map", "hands" to 5), call("mapper_ablate", "card" to "engine"), call("mapper_ablate", "card" to "Example Echo"), call("deck_ratios", "run" to true), call("deck_compare", "changes" to listOf(input("out" to "Example Echo"))), call("mapper_stress"),
    ))
    private val torn = on("files that do not read", files = library + mapOf(
        "effects/${MapperPaths.library("deck-ref", true)}" to "{\"boards\": 7", "effects/${MapperPaths.suite("deck-ref")}" to "{", "effects/${MapperPaths.library("deck-more", false)}" to "[",
    ), calls = listOf(
        call("mapper_library"), call("mapper_library", "second" to true), call("mapper_library", "deck_id" to "deck-more", "second" to true), call("mapper_starters", "run" to true), call("mapper_map", "hands" to 5), call("mapper_starters"),
    ))

    // ---- puzzles ------------------------------------------------------------------------------------------------------

    private fun slot(code: Int, at: Int) = FxRef.Slot(code, at)
    private val pawns = List(5) { r.PAWN }
    private fun position(you: FxRef.Side, phase: DuelPhase = DuelPhase.MAIN1): DuelGame = FxRef.game(you, FxRef.Side(deck = pawns), 3, 0, phase).first
    private fun puzzle(id: String, title: String, game: DuelGame, goal: BoardGoal, at: Long) = "duel/puzzles/$id.json" to MapPuzzles.encode(MapPuzzles.of(game, "self", goal, id, title, "", at)!!)
    private val solving = on("puzzles", files = library + mapOf(
        puzzle("p-reach", "A first hit", position(FxRef.Side(hand = listOf(r.LAMP), field = listOf(slot(r.SCOUT, 0)), deck = pawns, extra = listOf(r.BRIDGE))), BoardGoal.TheirLp(6_400), BEGAN),
        puzzle("p-never", "Too much", position(FxRef.Side(hand = listOf(r.LAMP), deck = pawns)), BoardGoal.TheirLp(0), BEGAN + 1),
        "duel/puzzles/torn.json" to "{",
    ), calls = listOf(
        // Kotlin solves with whatever of the written effects has been read by then, none at first: another tool reads them.
        call("mapper_stress"), call("mapper_solve"), call("mapper_solve", "id" to "p-reach"), call("mapper_solve", "id" to "p-never"), call("mapper_solve", "id" to "p-none"), call("mapper_solve", "id" to " "),
    ))
    private val unposed = on("no puzzles", calls = listOf(call("mapper_solve")))

    val scenes = listOf(odd, unsaved, mapping, presets, versions, searched, stressed, bare, torn, solving, unposed)
}
