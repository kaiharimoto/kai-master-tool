package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckChange
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesWords
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesReading
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.coach.ReviewWords
import com.kaiharimoto.mastertool.core.duel.ai.DuelMoves
import com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers
import com.kaiharimoto.mastertool.core.duel.ai.AiTable
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderWords
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.duel.search.Regret
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.SearchWords
import com.kaiharimoto.mastertool.core.duel.search.Seen
import com.kaiharimoto.mastertool.core.duel.search.ValueProposal
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderSeeds
import com.kaiharimoto.neue.duel.DuelCombos
import com.kaiharimoto.neue.duel.SearchSeat
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.ai.Secrets
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.replay.Past
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.search.TurnLine
import com.kaiharimoto.mastertool.core.duel.search.TurnSearch
import com.kaiharimoto.mastertool.core.duel.search.TurnSolve
import com.kaiharimoto.mastertool.core.duel.search.TurnValue
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.effects.goldfishKit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import kotlin.math.roundToInt
import kotlinx.serialization.json.JsonObject

/**
 * Ai at the duel table (1.0.76): the table read as one seat sees it, moves played out on it at a pace
 * the person can follow, a peek written in the log when knowledge is *auto*, the log, a new duel, and a
 * deck's combos. Everything goes through the same `Duels` the page's clicks use, so what Ai does is on
 * the table, in the log and in the undo as if the person had done it.
 */
internal class AiDuel(private val h: NeueHolders) {
    private val duels get() = h.duel
    private val prefs get() = h.neue.prefs.duel

    private fun ok(content: String, summary: String) = MetaAnswer(content, summary)
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? {
        if (name == "value_propose") return propose(i)
        if (name == "match_request") return matchRequest(i)
        if (name == "match_results") return matchResults(i)
        if (!name.startsWith("duel_")) return null
        duels.useIndex(h.builder.index)
        // A networked table is two people's: Ai neither reads nor moves either seat there (Phase C, AiTable).
        AiTable.refusal(name, ToolArgs.string(i, "action"), networked = duels.role != null)?.let { return fail(it) }
        return when (name) {
            "duel_state" -> state(i)
            "duel_moves" -> moves(i)
            "duel_solve" -> solve(i)
            "duel_act" -> act(i)
            "duel_peek" -> peek(i)
            "duel_log" -> log(i)
            "duel_setup" -> setup(i)
            "duel_combo" -> combo(i)
            "duel_ruling" -> ruling(i)
            "duel_watch" -> watch(i)
            "duel_records" -> records(i)
            "duel_ladder" -> ladder()
            "duel_review" -> review(i)
            "duel_search" -> search(i)
            "duel_opponent" -> opponent(i)
            else -> null
        }
    }

    /** The seat Ai acts as: the one asked for, else the page's; on one player's table, the only one. */
    private fun seat(i: JsonObject): Int {
        val g = duels.game
        if (g?.state?.solo == true) return 0
        return (ToolArgs.int(i, "seat") ?: prefs.aiSeat).coerceIn(0, 1)
    }

    /**
     * Whose eyes Ai reads with: the person's knowledge setting, always (1.0.85 — before, a `perspective` of full
     * or the other seat read the person's hand with no peek logged). Only with full knowledge may Ai ask for
     * another view, as a tester does.
     */
    private fun perspective(i: JsonObject): String =
        if (prefs.aiKnowledge == DuelBrief.FULL) ToolArgs.string(i, "perspective")?.takeIf { it in DuelBrief.PERSPECTIVES } ?: prefs.aiKnowledge
        else prefs.aiKnowledge

    /** The seat Ai reads as: its own, unless it has full knowledge. */
    private fun readerSeat(i: JsonObject): Int = if (prefs.aiKnowledge == DuelBrief.FULL) seat(i) else aiSeat()

    /** The seat Ai plays: the page's, or seat 0 on one player's table. */
    private fun aiSeat(): Int = if (duels.game?.state?.solo == true) 0 else prefs.aiSeat

    private fun state(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table: ask the person to start one (New duel).")
        val seat = readerSeat(i)
        val p = perspective(i)
        val viewer = DuelBrief.viewer(p, seat)
        // The table in full (Phase C stage 2): this turn's moves too, in the words that seat saw them.
        val history = DuelBrief.turnLines(g, viewer, duels.catalog, duels.folds(g))
        val text = DuelBrief.describe(g.state, viewer, duels.catalog, g.header.seed, seat, duels.tally(viewer), duels.rulings, history) +
            if (p == DuelBrief.AUTO) "\n\nKnowledge: auto — duel_peek if a hidden card would change your play; every peek is logged." else ""
        return ok(text, "Read the duel table")
    }

    /**
     * The moves Ai's seat may make now (Phase C stage 2, `DuelMoves`), each the op `duel_act` takes; read-only. Always its
     * own seat's, whatever its knowledge: a menu of the person's moves would be a list of their cards.
     */
    private fun moves(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table: ask the person to start one (New duel).")
        val seat = aiSeat()
        val s = g.state
        val only = ToolArgs.string(i, "card")?.trim()?.takeIf { it.isNotEmpty() }?.let { q ->
            when (val l = DuelCommand.lookup(q, s, seat, duels.catalog, DuelCommand.Want.TARGET, secret = g.header.seed)) {
                is DuelCommand.Lookup.One -> l.uid
                is DuelCommand.Lookup.Many -> return fail("“$q” could be ${l.names.joinToString(" or ")}: give its coordinate.")
                is DuelCommand.Lookup.None -> return fail(l.why)
            }
        }
        val menu = DuelMoves.menu(s, seat, duels.catalog, g.header.seed, only)
        if (menu.isEmpty()) return ok(if (only != null) "No move for that card now." else "No moves now.", "Read the moves")
        val cap = (ToolArgs.int(i, "limit") ?: DuelMoves.CAP).coerceIn(10, 600)
        val head = "Your moves as ${DuelWords.seatLabel(s, seat)} — each `op` exactly as duel_act takes it; add a zone to put a card elsewhere (s h2 m4):"
        return ok(head + "\n" + DuelMoves.words(menu, cap), "Read ${menu.sumOf { it.moves.size }} moves")
    }

    /**
     * The best whole turn for Ai's seat (Phase E, E.2; `TurnSolve`), read-only: searched off the frame thread on the table as
     * its seat sees it — with full knowledge, as it is — and handed back in words for Ai to play with `duel_act`.
     */
    private suspend fun solve(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table: ask the person to start one (New duel).")
        val seat = aiSeat()
        TurnSolve.refusal(g, seat)?.let { return fail(it) }
        val knows = if (prefs.aiKnowledge == DuelBrief.FULL) DuelBrief.FULL else DuelBrief.SELF
        val budget = (ToolArgs.int(i, "budget") ?: TurnSearch.DEFAULT_BUDGET).coerceIn(1_000, 200_000)
        val kit = h.goldfishKit()
        val ctx = currentCoroutineContext()
        val s = withContext(Dispatchers.Default) { TurnSolve.solve(g, seat, kit, knows, budget) { !ctx.isActive } }
            ?: return fail(TurnSolve.refusal(g, seat) ?: "The turn could not be solved.")
        val r = s.result
        fun name(code: Int) = h.builder.index.byId(CardId(code))?.name ?: "#$code"
        fun uidName(u: Int) = s.fork.state.cards[u]?.code?.let(::name) ?: "a card"
        val words = TurnLine.words(r.steps, seat, ::name, ::uidName)
        val text = buildString {
            append("Your best turn as ${DuelWords.seatLabel(g.state, seat)}")
            append(if (knows == DuelBrief.FULL) ", on the table as it is:\n" else ", on the table as your seat sees it:\n")
            if (words.isEmpty()) append(TurnSolve.nothing(r.complete)).append('\n')
            else words.forEachIndexed { k, w -> append("${k + 1}. $w\n") }
            append("It comes to: ${r.parts?.let(TurnValue::words) ?: "nothing to measure"}.\n")
            s.problem?.let { append("It could not be played out to the end on the search's table: $it\n") }
            append(if (r.complete) "Every line was searched" else if (words.isEmpty()) "Not every line was searched" else "The search was cut short: this is the best line it found")
            append(" (${r.moves} engine moves, ${r.positions} tables).\n")
            // What the search could not weigh: with full knowledge their cards are seen, but they still use none.
            append(if (knows == DuelBrief.FULL) TurnSolve.ASSUMES_SEEN else TurnSolve.ASSUMES).append('\n')
            append("Play it with duel_act, a step at a time; the effects' choices are yours to make as the line says.")
        }
        return ok(text, "Solved the turn: ${words.size} steps")
    }

    private suspend fun act(i: JsonObject): MetaAnswer {
        val mineNow = aiSeat()
        // What Ai says into the duel's record never names its hidden cards (1.0.81): the record is what replays show.
        val ops = ToolArgs.strings(i, "ops").filter { it.isNotBlank() }.map { op ->
            val g = duels.game
            val word = op.trim().substringBefore(' ').lowercase()
            if (g != null && (word == "say" || word == "chat" || word == "note" || word == "lock")) {
                word + " " + Secrets.redact(op.trim().substringAfter(' ', ""), g.state, 1 - mineNow, mineNow, duels.catalog).text
            } else op
        }
        if (ops.isEmpty()) return fail("No ops to play.")
        if (ops.size > DuelHost.MAX_ACTIONS) return fail("That is too many moves at once: at most ${DuelHost.MAX_ACTIONS}")
        if (duels.game == null) return fail("There is no duel on the table: ask the person to start one (New duel).")
        if (duels.replay != null) return fail("A replay is open on the table; the person must close it first.")
        val seat = seat(i)
        val mine = aiSeat()
        // Ai plays its own seat (1.0.79, its own feedback: "I acted as your seat … and the result came back from seat 0's view").
        if (seat != mine && !prefs.aiBothSeats) {
            val s = duels.game!!.state
            return fail("You play ${DuelWords.seatLabel(s, mine)}. ${DuelWords.seatLabel(s, seat)} is the person's: ask them to make that move, " +
                "or to let you move both seats (Ai · Combos › Ai may move both seats). To move the phase on their turn, play the phase op as your own seat: it asks them.")
        }
        h.neue.go(Page.DUEL)
        // A move in a phase gone by (1.0.80): put into the log where it belongs, everything after folded on top.
        ToolArgs.string(i, "at")?.takeIf { it.isNotBlank() }?.let { at -> return past(at, ops, seat) }
        val pace = (ToolArgs.int(i, "pace_ms") ?: prefs.aiPace).toLong().coerceIn(0, 5000)
        // What Ai is told comes through its knowledge setting, always as its own seat — never the acting seat's eyes.
        val viewer = DuelBrief.viewer(prefs.aiKnowledge, mine)
        // Ai's own moves: never the person's, never a trigger for itself (1.0.85).
        duels.aiActing = true
        val report = try { duels.playOut(ops, seat, pace, viewer, guard = true) } finally { duels.aiActing = false }
        val g = duels.game!!
        val after = DuelBrief.describe(g.state, viewer, duels.catalog, g.header.seed, mine, duels.tally(viewer), duels.rulings)
        // Planned as the person's seat, a refusal could name their hidden cards ("Which one: …"): said plainly instead.
        val text = if (seat != mine && !report.played) "Nothing was played for their seat: say the move with #uids you can see, or ask them to make it." else report.text
        return MetaAnswer("$text\n\nThe table now:\n$after", if (!report.played) "Could not play that" else "Played ${report.done} of ${ops.size} moves", isError = !report.played)
    }

    private fun past(at: String, ops: List<String>, seat: Int): MetaAnswer {
        val g = duels.game!!
        val (turn, phase) = Past.parse(at) ?: return fail("“$at” is not a turn and phase: say it like 't2 ep'.")
        val index = Past.indexOf(g.header, g.played, turn, phase)
            ?: return fail("Turn $turn's ${phase.label} Phase is now or still to come: play the moves without 'at'.")
        val before = g.stateAt(index)
        // The duel's secret for `oh2`, and Ai's words kept from naming its hidden cards (Phase C stage 2), as at the present.
        val plan = ComboRunner.plan(before, seat, ops, duels.catalog, g.header.seed, over = true).let { if (it.ok) ComboRunner.redacted(before, seat, it, duels.catalog) else it }
        if (!plan.ok) return fail("Nothing was put in. ${plan.problem}")
        // Into the past as at the present: only what a player may do to cards it cannot see (Phase C, DuelReach).
        ComboRunner.reach(before, seat, plan)?.let { return fail("Nothing was put in. $it: a player does not do that to a card they cannot see.") }
        duels.aiActing = true
        val put = try { duels.insertPast(index, plan.steps.flatMap { it.second }, seat) } finally { duels.aiActing = false }
        if (!put) return fail("Nothing was put in: ${duels.problem ?: "the table refused it"}.")
        val struck = duels.game!!.let { now -> DuelSetup.fold(now.header, now.played).second.size }
        val viewer = DuelBrief.viewer(prefs.aiKnowledge, aiSeat())
        val after = DuelBrief.describe(duels.game!!.state, viewer, duels.catalog, g.header.seed, aiSeat(), duels.tally(viewer), duels.rulings)
        return ok(
            "Put ${ops.size} move(s) into turn $turn's ${phase.label} Phase: ${ops.joinToString("; ")}." +
                (if (struck > 0) " $struck later move(s) no longer fit and are struck through in the log." else "") + "\n\nThe table now:\n$after",
            "Played into turn $turn's ${phase.label} Phase",
        )
    }

    private fun peek(i: JsonObject): MetaAnswer {
        if (prefs.aiKnowledge != DuelBrief.AUTO) return fail("Knowledge is ${prefs.aiKnowledge}, not auto: a peek is not yours to take. Play with what your seat can see.")
        val g = duels.game ?: return fail("There is no duel on the table.")
        val seat = aiSeat()
        val them = 1 - seat
        val reason = ToolArgs.string(i, "reason")?.trim().orEmpty().ifBlank { return fail("Say why you need to look.") }
        val count = (ToolArgs.int(i, "count") ?: 1).coerceIn(1, 10)
        val s = g.state
        fun names(uids: List<Int>) = uids.joinToString(", ") { "#$it ${duels.catalog.nameOf(s.cards.getValue(it))}" }.ifBlank { "nothing" }
        val (what, seen) = when (ToolArgs.string(i, "what")) {
            "their_hand" -> "${DuelWords.possessive(DuelWords.seatName(s, them))} hand" to names(s.seats[them].hand)
            "their_set" -> "${DuelWords.possessive(DuelWords.seatName(s, them))} set cards" to names(s.onField().filter { s.cards[it]?.controller == them && s.cards[it]?.faceUp == false })
            "their_deck_top" -> "the top $count of ${DuelWords.possessive(DuelWords.seatName(s, them))} deck" to names(s.seats[them].deck.take(count))
            "my_deck_top" -> "the top $count of its own deck" to names(s.seats[seat].deck.take(count))
            else -> return fail("Look at their_hand, their_set, their_deck_top or my_deck_top.")
        }
        // The reason is read by the person: it never names Ai's own hidden cards (Secrets, as everything Ai writes there).
        val said = Secrets.redact(reason, s, them, seat, duels.catalog).text
        // Ai's own entry, marked a peek (Phase C): the records count them.
        duels.aiActing = true
        try { duels.act(listOf(DuelAction.Note("${h.ai.name} looked at $what: $said", seat)), seat, peek = true) } finally { duels.aiActing = false }
        return ok("You see $what: $seen. (Written in the log: “${h.ai.name} looked at $what: $said”.)", "Peeked at $what")
    }

    private fun log(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table.")
        val seat = readerSeat(i)
        val viewer = DuelBrief.viewer(perspective(i), seat)
        val count = (ToolArgs.int(i, "count") ?: 40).coerceIn(1, 400)
        var s = DuelSetup.initial(g.header)
        val lines = mutableListOf<String>()
        g.played.forEach { e ->
            val after = (DuelRules.apply(s, e.action, e.seat) as? Outcome.Ok)?.state ?: s
            lines += "${e.i}. ${DuelWords.say(s, after, e, viewer, duels.catalog)}"
            s = after
        }
        return ok(lines.takeLast(count).joinToString("\n").ifBlank { "Nothing has happened yet." }, "Read the duel's log")
    }

    private suspend fun setup(i: JsonObject): MetaAnswer {
        val b = h.builder
        suspend fun deck(id: String?): Triple<String?, String, Deck>? =
            if (id == null) Triple(b.deckId, b.deckName, b.deck)
            else h.deps.deckRepository.byId(id)?.let { Triple(it.entry.id, it.entry.name, it.entry.deck) }
        val mine = deck(ToolArgs.string(i, "deck_id")) ?: return fail("No deck ${ToolArgs.string(i, "deck_id")}.")
        if (mine.third.main.isEmpty()) return fail("${mine.second} has no Main Deck to draw from.")
        val solo = ToolArgs.bool(i, "solo") == true
        val theirs = if (solo) null else deck(ToolArgs.string(i, "opponent_deck_id") ?: mine.first) ?: return fail("No deck ${ToolArgs.string(i, "opponent_deck_id")}.")
        // The seats by name: Ai's own at its seat, the person's at the other (1.0.79: never "You", which read as "You's turn").
        val names = com.kaiharimoto.neue.duel.seatNames(h, aiAtSeat = if (solo) null else prefs.aiSeat)
        duels.start(
            DuelHeader(
                id = "d${System.currentTimeMillis()}",
                seed = System.nanoTime(),
                seats = listOf(
                    SeatSetup(names[0], mine.third.main.map { it.value }, mine.third.extra.map { it.value }, mine.first, mine.second),
                    if (theirs == null) SeatSetup(names[1])
                    else SeatSetup(names[1], theirs.third.main.map { it.value }, theirs.third.extra.map { it.value }, theirs.first, theirs.second),
                ),
                solo = solo,
                created = System.currentTimeMillis(),
                openingRoll = !solo && prefs.openingRoll,
            ),
            byAi = true,
        )
        h.neue.go(Page.DUEL)
        return ok("A new duel: ${mine.second}${theirs?.let { " against ${it.second}" } ?: ", one player's table"}. Both shuffled, five drawn. duel_state to read it.", "Started a duel")
    }

    private suspend fun combo(i: JsonObject): MetaAnswer {
        val g = duels.game
        // A combo is Ai's own seat's (1.0.85, the red team: recording or running the person's seat read their hidden cards
        // and moved them). Another seat only with full knowledge, and running it only when Ai may move both seats.
        val asked = seat(i)
        val seat = if (prefs.aiKnowledge == DuelBrief.FULL) asked else aiSeat()
        val action = ToolArgs.string(i, "action")
        if (action == "run" && seat != aiSeat() && !prefs.aiBothSeats) return fail("You run combos for your own seat; ask the person to play theirs.")
        val own = g?.header?.seats?.getOrNull(if (g.state.solo) 0 else seat)?.deckId
        if (h.ai.host.playsAcross) {
            // Across the table from the person, its own deck's alone (B450): another's could be the very deck it plays
            // against, and every other id is answered alike, or the answer would tell which that is.
            if (ToolArgs.string(i, "deck_id").let { it != null && it != own }) return fail("At this table the combos you read and keep are your own seat's deck's: omit deck_id.")
            if (own == null) return fail("Your seat plays no saved deck, so it has no combos here.")
        }
        val deckId = ToolArgs.string(i, "deck_id") ?: own ?: h.builder.deckId
            ?: return fail("Which deck? Give deck_id — the deck must be saved in the library.")
        val book = duels.combos(deckId)
        return when (ToolArgs.string(i, "action")) {
            "list" -> ok(
                if (book.combos.isEmpty()) "No combos kept for this deck yet."
                else book.combos.joinToString("\n") { c -> "- ${c.name} (id ${c.id}): needs ${c.needs.joinToString().ifBlank { "nothing" }}; ${c.steps.size} steps${if (c.notes.isNotBlank()) " — ${c.notes}" else ""}" },
                "Listed ${book.combos.size} combos",
            )
            "get" -> {
                val c = book.combos.firstOrNull { it.id == ToolArgs.string(i, "combo_id") } ?: return fail("No combo ${ToolArgs.string(i, "combo_id")}.")
                ok("${c.name}\nNeeds: ${c.needs.joinToString()}\nSteps:\n" + c.steps.mapIndexed { k, st -> "${k + 1}. $st" }.joinToString("\n") + "\n${c.notes}", "Read ${c.name}")
            }
            "save" -> {
                val steps = ToolArgs.strings(i, "steps").filter { it.isNotBlank() }
                if (steps.isEmpty()) return fail("A combo needs steps.")
                if (steps.any { Regex("#\\d+").containsMatchIn(it) }) return fail("Name cards in a combo's steps, not #uids: uids change with every shuffle.")
                val given = ToolArgs.string(i, "combo_id")
                var c = Combo(given.orEmpty(), ToolArgs.string(i, "name") ?: "Combo", deckId, ToolArgs.strings(i, "needs"), steps, ToolArgs.string(i, "notes").orEmpty(), System.currentTimeMillis())
                duels.changeCombos(deckId) { b ->
                    if (given == null) c = b.fresh(c)
                    b.copy(combos = b.combos.filterNot { it.id == c.id } + c)
                } ?: return fail(DuelCombos.HELD)
                ok("Kept “${c.name}” (id ${c.id}) with the deck.", "Kept a combo")
            }
            "record" -> {
                g ?: return fail("There is no duel to record from.")
                val from = (ToolArgs.int(i, "from_entry") ?: g.floor).coerceIn(0, g.cursor)
                val to = (ToolArgs.int(i, "to_entry") ?: g.cursor).coerceIn(from, g.cursor)
                val start = g.stateAt(from)
                val span = g.entries.subList(from, to).filter { it.seat == seat || it.seat == null }
                // Named only where the seat knew the card (Phase C): a combo holds nothing its seat could not have written.
                val steps = ComboRecorder.steps(start, span, duels.catalog, seat, g.header.seed)
                if (steps.isEmpty()) return fail("Nothing in entries $from–$to to record.")
                var c = Combo("", ToolArgs.string(i, "name") ?: "Recorded line", deckId, ComboRecorder.needs(start, seat, span, duels.catalog), steps, ToolArgs.string(i, "notes").orEmpty(), System.currentTimeMillis())
                duels.changeCombos(deckId) { b ->
                    c = b.fresh(c)
                    b.copy(combos = b.combos + c)
                } ?: return fail(DuelCombos.HELD)
                ok("Recorded “${c.name}” (id ${c.id}): needs ${c.needs.joinToString()}; ${steps.size} steps:\n" + steps.joinToString("\n"), "Recorded a combo")
            }
            "run" -> {
                g ?: return fail("There is no duel on the table.")
                val c = book.combos.firstOrNull { it.id == ToolArgs.string(i, "combo_id") } ?: return fail("No combo ${ToolArgs.string(i, "combo_id")}.")
                val missing = ComboRunner.missing(g.state, seat, c, duels.catalog)
                if (missing.isNotEmpty()) return fail("${c.name} needs ${missing.joinToString()} in hand, which the hand does not hold.")
                h.neue.go(Page.DUEL)
                duels.aiActing = true
                val said = try {
                    duels.playOut(c.steps, seat, (ToolArgs.int(i, "pace_ms") ?: prefs.aiPace).toLong().coerceIn(0, 5000), DuelBrief.viewer(prefs.aiKnowledge, aiSeat()), guard = true)
                } finally { duels.aiActing = false }
                ok("${c.name}: ${said.text}", "Ran ${c.name}")
            }
            else -> fail("action is list, get, save, record or run.")
        }
    }

    private suspend fun ruling(i: JsonObject): MetaAnswer = when (ToolArgs.string(i, "action")) {
        "list" -> ok(
            duels.rulings.rulings.joinToString("\n") { r -> "- ${r.id}: ${r.card?.let { "$it: " } ?: ""}${r.text}" }.ifBlank { "No house rulings kept yet." },
            "Listed house rulings",
        )
        "save" -> {
            val text = ToolArgs.string(i, "text")?.trim().orEmpty().ifBlank { return fail("Say the ruling in text.") }
            val q = ToolArgs.string(i, "card")?.trim().orEmpty()
            val s = duels.game?.state
            val found = if (q.isBlank() || s == null) null
            else (DuelCommand.lookup(q, s, aiSeat(), duels.catalog, everywhere = true) as? DuelCommand.Lookup.One)?.uid?.let { s.cards[it] }
            val r = duels.keepRuling(found?.code?.takeIf { it != 0 }, found?.let { duels.catalog.nameOf(it) } ?: q.ifBlank { null }, text)
            duels.rulingsSettled()
            if (duels.rulings.rulings.none { it.id == r.id }) return fail(duels.problem ?: "The ruling could not be kept.")
            ok("Kept house ruling ${r.id}: ${r.card?.let { "$it: " } ?: ""}${r.text}", "Kept a house ruling")
        }
        "delete" -> {
            val id = ToolArgs.string(i, "id") ?: return fail("Which ruling? Give its id (list shows them).")
            if (!duels.forgetRuling(id)) return fail("No house ruling $id.")
            duels.rulingsSettled()
            if (duels.rulings.rulings.any { it.id == id }) return fail(duels.problem ?: "The ruling could not be forgotten.")
            ok("Forgot house ruling $id.", "Forgot a house ruling")
        }
        else -> fail("action is list, save or delete.")
    }

    /**
     * The finished duels as records (Phase C): with no action the summary — "Ai won N of M against kai, with these
     * settings" — or the newest records one a line. Read-only.
     */
    /**
     * The search's view of the seat's choice now (E.5b): the version in use, over worlds dealt from the seat's view and its
     * prior (their list with full knowledge, else the deck Ai named, else the field), every way with its regret, read-only.
     */
    private suspend fun search(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table: ask the person to start one (New duel).")
        if (g.state.solo) return fail("A one-player table has no other seat to search against: duel_solve plays a turn alone.")
        val knows = if (prefs.aiKnowledge == DuelBrief.FULL) DuelBrief.FULL else DuelBrief.SELF
        // Another seat's search is dealt from that seat's eyes, its hand among them (the red team, R1): only with full
        // knowledge, as duel_state reads another seat ([readerSeat]). The fact-check's look at the search comes here too.
        val seat = ToolArgs.int(i, "seat")?.coerceIn(0, 1) ?: aiSeat()
        if (seat != aiSeat() && knows != DuelBrief.FULL) {
            return fail("You search from your own seat only: the other seat's search would read their hidden cards. Omit seat, or ask the person for full knowledge.")
        }
        val kit = h.goldfishKit()
        h.ladder.versionsNow()
        val version = h.ladder.inUse
        val strength = SearchPlayer.Strength.of(ToolArgs.string(i, "strength") ?: prefs.aiStrength)
        val prior = h.searchSeat.prior(g, seat, knows)
        val ctx = currentCoroutineContext()
        val d = withContext(Dispatchers.Default) {
            Regret.decide(
                Seen.of(g, seat, kit, knows), prior, kit, strength.worlds, strength.moves, TurnValue(version.weights), { !ctx.isActive },
                chance = version.chance, hold = version.hold,
            )
        }
        val from = when {
            prior is Prior.Decklist && knows == DuelBrief.FULL -> "their list (you may see everything)"
            // Said alike whether or not it is the deck dealt to them, or the answer would tell which it is (B449).
            knows != DuelBrief.FULL && h.searchSeat.opponent?.duel == g.header.id ->
                "the deck you named, ${h.searchSeat.opponent?.name} (from the field instead, if that is the very list dealt to them: it is not yours to read)"
            prior is Prior.Decklist -> "the deck you named, ${h.searchSeat.opponent?.name}"
            prior is Prior.Interaction -> "the field's hand traps as last read"
            else -> "nothing (no field read and no deck named): their hidden cards do nothing"
        }
        val text = buildString {
            appendLine("Search ${version.name} for ${DuelWords.seatLabel(g.state, seat)} at ${strength.label}: ${d.worlds.size} worlds, their hidden cards guessed from $from, ${d.moves} engine moves.")
            appendLine(SearchWords.decision(d, g.state, seat, duels.catalog, kit, g.header.seed))
            append("These are the search's numbers on its value of a turn's end, not certainty; play your choice with duel_act.")
        }
        return ok(text, d.choice?.let { "Searched: ${SearchWords.root(it.root, g.state, seat, duels.catalog, kit, g.header.seed)}" } ?: "Searched: nothing valued")
    }

    /** The deck Ai names as the other seat's, for this duel (E.5b): the search's guess at their hidden cards. */
    private suspend fun opponent(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table.")
        if (ToolArgs.bool(i, "clear") == true) {
            h.searchSeat.opponent = null
            return ok("Forgotten: the search guesses from the field again.", "Forgot the opponent's deck")
        }
        // By id, or by name (wave 1: at the table there is no list_decks), else the library listed to choose from.
        val library = runCatching { h.deps.deckRepository.all() }.getOrDefault(emptyList())
        val id = ToolArgs.string(i, "deck_id")?.trim()?.ifEmpty { null }
            ?: ToolArgs.string(i, "name")?.trim()?.ifEmpty { null }?.let { name ->
                val n = PlaybookSearch.norm(name)
                val hits = library.filter { PlaybookSearch.norm(it.entry.name) == n }.ifEmpty { library.filter { PlaybookSearch.norm(it.entry.name).contains(n) } }
                hits.singleOrNull()?.entry?.id ?: return fail(
                    (if (hits.isEmpty()) "No deck of the library is called “$name”." else "“$name” could be several decks.") +
                        " The library: " + library.joinToString("; ") { "${it.entry.name} (${it.entry.id})" },
                )
            }
            ?: return fail("Name a deck by its id or name, or clear: true. The library: " + library.joinToString("; ") { "${it.entry.name} (${it.entry.id})" })
        val stored = h.deps.deckRepository.byId(id) ?: return fail("No deck $id. The library: " + library.joinToString("; ") { "${it.entry.name} (${it.entry.id})" })
        val main = stored.entry.deck.main.map { it.value }
        if (main.isEmpty()) return fail("“${stored.entry.name}” has no Main Deck.")
        h.searchSeat.opponent = SearchSeat.Opponent(g.header.id, id, stored.entry.name, main)
        return ok(
            "Named “${stored.entry.name}” as their deck for this duel: your playbook's notes on the matchup come with each cue now, and the " +
                "search guesses their hidden cards from it (${main.size} cards) — in duel_search, and when Search plays your seat. With full " +
                "knowledge it reads their real list instead." +
                (if (prefs.aiKnowledge == DuelBrief.FULL) "" else " If it is the very list dealt to them, that list is not yours to read, and the search guesses from the field."),
            "Named “${stored.entry.name}” as their deck",
        )
    }

    /** Value weights Ai proposes (E.5b): kept as a version of their own, judged on the ladder before they ever play. */
    private suspend fun propose(i: JsonObject): MetaAnswer {
        val versions = h.ladder.versionsNow()
        val waiting = versions.count { it.source == SearchVersions.PROPOSED && it.verdict == null }
        if (waiting >= MAX_WAITING) return fail("$waiting proposals wait for the ladder already: the person plays them from Test scores first.")
        val from = h.ladder.inUse
        val given = ToolArgs.obj(i, "weights")
        val weights = given?.keys?.associateWith { k -> ToolArgs.double(given, k) ?: Double.NaN }.orEmpty()
        val (v, why) = ValueProposal.of(from, weights, ToolArgs.double(i, "hold"), ToolArgs.bool(i, "chance"), ToolArgs.string(i, "why").orEmpty())
        if (v == null) return fail(why ?: "Not kept.")
        val kept = h.ladder.propose(v)
        return ok(
            "Kept as ${kept.name}, made from v${from.n}: ${kept.note}. It plays only once it beats v${from.n} on the ladder — " +
                "${LadderSeeds.COUNT} deals from both seats, judged by the sign test (Test scores › the app's own search › Play). " +
                "Most proposals do not pass; the ladder says which.",
            "Proposed ${kept.name}",
        )
    }

    /** The ladder as it stands (E.4): read from its book, the puzzles beside it. */
    private suspend fun ladder(): MetaAnswer {
        val r = h.ladder.current()
        val searched = puzzleSearchBound()
        val words = LadderWords.of(r, PUZZLE_BOUNDS.second to searched, PUZZLE_COUNT)
        val lead = r.of(r.roster.inUse)
        val name = r.roster.of(r.roster.inUse)?.name ?: "Search"
        return ok(words, lead?.let { "$name ${it.elo.roundToInt()} (${it.low.roundToInt()}–${it.high.roundToInt()}) over ${r.games} games" } ?: "The ladder: nothing played yet")
    }

    /** Simulated matches offered (G2.1): the comparison opened filled in on the Mapper page; the person presses Start. */
    private suspend fun matchRequest(i: JsonObject): MetaAnswer {
        val deckId = ToolArgs.string(i, "deck_id")?.trim()?.ifBlank { null }
        val cut = ToolArgs.int(i, "cut")
        val add = ToolArgs.int(i, "add")
        if (deckId == null && cut == null && add == null) return fail("Give a change (cut, add) or another deck's id.")
        if (h.builder.deckId == null) return fail("Open a saved deck in the builder first: a series plays the deck in the builder.")
        val m = h.mapper
        if (deckId != null) {
            h.webs.stored(deckId) ?: return fail("No library deck $deckId.")
            m.presetDeck = deckId
        } else {
            m.preset = DeckChange(cut, add, (ToolArgs.int(i, "copies") ?: 1).coerceIn(1, 3))
        }
        m.presetMatches = true
        m.comparing = true
        h.neue.go(Page.MAPPER)
        return ok(
            "The comparison is open on the Mapper page, set to simulated matches. The person sees the field, what the engine plays " +
                "of each deck and the cost, and presses Play the matches if they want it. Read it with match_results once it has played.",
            "Offered simulated matches",
        )
    }

    /** The comparisons by series kept (G2.1): read-only. */
    private suspend fun matchResults(i: JsonObject): MetaAnswer {
        val runs = h.series.readAll()
        val id = ToolArgs.string(i, "id")?.trim()?.ifBlank { null }
        if (id == null) {
            if (runs.isEmpty()) return ok("No comparison by simulated matches yet. Offer one with match_request.", "Read the simulated matches: none")
            val text = runs.values.sortedByDescending { it.at }.joinToString("\n") { r ->
                "- ${r.id}: ${r.label.ifBlank { "${r.nameA} against ${r.nameB}" }} — ${SeriesWords.headline(SeriesReading.of(r), playing = h.series.running == r.id)} (${r.played} of ${r.total} matches)"
            }
            return ok(text, "Read ${runs.size} comparisons by simulated matches")
        }
        val r = runs[id] ?: return fail("No comparison $id. match_results with no id lists them.")
        return ok(SeriesWords.of(r, playing = h.series.running == r.id), "Read the simulated matches ${r.label}")
    }

    /** The reviews kept (F.1): read-only; the person starts one. */
    private suspend fun review(i: JsonObject): MetaAnswer {
        val reviews = h.reviews
        reviews.load()
        duels.loadReplays()
        val books = reviews.readAll()
        fun name(id: String) = duels.replays.firstOrNull { it.id == id }?.name ?: id
        val id = ToolArgs.string(i, "replay")?.trim()?.ifBlank { null }
        if (id == null) return ok(ReviewWords.list(books.values.toList(), reviews.months(books.values.toList()), ::name), "Read ${books.size} replay reviews")
        val b = books[id] ?: return fail("No review of '$id' is kept. duel_review with no replay lists the reviewed ones.")
        // What the person did in a duel Ai still plays, their Set cards by name too, is theirs until it ends (B437).
        // Asked of the review itself first: it outlives a replay that was deleted; one from before it named its duel, of the replay.
        if (h.aiPlaysOn(b.duel) || h.replayInPlay(id)) return fail("This replay is of the duel in play, where Ai holds a seat: its review is the person's to read, not Ai's, until the duel ends.")
        return ok(ReviewWords.replay(b, name(id), ToolArgs.bool(i, "all") == true), "Read the review of ${name(id)}")
    }

    private suspend fun records(i: JsonObject): MetaAnswer {
        val all = duels.readResults()
        val person = ToolArgs.string(i, "person")?.trim()?.ifBlank { null }
        val whatIfs = ToolArgs.bool(i, "what_ifs") == true
        return when (ToolArgs.string(i, "action") ?: "summary") {
            "list" -> {
                val count = (ToolArgs.int(i, "count") ?: 20).coerceIn(1, 200)
                val rows = all.asSequence()
                    .filter { whatIfs || !it.whatIf }
                    .filter { r -> person == null || r.seats.any { it.name.equals(person, ignoreCase = true) } }
                    .take(count)
                    .map { r -> recordLine(r) }
                    .toList()
                ok(rows.joinToString("\n").ifBlank { "No finished duels kept yet." }, "Read ${rows.size} duel records")
            }
            "summary" -> ok(DuelResults.summary(all, person, h.ai.name, whatIfs), "Read the duel records")
            else -> fail("action is summary or list.")
        }
    }

    /** One record in a line: when, who against whom with which decks, who went first and how, who won, how, the setting. */
    private fun recordLine(r: DuelResult): String {
        fun seat(k: Int) = r.seats.getOrNull(k)?.let { s ->
            "${s.name.ifBlank { "Player ${k + 1}" }} (${s.player}${s.deckName.takeIf { it.isNotBlank() }?.let { ", $it" } ?: ""})"
        } ?: "Player ${k + 1}"
        val date = java.text.SimpleDateFormat("d MMM yyyy").format(java.util.Date(r.ended))
        val first = "${r.seats.getOrNull(r.first)?.name ?: "Player ${r.first + 1}"} first" +
            if (r.firstBy == DuelResult.ROLL) " (the dice: ${r.rolls.joinToString(", ") { it.joinToString("–") }}${r.chosenBy?.let { ", chosen by the $it" } ?: ""})" else ""
        val won = r.winner?.let { "${r.seats.getOrNull(it)?.name ?: "Player ${it + 1}"} won by ${if (r.how == DuelResult.CONCEDE) "concession" else "life points"}" }
            ?: if (r.how == DuelResult.LIMIT) "a draw by limit" else "a draw"
        val ai = r.ai?.let { a -> "; ${h.ai.name} at seat ${a.seat}, knowledge ${a.knows}, ${a.peeks} peeks${if (!a.clean) ", a seat moved by the other side" else ""}" } ?: ""
        val where = if (r.net) "; networked" else r.eyes?.let { "; the person's eyes: $it" } ?: ""
        val self = when (r.kind) {
            DuelResult.AI_VS_AI -> " · Ai vs Ai: ${r.seats.joinToString(" v ") { it.engine }}, seed ${r.seed}${r.said?.let { " · $it" } ?: ""}"
            null -> ""
            else -> " · a ${r.kind} table of an unreleased build, counted nowhere"
        }
        return "${r.id} · $date · ${seat(0)} v ${seat(1)} · $first · $won in turn ${r.turns}$ai$where${if (r.whatIf) " · a what-if" else ""}$self"
    }

    /** Ai's response triggers (1.0.85): watches the table checks each move against, waking Ai only on a match. */
    private fun watch(i: JsonObject): MetaAnswer {
        val g = duels.game ?: return fail("There is no duel on the table.")
        fun listed() = duels.liveWatches().joinToString("\n") { "- " + DuelTriggers.describe(it) }
            .ifBlank { "No watches." }
        return when (ToolArgs.string(i, "action")) {
            "list" -> ok(listed() + if (!prefs.aiTriggers) "\n(The person has turned response triggers off: watches do not fire.)" else "", "Read its watches")
            "clear" -> {
                val n = duels.unwatch(ToolArgs.int(i, "id"))
                ok("Cleared $n watch(es).\n" + listed(), "Cleared ${if (n == 1) "a watch" else "$n watches"}")
            }
            "set" -> {
                if (g.state.solo) return fail("One player's table: there is no opponent to watch.")
                val (w, problem) = DuelTriggers.make(
                    on = ToolArgs.strings(i, "on"),
                    by = ToolArgs.string(i, "by").orEmpty(),
                    card = ToolArgs.string(i, "card").orEmpty(),
                    phase = ToolArgs.string(i, "phase").orEmpty(),
                    atLeast = ToolArgs.int(i, "at_least") ?: 0,
                    note = ToolArgs.string(i, "note").orEmpty(),
                    once = ToolArgs.bool(i, "once") ?: false,
                    until = ToolArgs.string(i, "until").orEmpty(),
                    turn = g.state.turn,
                    id = duels.nextWatchId(),
                    own = g.state.active == aiSeat(),
                )
                if (w == null) return fail(problem ?: "That watch could not be set.")
                if (duels.watches.size >= 12) return fail("You have 12 watches; clear some first.\n" + listed())
                val kept = duels.watch(w)
                ok("Watching: ${com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers.describe(kept)}\n\nAll your watches:\n" + listed(), "Set a watch")
            }
            else -> fail("action is set, clear or list.")
        }
    }
}

/** Proposals that may wait for the ladder at once (E.5b): more are refused until the person plays them. */
private const val MAX_WAITING = 3

/**
 * Whether [duel] is the duel in play, still going, with Ai at one of its seats: what is kept of it could name the person's hidden
 * cards. Ai's seat is what the settings say, or what the duel's own record does — turned off in the middle, Ai held it all the same.
 */
internal fun NeueHolders.aiPlaysOn(duel: String): Boolean {
    val g = this.duel.game ?: return false
    if (g.header.id != duel || g.state.solo || !neue.prefs.ai.enabled) return false
    val seated = this.duel.aiEngaged || neue.prefs.duel.aiPlays || g.entries.any { it.by?.aiSeat != null }
    return seated && g.state.conceded == null && g.state.seats.all { it.lp > 0 }
}

/** [aiPlaysOn] of the duel the kept replay [id] is of. */
internal suspend fun NeueHolders.replayInPlay(id: String): Boolean =
    duel.game != null && duel.store.read("replays/$id.json")?.let(DuelCodec::decode)?.let { aiPlaysOn(it.header.id) } == true
