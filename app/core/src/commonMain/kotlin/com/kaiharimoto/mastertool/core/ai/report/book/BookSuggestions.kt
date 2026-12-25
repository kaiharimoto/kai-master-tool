package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull

/**
 * Editor Suggestions (kai, 2026-12-08; `docs/formats/SUGGESTIONS.md`): the person, as the guide's editor, marks the guide up;
 * the writer (Ai, or Claude through Ai's tools) makes the changes it agrees with. **A suggestion is never an edit**: nothing
 * here changes the book. It is a document of its own beside it, `guides/<deck>.suggestions.json`, keyed by chapter, section
 * and block id as [BookNotes] is, synced entry by entry, backed up, and deleted, copied and forgotten with the deck
 * ([com.kaiharimoto.mastertool.core.ai.DeckLearning]). The site page and the exports never carry it.
 *
 * kai's corrections (2026-12-08, DECISIONS ~22:00–22:10Z):
 * - **Passes, saved as the person works.** A [Pass] is a named, saved set of suggestions the person opens or continues at any
 *   time, and may mark done for their own record. Nothing is sent: nothing the person writes reaches a writer, puts up a note
 *   or starts a run by itself. The writer reads a pass only when the person asks it to.
 * - **Cleared one by one, by code.** The writer's `done` is taken only when the guide's change is really there ([Change.made]):
 *   the target's content changed since the suggestion's [Suggestion.basis], the new title in place, the new order, the part
 *   gone. The suggestion then leaves the open list ([CLEARED]) and waits, folded, in its pass's record, where the person can
 *   reopen it. A declined one stays open, with its reason, until the person withdraws or reopens it.
 * - **Threads.** Every suggestion has a conversation under it ([Comment]): the person's words and the writer's comments and
 *   answers, each of the writer's signed by code ([Signed]: who, the model in words, its connection, the time), never from a
 *   model's own input.
 *
 * Who writes what (held by `SuggestionsLawTest`): a suggestion's kind, target and words, a pass, the person's comments,
 * reopening and withdrawing come only from the person's own controls in the reader ([Editor]); the writer only appends its
 * answers and comments ([Writer]), through `reader_guide`, and never edits or removes the person's words.
 */
@Serializable
data class BookSuggestions(
    val version: Int = 1,
    val passes: List<Pass> = emptyList(),
    val items: List<Suggestion> = emptyList(),
    /** What would not read as a suggestion, as it was: written back, never dropped (as [BookNotes.unread]). */
    @Transient val unread: List<JsonElement> = emptyList(),
) {
    /** A file this build could not read at all, kept whole as it was: never written over, by the person or a writer. */
    val whole: Boolean get() = unread.any { it is JsonPrimitive }

    /**
     * A pass: [name] ("Pass 1"…), made at [at], last saved at [savedAt] (every change saves; Save says so in words), marked
     * [done] by the person at [doneAt] for their own record — a mark that notifies nobody.
     */
    @Serializable
    data class Pass(val id: String, val name: String, val at: Long = 0L, val savedAt: Long = 0L, val done: Boolean = false, val doneAt: Long = 0L) {
        /** When the person last touched the pass itself: what sync keeps the newer of. */
        val touched: Long get() = maxOf(at, savedAt, doneAt)
    }

    /** Where a suggestion points: a chapter, a section of it or a block of that, by id; none for the whole book (a move of chapters). */
    @Serializable
    data class Target(val chapter: String = "", val section: String = "", val block: String = "") {
        /** The id the suggestion is about: the block's, else the section's, else the chapter's; blank for the book. */
        val id: String get() = block.ifEmpty { section }.ifEmpty { chapter }
        val level: String get() = when {
            block.isNotEmpty() -> BLOCK
            section.isNotEmpty() -> SECTION
            chapter.isNotEmpty() -> CHAPTER
            else -> BOOK
        }
    }

    /**
     * One suggestion of the person's, in [pass]: its [kind], [target] and [text] (their comment, or the change they want); for
     * a retitle the [title] they want and the one it [was]; for a change the [was] quoted snippet; for a move the [order] of ids
     * they want. [at] is when the person last changed its words. [basis] is the target as it was when it was made or reopened
     * ([Change.basis]), what `done` is checked against. [state] is [OPEN], [CLEARED] (by the writer's checked `done`,
     * [cleared]) or [WITHDRAWN], changed at [stateAt]. [thread] is the conversation, in order.
     */
    @Serializable
    data class Suggestion(
        val id: String,
        val pass: String,
        val kind: String,
        val target: Target = Target(),
        val text: String = "",
        val title: String = "",
        val was: String = "",
        val order: List<String> = emptyList(),
        val at: Long = 0L,
        val basis: String = "",
        val state: String = OPEN,
        val stateAt: Long = 0L,
        val cleared: Signed? = null,
        val thread: List<Comment> = emptyList(),
    ) {
        /** The writer's latest answer, done or declined, or none. */
        val answer: Comment? get() = thread.filter { it.kind == DONE || it.kind == DECLINED }.maxByOrNull { it.at }

        /** Open, but the writer declined it and the person has not spoken since: it waits for the person, with its reason. */
        val declined: Boolean get() {
            if (state != OPEN) return false
            val a = answer ?: return false
            return a.kind == DECLINED && thread.none { !it.writer && it.at > a.at }
        }

        /** The person's words in its thread since the writer last spoke on it: what is new to the writer. */
        fun newForWriter(): List<Comment> {
            val last = thread.filter { it.writer }.maxOfOrNull { it.at } ?: Long.MIN_VALUE
            return thread.filter { !it.writer && it.at > last && it.text.isNotBlank() }
        }

        /** The last word in its thread, the person's or the writer's: what its line shows. */
        val last: Comment? get() = thread.maxByOrNull { it.at }
    }

    /**
     * Who the writer was, stamped by code (never read from a model's input): [by] [AI] or [CLAUDE]; [name] as it was then
     * (Ai's own, or Chessy while she is the assistant; "Claude (operator)"); [model] the model in words (`ModelNames.label`);
     * [connection] its connection's label; [asked] when [model] is the one asked for rather than one the provider said answered.
     */
    @Serializable
    data class Signed(
        val by: String,
        val name: String,
        val model: String = "",
        val connection: String = "",
        val asked: Boolean = false,
        val at: Long = 0L,
    ) {
        /** "Ai · Fable 5.2 · Anthropic", with "asked for" when the provider did not say. */
        val words: String get() = listOf(name.ifBlank { null }, model.takeIf { it.isNotBlank() }?.let { if (asked) "$it (asked for)" else it }, connection.ifBlank { null })
            .filterNotNull().joinToString(" · ")
    }

    /**
     * One entry of a thread: the person's ([by] [PERSON]) or the writer's, signed. [kind] is [SAID] (a comment), [DONE] or
     * [DECLINED] (the writer's answers; [changed] names what a done change was), or [REOPENED] / [WITHDREW] (the person's).
     */
    @Serializable
    data class Comment(
        val text: String,
        val at: Long,
        val by: String = PERSON,
        val kind: String = SAID,
        val name: String = "",
        val model: String = "",
        val connection: String = "",
        val asked: Boolean = false,
        val changed: String = "",
    ) {
        val writer: Boolean get() = by != PERSON
        val signed: Signed? get() = if (writer) Signed(by, name, model, connection, asked, at) else null
    }

    fun of(id: String): Suggestion? = items.firstOrNull { it.id == id }

    fun pass(id: String): Pass? = passes.firstOrNull { it.id == id }

    /** The pass made last: the one opened when the person names none, and the one the writer reads when not told which. */
    val latest: Pass? get() = passes.maxByOrNull { it.at }

    /** A pass by its id or its name (any case), as a writer is told it; else the latest. */
    fun passNamed(name: String?): Pass? {
        val n = name?.trim().orEmpty()
        if (n.isEmpty()) return latest
        return passes.firstOrNull { it.id == n } ?: passes.firstOrNull { it.name.equals(n, ignoreCase = true) }
    }

    fun inPass(id: String): List<Suggestion> = items.filter { it.pass == id }

    /** A pass's open suggestions (declined ones among them), oldest first: "7 of 12 open". */
    fun open(pass: String): List<Suggestion> = inPass(pass).filter { it.state == OPEN }.sortedBy { it.at }

    /** A pass's cleared suggestions, its folded record. */
    fun clearedIn(pass: String): List<Suggestion> = inPass(pass).filter { it.state == CLEARED }

    /** A pass with nothing open reads as finished; nothing is notified. */
    fun finished(pass: String): Boolean = inPass(pass).isNotEmpty() && open(pass).isEmpty()

    /** The suggestions whose part is no longer in [book]: a rewrite took it out. They wait; never dropped. */
    fun orphans(book: GuideBook): List<Suggestion> {
        val ids = book.chapters.flatMap { c -> listOf(c.id) + c.sections.flatMap { s -> listOf(s.id) + s.blocks.map { it.id } } }.toSet()
        return items.filter { s -> s.target.id.isNotEmpty() && s.target.id !in ids && s.state != WITHDRAWN }
    }

    /**
     * What a suggestion's target is in the book, and whether the change it asks for is there: the code that clears a
     * suggestion, never the writer's word alone (kai, 2026-12-08: "content hash, title, order, gone").
     */
    object Change {
        /** The fingerprint of what [target] points at in [book] now, for [kind]: an order for a move, else a content hash. */
        fun basis(book: GuideBook, kind: String, target: Target): String = when (kind) {
            MOVE -> order(book, target).joinToString(",")
            else -> content(book, target)?.let { ReaderGuide.hashOf(it) } ?: GONE
        }

        /** The order of [target]'s parts now: the book's chapters, or a chapter's sections. */
        fun order(book: GuideBook, target: Target): List<String> =
            if (target.chapter.isEmpty()) book.chapters.map { it.id }
            else book.chapters.firstOrNull { it.id == target.chapter }?.sections?.map { it.id }.orEmpty()

        /** The title of a chapter or section now, or null when it is gone (or the target is a block or the book). */
        fun title(book: GuideBook, target: Target): String? {
            val c = book.chapters.firstOrNull { it.id == target.chapter } ?: return null
            if (target.block.isNotEmpty()) return null
            if (target.section.isEmpty()) return c.title
            return c.sections.firstOrNull { it.id == target.section }?.title
        }

        /** The words of what [target] is now, every field of it: null when it is gone. */
        fun content(book: GuideBook, target: Target): String? {
            if (target.chapter.isEmpty()) return book.chapters.joinToString("\n") { chapterText(it) }
            val c = book.chapters.firstOrNull { it.id == target.chapter } ?: return null
            if (target.section.isEmpty()) return chapterText(c)
            val s = c.sections.firstOrNull { it.id == target.section } ?: return null
            if (target.block.isEmpty()) return sectionText(s)
            return s.blocks.firstOrNull { it.id == target.block }?.let(::blockText)
        }

        private fun blockText(b: Block): String = GuideBook.json.encodeToString(Block.serializer(), b)
        private fun sectionText(s: GuideBook.Section): String = s.title + "\n" + s.blocks.joinToString("\n") { blockText(it) }
        private fun chapterText(c: GuideBook.Chapter): String = c.title + "\n" + c.summary + "\n" + c.sections.joinToString("\n") { sectionText(it) }

        /** Whether [target] is still in [book]. */
        fun present(book: GuideBook, target: Target): Boolean = target.id.isEmpty() || content(book, target) != null

        /**
         * Whether the change [s] asks for is in [book], or what is missing: a part gone counts for every kind; a delete needs
         * the part gone; a retitle the new title in place; a move the new order; a comment or a change the part's words or
         * fields changed since [Suggestion.basis].
         */
        fun made(book: GuideBook, s: Suggestion): String? {
            if (s.kind != MOVE && s.target.id.isNotEmpty() && !present(book, s.target)) return null
            return when (s.kind) {
                DELETE -> if (s.target.id.isEmpty() || present(book, s.target)) "it is still in the guide" else null
                RETITLE -> title(book, s.target)?.let { now -> if (now.trim().equals(s.title.trim(), ignoreCase = true)) null else "its title is still “$now”" }
                MOVE -> {
                    val now = order(book, s.target)
                    val wanted = s.order.filter { it in now }
                    if (now.filter { it in wanted } == wanted && wanted.isNotEmpty()) null else "the order is not the one asked for yet"
                }
                else -> if (basis(book, s.kind, s.target) != s.basis) null else "nothing in it has changed since the suggestion"
            }
        }

        const val GONE = "gone"
    }

    /**
     * The person's own controls in the reader, and nothing else (`SuggestionsLawTest`): a pass made, named, saved or marked
     * done; a suggestion made, its words changed or taken back while no writer has spoken on it; a comment; reopening and
     * withdrawing. Each returns the document as it is after, or the same one when the step does not apply.
     */
    object Editor {
        /** A new pass, "Pass N" unless named: the one the person now works in. */
        fun newPass(s: BookSuggestions, id: String, name: String = "", at: Long): BookSuggestions {
            if (s.pass(id) != null) return s
            val n = name.trim().take(TITLE_MAX).ifEmpty { "Pass ${s.passes.size + 1}" }
            return s.copy(passes = s.passes + Pass(id, n, at, savedAt = at))
        }

        fun rename(s: BookSuggestions, pass: String, name: String, at: Long): BookSuggestions {
            val n = name.trim().take(TITLE_MAX)
            if (n.isEmpty() || s.pass(pass) == null) return s
            return s.copy(passes = s.passes.map { if (it.id == pass) it.copy(name = n, savedAt = at) else it })
        }

        /** Save: the pass stamped saved at [at] (every change is written; this says so in words). */
        fun save(s: BookSuggestions, pass: String, at: Long): BookSuggestions =
            if (s.pass(pass) == null) s else s.copy(passes = s.passes.map { if (it.id == pass) it.copy(savedAt = at) else it })

        /** The person's own mark that a pass is done, or not: a record, never a notice. */
        fun markDone(s: BookSuggestions, pass: String, done: Boolean, at: Long): BookSuggestions =
            if (s.pass(pass) == null) s else s.copy(passes = s.passes.map { if (it.id == pass) it.copy(done = done, doneAt = at, savedAt = at) else it })

        /** A new suggestion in [pass], its basis read off [book] as it is now. Its words are the person's own. */
        fun suggest(
            s: BookSuggestions, book: GuideBook, id: String, pass: String, kind: String, target: Target, text: String = "",
            title: String = "", was: String = "", order: List<String> = emptyList(), at: Long,
        ): BookSuggestions {
            require(kind in KINDS) { "a suggestion is one of ${KINDS.joinToString()}" }
            if (s.of(id) != null || s.pass(pass) == null) return s
            val item = Suggestion(
                id, pass, kind, target, text.trim().take(TEXT_MAX), title.trim().take(TITLE_MAX), was.take(QUOTE_MAX), order, at,
                basis = Change.basis(book, kind, target), stateAt = at,
            )
            return s.copy(items = s.items + item).touch(pass, at)
        }

        /** An open suggestion's words, title or order changed by the person. */
        fun edit(s: BookSuggestions, id: String, text: String? = null, title: String? = null, order: List<String>? = null, at: Long): BookSuggestions {
            val old = s.of(id) ?: return s
            if (old.state != OPEN) return s
            val new = old.copy(
                text = text?.trim()?.take(TEXT_MAX) ?: old.text,
                title = title?.trim()?.take(TITLE_MAX) ?: old.title,
                order = order ?: old.order,
                at = at,
            )
            return s.copy(items = s.items.map { if (it.id == id) new else it }).touch(old.pass, at)
        }

        /** A suggestion taken back, only while no writer has spoken on it; after that it is withdrawn, its thread kept. */
        fun remove(s: BookSuggestions, id: String): BookSuggestions {
            val old = s.of(id) ?: return s
            if (old.thread.any { it.writer }) return s
            return s.copy(items = s.items.filterNot { it.id == id })
        }

        /** The person's words in a suggestion's thread, on any suggestion, open or cleared; the state is unchanged. */
        fun comment(s: BookSuggestions, id: String, text: String, at: Long): BookSuggestions {
            val old = s.of(id) ?: return s
            val t = text.trim().take(TEXT_MAX)
            if (t.isEmpty()) return s
            return s.copy(items = s.items.map { if (it.id == id) it.copy(thread = it.thread + Comment(t, at)) else it }).touch(old.pass, at)
        }

        /**
         * Reopened, from cleared, withdrawn or declined, with the person's words when given: open again, its basis read off
         * [book] as it is now, so the writer's next `done` needs a change made after this.
         */
        fun reopen(s: BookSuggestions, book: GuideBook, id: String, words: String = "", at: Long): BookSuggestions {
            val old = s.of(id) ?: return s
            if (old.state == OPEN && !old.declined) return s
            val entry = Comment(words.trim().take(TEXT_MAX), at, kind = REOPENED)
            val new = old.copy(state = OPEN, stateAt = at, cleared = null, basis = Change.basis(book, old.kind, old.target), thread = old.thread + entry)
            return s.copy(items = s.items.map { if (it.id == id) new else it }).touch(old.pass, at)
        }

        /** Withdrawn by the person, its reason in its thread when given; reopenable. */
        fun withdraw(s: BookSuggestions, id: String, why: String = "", at: Long): BookSuggestions {
            val old = s.of(id) ?: return s
            if (old.state == WITHDRAWN) return s
            val new = old.copy(state = WITHDRAWN, stateAt = at, thread = old.thread + Comment(why.trim().take(TEXT_MAX), at, kind = WITHDREW))
            return s.copy(items = s.items.map { if (it.id == id) new else it }).touch(old.pass, at)
        }

        private fun BookSuggestions.touch(pass: String, at: Long) = copy(passes = passes.map { if (it.id == pass) it.copy(savedAt = maxOf(it.savedAt, at)) else it })
    }

    /**
     * The writer's side, through `reader_guide` alone: it only appends — an answer, a comment — signed by code ([Signed]), and
     * never edits or removes the person's words.
     */
    object Writer {
        /**
         * The writer's answer to an open suggestion, or why it is refused: `done` only when [Change.made] finds the change in
         * [book] ("not changed yet: …"), which clears it from the open list at once; `declined` with [why] in words, which
         * leaves it open, waiting for the person.
         */
        fun answer(s: BookSuggestions, book: GuideBook, id: String, kind: String, why: String = "", changed: String = "", signed: Signed): Pair<BookSuggestions, String?> {
            val old = s.of(id) ?: return s to "no suggestion $id."
            if (old.state != OPEN) return s to "suggestion $id is ${old.state.lowercase()}, not open."
            if (kind != DONE && kind != DECLINED) return s to "an answer is $DONE or $DECLINED."
            val entry = Comment(why.trim().take(TEXT_MAX), signed.at, signed.by, kind, signed.name, signed.model, signed.connection, signed.asked, changed.trim().take(200))
            if (kind == DECLINED) {
                if (why.isBlank()) return s to "a declined suggestion needs the reason, in words."
                if (old.declined) return s to "suggestion $id is already declined and waits for the person."
                return s.copy(items = s.items.map { if (it.id == id) it.copy(thread = it.thread + entry) else it }) to null
            }
            Change.made(book, old)?.let { missing -> return s to "not changed yet: $missing. Change the guide first, then answer done." }
            val new = old.copy(state = CLEARED, stateAt = signed.at, cleared = signed, thread = old.thread + entry)
            return s.copy(items = s.items.map { if (it.id == id) new else it }) to null
        }

        /** The writer's comment on a suggestion, to ask the person something or explain a change; the state is unchanged. */
        fun comment(s: BookSuggestions, id: String, text: String, signed: Signed): Pair<BookSuggestions, String?> {
            s.of(id) ?: return s to "no suggestion $id."
            val t = text.trim().take(TEXT_MAX)
            if (t.isEmpty()) return s to "a comment needs words."
            val entry = Comment(t, signed.at, signed.by, SAID, signed.name, signed.model, signed.connection, signed.asked)
            return s.copy(items = s.items.map { if (it.id == id) it.copy(thread = it.thread + entry) else it }) to null
        }
    }

    companion object {
        const val RETITLE = "retitle"
        const val COMMENT = "comment"
        const val MOVE = "move"
        const val DELETE = "delete"
        const val CHANGE = "change"
        val KINDS = listOf(RETITLE, COMMENT, MOVE, DELETE, CHANGE)

        const val OPEN = "OPEN"
        const val CLEARED = "CLEARED"
        const val WITHDRAWN = "WITHDRAWN"

        /** A thread entry's kinds. */
        const val SAID = "said"
        const val DONE = "done"
        const val DECLINED = "declined"
        const val REOPENED = "reopened"
        const val WITHDREW = "withdrawn"

        /** Who wrote a thread entry. */
        const val PERSON = "person"
        const val AI = "ai"
        const val CLAUDE = "claude"

        const val BOOK = "book"
        const val CHAPTER = "chapter"
        const val SECTION = "section"
        const val BLOCK = "block"

        /** The longest comment kept: an editor's margin, not a chapter. */
        const val TEXT_MAX = 4_000
        const val TITLE_MAX = 200
        const val QUOTE_MAX = 1_000

        private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = false; prettyPrint = true }

        /** Where a deck's suggestions are kept, beside its book and the person's marks. */
        fun path(deckId: String): String = "guides/${AiMemory.safeId(deckId)}.suggestions.json"

        fun write(s: BookSuggestions): String {
            val items = s.items.map { JSON.encodeToJsonElement(Suggestion.serializer(), it) } + s.unread
            val passes = s.passes.sortedBy { it.at }.map { JSON.encodeToJsonElement(Pass.serializer(), it) }
            return JSON.encodeToString(JsonObject.serializer(), JsonObject(mapOf("version" to JsonPrimitive(s.version), "passes" to JsonArray(passes), "items" to JsonArray(items))))
        }

        /** Read forgivingly, a suggestion at a time; what will not read is kept apart, a file that will not read kept whole. */
        fun read(text: String?): BookSuggestions {
            if (text.isNullOrBlank()) return BookSuggestions()
            val root = runCatching { JSON.parseToJsonElement(text) }.getOrNull() as? JsonObject
                ?: return BookSuggestions(unread = listOf(JsonPrimitive(text)))
            val version = (root["version"] as? JsonPrimitive)?.intOrNull ?: 1
            fun list(key: String) = when (val e = root[key]) {
                null, is JsonNull -> emptyList()
                is JsonArray -> e.toList()
                else -> listOf(e)
            }
            val passes = list("passes").mapNotNull { e -> runCatching { JSON.decodeFromJsonElement(Pass.serializer(), e) }.getOrNull() }
            val items = ArrayList<Suggestion>()
            val unread = ArrayList<JsonElement>()
            list("items").forEach { e -> runCatching { JSON.decodeFromJsonElement(Suggestion.serializer(), e) }.onSuccess { items += it }.onFailure { unread += e } }
            return BookSuggestions(version, passes, items, unread)
        }

        /**
         * Two devices' documents merged three ways against [base], entry by entry (sync): a pass or a suggestion either side
         * made stays; one taken back on either since [base] goes. Of a suggestion both changed, the person's words go to the
         * newer [Suggestion.at], its state to the newer [Suggestion.stateAt], and its thread is every entry either side kept,
         * once each, in order. Of a pass, the newer [Pass.touched]. What one side alone changed is that side's, whatever the times (B808). Null when a side will not read: never merged into.
         */
        fun merge(base: String?, mine: String, theirs: String): String? {
            val m = read(mine).takeIf { !it.whole } ?: return null
            val t = read(theirs).takeIf { !it.whole } ?: return null
            val b = base?.let { read(it) }
            val baseById = b?.items.orEmpty().associateBy { it.id }
            val basePasses = b?.passes.orEmpty().associateBy { it.id }
            fun Suggestion.said() = copy(basis = "", state = OPEN, stateAt = 0L, cleared = null, thread = emptyList())
            fun Suggestion.stands() = Suggestion("", "", "", basis = basis, state = state, stateAt = stateAt, cleared = cleared)
            val mineById = m.items.associateBy { it.id }
            val theirsById = t.items.associateBy { it.id }
            val items = (m.items.map { it.id } + t.items.map { it.id }).distinct().mapNotNull { id ->
                val x = mineById[id]
                val y = theirsById[id]
                when {
                    x != null && y != null -> {
                        // What one side alone changed is that side's; a time decides only where both did.
                        val was = baseById[id]
                        val words = if (SyncMerges.takesTheirs(was?.said(), x.said(), y.said()) ?: (y.at > x.at)) y else x
                        val state = if (SyncMerges.takesTheirs(was?.stands(), x.stands(), y.stands()) ?: (y.stateAt > x.stateAt)) y else x
                        words.copy(
                            state = state.state, stateAt = state.stateAt, cleared = state.cleared, basis = state.basis,
                            thread = (x.thread + y.thread).distinct().sortedBy { it.at },
                        )
                    }
                    // Made on one side since the base: kept. In the base and gone from one side: taken back there.
                    x != null -> x.takeIf { id !in baseById }
                    else -> y?.takeIf { id !in baseById }
                }
            }
            val passes = (m.passes + t.passes).groupBy { it.id }.map { (id, ps) ->
                val x = m.passes.lastOrNull { it.id == id }
                val y = t.passes.lastOrNull { it.id == id }
                val stands = if (x != null && y != null) SyncMerges.takesTheirs(basePasses[id], x, y) else null
                if (stands != null) (if (stands) y!! else x!!) else ps.maxBy { it.touched }
            }.sortedBy { it.at }
            return write(BookSuggestions(maxOf(m.version, t.version), passes, items, (m.unread + t.unread).distinct()))
        }
    }
}
