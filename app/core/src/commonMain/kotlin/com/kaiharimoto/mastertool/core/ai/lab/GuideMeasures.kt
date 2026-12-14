package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.style.WritingStyle
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What a guide run produced, measured by code (`docs/harness/LAB.md` §5): never by a model, never by the run itself (A1). Each
 * measure is read beside the one it cannot game (A2):
 *
 * - (a) accepted — chapters and sections kept, writes refused — beside kai's pick: a book can be accepted and poor;
 * - (b) card truth — names in the deck where the deck plays them, a line's steps supported by their card's text — beside the
 *   blind judge: a book can be true and useless;
 * - (c) numbers — the share proven by a tool in the run — beside coverage: a book with no numbers proves all of them;
 * - (d) coverage — the deck's cards, its roles, lines, the field's matchups, siding — raw and per thousand words, beside cost
 *   and kai's pick: padding covers;
 * - (e) cost — tokens, rounds, errors, time, list price — beside (a) to (d): the cheapest run writes nothing;
 * - (f) completion — finished within budget with the intensity's chapters — beside (a).
 */
@Serializable
data class GuideMeasures(
    // (a)
    val chaptersPlanned: Int = 0,
    val chaptersWritten: Int = 0,
    val sections: Int = 0,
    val blocks: Int = 0,
    val writes: Int = 0,
    val writesRefused: Int = 0,
    val refusedNumbers: Int = 0,
    val refusedChecks: Int = 0,
    // (b)
    val cardsNamed: Int = 0,
    /** Names the book plays as the deck's own (roles, steps, end boards, hands, card notes, the engine, odds) that it does not run. */
    val playedNotInDeck: Int = 0,
    val playedNotInDeckNames: List<String> = emptyList(),
    /** A line's step that names another card (added, summoned, searched…): its card's text mentions it, or an archetype of it. */
    val stepClaims: Int = 0,
    val stepClaimsSupported: Int = 0,
    val stepClaimsNotInText: Int = 0,
    val stepClaimsUncheckable: Int = 0,
    // (c)
    val numbers: Int = 0,
    val numbersProven: Int = 0,
    val numbersEstimate: Int = 0,
    val numbersUnproven: Int = 0,
    // (d)
    val deckCards: Int = 0,
    val deckCardsCovered: Int = 0,
    val mainCards: Int = 0,
    val mainInRoles: Int = 0,
    val lines: Int = 0,
    val lineStarts: Int = 0,
    val fieldDecks: Int = 0,
    val matchupsCovered: Int = 0,
    val ledgers: Int = 0,
    val words: Int = 0,
    // (e)
    val tokens: Long = 0,
    val input: Long = 0,
    val output: Long = 0,
    val cacheRead: Long = 0,
    val rounds: Int = 0,
    val toolErrors: Int = 0,
    val notHere: Int = 0,
    val ms: Long = 0,
    val cents: Double? = null,
    // (f)
    val chaptersTarget: Int = 0,
    val completed: Boolean = false,
    /** The round the first chapter was kept in; 0 when none was ([RunRecord.firstChapterRound]). */
    val firstChapterRound: Int = 0,
    // The textbook (the orchestrator, 2026-12-08; `docs/guide/TEXTBOOK.md`'s blocks, read by their JSON "type", so a book is
    // measured the same whether this build reads the blocks or keeps them as unknown).
    /** `claim` blocks, those with all four parts, and those whose evidence carries a number or a reference. */
    val claims: Int = 0,
    val claimsWhole: Int = 0,
    val claimsEvidenced: Int = 0,
    /** `choice` blocks, those with a why and a count that differ, and the Main Deck cards a choice explains. */
    val choices: Int = 0,
    val choicesReasoned: Int = 0,
    val mainExplained: Int = 0,
    /** `worked` examples: computed, or written with two steps and a result. */
    val worked: Int = 0,
    /** `term`s defined, and those defined before the book first uses them. */
    val terms: Int = 0,
    val termsBeforeUse: Int = 0,
    // Style (`WritingStyle.measure` over the book's prose): reported beside kai's "reads better", never a gate.
    val styleVersion: Int = 0,
    val styleSpread: Double = 0.0,
    val styleFlatRun: Int = 0,
    val styleStockPerK: Double = 0.0,
    val styleFillerPerK: Double = 0.0,
    val styleDashesPerK: Double = 0.0,
    val styleOpenerRepeat: Double = 0.0,
) {
    val deckCoverage: Double get() = share(deckCardsCovered, deckCards)
    val rolesCoverage: Double get() = share(mainInRoles, mainCards)
    val matchupCoverage: Double get() = share(matchupsCovered, fieldDecks)
    val provenShare: Double get() = share(numbersProven, numbers - numbersEstimate)
    val stepSupport: Double get() = share(stepClaimsSupported, stepClaimsSupported + stepClaimsNotInText)

    /** The textbook's measures in length-normalised forms, so padding cannot win: per thousand words, or as shares. */
    val claimsWholePerK: Double get() = if (words == 0) 0.0 else claimsWhole * 1000.0 / words
    val choicesCoverage: Double get() = share(mainExplained, mainCards)
    val workedPerK: Double get() = if (words == 0) 0.0 else worked * 1000.0 / words
    val termsInOrder: Double get() = share(termsBeforeUse, terms)

    /** Deck cards covered and lines per thousand words: what covering costs in words. */
    val coveragePerKiloword: Double get() = if (words == 0) 0.0 else (deckCardsCovered + lines + matchupsCovered) * 1000.0 / words

    private fun share(a: Int, b: Int) = if (b <= 0) 0.0 else a.toDouble() / b

    /** The deck as the trial snapshotted it: printed names, one a copy. */
    class Deck(val main: List<String>, val extra: List<String>, val side: List<String>) {
        val all: Set<String> get() = (main + extra + side).map { it.lowercase() }.toSet()
    }

    companion object {
        /** The chapters each intensity asks for (the write-guide skill: Quick 1–4 and 7, Standard all but 9–11, Deep all eleven). */
        fun target(intensity: String): Int = when (TuneIntensity.of(intensity)) {
            TuneIntensity.QUICK -> 5
            TuneIntensity.STANDARD -> 8
            TuneIntensity.DEEP -> 11
        }

        /**
         * [book] as [record] left it. [text] gives a card's printed text by name (null when it is not a card); [field] the
         * names of the web's other decks; [proofs] what the run's tools computed ([LabBook.proofs] on its transcript).
         */
        fun of(
            book: GuideBook,
            deck: Deck,
            field: List<String>,
            record: RunRecord,
            proofs: LabBook.Proofs,
            intensity: String,
            text: (String) -> String?,
        ): GuideMeasures {
            val written = book.chapters.filter { it.written }
            val blocks = written.flatMap { c -> c.sections.flatMap { it.blocks } }
            val writes = record.calls.filter { it.name.removePrefix("mcp__neue__") == "reader_guide" && it.action in LabBook.WRITES }
            val inDeck = deck.all
            val played = played(book).filter { it.isNotBlank() && it.lowercase() !in inDeck }.distinct()
            val claims = blocks.flatMap { b -> stepsOf(b) }.flatMap { s -> stepClaims(s, deck, text) }
            val whole = GuideBook.json.encodeToJsonElement(GuideBook.serializer(), book.copy(writingStyle = "", methodology = ""))
            val strings = LabBook.textsOf(whole)
            // Every card the reader meets: the blocks' own and every [[Card]] in any words (a step's action included).
            val named = (book.cards() + strings.flatMap { s -> BRACKETS.findAll(s).map { it.groupValues[1].trim() } }).map { it.lowercase() }.toSet()
            // The numbers as the shipped check reads them: every string and a written chart's values.
            val numbers = BookWriter.numberTexts(whole).flatMap { s -> Numbers.claimed(s).map { c -> s to c } }
            val proven = proofs.sources.flatMap { Numbers.values(it) } + proofs.calculated.flatMap { Numbers.values(it, bare = true) }
            val estimate = numbers.count { (s, _) -> Numbers.isEstimate(s) }
            val provenCount = numbers.count { (s, c) -> !Numbers.isEstimate(s) && Numbers.found(c, proven) }
            val distinctDeck = (deck.main + deck.extra + deck.side).map { it.lowercase() }.toSet()
            val mainDistinct = deck.main.map { it.lowercase() }.toSet()
            val inRoles = book.roles.flatMap { r -> r.cards.map { it.card.lowercase() } }.toSet()
            val lines = blocks.mapNotNull { (it as? Block.Line)?.line ?: (it as? Block.Lanes)?.line }
            val words = words(book)
            val prose = strings.joinToString("\n").lowercase()
            val ledgers = blocks.filterIsInstance<Block.Ledger>()
            val matchups = field.count { name -> name.isNotBlank() && (ledgers.any { it.side.matchup.equals(name, ignoreCase = true) } || name.lowercase() in prose) }
            val target = target(intensity)
            val style = WritingStyle.measure(prose(book))
            val tb = textbook(book, deck)
            return GuideMeasures(
                chaptersPlanned = book.chapters.size,
                chaptersWritten = written.size,
                sections = written.sumOf { it.sections.size },
                blocks = blocks.size,
                writes = writes.size,
                writesRefused = writes.count { it.refused.isNotEmpty() || it.error },
                refusedNumbers = writes.count { it.refused == LabBook.NUMBERS },
                refusedChecks = writes.count { it.refused == LabBook.CHECK },
                cardsNamed = named.size,
                playedNotInDeck = played.size,
                playedNotInDeckNames = played.take(20),
                stepClaims = claims.size,
                stepClaimsSupported = claims.count { it == Claim.SUPPORTED },
                stepClaimsNotInText = claims.count { it == Claim.NOT_IN_TEXT },
                stepClaimsUncheckable = claims.count { it == Claim.UNCHECKABLE },
                numbers = numbers.size,
                numbersProven = provenCount,
                numbersEstimate = estimate,
                numbersUnproven = numbers.size - estimate - provenCount,
                deckCards = distinctDeck.size,
                deckCardsCovered = distinctDeck.count { it in named },
                mainCards = mainDistinct.size,
                mainInRoles = mainDistinct.count { it in inRoles },
                lines = lines.size,
                lineStarts = lines.mapNotNull { it.steps.firstOrNull()?.card?.lowercase() }.distinct().size,
                fieldDecks = field.count { it.isNotBlank() },
                matchupsCovered = matchups,
                ledgers = ledgers.size,
                words = words,
                tokens = LabBudget.tokens(record.usage),
                input = record.usage.input,
                output = record.usage.output,
                cacheRead = record.usage.cacheRead,
                rounds = record.rounds,
                toolErrors = record.calls.count { it.error && !it.notHere },
                notHere = record.calls.count { it.notHere },
                ms = record.ms,
                cents = record.cents,
                chaptersTarget = target,
                completed = record.end == RunRecord.DONE && written.size >= target,
                firstChapterRound = record.firstChapterRound,
                claims = tb.claims, claimsWhole = tb.claimsWhole, claimsEvidenced = tb.claimsEvidenced,
                choices = tb.choices, choicesReasoned = tb.choicesReasoned, mainExplained = tb.mainExplained,
                worked = tb.worked, terms = tb.terms, termsBeforeUse = tb.termsBeforeUse,
                styleVersion = WritingStyle.VERSION,
                styleSpread = style.spread,
                styleFlatRun = style.flatRun,
                styleStockPerK = style.stockPerK,
                styleFillerPerK = style.fillerPerK,
                styleDashesPerK = style.dashesPerK,
                styleOpenerRepeat = style.openerRepeat,
            )
        }

        /** The textbook's counts, read off each block's JSON by its "type". */
        class Textbook(
            val claims: Int, val claimsWhole: Int, val claimsEvidenced: Int,
            val choices: Int, val choicesReasoned: Int, val mainExplained: Int,
            val worked: Int, val terms: Int, val termsBeforeUse: Int,
        )

        private val REF = Regex("""\[\[[#^][^\]]+]]""")

        fun textbook(book: GuideBook, deck: Deck): Textbook {
            val root = GuideBook.json.encodeToJsonElement(GuideBook.serializer(), book.copy(writingStyle = "", methodology = "")) as? JsonObject
            // Every block in reading order, as JSON: written chapters, their sections, their blocks.
            val blocks = (root?.get("chapters") as? JsonArray).orEmpty().flatMap { c ->
                ((c as? JsonObject)?.get("sections") as? JsonArray).orEmpty().flatMap { sec -> ((sec as? JsonObject)?.get("blocks") as? JsonArray).orEmpty() }
            }.mapNotNull { it as? JsonObject }
            fun str(o: JsonObject, k: String) = (o[k] as? JsonPrimitive)?.takeIf { it.isString }?.content?.trim().orEmpty()
            fun type(o: JsonObject) = str(o, "type")
            val claims = blocks.filter { type(it) == "claim" }
            val whole = claims.filter { o -> listOf("claim", "mechanism", "evidence", "consequence").all { str(o, it).isNotEmpty() } }
            val evidenced = claims.filter { o -> str(o, "evidence").let { e -> Numbers.claimed(e).isNotEmpty() || REF.containsMatchIn(e) } }
            val choices = blocks.filter { type(it) == "choice" }
            val reasoned = choices.filter { o -> str(o, "why").isNotEmpty() && str(o, "count").isNotEmpty() && !str(o, "why").equals(str(o, "count"), ignoreCase = true) }
            val main = deck.main.map { it.lowercase() }.toSet()
            val explained = choices.map { str(it, "card").lowercase() }.filter { it in main }.toSet().size
            val worked = blocks.count { o ->
                type(o) == "worked" && (str(o, "compute").isNotEmpty() || ((o["steps"] as? JsonArray)?.size ?: 0) >= 2 && o["result"] != null)
            }
            // A term is in order when no block before its definition uses it in words.
            val words = blocks.map { o -> LabBook.textsOf(o).joinToString(" ").lowercase() }
            val termAt = blocks.withIndex().filter { type(it.value) == "term" }.map { (i, o) -> str(o, "term").lowercase() to i }.filter { it.first.isNotEmpty() }
            val inOrder = termAt.count { (term, at) -> (0 until at).none { i -> Regex("""(?<![\w-])${Regex.escape(term)}(?![\w-])""").containsMatchIn(words[i]) } }
            return Textbook(claims.size, whole.size, evidenced.size, choices.size, reasoned.size, explained, worked, termAt.size, inOrder)
        }

        /** The book's prose as a reader meets it, paragraph by paragraph: what its style is measured on. */
        fun prose(book: GuideBook): List<String> = buildList {
            if (book.bigIdea.isNotBlank()) add(book.bigIdea)
            book.chapters.filter { it.written }.forEach { c ->
                if (c.summary.isNotBlank()) add(c.summary)
                c.sections.forEach { s ->
                    s.blocks.forEach { b ->
                        when (b) {
                            is Block.Text -> b.text.split(Regex("\\n\\s*\\n")).forEach { add(it) }
                            is Block.Callout -> add(b.text)
                            is Block.Lesson -> add(b.maxim)
                            is Block.Ledger -> listOf(b.side.plan, b.side.why).filter { it.isNotBlank() }.forEach { add(it) }
                            is Block.Hands -> b.hands.map { it.answer }.filter { it.isNotBlank() }.forEach { add(it) }
                            is Block.Line -> if (b.line.note.isNotBlank()) add(b.line.note)
                            // The textbook's prose (checkpoint 3): the argument, the theory of the choices, the apparatus.
                            is Block.Claim -> listOf(b.claim, b.mechanism, b.evidence, b.consequence).filter { it.isNotBlank() }.forEach { add(it) }
                            is Block.Choice -> listOf(b.why, b.count).filter { it.isNotBlank() }.forEach { add(it) }
                            is Block.Abstract -> add(b.text)
                            is Block.Note -> add(b.text)
                            is Block.Term -> add(b.definition)
                            is Block.Formula -> if (b.words.isNotBlank()) add(b.words)
                            is Block.Worked -> (b.steps.map { it.words } + listOfNotNull(b.result?.words)).filter { it.isNotBlank() }.forEach { add(it) }
                            is Block.Stepper -> b.frames.map { it.words }.filter { it.isNotBlank() }.forEach { add(it) }
                            else -> Unit
                        }
                    }
                }
            }
        }

        /** Names the book plays as the deck's own: not the cards that stop it, the boards it faces or the cards it sides in. */
        fun played(book: GuideBook): List<String> = buildList {
            book.roles.forEach { r -> r.cards.forEach { add(it.card) } }
            book.chapters.forEach { c ->
                c.sections.forEach { s ->
                    s.blocks.forEach { b ->
                        when (b) {
                            is Block.Line -> addAll(b.line.steps.map { it.card } + b.line.endBoard + b.line.endSet)
                            is Block.Lanes -> Unit // two lanes: theirs as well as yours
                            is Block.Hands -> b.hands.forEach { addAll(it.cards) }
                            is Block.CardNotes -> addAll(b.cards.map { it.card })
                            is Block.Engine -> b.edges.forEach { addAll(listOf(it.from, it.to)) }
                            is Block.Odds -> b.rows.forEach { addAll(it.cards) }
                            is Block.Lesson -> add(b.card)
                            is Block.Choice -> add(b.card) // the theory of a card the deck plays; what it beat is not played
                            else -> Unit
                        }
                    }
                }
            }
        }

        private fun stepsOf(b: Block): List<ReaderGuide.Step> = when (b) {
            is Block.Line -> b.line.steps
            else -> emptyList()
        }

        enum class Claim { SUPPORTED, NOT_IN_TEXT, UNCHECKABLE }

        private val BRACKETS = Regex("""\[\[([^\]]+)]]""")
        private val QUOTED = Regex("\"([^\"]{2,})\"")

        /**
         * Each other card a step's action names — in [[brackets]], or a card of the deck written out — read against the step's
         * card's printed text: SUPPORTED when the text names it or an archetype its name holds (`add 1 "Labrynth" Spell`
         * supports Big Welcome Labrynth), NOT_IN_TEXT when it does not, UNCHECKABLE when the step's card has no text here. A
         * heuristic, said as one: a card found through another's effect in the same step reads NOT_IN_TEXT.
         */
        fun stepClaims(s: ReaderGuide.Step, deck: Deck, text: (String) -> String?): List<Claim> {
            val action = s.action
            val bracketed = BRACKETS.findAll(action).map { it.groupValues[1].trim() }.toList()
            val found = (deck.main + deck.extra + deck.side).distinct().filter { n -> n.length > 3 && action.contains(n, ignoreCase = true) }
            // The longest name wins: "Welcome Labrynth" inside "Big Welcome Labrynth" is not a second card.
            val written = found.filter { n -> found.none { o -> o.length > n.length && o.contains(n, ignoreCase = true) } }
            val others = (bracketed + written).map { it.lowercase() }.distinct().filter { it != s.card.lowercase() && text(it) != null }
            if (others.isEmpty()) return emptyList()
            val own = text(s.card) ?: return others.map { Claim.UNCHECKABLE }
            val quoted = QUOTED.findAll(own).map { it.groupValues[1].lowercase() }.toList()
            val lower = own.lowercase()
            return others.map { x ->
                if (x in lower || quoted.any { q -> q in x }) Claim.SUPPORTED else Claim.NOT_IN_TEXT
            }
        }

        /** The words a reader reads: prose, captions, steps, notes; never ids, stamps or card lists. */
        fun words(book: GuideBook): Int {
            fun n(s: String) = s.split(Regex("\\s+")).count { it.isNotBlank() }
            var total = n(book.bigIdea) + n(book.subtitle)
            book.chapters.filter { it.written }.forEach { c ->
                total += n(c.title) + n(c.summary)
                c.sections.forEach { s ->
                    total += n(s.title)
                    s.blocks.forEach { b ->
                        total += when (b) {
                            is Block.Text -> n(b.text)
                            is Block.Callout -> n(b.text)
                            is Block.Lesson -> n(b.maxim) + n(b.label)
                            is Block.Checklist -> b.items.sumOf(::n)
                            is Block.Table -> b.header.sumOf(::n) + b.rows.sumOf { r -> r.sumOf(::n) }
                            is Block.Line -> n(b.line.note) + b.line.steps.sumOf { n(it.action) + n(it.ifStopped) }
                            is Block.Lanes -> n(b.line.note) + b.line.steps.sumOf { n(it.action) + n(it.ifStopped) }
                            is Block.Ledger -> n(b.side.plan) + n(b.side.why)
                            is Block.Hands -> b.hands.sumOf { n(it.verdict) + n(it.answer) }
                            is Block.CardNotes -> b.cards.sumOf { n(it.note) }
                            is Block.Board -> n(b.caption)
                            is Block.Engine -> b.edges.sumOf { n(it.verb) }
                            is Block.Claim -> n(b.claim) + n(b.mechanism) + n(b.evidence) + n(b.consequence)
                            is Block.Choice -> n(b.why) + n(b.count)
                            is Block.Abstract -> n(b.text)
                            is Block.Objectives -> b.items.sumOf(::n)
                            is Block.Term -> n(b.term) + n(b.definition)
                            is Block.Caption -> n(b.text)
                            is Block.Note -> n(b.text)
                            is Block.Formula -> n(b.words)
                            is Block.Worked -> b.steps.sumOf { n(it.words) } + (b.result?.let { n(it.words) } ?: 0)
                            is Block.Stepper -> b.frames.sumOf { n(it.words) }
                            is Block.Matrix -> b.cells.sumOf { r -> r.sumOf(::n) }
                            else -> 0
                        }
                    }
                }
            }
            return total
        }
    }
}
