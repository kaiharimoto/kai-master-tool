package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.lab.LabBook
import com.kaiharimoto.mastertool.core.ai.lab.LabSnapshot
import com.kaiharimoto.mastertool.core.ai.lab.LabTools
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryQuery
import com.kaiharimoto.mastertool.core.ai.memory.MemoryWrite
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiBanlist
import com.kaiharimoto.neue.ai.AiDeckTools
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.AiHarness
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.AiMemoryTools
import com.kaiharimoto.neue.ai.AiWebs
import com.kaiharimoto.neue.ai.MetaAnswer
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What answers a lab run's tools (`docs/harness/LAB.md` §3): never the panel's `AiHost`, whose policy reads the panel's
 * conversation, its face and its crews. Deny by default:
 *
 * - [LabTools.LAB_OWN] on the run's own copies — the book ([book], written to the run's folder by [save]), the guide's notes,
 *   the plan, the skills as the arm words them;
 * - [LabTools.PASS_THROUGH] by the app's own handlers, exactly as a shipped run is answered (they only read; `LabToolsTest`);
 *   a call naming no deck is given the trial's deck, never the one the builder shows;
 * - anything else: [LabTools.NOT_HERE].
 *
 * It holds no handle that writes outside the run's folder: the real guide, book, notes, playbook, ledger and the site are
 * only ever read, by the snapshot (`LabStoresTest`).
 */
internal class LabHost(
    private val h: NeueHolders,
    private val snap: LabSnapshot,
    private val skills: List<Skill>,
    private val partial: Boolean,
    /** Numbers the app put in the first message (`LabFacts`): they prove, as the app computed them. */
    private val appFacts: List<String>,
    /** The run's turns so far: what its tools computed, for the number checks. */
    private val turns: () -> List<ChatTurn>,
    /** Writes the run's book and notes to its own folder. */
    private val save: suspend (book: GuideBook, notes: String) -> Unit,
    startBook: GuideBook,
) : ToolRunner {
    var book: GuideBook = startBook
        private set
    var notes: String = snap.notes
        private set

    /** What each call was, for the run's record, by call id. */
    val calls = LinkedHashMap<String, RunRecord.Call>()

    private val ai get() = h.ai
    private val deckTools by lazy { AiDeckTools(h, ai, AiBanlist(h)) }
    private val webTools by lazy { AiWebs(h, ai) }
    private val harness by lazy { AiHarness(h, ai) }
    private val learn by lazy { AiLearn(h, ai) }
    private val memoryTools by lazy { AiMemoryTools(h, ai, ai.host) }

    private val ctx: BookWriter.Context
        get() = labBookContext(h, snap.main, snap.extra, System.currentTimeMillis(), snap.deckPrint, ReaderGuide.hashOf(notes))

    override suspend fun run(call: Part.ToolUse): Part.ToolResult {
        val name = call.name.removePrefix("mcp__neue__")
        val t0 = System.currentTimeMillis()
        var refused = ""
        val answer: MetaAnswer = try {
            when (name) {
                "reader_guide" -> readerGuide(call.input).also { (_, r) -> refused = r.orEmpty() }.first
                "memory_read" -> memoryRead(call.input)
                "memory" -> memory(call.input)
                "skill_view" -> skillView(ToolArgs.string(call.input, "name").orEmpty())
                "todo_write" -> todo(ToolArgs.strings(call.input, "items"))
                in LabTools.PASS_THROUGH -> passThrough(name, call.input)
                else -> null
            } ?: MetaAnswer(LabTools.NOT_HERE, "Not available", isError = true)
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            MetaAnswer("The app failed running $name: ${t.message ?: t::class.simpleName}", "Failed", isError = true)
        }
        val notHere = answer.isError && answer.content == LabTools.NOT_HERE
        calls[call.id] = RunRecord.Call(
            name, ToolArgs.string(call.input, "action").orEmpty().takeIf { name == "reader_guide" }.orEmpty(),
            error = answer.isError, notHere = notHere, refused = refused, ms = System.currentTimeMillis() - t0, chars = answer.content.length,
        )
        return Part.ToolResult(call.id, call.name, answer.content, answer.isError, answer.summary)
    }

    private suspend fun readerGuide(i: JsonObject): Pair<MetaAnswer, String?> {
        val out = LabBook.run(i, book, ctx, turns(), AiMemory.parse(notes).entries, partial, appFacts)
        if (out.result.ok && out.result.book != book) {
            book = out.result.book.copy(notesHash = ReaderGuide.hashOf(notes))
            save(book, notes)
        }
        // A partial chapter is kept and says what is left: an answer, not an error, though the record counts its refusal.
        return MetaAnswer(out.result.message, "reader_guide ${ToolArgs.string(i, "action").orEmpty()}", isError = !out.result.ok) to out.refused
    }

    private fun doc(): MemoryDoc = if (notes.isBlank()) MemoryDoc.blank(AiMemory.title(MemoryKind.GUIDE, snap.deckName)) else AiMemory.parse(notes)

    private fun memoryRead(i: JsonObject): MetaAnswer {
        if (ToolArgs.string(i, "scope") != "guide") return MetaAnswer("Only the deck's guide (scope guide) is read in this conversation.", "Not available", isError = true)
        val d = doc()
        val title = d.preamble.firstOrNull { it.startsWith("# ") }?.removePrefix("# ")?.trim() ?: AiMemory.title(MemoryKind.GUIDE, snap.deckName)
        return MetaAnswer(
            MemoryQuery.read(d, title, ToolArgs.string(i, "query"), ToolArgs.string(i, "label"), ToolArgs.int(i, "from"), ToolArgs.int(i, "count")),
            "Read guide memory",
        )
    }

    /** The guide's notes, the run's copy: add, replace, remove, a number held to what the run computed as the shipped tool holds it. */
    private suspend fun memory(i: JsonObject): MetaAnswer {
        if (ToolArgs.string(i, "scope") != "guide") return MetaAnswer("This conversation writes to the deck's guide only (scope guide).", "Not available", isError = true)
        val text = ToolArgs.string(i, "text")
        val old = ToolArgs.string(i, "old_text")
        val d = doc()
        val kind = MemoryKind.GUIDE
        val write = when (ToolArgs.string(i, "action")) {
            "add" -> AiMemory.add(d, text ?: return fail("add needs text."), kind.limit, kind.entryLimit)
            "replace" -> AiMemory.replace(d, old ?: return fail("replace needs old_text."), text ?: return fail("replace needs text."), kind.limit, kind.entryLimit)
            "remove" -> AiMemory.remove(d, old ?: text ?: return fail("remove needs old_text."))
            else -> return fail("Actions: add, replace, remove.")
        }
        if (write is MemoryWrite.Refused) return fail(write.message)
        write as MemoryWrite.Done
        if (text != null && !Numbers.isEstimate(text)) {
            val p = LabBook.proofs(book, ctx, turns(), d.entries, appFacts)
            val missing = Numbers.unsourced(text, p.sources, p.calculated)
            if (missing.isNotEmpty()) return fail("Not written: a number nothing computed — ${missing.joinToString { "“${it.written}”" }}. Compute it first, or mark it “(estimate)”.")
        }
        notes = write.doc.render()
        save(book, notes)
        return MetaAnswer(write.message, "Remembered in the guide")
    }

    private fun skillView(name: String): MetaAnswer {
        val skill = skills.firstOrNull { it.name == Skills.slug(name) } ?: return fail("No skill $name. Skills: ${skills.joinToString { it.name }}.")
        return MetaAnswer(skill.body, "Read the skill ${skill.name}")
    }

    /** The plan, the run's own: never the panel's (`AiHarness` sets the panel's todos). */
    private fun todo(items: List<String>): MetaAnswer {
        val plan = items.map { it.trim() }.filter { it.isNotEmpty() }.take(RunProfile.PARTS_MAX + 20)
        val done = plan.count { it.startsWith("[x]", ignoreCase = true) }
        return MetaAnswer("Plan shown: $done of ${plan.size} done.", "Plan: $done of ${plan.size} done")
    }

    /** A read of the app, by the handler that answers it in a shipped run; a deck left unnamed is the trial's. */
    private suspend fun passThrough(name: String, input: JsonObject): MetaAnswer? {
        val i = if (name in DECK_READS && ToolArgs.string(input, "deck_id").isNullOrBlank()) JsonObject(input + ("deck_id" to JsonPrimitive(snap.deckId))) else input
        return when (name) {
            "get_deck", "search_cards", "card_info" -> deckTools.run(name, i)
            "list_webs", "get_web", "get_siding" -> webTools.run(name, i)
            "calculate", "hand_odds" -> harness.run(name, i)
            "resolve_cards" -> memoryTools.run(name, i)
            "playbook_search", "playbook_read" -> learn.run(name, i, snap.deckId, { Evidence.sources(turns()) }, sourced = true)
            else -> null
        }
    }

    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    companion object {
        /** Reads that default to the builder's open deck: in a lab run they read the trial's. */
        val DECK_READS = setOf("get_deck", "hand_odds", "get_siding")
    }
}

/**
 * A chapter's context as the shipped handler builds it (`AiMemoryTools.readerGuide`): the deck by name, its Extra Deck and
 * what each card is (what a lookup or a stepper is worked out from), the app's version. A lab run, kai's Keep and the
 * measures all judge a chapter with it, so the lab's `reader_guide` is the one a shipped run meets.
 */
internal fun labBookContext(h: NeueHolders, main: List<String>, extra: List<String>, now: Long, print: String, notesHash: String = ""): BookWriter.Context =
    BookWriter.Context(
        { n -> h.builder.index.byName(n)?.name }, main, now, print, notesHash,
        extra = extra,
        stats = { n -> AiDocs.stats(h.builder.index.byName(n), h.builder.limits) },
        appVersion = Platform.version,
    )
