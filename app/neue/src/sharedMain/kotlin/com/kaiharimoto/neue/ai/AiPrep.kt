package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.duel.coach.MisplayDrills
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.Backtest
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.neue.prep.ledgerWords
import com.kaiharimoto.neue.prep.waiting
import kotlin.math.roundToInt
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import com.kaiharimoto.mastertool.core.prep.PracticePlan
import com.kaiharimoto.mastertool.core.prep.EventOdds
import com.kaiharimoto.mastertool.core.ai.CardWords
import com.kaiharimoto.mastertool.core.ai.Resolved
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckValidation
import com.kaiharimoto.mastertool.core.deck.DeckValidator
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.builder.legalityRules
import com.kaiharimoto.mastertool.core.prep.Countdown
import com.kaiharimoto.mastertool.core.prep.Drill
import com.kaiharimoto.mastertool.core.prep.EventCheck
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.Policy
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.siding.SidingMath
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import kotlinx.serialization.json.JsonObject

/**
 * Tournament prep for Ai (1.0.50): the Prep page's state, its event, its test games, its
 * numbers and its drills, on the same [com.kaiharimoto.neue.prep.Prep] the page reads, so a
 * game Ai logs is on the page at once. The `tournament-prep` skill is how they are used.
 */
internal class AiPrep(private val h: NeueHolders) {
    private val prep get() = h.prep
    private val webs get() = h.webs
    private val state get() = h.builder

    private fun ok(content: String, summary: String) = MetaAnswer(content, summary)
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? = when (name) {
        "prep_state" -> prepState(ToolArgs.string(i, "event_id"))
        "set_event" -> setEvent(i)
        "log_game" -> logGame(i)
        "matchup_matrix" -> matrix(ToolArgs.string(i, "deck_id"))
        "expected_winrate" -> expected(ToolArgs.string(i, "event_id"))
        "drill" -> drill(i)
        else -> null
    }

    private fun event(id: String?): PrepEvent? = if (id == null) prep.active else prep.doc.event(id)

    private suspend fun deck(id: String?): StoredDeck? = id?.let { webs.stored(it) }

    private fun day(e: PrepEvent) = buildString {
        append("${e.name} (id ${e.id}): ${e.date}")
        IsoDate.daysBetween(prep.today(), e.date)?.let { append(", ${IsoDate.words(it)}") }
        append(", Tier ${e.tier}")
        if (e.attendance > 0) append(", ${e.attendance} players")
        append(", decklist ${e.decklist.lowercase()}")
        e.deadline?.let { append(" due $it") }
    }

    /**
     * [deck] checked as of [e]'s day by the rules the builder checks with (the 1.1.2 design review, finding 1): Genesys
     * when chosen, else the list in force that day — as the Prep page checks it.
     */
    private suspend fun onDay(e: PrepEvent, deck: Deck): DeckValidation {
        val day = e.date.takeIf { IsoDate.epochDay(it) != null }
            ?: return DeckValidator.validate(deck, state.index::byId, state.format, null)
        return h.legalityRules(h.neue.prefs.copy(legalAsOf = day), state.format).validate(deck, state.index::byId, day)
    }

    private suspend fun prepState(eventId: String?): MetaAnswer {
        val doc = prep.doc
        if (doc.events.isEmpty()) return ok("No events yet. Make one with set_event.", "Prep: no events")
        val e = event(eventId) ?: return fail("No event $eventId.")
        val web = webs.library.byId(e.webId)
        val mine = deck(e.deckId)
        val text = buildString {
            appendLine("Events:")
            doc.events.forEach { appendLine("- ${day(it)}${if (it.id == e.id) " ← being prepared for" else ""}") }
            appendLine()
            appendLine("Field: ${web?.let { "${it.name} (id ${it.id})" } ?: "no web linked"}")
            appendLine("Deck: ${mine?.let { "${it.entry.name} (id ${it.entry.id})" } ?: "none chosen"}")
            if (e.checkIn != null) appendLine("Check-in: ${e.checkIn}")
            if (e.notes.isNotBlank()) appendLine("Notes: ${e.notes}")
            appendLine()
            appendLine("Countdown:")
            Countdown.milestones(e, prep.today()).forEach { m -> appendLine("- ${m.label}: ${m.date} (${m.days?.let(IsoDate::words) ?: "?"})") }
            if (e.attendance > 0) {
                val swiss = Policy.swiss(e.tier, e.attendance)
                appendLine()
                appendLine("Policy: ${swiss.rounds} rounds of Swiss${if (swiss.twoDays) " (${swiss.day1} + ${swiss.day2})" else ""}${if (swiss.topCut > 0) ", Top ${swiss.topCut}" else ""}. ${Policy.cutRecord(swiss, e.attendance)}.")
            }
            if (mine != null) {
                val d = webs.deckOf(mine, state)
                appendLine()
                appendLine("Ready to register:")
                EventCheck.check(d, onDay(e, d), webs.sidingOf(mine, state), e.tier) { id -> state.index.byId(id)?.isExtraDeck }.waiting(state.unjudged(d)).forEach { item ->
                    appendLine("- ${if (!item.ok) "✕" else if (item.warning) "·" else "✓"} ${item.title}${if (item.detail.isNotBlank()) ": " + item.detail.replace("\n", "; ") else ""}")
                }
            }
            val games = doc.games.filter { it.round == null && (mine == null || it.deckId == mine.entry.id) }
            appendLine()
            appendLine("Practice: ${games.size} games, ${games.count { it.result == TestGame.WIN }}-${games.count { it.result == TestGame.LOSS }}-${games.count { it.result == TestGame.DRAW }}.")
            val rounds = doc.games.filter { it.eventId == e.id && it.round != null }
            if (rounds.isNotEmpty()) appendLine("At the event: " + rounds.sortedBy { it.round }.joinToString(", ") { "R${it.round} ${it.result} vs ${it.opponentName}" })
            // Predictions scored (F.2): every round at every event against what the games before it said.
            val scored = Backtest.score(MatchupLedger.select(doc.games, doc.sources))
            if (scored.n > 0 || scored.undecided > 0) {
                appendLine()
                appendLine("Predictions scored: " + Backtest.words(scored))
            }
            val (mistakes, plans) = doc.drills.entries.partition { MisplayDrills.isMisplay(it.key) }
            if (plans.isNotEmpty()) appendLine("Drills: ${plans.size} plans drilled, ${plans.count { it.value.box >= Drill.TOP_BOX }} known.")
            if (mistakes.isNotEmpty()) appendLine("Drills from mistakes: ${mistakes.size} drilled, ${mistakes.count { it.value.box >= Drill.TOP_BOX }} known.")
        }
        return ok(nobodys(text.trim(), doc.games), "Read the Prep page")
    }

    /** [text] with no number in a name anybody gave: an event's, a web's, a deck's or an opponent's proves none (B436). */
    private suspend fun nobodys(text: String, games: List<TestGame>): String {
        val played = prep.doc.events.mapNotNull { it.deckId }.distinct()
        val decks = webs.library.deckIds + played
        // The matchups its plans are for, named where one is not ready to register (B475).
        val sided = played.mapNotNull { deck(it) }.flatMap { d -> webs.sidingOf(d, state).matchups.map { it.name } }
        return Evidence.unproved(
            text,
            prep.doc.events.map { it.name } + webs.library.webs.map { it.name } + decks.mapNotNull { deck(it)?.entry?.name } +
                games.flatMap { listOf(it.opponentName, it.opponent) } + sided,
        )
    }

    private suspend fun setEvent(i: JsonObject): MetaAnswer {
        val id = ToolArgs.string(i, "event_id")
        if (id != null && prep.doc.event(id) == null) return fail("No event $id.")
        val date = ToolArgs.string(i, "date")
        if (date != null && IsoDate.epochDay(date) == null) return fail("The date must be yyyy-mm-dd, not “$date”.")
        val webId = ToolArgs.string(i, "web_id")
        if (webId != null && webs.library.byId(webId) == null) return fail("No web $webId.")
        val deckId = ToolArgs.string(i, "deck_id")
        if (deckId != null && deck(deckId) == null) return fail("No deck $deckId.")
        // As it is after the last wait: what was typed in it meanwhile stays (B1313).
        val base = if (id != null) prep.doc.event(id) ?: return fail("No event $id.") else PrepEvent(prep.newId("ev"), "New event", IsoDate.of((IsoDate.epochDay(prep.today()) ?: 0) + 14))
        val e = base.copy(
            name = ToolArgs.string(i, "name") ?: base.name,
            date = date ?: base.date,
            tier = ToolArgs.int(i, "tier")?.coerceIn(1, 4) ?: base.tier,
            attendance = ToolArgs.int(i, "players") ?: base.attendance,
            webId = webId ?: base.webId,
            deckId = deckId ?: base.deckId ?: webId?.let { w -> webs.library.byId(w)?.entries?.firstOrNull { it.mine }?.deckId },
            decklist = ToolArgs.string(i, "decklist")?.let { d -> listOf(PrepEvent.DECKLIST_PAPER, PrepEvent.DECKLIST_NEURON, PrepEvent.DECKLIST_ONLINE).firstOrNull { it.equals(d, ignoreCase = true) } } ?: base.decklist,
            deadline = ToolArgs.string(i, "deadline") ?: base.deadline,
            checkIn = ToolArgs.string(i, "check_in") ?: base.checkIn,
            notes = ToolArgs.string(i, "notes") ?: base.notes,
        )
        prep.putEvent(e)
        h.neue.go(Page.PREP)
        return ok("Saved: ${day(e)}." + replaced(base.notes, ToolArgs.string(i, "notes")), if (id == null) "Made the event ${e.name}" else "Changed the event ${e.name}")
    }

    private suspend fun logGame(i: JsonObject): MetaAnswer {
        val deckId = ToolArgs.string(i, "deck_id") ?: prep.active?.deckId
        val against = ToolArgs.string(i, "against")!!.trim()
        // A web deck by id, or by its name in the event's web; else the name as given.
        val web = webs.library.byId(prep.active?.webId)
        val byId = deck(against)?.takeIf { web == null || web.has(it.entry.id) }
        val byName = if (byId == null && web != null) web.deckIds.firstNotNullOfOrNull { id -> deck(id)?.takeIf { it.entry.name.equals(against, ignoreCase = true) } } else null
        val foe = byId ?: byName
        // The cards that decided it, by name (Phase G: record now): those the pool knows, as passcodes; the rest are said back.
        val named = ToolArgs.strings(i, "key_cards").map { it.trim() }.filter { it.isNotEmpty() }.distinct()
        val found = named.associateWith { n -> state.index.byName(n) ?: (CardWords.resolve(n, state.index) as? Resolved.Found)?.card }
        val keyCards = found.values.mapNotNull { it?.id?.value }.distinct()
        val unknown = found.filterValues { it == null }.keys
        val played = if (deckId != null && deckId == state.deckId) state.deck else deck(deckId)?.entry?.deck
        val result = when (ToolArgs.string(i, "result")) {
            "win" -> TestGame.WIN
            "loss" -> TestGame.LOSS
            else -> TestGame.DRAW
        }
        val g = TestGame(
            id = prep.newId("g"),
            at = System.currentTimeMillis(),
            deckId = deckId,
            opponent = foe?.entry?.id ?: against,
            opponentName = foe?.entry?.name ?: against,
            turn = if (ToolArgs.string(i, "turn") == "second") TestGame.SECOND else TestGame.FIRST,
            game = ToolArgs.int(i, "game")?.coerceIn(1, 3) ?: 1,
            result = result,
            reason = ToolArgs.string(i, "reason")?.let { r -> REASONS.firstOrNull { it.equals(r, ignoreCase = true) } ?: r },
            minutes = ToolArgs.int(i, "minutes"),
            note = ToolArgs.string(i, "note").orEmpty(),
            keyCards = keyCards,
            deckPrint = played?.takeIf { it.main.isNotEmpty() }?.let { Ledger.fingerprint(it, state.index::byId) },
            source = TestGame.SOURCE_PERSON,
            // Ai wrote it down: counted as the person's game everywhere but in the score of Ai's own suggestions (R4).
            by = TestGame.BY_AI,
        )
        prep.log(g)
        val n = prep.doc.games.count { it.opponent == g.opponent && it.deckId == deckId && it.round == null }
        return ok(
            "Logged game ${g.game} against ${g.opponentName}, going ${if (g.turn == TestGame.FIRST) "first" else "second"}: ${g.result}. $n games against them so far." +
                (if (unknown.isEmpty()) "" else " Not a card the pool knows, so not kept as a key card: ${unknown.joinToString(", ")}."),
            "Logged ${g.result} vs ${g.opponentName}",
        )
    }

    private suspend fun matrix(deckId: String?): MetaAnswer {
        val id = deckId ?: prep.active?.deckId
        // The one ledger (Phase G, G.8): people's games, the sources the person counts beside them, earlier lists folded in.
        val web = prep.active?.takeIf { it.deckId == id }?.webId?.let { webs.library.byId(it) }
        val read = h.ledger(id, web)
        val games = read.games.filter { it.round == null }
        if (games.isEmpty()) return ok("No games logged${id?.let { " with deck $it" } ?: ""} yet.", "Matchup table: empty")
        val rows = TestStats.matrix(games)
        val risk = TestStats.timeRisk(rows).toSet()
        fun r(x: TestStats.Rate) = if (x.games == 0) "--" else "${(x.pct * 100).roundToInt()}% (${x.wins}/${x.games})"
        val text = buildString {
            appendLine("| Against | First | Second | Game 1 | Games 2–3 | All | Minutes |")
            appendLine("|---|---:|---:|---:|---:|---:|---:|")
            rows.forEach { row ->
                appendLine("| ${row.name}${if (row.opponent in risk) " (time risk)" else ""} | ${r(row.first)} | ${r(row.second)} | ${r(row.preSide)} | ${r(row.postSide)} | ${r(row.all)} | ${row.avgMinutes?.toInt() ?: "--"} |")
            }
            if (risk.isNotEmpty()) appendLine("\nTime risk: three games of these run past ${Policy.ROUND_MINUTES} minutes; an unfinished match is a loss for both.")
            appendLine("\n" + ledgerWords(read, prep.doc.sources))
        }
        return ok(nobodys(text.trim(), games), "Read the matchup table")
    }

    private suspend fun expected(eventId: String?): MetaAnswer {
        val e = event(eventId) ?: return fail("No event to expect a result at. Make one with set_event.")
        val web = webs.library.byId(e.webId) ?: return fail("${e.name} has no web of the field linked: set_event with web_id.")
        // The person's own deck stays in the field at its share: that much of the room is the mirror (TestStats.field).
        val shares = TestStats.field(web.entries)
        if (shares.isEmpty()) return fail("The web ${web.name} has no shares: give its decks their share of the field (set_web_entry).")
        val mine = deck(e.deckId)
        // One reading for the plan, the practice tab, Format and here (Phase G, G.5): the point, its range and the games.
        val read = h.ledger(e.deckId, web)
        val names = webs.decks(web).associate { it.entry.id to it.entry.name }
        val reading = withContext(Dispatchers.Default) { EventOdds.read(read.games, web.entries, e, e.deckId, mine?.entry?.name, names = names) }
        val rows = reading.rows
        val total = reading.interval?.point ?: TestStats.expected(rows, shares)
        val text = buildString {
            appendLine(
                "Expected match win at ${e.name}: ${(total * 1000).roundToInt() / 10.0}%" +
                    (reading.interval?.let { " (95% range ${EventOdds.pct(it.low)}–${EventOdds.pct(it.high)})" } ?: "") +
                    ", from ${reading.games} games. Say the range with the number: a handful of games is not a rate.",
            )
            reading.other?.let { appendLine("The rest of the room (${it.share}%, decks the web does not hold) is counted at ${EventOdds.pct(it.matchWin)}, as the person set it.") }
            if (e.countTime) appendLine("A match too long for the round is counted as the loss it is (§V.B).")
            reading.cut?.let { appendLine("Top ${reading.swiss?.topCut}: ${EventOdds.pct(it)} at this rate (${reading.cutRecord}); rounds read as independent, a planning number.") }
            reading.next?.let { appendLine("Practise next: ${PracticePlan.words(it)} — the games that narrow the range most, not the weakest matchup.") }
            appendLine("Per opponent (share · games · best-of-three win):")
            shares.entries.sortedByDescending { it.value }.forEach { (id, share) ->
                val row = rows.firstOrNull { it.opponent == id }
                val name = (row?.name ?: deck(id)?.entry?.name ?: id) + if (id == e.deckId) " (the mirror)" else ""
                val one = TestStats.expected(rows, mapOf(id to 1))
                val call = reading.calls[id]?.let { " · win the roll: ${EventOdds.callWords(it)}" }.orEmpty()
                appendLine("- $name: $share% · ${row?.all?.games ?: 0} games · ${(one * 1000).roundToInt() / 10.0}%$call")
            }
            if (e.deckId != null && e.deckId in shares) {
                appendLine("Your own deck's share is the mirror: played at the games logged against it, else 50%.")
            }
            appendLine(ledgerWords(read, prep.doc.sources))
            appendLine("Game 1 is played at the Game 1 rates and games 2 and 3 at the sided ones, going first and second.")
            appendLine("Few games are pulled toward 50%: log more against the big shares to firm these up.")
            append(
                "The rate is only as good as the web's shares: if they were taken from ygopro_field_snapshot they are shares of " +
                    "top cuts, which over-represent strong decks — say so, or ask the person what the event's field looks like.",
            )
        }
        return ok(nobodys(text, read.games), "Expected match win ${(total * 100).roundToInt()}%")
    }

    private suspend fun drill(i: JsonObject): MetaAnswer {
        if (ToolArgs.string(i, "kind") == "mistake") return mistakeDrill(i)
        val e = prep.active
        val mine = deck(e?.deckId) ?: return fail("Choose the event's deck first (set_event with deck_id).")
        val siding = webs.sidingOf(mine, state)
        val plans = siding.matchups.flatMap { m -> Turn.entries.map { t -> Triple(Drill.key(m.id, t.name), m, t) } }.filter { it.second.plan(it.third).sided }
        if (plans.isEmpty()) return fail("${mine.entry.name} has no siding plans to drill yet.")
        return when (ToolArgs.string(i, "action")) {
            "next" -> {
                val key = Drill.next(plans.map { it.first }, prep.doc.drills, System.currentTimeMillis())!!
                val (_, m, t) = plans.first { it.first == key }
                val p = m.plan(t)
                ok(
                    "Drill $key: against ${m.name}, ${t.title.lowercase()}. The plan moves ${p.out.size} out and ${p.into.size} in. " +
                        "Ask the person what they side out and in, without showing the plan, then call drill with action answer, this key and their words.",
                    "Drill: ${m.name}, ${t.title.lowercase()}",
                )
            }
            else -> {
                val key = ToolArgs.string(i, "key") ?: return fail("answer needs the key from next.")
                val (_, m, t) = plans.firstOrNull { it.first == key } ?: return fail("No drill $key.")
                val p = m.plan(t)
                val deck = webs.deckOf(mine, state)
                fun ids(words: List<String>): List<Int> = words.flatMap { w ->
                    when (val r = CardWords.resolve(w, state.index)) {
                        is Resolved.Found -> List(r.count.coerceIn(1, 3)) { r.card.id.value }
                        is Resolved.Unknown -> emptyList()
                    }
                }
                val score = Drill.score(p.out.map { it.value }, p.into.map { it.value }, ids(ToolArgs.strings(i, "out")), ids(ToolArgs.strings(i, "in")))
                prep.drilled(key, score)
                fun names(list: List<CardId>) = SidingMath.counted(list).joinToString(", ") { (id, n) -> "$n× ${state.index.byId(id)?.name ?: id.value}" }.ifEmpty { "nothing" }
                ok(
                    buildString {
                        appendLine(if (score.perfect) "Exactly the plan." else "${(score.fraction * 100).roundToInt()}% right: ${score.outRight} out and ${score.inRight} in right; ${score.outMissed} out missed, ${score.outWrong} out wrong, ${score.inMissed} in missed, ${score.inWrong} in wrong.")
                        appendLine("The plan against ${m.name}, ${t.title.lowercase()}: out ${names(p.out)}; in ${names(p.into)}.")
                        if (p.note.isNotBlank()) appendLine("Why: ${p.note}")
                        if (SidingMath.stale(deck, p).isNotEmpty()) append("The plan names cards the deck no longer holds: fix it on Siding.")
                    }.trim(),
                    if (score.perfect) "Drill: perfect" else "Drill: ${(score.fraction * 100).roundToInt()}%",
                )
            }
        }
    }

    /** A drill from the person's own mistakes (F.3): the position, the ways to choose from, and the answer scored. */
    private suspend fun mistakeDrill(i: JsonObject): MetaAnswer {
        val reviews = h.reviews
        reviews.load()
        h.duel.loadReplays()
        val books = reviews.readAll()
        val kept = h.duel.replays.associateBy { it.id }
        // Never one of the duel in play, while Ai holds a seat in it (B437).
        val items = MisplayDrills.items(books.values.filter { b -> kept[b.replay]?.let { b.fits(it.steps, it.print) } == true && !h.replayInPlay(b.replay) })
        if (items.isEmpty()) return fail("No mistakes to drill yet: the person reviews a kept replay (Review in its bar), and its mistakes and blunders become drills.")
        fun name(id: String) = kept[id]?.name ?: "a replay"
        return when (ToolArgs.string(i, "action")) {
            "next" -> {
                val key = Drill.next(items.map { it.key }, prep.doc.drills, System.currentTimeMillis())!!
                val item = items.first { it.key == key }
                ok(
                    buildString {
                        appendLine("Drill $key: ${MisplayDrills.question(item, name(item.replay))}")
                        item.choices.forEachIndexed { n, ch -> appendLine("${n + 1}. ${ch.words}") }
                        append("Ask the person which way, without saying which is best or which they played, then call drill with kind mistake, action answer, this key and the number.")
                    },
                    "Drill: a mistake from ${name(item.replay)}",
                )
            }
            else -> {
                val key = ToolArgs.string(i, "key") ?: return fail("answer needs the key from next.")
                val item = items.firstOrNull { it.key == key } ?: return fail("No drill $key.")
                val n = ToolArgs.int(i, "choice") ?: return fail("answer needs the number of the way chosen.")
                val chosen = item.choices.getOrNull(n - 1) ?: return fail("Choose 1 to ${item.choices.size}.")
                prep.answered(key, chosen.right)
                ok(MisplayDrills.verdict(item, chosen), if (chosen.right) "Drill: right" else "Drill: not this one")
            }
        }
    }
}

/** Why a game was lost, as `log_game` stores it: the stored codes, matched whatever case Ai wrote them in. */
private val REASONS = listOf(TestGame.REASON_BRICK, TestGame.REASON_INTERRUPTED, TestGame.REASON_OUTPLAYED, TestGame.REASON_TIME, TestGame.REASON_OTHER)
