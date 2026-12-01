package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.mastertool.core.ai.brain.CardCheck
import com.kaiharimoto.mastertool.core.ai.brain.MatchupCheck
import kotlinx.coroutines.isActive
import kotlinx.coroutines.currentCoroutineContext
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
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
    /** Wave 1's verifying run (`AiLearn.check`): the only writer of `Play.check`. */
    private val verify: suspend (deck: String, ids: List<String>) -> MetaAnswer,
) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? {
        if (name !in setOf("brain_state", "brain_search", "brain_read", "brain_check")) return null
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
     * `brain_check` (W.2a): wave 1's verifying run, then the reach on real hands, its reading kept in the brain's own
     * records. One function, two hosts: on the desk a checker's task on the conversation's crew (seen, stoppable, one at a
     * time); on a tablet or phone, as `playbook_check` always ran, off the frame thread.
     */
    private suspend fun check(deck: String, ids: List<String>): MetaAnswer {
        val asked = ids.map { it.trim().removePrefix("p:") }.filter { it.isNotEmpty() }.distinct()
        if (asked.isEmpty()) return fail("Name the entries to check (ids from brain_search, p:…).")
        if (asked.size > LineCheck.MOST) return fail("At most ${LineCheck.MOST} entries a call.")
        val conversation = ai.session?.id
        val words = if (ai.crews.here && conversation != null) {
            ai.crews.codeTask(conversation, currentCoroutineContext()[CrewRun], "Check ${asked.joinToString()} by running them") { checkNow(deck, asked) }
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
        val lines = asked.mapNotNull { id -> book.entry(id)?.takeIf { it.kind == Play.Kind.LINE } }
        val matchups = asked.mapNotNull { id -> book.entry(id)?.takeIf { it.kind == Play.Kind.MATCHUP } }
        val cardEntries = asked.mapNotNull { id -> book.entry(id)?.takeIf { it.kind == Play.Kind.CARD } }
        asked.filter { id -> lines.none { it.id == id } && matchups.none { it.id == id } && cardEntries.none { it.id == id } }
            .forEach { said += "$it: not a line, a matchup or a card — those are what this version checks." }
        // A card entry held to the card (W.2a): known by name, held by the deck (any artwork: the name is the card's).
        if (cardEntries.isNotEmpty()) {
            val idx = h.builder.index
            val d = if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck
            val held = d?.let { (it.main + it.extra + it.side).mapNotNull { c -> idx.byId(c)?.name?.lowercase() }.toSet() }.orEmpty()
            var records = BrainChecks.read(ai.files.read(BrainChecks.path(deck)))
            val now = System.currentTimeMillis()
            for (p in cardEntries) {
                val r = CardCheck.read(p, { n -> idx.byName(n) != null }, { n -> idx.byName(n)?.name?.lowercase() in held }) ?: continue
                said += "${p.id}: ${r.state.word} — ${r.why}"
                records = BrainChecks.put(records, BrainCheck("p:${p.id}", "card", LinePrint.of(p), "", r.state.word, r.why, now))
            }
            ai.files.write(BrainChecks.path(deck), BrainChecks.write(records))
        }
        // A matchup, measured by the person's own games against that deck (W.2a): this deck's ledger, people's games only.
        if (matchups.isNotEmpty()) said += ai.measureMatchups(deck, matchups)
        if (lines.isEmpty()) return said.joinToString("\n")
        // Wave 1's own verifying run first: it alone writes a line as verified.
        said += verify(deck, lines.map { it.id }).content
        val fx = h.effects
        if (!fx.loaded) fx.reloadNow()
        val index = h.builder.index
        val d = (if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck) ?: return (said + "No saved deck $deck.").joinToString("\n")
        val print = Ledger.fingerprint(d, index::byId)
        val kit = GoldfishKit(fx.trust()) { code -> index.byId(CardId(code)) }
        val cards = GoldfishDeck(d.main.map { it.value }, d.extra.map { it.value }, deck, print)
        val deadline = System.currentTimeMillis() + LineCheck.SECONDS * 1_000L
        val read = withContext(Dispatchers.Default) {
            val ctx = currentCoroutineContext()
            val stop = { !ctx.isActive || System.currentTimeMillis() > deadline }
            // A line that claims a rate is run on enough hands for that number to be judged.
            lines.map { p ->
                val hands = if (LineReach.claim(p) != null) LineReach.CLAIMED else LineReach.HANDS
                p to LineReach.run(p, cards, kit, { n -> index.byName(n)?.id?.value }, LineReach.seed(print, "p:${p.id}"), hands, cancelled = stop)
            }
        }
        val now = System.currentTimeMillis()
        var records = BrainChecks.read(ai.files.read(BrainChecks.path(deck)))
        for ((p, r) in read) {
            val record = when (r) {
                is LineReach.Reading.Uncheckable -> BrainCheck("p:${p.id}", "line", LinePrint.of(p), print, BrainState.UNCHECKABLE.word, r.why, now)
                is LineReach.Reading.Ran -> {
                    val conditional = LineReach.conditional(p)
                    val claimed = LineReach.claim(p)
                    // A claimed rate is judged against the run's range; else the line's own verdict.
                    val verdict = claimed?.let { LineReach.judgeClaim(r, it) } ?: LineReach.verdict(r, conditional)
                    val words = (claimed?.let { "claims ${(it * 100).toInt()} %; " } ?: "") + LineReach.words(r, conditional)
                    val state = when (verdict) {
                        LineReach.Verdict.CONTRADICTED -> BrainState.CONTRADICTED
                        LineReach.Verdict.TOO_FEW -> null
                        // Every hand: wave 1's run above verifies it, or it is measured all the same — never verified here.
                        else -> BrainState.MEASURED
                    }
                    state?.let { BrainCheck("p:${p.id}", "line", LinePrint.of(p), print, it.word, words, now, LineReach.seed(print, "p:${p.id}"), r.followed, r.decided) }
                }
            }
            said += "${p.id}: " + when (r) {
                is LineReach.Reading.Uncheckable -> "uncheckable — ${r.why}"
                is LineReach.Reading.Ran -> LineReach.words(r, LineReach.conditional(p))
            }
            if (record != null) records = BrainChecks.put(records, record)
        }
        ai.files.write(BrainChecks.path(deck), BrainChecks.write(records))
        return said.joinToString("\n")
    }

    private fun line(it: BrainItem) = "${it.id} · ${it.layer} ${it.kind} · ${it.state.word}${if (it.why.isNotBlank()) " (${it.why})" else ""}" +
        (if (it.source.isNotBlank()) " · ${it.source}'s word" else "") + " · ${it.title}"

    private fun whole(it: BrainItem) = line(it) + if (it.cards.isEmpty()) "" else "\nCards: " + it.cards.joinToString()

    companion object {
        const val PAGE = 30
    }
}

/**
 * [deck]'s brain (W.1b): its playbook and guide entries with how each is known, computed off the frame thread; the effects'
 * trust is read first, on the main thread where it lives. Null when the playbook cannot be read: nothing rather than half.
 */
internal suspend fun AiState.brainItems(deck: String): List<BrainItem>? {
    // The playbook as stored, not the table's view, which lets checks on another version of the deck go: here they are
    // stale, the one state that says "worth checking again" (W.1's review). Its prints only when the deck as it stands is
    // known (the builder's, saved); else no claim either way.
    val book = PlaybookCodec.read(files.read(PlaybookPaths.of(deck)), deck) ?: return null
    val b = h.builder
    val prints = if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) setOf(Ledger.fingerprint(b.deck, b.index::byId), Ledger.fingerprintV1(b.deck)) else emptySet()
    val fx = h.effects
    if (!fx.loaded) fx.reloadNow()
    val trust = fx.trust()
    val index = h.builder.index
    val guideText = files.read(AiMemory.path(MemoryKind.GUIDE, deck))
    val ledgerText = files.read(Ledger.path(deck))
    val checksText = files.read(BrainChecks.path(deck))
    return withContext(Dispatchers.Default) {
        val kit = GoldfishKit(trust) { code -> index.byId(CardId(code)) }
        val inert: (String) -> Boolean = { name -> index.byName(name)?.id?.value?.let(kit::inert) ?: false }
        val guide = guideText?.let { AiMemory.parse(it).entries }.orEmpty()
        BrainItems.of(book, prints = prints, inert = inert, checks = BrainChecks.read(checksText)) + BrainItems.guide(guide, Ledger.read(ledgerText))
    }
}

/**
 * [matchups] of [deck] measured by the person's own games against each (W.2a, `MatchupCheck`), kept in the brain's records;
 * the lines said. Shared by `brain_check` and the re-check after a sync.
 */
internal suspend fun AiState.measureMatchups(deck: String, matchups: List<Play>): List<String> {
    if (matchups.isEmpty()) return emptyList()
    val games = h.ledger(deck, null).all
    var records = BrainChecks.read(files.read(BrainChecks.path(deck)))
    val now = System.currentTimeMillis()
    val said = ArrayList<String>()
    for (p in matchups) {
        val r = MatchupCheck.read(p, games) ?: continue
        said += "${p.id}: ${r.state.word} — ${r.why}"
        records = BrainChecks.put(records, BrainCheck("p:${p.id}", "matchup", LinePrint.of(p), "", r.state.word, r.why, now))
    }
    files.write(BrainChecks.path(deck), BrainChecks.write(records))
    return said
}

/** After a sync brings games or Ai's files (W.2a): [deck]'s matchup entries measured again. Cheap: no engine. */
internal suspend fun AiState.recheckMatchups(deck: String) {
    val book = PlaybookCodec.read(files.read(PlaybookPaths.of(deck)), deck) ?: return
    measureMatchups(deck, book.entries.filter { it.kind == Play.Kind.MATCHUP })
}
