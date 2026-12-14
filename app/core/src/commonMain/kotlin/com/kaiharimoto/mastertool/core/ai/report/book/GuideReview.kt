package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** Derived from the current book. The synced note only holds the decision at a particular revision. */
data class ReviewItem(
    val key: String, val location: String, val text: String, val signals: List<String>,
    val status: ReviewStatus, val stale: Boolean, val complete: Boolean, val revision: String,
    val chapterId: String, val sectionId: String, val needsSecond: Boolean, val release: Boolean,
    val blocker: String = "", val blockId: String = "",
)

/** Finding candidates is mechanical. Deciding a claim is true is deliberately not an AI tool action. */
object GuideReview {
    private val release = linkedMapOf(
        "scope" to "Check the region, format, effective list and all three zones against dated sources.",
        "authorship" to "Confirm every personal account and result with the pilot. Identify constructed examples.",
        "rules" to "Obtain independent rulings review, including disputed cases and regional limits.",
        "math" to "Reproduce the numbers independently. Test an overlap, a miss and a counted hand that fails.",
        "reader" to "Run blind reader tasks on unfamiliar positions. Retain misses and the results of retesting.",
        "delivery" to "Test the release candidate, phone, keyboard, reduced motion, download and shared links.",
        "rights" to "Check credits, AI disclosure, permissions, private data and distribution scope.",
        "corrections" to "Verify the public correction route, release history, responsible person and rollback.",
    )
    private val patterns = listOf(
        "Number" to Regex("""\d[\d.,]*\s*%|\b(odds|probability|chances?|percentage points?)\b"""),
        "Ruling" to Regex("""\b(can't|cannot|must|illegal|ruling|negat\w*|chains?|restrict\w*|resolv\w*|instead|timing|cost|once per turn|unaffected|activat\w*)\b"""),
        "Result" to Regex("""\b(top \d+|tops|ycs|went \d|regionals?|undefeated|record)\b"""),
        "Matchup" to Regex("""\b(usually|rarely|favou?red|unfavou?red|edge|often|almost|most decks|likely|matchups?)\b"""),
        "Absolute" to Regex("""\b(always|never|guarantee\w*|only|must|every time|automatically)\b"""),
        "Source" to Regex("""\b(ocg|tcg|faq|judge|q&a|by analogy)\b"""),
        "Personal" to Regex("""\b(i (?:usually|often|rarely|remember|once|learned|found|tried|lost|won|played|tested|kept|cut|prefer|took|sided|finished|started|switched|dropped|chose|went|stopped playing)|i've|in my experience|my (?:last|results|record|tops|locals|side plan|usual))\b"""),
    )
    private fun hash(vararg parts: String): String =
        Sha256.hex(parts.joinToString("") { it.length.toString() + ":" + it })

    private fun words(data: JsonElement): String = when (data) {
        is JsonArray -> data.joinToString(" · ") { words(it) }
        is JsonObject -> data.entries.filter { it.key != "id" && it.key != "type" }
            .joinToString(" · ") { words(it.value) }
        is JsonPrimitive -> data.content
    }

    private fun valid(s: String) = s.trim().lowercase() !in setOf("", "?", "-", "none", "tbd", "todo", "n/a", "pending")

    /** Open dispositions can be saved with a note alone. Technical sign-off needs a second person. */
    fun problem(item: ReviewItem, decision: ReviewRecord): String? {
        if (item.revision != decision.revision) return "The passage changed. Reopen it before saving."
        if (decision.status != ReviewStatus.VERIFIED && decision.status != ReviewStatus.CORRECTED) return null
        return when {
            item.blocker.isNotBlank() -> item.blocker
            !valid(decision.reviewer) -> "Name the person who reviewed this passage."
            !valid(decision.reason) -> "Record the reason for the decision."
            !valid(decision.evidence) -> "Add the source or evidence ID."
            item.needsSecond && (!valid(decision.independent) ||
                decision.independent.trim().equals(decision.reviewer.trim(), ignoreCase = true)) ->
                "A different reviewer must check this claim."
            item.needsSecond && !valid(decision.counterexample) -> "Record the exception or counterexample tested."
            decision.at <= 0 || decision.at > kotlin.time.Clock.System.now().toEpochMilliseconds() -> "Check the review date."
            else -> null
        }
    }

    fun scan(
        book: GuideBook, notes: BookNotes, deckPrint: String = book.deckPrint,
        deck: Deck? = null, teachingHash: String? = null,
    ): List<ReviewItem> {
        val result = mutableListOf<ReviewItem>()
        val json = GuideBook.json
        val normalized = book.withIds()
        // The odds ledger deliberately ignores Side and order. Both can change a guide or its download.
        val ordered = deck?.let { d -> listOf(d.main, d.extra, d.side).joinToString("|") { cards ->
            cards.joinToString(",") { it.value.toString() }
        } }.orEmpty()
        val legacy = deck?.let(Ledger::fingerprintV1)
        val liveNotes = teachingHash?.takeUnless { it.isBlank() || it == com.kaiharimoto.mastertool.core.ai.report.ReaderGuide.hashOf("") }
        val common = hash("guide-review/1", notes.reviewScope.trim(), deckPrint, ordered, liveNotes.orEmpty(), GuideBook.write(
            normalized.copy(chapters = emptyList(), updatedAt = 0L, writingStyle = "", methodology = "",
                title = "", subtitle = "", bigIdea = "", keyTagline = KeyTagline()),
        ))
        // Reserve non-prose keys so a user-defined block cannot impersonate a release check.
        val reserved = release.keys.mapTo(mutableSetOf()) { "release:$it" }
        reserved += listOf("front", "aliases", "methodology", "elements")
        reserved += book.archetypes.keys.map { "archetype:$it" }
        val taken = reserved.toMutableSet()
        fun id(raw: String): String {
            var s = raw
            while (!taken.add(s)) s = "passage:$s"
            return s
        }
        fun add(
            key: String, location: String, text: String, source: String,
            chapter: String = "", section: String = "", kind: String = "",
            technical: Boolean = false, gate: Boolean = false, blocker: String = "", blockId: String = "",
        ) {
            val rev = hash(common, key, location, source)
            val saved = notes.reviews[key]
            val stale = saved != null && saved.revision != rev
            val lower = text.lowercase().replace('’', '\'')
            val flags = if (gate) emptyList() else patterns.mapNotNull { (name, regex) ->
                name.takeIf { regex.containsMatchIn(lower) }
            }
            val need = technical || flags.any { it != "Personal" }
            val signals = listOf(kind, if (blocker.isBlank()) "" else "Check").filter(String::isNotBlank) + flags
            val fallback = when {
                "Personal" in flags || "Result" in flags -> ReviewStatus.AUTHOR
                need -> ReviewStatus.EXTERNAL
                else -> ReviewStatus.OPEN
            }
            val item = ReviewItem(key, location, text, signals, fallback, stale, false, rev, chapter, section, need, gate, blocker, blockId)
            val complete = saved != null && saved.status in listOf(ReviewStatus.VERIFIED, ReviewStatus.CORRECTED) &&
                problem(item, saved) == null
            val status = when {
                saved == null || stale -> fallback
                !complete && saved.status in listOf(ReviewStatus.VERIFIED, ReviewStatus.CORRECTED) -> fallback
                else -> saved.status
            }
            result += item.copy(status = status, complete = complete)
        }
        fun mismatch(stamp: String) = deckPrint.isNotBlank() && stamp.isNotBlank() && stamp != deckPrint && stamp != legacy
        val front = listOf(book.title, book.subtitle, book.bigIdea, words(json.encodeToJsonElement(KeyTagline.serializer(), book.keyTagline)))
        add("front", "Cover", front.filter(String::isNotBlank).joinToString("\n"),
            hash(*front.toTypedArray()), kind = "Cover", technical = true,
            blocker = if (mismatch(book.deckPrint)) "Check this cover against the current deck in Update." else "")
        if (book.home.elements.isNotBlank()) {
            add("elements", "Cover · custom elements", book.home.elements, book.home.elements, kind = "Cover", technical = true)
        }
        if (book.methodology.isNotBlank()) add("methodology", "Methodology", book.methodology, book.methodology, kind = "Public")
        if (book.cardAliases.isNotEmpty()) {
            val text = book.cardAliases.entries.joinToString("\n") { it.key + " → " + it.value }
            add("aliases", "Card names", text, text, kind = "Index", technical = true)
        }
        for ((name, entry) in book.archetypes) {
            add("archetype:$name", "Archetype · $name", entry, entry, kind = "Index", technical = true)
        }
        for ((i, chapter) in normalized.chapters.withIndex()) {
            if (!GuideBook.kept(chapter)) continue
            val path = (i + 1).toString().padStart(2, '0') + " · " + chapter.title
            val heading = chapter.copy(sections = emptyList())
            val context = json.encodeToString(GuideBook.Chapter.serializer(), heading)
            val issue = if (mismatch(chapter.deckPrint)) "The deck changed. Check this chapter in Update before sign-off." else ""
            add(id(chapter.id), path, listOf(chapter.title, chapter.part, chapter.summary)
                .filter(String::isNotBlank).joinToString("\n"), context, chapter.id,
                kind = if (liveNotes != null && chapter.notesHash.ifBlank { book.notesHash }.let {
                    it.isNotBlank() && it != liveNotes
                }) "Teaching notes changed" else "Heading", blocker = issue)
            for (section in chapter.sections) {
                for ((n, block) in section.blocks.withIndex()) {
                    val data = if (block is Block.Unknown) block.json else json.encodeToJsonElement(Block.serializer(), block)
                    val kind = ((data as? JsonObject)?.get("type") as? JsonPrimitive)?.content.orEmpty()
                    add(id(block.id), "$path / " + section.title + " · " + (n + 1), words(data).ifBlank { "Inspect the rendered $kind." },
                        hash(context, section.id, section.title, data.toString()), chapter.id, section.id,
                        kind.replaceFirstChar { it.uppercase() }, technical = kind !in listOf("text", "abstract", "caption", "callout"),
                        blocker = if (block is Block.Unknown) "Update Master Tool to inspect this block type." else "", blockId = block.id)
                }
            }
        }
        val candidate = Sha256.hex(GuideBook.write(normalized.copy(updatedAt = 0L, writingStyle = "")))
        for ((key, task) in release) {
            val issue = when {
                notes.reviewScope.isBlank() -> "Set the region, format and list date under Scope first."
                deckPrint.isBlank() -> "Open a saved deck before release review."
                key == "scope" && result.any { !it.release && it.blocker.isNotBlank() } -> "Resolve the flagged passages first."
                else -> ""
            }
            add("release:$key", "Release · " + key.replaceFirstChar { it.uppercase() }, task, hash(candidate, task),
                kind = "Release", technical = true, gate = true, blocker = issue)
        }
        return result
    }

    /** Import only questions. A file never grants an approval or overwrites a human decision. */
    fun triage(input: String, original: String, items: List<ReviewItem>, notes: BookNotes, at: Long): Map<String, ReviewRecord> {
        require(input.length <= 500_000) { "Use a smaller set of findings." }
        val data = Json.parseToJsonElement(input.trim().removePrefix("\uFEFF")) as? JsonObject ?: error("Expected a findings object.")
        require((data["book_sha256"] as? JsonPrimitive)?.content == Sha256.hex(original)) {
            "This report belongs to another version. Run the review on the current book."
        }
        val list = data["notes"] as? JsonObject ?: error("The report has no findings.")
        val byKey = items.associateBy { it.key }
        return buildMap {
            for ((key, value) in list) {
                val item = byKey[key] ?: error("The report contains an unknown passage.")
                require(!item.release && value is JsonArray && value.size == 2 && value.all { it is JsonPrimitive && it.isString }) {
                    "Each finding needs a passage, title and reason."
                }
                val text = value.joinToString("\n") { (it as JsonPrimitive).content }
                require(text.length in 1..6000) { "A finding is empty or too long." }
                if (key !in notes.reviews && key !in notes.unreadReviews) {
                    val route = if (item.status == ReviewStatus.EXTERNAL) ReviewStatus.EXTERNAL else ReviewStatus.AUTHOR
                    put(key, ReviewRecord(item.revision, route, reason = text, at = at))
                }
            }
            require(isNotEmpty()) { "There are no new findings for this version." }
        }
    }

    /** Private handoff. Treat imported prose and reviewer-supplied strings as spreadsheet data. */
    fun csv(items: List<ReviewItem>, notes: BookNotes): String = buildString {
        fun field(value: String): String {
            val safe = if (value.trimStart().firstOrNull() in listOf('=', '+', '-', '@', '\'')) "'$value" else value
            return "\"" + safe.replace("\"", "\"\"") + "\""
        }
        appendLine("key,revision,location,signals,status,complete,stale,scope,reviewer,independent,checked_epoch_ms,evidence,reason,counterexample,saved_revision")
        for (item in items) {
            val r = notes.reviews[item.key]
            appendLine(listOf(item.key, item.revision, item.location, item.signals.joinToString(" "), item.status.name,
                item.complete.toString(), item.stale.toString(), notes.reviewScope, r?.reviewer.orEmpty(),
                r?.independent.orEmpty(), r?.at?.toString().orEmpty(), r?.evidence.orEmpty(), r?.reason.orEmpty(),
                r?.counterexample.orEmpty(), r?.revision.orEmpty()).joinToString(",", transform = ::field))
        }
    }
}
