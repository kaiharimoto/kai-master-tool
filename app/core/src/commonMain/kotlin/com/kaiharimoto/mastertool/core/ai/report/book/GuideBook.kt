package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** Compare guide names without changing the spelling the author or reader sees. */
fun guideNameKey(name: String): String = name.trim().lowercase().replace('’', '\'').replace('‘', '\'')

/**
 * A deck's guide written for people, as a book (1.0.67, kai: "There should be no limit to the
 * length of the guides, but it must be well organized. A table of contents is crucial … true mastery
 * is way deeper and extensive, which is good, and why we need Ai").
 *
 * Chapters of sections of typed blocks, any length: Ai writes it a chapter at a time from what it
 * knows of the deck (its notes stay its own, `guides/<id>.md`); the app reads it in a reader, and
 * exports it as a PDF, as JSON (this file) and as HTML. Every chapter, section and block has an id,
 * so a reader's notes and a link survive a rewrite. Numbers are never written into it: the odds, the
 * forty cells and the sample hands are worked out from the deck as it is ([GuideFacts]).
 */
@Serializable
data class GuideBook(
    val title: String,
    /** Who played it and where, when it is a list from somewhere. */
    val subtitle: String = "",
    /** The one sentence to remember, under twenty words. */
    val bigIdea: String = "",
    /** The deck by job, every card with its copies: what the cells and the odds are drawn from. */
    val roles: List<ReaderGuide.Role> = emptyList(),
    val chapters: List<Chapter> = emptyList(),
    val sources: List<String> = emptyList(),
    val updatedAt: Long = 0,
    /** Which version of Ai's notes it was last written from (every write stamps it; each chapter keeps its own, [Chapter.notesHash]). */
    val notesHash: String = "",
    /**
     * The deck its front — the roles the cells and odds are read through — was set on, as `Ledger.fingerprint` (1.0.99).
     * Empty in a book written before the app recorded it: the deck is then unknown, never stale for ever ([BookFreshness]).
     */
    val deckPrint: String = "",
    /** Before covers were editable, they showed the five-card starter chance when the deck had a starters role. */
    val keyTagline: KeyTagline = KeyTagline(),
    /** The reusable home design belongs to the book and travels with its JSON. Older books keep their existing cover. */
    val home: GuideHome = GuideHome(),
    /** Unambiguous short forms mapped to printed card names or to the exact keys of [archetypes]. */
    val cardAliases: Map<String, String> = emptyMap(),
    /** Canonical archetype names and short descriptions drawn from this guide. */
    val archetypes: Map<String, String> = emptyMap(),
    /** Private editorial preferences for this guide. Sync with the book, never include in a reader export. */
    val writingStyle: String = "",
    /** Reader paper for this guide only. An empty value inherits the app's selected appearance. */
    val readerTheme: String = "",
    /** Public plain text entered by the author. A blank value omits the disclosure and its navigation. */
    val methodology: String = "",
) {
    /**
     * A chapter; planned (its outline set, nothing written yet) while it has no sections. [deckPrint] and [notesHash] are
     * the deck and Ai's notes it was written on (1.0.99), stamped by the app as it is written, never taken from what Ai sends.
     */
    @Serializable
    data class Chapter(
        val id: String = "",
        val title: String,
        val summary: String = "",
        val sections: List<Section> = emptyList(),
        val deckPrint: String = "",
        val notesHash: String = "",
        /** Optional reading path label, shared by consecutive chapters. */
        val part: String = "",
    ) {
        val written: Boolean get() = sections.isNotEmpty()
    }

    @Serializable
    data class Section(
        val id: String = "",
        val title: String,
        /** Read one at a time ([BlockList]): a kind this build does not know is kept as it was written, never the book lost. */
        @Serializable(with = BlockList::class) val blocks: List<Block> = emptyList(),
    )

    val isEmpty: Boolean get() = chapters.none { it.written } && bigIdea.isBlank()

    /** Every card the book names, first mention first: what the pictures fetch art for. */
    fun cards(): List<String> = buildList {
        roles.forEach { r -> r.cards.forEach { add(it.card) } }
        chapters.forEach { c -> c.sections.forEach { s -> s.blocks.forEach { addAll(it.cards()) } } }
        val families = archetypes.keys.mapTo(mutableSetOf(), ::guideNameKey)
        cardAliases.values.filterTo(this) { guideNameKey(it) !in families }
    }.filter { it.isNotBlank() }.distinct()

    /** Ids where they are missing: a chapter's from its title, a section's and a block's from their place. */
    fun withIds(): GuideBook {
        val taken = HashSet<String>()
        fun unique(base: String): String {
            var id = base.ifBlank { "x" }
            var n = 2
            while (!taken.add(id)) id = "$base-${n++}"
            return id
        }
        return copy(
            chapters = chapters.map { c ->
                // A title never gives a chapter one of the views' ids: it would be taken for that, and written over.
                val cid = unique(c.id.ifBlank { slug(c.title).let { if (it in VIEWS) "$it-2" else it } })
                c.copy(
                    id = cid,
                    sections = c.sections.mapIndexed { si, s ->
                        val sid = unique(s.id.ifBlank { "$cid/${slug(s.title).ifBlank { "s${si + 1}" }}" })
                        s.copy(id = sid, blocks = s.blocks.mapIndexed { bi, b -> if (b.id.isBlank()) b.withId(unique("$sid/${bi + 1}")) else b.also { taken += it.id } })
                    },
                )
            },
        )
    }

    companion object {
        val json = Json {
            ignoreUnknownKeys = true
            isLenient = true
            encodeDefaults = false
            classDiscriminator = "type"
            explicitNulls = false
        }

        private val pretty = Json(json) { prettyPrint = true }

        /** Where a deck's book is kept, beside Ai's notes on it: `guides/<deck>.book.json`, deleted with the deck. */
        fun path(deckId: String): String = "guides/${com.kaiharimoto.mastertool.core.ai.memory.AiMemory.safeId(deckId)}.book.json"

        fun read(text: String?): GuideBook? = text?.takeIf { it.isNotBlank() }?.let { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }

        /**
         * The book in the file [text], or a reason not to write over it (2026-12, the guide's format): an empty or missing file
         * is a new book ([fresh]), one that reads is itself, and one that is there but cannot be read is never started afresh
         * over — that would put an empty book in its place and sync it to every device.
         */
        fun readForWrite(text: String?, fresh: () -> GuideBook): Result<GuideBook> =
            if (text.isNullOrBlank()) Result.success(fresh())
            else read(text)?.let { Result.success(it) }
                ?: Result.failure(IllegalStateException("The guide's file is there but this version cannot read it, so nothing was written over it. Update the app, or move the file aside."))

        fun write(book: GuideBook): String = pretty.encodeToString(serializer(), book)

        /**
         * Whether [chapter] goes into a shared export — the phone PDF, the slides, the HTML (2026-12, kai: "kept chapters
         * only"): written, so never a planned one. The one rule every export calls; the Heavy Swarm's drafts and progress
         * chapter join it at integration. The reader in the app shows every chapter, planned ones too.
         */
        fun kept(chapter: Chapter): Boolean = chapter.written && !isView(chapter)

        /**
         * The ids of the chapters that are views (2026-12): the Heavy Swarm's front page and progress chapter are written whole by the app from the campaign's state — ratings, "Not ready" — and are
         * never a kept chapter, so they never travel in an export (kai: "kept chapters only: no drafts, no progress chapter"). The ids
         * themselves and never the `swarm-` they begin with: the person's own "Swarm of Herons" begins so too (B419).
         * A new view's id stands here in a build before any build writes it, or an older one would export it.
         */
        val VIEWS: Set<String> = setOf("swarm-regional", "swarm-progress")

        /** Whether [chapter] is a view the app writes ([VIEWS]): shown in the reader, never exported. */
        fun isView(chapter: Chapter): Boolean = chapter.id in VIEWS

        /** [book] as an export carries it: its [kept] chapters only. */
        fun forExport(book: GuideBook, kept: (Chapter) -> Boolean = ::kept): GuideBook =
            book.copy(chapters = book.chapters.filter(kept), writingStyle = "")

        /** "Where it breaks" as an id: lower case, words joined by dashes. */
        fun slug(text: String): String =
            text.lowercase().map { if (it.isLetterOrDigit()) it else '-' }.joinToString("").split('-').filter { it.isNotEmpty() }.joinToString("-").take(40)
    }
}

/** A reader-initiated external link. Imported guides cannot launch applications or local files. */
@Serializable
data class GuideLink(val label: String, val url: String) {
    private val host: String get() = url.drop(8).takeWhile { it !in "/?#" }

    val safe: Boolean get() {
        if (label.isBlank() || label.length > 80 || label.any { it.isISOControl() }) return false
        if (url.length > 2048 || !url.startsWith("https://", ignoreCase = true)) return false
        if (url.any { it.isWhitespace() || it.isISOControl() || it in "\\\"<>" }) return false
        val name = host
        return name.length <= 253 && '.' in name && name.split('.').all { hostLabel.matches(it) }
    }

    /** A fixed, decorative 24 × 17 path. Never infer a brand from an author's label or accept arbitrary SVG. */
    val youtubeMark: String? get() = if (safe && host.lowercase() in youtubeHosts) youtubePath else null

    companion object {
        private val hostLabel = Regex("[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?")
        private val youtubeHosts = setOf(
            "youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be",
            "youtube-nocookie.com", "www.youtube-nocookie.com",
        )
        private const val youtubePath = "M12 0 C12 0 4.5 0 2.6 .5 C1.6 .8 .8 1.6 .5 2.6 C0 4.5 0 8.5 0 8.5 " +
            "C0 8.5 0 12.5 .5 14.4 C.8 15.4 1.6 16.2 2.6 16.5 C4.5 17 12 17 12 17 " +
            "C12 17 19.5 17 21.4 16.5 C22.4 16.2 23.2 15.4 23.5 14.4 C24 12.5 24 8.5 24 8.5 " +
            "C24 8.5 24 4.5 23.5 2.6 C23.2 1.6 22.4 .8 21.4 .5 C19.5 0 12 0 12 0 Z M9.6 4.9 L15.8 8.5 L9.6 12.1 Z"
    }
}

private val rasterName = Regex("""[a-zA-Z0-9][a-zA-Z0-9._ -]{0,119}\.(?:png|jpe?g|webp)""", RegexOption.IGNORE_CASE)

/**
 * One block of a section. Text blocks are words; the rest are pictures, laid out by the app from
 * their data and the deck's facts. Ai writes them as JSON, `"type"` naming the kind.
 */
@Serializable
sealed interface Block {
    val id: String

    fun withId(id: String): Block
    fun cards(): List<String> = emptyList()

    /** Words, with `[[Card]]` and `**bold**`; [label] in the margin ("Why", "In practice"). */
    @Serializable
    @SerialName("text")
    data class Text(
        val text: String,
        val label: String = "",
        override val id: String = "",
        val links: List<GuideLink> = emptyList(),
        /** A raster at the root of the guide's existing art pack, never a URL or a filesystem path. */
        val imageAsset: String = "",
        val imageAlt: String = "",
        /** One optional card print beside the introduction, resolved from the shared card library. */
        val representativeCard: String = "",
    ) : Block {
        val imageName: String? get() = imageAsset.takeIf { rasterName.matches(it) && ".." !in it }
        val representativeName: String? get() = representativeCard.trim().takeIf { it.isNotEmpty() && imageName == null }
        override fun withId(id: String) = copy(id = id)
        override fun cards() = named(text) + listOfNotNull(representativeName)
    }

    /** A lesson: the maxim in display type, the card it is about, one number that proves it. */
    @Serializable
    @SerialName("lesson")
    data class Lesson(val maxim: String, val card: String = "", val number: String = "", val label: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = listOf(card)
    }

    /** The chance to open at least one of each row's cards (or a role's), worked out: one row a big number, more a comparison. */
    @Serializable
    @SerialName("odds")
    data class Odds(val rows: List<Row>, val hand: Int = 5, val title: String = "", override val id: String = "") : Block {
        @Serializable
        data class Row(val label: String, val cards: List<String> = emptyList(), val role: String = "")

        override fun withId(id: String) = copy(id = id)
        override fun cards() = rows.flatMap { it.cards }
    }

    /** One cell per copy. "fitted" asks the app to show the builder's groups. Older readers draw role rows. */
    @Serializable
    @SerialName("cells")
    data class Cells(
        override val id: String = "",
        val layout: String = "",
        /** A small, complete list above the groups. Computed from the same cards as the rows. */
        val overview: Boolean = false,
        /** Optional explanations by exact role name or zone name. Never store another copy of the deck. */
        val captions: Map<String, String> = emptyMap(),
    ) : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = captions.values.flatMap { named(it) }
    }

    /** How the cards find each other. */
    @Serializable
    @SerialName("engine")
    data class Engine(val edges: List<ReaderGuide.Edge>, override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = edges.flatMap { listOf(it.from, it.to) }
    }

    /** A line step by step, with its choke points; [frames] draws the board after each play under it. */
    @Serializable
    @SerialName("line")
    data class Line(val line: ReaderGuide.Line, val frames: Boolean = true, override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = line.steps.flatMap { listOf(it.card) + it.stoppedBy } + line.endBoard + line.endSet
    }

    /** A line as two lanes, your turn and theirs. */
    @Serializable
    @SerialName("lanes")
    data class Lanes(val line: ReaderGuide.Line, override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = line.steps.map { it.card }
    }

    /** A field: [up] face up in the Monster Zones, [down] set. */
    @Serializable
    @SerialName("board")
    data class Board(val up: List<String> = emptyList(), val down: List<String> = emptyList(), val caption: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = up + down
    }

    /** One matchup's siding as signed counts, their key card, your plan. */
    @Serializable
    @SerialName("ledger")
    data class Ledger(val side: ReaderGuide.Side, override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = side.sideIn + side.sideOut + side.theirChoke
    }

    /** Opening hands: [hands] written out (a puzzle, with its answer), or none for sample hands dealt from the deck. */
    @Serializable
    @SerialName("hands")
    data class Hands(val hands: List<Hand> = emptyList(), override val id: String = "") : Block {
        @Serializable
        data class Hand(val cards: List<String>, val verdict: String = "", val answer: String = "")

        override fun withId(id: String) = copy(id = id)
        override fun cards() = hands.flatMap { it.cards }
    }

    @Serializable
    @SerialName("checklist")
    data class Checklist(val items: List<String>, val title: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
    }

    @Serializable
    @SerialName("table")
    data class Table(
        val header: List<String>, val rows: List<List<String>>, override val id: String = "",
        /** Optional phone illustrations follow the first cell if the table is reordered. */
        val mobileCards: Map<String, List<String>> = emptyMap(),
        /** Compare two alternatives row by row, ending with their outcomes. */
        val comparison: Boolean = false,
    ) : Block {
        override fun withId(id: String) = copy(id = id)
        fun cardsFor(row: List<String>): List<String> {
            val label = row.firstOrNull()?.takeIf { it.isNotBlank() } ?: return emptyList()
            return mobileCards[label].orEmpty().asSequence().map { it.trim() }
                .filter { it.isNotBlank() }.distinct().take(5).toList()
        }

        override fun cards(): List<String> = if (mobileCards.isEmpty() ||
            (header.size < 3 && rows.none { it.size >= 3 })) emptyList() else rows.flatMap(::cardsFor).distinct()
    }

    /** Cards as museum labels: the card, its copies, what it is for. */
    @Serializable
    @SerialName("cards")
    data class CardNotes(
        val cards: List<ReaderGuide.RoleCard>, override val id: String = "",
        /** Show two full prints side by side above their notes. */
        val comparison: Boolean = false,
    ) : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = cards.map { it.card }
    }

    /**
     * A block this build cannot read — a kind from a later version, or one written wrong — kept as the JSON it was
     * (2026-12, the guide's format): drawn as nothing, written back unchanged, so an older device never loses it.
     */
    @Serializable
    @SerialName("unknown")
    data class Unknown(val json: JsonObject) : Block {
        override val id: String get() = (json["id"] as? JsonPrimitive)?.contentOrNull.orEmpty()
        val kind: String get() = (json["type"] as? JsonPrimitive)?.contentOrNull.orEmpty()

        override fun withId(id: String) = Unknown(JsonObject(json + ("id" to JsonPrimitive(id))))
    }

    /** An aside about [card] when there is one. Keep the writer's [kind] intact in saved books. */
    @Serializable
    @SerialName("callout")
    data class Callout(val text: String, val kind: String = "tip", val card: String = "", override val id: String = "") : Block {
        /** All readers use this label. An authored title keeps its spelling, and an empty kind has no label. */
        val kindLabel: String get() = when (kind.trim().lowercase()) {
            "tip" -> "Tip"
            "misplay" -> "Common misplay"
            "ruling" -> "Ruling"
            "choke" -> "Choke point"
            "note" -> "Note"
            "warn" -> "Not ready"
            "warning" -> "Warning"
            else -> kind.trim()
        }

        override fun withId(id: String) = copy(id = id)
        override fun cards() = listOf(card) + named(text)
    }

    // ---- the textbook's blocks (2026-12, docs/guide/TEXTBOOK.md). New kinds only: an older build keeps each as Unknown. ----

    /**
     * A chart in ink (TEXTBOOK.md §3.1). Computed kinds — "copies" (at least one, against copies run), "distribution" (exactly
     * 0, 1, 2 … in a hand) and "hand" (at least one, by cards seen) — draw [GuideFacts]' numbers for [role] or [cards]; the
     * written kinds — "bars" (named values, a range each when given) and "line" (series of points) — draw the writer's
     * values, each judged by the evidence check as the percentage it is. [source] is the written kind's proof's word.
     */
    @Serializable
    @SerialName("chart")
    data class Chart(
        val kind: String = "copies",
        val title: String = "",
        val role: String = "",
        val cards: List<String> = emptyList(),
        val hand: Int = 5,
        val from: Int? = null,
        val to: Int? = null,
        val unit: String = "%",
        val x: String = "",
        val bars: List<Bar> = emptyList(),
        val series: List<Series> = emptyList(),
        val source: String = "",
        override val id: String = "",
    ) : Block {
        @Serializable
        data class Bar(val label: String, val value: Double, val low: Double? = null, val high: Double? = null)

        /** A series: its name and its points, each `[x, y]`. */
        @Serializable
        data class Series(val name: String, val points: List<List<Double>> = emptyList())

        override fun withId(id: String) = copy(id = id)
        override fun cards() = cards

        val computed: Boolean get() = kind in COMPUTED

        companion object {
            val COMPUTED = setOf("copies", "distribution", "hand")
            val WRITTEN = setOf("bars", "line")
        }
    }

    /** A formula in the book's small language ([BookMath]), numbered "(4.1)" when it has a [ref]; [words] under it. */
    @Serializable
    @SerialName("formula")
    data class Formula(val math: String, val words: String = "", val ref: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = named(words)
    }

    /**
     * A worked example (TEXTBOOK.md §3.3): [compute] names a derivation the app writes whole — "at-least-one", "none",
     * "exactly" or "at-least" (with [k]), "both" (with [other], a second role or cards) — for [role] or [cards] in [hand]
     * cards; or the writer's [steps] and [result], their numbers checked.
     */
    @Serializable
    @SerialName("worked")
    data class Worked(
        val compute: String = "",
        val title: String = "",
        val role: String = "",
        val cards: List<String> = emptyList(),
        val other: String = "",
        val otherCards: List<String> = emptyList(),
        val hand: Int = 5,
        val k: Int = 1,
        val steps: List<Step> = emptyList(),
        val result: Result? = null,
        override val id: String = "",
    ) : Block {
        @Serializable
        data class Step(val math: String = "", val words: String = "")

        @Serializable
        data class Result(val value: String, val words: String = "")

        override fun withId(id: String) = copy(id = id)
        override fun cards() = cards + otherCards + steps.flatMap { s -> named(s.words) }

        companion object {
            val COMPUTED = setOf("at-least-one", "none", "exactly", "at-least", "both")
        }
    }

    /**
     * A decision of two inputs read across and down (TEXTBOOK.md §3.4): [rows] and [cols] each a label and their heads, a
     * row of [cells] a row head — a few words each, `[[cards]]` marked.
     */
    @Serializable
    @SerialName("matrix")
    data class Matrix(val title: String = "", val rows: Axis = Axis(), val cols: Axis = Axis(), val cells: List<List<String>> = emptyList(), override val id: String = "") : Block {
        @Serializable
        data class Axis(val label: String = "", val heads: List<String> = emptyList())

        override fun withId(id: String) = copy(id = id)
        override fun cards() = cells.flatten().flatMap { named(it) }
    }

    /**
     * A table worked out from the deck when it is drawn (TEXTBOOK.md §3.5): [of] names the computation in [Lookups]
     * ("cannons": [from] and [to] bound its rows; "small-world": the routes to each of [cards]). Nothing of it is stored.
     */
    @Serializable
    @SerialName("lookup")
    data class Lookup(
        val of: String,
        val title: String = "",
        val from: Int? = null,
        val to: Int? = null,
        /** "small-world": the cards to find. */
        val cards: List<String> = emptyList(),
        override val id: String = "",
    ) : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = cards
    }

    /**
     * One board through a method, a frame at a time (TEXTBOOK.md §3.6): [of] a lookup's method the app walks from
     * [position] (clearing by [target]'s Level or Rank), or the writer's [frames].
     */
    @Serializable
    @SerialName("stepper")
    data class Stepper(
        val of: String = "",
        val title: String = "",
        val position: Position? = null,
        val target: String = "",
        val frames: List<Frame> = emptyList(),
        /** The ref of the formula the method rests on ("F + 2R = N"): its step names it by number, `[[#ref]]`. */
        val equation: String = "",
        override val id: String = "",
    ) : Block {
        /** One player's side: cards in hand (a count), the Monster Zones and the Spell & Trap Zones by card. */
        @Serializable
        data class Side(val hand: Int = 0, val monsters: List<String> = emptyList(), val spells: List<String> = emptyList()) {
            val field: Int get() = monsters.size + spells.size
        }

        @Serializable
        data class Position(val you: Side = Side(), val them: Side = Side())

        /**
         * A frame: its [words] and [math] (formulas, one a line), the board when it changed ([you], [them]), cards shown apart
         * ([cards], as from the Extra Deck) and the cards it is about ([lit], marked New).
         */
        @Serializable
        data class Frame(
            val words: String = "",
            val math: String = "",
            val you: Side? = null,
            val them: Side? = null,
            val cards: List<String> = emptyList(),
            val lit: List<String> = emptyList(),
        )

        override fun withId(id: String) = copy(id = id)
        override fun cards() = listOfNotNull(position?.you, position?.them).flatMap { it.monsters + it.spells } + target +
            frames.flatMap { f -> listOfNotNull(f.you, f.them).flatMap { it.monsters + it.spells } + f.cards + f.lit + named(f.words) }
    }

    // ---- the argument (TEXTBOOK.md §3.7, §3.8) -------------------------------------------------------------------------

    /**
     * A claim argued (TEXTBOOK.md §3.7): the thesis, a strength or a weakness — the [claim], how it works ([mechanism]), the
     * [evidence], and what follows for the player ([consequence]).
     */
    @Serializable
    @SerialName("claim")
    data class Claim(
        val claim: String,
        val kind: String = "strength",
        val mechanism: String = "",
        val evidence: String = "",
        val consequence: String = "",
        override val id: String = "",
    ) : Block {
        val kindLabel: String get() = kind.trim().lowercase().takeIf { it in KINDS }
            ?.replaceFirstChar { it.uppercase() } ?: kind.trim()

        override fun withId(id: String) = copy(id = id)
        override fun cards() = listOf(claim, mechanism, evidence, consequence).flatMap { named(it) }

        companion object {
            val KINDS = listOf("thesis", "strength", "weakness")
        }
    }

    /**
     * The theory of a card and its count (TEXTBOOK.md §3.8): why the [card] is here, why [copies] and not one fewer or more
     * ([count]), and what was considered [instead]. The app draws what one copy more or fewer changes beside it.
     */
    @Serializable
    @SerialName("choice")
    data class Choice(
        val card: String,
        val copies: Int = 0,
        val why: String = "",
        val count: String = "",
        val instead: List<String> = emptyList(),
        override val id: String = "",
    ) : Block {
        override fun withId(id: String) = copy(id = id)
        override fun cards() = listOf(card) + instead + listOf(why, count).flatMap { named(it) }
    }

    // ---- the apparatus (TEXTBOOK.md §3.9): a long book read out of order ----------------------------------------------

    /** What a chapter holds, said first: on the opener when it is the chapter's first block. */
    @Serializable
    @SerialName("abstract")
    data class Abstract(val text: String, override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
    }

    /** "You should now be able to": what a reader can do after the chapter, an item a line. */
    @Serializable
    @SerialName("objectives")
    data class Objectives(val items: List<String>, val title: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
    }

    /** A term the book defines, where it first needs it; gathered in the glossary at the back, [also] its other forms. */
    @Serializable
    @SerialName("term")
    data class Term(val term: String, val definition: String, val also: List<String> = emptyList(), override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
    }

    /** The caption of the block before it, numbered "Figure 4.2" or "Table 4.2" by its place; [ref] is what `[[#ref]]` names. */
    @Serializable
    @SerialName("caption")
    data class Caption(val text: String, val ref: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
    }

    /** A note for a source or an aside, gathered at its section's end and numbered; `[[^ref]]` in words is its number. */
    @Serializable
    @SerialName("note")
    data class Note(val text: String, val ref: String = "", val source: String = "", override val id: String = "") : Block {
        override fun withId(id: String) = copy(id = id)
    }

    /**
     * A designer's visual (docs/guide/DESIGNER.md §2): [of] names a composer in code ([BookVisuals]) that lays it out when
     * drawn, from the deck — a desktop and a phone composition, filled shapes and type only — after the block it explains
     * ([explains], its id; that block stays, the standard one every reader can fall back to). [targets] are the writer's
     * choice of what to show (the Cannons' Levels or Ranks, as a lookup's [Lookup.from] and [Lookup.to] are), never a number
     * the app works out: those it reads as it draws, and stores none. A new kind: an older build keeps it as [Unknown].
     */
    @Serializable
    @SerialName("visual")
    data class Visual(
        val of: String,
        @SerialName("for") val explains: String = "",
        val targets: List<Int> = emptyList(),
        val desk: String = "",
        val phone: String = "",
        val checked: List<String> = emptyList(),
        override val id: String = "",
    ) : Block {
        override fun withId(id: String) = copy(id = id)
    }

    companion object {
        private val CARD = Regex("""\[\[([^\]]+)]]""")

        /** The cards `[[…]]` names in [text]: a reference to a figure (`[[#…]]`) or a note (`[[^…]]`) is not a card. */
        fun named(text: String): List<String> = CARD.findAll(text).map { it.groupValues[1] }.filter { !it.startsWith("#") && !it.startsWith("^") }.toList()
    }
}

/**
 * A section's blocks, read one at a time (2026-12): a shipped build decoded the book in one piece, so one block of a kind
 * it did not know made the whole book read as nothing. Here a block that does not decode is [Block.Unknown], its JSON kept,
 * and written back exactly as it came.
 */
object BlockList : KSerializer<List<Block>> {
    private val known = ListSerializer(Block.serializer())
    override val descriptor: SerialDescriptor = known.descriptor

    override fun deserialize(decoder: Decoder): List<Block> {
        val json = (decoder as? JsonDecoder) ?: return known.deserialize(decoder)
        val array = json.decodeJsonElement() as? JsonArray ?: return emptyList()
        return array.mapNotNull { e -> one(json.json, e) }
    }

    private fun one(json: Json, e: JsonElement): Block? {
        val o = e as? JsonObject ?: return null
        if ((o["type"] as? JsonPrimitive)?.contentOrNull == "unknown") return Block.Unknown(o)
        return runCatching { json.decodeFromJsonElement(Block.serializer(), o) }.getOrElse { Block.Unknown(o) }
    }

    override fun serialize(encoder: Encoder, value: List<Block>) {
        val json = (encoder as? JsonEncoder) ?: return known.serialize(encoder, value)
        json.encodeJsonElement(JsonArray(value.map { b -> if (b is Block.Unknown) b.json else json.json.encodeToJsonElement(Block.serializer(), b) }))
    }
}
