package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.bench.PatternWords
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutPatterns
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandEnd
import com.kaiharimoto.mastertool.core.ai.brain.insight.Promotion
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypothesis
import com.kaiharimoto.mastertool.core.duel.effects.FxAsks
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.duel.searchPrior
import com.kaiharimoto.mastertool.core.duel.search.SearchWords
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.coach.Review
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.ai.brain.RulingCheck
import com.kaiharimoto.mastertool.core.ai.brain.DecisionCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainSeries
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.brain.BrainMeasure
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypotheses
import com.kaiharimoto.mastertool.core.ai.brain.insight.Miners
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.mastertool.core.ai.brain.CardCheck
import com.kaiharimoto.mastertool.core.ai.brain.StarterRole
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.duel.mapper.Mapper
import com.kaiharimoto.mastertool.core.ai.brain.MatchupCheck
import kotlin.math.roundToInt
import kotlinx.coroutines.isActive
import kotlinx.coroutines.currentCoroutineContext
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.MapperCorroboration
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.neue.NeueHolders
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject

/**
 * A deck's brain read (Phase W, W.1b): its playbook and guide entries, each with how it is known — computed from the
 * stores as they stand ([BrainItems]), never written. Reading only; the table and the matchup study never call it.
 */
internal class AiBrainTools(
    private val h: NeueHolders,
    private val ai: AiState,
    /** What the seconds one call may take ([LineCheck.SECONDS]) are read by. */
    private val clock: () -> Long = System::currentTimeMillis,
    /** Wave 1's verifying run (`AiLearn.check`): the only writer of `Play.check`. */
    private val verify: suspend (deck: String, ids: List<String>) -> MetaAnswer,
) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? {
        if (name !in setOf("brain_state", "brain_search", "brain_read", "brain_check", "brain_candidates", "brain_hypothesis", "brain_measure")) return null
        val deck = ToolArgs.string(i, "deck_id")?.takeIf { it.isNotBlank() && it != "open" } ?: h.builder.deckId
            ?: return fail("The builder's deck is not saved yet: a brain belongs to a saved deck.")
        val items = items(deck) ?: return fail("The deck's playbook could not be read; nothing is shown rather than half of it.")
        return when (name) {
            "brain_state" -> {
                val c = BrainItems.count(items)
                val lines = buildList {
                    add("Deck $deck: ${c.total} entries.")
                    listOf(BrainItems.PLAYBOOK, BrainItems.GUIDE).forEach { layer ->
                        val by = c.byLayer[layer].orEmpty()
                        add("$layer: " + if (by.isEmpty()) "none" else BrainState.entries.filter { (by[it] ?: 0) > 0 }.joinToString { "${by[it]} ${it.word}" })
                    }
                    add("Only checked is proven. brain_search state 'said' lists what still needs a run; 'uncheckable' what needs cards written.")
                }
                MetaAnswer(lines.joinToString("\n"), "Brain: ${c.of(BrainState.CHECKED)} of ${c.total} checked")
            }
            "brain_search" -> {
                val state = ToolArgs.string(i, "state")?.let { w -> BrainState.entries.firstOrNull { it.word == w } }
                val found = BrainItems.search(items, ToolArgs.string(i, "query").orEmpty(), ToolArgs.string(i, "layer"), state, ToolArgs.string(i, "card"))
                val from = ((ToolArgs.int(i, "from") ?: 1) - 1).coerceAtLeast(0)
                val page = found.drop(from).take(PAGE)
                if (page.isEmpty()) return MetaAnswer("No entries match.", "No entries match")
                MetaAnswer(
                    "Matches ${from + 1}–${from + page.size} of ${found.size}:\n" + page.joinToString("\n") { line(it) } +
                        if (from + page.size < found.size) "\n(More: from ${from + page.size + 1}.)" else "",
                    "Found ${found.size} entries",
                )
            }
            "brain_check" -> check(deck, ToolArgs.strings(i, "ids"))
            "brain_candidates", "brain_hypothesis" -> insights(name, deck, items, i)
            "brain_measure" -> {
                val r = ai.brainMeasure(deck)
                MetaAnswer(r.lines().joinToString("\n"), "Measured the brain")
            }
            "brain_read" -> {
                val ids = ToolArgs.strings(i, "ids").take(20)
                val byId = items.associateBy { it.id }
                val got = ids.map { id -> byId[id.trim()]?.let(::whole) ?: "$id: no such entry" }
                MetaAnswer(got.joinToString("\n\n"), "Read ${ids.size} entries")
            }
            else -> null
        }
    }

    private suspend fun items(deck: String): List<BrainItem>? = ai.brainItems(deck)

    /**
     * The person's own judged decisions with [deck] (2026-12, the misplays miner): each review's decisions by the person at a
     * seat that played this deck, with the phase and the other seat's deck. Only the reviews of replays kept in the library;
     * never an exam's sitting or a held-out replay (they are not reviewed replays).
     */
    private suspend fun misplayDecisions(deck: String): List<Miners.Decision> = withContext(Dispatchers.IO) {
        val books = h.reviews.readAll()
        val headers = h.duel.store.list("replays", ".json").mapNotNull { f -> DuelCodec.decode(f.text)?.let { f.name.removeSuffix(".json") to it.header } }.toMap()
        books.values.flatMap { b ->
            val header = headers[b.replay] ?: return@flatMap emptyList()
            b.decisions.filter { it.judged && it.by == Provenance.PERSON && header.seats.getOrNull(it.seat)?.deckId == deck }.map { j ->
                Miners.Decision(j.phase, header.seats.getOrNull(1 - j.seat)?.deckName.orEmpty(), j.mark, "${b.replay}:${j.at}")
            }
        }
    }

    /** Shootout's called opening patterns for [deck], when its run is the one open (2026-12, the Shootout miner). */
    private fun shootoutLifts(deck: String): List<Miners.Lift> {
        if (!h.shootoutStarted || h.shootout.readDeck != deck) return emptyList()
        val r = h.shootout.results ?: return emptyList()
        val alone = h.shootout.bench?.alone ?: true
        val called = ShootoutPatterns.called(r.patterns)
        return r.patterns.flatMap { row ->
            row.cells.filter { (st, _) -> (row.pattern.key to st) in called }.map { (st, c) ->
                Miners.Lift(row.pattern.key, st.name, ShootoutWords.stratum(st) + ": " + PatternWords.cell(row.pattern, c, alone), c.lift.value, c.trials)
            }
        }
    }

    /**
     * W.5a, the brain's insights, off unless the person turned them on: the miners' candidates over the person's own games
     * and the brain, and hypotheses registered and judged by code on the games logged after them. A pattern is "the app
     * found this", never a check: nothing here touches an entry, its state or the guide's numbers.
     */
    private suspend fun insights(name: String, deck: String, items: List<BrainItem>, i: JsonObject): MetaAnswer {
        if (!ai.prefs.brainInsights) return fail("The brain's insights are off: the person turns them on in Settings › Ai.")
        val games = h.ledger(deck, null).all
        val index = h.builder.index
        val nameOf = { c: Int -> index.byId(CardId(c))?.name ?: c.toString() }
        val decisions = misplayDecisions(deck)
        val hands = h.effects.goldfish(deck).results.flatMap { r -> r.outcomes.filter { it.end != HandEnd.UNDECIDED }.map { o -> Miners.Hand(o.hand, o.end == HandEnd.NO_LINE, "goldfish:${r.seed}:${o.index}") } }
        val lifts = shootoutLifts(deck)
        val candidates = withContext(Dispatchers.Default) {
            Miners.lossesByCard(games, deck, nameOf) + Miners.disagreements(items) + Miners.misplays(decisions) + Miners.deadEnds(hands, nameOf) + Miners.shootout(lifts)
        }
        val path = Hypotheses.path(deck)
        val now = System.currentTimeMillis()
        val judged = Hypotheses.judge(ai.files.readToChange(path, Hypotheses::readOrNull), games, deck, now)
        if (name == "brain_hypothesis") {
            val c = candidates.firstOrNull { it.id == ToolArgs.string(i, "candidate")?.trim() }
            val next = Hypotheses.register(judged, c, ToolArgs.string(i, "statement").orEmpty(), ToolArgs.string(i, "shows").orEmpty(), now)
                .getOrElse { return fail("Not registered: ${it.message}") }
            ai.files.write(path, Hypotheses.write(next))
            val h = next.last()
            return MetaAnswer(
                "Registered ${h.id}, fixed now: ${Hypotheses.words(h, nameOf)}. It spends ${"%.4f".format(h.alpha)} of the deck's 5 %, " +
                    "and only games logged from now count.",
                "Registered ${h.id}",
            )
        }
        if (judged.isNotEmpty()) ai.files.write(path, Hypotheses.write(judged))
        val lines = buildList {
            add("Patterns the app found by counting (to look into; not checks):")
            if (candidates.isEmpty()) add("none yet") else candidates.take(PAGE).forEach { add("${it.id} — ${it.words}") }
            if (judged.isNotEmpty()) {
                add("")
                add("Hypotheses:")
                judged.forEach { add(Hypotheses.words(it, nameOf)) }
            }
        }
        return MetaAnswer(lines.joinToString("\n"), "${candidates.size} patterns, ${judged.size} hypotheses")
    }

    /**
     * `brain_check` (W.2a): wave 1's verifying run, then the reach on real hands, its reading kept in the brain's own
     * records. One function, two hosts: on the desk a checker's task on the conversation's crew (seen, stoppable, one at a
     * time); on a tablet or phone, as `playbook_check` always ran, off the frame thread.
     */
    private suspend fun check(deck: String, ids: List<String>): MetaAnswer {
        val asked = ids.map { it.trim().removePrefix("p:") }.filter { it.isNotEmpty() }.distinct()
        if (asked.isEmpty()) return fail("Name the entries to check (ids from brain_search, p:…).")
        if (asked.size > LineCheck.MOST) return fail("At most ${LineCheck.MOST} entries a call.")
        if (h.builder.index.size == 0) return fail(AiLearn.NO_CARDS)
        val conversation = ai.session?.id
        val words = if (ai.crews.here && conversation != null) {
            ai.crews.codeTask(conversation, currentCoroutineContext()[CrewRun], "Check ${asked.joinToString()} by running them") {
                // The check reads the app's state where it lives, as the host does; its engine search goes off it inside.
                withContext(Dispatchers.Main) { checkNow(deck, asked) }
            }
                .getOrElse { return fail(it.message ?: "The check could not run.") }
        } else {
            checkNow(deck, asked)
        }
        return MetaAnswer(words, "Checked ${asked.size} entr${if (asked.size == 1) "y" else "ies"} by running them")
    }

    /** The check itself, wherever it runs: verify, then reach, then keep what was found. */
    private suspend fun checkNow(deck: String, asked: List<String>): String {
        val said = ArrayList<String>()
        val book = PlaybookCodec.read(ai.files.read(PlaybookPaths.of(deck)), deck) ?: return "The deck's playbook could not be read."
        val entries = asked.mapNotNull { id -> book.entry(id)?.takeIf { it.kind in MEASURED_KINDS } }
        asked.filter { id -> entries.none { it.id == id } }
            .forEach { said += "$it: not a line, a decision, a matchup, a card or a ruling — those are what this version checks." }
        val others = entries.filter { it.kind != Play.Kind.LINE }
        val lines = entries.filter { it.kind == Play.Kind.LINE }
        val (first, firstRecords) = measure(deck, others)
        said += first
        var records = firstRecords
        if (lines.isNotEmpty()) {
            // Wave 1's own verifying run first: it alone writes a line as verified.
            said += verify(deck, lines.map { it.id }).content
            val (then, more) = measure(deck, lines)
            said += then
            records = records + more
        }
        if (records.isNotEmpty()) {
            val kept = records.fold(ai.files.readToChange(BrainChecks.path(deck), BrainChecks::readOrNull)) { all, r -> BrainChecks.put(all, r) }
            ai.files.write(BrainChecks.path(deck), BrainChecks.write(kept))
        }
        return said.joinToString("\n")
    }

    /**
     * [entries] measured by running them, nothing written (W.2a; W.3b's Sleep keeps the records for the person's Keep):
     * a card held to the card and its claimed role, a matchup by the person's own games, a line's reach on real hands and
     * the Mapper's corroboration. Never wave 1's verifying run, which alone writes a line as verified. What was found in
     * words, and the records.
     */
    internal suspend fun measure(deck: String, entries: List<Play>): Pair<List<String>, List<BrainCheck>> {
        val said = ArrayList<String>()
        val out = ArrayList<BrainCheck>()
        val lines = entries.filter { it.kind == Play.Kind.LINE }
        val matchups = entries.filter { it.kind == Play.Kind.MATCHUP }
        val cardEntries = entries.filter { it.kind == Play.Kind.CARD }
        val decisions = entries.filter { it.kind == Play.Kind.DECISION }
        val rulings = entries.filter { it.kind == Play.Kind.RULING }
        val positioned = rulings.filter(RulingCheck::hasPosition)
        // A decision judged by the misplay finder at moments code finds in the person's kept replays (W.2b).
        if (decisions.isNotEmpty()) {
            val (words, records) = decisionRecords(deck, decisions)
            said += words
            out += records
        }
        // A ruling with no position to play: its source alone (W.2b).
        for (p in rulings - positioned.toSet()) {
            val r = RulingCheck.read(p, null)
            said += "${p.id}: ${r.state.word} — ${r.why}"
            out += BrainCheck("p:${p.id}", "ruling", LinePrint.of(p), "", r.state.word, r.why, System.currentTimeMillis())
        }
        // A card entry held to the card (W.2a): known by name, held by the deck (any artwork: the name is the card's).
        if (cardEntries.isNotEmpty()) {
            val idx = h.builder.index
            val d = if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck
            // Held means main, extra or side, by card (CardIdentity): any printing of it.
            val held = d?.let { CardIdentity.distinct(it.main + it.extra + it.side, idx::byId) }.orEmpty()
            val now = System.currentTimeMillis()
            // A role it claims ("our best starter") measured by the Mapper's starter table — only one made on this deck as it
            // stands, with the scripts as they are.
            val roles = cardEntries.any { StarterRole.claimed(it) != null }
            val fx = h.effects
            if (roles && !fx.loaded) fx.reloadNow()
            val kit = if (roles) GoldfishKit(fx.trust()) { code -> idx.byId(CardId(code)) } else null
            val goldfish = d?.takeIf { roles }?.let { GoldfishDeck(it.main.map { c -> c.value }, it.extra.map { c -> c.value }, deck, Ledger.fingerprint(it, idx::byId)) }
            for (p in cardEntries) {
                val shown = CardCheck.read(p, { n -> idx.byName(n) != null }, { n -> idx.byName(n)?.let { c -> CardIdentity.canonical(c.id, idx::byId) in held } == true }) ?: continue
                val r = shown.takeIf { it.state == BrainState.SHOWN }?.let { roleOf(p, deck, idx, kit, goldfish) } ?: shown
                said += "${p.id}: ${r.state.word} — ${r.why}"
                // A role read off the starter table holds for this version of the deck only; the card's facts for any.
                val on = if (r !== shown) goldfish?.fingerprint.orEmpty() else ""
                out += BrainCheck("p:${p.id}", "card", LinePrint.of(p), on, r.state.word, r.why, now)
            }
        }
        // A matchup, measured by the person's own games against that deck (W.2a): this deck's ledger, people's games only.
        if (matchups.isNotEmpty()) {
            val (words, records) = ai.matchupRecords(deck, matchups)
            said += words
            out += records
        }
        if (lines.isEmpty() && positioned.isEmpty()) return said to out
        val fx = h.effects
        if (!fx.loaded) fx.reloadNow()
        val index = h.builder.index
        val d = (if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck) ?: return (said + "No saved deck $deck.") to out
        val print = Ledger.fingerprint(d, index::byId)
        val kit = GoldfishKit(fx.trust()) { code -> index.byId(CardId(code)) }
        val cards = GoldfishDeck(d.main.map { it.value }, d.extra.map { it.value }, deck, print)
        val deadline = clock() + LineCheck.SECONDS * 1_000L
        val read = withContext(Dispatchers.Default) {
            val ctx = currentCoroutineContext()
            val stop = { !ctx.isActive || clock() > deadline }
            // A line that claims a rate is run on enough hands for that number to be judged.
            lines.map { p ->
                val hands = LineReach.handsFor(p)
                p to LineReach.run(p, cards, kit, { n -> index.byName(n)?.id?.value }, LineReach.seed(print, "p:${p.id}"), hands, cancelled = stop)
            }
        }
        // A ruling's engine position (W.2b): played as a line is; only a full reach checks it, and none contradicts it. On
        // the lines' clock (B689): one it runs out on is left undecided, and says so.
        val positions = withContext(Dispatchers.Default) {
            val ctx = currentCoroutineContext()
            positioned.map { p -> p to LineReach.run(p, cards, kit, { n -> index.byName(n)?.id?.value }, LineReach.seed(print, "p:${p.id}"), LineReach.HANDS, cancelled = { !ctx.isActive || clock() > deadline }) }
        }
        for ((p, ran) in positions) {
            val r = RulingCheck.read(p, ran)
            said += "${p.id}: ${r.state.word} — ${r.why}"
            // The entry's cards — every card its steps name, the other seat's included — so a check through Ai's own script reads
            // as shown (the review of 46658159). They are the entry's, not a list of what the run played, which its reading does
            // not keep: a script the engine reached for a card the entry never names is not caught here.
            val played = p.allCards.mapNotNull { n -> index.byName(n)?.id?.value }.distinct()
            out += BrainCheck("p:${p.id}", "ruling", LinePrint.of(p), print, r.state.word, r.why, System.currentTimeMillis(), LineReach.seed(print, "p:${p.id}"), cards = played)
        }
        // The Mapper's library of this deck as it stands (W.2a): a board it reached from the line's own needs corroborates it.
        val scripts = Mapper.scripts(cards, kit)
        val libraries = listOf(true, false).associateWith { first -> h.mapper.storedLibrary(deck, first) }
        val seen = read.associate { (p, _) ->
            val lib = libraries[p.going != Play.Going.SECOND]
            p.id to lib?.let { MapperCorroboration.find(p, cards.main, cards.extra, kit, { n -> index.byName(n)?.id?.value }, it, print, scripts) }
        }
        fun mapperWords(f: MapperCorroboration.Found) = "the Mapper reaches its board from " + f.starter.joinToString(" + ") { index.byId(CardId(it))?.name ?: "#$it" }
        val now = System.currentTimeMillis()
        for ((p, r) in read) {
            val found = seen[p.id]
            val record = when (r) {
                is LineReach.Reading.Uncheckable -> BrainCheck("p:${p.id}", "line", LinePrint.of(p), print, BrainState.UNCHECKABLE.word, r.why, now)
                is LineReach.Reading.Ran -> {
                    val conditional = LineReach.conditional(p)
                    val claimed = LineReach.claim(p)
                    // A claimed rate is judged against the run's range; else the line's own verdict.
                    val verdict = claimed?.let { LineReach.judgeClaim(r, it) } ?: LineReach.verdict(r, conditional)
                    val words = (claimed?.let { "claims ${(it * 100).roundToInt()} %; " } ?: "") + LineReach.words(r, conditional) +
                        (found?.let { "; " + mapperWords(it) } ?: "")
                    val state = when (verdict) {
                        LineReach.Verdict.CONTRADICTED -> BrainState.CONTRADICTED
                        // Too few hands decided to say a rate: the Mapper's board from its needs still measures that it gets there.
                        LineReach.Verdict.TOO_FEW -> if (found != null) BrainState.MEASURED else null
                        // Every hand: wave 1's run above verifies it, or it is measured all the same — never verified here.
                        else -> BrainState.MEASURED
                    }
                    state?.let { BrainCheck("p:${p.id}", "line", LinePrint.of(p), print, it.word, words, now, LineReach.seed(print, "p:${p.id}"), r.followed, r.decided, scripts) }
                }
            }
            said += "${p.id}: " + when (r) {
                is LineReach.Reading.Uncheckable -> "uncheckable — ${r.why}"
                is LineReach.Reading.Ran -> LineReach.words(r, LineReach.conditional(p))
            } + (found?.let { "; " + mapperWords(it) } ?: "")
            if (record != null) out += record
        }
        return said to out
    }


    /**
     * [p]'s claimed role read off [deck]'s starter table (W.2a), going as [p] says (first unless it says second). Null when
     * it claims none or nothing stands to measure it by; a table made on another version of the deck or other scripts is
     * said, never read.
     */
    private fun roleOf(p: Play, deck: String, idx: CardIndex, kit: GoldfishKit?, d: GoldfishDeck?): CardCheck.Reading? {
        val role = StarterRole.claimed(p) ?: return null
        if (kit == null || d == null) return null
        val card = p.cards.firstOrNull()?.let { idx.byName(it) }?.id?.value?.let(kit::canonical) ?: return null
        val first = p.going != Play.Going.SECOND
        val table = h.mapper.storedStarters(deck, first)
            ?: return CardCheck.Reading(BrainState.SHOWN, "the deck holds it; map its starters (the Mapper) to measure it as ${role.word}")
        if (table.adopted(d.also, d.fingerprint).stale(d.fingerprint, Mapper.scripts(d, kit))) {
            return CardCheck.Reading(BrainState.SHOWN, "the deck holds it; its starter table is of another version of the deck or its effects — map its starters again to measure it as ${role.word}")
        }
        // The cards the table cannot play: not written for the mapper, or written with a warning still open.
        val unwritten = (d.main + d.extra).map(kit::canonical).distinct()
            .filter { kit.inert(it) || kit.trust.openWarnings(it).isNotEmpty() }
            .map { idx.byId(CardId(it))?.name ?: "#$it" }
        return StarterRole.measure(card, role, table, { c -> idx.byId(CardId(c))?.name ?: "#$c" }, unwritten)
    }

    /**
     * [decisions] judged at the moments code finds in the person's kept replays of [deck] (W.2b): the search in use at Fast,
     * the same judge the misplay finder uses, at most [DecisionCheck.MOST] moments each, seeded by the deck's print and the
     * entry. What was found in words, and the records.
     */
    private suspend fun decisionRecords(deck: String, decisions: List<Play>): Pair<List<String>, List<BrainCheck>> {
        val records = withContext(Dispatchers.IO) {
            h.duel.store.list(REPLAYS, ".json").mapNotNull { f -> DuelCodec.decode(f.text)?.let { f.name.removeSuffix(".json") to it } }
        }
        val idx = h.builder.index
        val d = if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck
        val print = d?.let { Ledger.fingerprint(it, idx::byId) }.orEmpty()
        val kit = h.goldfishKit()
        h.ladder.versionsNow()
        val version = h.ladder.inUse
        val prior = searchPrior(h)
        val catalog = h.duel.catalog
        val said = ArrayList<String>()
        val out = ArrayList<BrainCheck>()
        for (p in decisions) {
            val seed = LineReach.seed(print.ifEmpty { deck }, "p:${p.id}")
            val r = withContext(Dispatchers.Default) {
                val ctx = currentCoroutineContext()
                DecisionCheck.run(p, deck, records, catalog, seed, { game, decision ->
                    Review.judge(game, decision, kit, prior, version, SearchPlayer.Strength.FAST,
                        words = { root, s, seat -> SearchWords.root(root, s, seat, catalog, kit, game.header.seed) }, cancelled = { !ctx.isActive })
                }, cancelled = { !ctx.isActive })
            }
            said += "${p.id}: ${r.state.word} — ${r.why}"
            out += BrainCheck("p:${p.id}", "decision", LinePrint.of(p), print, r.state.word, r.why, System.currentTimeMillis(), seed, r.within, r.judged)
        }
        return said to out
    }

    private fun line(it: BrainItem) = "${it.id} · ${it.layer} ${it.kind} · ${it.state.word}${if (it.why.isNotBlank()) " (${it.why})" else ""}" +
        (if (it.source.isNotBlank()) " · ${it.source}'s word" else "") + " · ${it.title}"

    private fun whole(it: BrainItem) = line(it) + if (it.cards.isEmpty()) "" else "\nCards: " + it.cards.joinToString()

    companion object {
        const val PAGE = 30

        /** What a run can measure now: lines, decisions (W.2b), matchups, cards and rulings (W.2b). */
        val MEASURED_KINDS = setOf(Play.Kind.LINE, Play.Kind.DECISION, Play.Kind.MATCHUP, Play.Kind.CARD, Play.Kind.RULING)

        /** The Duel page's kept replays, in its store. */
        private const val REPLAYS = "replays"
    }
}

/**
 * What a deck's brain is read from (W.1b; W.3's Sleep reads views of it that are not stored yet): the playbook as stored, the
 * guide's entries, the ledger, the brain's own check records, the deck's prints when the deck as it stands is known, and
 * which cards' effects are not written. [items] reads any view of it the same way.
 */
internal class BrainRead(
    val book: Playbook,
    val guide: List<String>,
    val ledger: List<Proven>,
    val checks: List<BrainCheck>,
    val prints: Set<String>,
    val inert: (String) -> Boolean,
    /** O.4e: of a check's cards, those whose scripts a crew asked for and the person has not played. */
    val aiScripts: (List<Int>) -> List<String> = { emptyList() },
) {
    fun items(book: Playbook = this.book, guide: List<String> = this.guide, ledger: List<Proven> = this.ledger, checks: List<BrainCheck> = this.checks): List<BrainItem> =
        BrainItems.of(book, prints = prints, checks = checks, aiScripts = aiScripts, inert = inert) + BrainItems.guide(guide, ledger)
}

/**
 * [deck]'s brain as [BrainRead], made off the frame thread. Called from the main thread (the brain dialog, the tools) and,
 * since a sleep's task runs off it, from a worker: it only reads, and the effects' own reload hops to the main thread for
 * every state it writes. Null when the playbook cannot be read: nothing rather than half.
 */
internal suspend fun AiState.brainRead(deck: String): BrainRead? {
    // The playbook as stored, not the table's view, which lets checks on another version of the deck go: here they are
    // stale, the one state that says "worth checking again" (W.1's review). Its prints only when the deck as it stands is
    // known (the builder's, saved); else no claim either way.
    val book = playbookStored(deck) ?: return null
    val b = h.builder
    val prints = if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) setOf(Ledger.fingerprint(b.deck, b.index::byId), Ledger.fingerprintV1(b.deck)) else emptySet()
    val fx = h.effects
    if (!fx.loaded) fx.reloadNow()
    val trust = fx.trust()
    val index = h.builder.index
    val guideText = files.read(AiMemory.path(MemoryKind.GUIDE, deck))
    val ledgerText = files.read(Ledger.path(deck))
    val checksText = files.read(BrainChecks.path(deck))
    if (listOf(AiMemory.path(MemoryKind.GUIDE, deck), Ledger.path(deck), BrainChecks.path(deck)).any(files::unreadable)) return null
    val kit = GoldfishKit(trust) { code -> index.byId(CardId(code)) }
    // A check through a script a crew asked for (O.4e), not yet played by the person: said as Ai's script, never checked. The
    // effects' state read here, where it lives.
    val aiScripts = aiScriptsOf(kit)
    return withContext(Dispatchers.Default) {
        val inert: (String) -> Boolean = { name -> index.byName(name)?.id?.value?.let(kit::inert) ?: false }
        BrainRead(book, guideText?.let { AiMemory.parse(it).entries }.orEmpty(), Ledger.read(ledgerText), BrainChecks.read(checksText), prints, inert, aiScripts)
    }
}

/**
 * O.4e: of a check's cards, those whose scripts a crew asked for and the person has not played, by name — what makes a check
 * shown, never checked. The table's reading too (the review of 46658159).
 */
internal fun AiState.aiScriptsOf(kit: GoldfishKit): (List<Int>) -> List<String> {
    val fx = h.effects
    val trust = fx.trust()
    val asked = fx.asked
    val index = h.builder.index
    return { cards -> cards.filter { c -> FxAsks.byProfile(asked.of(kit.canonical(c))) && !trust.playedByYou(c) }.map { c -> index.byId(CardId(c))?.name ?: "#$c" } }
}

/** The deck's prints as it stands (the builder's, saved), or none when that cannot be said: what a check's print is read against. */
internal fun AiState.printsNow(deck: String): Set<String> {
    val b = h.builder
    return if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) setOf(Ledger.fingerprint(b.deck, b.index::byId), Ledger.fingerprintV1(b.deck)) else emptySet()
}

/** [deck]'s brain (W.1b): its playbook and guide entries with how each is known. Null when the playbook cannot be read. */
internal suspend fun AiState.brainItems(deck: String): List<BrainItem>? {
    val r = brainRead(deck) ?: return null
    return withContext(Dispatchers.Default) { r.items() }
}

/**
 * [matchups] of [deck] measured by the person's own games against each (W.2a, `MatchupCheck`), kept in the brain's records;
 * the lines said. Shared by `brain_check` and the re-check after a sync.
 */
internal suspend fun AiState.measureMatchups(deck: String, matchups: List<Play>): List<String> {
    if (matchups.isEmpty()) return emptyList()
    val (said, records) = matchupRecords(deck, matchups)
    files.write(BrainChecks.path(deck), BrainChecks.write(records.fold(files.readToChange(BrainChecks.path(deck), BrainChecks::readOrNull)) { all, r -> BrainChecks.put(all, r) }))
    return said
}

/** [matchups] measured by the person's own games (W.2a), nothing written: the words and the records. */
internal suspend fun AiState.matchupRecords(deck: String, matchups: List<Play>): Pair<List<String>, List<BrainCheck>> {
    if (matchups.isEmpty()) return emptyList<String>() to emptyList()
    val games = h.ledger(deck, null).all
    val now = System.currentTimeMillis()
    val said = ArrayList<String>()
    val out = ArrayList<BrainCheck>()
    for (p in matchups) {
        val r = MatchupCheck.read(p, games) ?: continue
        said += "${p.id}: ${r.state.word} — ${r.why}"
        out += BrainCheck("p:${p.id}", "matchup", LinePrint.of(p), "", r.state.word, r.why, now)
    }
    return said to out
}

/** After a sync brings games or Ai's files (W.2a): [deck]'s matchup entries measured again. Cheap: no engine. */
internal suspend fun AiState.recheckMatchups(deck: String) {
    val book = PlaybookCodec.read(files.read(PlaybookPaths.of(deck)), deck) ?: return
    measureMatchups(deck, book.entries.filter { it.kind == Play.Kind.MATCHUP })
}

/** W.6a: the brain's measures for [deck] — the exam and its control, the predictions by brain, the last report. */
internal suspend fun AiState.brainMeasure(deck: String): BrainMeasure.Reading = BrainMeasure.read(
    ExamLog.read(files.read(ExamLog.path(deck))),
    predictions(),
    ReportLog.read(files.read(ReportLog.path(deck))).maxByOrNull { it.at },
    // W.6b: Ai vs Ai with its brain against without, paired by deal, from the duel records.
    BrainSeries.read(h.duel.readResults(), deck, h.brainPairs.playing),
)

/**
 * Slice i, W.5a's promotion path (behind `brainInsights`): the hypotheses of [deck] as the person's later games judged them,
 * read and judged again now; what the brain dialog lists with the supported ones' Add to the playbook.
 */
internal suspend fun AiState.hypotheses(deck: String): List<Hypothesis> {
    if (!prefs.brainInsights) return emptyList()
    val path = Hypotheses.path(deck)
    val stored = Hypotheses.read(files.read(path))
    if (stored.isEmpty()) return stored
    val judged = Hypotheses.judge(stored, h.ledger(deck, null).all, deck, now())
    if (judged != stored) files.write(path, Hypotheses.write(judged))
    return judged
}

/**
 * [id], a hypothesis of [deck] the person's later games supported, made a principle in the deck's playbook by the person's
 * click (slice i) — never Ai's: no tool reaches this. Its state is MEASURED by a record of the experiment's own counts. What
 * was done, in words; or why not.
 */
internal suspend fun AiState.promoteHypothesis(deck: String, id: String): Result<String> = runCatching {
    if (!prefs.brainInsights) error("The brain's insights are off: turn them on in Settings › Ai.")
    val path = Hypotheses.path(deck)
    val all = hypotheses(deck)
    val hyp = all.firstOrNull { it.id == id } ?: error("No hypothesis $id on this deck.")
    Promotion.refusal(hyp)?.let { error("Not added: $it.") }
    val card = h.builder.index.byId(CardId(hyp.card))?.name ?: error("Its card is not in the pool now.")
    val learn = AiLearn(h, this)
    val said = learn.keep(deck, listOf(Promotion.draft(hyp, card)))
    val play = playbookStored(deck)?.entries?.firstOrNull { e -> e.sources.any { it.ref == Promotion.ref(hyp) } }
        ?: error(said.ifBlank { "The playbook did not keep it." })
    val checks = files.readToChange(BrainChecks.path(deck), BrainChecks::readOrNull)
    files.write(BrainChecks.path(deck), BrainChecks.write(checks + Promotion.record(play, hyp, now())))
    files.write(path, Hypotheses.write(all.map { if (it.id == hyp.id) it.copy(promoted = play.id) else it }))
    "Added to the playbook as ${play.id}, measured by your games since ${hyp.id} was registered."
}
