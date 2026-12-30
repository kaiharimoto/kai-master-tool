package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.SidingJudge
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.neue.ai.crew.BookWrite
import com.kaiharimoto.neue.ai.crew.CrewRun
import kotlinx.coroutines.currentCoroutineContext
import com.kaiharimoto.mastertool.core.ai.crew.ClaimScope
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Recall
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.GuideBudget
import com.kaiharimoto.mastertool.core.ai.memory.GuideRewrite
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryQuery
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.memory.MemoryWrite
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.SessionQuestions
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.SuggestionsTool
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.BuiltInSkills
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.ai.vision.ReadCards
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.ai.report.ReportMeasures
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.prep.ledger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put

/**
 * Ai's memory and its writing (split out of [AiHost], Phase H, H.3): the memory files read and written in scope, skills,
 * past sessions, recall, the reader's guide and the session report. A course study's own deck and evidence when one runs
 * ([StudyRun]); else the deck in view.
 */
internal class AiMemoryTools(private val h: NeueHolders, private val ai: AiState, private val host: AiHost) {
    private val state get() = h.builder
    private val neue get() = h.neue
    private val webs get() = h.webs
    private val index get() = state.index

    private fun ok(content: String, summary: String) = MetaAnswer(content, summary)
    private fun ok(content: JsonElement, summary: String) = MetaAnswer(content.toString(), summary)
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    private suspend fun stored(id: String): StoredDeck? = h.deps.deckRepository.byId(id)

    suspend fun run(name: String, i: JsonObject, study: StudyRun? = null): MetaAnswer? = runWith(name, i, study, ownProofTurns())

    /** [agent]: an agent's own transcript, whose numbers are its own — never the panel's conversation (the review of 7e31419e). */
    private fun said(study: StudyRun?, agent: List<ChatTurn>?): List<ChatTurn> = study?.evidence() ?: agent ?: ai.session?.turns.orEmpty()

    private suspend fun runWith(name: String, i: JsonObject, study: StudyRun?, agent: List<ChatTurn>?): MetaAnswer? = when (name) {
        "memory" -> memory(ToolArgs.string(i, "action")!!, ToolArgs.string(i, "scope")!!, ToolArgs.string(i, "text"), ToolArgs.string(i, "old_text"), study, ToolArgs.string(i, ClaimScope.PINNED), agent)
        "memory_read" -> memoryRead(
            ToolArgs.string(i, "scope")!!, ToolArgs.string(i, "id"), ToolArgs.string(i, "query"), ToolArgs.string(i, "label"),
            ToolArgs.int(i, "from"), ToolArgs.int(i, "count"), study,
        )
        "skill_view" -> skillView(ToolArgs.string(i, "name")!!)
        "skill_manage" -> skillManage(i)
        "session_search" -> sessionSearch(ToolArgs.string(i, "query")!!, ToolArgs.int(i, "limit") ?: 12)
        "session_report" -> sessionReport(i)
        "reader_guide" -> readerGuide(i, agent)
        "resolve_cards" -> resolveCards(ToolArgs.objects(i, "cards"))
        "recall" -> recall(ToolArgs.string(i, "query").orEmpty(), ToolArgs.string(i, "scope") ?: "this", ToolArgs.int(i, "limit") ?: 8)
        else -> null
    }

    /**
     * The deck a guide, report or book write is about (1.0.98, the red team): a Fine Tuning run's own deck to its end,
     * whatever the builder shows meanwhile; else the builder's.
     */
    private val pinned: AiSession? get() = ai.session?.takeIf { it.pinsGuide }
    private val aboutId: String? get() = pinned?.deckId ?: state.deckId
    private val aboutName: String get() = pinned?.deckName ?: state.deckName

    private fun memoryTarget(scope: String, id: String? = null, study: StudyRun? = null): Triple<MemoryKind, String?, String>? = when (scope) {
        "user" -> Triple(MemoryKind.USER, null, ai.name)
        "agent" -> Triple(MemoryKind.AGENT, null, ai.name)
        // How the open deck plays (1.0.48): its own file, in a web or not. A course study writes the guide of the deck it
        // was started for, whatever the builder shows meanwhile.
        "guide" -> if (study != null) Triple(MemoryKind.GUIDE, study.deckId, study.deckName) else (id ?: aboutId)?.let { Triple(MemoryKind.GUIDE, it, if (it == aboutId) aboutName else "this deck") }
        "web" -> (id?.let { webs.library.byId(it) } ?: host.scope()?.takeIf { it.kind == MemoryKind.WEB }?.let { webs.library.byId(it.id) })
            ?.let { Triple(MemoryKind.WEB, it.id, it.name) }
        "deck" -> {
            val here = host.scope()
            when {
                id != null -> Triple(MemoryKind.DECK, id, state.deckName)
                // A deck in a web keeps its notes in the web's file.
                here?.kind == MemoryKind.WEB -> Triple(MemoryKind.WEB, here.id, here.name)
                here != null -> Triple(MemoryKind.DECK, here.id, here.name)
                else -> null
            }
        }
        else -> null
    }

    /**
     * [memoryTarget] of a conversation read back once it is over ([ReadBack], B1156): the deck and web it was about at its last
     * message, never what is open by now, and none where that is not known or gone since. A deck put in a web since has its
     * notes there.
     */
    private suspend fun targetNow(scope: String, id: String? = null, study: StudyRun? = null): Triple<MemoryKind, String?, String>? {
        val back = currentCoroutineContext()[ReadBack] ?: return memoryTarget(scope, id, study)
        if (id != null || scope == "user" || scope == "agent") return memoryTarget(scope, id, study)
        val stood = back.stood ?: return null
        if (scope == "guide") return stood.deckId?.takeIf { stored(it) != null }?.let { Triple(MemoryKind.GUIDE, it, stood.deckName) }
        val at = stood.scope ?: return null
        val web = if (at.kind == MemoryKind.WEB) webs.library.byId(at.id) ?: return null else webs.library.webOf(at.id)
        return when {
            web != null -> Triple(MemoryKind.WEB, web.id, web.name)
            scope == "deck" && stored(at.id) != null -> Triple(MemoryKind.DECK, at.id, at.name)
            else -> null
        }
    }

    /**
     * The guide's ledger after a write (1.0.98): each new entry judged against what this conversation computed and what
     * the person said ([Evidence.judge]); an entry that kept a number from the one it replaces, or from the guide as it
     * was, keeps that number's proof. A failure is the refusal, in words for Ai.
     */
    private suspend fun proveGuide(deckId: String, before: List<String>, after: List<String>, replaced: String?, study: StudyRun? = null, agent: List<ChatTurn>? = null): Result<List<Proven>> = runCatching {
        val was = ai.files.readToChange(Ledger.path(deckId), Ledger::readOrNull)
        // The guide's own deck's print, open in the builder or not (the review of 7e31419e): a proof made off the builder's
        // deck — a pinned Fine Tuning run, a study — must still go stale when that deck changes.
        val deck = if (deckId == state.deckId) Ledger.fingerprint(state.deck, index::byId)
        else h.deps.deckRepository.byId(deckId)?.entry?.deck?.let { Ledger.fingerprint(it, index::byId) }.orEmpty()
        val now = ai.now()
        // What the guide already held is a source for the numbers it keeps: their proofs go with them.
        val carried = before.joinToString("\n")
        // The lines' rates the brain's checks measured on this deck as it stands (W.2a): proofs of their own, stale with the print.
        val measured = BrainChecks.sources(BrainChecks.read(ai.files.read(BrainChecks.path(deckId))), deck)
        val sources = Evidence.sources(said(study, agent)) + measured + Evidence.Source(Evidence.CARRIED, "", carried)
        var next = Ledger.prune(was, after)
        // A set: a guide of thousands of entries is compared in one pass (1.1.11).
        val held = before.toHashSet()
        // A number kept from the guide lends the proof and status its own record had — never more (1.1.52: an author's number
        // re-read from the guide came out checked, its "(per …)" dropped).
        val records = was.filter { it.entry == replaced || it.entry in held }
        after.filter { it !in held }.forEach { entry ->
            // W.4d: a number Ai's own code computed vouches only while its package is admitted on this device for the file it ran.
            val admitted: (Evidence.Source) -> Boolean = { src -> ai.prefs.codeProofs && AiCodeTools.admittedSource(ai.files::read, deckId, src.content) }
            when (val v = Evidence.judge(entry, sources, deck, now, carried = records, admitted = admitted)) {
                Evidence.Verdict.Words -> Unit
                is Evidence.Verdict.Refused -> error(v.message)
                is Evidence.Verdict.Proved -> next = Ledger.put(next, v.proven, replaced)
            }
        }
        // The person turned Ai's code off as a proof: nothing it vouched for stands checked (the review of 7e31419e).
        if (!ai.prefs.codeProofs) Evidence.codeOff(next) else next
    }

    /** A note written: one at a time, from the file read to the file written (B429), so two at once both stay. */
    private suspend fun memory(action: String, scope: String, text: String?, old: String?, study: StudyRun? = null, pinned: String? = null, agent: List<ChatTurn>? = null): MetaAnswer =
        writes.withLock {
            // Begun again when the file changed while the note was judged: the person's own save, an undo, Sleep.
            repeat(AGAIN) { memoryOnce(action, scope, text, old, study, pinned, agent)?.let { return@withLock it } }
            fail("The file kept changing while this was written: nothing was written. Try again.")
        }

    /** One try at [memory]: null when what it was worked out from is no longer what the file says, and nothing was written. */
    private suspend fun memoryOnce(action: String, scope: String, text: String?, old: String?, study: StudyRun? = null, pinned: String? = null, agent: List<ChatTurn>? = null): MetaAnswer? {
        // A course study keeps to the deck's guide: no notes on the person, no lessons of Ai's from someone else's words.
        if (study != null && scope != "guide") return fail("A course study writes the deck's guide only.")
        // An agent's write lands where its claim was judged (the review of 7e31419e), whatever is open now.
        val back = currentCoroutineContext()[ReadBack]
        val pinnedTarget = pinned?.let { r ->
            val id = r.substringAfter(':', "").takeIf { it.isNotBlank() } ?: return fail("Nothing to write to.")
            when (r.substringBefore(':')) {
                "guide" -> Triple(MemoryKind.GUIDE, id, if (id == state.deckId) state.deckName else "this deck")
                "notes" -> Triple(MemoryKind.DECK, id, if (id == state.deckId) state.deckName else "this deck")
                "web" -> Triple(MemoryKind.WEB, id, webs.library.byId(id)?.name ?: "this web")
                else -> return fail("Nothing to write to.")
            }
        }
        val (kind, id, name) = pinnedTarget ?: targetNow(scope, study = study) ?: return fail(
            if (back != null) "The deck or web that conversation was about is not known, or gone: only the scopes user and agent are written to now."
            else if (scope == "web") "No web is in scope: the open deck is in no web, and none is on screen." else "Save the deck first; a deck never saved has no notes or guide yet.",
        )
        // A deck deleted meanwhile has no file of its own any more, and gets none (B1303).
        if (id != null && (kind == MemoryKind.GUIDE || kind == MemoryKind.DECK) && ai.deckIsGone(id)) return fail(AiState.DECK_IS_GONE)
        // A file that is there and cannot be read is not an empty one: nothing is written over it (B428).
        val began = try { ai.files.readToChange(AiMemory.path(kind, id)) } catch (e: UnreadableFile) { return fail(e.message.orEmpty()) }
        val doc = began?.let(AiMemory::parse) ?: MemoryDoc.blank(AiMemory.title(kind, name))
        val inWebForDeck = scope == "deck" && kind == MemoryKind.WEB
        val entry = text?.let { if (inWebForDeck && !it.startsWith("[")) "[${back?.stood?.deckName ?: state.deckName}] $it" else it }
        val write = when (action) {
            "add" -> AiMemory.add(doc, entry ?: return fail("add needs text."), kind.limit, kind.entryLimit)
            "replace" -> AiMemory.replace(doc, old ?: return fail("replace needs old_text."), entry ?: return fail("replace needs text."), kind.limit, kind.entryLimit)
            "remove" -> AiMemory.remove(doc, old ?: text ?: return fail("remove needs old_text."))
            // The whole guide at once (1.0.66): only in Refactor guide, which ends in the person's review.
            "rewrite" -> when {
                kind != MemoryKind.GUIDE -> return fail("rewrite is for the guide only.")
                // A study is never the person's Refactor guide, whatever the panel shows meanwhile (1.1.52).
                study != null || ai.session?.mode != AiSession.MODE_REFACTOR -> return fail("rewrite is for Refactor guide. Here, use replace and remove.")
                else -> GuideRewrite.rewrite(doc, text ?: return fail("rewrite needs text: the whole guide."), kind.entryLimit)
            }
            else -> return fail("Actions: add, replace, remove.")
        }
        // The guide's numbers carry their proof (1.0.98, the evidence ledger): a percentage or odds nobody computed is refused.
        var ledger: List<Proven>? = null
        if (write is MemoryWrite.Done && kind == MemoryKind.GUIDE && id != null) {
            ledger = proveGuide(id, doc.entries, write.doc.entries, old, study, agent).getOrElse { return fail(it.message ?: "Not written.") }
        }
        // What one Fine Tuning run may add to the guide, by its intensity (1.0.66: Deep, 20,000 characters).
        if (write is MemoryWrite.Done && kind == MemoryKind.GUIDE && action != "rewrite") {
            (if (study != null) study.guideRoom else ai.guideRoom())?.let { (start, budget, label) ->
                GuideBudget.refusal(start, write.doc.used, budget, label)?.let {
                    // The run is full, never the guide (1.1.9): the person is told when the run ends, and the next run carries on.
                    if (study != null) study.filled = GuideBudget.filled(budget, label) else ai.guideFilled = GuideBudget.filled(budget, label)
                    return fail(it)
                }
            }
        }
        return when (write) {
            is MemoryWrite.Done -> {
                if (!ai.files.writeOver(AiMemory.path(kind, id), began, write.doc.render())) return null
                if (ledger != null && id != null) ai.files.write(Ledger.path(id), Ledger.write(ledger))
                // A study's own change to the guide, written down: its review lists what the study wrote, and Undo all takes
                // back that and nothing else (1.1.52: it put back the whole guide as it was days before).
                if (study != null) {
                    val path = AiMemory.path(kind, id)
                    MemoryReview.diff(mapOf(path to doc.render()), mapOf(path to write.doc.render())).forEach { ai.courses.wrote(study.courseId, it) }
                }
                ok(write.message, when (action) {
                    "add" -> "Remembered: ${entry.orEmpty().take(100)}"
                    "replace" -> "Updated a memory"
                    "rewrite" -> "Rewrote the guide"
                    else -> "Forgot: ${old.orEmpty().take(80)}"
                })
            }
            is MemoryWrite.Refused -> fail(write.message)
        }
    }

    /**
     * A memory file read a page at a time (1.1.11): the files have no cap, so this is how Ai reaches what its prompt left
     * out — by [query], [label] or range ([from], [count]), each entry numbered by its place in the file.
     */
    private suspend fun memoryRead(scope: String, id: String?, query: String?, label: String?, from: Int?, count: Int?, study: StudyRun? = null): MetaAnswer {
        val (kind, fid, name) = targetNow(scope, id, study) ?: return fail("Nothing in scope for $scope.")
        val doc = try {
            withContext(Dispatchers.IO) { ai.files.memoryToChange(kind, fid, name) }
        } catch (e: UnreadableFile) {
            return fail("${e.message} Never take it for empty.")
        }
        val title = doc.preamble.firstOrNull { it.startsWith("# ") }?.removePrefix("# ")?.trim() ?: AiMemory.title(kind, name)
        val text = withContext(Dispatchers.Default) { MemoryQuery.read(doc, title, query, label, from, count) }
        val how = when {
            !query.isNullOrBlank() -> " for “${query.trim()}”"
            !label.isNullOrBlank() -> " under ${label.trim()}"
            from != null -> " from entry $from"
            else -> ""
        }
        return ok(text, "Read ${kind.name.lowercase()} memory$how")
    }

    private fun skillView(name: String): MetaAnswer {
        val skill = ai.skills().firstOrNull { it.name == Skills.slug(name) } ?: return fail("No skill $name. Skills: ${ai.skills().joinToString { it.name }}.")
        return ok(skill.body, "Read the skill ${skill.name}")
    }

    private suspend fun skillManage(i: JsonObject): MetaAnswer {
        val name = Skills.slug(ToolArgs.string(i, "name")!!)
        if (name.isEmpty()) return fail("A skill needs a name.")
        val action = ToolArgs.string(i, "action")
        // A skill of the app's name stands in for the app's own (`Skills.merge`), changing how Ai does a whole
        // kind of task from then on: the person says yes first, the way a destructive tool asks.
        val builtIn = BuiltInSkills.all.firstOrNull { it.name == name }
        if (builtIn != null && (action == "create" || action == "patch") && !ai.prefs.alwaysAllow) {
            val confirm = Confirm(
                "Change how ${ai.name} does “$name”?",
                "“$name” is one of the app's own skills: ${builtIn.description.trimEnd('.')}. ${ai.name}'s version is used in its place " +
                    "from now on, until it is deleted.",
                action = "skill_manage",
            )
            if (!ai.ask(confirm)) return fail("The person said no: $name stays the app's. Don't change it unless they ask.")
        }
        // Read once the person has answered: what it is now is what is changed.
        val own = ai.files.ownSkills().firstOrNull { it.name == name }
        return when (action) {
            "create" -> {
                val body = ToolArgs.string(i, "body") ?: return fail("create needs body.")
                val description = ToolArgs.string(i, "description") ?: return fail("create needs description.")
                ai.files.saveSkill(Skill(name, description, body))
                ok("Saved the skill $name.", "Wrote the skill $name")
            }
            "patch" -> {
                val base = own ?: ai.skills().firstOrNull { it.name == name }?.copy(builtIn = false) ?: return fail("No skill $name.")
                val old = ToolArgs.string(i, "old_text") ?: return fail("patch needs old_text.")
                val new = ToolArgs.string(i, "new_text") ?: return fail("patch needs new_text.")
                if (old !in base.body) return fail("That text is not in $name.")
                ai.files.saveSkill(base.copy(body = base.body.replace(old, new), description = ToolArgs.string(i, "description") ?: base.description))
                ok("Improved $name.", "Improved the skill $name")
            }
            "delete" -> {
                if (own == null) return fail("Only your own skills can be deleted; $name is the app's.")
                ai.files.deleteSkill(name)
                ok("Deleted $name.", "Deleted the skill $name")
            }
            else -> fail("Actions: create, patch, delete.")
        }
    }

    private suspend fun sessionSearch(query: String, limit: Int): MetaAnswer {
        val words = query.lowercase().split(' ').filter { it.isNotBlank() }
        val hits = withContext(Dispatchers.IO) { ai.files.sessionsForAi() }.flatMap { s ->
            s.turns.filter { !it.isToolResults || it.hasQueued }.mapNotNull { t ->
                // The person's words, queued ones too (2026-12, `ChatTurn.personWords`); Ai's own text otherwise.
                val text = if (t.role == com.kaiharimoto.mastertool.core.ai.Role.USER) t.personText else t.text
                if (words.all { text.lowercase().contains(it) }) {
                    val at = text.lowercase().indexOf(words.first())
                    "${java.time.Instant.ofEpochMilli(t.at).toString().take(10)} “${s.title}” (${if (t.role == com.kaiharimoto.mastertool.core.ai.Role.USER) "person" else "you"}): …${text.substring((at - 80).coerceAtLeast(0), (at + 160).coerceAtMost(text.length)).replace('\n', ' ')}…"
                } else null
            }
        }.take(limit.coerceIn(1, 40))
        return ok(if (hits.isEmpty()) "Nothing found for “$query”." else hits.joinToString("\n"), "Searched past conversations for “$query”")
    }

    /** Fine Tuning's report (1.0.54): kept beside the deck's guide, and a PDF when the session ends. */
    /** Words found in this conversation's saved history, the summarised part too, or in every conversation (1.0.56). */
    private suspend fun recall(query: String, scope: String, limit: Int): MetaAnswer {
        if (query.isBlank()) return fail("Say what to find.")
        // Everything Ai remembers (1.1.11): every memory file, entry by entry — what a prompt's budget left out.
        if (scope == "memory") {
            val hits = withContext(Dispatchers.IO) {
                val files = ai.files.memoryFiles().filter { it.name != Persona.FILE }
                    .associate { it.relativeTo(ai.files.root).invariantSeparatorsPath to it.readText() }
                MemoryQuery.search(files, query, limit.coerceIn(1, 30))
            }
            val said = hits.joinToString("\n") { "${it.path} [${it.number}]: ${it.excerpt}" }
            return ok(
                if (hits.isEmpty()) "Nothing in memory holds “$query”." else "$said\n(memory_read with the file's scope and from = the number reads an entry whole, with its neighbours.)",
                "Recalled “$query” from memory",
            )
        }
        // The open conversation too, through the same filter (the review of 1cab99a6): a seat's, opened from the history while
        // an agent still runs, is never read back.
        val current = ai.session?.takeIf { AiSession.readableByAi(it) }
        // A seat's conversation (Ai vs Ai, the Lounge) is never recalled (O.5c): its reasoning about a hidden hand is its own.
        val pool = if (scope == "all") (withContext(Dispatchers.IO) { ai.files.sessionsForAi() }.filter { it.id != current?.id } + listOfNotNull(current)) else listOfNotNull(current)
        val hits = Recall.search(pool, query, limit.coerceIn(1, 30))
        val day = java.time.format.DateTimeFormatter.ISO_LOCAL_DATE.withZone(java.time.ZoneId.systemDefault())
        val said = hits.joinToString("\n") { h ->
            val where = if (h.session == current?.id) "this conversation" else "“${h.title}”"
            "${day.format(java.time.Instant.ofEpochMilli(h.at))}, $where, ${h.speaker}: …${h.excerpt}…"
        }
        return ok(if (hits.isEmpty()) "Nothing found for “$query”." else said, "Recalled “$query”" + if (scope == "all") " across conversations" else "")
    }

    /** Names read off a picture, matched to cards (1.0.55). */
    private fun resolveCards(lines: List<JsonObject>): MetaAnswer {
        if (lines.isEmpty()) return fail("Give the cards you read.")
        val read = lines.take(80).mapNotNull { o ->
            val name = ToolArgs.string(o, "name")?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
            ReadCards.Read(name, ToolArgs.int(o, "count") ?: 1, ToolArgs.string(o, "section"))
        }
        val matches = ReadCards.resolve(read, index)
        val unsure = matches.count { !it.sure }
        return ok(
            ReadCards.describe(matches),
            "Read ${matches.size} cards off the picture" + if (unsure > 0) ", $unsure to check" else "",
        )
    }

    /** The reader's guide (1.0.67): a book about the open deck, written a chapter at a time and checked as it goes. */
    private suspend fun readerGuide(i: JsonObject, agent: List<ChatTurn>? = null): MetaAnswer {
        val deckId = aboutId ?: return fail("Save the deck first: the guide belongs to a saved deck.")
        val kept = currentCoroutineContext()[BookWrite]
        if (kept != null && kept.deck != deckId) return fail("Another deck was opened meanwhile: nothing is written. Say which deck's guide this is for, and try again.")
        val path = GuideBook.path(deckId)
        val text = ai.files.read(path)
        if (text == null && ai.files.file(path).isFile) return fail("This deck's guide book could not be read from the disk just now: nothing is written. Try again.")
        // A book this version cannot read (a newer build's) is never written over: the person keeps it whole.
        val book = GuideBook.read(text) ?: if (!text.isNullOrBlank()) {
            return fail("This deck's guide book cannot be read by this version: it may have been written by a newer one, or be damaged. Nothing is written over it. Update Neue on this device, or restore the book from a backup.")
        } else GuideBook(aboutName)
        // Editor Suggestions (2026-12-08): a pass read when the person asks, a suggestion answered or commented on. Nothing here
        // writes the book: a suggestion is done by the chapter actions below first, and `done` is taken only when code sees it.
        if (ToolArgs.string(i, "action") in SuggestionsTool.ACTIONS) return suggestions(deckId, book, i)
        // Heavy Swarm (Phase X, the X.3 review): while a campaign runs on the desk the desk is the book's one writer; a phone
        // or tablet that knows it from the desk's feed reads the book and writes nothing.
        if (ToolArgs.string(i, "action") in BOOK_WRITES && swarmWritesOnDesk(ai, deckId)) {
            return fail("Heavy Swarm is studying this deck on your desk, which writes its guide book while it runs: write the book there, or pause the campaign.")
        }
        val deck = if (deckId == state.deckId) state.deck else stored(deckId)?.entry?.deck ?: return fail("The deck this guide is about is gone.")
        val main = deck.main.mapNotNull { state.index.byId(it)?.name }
        // What a write is stamped with (1.0.99): the deck and Ai's notes it was written on, for the reader to check against.
        val notesHash = ReaderGuide.hashOf(ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId)).orEmpty())
        val ctx = BookWriter.Context(
            { state.index.byName(it)?.name }, main, System.currentTimeMillis(), Ledger.fingerprint(deck, state.index::byId), notesHash,
            // What a lookup or a stepper is worked out from (TEXTBOOK.md §3.5): the Extra Deck, and what each card is.
            extra = deck.extra.mapNotNull { state.index.byId(it)?.name },
            stats = { n -> AiDocs.stats(state.index.byName(n), state.limits) },
            appVersion = com.kaiharimoto.neue.platform.Platform.version,
            reviewDeck = deck,
            sided = { out, into -> SidingJudge.judge(deck, out, into, state.index).problems },
        )
        // One path for every call (ReaderGuideTool): a chapter's numbers held to the facts, the conversation's checks and the
        // notes on the deck, then the action; a scripted model in the tests takes the same one.
        // A number of Ai's own code vouches only while its package is admitted on this device, as in the guide (`proveGuide`).
        val held by lazy {
            Evidence.forBook(Evidence.sources(said(null, agent)), ai.files.memory(MemoryKind.GUIDE, deckId, aboutName).entries) { src ->
                ai.prefs.codeProofs && AiCodeTools.admittedSource(ai.files::read, deckId, src.content)
            }
        }
        val reviewNotes = if (ToolArgs.string(i, "action") == ReaderGuideTool.REVIEW_QUEUE) {
            val notesPath = BookNotes.path(deckId)
            val saved = ai.files.read(notesPath)
            if (saved == null && ai.files.file(notesPath).isFile) return fail("Could not read the review queue. Try again.")
            BookNotes.read(saved)
        } else null
        val result = ReaderGuideTool.run(
            book, i, ctx, reviewNotes = reviewNotes,
            sources = { held.sources }, calculated = { held.calculated }, heard = { held.heard },
        )
        if (!result.ok) return fail(result.message)
        if (result.book != book) {
            // Which version of Ai's notes it was written from, so the app can say when it is out of date. One writer of the
            // book at a time (`BookLocks`): a chapter Heavy Swarm wrote while this one was being written is not lost — the
            // book is read again and the write refused, to be made again on the book as it is.
            val wrote = BookLocks.with(deckId) {
                if (ai.files.read(path) != text) false else {
                    // Editing design, the name index or voice does not refresh the notes on which the prose was written.
                    val metadataChanged = result.book.home != book.home || result.book.cardAliases != book.cardAliases ||
                        result.book.archetypes != book.archetypes || result.book.writingStyle != book.writingStyle
                    val metadataOnly = metadataChanged && result.book.copy(
                        home = book.home, cardAliases = book.cardAliases, archetypes = book.archetypes,
                        writingStyle = book.writingStyle, updatedAt = book.updatedAt,
                    ) == book
                    val saved = if (metadataOnly) result.book else result.book.copy(notesHash = notesHash)
                    val now = GuideBook.write(saved)
                    ai.files.write(path, now)
                    kept?.before = text
                    kept?.after = now
                    true
                }
            }
            if (!wrote) return fail("The guide book changed while this was being written: read it again and write the chapter again.")
            ai.bookChanged()
        }
        // The person's own marks in the reader (H.6): with the outline all of them, with a chapter that chapter's.
        val marks = when (ToolArgs.string(i, "action")) {
            "outline" -> if (ToolArgs.string(i, "for") in setOf("names", "writing_style")) "" else
                BookNotes.words(BookNotes.read(ai.files.read(BookNotes.path(deckId))), result.book)
            "read_chapter" -> BookNotes.words(BookNotes.read(ai.files.read(BookNotes.path(deckId))), result.book, ToolArgs.string(i, "id"))
            else -> ""
        }
        val summary = when (ToolArgs.string(i, "action")) {
            "write_chapter" -> "Wrote a chapter of the guide"
            "revise_prose" -> "Reworded a chapter of the guide"
            "replace_block" -> "Fixed a block of the guide"
            "add_section" -> "Added a section to the guide"
            "set_outline" -> "Planned the guide's chapters"
            "set_front" -> when {
                result.book.home != book.home -> "Updated the guide home design"
                result.book.writingStyle != book.writingStyle -> "Updated the guide’s writing style"
                result.book.cardAliases != book.cardAliases || result.book.archetypes != book.archetypes -> "Updated card aliases and archetypes"
                else -> "Set the guide's front"
            }
            "read_home" -> "Read the guide home design"
            ReaderGuideTool.REVIEW_QUEUE -> "Read the guide review queue"
            "facts" -> "Read the deck's numbers"
            "remove_chapter" -> "Removed a chapter"
            "plan_upgrade" -> "Planned the guide's upgrade"
            else -> "Read the guide"
        }
        return ok(if (marks.isBlank()) result.message else result.message + "\n\n" + marks, summary)
    }

    /**
     * The writer's side of Editor Suggestions (`SuggestionsTool`, `docs/formats/SUGGESTIONS.md`): only answers and comments are
     * written, under the deck's lock and only over the file as it was read; the person's own words are never written here
     * (`SuggestionsLawTest`). Who wrote is stamped here, by code ([signed]); nothing is notified.
     */
    private suspend fun suggestions(deckId: String, book: GuideBook, i: JsonObject): MetaAnswer {
        val path = BookSuggestions.path(deckId)
        val text = ai.files.read(path)
        if (text == null && ai.files.file(path).isFile) return fail("This deck's Editor Suggestions could not be read from the disk just now: nothing is written. Try again.")
        val doc = BookSuggestions.read(text)
        if (doc.whole) return fail("This deck's Editor Suggestions cannot be read by this version: they may have been written by a newer one. Nothing is written over them.")
        val r = SuggestionsTool.run(doc, book.withIds(), i, signed())
        if (!r.ok) return fail(r.message)
        if (r.changed) {
            val wrote = BookLocks.with(deckId) {
                if (ai.files.read(path) != text) false else {
                    ai.files.write(path, BookSuggestions.write(r.doc))
                    true
                }
            }
            if (!wrote) return fail("The person changed their suggestions while this was being written: read them again (action suggestions), then answer.")
            ai.bookChanged()
        }
        val summary = when (ToolArgs.string(i, "action")) {
            SuggestionsTool.ANSWER -> "Answered a suggestion on the guide"
            SuggestionsTool.COMMENT -> "Commented on a suggestion on the guide"
            else -> "Read the person's suggestions on the guide"
        }
        return ok(r.message, summary)
    }

    /**
     * Who is writing, by code and never from the call's input (the lead, 2026-12-08): Claude through the operator, with no
     * model (the operator's record names none); else Ai by its name now (Chessy while she is the assistant), the model the
     * provider said answered — or the one asked for, said so — and its connection's label.
     */
    private suspend fun signed(): BookSuggestions.Signed {
        val now = System.currentTimeMillis()
        if (OperatorDeckLaw.operating()) return BookSuggestions.Signed(BookSuggestions.CLAUDE, "Claude (operator)", at = now)
        val crew = currentCoroutineContext()[CrewRun]
        val connection = crew?.connection ?: ai.runConnection ?: ai.prefs.connection
        // The provider's own word is the panel's run's: a crew's task answers on a connection of its own, so its model is the asked one.
        val served = if (crew == null) ai.served?.takeIf { it.first == connection?.id }?.third.orEmpty() else ""
        val model = served.ifBlank { connection?.model.orEmpty() }
        return BookSuggestions.Signed(
            BookSuggestions.AI, ai.name,
            model = if (model.isBlank()) "" else ModelNames.label(model, connection?.provider.orEmpty()),
            connection = connection?.label?.ifBlank { null } ?: connection?.provider.orEmpty(),
            asked = served.isBlank() && model.isNotBlank(),
            at = now,
        )
    }

    private suspend fun sessionReport(i: JsonObject): MetaAnswer {
        val deckId = aboutId ?: return fail("There is no saved deck open to report on.")
        if (ai.deckIsGone(deckId)) return fail(AiState.DECK_IS_GONE)
        val s = ai.session ?: return fail("There is no session to report on.")
        fun num(key: String) = (ToolArgs.element(i, key) as? kotlinx.serialization.json.JsonPrimitive)?.content?.toDoubleOrNull()
        val report = SessionReport(
            deckId = deckId,
            deckName = aboutName,
            at = System.currentTimeMillis(),
            mode = s.mode.takeIf { it in AiSession.DECK_MODES } ?: AiSession.MODE_TUNE,
            intensity = neue.prefs.ai.tuneIntensity,
            summary = ToolArgs.string(i, "summary").orEmpty(),
            learned = ToolArgs.strings(i, "learned"),
            insights = ToolArgs.strings(i, "insights"),
            openQuestions = ToolArgs.strings(i, "open_questions"),
            understanding = SessionReport.score(num("understanding")),
            playing = SessionReport.score(num("playing")),
            mirror = SessionReport.score(num("mirror")),
            why = ToolArgs.string(i, "why").orEmpty(),
            questions = SessionQuestions.of(s.turns),
            startedAt = s.createdAt,
            // The deck as it stood (Phase G: record now), when it is the builder's: a study of another deck has no print here.
            deckPrint = if (deckId == state.deckId && state.deck.main.isNotEmpty()) Ledger.fingerprint(state.deck, state.index::byId) else null,
            // Wave 1 (2026-11): what measured it, counted by the app, beside the scores Ai gives itself.
            measured = ReportMeasures.of(
                deckId,
                runCatching { ai.exams.results(deckId) }.getOrDefault(emptyList()),
                runCatching { h.duel.readResults() }.getOrDefault(emptyList()),
                s.againstId, s.againstName,
                runCatching { h.reviews.readAll().values.toList() }.getOrDefault(emptyList()),
            ),
            against = s.againstName.orEmpty(),
        )
        ai.files.addReport(report)
        ai.lastReport = report
        val measures = if (report.measured.isEmpty()) " Nothing has measured how you play the deck yet, and the report says so beside your scores."
        else " Beside your scores it shows what measured you: " + report.measured.joinToString("; ") { "${it.what}: ${it.value}" } + "."
        return ok(
            "Filed. The person gets it as a PDF when the session ends, and the deck's guide shows the scores." + measures,
            "Filed the report: understanding ${report.understanding}, playing ${report.playing}, mirror ${report.mirror}%",
        )
    }
}

/** `reader_guide`'s actions that write the book. */
private val BOOK_WRITES = ReaderGuideTool.WRITES

/**
 * Whether the desk writes [deckId]'s book now (the X.3 review): on a phone or tablet, the desk's feed — live, or as it last
 * synced — says a campaign on this deck runs. On the desk itself its own chapters take the book's lock instead.
 */
internal suspend fun swarmWritesOnDesk(ai: AiState, deckId: String): Boolean {
    val remote = ai.phoneRemote ?: return false
    // The live feed while connected; else the sealed one sync carries, read off the tool's thread and believed only while
    // fresh (the off-path review): the desk stops rewriting it when Ai is off or the app is closed, and a campaign left
    // RUNNING in a stale feed must not hold this deck's book for ever.
    val feed = remote.feed ?: withContext(Dispatchers.IO) { runCatching { remote.synced().feed }.getOrNull() } ?: return false
    val swarm = feed.swarm ?: return false
    if (remote.feed == null && System.currentTimeMillis() - swarm.at > SWARM_FEED_FRESH_MS) return false
    return swarm.campaigns.any { it.deck == deckId && it.state == Campaign.RUNNING }
}

/** How often a note is worked out afresh before it is said that the file will not hold still. */
private const val AGAIN = 6

/** Held while a note is written ([AiMemoryTools.memory]): the panel, a study and a crew's agents each write from a thread of their own. */
private val writes = Mutex()

/** How long a synced Heavy Swarm feed is believed: ten sync rounds of the desk's (every three minutes). */
private const val SWARM_FEED_FRESH_MS = 30L * 60_000L
