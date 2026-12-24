package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.bench.Bench
import com.kaiharimoto.mastertool.core.shootout.bench.BenchInput
import com.kaiharimoto.mastertool.core.shootout.bench.Opponent
import com.kaiharimoto.mastertool.core.shootout.bench.Reasons
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutRun
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.shootout.store.AiVerdict
import com.kaiharimoto.mastertool.core.shootout.store.PairPick
import com.kaiharimoto.mastertool.core.shootout.store.RoleLean
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutLog
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriorsCodec
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.shootout.store.TrialNote
import com.kaiharimoto.mastertool.core.shootout.store.TrustSettings
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What Shootout's tools are asked, over hands judged by a rule: the more of the first card, the better. */
object ShootoutToolScenes {
    private val mine = Deck(codes(1, 1, 1, 2, 2, 3, 103, 4, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4))
    private val theirs = Deck(codes(3, 3, 3, 4, 4, 7, 7, 13), emptyList(), codes(5, 14))
    private val groups = DeckGroups(
        listOf(DeckGroup("g-start", "Starters", 2, 0), DeckGroup("g-wall", "Walls", 0, 1)),
        mapOf(id(1) to "g-start", id(2) to "g-start", id(6) to "g-wall"),
    )
    private val plans = mapOf(Turn.FIRST to SidePlan(codes(14, 14), codes(7, 7), "They clear the field."), Turn.SECOND to SidePlan(codes(14), codes(4)))
    private val back = mapOf(Turn.FIRST to SidePlan(codes(13), codes(14)), Turn.SECOND to SidePlan(codes(13), codes(5)))

    private fun siding(m: String, name: String, against: String, plans: Map<Turn, SidePlan>) =
        DeckSiding(listOf(plans.entries.fold(Matchup(m, name, against)) { at, (turn, plan) -> at.withPlan(turn, plan) }))

    internal val decks = listOf(
        Kept("deck-lanterns", "Lanterns", mine, SidingCodec.write(DeckToolScenes.grouped, siding("m-embers", "Embers of the field", "deck-field", plans)), BEGAN),
        Kept("deck-field", "Embers of the field", theirs, SidingCodec.write(null, siding("m-lanterns", "Lanterns", "deck-lanterns", back)), BEGAN + DAY),
        Kept("deck-spare", "Spare", Deck(codes(2, 2), emptyList(), emptyList()), null, BEGAN + 2 * DAY),
        Kept("deck-tide", "Tide", Deck(codes(4, 7, 7, 1, 2, 2, 6) + CardId(912_345_678), emptyList(), emptyList()), null, BEGAN + 3 * DAY),
    )
    private val webs = WebLibrary(listOf(DeckWeb("web-1", "The regional", entries = listOf(WebEntry("deck-lanterns", mine = true), WebEntry("deck-field", share = 20)))))

    private val priors = ShootoutPriors(
        leans = listOf(RoleLean("Starters", 1, "They begin everything."), RoleLean("Walls", -1, on = false)),
        pairs = listOf(PairPick(id(1).value, id(2).value, "The Keeper searches the Warden's card.")),
        model = "example-large", at = BEGAN, summary = "Lanterns want a Warden.",
    )

    private val pool: Map<CardId, Card> = DeckToolScenes.cards.flatMap { c -> (c.alternateIds + c.id).map { it to c } }.toMap()

    /** [answers] hands judged by the rule, with Ai's beside some of them, reasons, notes and what the person set of trust. */
    internal fun judged(opponent: String?, answers: Int, priors: ShootoutPriors? = null, taught: Boolean = false, wall: Boolean = false): String {
        val against = opponent?.let { Opponent(it, "Embers of the field", theirs) }
        val input = BenchInput(mine, pool::get, groups, against, if (against == null) emptyMap() else plans, if (against == null) emptyMap() else back, priors = priors)
        val bench = Bench.of(input)
        val run = ShootoutRun(bench, ShootoutLog(deck = "deck-lanterns", opponent = opponent), seed = 5)
        repeat(answers) { i ->
            val at = 1_600_000_000_000L + i * 7_000L
            // With [wall], only a card of the second group matters, enough for its pattern to be called.
            fun worth(ids: List<Int>) = if (wall) (if (id(6).value in ids) 8 else 0) else ids.count { it == id(1).value } * 2 + ids.toSet().size + i % 3 - 4
            when (val p = run.next()) {
                is Proposal.Rate -> run.answer(p, Answer.entries[(4 - worth(bench.ids(p.hand)) / 2).coerceIn(0, 4)], "t-$i", at = at, ms = 3_000, session = "s-1")
                is Proposal.Compare -> run.prefer(p, worth(bench.ids(p.left)) >= worth(bench.ids(p.right)), "t-$i", at = at, session = "s-1")
            }
        }
        if (!taught) return ShootoutCodec.encode(run.log)
        val rated = run.log.trials.filter { it.kind == StoredTrial.RATE }
        val ais = rated.mapIndexedNotNull { i, t ->
            val p = bench.proposal(t) as? Proposal.Rate ?: return@mapIndexedNotNull null
            val said = Answer.entries[(Answer.entries.first { it.name == t.answer }.ordinal + if (i % 4 == 3) 2 else i % 2).coerceIn(0, 4)]
            bench.aiAnswer(p, AiVerdict(answer = said.name, sure = 0.7 + 0.05 * (i % 6), why = "It opens.", model = "example-large", kind = bench.kindOf(p).key, print = bench.print, asked = t.at - 1_000), "${t.id}~ai", t.at + 500, of = t.id, mode = "apprentice", session = "s-1")
        }
        val log = run.log.copy(
            trials = run.log.trials.mapIndexed { i, t ->
                if (t.kind != StoredTrial.RATE || i % 3 == 0) t
                else t.copy(tags = listOf(if (i % 2 == 0) Reasons.BRICKED else Reasons.INTERRUPTED), decisive = t.hand.first())
            } + ais,
            notes = listOf(TrialNote(rated.first().id, "Only wins if they have nothing for the Warden", BEGAN), TrialNote(rated.last().id, "Nothing for the Warden again", BEGAN + 1)),
            trust = TrustSettings(bar = 0.85, solo = true),
        )
        return ShootoutCodec.encode(log)
    }

    private const val RUBRIC = "# Rubric: Lanterns against Embers of the field\n\n- A Warden and a wall is a lean win.\n- Two Ash of Lanterns is a loss."
    private val lastSaid = chat(turns = listOf(ChatTurn.user("I win 61% of the hands with a Warden.")))

    /** Kotlin reaches the rubric from Ai's folder, so not before there is one: any app in use has it. */
    private val soul = "ai/SOUL.md" to "Be plain."

    private fun every() = listOf(
        call("shootout_state"), call("shootout_results"),
        call("shootout_whatif"), call("shootout_whatif", "from" to "nobody"), call("shootout_whatif", "to" to "Gate Runner"),
        call("shootout_whatif", "from" to " lantern warden ", "to" to "Ash of Lanterns"), call("shootout_whatif", "from" to "Warden"),
        call("shootout_whatif", "to" to id(103).value.toString()), call("shootout_whatif", "from" to "lantern"), call("shootout_whatif", "from" to "Warden", "to" to id(1).value.toString()),
    )

    private val closed = Scene(
        "Shootout not opened", decks, "deck-lanterns", webs, session = chat(),
        calls = listOf("shootout_state", "shootout_results", "shootout_whatif", "shootout_judge", "shootout_priors", "shootout_rubric").flatMap { badly(it) },
    )
    private val refused = Scene("a deck too small", decks, "deck-spare", webs, session = chat(), shootout = "deck-spare" to null, calls = listOf(call("shootout_state"), call("shootout_rubric", "action" to "read")))
    private val fresh = Scene("nothing judged", decks, "deck-lanterns", webs, session = chat(), shootout = "deck-tide" to null, calls = every())

    private val alone = Scene(
        "the deck alone", decks, "deck-lanterns", webs, session = chat(), shootout = "deck-lanterns" to null,
        files = mapOf(ShootoutPaths.file("deck-lanterns", null) to judged(null, 40, priors), ShootoutPaths.priors("deck-lanterns", null) to ShootoutPriorsCodec.encode(priors)),
        calls = every(),
    )
    private val against = Scene(
        "a matchup taught", decks, "deck-tide", webs, session = lastSaid, shootout = "deck-lanterns" to "deck-field", settings = ai { it.copy(name = "Lamplighter") },
        files = mapOf(ShootoutPaths.file("deck-lanterns", "deck-field") to judged("deck-field", 60, taught = true), ShootoutPaths.rubric("deck-lanterns", "deck-field") to RUBRIC, soul),
        calls = every() + call("shootout_priors") +
            listOf(
                call("shootout_rubric", "action" to "read"),
                call("shootout_rubric", "action" to "burn"),
                call("shootout_rubric", "action" to "add"),
                call("shootout_rubric", "action" to "add", "text" to "A Warden wins 74% of the time."),
                call("shootout_rubric", "action" to "add", "text" to "A Warden wins 61% of the time."),
                call("shootout_rubric", "action" to "add", "text" to "A Warden and a wall is a lean win."),
                call("shootout_rubric", "action" to "add", "text" to "x".repeat(6_000)),
                call("shootout_rubric", "action" to "replace", "text" to "One Ash is fine."),
                call("shootout_rubric", "action" to "replace", "old_text" to "Two Ash"),
                call("shootout_rubric", "action" to "replace", "old_text" to "Two Ash", "text" to "Two Ash of Lanterns lose 88% of the time."),
                call("shootout_rubric", "action" to "replace", "old_text" to "Two Ash", "text" to "Two Ash of Lanterns is a clear loss."),
                call("shootout_rubric", "action" to "replace", "old_text" to "Three Ash", "text" to "None."),
                call("shootout_rubric", "action" to "remove"),
                call("shootout_rubric", "action" to "remove", "text" to "Two Ash"),
                call("shootout_rubric", "action" to "remove", "old_text" to "Two Ash"),
                call("shootout_rubric", "action" to "read"),
                call("shootout_state"),
            ),
    )
    private val first = Scene("the first rule", decks, "deck-tide", webs, session = chat(), files = mapOf(soul), shootout = "deck-tide" to null, calls = listOf(call("shootout_rubric", "action" to "read"), call("shootout_rubric", "action" to "add", "text" to "It wants a Keeper.")))
    private val odd = Scene("words that are none", decks, "deck-lanterns", webs, session = chat(), shootout = "deck-lanterns" to null, calls = misshapen("shootout_judge", "shootout_rubric"))

    val scenes = listOf(odd, closed, refused, fresh, alone, against, first)
}
