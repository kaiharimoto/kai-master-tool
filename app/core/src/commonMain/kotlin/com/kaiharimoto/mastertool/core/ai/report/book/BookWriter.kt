package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.SidingJudge
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/**
 * How Ai writes a book (1.0.67, the `reader_guide` tool): the outline first, then a chapter at a
 * time, each checked before it is kept — a card that is not a card, a step with no card, a block of
 * the wrong shape is refused with what to fix. Pure: the app stores what comes back.
 */
object BookWriter {
    /** What a write did: the book as it is now (unchanged when refused) and the words Ai reads back. */
    data class Result(val book: GuideBook, val message: String, val ok: Boolean = true)

    /**
     * [known] gives a card's printed name for a name as written, or null when there is no such card;
     * [deck] is the open deck's main deck, a name a copy, for the facts. [deckPrint] is that deck's fingerprint
     * (`Ledger.fingerprint`) and [notesHash] Ai's notes' (`ReaderGuide.hashOf`), stamped on what is written (1.0.99):
     * what the reader checks the book against to say a chapter was written on an older deck ([BookFreshness]).
     */
    class Context(
        val known: (String) -> String?,
        val deck: List<String>?,
        val now: Long,
        val deckPrint: String = "",
        val notesHash: String = "",
        /** The deck's Extra Deck by name, every copy, and what each card is: what a lookup or a stepper is worked out from. */
        val extra: List<String>? = null,
        val stats: (String) -> CardStats? = { null },
        /** The app's own version (`Platform.version`): a build before [keepsUnknownBlocks] is never let write a new kind. */
        val appVersion: String = "",
        /** All three ordered zones, for versioning the private review queue only. */
        val reviewDeck: com.kaiharimoto.mastertool.core.model.Deck? = null,
        /** What is wrong with a siding plan on the guide's deck, out then in (`SidingJudge`, B1391); null where no deck is at hand to judge by. */
        val sided: ((List<String>, List<String>) -> List<String>)? = null,
    )

    /** The book's plan for Ai; with [ctx], each chapter written on an older deck says so, to be written again. */
    fun outline(book: GuideBook, ctx: Context? = null): String = buildString {
        val older = ctx?.let { BookFreshness.of(book, it.deckPrint, it.notesHash).olderDeck.toSet() }.orEmpty()
        appendLine("# ${book.title}" + if (book.subtitle.isNotBlank()) " — ${book.subtitle}" else "")
        if (book.bigIdea.isNotBlank()) appendLine("Big idea: ${book.bigIdea}")
        appendLine(GuidePages.tagline(book))
        val styleAt = length
        if (book.readerTheme.isNotBlank()) appendLine("Reader theme — ${book.readerTheme}")
        appendLine(GuidePages.home(book))
        appendLine(GuidePages.names(book))
        appendLine("Roles: " + if (book.roles.isEmpty()) "none yet (set_front)" else book.roles.joinToString("; ") { r -> "${r.name} ${r.cards.sumOf { it.copies }}" })
        if (book.chapters.isEmpty()) appendLine("No chapters yet: set_outline first.")
        book.chapters.forEachIndexed { i, c ->
            if (c.part.isNotBlank() && c.part != book.chapters.getOrNull(i - 1)?.part) appendLine("Part — ${c.part}")
            appendLine(
                "${i + 1}. [${c.id}] ${c.title} — " + (if (c.written) "${c.sections.size} sections, ${c.sections.sumOf { it.blocks.size }} blocks" else "planned") +
                    if (c.id in older) " — written on an older deck: check it and write it again" else "",
            )
            c.sections.forEach { s -> appendLine("   - [${s.id}] ${s.title} (${s.blocks.joinToString(", ") { kind(it) }})") }
        }
        // What the textbook still lacks (TEXTBOOK.md §7): listed, never refused.
        gaps(book, ctx).takeIf { it.isNotEmpty() }?.let { g ->
            appendLine()
            appendLine("Still to do for a textbook:")
            g.forEach { appendLine("- $it") }
        }
        insert(styleAt, BookStyle.toolPreference(book, GuidePages.PAGE - length - 1) + "\n")
    }.trim()

    /**
     * What a textbook of [book] still lacks: main-deck cards no "choice" explains, written chapters with no "abstract" or no
     * "objectives", terms the glossary defines that no chapter's words use. Said once the book has begun to be a textbook
     * (a claim, a choice or an abstract in it), so a guide of the older kind is not told what it never meant to be.
     */
    fun gaps(book: GuideBook, ctx: Context?): List<String> {
        val blocks = book.chapters.flatMap { it.sections }.flatMap { it.blocks }
        if (blocks.none { it is Block.Claim || it is Block.Choice || it is Block.Abstract }) return emptyList()
        return buildList {
            ctx?.deck?.let { deck ->
                val explained = blocks.filterIsInstance<Block.Choice>().map { (ctx.known(it.card) ?: it.card).lowercase() }.toSet()
                val missing = deck.distinct().filter { it.lowercase() !in explained }
                if (missing.isNotEmpty()) add("cards no \"choice\" explains yet: ${missing.joinToString()}.")
            }
            val written = book.chapters.filter { it.written && !GuideBook.isView(it) }
            written.filter { c -> c.sections.firstOrNull()?.blocks?.firstOrNull() !is Block.Abstract }.takeIf { it.isNotEmpty() }
                ?.let { add("chapters with no \"abstract\" first: ${it.joinToString { c -> c.title }}.") }
            written.filter { c -> c.sections.flatMap { it.blocks }.none { it is Block.Objectives } }.takeIf { it.isNotEmpty() }
                ?.let { add("chapters with no \"objectives\": ${it.joinToString { c -> c.title }}.") }
        }
    }

    /** The most chapters one outline sets: many times a long guide's. */
    private const val MOST_CHAPTERS = 500

    /** The chapter with [id], else the one titled [title]: by its id first, since its title may be the new one, and another's (B893). */
    internal fun chapterAt(book: GuideBook, id: String, title: String): GuideBook.Chapter? =
        book.chapters.firstOrNull { id.isNotBlank() && it.id == id } ?: book.chapters.firstOrNull { title.isNotBlank() && sameTitle(it.title, title) }

    private fun sameTitle(a: String, b: String) = a.trim().equals(b.trim(), ignoreCase = true)

    /**
     * What stops a new [title] on the chapter [of]: chapters are found by their titles and ids too, so none takes another's.
     * The title it has already is let stand: a guide may have two of one title from before.
     */
    private fun titleTaken(book: GuideBook, title: String, of: GuideBook.Chapter?): List<String> {
        if (of != null && sameTitle(of.title, title)) return emptyList()
        return book.chapters.filter { it !== of }.mapNotNull {
            when {
                sameTitle(it.title, title) -> "another chapter is titled \"${it.title}\"."
                sameTitle(it.id, title) -> "\"${title.trim()}\" is the id of another chapter, \"${it.title}\"."
                else -> null
            }
        }
    }

    /** The order of the chapters and the ones still to write. Written chapters keep their sections; none is dropped here. */
    fun setOutline(book: GuideBook, chapters: List<JsonObject>): Result {
        if (chapters.isEmpty()) return Result(book, "set_outline needs chapters: each a title, and a summary of what it will hold.", false)
        if (chapters.size > MOST_CHAPTERS) return Result(book, "That is too many chapters for a guide: at most $MOST_CHAPTERS.", false)
        val used = mutableListOf<GuideBook.Chapter>()
        val placed = chapters.mapNotNull { o ->
            val title = o["title"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
            val id = o["id"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val had = chapterAt(book, id, title)
            had?.let(used::add)
            val chapter = had ?: GuideBook.Chapter(id = id, title = title)
            chapter.copy(
                title = title,
                summary = o["summary"]?.jsonPrimitive?.contentOrNull.orEmpty().ifBlank { chapter.summary },
                part = o["part"]?.jsonPrimitive?.contentOrNull?.trim() ?: chapter.part,
            )
        }
        // By the chapters they are: one given another's title does not stand for the other (B893).
        val kept = book.chapters.filter { c -> c.written && used.none { it === c } }
        val next = book.copy(chapters = placed + kept).withIds()
        val note = if (kept.isNotEmpty()) " Written chapters not in the outline were kept at the end: ${kept.joinToString { it.title }} (remove_chapter to drop one)." else ""
        return Result(next, "Outline set: ${next.chapters.size} chapters, ${next.chapters.count { it.written }} written.$note\n\n${outline(next)}")
    }

    /** The front of the book: its title, the line under it, the big idea, the deck by role. */
    fun setFront(book: GuideBook, input: JsonObject, ctx: Context): Result {
        fun str(key: String) = input[key]?.jsonPrimitive?.contentOrNull
        val home = when {
            ToolArgs.bool(input, "reset_home") == true -> {
                if ("home" in input) return Result(book, "Use home or reset_home in one edit.", false)
                GuideHome()
            }
            "home" in input -> {
                val patch = ToolArgs.obj(input, "home") ?: return Result(book, "home needs a design object.", false)
                val next = GuideHome.patch(book.home, patch)
                    ?: return Result(book, "Check the field names and types in home. Use read_home for the current design.", false)
                next.problem()?.let { return Result(book, it, false) }
                next
            }
            else -> book.home
        }
        val tagline = input["key_tagline"]?.let { raw ->
            if (raw !is JsonObject || "template" !in raw) {
                return Result(book, "key_tagline needs an object with a template.", false)
            }
            val read = runCatching { GuideBook.json.decodeFromJsonElement(KeyTagline.serializer(), raw) }.getOrElse {
                return Result(book, "key_tagline did not read. Supply template and optional text and value as strings.", false)
            }
            read.problem()?.let { return Result(book, it, false) }
            read
        } ?: book.keyTagline
        val readerTheme = input["reader_theme"]?.let { raw ->
            if (raw !is JsonPrimitive || !raw.isString || raw.content !in setOf("", "light", "dark"))
                return Result(book, "Use light, dark or an empty string for reader_theme.", false)
            raw.content
        } ?: book.readerTheme
        val writingStyle = input["writing_style"]?.let { raw ->
            if (raw !is JsonPrimitive || !raw.isString)
                return Result(book, "writing_style needs text. An empty string clears it.", false)
            raw.content.trim()
        } ?: book.writingStyle
        val roles = (input["roles"] as? kotlinx.serialization.json.JsonArray)?.let { arr ->
            runCatching { arr.map { GuideBook.json.decodeFromJsonElement(ReaderGuide.Role.serializer(), it) } }.getOrElse {
                return Result(book, "roles did not read: each is {\"name\": \"Starters\", \"cards\": [{\"card\": \"…\", \"copies\": 3, \"note\": \"…\"}]}. ${it.message}", false)
            }
        }
        val unknown = roles.orEmpty().flatMap { r -> r.cards.map { it.card } }.filter { ctx.known(it) == null }
        if (unknown.isNotEmpty()) return Result(book, "Not cards: ${unknown.joinToString()}. Use names as printed (resolve_cards finds them).", false)
        val names = try {
            patchNames(book, input, ctx)
        } catch (e: IllegalArgumentException) {
            return Result(book, e.message ?: "Check card_aliases and archetypes.", false)
        }
        val next = book.copy(
            title = str("title")?.takeIf { it.isNotBlank() } ?: book.title,
            subtitle = str("subtitle") ?: book.subtitle,
            bigIdea = str("big_idea") ?: book.bigIdea,
            keyTagline = tagline,
            writingStyle = writingStyle,
            readerTheme = readerTheme,
            home = home,
            cardAliases = names.cardAliases,
            archetypes = names.archetypes,
            roles = roles?.map { r -> r.copy(cards = r.cards.map { c -> c.copy(card = ctx.known(c.card) ?: c.card) }) } ?: book.roles,
            updatedAt = ctx.now,
            // The roles are what the deck is read through: they were set on this deck.
            deckPrint = if (roles != null) ctx.deckPrint else book.deckPrint,
        )
        if ("writing_style" in input && next.copy(updatedAt = book.updatedAt) == book)
            return Result(book, "Writing style unchanged.")
        return Result(next, "Front set." + mismatch(next, ctx))
    }

    /** Edit just the supplied keys. Resolve against the final maps so a name and its aliases can change together. */
    private fun patchNames(book: GuideBook, input: JsonObject, ctx: Context): GuideBook {
        if ("card_aliases" !in input && "archetypes" !in input) return book
        fun printed(name: String) = ctx.known(name)?.takeIf { guideNameKey(it) == guideNameKey(name) }
        fun patch(field: String, saved: Map<String, String>): Map<String, String> {
            val changes = input[field] ?: return saved
            require(changes is JsonObject) { "$field needs an object. Use null for an entry to remove it." }
            val keys = saved.keys.associateBy(::guideNameKey)
            val seen = mutableSetOf<String>()
            val next = saved.toMutableMap()
            for ((raw, value) in changes) {
                val name = raw.trim()
                val key = guideNameKey(name)
                require(name.any { it.isLetterOrDigit() } && name.none { it.isISOControl() } && "[[" !in name && "]]" !in name) {
                    "Each name in $field must be plain text on one line."
                }
                require(!key.startsWith('#') && !key.startsWith('^')) { "The prefixes # and ^ are reserved for guide references." }
                require(seen.add(key)) { "Give $name only once in $field. Capitalization and apostrophe style are ignored." }
                keys[key]?.let { next.remove(it) }
                if (value == JsonNull) continue
                require(value is JsonPrimitive && value.isString && value.content.isNotBlank()) { "Use a string for $name in $field or null to remove it." }
                // A printed name may register itself when it only occurs in plain prose. Never redirect it.
                require(printed(name) == null || (field == "card_aliases" && key == guideNameKey(value.content))) {
                    "$name already names a card. Choose a distinct name in $field."
                }
                next[name] = value.content.trim()
            }
            return next
        }
        val archetypes = patch("archetypes", book.archetypes)
        val canonical = archetypes.keys.associateBy(::guideNameKey)
        val previous = book.archetypes.keys.mapTo(mutableSetOf(), ::guideNameKey)
        val aliases = patch("card_aliases", book.cardAliases).mapValues { (name, target) ->
            require(guideNameKey(name) !in canonical) { "$name already names an archetype. Choose a distinct short form." }
            val key = guideNameKey(target)
            // An older card can be absent from this device's catalog. Preserve existing links through unrelated edits.
            canonical[key] ?: when {
                key !in previous && book.cardAliases[name] == target -> target
                else -> requireNotNull(printed(target)) { "For $name, use a printed card name or a registered archetype instead of $target." }
            }
        }
        return book.copy(cardAliases = aliases, archetypes = archetypes)
    }

    /** One chapter written: replaces the chapter of the same id or title, or fills the planned one. */
    fun writeChapter(book: GuideBook, chapter: JsonElement?, ctx: Context): Result {
        val obj = chapter as? JsonObject ?: return Result(book, "write_chapter needs chapter: {\"title\", \"summary\", \"sections\": [{\"title\", \"blocks\": [...]}]}.", false)
        val read = runCatching { GuideBook.json.decodeFromJsonElement(GuideBook.Chapter.serializer(), obj) }.getOrElse {
            return Result(book, "The chapter did not read: ${it.message?.take(400)}. Each block needs \"type\": one of ${TYPES.joinToString()}.", false)
        }.let { it.copy(title = it.title.trim()) }
        // What the chapter it replaces already said twice passes again (IMPROVEMENTS #73).
        val had = chapterAt(book, read.id, read.title)
        val problems = versionGuard(read, ctx) + check(read, ctx) + titleTaken(book, read.title, had) + repeated(read, had).map { "said twice in the chapter: \"${it.take(80)}\". Say it once." } +
            dangling(book, read).map { "$it names nothing. Use a chapter or section ID, or the ref of a caption, formula or note." }
        if (problems.isNotEmpty()) return Result(book, "Not kept — fix these and write it again:\n" + problems.joinToString("\n") { "- $it" }, false)
        // Written on this deck, from these notes: the app's stamp, whatever the chapter Ai sent says.
        val c = canonical(read, ctx).copy(
            deckPrint = ctx.deckPrint, notesHash = ctx.notesHash,
            part = if ("part" in obj) read.part.trim() else had?.part.orEmpty(),
        )
        val at = book.chapters.indexOfFirst { it === had }
        val chapters = if (at >= 0) book.chapters.toMutableList().also { it[at] = c.copy(id = it[at].id) } else book.chapters + c
        val next = book.copy(chapters = chapters, updatedAt = ctx.now).withIds()
        val written = if (at >= 0) next.chapters[at] else next.chapters.last()
        val left = next.chapters.filter { !it.written }.map { it.title }
        return Result(
            next,
            "Kept \"${written.title}\": ${written.sections.size} sections, ${written.sections.sumOf { it.blocks.size }} blocks." +
                (if (left.isNotEmpty()) " Still to write: ${left.joinToString()}." else " Every chapter in the outline is written.") + mismatch(next, ctx),
        )
    }

    /**
     * The prose pass (DECISIONS 2026-12-08, [BookProse]): a written chapter again with its words rewritten for how they read.
     * Kept only when every block, id, number, card, reference, quote and non-prose field is as it was; its stamps stay the
     * chapter's, since its facts did not change.
     */
    fun reviseProse(book: GuideBook, chapter: JsonElement?, ctx: Context): Result {
        val obj = chapter as? JsonObject ?: return Result(book, "revise_prose needs chapter: the whole chapter as read_chapter gave it, its words rewritten.", false)
        val read = runCatching { GuideBook.json.decodeFromJsonElement(GuideBook.Chapter.serializer(), obj) }.getOrElse {
            return Result(book, "The chapter did not read: ${it.message?.take(400)}.", false)
        }.let { it.copy(title = it.title.trim()) }
        val was = chapterAt(book, read.id, read.title)?.takeIf { it.written }
            ?: return Result(book, "revise_prose rewrites the words of a chapter already written: write_chapter first, then read_chapter, then this.", false)
        val at = book.chapters.indexOfFirst { it === was }
        val problems = BookProse.check(was, read) + titleTaken(book, read.title, was) + repeated(read, was).map { "said twice in the chapter: \"${it.take(80)}\". Say it once." }
        if (problems.isNotEmpty()) return Result(book, "Not kept — the pass may change words only:\n" + problems.joinToString("\n") { "- $it" }, false)
        val kept = BookProse.kept(was, read)
        val changed = (if (was.title != kept.title) 1 else 0) + was.sections.zip(kept.sections).sumOf { (a, b) -> a.blocks.zip(b.blocks).count { (x, y) -> x != y } + if (a.title != b.title) 1 else 0 }
        val next = book.copy(chapters = book.chapters.toMutableList().also { it[at] = kept }, updatedAt = ctx.now)
        // Reported, never a gate (DECISIONS 2026-12-08): how the words measure before and after, with the style's version.
        val style = BookStyle.report(BookProse.paragraphs(was), BookProse.paragraphs(kept))
        return Result(next, "Kept the rewritten words of \"${kept.title}\": $changed of its blocks and titles reworded, every number, card, reference and quote as before.\n$style")
    }

    /**
     * A page of the chapter (`GuidePages`, REDTEAM S3): whole blocks from [from], never cut; the last page gives `base`, the
     * stamp a whole rewrite of it names. With [forProse] (the prose pass's read), the last page is followed by what to do
     * and the style it writes to — Ai's one style ([BookStyle.full]), never a second text.
     */
    fun readChapter(book: GuideBook, id: String, from: Int = 0, forProse: Boolean = false): Result {
        val c = GuidePages.find(book, id) ?: return Result(book, "No chapter $id. ${outline(book)}", false)
        if (!forProse) return Result(book, GuidePages.json(c, from).text)
        val rewrite = "\n\nRewrite its words for how they read, then revise_prose with the whole chapter (every page's sections, " +
            "joined) and this base: every block, id, number, card, reference and quote as it is here.\n\n"
        val brief = rewrite + BookStyle.proseHeader()
        val page = GuidePages.json(c, from, reserve = brief.length + BookStyle.READ_STYLE.length)
        if (page.next != null) return Result(book, page.text)
        val voice = BookStyle.toolPreference(book, GuidePages.PAGE - page.text.length - brief.length)
        return Result(book, page.text + brief + voice)
    }

    /**
     * Why writing [chapter] over the stored one needs reading first, or null (REDTEAM S3, IMPROVEMENTS #17): a written
     * chapter is replaced whole only by a writer that read it to its end — the stamp its last page gave, as [base] — so a
     * rewrite is never made from a read that stopped short, nor over a chapter that changed since.
     */
    fun baseRefusal(book: GuideBook, chapter: JsonElement?, base: String?): String? {
        val o = chapter as? JsonObject ?: return null
        val id = o["id"]?.jsonPrimitive?.contentOrNull.orEmpty()
        val title = o["title"]?.jsonPrimitive?.contentOrNull.orEmpty()
        val had = chapterAt(book, id, title)
            ?.takeIf { it.written } ?: return null
        val now = GuidePages.stamp(had)
        return when {
            base.isNullOrBlank() -> "Not kept: \"${had.title}\" is written, and a whole rewrite names the base its read's last page gave. " +
                "read_chapter ${had.id} to its end (from=next_from until a page gives base), then write it again with base — " +
                "or fix one block with replace_block."
            base.trim() != now -> "Not kept: \"${had.title}\" changed since that read (its base is no longer $base). Read it again to its end, then write."
            else -> null
        }
    }

    /** One block of a chapter replaced (REDTEAM S3): checked as a chapter write is, every other block as it was. */
    fun replaceBlock(book: GuideBook, chapterId: String, blockId: String, with: JsonElement?, ctx: Context): Result {
        val c = GuidePages.find(book, chapterId) ?: return Result(book, "No chapter $chapterId.", false)
        val block = runCatching { GuideBook.json.decodeFromJsonElement(Block.serializer(), with as? JsonObject ?: error("with must be a block object")) }.getOrElse {
            return Result(book, "The block did not read: ${it.message?.take(300)}. It needs \"type\": one of ${TYPES.joinToString()}.", false)
        }
        val (next, words) = GuidePages.replaceBlock(c, blockId, block)
        next ?: return Result(book, words, false)
        // A block of the textbook's kinds is refused on a build that would drop it, as a whole chapter is (versionGuard).
        val problems = versionGuard(next, ctx) + check(next, ctx, held = c)
        if (problems.isNotEmpty()) return Result(book, "Not kept — fix these and replace it again:\n" + problems.joinToString("\n") { "- $it" }, false)
        val kept = canonical(next, ctx).copy(id = c.id, deckPrint = ctx.deckPrint, notesHash = ctx.notesHash)
        return Result(book.copy(chapters = book.chapters.map { if (it === c) kept else it }, updatedAt = ctx.now).withIds(), words + mismatch(book, ctx))
    }

    /**
     * Why adding a section to the chapter [id] needs reading first, or null (IMPROVEMENTS #73): the chapter's stamp, the base
     * its read's last page gave, and nothing more — no block of it is sent back. A section is added by a writer who read what
     * the chapter says, over the chapter as it was read.
     */
    fun addBaseRefusal(book: GuideBook, id: String, base: String?): String? {
        val c = GuidePages.find(book, id)?.takeIf { it.written } ?: return null
        val now = GuidePages.stamp(c)
        return when {
            base.isNullOrBlank() -> "Not kept: a section is added to \"${c.title}\" with the base its read's last page gave. " +
                "read_chapter ${c.id} to its end (from=next_from until a page gives base), then add_section with that base."
            base.trim() != now -> "Not kept: \"${c.title}\" changed since that read (its base is no longer $base). Read it again to its end, then add the section."
            else -> null
        }
    }

    /**
     * A section added to a written chapter (IMPROVEMENTS #73): after the section [after] names (its id or title; none, at the
     * end), every other section and block as it was. Checked as a chapter write is, on the chapter it makes — a problem the
     * chapter already had, a reference that already named nothing or a sentence it already said twice passes again, as its
     * numbers do (#23); what the new section gets wrong, or says that the chapter already says, is refused.
     */
    fun addSection(book: GuideBook, chapterId: String, after: String?, section: JsonElement?, ctx: Context): Result {
        val c = GuidePages.find(book, chapterId) ?: return Result(book, "No chapter $chapterId. ${outline(book)}", false)
        if (!c.written) return Result(book, "\"${c.title}\" is not written yet: write_chapter writes it whole.", false)
        val obj = section as? JsonObject ?: return Result(book, "add_section needs section: {\"title\", \"blocks\": [...]}.", false)
        val read = runCatching { GuideBook.json.decodeFromJsonElement(GuideBook.Section.serializer(), obj) }.getOrElse {
            return Result(book, "The section did not read: ${it.message?.take(400)}. It needs a \"title\" and \"blocks\", each with \"type\": one of ${TYPES.joinToString()}.", false)
        }
        fun sections() = c.sections.joinToString { "[${it.id}] ${it.title}" }
        if (read.title.isBlank()) return Result(book, "A section needs its title.", false)
        if (c.sections.any { it.title.equals(read.title, ignoreCase = true) }) {
            return Result(book, "\"${c.title}\" already has a section \"${read.title}\": give this one its own title, or replace_block that one's blocks.", false)
        }
        val at = if (after.isNullOrBlank()) c.sections.size else {
            val i = c.sections.indexOfFirst { it.id == after.trim() || it.title.equals(after.trim(), ignoreCase = true) }
            if (i < 0) return Result(book, "No section $after in \"${c.title}\": its sections are ${sections()}.", false)
            i + 1
        }
        // Ids of its own, never one the book has: an id Ai sent could name another section or block, and the person's marks
        // and replace_block find blocks by id.
        val ids = book.chapters.flatMap { ch -> ch.sections.flatMap { s -> listOf(s.id) + s.blocks.map { it.id } } }.toSet()
        val stem = "${c.id}/${GuideBook.slug(read.title).ifBlank { "s${c.sections.size + 1}" }}"
        val sid = generateSequence(1) { it + 1 }.map { if (it == 1) stem else "$stem-$it" }
            .first { id -> id !in ids && ids.none { it.startsWith("$id/") } }
        val fresh = read.copy(id = sid, blocks = read.blocks.map { it.withId("") })
        val next = c.copy(sections = c.sections.toMutableList().also { it.add(at, fresh) })
        val hadProblems = check(c, ctx, held = c).toSet()
        val hadDangling = dangling(book, c).toSet()
        val problems = versionGuard(next, ctx) + check(next, ctx, held = c).filter { it !in hadProblems } +
            repeated(next, c).map { "said twice in the chapter: \"${it.take(80)}\". Say it once." } +
            dangling(book, next).filter { it !in hadDangling }.map { "$it names nothing. Use a chapter or section ID, or the ref of a caption, formula or note." }
        if (problems.isNotEmpty()) return Result(book, "Not kept — fix these and add it again:\n" + problems.joinToString("\n") { "- $it" }, false)
        val kept = canonical(next, ctx).copy(id = c.id, deckPrint = ctx.deckPrint, notesHash = ctx.notesHash)
        val book2 = book.copy(chapters = book.chapters.map { if (it === c) kept else it }, updatedAt = ctx.now).withIds()
        val added = book2.chapters.first { it.id == c.id }.sections[at]
        val place = c.sections.getOrNull(at - 1)?.let { "after \"${it.title}\"" } ?: "first"
        return Result(
            book2,
            "Added \"${added.title}\" [${added.id}] to \"${c.title}\", $place: ${added.blocks.size} blocks. The chapter now has ${c.sections.size + 1} sections, " +
                "every other block as it was." + mismatch(book2, ctx),
        )
    }

    fun removeChapter(book: GuideBook, id: String): Result {
        val c = chapterAt(book, id, id) ?: return Result(book, "No chapter $id.", false)
        return Result(book.copy(chapters = book.chapters.filter { it !== c }), "Removed \"${c.title}\".")
    }

    /** The numbers to quote, worked out: never write odds you have not read here. */
    fun facts(book: GuideBook, ctx: Context): String {
        val f = GuideFacts.of(book.roles, ctx.deck)
        if (f.deckSize == 0) return "No deck to count: set_front with roles first (the deck by job, every card with its copies)."
        return buildString {
            appendLine("Deck: ${f.deckSize} cards. " + f.roles.joinToString("; ") { "${it.name} ${it.count}" })
            appendLine("At least one ${f.roles.first().name.lowercase()} card: ${GuideFacts.percent(f.startFirst)} going first (5 cards), ${GuideFacts.percent(f.startSecond)} going second (6).")
            appendLine("No ${f.roles.first().name.lowercase()} card at all: ${GuideFacts.percent(f.brick)} of five-card hands.")
            f.roles.forEach { r -> appendLine("At least one of the ${r.count} ${r.name.lowercase()} in five: ${GuideFacts.percent(GuideFacts.odds(r.count, f.deckSize, 5))}.") }
            // The textbook's numbers (TEXTBOOK.md §5), each role's: what a chapter on the mathematics quotes.
            appendLine()
            appendLine("By role, five cards (going first) and six (going second):")
            f.roles.forEach { r ->
                val n = r.count
                fun p(k: Int, hand: Int) = GuideFacts.percent(GuideFacts.atLeast(k, n, f.deckSize, hand).p)
                val dist = GuideFacts.distribution(n, f.deckSize, 5).mapIndexed { k, c -> "$k: ${GuideFacts.percent(c.p)}" }.joinToString(", ")
                val sens = GuideFacts.sensitivity(n, f.deckSize, 5).joinToString(", ") { (k, c) -> "$k copies ${GuideFacts.percent(c.p)}" }
                appendLine("- ${r.name} ($n): at least one ${p(1, 5)} / ${p(1, 6)}; at least two ${p(2, 5)} / ${p(2, 6)}; none ${GuideFacts.percent(GuideFacts.none(n, f.deckSize, 5).p)}; exactly, in five: $dist; one fewer or more: $sens.")
            }
            if (f.roles.size >= 2) {
                val a = f.roles[0]
                f.roles.drop(1).forEach { b ->
                    appendLine("At least one of ${a.name.lowercase()} and one of ${b.name.lowercase()}: ${GuideFacts.percent(GuideFacts.both(a.count, b.count, f.deckSize, 5).p)} in five, ${GuideFacts.percent(GuideFacts.both(a.count, b.count, f.deckSize, 6).p)} in six.")
                }
            }
            appendLine("A card or role not listed: chart and worked blocks with \"compute\" draw its numbers from the deck; never type them.")
            append(mismatch(book, ctx).trim())
        }.trim()
    }

    private val TYPES = listOf(
        "text", "lesson", "odds", "cells", "engine", "line", "lanes", "board", "ledger", "hands", "checklist", "table", "cards", "callout",
        "chart", "formula", "worked", "matrix", "lookup", "stepper", "claim", "choice", "abstract", "objectives", "term", "caption", "note",
        "visual",
    )

    private fun kind(b: Block) = when (b) {
        is Block.Text -> "text"
        is Block.Lesson -> "lesson"
        is Block.Odds -> "odds"
        is Block.Cells -> "cells"
        is Block.Engine -> "engine"
        is Block.Line -> "line"
        is Block.Lanes -> "lanes"
        is Block.Board -> "board"
        is Block.Ledger -> "ledger"
        is Block.Hands -> "hands"
        is Block.Checklist -> "checklist"
        is Block.Table -> "table"
        is Block.CardNotes -> "cards"
        is Block.Callout -> "callout"
        is Block.Chart -> "chart"
        is Block.Formula -> "formula"
        is Block.Worked -> "worked"
        is Block.Matrix -> "matrix"
        is Block.Lookup -> "lookup"
        is Block.Stepper -> "stepper"
        is Block.Claim -> "claim"
        is Block.Choice -> "choice"
        is Block.Abstract -> "abstract"
        is Block.Objectives -> "objectives"
        is Block.Term -> "term"
        is Block.Caption -> "caption"
        is Block.Note -> "note"
        is Block.Visual -> "visual"
        is Block.Unknown -> b.kind
    }

    /**
     * What is wrong with a chapter: names that are not cards, steps without a card, empty sections, siding that cannot be
     * played. [held] is the chapter one block or section is put into: siding it has already is not judged again, or an old plan
     * would stand in the way of mending anything beside it.
     */
    fun check(c: GuideBook.Chapter, ctx: Context, held: GuideBook.Chapter? = null): List<String> = buildList {
        if (c.sections.isEmpty()) add("A chapter needs sections.")
        // Before the app has read its cards no name can be told from a card's: a chapter that sides is asked for again, and told only that.
        val ledgers = c.sections.flatMap { it.blocks }.filterIsInstance<Block.Ledger>().filter { b -> held == null || held.sections.none { b in it.blocks } }
        if (ledgers.any { SidingJudge.UNREAD in siding(it, ctx) }) { add(SidingJudge.UNREAD.replaceFirstChar(Char::titlecase) + "."); return@buildList }
        c.sections.forEach { s ->
            if (s.blocks.isEmpty()) add("Section \"${s.title}\" has no blocks.")
            s.blocks.forEach { b ->
                when (b) {
                    is Block.Line -> b.line.steps.forEachIndexed { i, st -> if (st.card.isBlank()) add("Section \"${s.title}\": step ${i + 1} of \"${b.line.name}\" names no card.") }
                    is Block.Lanes -> if (b.line.steps.isEmpty()) add("Section \"${s.title}\": lanes with no steps.")
                    is Block.Table -> if (b.header.isEmpty()) add("Section \"${s.title}\": a table needs a header.")
                    is Block.Odds -> if (b.rows.isEmpty() || b.rows.any { it.cards.isEmpty() && it.role.isBlank() }) add("Section \"${s.title}\": each odds row needs cards or a role.")
                    is Block.Chart -> chart(b, ctx, book = null).forEach { add("Section \"${s.title}\": $it") }
                    is Block.Formula -> formula(b.math)?.let { add("Section \"${s.title}\": $it") }
                    is Block.Worked -> worked(b).forEach { add("Section \"${s.title}\": $it") }
                    is Block.Matrix -> matrix(b).forEach { add("Section \"${s.title}\": $it") }
                    is Block.Lookup -> lookup(b, ctx)?.let { add("Section \"${s.title}\": $it") }
                    is Block.Stepper -> stepper(b, ctx).forEach { add("Section \"${s.title}\": $it") }
                    is Block.Claim -> claim(b).forEach { add("Section \"${s.title}\": $it") }
                    is Block.Choice -> choice(b, ctx).forEach { add("Section \"${s.title}\": $it") }
                    is Block.Abstract -> if (b.text.isBlank()) add("Section \"${s.title}\": an abstract needs its text.")
                    is Block.Objectives -> if (b.items.isEmpty()) add("Section \"${s.title}\": objectives need items, each what a reader can now do.")
                    is Block.Term -> if (b.term.isBlank() || b.definition.isBlank()) add("Section \"${s.title}\": a term needs the term and its definition.")
                    is Block.Caption -> if (b.text.isBlank()) add("Section \"${s.title}\": a caption needs its words.")
                    is Block.Note -> if (b.text.isBlank()) add("Section \"${s.title}\": a note needs its words.")
                    is Block.Ledger -> if (held == null || held.sections.none { h -> b in h.blocks }) siding(b, ctx).forEach { add("Section \"${s.title}\": the siding against ${b.side.matchup.ifBlank { "nobody" }}: $it.") }
                    is Block.Visual -> visual(b, c).forEach { add("Section \"${s.title}\": $it") }
                    // Kept when read from a later version's file; never written new (2026-12).
                    is Block.Unknown -> add("Section \"${s.title}\": a block's \"type\" is one of ${TYPES.joinToString()}, with its fields — \"${b.kind}\" is not, or its fields are not that type's.")
                    else -> Unit
                }
            }
            val unknown = s.blocks.flatMap { it.cards() }.filter { it.isNotBlank() }.distinct().filter { ctx.known(it) == null }
            if (unknown.isNotEmpty()) add("Section \"${s.title}\": not cards — ${unknown.joinToString()}. Names as printed (resolve_cards finds them).")
        }
    }

    // ---- the textbook's blocks (TEXTBOOK.md §7) ---------------------------------------------------------------------

    /** What is wrong with a chart: a kind it does not have, a computed one with nothing to count, written values out of range. */
    fun chart(b: Block.Chart, @Suppress("UNUSED_PARAMETER") ctx: Context?, @Suppress("UNUSED_PARAMETER") book: GuideBook?): List<String> = buildList {
        val kinds = Block.Chart.COMPUTED + Block.Chart.WRITTEN
        if (b.kind !in kinds) { add("a chart's kind is one of ${kinds.joinToString()}, not \"${b.kind}\"."); return@buildList }
        if (b.computed && b.role.isBlank() && b.cards.isEmpty()) add("a \"${b.kind}\" chart counts a role or cards: give \"role\" or \"cards\".")
        // A deck runs at most three of a card, fewer when the list in force limits it: four and more is a role's chart.
        if (b.kind == "copies" && b.role.isBlank() && b.cards.isNotEmpty()) {
            val most = b.cards.distinct().sumOf { (ctx?.stats?.invoke(ctx.known(it) ?: it)?.limit ?: 3).coerceIn(0, 3) }
            val asked = listOfNotNull(b.from, b.to).maxOrNull()
            if (asked != null && asked > most) add("a deck runs at most $most of ${b.cards.distinct().joinToString(" and ")}: a copies chart of named cards stops there. Chart a role (\"role\") for four and more.")
        }
        if (b.kind == "bars") {
            if (b.bars.isEmpty()) add("a \"bars\" chart needs bars: [{label, value, low, high}].")
            if (b.bars.size > BookCharts.MAX_BARS) add("a chart holds at most ${BookCharts.MAX_BARS} bars; split it.")
        }
        if (b.kind == "line") {
            if (b.series.isEmpty() || b.series.all { it.points.isEmpty() }) add("a \"line\" chart needs series: [{name, points: [[x, y], …]}].")
            if (b.series.size > BookCharts.MAX_SERIES) add("a chart holds at most ${BookCharts.MAX_SERIES} series.")
            if (b.series.any { it.points.size > BookCharts.MAX_POINTS }) add("a series holds at most ${BookCharts.MAX_POINTS} points.")
            if (b.series.any { s -> s.points.any { it.size != 2 } }) add("each point is [x, y].")
        }
        if (!b.computed) {
            val top = if (b.unit.trim() == "%") 100.0 else 1.0
            val values = b.bars.flatMap { listOfNotNull(it.value, it.low, it.high) } + b.series.flatMap { s -> s.points.mapNotNull { it.getOrNull(1) } }
            if (values.any { it < 0 || it > top }) add("a chart's values are shares: 0 to $top with unit \"${b.unit}\".")
            if (b.source.isBlank()) add("a written chart says where its numbers come from in \"source\" (the proof's word under it).")
        }
    }

    /** Why a formula cannot be set: it does not read, or it is too wide for a phone. Null when it can. */
    fun formula(math: String): String? {
        if (math.isBlank()) return "a formula needs \"math\"."
        BookMath.check(math)?.let { return "the formula \"$math\" does not read: $it" }
        return null
    }

    /** What is wrong with a worked example: a derivation the app does not have, or written steps with no result. */
    fun worked(b: Block.Worked): List<String> = buildList {
        if (b.compute.isNotBlank()) {
            if (b.compute !in Block.Worked.COMPUTED) add("a worked example computes one of ${Block.Worked.COMPUTED.joinToString()}, not \"${b.compute}\".")
            if (b.role.isBlank() && b.cards.isEmpty()) add("a computed worked example counts a role or cards.")
            if (b.compute == "both" && b.other.isBlank() && b.otherCards.isEmpty()) add("\"both\" needs the second group: \"other\" (a role) or \"otherCards\".")
            if (b.hand !in 1..10) add("a hand is 1 to 10 cards.")
        } else {
            if (b.steps.size < 2) add("a worked example written out has at least two steps, each {math, words}.")
            if (b.result == null) add("a worked example ends on its result: {value, words}.")
            b.steps.forEach { st -> if (st.math.isNotBlank()) formula(st.math)?.let { add(it) } }
        }
    }

    /** What is wrong with a matrix: no heads, or a row of cells that does not match them. */
    fun matrix(b: Block.Matrix): List<String> = buildList {
        if (b.cols.heads.isEmpty()) add("a matrix needs cols: {label, heads: [...]}.")
        if (b.cols.heads.size > 5) add("a matrix holds at most five columns of cells beside its row heads; split it.")
        if (b.cells.size != b.rows.heads.size) add("a matrix has a row of cells for each of rows.heads: ${b.rows.heads.size} heads, ${b.cells.size} rows.")
        b.cells.forEachIndexed { i, row -> if (row.size != b.cols.heads.size) add("a matrix's row ${i + 1} has ${row.size} cells for ${b.cols.heads.size} columns.") }
    }

    /** Why a lookup cannot be drawn for this deck, or null when it can (or the deck is not known here). */
    /**
     * What is wrong with a designer's visual (DESIGNER.md §2, §4): a composer this build does not have, a block it explains
     * that is not in the chapter, or a target no monster has. Its numbers are never the writer's: the composer reads them.
     */
    fun visual(b: Block.Visual, chapter: GuideBook.Chapter): List<String> = buildList {
        if (b.of !in BookVisuals.KNOWN) add("a visual's \"of\" is one of ${BookVisuals.KNOWN.joinToString()}, not \"${b.of}\".")
        if (b.explains.isNotBlank() && chapter.sections.flatMap { it.blocks }.none { it.id == b.explains })
            add("a visual's \"for\" names the block it explains, in this chapter: \"${b.explains}\" is not one.")
        val off = b.targets.filter { it !in 1..13 }
        if (off.isNotEmpty()) add("a visual's targets are Levels or Ranks from 1 to 13, not ${off.joinToString()}.")
    }

    /** What is wrong with a matchup's siding, judged whole on the guide's deck (B1391); a name that is no card is said by [check]. */
    fun siding(b: Block.Ledger, ctx: Context): List<String> {
        val names = b.side.sideOut + b.side.sideIn
        val wrong = ctx.sided?.invoke(b.side.sideOut, b.side.sideIn) ?: return emptyList()
        return wrong.takeIf { SidingJudge.UNREAD in it || names.all { n -> n.isBlank() || ctx.known(n) != null } }.orEmpty()
    }

    fun lookup(b: Block.Lookup, ctx: Context): String? {
        if (b.of !in Lookups.NAMES) return "a lookup is one of ${Lookups.NAMES.joinToString()}, not \"${b.of}\"."
        if (b.of == Lookups.SMALL_WORLD) {
            if (b.cards.isEmpty()) return "a small-world lookup names the cards to find in \"cards\"."
            val deck = ctx.deck ?: return null
            val printed = b.cards.map { ctx.known(it) ?: it }
            val none = Lookups.smallWorld(deck, ctx.stats, printed).targets.filter { it.second.isEmpty() }.map { it.first }
            return if (none.isEmpty()) null else "Small World reaches none of ${none.joinToString()} in this deck: name cards it can find, or leave them out."
        }
        val extra = ctx.extra ?: return null
        if (Lookups.of(b.of, extra, ctx.stats, b.from, b.to) != null) return null
        return when (b.of) {
            Lookups.CANNONS -> {
                val c = Lookups.Cannons.of(extra, ctx.stats)
                "this Extra Deck has no Cannons to work out" + when {
                    c.ranks.isEmpty() -> ": it needs two Xyz Monsters of one Rank."
                    c.levels.isEmpty() -> ": it needs a Fusion Monster."
                    else -> " between ${b.from} and ${b.to}: its totals run ${c.totals}."
                }
            }
            else -> "this deck has nothing for \"${b.of}\" to work out."
        }
    }

    /** What is wrong with a stepper: no method and no frames, too many frames, or a board the deck's method cannot answer. */
    fun stepper(b: Block.Stepper, ctx: Context): List<String> = buildList {
        if (b.of.isBlank()) {
            if (b.frames.isEmpty()) add("a stepper is \"of\" a lookup's method with a \"position\", or written \"frames\".")
            if (b.frames.size > MAX_FRAMES) add("a stepper holds at most $MAX_FRAMES frames.")
            b.frames.forEach { f -> f.math.split('\n').filter { it.isNotBlank() }.forEach { m -> formula(m)?.let { add(it) } } }
            return@buildList
        }
        if (b.of !in Lookups.NAMES) { add("a stepper's method is one of ${Lookups.NAMES.joinToString()}, not \"${b.of}\"."); return@buildList }
        val pos = b.position ?: run { add("a \"${b.of}\" stepper starts from a position: {you: {hand, monsters, spells}, them: {…}}."); return@buildList }
        val extra = ctx.extra ?: return@buildList
        if (b.of == Lookups.CANNONS) {
            val c = Lookups.Cannons.of(extra, ctx.stats)
            if (Lookups.cannonsFrames(c, pos, b.target, ctx.stats) == null) {
                val n = pos.you.hand + pos.you.field + pos.them.hand + pos.them.field
                add("the position counts $n cards, and this Extra Deck has no pair for $n" + (c.totals?.let { " (its totals run $it)" } ?: "") + ": choose another board.")
            }
            if (b.target.isNotBlank() && ctx.stats(b.target)?.level == null) add("${b.target} has no Level or Rank to clear by: choose a monster that has one, or leave \"target\" out.")
        }
    }

    const val MAX_FRAMES = 12

    /**
     * The numbers a chapter states, as words the evidence check reads (TEXTBOOK.md §7): every string, and each written
     * chart's values as the percentages they are — a JSON number would otherwise slip past a check that reads words.
     */
    fun numberTexts(chapter: JsonElement?): List<String> {
        fun strings(e: JsonElement?): List<String> = when (e) {
            null -> emptyList()
            is JsonObject -> e.values.flatMap { strings(it) }
            is kotlinx.serialization.json.JsonArray -> e.flatMap { strings(it) }
            is kotlinx.serialization.json.JsonPrimitive -> if (e.isString) listOf(e.content) else emptyList()
        }
        val charts = mutableListOf<String>()
        fun walk(e: JsonElement?) {
            when (e) {
                is JsonObject -> {
                    if ((e["type"] as? kotlinx.serialization.json.JsonPrimitive)?.content == "chart") {
                        runCatching { GuideBook.json.decodeFromJsonElement(Block.serializer(), e) as? Block.Chart }.getOrNull()?.takeIf { !it.computed }?.let { c ->
                            val pct: (Double) -> String = if (c.unit.trim() == "%") { v -> "${fmt(v)}%" } else { v -> "${fmt(v * 100)}%" }
                            c.bars.forEach { bar -> listOfNotNull(bar.value, bar.low, bar.high).forEach { charts += "${bar.label}: ${pct(it)}" } }
                            c.series.forEach { se -> se.points.forEach { p -> p.getOrNull(1)?.let { charts += "${se.name}: ${pct(it)}" } } }
                        }
                    }
                    e.values.forEach { walk(it) }
                }
                is kotlinx.serialization.json.JsonArray -> e.forEach { walk(it) }
                else -> Unit
            }
        }
        walk(chapter)
        return strings(chapter) + charts
    }

    private fun fmt(v: Double): String = if (v == kotlin.math.floor(v)) v.toLong().toString() else v.toString()

    // ---- the textbook's kinds and the builds that keep them (the orchestrator, 2026-12-08) -----------------------------

    /** The kinds this textbook added (TEXTBOOK.md §2): an older build reads each as Unknown, and keeps it from [KEEPS_SINCE]. */
    val TEXTBOOK_KINDS: Set<String> = setOf(
        "chart", "formula", "worked", "matrix", "lookup", "stepper", "claim", "choice", "abstract", "objectives", "term", "caption", "note",
        "visual",
    )

    /** The first releases that keep a block kind they do not know (`BlockList`): the desktop's and the APK's. */
    const val KEEPS_SINCE = "neue-v1.2.15 / v1.4.92"

    /**
     * Whether a build of [version] keeps a block it cannot read (`BlockList`, from neue-v1.2.15 on the desktop's 1.2 line and
     * v1.4.92 on the APK's 1.4 line); a version that does not read as one (a build from source) is taken to be this one.
     */
    fun keepsUnknownBlocks(version: String): Boolean {
        val v = com.kaiharimoto.mastertool.core.update.AppVersion.parse(version)
        val n = v.numbers
        if (n.size < 3) return true
        return when {
            n[0] != 1 -> n[0] > 1
            n[1] > 4 -> true
            n[1] == 4 -> n[2] >= 92
            n[1] == 2 -> n[2] >= 15
            else -> false
        }
    }

    /** A chapter with a textbook kind refused on a build that would not keep it. Never true of a build carrying this code. */
    private fun versionGuard(c: GuideBook.Chapter, ctx: Context): List<String> {
        if (ctx.appVersion.isBlank() || keepsUnknownBlocks(ctx.appVersion)) return emptyList()
        val kinds = c.sections.flatMap { it.blocks }.map { kind(it) }.filter { it in TEXTBOOK_KINDS }.distinct()
        return if (kinds.isEmpty()) emptyList() else listOf(
            "this version (${ctx.appVersion}) is older than $KEEPS_SINCE, which an older device needs to keep ${kinds.joinToString()} blocks: write the chapter with the older blocks.",
        )
    }

    // ---- the argument (TEXTBOOK.md §7): thin is refused, short never is ----------------------------------------------

    /**
     * What is wrong with a claim: a part missing; a mechanism that names nothing concrete (a card, a term, a figure, a
     * number); evidence with nothing behind it (a number — which the number check then holds to its proof —, a reference
     * to a figure, table or chapter, a note, or a card's own words in quotes); or a part that says the claim again.
     */
    fun claim(b: Block.Claim): List<String> = buildList {
        if (b.kind.lowercase() !in Block.Claim.KINDS) add("a claim's kind is one of ${Block.Claim.KINDS.joinToString()}, not \"${b.kind}\".")
        if (b.claim.isBlank()) add("a claim needs the claim.")
        if (b.mechanism.isBlank()) add("the claim \"${b.claim.take(60)}\" needs its mechanism: how it works, card by card.")
        else if (!concrete(b.mechanism)) add("the mechanism of \"${b.claim.take(60)}\" names nothing concrete: name the [[cards]], the rule or the figure it works by.")
        if (b.evidence.isBlank()) add("the claim \"${b.claim.take(60)}\" needs its evidence.")
        else if (!grounded(b.evidence)) add("the evidence for \"${b.claim.take(60)}\" rests on nothing: give a number the app worked out, a [[#figure]], a [[^note]] with its source, or a card's words in quotes.")
        if (b.consequence.isBlank()) add("the claim \"${b.claim.take(60)}\" needs what follows for the player.")
        listOf("mechanism" to b.mechanism, "evidence" to b.evidence, "consequence" to b.consequence).forEach { (part, text) ->
            if (text.isNotBlank() && same(text, b.claim)) add("the $part of \"${b.claim.take(60)}\" says the claim again: say how, what shows it, or what follows.")
        }
    }

    /** What is wrong with a card choice: no reason, no reason for the count, the count's reason the same as the first, the wrong count. */
    fun choice(b: Block.Choice, ctx: Context): List<String> = buildList {
        if (b.card.isBlank()) add("a choice names its card.")
        if (b.why.isBlank()) add("the choice of ${b.card} needs why it is in the deck.")
        if (b.count.isBlank()) add("the choice of ${b.card} needs why ${if (b.copies > 0) b.copies else "that many"} copies, and not one fewer or more.")
        else if (b.why.isNotBlank() && same(b.count, b.why)) add("why ${b.card}'s count says what its reason says: say what one copy fewer or more would cost.")
        val deck = ctx.deck
        if (deck != null && b.copies > 0) {
            val printed = ctx.known(b.card) ?: b.card
            val runs = deck.count { it.equals(printed, ignoreCase = true) }
            if (runs > 0 && runs != b.copies) add("the deck runs $runs ${printed}, not ${b.copies}.")
        }
    }

    /** Whether [text] names something concrete: a card or a reference, a glossary term, or a number. */
    private fun concrete(text: String): Boolean =
        "[[" in text || BookGlossary.marked(text) != text || text.any { it.isDigit() }

    /** Whether [text] carries something to check: a number, a reference or a note, or words in quotes. */
    private fun grounded(text: String): Boolean =
        text.any { it.isDigit() } || "[[#" in text || "[[^" in text || Regex("""["“][^"”]{8,}["”]""").containsMatchIn(text) ||
            Pen.clean(text).lowercase().split(' ', ',', '.', ';', ':').any { it in NUMBER_WORDS }

    /** A number written in words is a number too: "three in five", "half the hands". */
    private val NUMBER_WORDS = setOf(
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "twenty", "forty", "sixty",
        "half", "third", "thirds", "quarter", "quarters", "twice",
    )

    /** Whether two parts say the same: most of the shorter's words are in the longer. */
    private fun same(a: String, b: String): Boolean {
        fun words(t: String): Set<String> = buildSet {
            val w = StringBuilder()
            (Pen.clean(t).lowercase() + " ").forEach { ch -> if (ch.isLetterOrDigit()) w.append(ch) else { if (w.length > 2) add(w.toString()); w.clear() } }
        }
        val x = words(a)
        val y = words(b)
        if (x.isEmpty() || y.isEmpty()) return false
        val small = if (x.size <= y.size) x else y
        val big = if (small === x) y else x
        return small.count { it in big } >= 0.8 * small.size && small.size >= 3
    }

    /**
     * The sentences [c] says more than once (eight words or more, the same words in the same order, inside another sentence
     * or alone): repetition is not depth.
     *
     * [held] is the chapter [c] replaces or adds to (IMPROVEMENTS #73): a repetition it already held was there before this
     * write — often from before this check existed — and passes again, as its numbers do (#23), so long as neither sentence
     * is said more often than it was. A repetition this write makes, inside its own words or of the chapter's, is refused.
     */
    fun repeated(c: GuideBook.Chapter, held: GuideBook.Chapter? = null): List<String> {
        val now = sentences(c)
        val before = held?.let(::sentences).orEmpty()
        val heldPairs = pairs(before).map { (_, a, b) -> a to b }.toSet()
        val heldCount = before.groupingBy { it.second }.eachCount()
        val nowCount = now.groupingBy { it.second }.eachCount()
        fun carried(a: String, b: String) = ((a to b) in heldPairs || (b to a) in heldPairs) &&
            (nowCount[a] ?: 0) <= (heldCount[a] ?: 0) && (nowCount[b] ?: 0) <= (heldCount[b] ?: 0)
        return pairs(now).filterNot { (_, a, b) -> carried(a, b) }.map { it.first }.distinct()
    }

    /** A chapter's sentences of eight words or more: each as written, and as its bare words for comparing. */
    private fun sentences(c: GuideBook.Chapter): List<Pair<String, String>> {
        fun words(t: String): String = buildString {
            Pen.clean(t).lowercase().forEach { ch -> if (ch.isLetterOrDigit()) append(ch) else if (isNotEmpty() && last() != ' ') append(' ') }
        }.trim()
        return c.sections.flatMap { it.blocks }.flatMap { prose(it) }.flatMap { t -> Pen.clean(t).split(Regex("""(?<=[.!?])\s+""")) }
            .map { it.trim() to words(it) }.filter { it.second.split(' ').size >= 8 }
    }

    /** Every two sentences of which one says the other (the same words in the same order): the first as written, and both bare. */
    private fun pairs(sentences: List<Pair<String, String>>): List<Triple<String, String, String>> = buildList {
        sentences.forEachIndexed { i, (said, a) ->
            sentences.forEachIndexed { j, (_, b) -> if (i < j && (" $b ".contains(" $a ") || " $a ".contains(" $b "))) add(Triple(said, a, b)) }
        }
    }

    /** The prose a block holds, for the repetition check. */
    private fun prose(b: Block): List<String> = when (b) {
        is Block.Text -> listOf(b.text)
        is Block.Claim -> listOf(b.mechanism, b.evidence, b.consequence)
        is Block.Choice -> listOf(b.why, b.count)
        is Block.Callout -> listOf(b.text)
        is Block.Abstract -> listOf(b.text)
        else -> emptyList()
    }

    /** The references in [c] that name nothing in [book] (with [c] in it): a figure, table, equation, note or chapter. */
    fun dangling(book: GuideBook, c: GuideBook.Chapter): List<String> {
        val had = chapterAt(book, c.id, c.title)
        val with = book.copy(chapters = book.chapters.filter { it !== had } + c)
        val refs = BookRefs(with)
        val texts = c.sections.flatMap { s -> s.blocks.flatMap { b -> GuideBook.json.encodeToJsonElement(Block.serializer(), b).let { strings(it) } } }
        val out = mutableListOf<String>()
        Regex("""\[\[([#^])([^\]]+)]]""").findAll(texts.joinToString("\n")).forEach { m ->
            val key = m.groupValues[2].trim()
            val found = if (m.groupValues[1] == "#") key in refs.labels else key in refs.notes
            if (!found) out += m.value
        }
        // A stepper's equation is a reference too: the ref of a formula the book has.
        c.sections.flatMap { it.blocks }.filterIsInstance<Block.Stepper>().filter { it.equation.isNotBlank() && it.equation !in refs.labels }
            .forEach { out += "a stepper's equation \"${it.equation}\"" }
        return out.distinct()
    }

    private fun strings(e: JsonElement): List<String> = when (e) {
        is JsonObject -> e.values.flatMap { strings(it) }
        is kotlinx.serialization.json.JsonArray -> e.flatMap { strings(it) }
        is kotlinx.serialization.json.JsonPrimitive -> if (e.isString) listOf(e.content) else emptyList()
    }

    /** Card names as printed, wherever a block names one. */
    private fun canonical(c: GuideBook.Chapter, ctx: Context): GuideBook.Chapter {
        fun n(name: String) = if (name.isBlank()) name else ctx.known(name) ?: name
        fun line(l: ReaderGuide.Line) = l.copy(
            steps = l.steps.map { it.copy(card = n(it.card), stoppedBy = it.stoppedBy.map(::n)) },
            endBoard = l.endBoard.map(::n), endSet = l.endSet.map(::n),
        )
        return c.copy(sections = c.sections.map { s ->
            s.copy(blocks = s.blocks.map { b ->
                when (b) {
                    is Block.Lesson -> b.copy(card = n(b.card))
                    is Block.Odds -> b.copy(rows = b.rows.map { r -> r.copy(cards = r.cards.map(::n)) })
                    is Block.Engine -> b.copy(edges = b.edges.map { it.copy(from = n(it.from), to = n(it.to)) })
                    is Block.Line -> b.copy(line = line(b.line))
                    is Block.Lanes -> b.copy(line = line(b.line))
                    is Block.Board -> b.copy(up = b.up.map(::n), down = b.down.map(::n))
                    is Block.Ledger -> b.copy(side = b.side.copy(sideIn = b.side.sideIn.map(::n), sideOut = b.side.sideOut.map(::n), theirChoke = n(b.side.theirChoke)))
                    is Block.Hands -> b.copy(hands = b.hands.map { h -> h.copy(cards = h.cards.map(::n)) })
                    is Block.CardNotes -> b.copy(cards = b.cards.map { it.copy(card = n(it.card)) })
                    is Block.Callout -> b.copy(card = n(b.card))
                    is Block.Chart -> b.copy(cards = b.cards.map(::n))
                    is Block.Worked -> b.copy(cards = b.cards.map(::n), otherCards = b.otherCards.map(::n))
                    is Block.Choice -> b.copy(card = n(b.card), instead = b.instead.map(::n))
                    is Block.Lookup -> b.copy(cards = b.cards.map(::n))
                    is Block.Stepper -> {
                        fun side(x: Block.Stepper.Side) = x.copy(monsters = x.monsters.map(::n), spells = x.spells.map(::n))
                        b.copy(
                            position = b.position?.let { p -> p.copy(you = side(p.you), them = side(p.them)) },
                            target = n(b.target),
                            frames = b.frames.map { f -> f.copy(you = f.you?.let(::side), them = f.them?.let(::side), cards = f.cards.map(::n), lit = f.lit.map(::n)) },
                        )
                    }
                    else -> b
                }
            })
        })
    }

    /** The roles against the deck: a card the deck runs that no role names, a role's card the deck does not run. */
    private fun mismatch(book: GuideBook, ctx: Context): String {
        val deck = ctx.deck ?: return ""
        if (book.roles.isEmpty()) return ""
        val inRoles = book.roles.flatMap { r -> r.cards.map { it.card.lowercase() } }.toSet()
        val inDeck = deck.map { it.lowercase() }.toSet()
        val missing = deck.distinct().filter { it.lowercase() !in inRoles }
        val extra = book.roles.flatMap { r -> r.cards.map { it.card } }.filter { it.lowercase() !in inDeck }
        return buildString {
            if (missing.isNotEmpty()) append("\nIn the deck but in no role: ${missing.joinToString()} (set_front to place them).")
            if (extra.isNotEmpty()) append("\nIn a role but not in the deck: ${extra.joinToString()}.")
        }
    }
}

/**
 * What a run changed in the reader's guide, told and undone **a chapter at a time** (kai, 2026-12-08: the prose pass goes
 * through the review "so kai keeps or undoes a chapter at a time"). A chapter is matched by its id (its title in a book
 * written before ids), so a chapter moved keeps its entry; one whose words alone changed — what [BookProse.check] lets
 * through — is "Reworded", any other change "Rewritten", with the sections it touched named.
 *
 * [revert] puts one entry back and nothing else, from the review's text: what the run found (`before`) and what the file
 * holds now, so a chapter another hand wrote meanwhile stays. Pure.
 */
object BookReview {
    /** One entry: its words, the chapter it is (null for the front), and whether the review lists it as added. */
    data class Change(val entry: String, val chapter: String?, val added: Boolean)

    fun diff(before: String?, after: String?): Pair<List<String>, List<String>> {
        val all = changes(before, after)
        return all.filter { it.added }.map { it.entry } to all.filterNot { it.added }.map { it.entry }
    }

    fun changes(before: String?, after: String?): List<Change> {
        val was = GuideBook.read(before)
        val now = GuideBook.read(after)
        val a = was?.chapters.orEmpty().associateBy(::key)
        val b = now?.chapters.orEmpty().associateBy(::key)
        val front = if (was != null && now != null && front(was) != front(now)) listOf(Change(FRONT, null, true)) else emptyList()
        val home = if (was != null && now != null && was.home != now.home) listOf(Change(HOME, null, true)) else emptyList()
        val names = if (now != null && (was?.cardAliases.orEmpty() != now.cardAliases || was?.archetypes.orEmpty() != now.archetypes))
            listOf(Change(NAMES, null, true)) else emptyList()
        val style = if (now != null && was?.writingStyle.orEmpty() != now.writingStyle)
            listOf(Change(STYLE, null, true)) else emptyList()
        val added = b.values.mapNotNull { c ->
            val old = a[key(c)]
            when {
                old == null -> Change(if (c.written) "New: ${c.title}" else "Planned: ${c.title}", key(c), true)
                old == c -> null
                else -> Change(changed(old, c), key(c), true)
            }
        }
        val removed = a.values.filter { key(it) !in b }.map { Change(if (it.written) it.title else "${it.title} (planned)", key(it), false) }
        return front + home + names + style + added + removed
    }

    /**
     * The file's text with [entry] put back as [before] had it: a new chapter taken out, a changed one returned whole, a
     * removed one put back where it stood, the front returned. Null when no chapter is left of a book that was not there
     * before — the file goes, as Undo all did. An entry the texts no longer list leaves [now] as it is.
     */
    fun revert(before: String?, now: String?, entry: String, added: Boolean): String? {
        val currentEntry = if (entry == "The front: title, big idea and roles") FRONT else entry
        val change = changes(before, now).firstOrNull { it.entry == currentEntry && it.added == added } ?: return now
        val was = GuideBook.read(before)
        val book = GuideBook.read(now) ?: return now
        val put = when {
            change.chapter == null && change.entry == HOME -> was?.let { book.copy(home = it.home) } ?: book
            change.chapter == null && change.entry == NAMES -> book.copy(cardAliases = was?.cardAliases.orEmpty(), archetypes = was?.archetypes.orEmpty())
            change.chapter == null && change.entry == STYLE -> book.copy(writingStyle = was?.writingStyle.orEmpty())
            change.chapter == null -> was?.let { book.copy(title = it.title, subtitle = it.subtitle, bigIdea = it.bigIdea, roles = it.roles, keyTagline = it.keyTagline) } ?: book
            else -> {
                val old = was?.chapters?.firstOrNull { key(it) == change.chapter }
                val at = book.chapters.indexOfFirst { key(it) == change.chapter }
                when {
                    old == null -> book.copy(chapters = book.chapters.filterNot { key(it) == change.chapter })
                    at >= 0 -> book.copy(chapters = book.chapters.toMutableList().also { it[at] = old })
                    else -> {
                        // Where it stood: after the chapter that came before it then, if that one is still here.
                        val i = was.chapters.indexOf(old)
                        val after = was.chapters.getOrNull(i - 1)?.let { p -> book.chapters.indexOfFirst { key(it) == key(p) } } ?: -1
                        val place = if (after >= 0) after + 1 else i.coerceAtMost(book.chapters.size)
                        book.copy(chapters = book.chapters.toMutableList().also { it.add(place, old) })
                    }
                }
            }
        }
        return if (before == null && put.chapters.isEmpty()) null else GuideBook.write(put)
    }

    const val FRONT = "Guide cover"
    const val HOME = "Guide home design"
    const val NAMES = "Card aliases and archetypes"
    const val STYLE = "Guide writing style"

    private fun key(c: GuideBook.Chapter) = c.id.ifBlank { c.title }

    private fun front(b: GuideBook) = listOf(b.title, b.subtitle, b.bigIdea, b.roles, b.keyTagline)

    private fun changed(old: GuideBook.Chapter, now: GuideBook.Chapter): String {
        val sections = now.sections.filter { s -> old.sections.firstOrNull { it.id == s.id && it.id.isNotEmpty() } != s }.map { it.title } +
            old.sections.filter { s -> now.sections.none { it.id == s.id && it.id.isNotEmpty() } }.map { "${it.title} (taken out)" }
        val reworded = now.written && old.written && BookProse.check(old, now).isEmpty()
        val which = sections.distinct().take(4).joinToString(", ").let { if (sections.size > 4) "$it, and ${sections.size - 4} more" else it }
        return (if (reworded) "Reworded: " else "Rewritten: ") + now.title + (if (which.isEmpty()) "" else " — $which")
    }
}
