package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookReview
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.ai.LearnTools
import com.kaiharimoto.mastertool.core.ai.SidingJudge
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.ReplayExam
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.ai.course.CourseSearch
import com.kaiharimoto.mastertool.core.ai.course.CourseText
import com.kaiharimoto.mastertool.core.ai.course.Sections
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.MatchupWords
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookNames
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.ai.swarm.SwarmUnit
import com.kaiharimoto.neue.ai.swarm.Swarms
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** [deckId]'s playbook as kept; an empty one when none is, null when its file cannot be read. */
internal fun AiState.playbook(deckId: String): Playbook? {
    val book = playbookStored(deckId) ?: return null
    // A run made on another version of the deck proves nothing now (wave 1): read as unproven, never written so — computed, as
    // the brain's states are. Stored, it would be a write a device makes from its own copy of the deck: one that had not yet
    // received an edit would strip proofs another device just made, and sync would carry that everywhere. Only the deck as
    // saved: a card tried without saving changes nothing.
    if (deckId != h.builder.deckId || h.builder.dirty || book.entries.none { it.check != null } || h.builder.deck.main.isEmpty()) return book
    val prints = setOf(Ledger.fingerprint(h.builder.deck, h.builder.index::byId), Ledger.fingerprintV1(h.builder.deck))
    return PlaybookEdits.unproveStale(book, prints)
}

/**
 * [deckId]'s playbook as Ai plays from it at a table, its own, a match's or the Lounge's: without what the engine disproved on
 * the deck as it is ([BrainChecks.unrefuted]), which is the deck [dealt] there and the one saved, for a sided deck is neither.
 */
internal fun AiState.tablePlaybook(deckId: String, dealt: SeatSetup?): Playbook? {
    val book = playbook(deckId) ?: return null
    val checks = BrainChecks.read(files.read(BrainChecks.path(deckId)))
    if (checks.isEmpty()) return book
    val at = dealt?.let { d -> Deck(d.main.map(::CardId), d.extra.map(::CardId), emptyList()) }
    return BrainChecks.unrefuted(book, checks, printsNow(deckId) + setOfNotNull(at?.let { Ledger.fingerprint(it, h.builder.index::byId) }))
}

/** [deckId]'s playbook as stored, every check as kept: what a write starts from (never the read view above). */
internal fun AiState.playbookStored(deckId: String): Playbook? =
    try { PlaybookCodec.read(files.readToChange(PlaybookPaths.of(deckId)), deckId) } catch (e: UnreadableFile) { null }

/**
 * The learning tools (mastery, 1.1.43, `LearnTools`): the deck's playbook searched, read and written, and every course
 * studied for the deck searched and opened as a reference — in a conversation, in Fine Tuning, in a course study and at
 * the table. The deck is the one asked for, else the study's, else the one Ai plays at the table, else the builder's.
 * A course's held-out replays are never shown.
 */
internal class AiLearn(
    private val h: NeueHolders,
    private val ai: AiState,
    /** The table a deck is played at as this is asked, null where it is played at none: what is disproved is not read there. */
    private val table: (deck: String) -> SeatSetup? = { null },
) {
    private val files get() = ai.files

    /**
     * Answers [name] for [deckId] (the deck it is about, already chosen), or null when it is not a learning tool.
     * [sources] are what a number in a playbook entry is proven against ([Evidence.judge]); [sourced] makes every entry
     * say where it was learned.
     */
    suspend fun run(name: String, i: JsonObject, deckId: String?, sources: () -> List<Evidence.Source>, sourced: Boolean = true): MetaAnswer? {
        if (name !in NAMES) return null
        // The replay library is every deck's: no deck needed (1.1.51).
        if (name == "replay_library") return replayLibrary(ToolArgs.string(i, "query").orEmpty(), ToolArgs.string(i, "open"), ToolArgs.string(i, "what") ?: "text", ToolArgs.int(i, "from") ?: 0)
        // Heavy Swarm (Phase X, `X.md` §5.2): a unit's writes are drafts, and it reads kept knowledge plus its own drafts. A
        // swarm crew with no unit at work here writes nothing at all. Its deck is its unit's, whatever deck is open: a unit
        // claims nothing (its writes are its draft's), so no claim pins the deck for it.
        val swarmCrew = Swarms.crewHere()
        if (swarmCrew != null) {
            val unit = if (h.ai.prefs.heavySwarm && h.swarmStarted) h.swarm.unitOf(swarmCrew) else null
            if (unit == null) return fail(Swarms.ORPHAN)
            val named = ToolArgs.string(i, "deck_id")?.trim()?.takeIf { it.isNotEmpty() && it != "open" }
            if (named != null && named != unit.deck) return fail("This unit studies ${deckName(unit.deck)} alone.")
            val deck = unit.deck
            return when (name) {
                "playbook_search" -> search(deck, i, unit)
                "playbook_read" -> read(deck, ToolArgs.strings(i, "ids"), unit)
                "playbook_write" -> write(deck, i, sources, sourced, unit)
                "playbook_check" -> check(deck, ToolArgs.strings(i, "ids"), unit)
                "playbook_gaps" -> gaps(deck)
                "course_search" -> courseSearch(deck, ToolArgs.string(i, "query").orEmpty(), ToolArgs.int(i, "limit") ?: 20)
                "course_open" -> courseOpen(deck, ToolArgs.string(i, "ref").orEmpty(), ToolArgs.int(i, "from") ?: 0, ToolArgs.string(i, "course"))
                else -> null
            }
        }
        // A course study keeps to its own deck, whatever deck it names (1.1.52: it could write another deck's playbook).
        val deck = currentCoroutineContext()[StudyRun]?.deckId ?: ToolArgs.string(i, "deck_id")?.trim()?.takeIf { it.isNotEmpty() } ?: deckId
            ?: return fail("No deck in view: open one, or name it with deck_id.")
        // What is kept of a deck went with it, and is not begun again (B1303).
        if (name == "playbook_write" && ai.deckIsGone(deck)) return fail(AiState.DECK_IS_GONE)
        return when (name) {
            "playbook_search" -> search(deck, i)
            "playbook_read" -> read(deck, ToolArgs.strings(i, "ids"))
            "playbook_write" -> write(deck, i, sources, sourced)
            "playbook_gaps" -> gaps(deck)
            "playbook_check" -> check(deck, ToolArgs.strings(i, "ids"))
            "course_search" -> courseSearch(deck, ToolArgs.string(i, "query").orEmpty(), ToolArgs.int(i, "limit") ?: 20)
            "course_open" -> courseOpen(deck, ToolArgs.string(i, "ref").orEmpty(), ToolArgs.int(i, "from") ?: 0, ToolArgs.string(i, "course"))
            else -> null
        }
    }

    // ---- the playbook -------------------------------------------------------------------------------------------

    /** The playbook as stored: what every write starts from. */
    fun book(deckId: String): Playbook? = ai.playbookStored(deckId)

    /** The playbook as read: a check on another version of the deck read as none (`AiState.playbook`). */
    private fun view(deckId: String): Playbook? = table(deckId)?.let { ai.tablePlaybook(deckId, it) } ?: ai.playbook(deckId)

    /** What a unit reads: the kept playbook with its own drafts on top, never another unit's. */
    private fun view(deckId: String, unit: SwarmUnit?): Playbook? = if (unit == null) view(deckId) else view(deckId)?.let(unit::overlay)

    internal fun save(book: Playbook) {
        files.write(PlaybookPaths.of(book.deckId), PlaybookCodec.write(book))
        // The playbook in words beside it: what the Library shows the person, and what `recall` searches.
        files.write(PlaybookPaths.of(book.deckId).removeSuffix(".json") + ".md", words(book), whole = true)
    }

    /**
     * [drafts] kept in [deck]'s playbook by the person's click (wave 1: a review's lessons, `MisplayLessons`): each checked as
     * any entry is, a twin refused; the answer in words. Never Ai's own write — it has `playbook_write` for that.
     */
    fun keep(deck: String, drafts: List<PlaybookEdits.Draft>, prove: ((Play) -> Check)? = null): String {
        val book = book(deck) ?: return UNREADABLE
        val out = PlaybookEdits.add(book, drafts, ai.now())
        // A line the engine made carries its proof (wave 1, MapperLines): set on the entry as kept, its print with it.
        val proven = if (prove == null) out.book else out.changed.fold(out.book) { b, id -> b.entry(id)?.let { e -> b.with(e.copy(check = prove(e))) } ?: b }
        if (out.changed.isNotEmpty()) save(proven)
        return out.message
    }

    /** The source refs [deck]'s playbook holds: what a lesson already kept is known by. */
    fun refs(deck: String): Set<String> = book(deck)?.entries?.flatMap { e -> e.sources.map { it.ref } }?.toSet().orEmpty()

    private fun words(book: Playbook): String = buildString {
        appendLine("# Playbook · ${deckName(book.deckId)}")
        Play.Kind.entries.forEach { kind ->
            val of = book.entries.filter { it.kind == kind }
            if (of.isEmpty()) return@forEach
            appendLine()
            appendLine("## ${kind.word.replaceFirstChar(Char::titlecase)}s")
            of.forEach { appendLine(); appendLine(PlaybookSearch.render(it)) }
        }
    }

    private fun search(deck: String, i: JsonObject, unit: SwarmUnit? = null): MetaAnswer {
        val book = view(deck, unit) ?: return fail(UNREADABLE)
        if (book.entries.isEmpty()) return ok("The playbook for ${deckName(deck)} is empty: nothing has been learned into it yet.", "Searched the playbook")
        val kind = ToolArgs.string(i, "kind")?.let { Play.Kind.of(it) }
        val page = PlaybookSearch.page(
            book, ToolArgs.string(i, "query").orEmpty(), kind, ToolArgs.strings(i, "cards"), ToolArgs.string(i, "source"),
            ToolArgs.int(i, "from") ?: 0, ToolArgs.int(i, "limit") ?: 20,
        )
        val hits = page.hits
        if (hits.isEmpty()) {
            return ok(
                if (page.total > 0) "No more: the ${page.total} matches end before ${page.from + 1}." else "Nothing in the playbook (${book.size} entries) matches. playbook_search with no query lists them.",
                "Searched the playbook",
            )
        }
        val counts = Play.Kind.entries.mapNotNull { k -> book.entries.count { it.kind == k }.takeIf { it > 0 }?.let { "$it ${k.word}s" } }.joinToString()
        val end = page.from + hits.size
        unit?.saw(hits.map { it.play.id }, this.book(deck) ?: book)
        // Every match is reachable: the rest a page at a time, said, never silently left out.
        val more = if (end < page.total) "\n(${page.total - end} more: playbook_search again with from = $end.)" else ""
        // Learned from courses and replays: someone else's words, enveloped as any outside text is (1.1.52).
        return ok("Playbook for ${deckName(deck)} — $counts. Matches ${page.from + 1}–$end of ${page.total}:\n" + Untrusted.wrap("the playbook for ${deckName(deck)}", hits.joinToString("\n") { PlaybookSearch.line(it.play) }) + more,
            "Searched the playbook: ${page.total} found")
    }

    private fun read(deck: String, ids: List<String>, unit: SwarmUnit? = null): MetaAnswer {
        val book = view(deck, unit) ?: return fail(UNREADABLE)
        if (ids.isEmpty()) return fail("Name the entries to read (ids from playbook_search).")
        unit?.saw(ids.take(20), this.book(deck) ?: book)
        val found = ids.take(20).map { id ->
            book.entry(id)?.let(PlaybookSearch::render)
                ?: if (table(deck) != null && ai.playbook(deck)?.entry(id) != null) "$id is not played from: a check on this deck contradicts it." else "No entry $id."
        }
        return ok(Untrusted.wrap("the playbook for ${deckName(deck)}", found.joinToString("\n\n")), "Read ${ids.size} playbook ${if (ids.size == 1) "entry" else "entries"}")
    }

    private suspend fun write(deck: String, i: JsonObject, sources: () -> List<Evidence.Source>, sourced: Boolean, unit: SwarmUnit? = null): MetaAnswer {
        // The library is asked first, and the playbook read after it: what was kept meanwhile is never written over (B1346).
        val library = runCatching { h.deps.deckRepository.all() }.getOrDefault(emptyList())
        val decks = library.map { it.entry.id to it.entry.name }
        val own = deckOf(deck)
        val reader = names(deck, (book(deck) ?: return fail(UNREADABLE)).let { unit?.overlay(it) ?: it })
        val stored = book(deck) ?: return fail(UNREADABLE)
        val book = unit?.overlay(stored) ?: stored
        // A unit adds and edits; merging and removing are the person's and Sleep's, never a campaign's (`X.md` §4.8).
        if (unit != null && ToolArgs.string(i, "op") in setOf("merge", "remove")) {
            return fail("A Heavy Swarm unit adds and updates entries; merging and removing are left to the person and Sleep.")
        }
        val now = ai.now()
        // Wave 1: each entry as the model may write it — its card names read as the cards they mean, "verified" left to a run,
        // and the deck it is against tied to the library's — with what that changed said in the answer.
        val notes = LinkedHashSet<String>()
        val pool by lazy { sources() }
        // What the person said here, in the conversation and in answer to a question: what "the person" is held to as a source.
        val theirs by lazy { pool.filter { it.tool == Evidence.PERSON || it.tool == "ask_user" }.map { it.content } }
        fun prepared(o: JsonObject, was: Play? = null): PlaybookEdits.Draft {
            val (given, said) = PlaybookEdits.fromModel(draft(o))
            said?.let(notes::add)
            if (was == null && given.confidence == null) notes += PlaybookEdits.UNSAID
            val (d0, claimed) = PlaybookEdits.fromPerson(given, theirs, was?.sources.orEmpty())
            claimed?.let(notes::add)
            val (d1, reads) = PlaybookNames.apply(d0, reader)
            PlaybookNames.words(reads).takeIf { it.isNotBlank() }?.let { notes += it.trim() }
            return d1.copy(againstId = d1.againstId ?: againstOf(d1.against, decks))
        }
        val out = when (ToolArgs.string(i, "op")) {
            "add" -> {
                val entries = (i["entries"] as? JsonArray)?.mapNotNull { it as? JsonObject }
                    ?: (i["entry"] as? JsonObject)?.let(::listOf) ?: return fail("op add needs entries: [{kind, title, …}].")
                PlaybookEdits.add(book, entries.map { prepared(it) }, now, sourced)
            }
            "update" -> {
                val id = ToolArgs.string(i, "id") ?: return fail("op update needs the id.")
                val e = i["entry"] as? JsonObject ?: return fail("op update needs entry: the fields to change.")
                PlaybookEdits.update(book, id, prepared(e, book.entry(id)), now, sourced)
            }
            "merge" -> PlaybookEdits.merge(book, ToolArgs.string(i, "keep") ?: return fail("op merge needs keep."), ToolArgs.strings(i, "fold"), now)
            "remove" -> PlaybookEdits.remove(book, ToolArgs.string(i, "id") ?: return fail("op remove needs the id."))
            else -> return fail("op is add, update, merge or remove.")
        }
        if (out.changed.isEmpty()) return fail(out.message)
        // A number in an entry carries its proof, as in the guide (1.0.98): one nobody computed or said is refused.
        // Only words that are new are judged: an update that adds a source, and a merge, keep what was already proven.
        val refused = out.changed.mapNotNull { out.book.entry(it) }
            .filter { p -> ToolArgs.string(i, "op") != "merge" && book.entry(p.id)?.let(::text) != text(p) }
            .mapNotNull { p -> (Evidence.judge(text(p), pool, "", now) as? Evidence.Verdict.Refused)?.let { p.id to it.message } }
        if (refused.isNotEmpty()) {
            return fail("Not written — " + refused.joinToString("; ") { (id, why) -> "$id: $why" })
        }
        // Siding that cannot be played and an opponent nobody read about are never written, whoever writes them (B1391, B1393); a
        // unit's draft is refused for a name that is no card's too, as its gate would, while it can still be mended.
        if (ToolArgs.string(i, "op") != "merge") {
            val written = out.changed.mapNotNull { out.book.entry(it) }
            val across = written.map { it.againstId }.filter { it.isNotEmpty() }.toSet()
            val held = heldTo(own, library.filter { it.entry.id in across }.map { it.entry.deck }, h.builder.index)
            written.filter { MatchupWords.changed(book.entry(it.id), it) }.firstNotNullOfOrNull { p ->
                (MatchupWords.missided(p, held) ?: MatchupWords.unsourced(p) ?: if (unit != null) MatchupWords.unnamed(p, held) else null)
                    ?.let { "Not written, nothing of this call — “${p.title.take(60)}”: $it." }
            }?.let { return fail(it) }
        }
        if (unit != null) {
            // A decision or a ruling needs a DecisionCheck/RulingCheck run before Keep (G10, `X.md` §5.3), and no unit holds
            // one in this release: refused here, said why, rather than drafted only for G10 to refuse (the on-path review).
            out.changed.mapNotNull { out.book.entry(it) }.firstOrNull { it.kind in Swarms.UNCHECKABLE_HERE }?.let { p ->
                return fail("Not drafted — ${p.id} is a ${p.kind.word}, and a Heavy Swarm unit cannot run its check yet, so it would never be kept. Write it as a line (checked with playbook_check), a card note or a principle.")
            }
            // Drafted, never saved: what its numbers rest on is kept with the draft, as the host saw it.
            val proofs = out.changed.mapNotNull { out.book.entry(it) }
                .mapNotNull { p -> (Evidence.judge(text(p), pool, "", now) as? Evidence.Verdict.Proved)?.proven?.proofs }.flatten()
            val evidence = if (proofs.isEmpty()) emptyList() else pool.filter { s -> proofs.any { it.tool == s.tool && it.input == s.input } }
            unit.drafted(stored, out.book, out.changed, evidence)
            val said = (if (notes.isEmpty()) out.message else out.message + "\n" + notes.joinToString("\n")) +
                "\n(A draft for the advisor's Keep: it is not in the playbook until kept. Check each line with playbook_check.)"
            return ok(said, "Drafted ${out.changed.size} playbook ${if (out.changed.size == 1) "entry" else "entries"}")
        }
        save(out.book)
        PlaybookReview.change(stored, out.book)?.let { change ->
            val study = currentCoroutineContext()[StudyRun]
            if (study != null) ai.courses.wrote(study.courseId, change) else if (ai.inLesson()) ai.tuneWrote += change
        }
        val said = if (notes.isEmpty()) out.message else out.message + "\n" + notes.joinToString("\n")
        return ok(said, out.said.firstOrNull()?.let { if (out.said.size > 1) "Playbook: ${out.changed.size} entries written" else it } ?: "Wrote the playbook")
    }

    /**
     * `playbook_check` (wave 1, 2026-11, the engine bridge): lines followed on the written effects off the frame thread, and
     * what each run proved kept on its entry — the playbook read again first, so an entry edited, or a deck changed, while
     * it ran keeps nothing. Never while the Mapper runs: the two would share the computer's cores.
     */
    /** Wave 1's verifying run, also `brain_check`'s first half (W.2a): the only writer of `Play.check`. */
    internal suspend fun check(deck: String, ids: List<String>, unit: SwarmUnit? = null): MetaAnswer {
        val asked = ids.map { it.trim() }.filter { it.isNotEmpty() }.distinctBy { it.lowercase() }
        if (asked.isEmpty()) return fail("Name the lines to check (ids from playbook_search, kind line).")
        if (asked.size > LineCheck.MOST) return fail("At most ${LineCheck.MOST} lines a call: check ${asked.take(LineCheck.MOST).joinToString()} first.")
        // No line can be followed without them, and one that was proven would lose its check for it.
        if (h.builder.index.size == 0) return fail(NO_CARDS)
        val book = (book(deck) ?: return fail(UNREADABLE)).let { b -> unit?.overlay(b) ?: b }
        h.mapper.running?.let { return fail("The Mapper is busy on page 10 (${it.kind.words.lowercase()}): check the lines once it is done, or the person stops it.") }
        val fx = h.effects
        // Read before the kit is made, or every card would play as one with no written effect.
        if (!fx.loaded) fx.reloadNow()
        val index = h.builder.index
        val d = deckOf(deck) ?: return fail("No saved deck $deck: a line is checked on the deck it is about.")
        val print = Ledger.fingerprint(d, index::byId)
        val kit = GoldfishKit(fx.trust()) { code -> index.byId(CardId(code)) }
        val cards = GoldfishDeck(d.main.map { it.value }, d.extra.map { it.value }, deck, print)
        val plays = asked.map { id -> id to book.entry(id) }
        val deadline = System.currentTimeMillis() + LineCheck.SECONDS * 1_000L
        val ran = withContext(Dispatchers.Default) {
            // The time allowed, and the conversation stopped: asked between engine moves, since a search never suspends.
            val ctx = currentCoroutineContext()
            val stop = { !ctx.isActive || System.currentTimeMillis() > deadline }
            plays.map { (id, p) -> Triple(id, p, p?.let { LineCheck.run(it, cards, kit, { n -> index.byName(n)?.id?.value }, cancelled = stop) }) }
        }
        // Back on the caller's thread: the playbook and the deck read again, so what changed while it ran is never written over.
        val moved = deckOf(deck)?.let { Ledger.fingerprint(it, index::byId) } != print
        val before = book(deck) ?: return fail(UNREADABLE)
        val now = System.currentTimeMillis()
        val said = ArrayList<String>()
        var after = before
        var verified = 0
        for ((id, p, v) in ran) {
            if (p == null || v == null) {
                said += "No entry $id."
                continue
            }
            said += LineCheck.words(p, v, kit::name)
            if (v is LineCheck.Verdict.Verified) verified++
            if (moved) continue
            val c = (v as? LineCheck.Verdict.Verified)?.let { LineCheck.check(p, it, print, now, kit::name) }
            val out = LineCheck.apply(after, p.id, LinePrint.of(p), v, c, now)
            if (out.words.isNotBlank()) said += out.words
            if (out.changed) after = out.book
        }
        if (moved) said += DECK_MOVED
        if (unit != null) {
            // A unit's check is kept beside its draft (`X.md` §5.2), never on a stored entry; the store's own is run at Keep.
            for ((_, p, v) in ran) {
                if (p == null || v == null || moved) continue
                val c = (v as? LineCheck.Verdict.Verified)?.let { LineCheck.check(p, it, print, now, kit::name) }
                unit.ran(p, v is LineCheck.Verdict.Verified, v::class.simpleName.orEmpty().lowercase(), LineCheck.words(p, v, kit::name), c, now)
            }
            return ok(said.joinToString("\n"), "Checked ${ran.size} drafted line${if (ran.size == 1) "" else "s"} on the engine: $verified verified")
        }
        if (after !== before) save(after)
        return ok(said.joinToString("\n"), "Checked ${ran.size} line${if (ran.size == 1) "" else "s"} on the engine: $verified verified")
    }

    /** [deck] as kept: the builder's while it is open there (its unsaved edits too), else the library's. */
    private suspend fun deckOf(deck: String): Deck? =
        if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck

    /**
     * How [deck]'s playbook reads a card name (wave 1): a card's own name as printed; else one card of those near the entry
     * — the deck's own, the matchup's deck in a Fine Tuning run about one, and the cards the playbook already names.
     */
    private suspend fun names(deck: String, book: Playbook): (String) -> PlaybookNames.Read {
        val index = h.builder.index
        val near = LinkedHashSet<String>()
        near += deckCards(deck)
        ai.session?.againstId?.takeIf { ai.session?.deckId == deck }?.let { near += deckCards(it) }
        book.entries.flatMap { it.allCards }.filter { index.byName(it) != null }.forEach { near += it }
        return { written -> PlaybookNames.read(written, { n -> index.byName(n)?.name }, near, { index.cards.asSequence().map { it.name } }) }
    }

    /**
     * The library deck an entry's [against] means: the matchup a Fine Tuning run is about when it names that deck (or says
     * nothing else), else a deck of the library by its name; null when it means none.
     */
    private fun againstOf(against: String?, decks: List<Pair<String, String>>): String? {
        val run = ai.session?.againstId?.let { id -> id to (ai.session?.againstName ?: decks.firstOrNull { it.first == id }?.second.orEmpty()) }
        val said = against?.trim().orEmpty()
        if (said.isEmpty()) return null
        val n = PlaybookSearch.norm(said)
        run?.let { (id, name) -> if (name.isNotBlank() && (PlaybookSearch.norm(name) == n || PlaybookSearch.norm(name).contains(n) || n.contains(PlaybookSearch.norm(name)))) return id }
        val named = decks.filter { PlaybookSearch.norm(it.second) == n }
        return named.singleOrNull()?.first
    }

    /** An entry's words, every field: what its numbers are judged in. */
    private fun text(p: Play) = listOf(p.title, p.body, p.situation, p.choice, p.why, p.endBoard, p.through.joinToString(" "), p.weakTo.joinToString(" "),
        p.steps.joinToString(" ") { it.action + " " + it.result }).joinToString("\n")

    private fun draft(o: JsonObject): PlaybookEdits.Draft {
        fun str(k: String) = ToolArgs.string(o, k)
        fun list(k: String) = if (o[k] != null) ToolArgs.strings(o, k) else null
        val steps = (o["steps"] as? JsonArray)?.mapNotNull { e ->
            when (e) {
                is JsonObject -> Step(str2(e, "card"), str2(e, "action"), str2(e, "result"))
                is JsonPrimitive -> e.contentOrNull?.let { t -> Step(t.substringBefore(':').trim(), t.substringAfter(':', t).substringBefore('→').trim(), t.substringAfter('→', "").trim()) }
                else -> null
            }
        }
        val sources = (o["sources"] as? JsonArray)?.mapNotNull { e ->
            when (e) {
                is JsonObject -> Source(str2(e, "ref"), str2(e, "note"))
                is JsonPrimitive -> e.contentOrNull?.let { Source(it) }
                else -> null
            }
        } ?: str("source")?.let { listOf(Source(it)) }
        return PlaybookEdits.Draft(
            kind = str("kind")?.let { Play.Kind.of(it) },
            title = str("title"), body = str("body"), cards = list("cards"), needs = list("needs"), steps = steps,
            endBoard = str("end_board") ?: str("endBoard"), through = list("through"), weakTo = list("weak_to") ?: list("weakTo"),
            situation = str("situation"), choice = str("choice"), why = str("why"), against = str("against"),
            going = str("going")?.let { Play.Going.of(it) }, sources = sources, confidence = str("confidence")?.let { Play.Confidence.of(it) },
        )
    }

    private fun str2(o: JsonObject, k: String) = ToolArgs.string(o, k).orEmpty()

    private suspend fun gaps(deck: String): MetaAnswer {
        val book = view(deck) ?: return fail(UNREADABLE)
        val cards = deckCards(deck)
        val known = book.entries.filter { it.kind == Play.Kind.CARD }.flatMap { it.cards + it.title }.map(PlaybookSearch::norm).toSet()
        val noEntry = cards.filter { PlaybookSearch.norm(it) !in known }
        val lines = book.entries.filter { it.kind == Play.Kind.LINE }
        val decisions = book.entries.filter { it.kind == Play.Kind.DECISION }
        val text = buildString {
            appendLine("The playbook for ${deckName(deck)}: " + Play.Kind.entries.joinToString { k -> "${book.entries.count { it.kind == k }} ${k.word}s" } + ".")
            if (cards.isNotEmpty()) appendLine("Cards in the deck with no card entry (${noEntry.size} of ${cards.size}): " + noEntry.joinToString().ifBlank { "none" })
            lines.filter { it.through.isEmpty() }.takeIf { it.isNotEmpty() }?.let { appendLine("Lines saying nothing on what they play through: " + it.joinToString { l -> l.id }) }
            lines.filter { it.weakTo.isEmpty() }.takeIf { it.isNotEmpty() }?.let { appendLine("Lines saying nothing on what stops them: " + it.joinToString { l -> l.id }) }
            decisions.filter { it.sources.size <= 1 }.takeIf { it.isNotEmpty() }?.let { appendLine("Decisions resting on one source: " + it.joinToString { d -> d.id }) }
            book.entries.filter { it.trust == Play.Confidence.INFERRED && it.sources.size <= 1 }.takeIf { it.isNotEmpty() }
                ?.let { appendLine("Inferred and confirmed by nothing yet: " + it.joinToString { e -> e.id }) }
            // Wave 1: what was marked verified with no run behind it, and names that are no card (the table cannot find them).
            book.entries.filter { it.unchecked }.takeIf { it.isNotEmpty() }
                ?.let { appendLine("Marked verified, but no run checked them (read as inferred): " + it.joinToString { e -> e.id }) }
            val index = h.builder.index
            book.entries.mapNotNull { p -> PlaybookNames.unknown(p) { index.byName(it) != null }.takeIf { it.isNotEmpty() }?.let { p.id to it } }
                .takeIf { it.isNotEmpty() }
                ?.let { bad ->
                    appendLine(
                        "Names that are no card's, so the table never finds these entries by them — update each with the card's printed name: " +
                            bad.joinToString("; ") { (id, n) -> "$id (${n.joinToString { "“$it”" }})" },
                    )
                }
            book.entries.filter { (it.kind == Play.Kind.MATCHUP || it.kind == Play.Kind.DECISION) && it.against.isNotBlank() && it.againstId.isBlank() }
                .takeIf { it.isNotEmpty() }
                ?.let { appendLine("Matchup notes not tied to a deck of the library (the table matches by the deck): " + it.joinToString { e -> "${e.id} (${e.against})" }) }
            if (book.entries.none { it.kind == Play.Kind.MATCHUP }) appendLine("No matchup entries yet.")
            if (lines.none { it.going == Play.Going.SECOND } && decisions.none { it.going == Play.Going.SECOND }) appendLine("Nothing yet on playing going second.")
        }
        return ok(text.trim(), "Counted the playbook's gaps")
    }

    /** The names of the cards in [deck], each once. */
    private suspend fun deckCards(deck: String): List<String> {
        val d: Deck = if (deck == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(deck)?.entry?.deck ?: return emptyList()
        return (d.main + d.extra + d.side).distinct().mapNotNull { h.builder.index.byId(it)?.name }.distinct()
    }

    private fun deckName(deck: String): String =
        if (deck == h.builder.deckId) h.builder.deckName.ifBlank { "this deck" } else ai.courses.courses().firstOrNull { it.deckId == deck }?.deckName?.ifBlank { null } ?: "this deck"

    // ---- the courses, as a reference ----------------------------------------------------------------------------------

    private fun coursesFor(deck: String): List<Course> = ai.courses.courses().filter { it.deckId == deck && it.listed }

    /**
     * The DuelingBook replays any course holds out for its exam, whichever deck it is for, as the library asks: never read through
     * another course that links to the same duel (1.1.47, B654).
     */
    private fun heldOut(): Set<String> =
        ai.courses.courses().flatMap { c -> c.replays.filter { it.exam }.mapNotNull { DbReplays.id(it.url) } }.toSet()

    /** Every document of [c] a reader may see: chapters and their notes, replays (never the exam's) and their notes. */
    private fun docs(c: Course, prefix: String, held: Set<String> = emptySet()): List<CourseSearch.Doc> = buildList {
        c.chapters.forEach { ch ->
            files.read(CoursePaths.page(c.id, ch.n))?.let { add(CourseSearch.Doc("${prefix}ch. ${ch.n}", ch.title, it)) }
            files.read(CoursePaths.notes(c.id, ch.n))?.let { add(CourseSearch.Doc("${prefix}ch. ${ch.n} notes", ch.title, it)) }
        }
        c.replays.filter { !it.exam && DbReplays.id(it.url) !in held }.forEach { r ->
            files.read(CoursePaths.replayText(c.id, r.n))?.let { add(CourseSearch.Doc("${prefix}replay ${r.n}", r.players, it)) }
            files.read(CoursePaths.replayNotes(c.id, r.n))?.let { add(CourseSearch.Doc("${prefix}replay ${r.n} notes", r.players, it)) }
        }
    }

    private fun courseSearch(deck: String, query: String, limit: Int): MetaAnswer {
        if (query.isBlank()) return fail("Say what to find.")
        val courses = coursesFor(deck)
        if (courses.isEmpty()) return ok("No course has been studied for ${deckName(deck)}.", "Searched the courses")
        val many = courses.size > 1
        val held = heldOut()
        val docs = courses.flatMap { c -> docs(c, if (many) "${c.id}: " else "", held) }
        val hits = CourseSearch.search(docs, query, limit)
        if (hits.isEmpty()) return ok("Nothing in the courses studied for this deck matches “$query”.", "Searched the course")
        val text = hits.joinToString("\n") { "${it.ref}${if (it.title.isNotBlank()) " (${it.title.take(60)})" else ""}, line ${it.line}: ${it.excerpt}" } +
            "\n(course_open with the ref reads it whole.)"
        return ok(Untrusted.wrap(courses.first().label, text), "Searched the course: ${hits.size} found")
    }

    private fun courseOpen(deck: String, ref: String, from: Int, courseId: String?): MetaAnswer {
        val courses = coursesFor(deck)
        val c = courseId?.let { id -> courses.firstOrNull { it.id == id } } ?: courses.firstOrNull { ref.startsWith(it.id + ":") } ?: courses.firstOrNull()
            ?: return fail("No course has been studied for ${deckName(deck)}.")
        val r = ref.substringAfter("${c.id}:").trim().lowercase()
        if (r == "contents" || r.isBlank()) {
            // Its chapters' titles and its replays' players are other people's words, as the course's own are.
            return ok(Untrusted.wrap("${c.label}, its contents", buildString {
                appendLine("${c.label}${if (c.author.isNotBlank()) " by ${c.author}" else ""} — ${c.chapters.size} chapters, ${c.studied.size} replays.")
                c.chapters.forEach { appendLine("ch. ${it.n} ${it.title}" + if (it.state == Chapter.State.NOTED) " (noted)" else "") }
                c.studied.forEach { appendLine("replay ${it.n} (ch. ${it.chapter}) ${it.players}") }
            }.trim()), "Read the course's contents")
        }
        val notes = r.endsWith("notes")
        val n = Regex("""\d+""").find(r)?.value?.toIntOrNull() ?: return fail("Name a chapter (ch. 4) or a replay (replay 12), or contents.")
        val (path, label) = when {
            r.startsWith("replay") -> {
                val rp = c.replay(n) ?: return fail("No replay $n.")
                if (rp.exam || DbReplays.id(rp.url) in heldOut()) return fail("Replay $n is held out: it is the exam, and is never read before it.")
                (if (notes) CoursePaths.replayNotes(c.id, n) else CoursePaths.replayText(c.id, n)) to "replay $n"
            }
            else -> {
                c.chapter(n) ?: return fail("No chapter $n.")
                (if (notes) CoursePaths.notes(c.id, n) else CoursePaths.page(c.id, n)) to "ch. $n"
            }
        }
        val text = files.read(path) ?: return fail("Nothing kept for $label${if (notes) " notes" else ""} yet.")
        val shown = if (notes) text else Sections.numbered(text)
        return ok(Untrusted.wrap("${c.label}, $label${if (notes) " (notes)" else ""}", CourseText.part(shown, from)), "Read ${c.label}, $label")
    }

    // ---- the replay library (1.1.51) ------------------------------------------------------------------------------

    private fun replayLibrary(query: String, open: String?, what: String, from: Int): MetaAnswer {
        val shelf = ai.replays
        // Never a replay held out for an exam: what Ai is asked stays unread. Nor one the person added that a course would hold
        // out if it found it (1.1.52: read here first, it could be asked in an exam later).
        val all = shelf.entries().filter { !it.heldOut && !(it.added && ReplayExam.held(it.url)) }
        if (open.isNullOrBlank()) {
            val found = shelf.search(all, query)
            if (found.isEmpty()) return ok(if (all.isEmpty()) "No replay is kept yet." else "No kept replay matches “$query”.", "Searched the replay library")
            val text = found.take(60).joinToString("\n") { e ->
                "[${e.id}] ${e.label}" + (if (e.games > 0) ", ${e.games} game${if (e.games == 1) "" else "s"}" else "") +
                    (if (e.added) " — added by the person" + (if (e.note.isNotBlank()) ": ${e.note}" else "") else " — ${e.courseLabel}, replay ${e.n} (ch. ${e.chapter}), ${e.state}")
            } + (if (found.size > 60) "\n(${found.size - 60} more: narrow the query.)" else "") + "\n(replay_library with open = the id reads one.)"
            return ok(Untrusted.wrap("the replay library", text), "Searched the replay library: ${found.size} found")
        }
        val e = all.firstOrNull { it.id == open.trim().removePrefix("[").removeSuffix("]") } ?: return fail("No replay ${open.trim()} in the library (or it is held out for an exam).")
        val notes = what == "notes"
        val text = (if (notes) shelf.notes(e) else shelf.words(e)) ?: return fail(if (notes) "No notes were taken on that replay." else "That replay could not be read.")
        return ok(Untrusted.wrap("DuelingBook replay ${e.id} (${e.url})" + if (notes) " (notes)" else "", CourseText.part(text, from)), "Read replay ${e.label}")
    }

    private fun ok(content: String, summary: String) = MetaAnswer(content, summary)
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    companion object {
        /** What a check hears while the app has not read its cards: nothing was run, and nothing is changed. */
        const val NO_CARDS = "The app is still reading its cards, so nothing can be checked by them: try again in a moment."

        /** Said when the deck changed while lines were checked: nothing of the run is kept (Heavy Swarm's Keep waits on it). */
        const val DECK_MOVED = "The deck changed while they ran: nothing was kept — check them again."

        val NAMES = LearnTools.names
        const val UNREADABLE = "The playbook file could not be read: it is left as it is, never written over. Tell the person."
    }
}

/** What a matchup's words are held to on [deck] against [across] (B1391, B1393): one way for a playbook write and the gates. */
internal fun heldTo(deck: Deck?, across: List<Deck>, index: CardIndex): MatchupWords.Held = MatchupWords.Held(
    sided = { out, into -> deck?.let { SidingJudge.judge(it, out, into, index).problems } ?: listOf("the deck it is for is not in the library") },
    names = (listOfNotNull(deck) + across).flatMap { it.main + it.extra + it.side }.distinct().mapNotNull { index.byId(it)?.name }.distinct(),
    isCard = { n: String -> index.byName(n) != null }.takeIf { index.size > 0 },
)
