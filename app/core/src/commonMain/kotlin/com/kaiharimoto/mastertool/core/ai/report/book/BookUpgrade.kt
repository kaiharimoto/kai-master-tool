package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * The upgrade pass, planned and never written (the orchestrator, 2026-12-08). The chapters a crew wrote with the blocks of
 * the day ("Start here", "Why this deck is good", "Strengths and weaknesses", "The theory of the card choices", "The math",
 * and the Cannons chapter) are read for what the textbook's blocks would add to them. Chapters are found by their titles and
 * named by section and block id, **never by position**: chapters move, and a plan made against a place would land
 * somewhere else.
 *
 * The plan is additive. No block is taken out, and every word the chapter holds stays where it is: a new block sits beside
 * the words it is drawn from, and says which of them it repeats. Where a new block would need words nobody has written yet
 * (a claim's evidence, a choice's count), the plan says so instead of inventing them, because `BookWriter` refuses those
 * blocks without them. Pure: [plan] reads a book and returns words.
 */
object BookUpgrade {
    /** The six chapters written on 2026-12-07, by the titles the crew gave them. */
    val TEXTBOOK_TITLES: List<String> = listOf(
        "Start here",
        "Why this deck is good",
        "Strengths and weaknesses",
        "The theory of the card choices",
        "The math",
        "Simultaneous Equation Cannons",
    )

    /** One block the upgrade would add: after [after] (a block id, or the section's id for its start), as [kind]. */
    data class Step(val section: String, val after: String, val kind: String, val what: String, val needs: String = "")

    /** What one asked-for title found, and what it would gain. [words] is every word the chapter holds now, all kept. */
    data class ChapterPlan(val asked: String, val id: String?, val title: String?, val steps: List<Step>, val words: Int)

    /**
     * The chapter [title] names: the same title, ignoring case and punctuation; else the one whose title holds the asked
     * words or is held by them; else the one sharing at least half the asked words. An id works too. Null when none does.
     */
    fun find(book: GuideBook, title: String): GuideBook.Chapter? {
        if (title.isBlank()) return null
        book.chapters.firstOrNull { it.id == title }?.let { return it }
        book.chapters.firstOrNull { it.title.trim().equals(title.trim(), ignoreCase = true) }?.let { return it }
        // Words in Latin letters from here on: a title that has none holds, and is held by, every other (B22).
        val asked = norm(title)
        if (asked.isEmpty()) return null
        book.chapters.firstOrNull { norm(it.title) == asked }?.let { return it }
        book.chapters.firstOrNull { c -> norm(c.title).let { it.isNotEmpty() && (it.contains(asked) || asked.contains(it)) } }?.let { return it }
        val words = asked.split(' ').filter { it.length > 2 }.toSet()
        if (words.isEmpty()) return null
        return book.chapters.map { c -> c to norm(c.title).split(' ').count { it in words } }
            .filter { (_, n) -> n * 2 >= words.size }
            .maxByOrNull { it.second }?.first
    }

    /** The plan for each of [titles] in [book] (its ids filled the way the app fills them). */
    fun plan(book: GuideBook, titles: List<String> = TEXTBOOK_TITLES): List<ChapterPlan> {
        val withIds = book.withIds()
        return titles.map { asked ->
            val c = find(withIds, asked)
            if (c == null) ChapterPlan(asked, null, null, emptyList(), 0)
            else ChapterPlan(asked, c.id, c.title, steps(withIds, c), words(c))
        }
    }

    /** The plan in words, as `reader_guide` plan_upgrade answers it: nothing is written. */
    fun words(plans: List<ChapterPlan>): String = buildString {
        appendLine("The upgrade, planned: nothing is written. Every block stays, and every word stays where it is; each new block sits after the one named.")
        plans.forEach { p ->
            appendLine()
            if (p.id == null) {
                appendLine("\"${p.asked}\": no chapter by that title.")
                return@forEach
            }
            appendLine("\"${p.title}\" (chapter ${p.id}), ${p.words} words, all kept." + if (p.steps.isEmpty()) " Nothing to add." else " Would gain:")
            p.steps.forEach { s ->
                appendLine("- after ${s.after}: ${s.kind}. ${s.what}" + if (s.needs.isNotEmpty()) " Needs: ${s.needs}" else "")
            }
        }
    }.trimEnd()

    private fun steps(book: GuideBook, c: GuideBook.Chapter): List<Step> = buildList {
        val all = c.sections.flatMap { s -> s.blocks.map { s to it } }
        val kinds = all.map { it.second }
        val title = norm(c.title)
        val arguing = "why" in title || "strength" in title || "weak" in title || "good" in title
        val choosing = "choice" in title || ("card" in title && "theory" in title)
        val maths = Regex("""\bmath""").containsMatchIn(title) || "odds" in title || "ratio" in title
        val cannons = "cannons" in title || "equation" in title
        val first = c.sections.firstOrNull()

        // The chapter's opening and closing furniture, from words it already has.
        if (first != null && kinds.none { it is Block.Abstract }) {
            if (c.summary.isBlank()) add(Step(first.id, first.id, "abstract", "Says in a sentence or two what the chapter teaches.", "the words: the chapter has no summary to start from."))
            else add(Step(first.id, first.id, "abstract", "Says in a sentence or two what the chapter teaches, starting from its summary: \"${c.summary.take(80)}\""))
        }
        all.forEach { (s, b) ->
            when (b) {
                is Block.Table -> addAll(fromTable(s, b, arguing, choosing, cannons))
                is Block.CardNotes -> if (choosing) b.cards.forEach { rc ->
                    add(Step(s.id, b.id, "choice", "[[${rc.card}]] ×${rc.copies.takeIf { it > 0 } ?: "?"}: its note becomes why it is here; the deck's odds for one copy fewer or more are drawn by the app.", "the reason for its count, which the note does not give."))
                }
                is Block.Odds -> b.rows.forEach { r ->
                    val what = r.role.ifBlank { r.cards.joinToString(" or ").ifBlank { r.label } }
                    add(Step(s.id, b.id, "chart", "\"${r.label}\" by cards seen, five to ten (kind hand${if (r.role.isNotBlank()) ", role ${r.role}" else ""}): the odds block's number, drawn for every hand size, computed by the app.", ""))
                    if (maths) add(Step(s.id, b.id, "worked", "The sum behind \"${r.label}\" step by step (compute at-least-one, $what): the same number, shown worked.", ""))
                }
                is Block.Text -> addAll(fromText(s, b, arguing, maths && kinds.none { it is Block.Odds }, maths, cannons))
                else -> Unit
            }
        }
        fun planned(kind: String) = any { it.kind == kind }
        if (arguing && kinds.none { it is Block.Claim && it.kind == "thesis" }) {
            first?.let { add(Step(it.id, it.blocks.firstOrNull()?.id ?: it.id, "claim (thesis)", "The chapter's case in one sentence, with how it works, what shows it and what it means at the table.", "the thesis itself, if no sentence in the chapter states it; its evidence must be a number the facts give or a figure.")) }
        }
        if (maths) {
            if (kinds.none { it is Block.Formula } && !planned("formula")) first?.let { add(Step(it.id, it.blocks.firstOrNull()?.id ?: it.id, "formula", "P(at least one) = 1 − C(D − c, h) / C(D, h), numbered only if the text refers to it.", "")) }
            if (kinds.none { it is Block.Chart && it.kind == "copies" }) first?.let { add(Step(it.id, it.blocks.lastOrNull()?.id ?: it.id, "chart (copies)", "For the deck's key card: one copy to three (its limit on the list in force), what each copy adds.", "")) }
            if (kinds.none { it is Block.Chart && it.kind == "distribution" }) first?.let { add(Step(it.id, it.blocks.lastOrNull()?.id ?: it.id, "chart (distribution)", "How many of a role a hand holds, nought to five: the shape behind \"at least one\".", "")) }
        }
        if (cannons && first != null) {
            val last = c.sections.last()
            if (kinds.none { it is Block.Formula } && !planned("formula")) add(Step(last.id, first?.blocks?.lastOrNull()?.id ?: last.id, "formula", "F + 2R = N and F + R = T, then R = N − T and F = 2T − N, the step between them in words.", ""))
            if (kinds.none { it is Block.Lookup && it.of == Lookups.CANNONS } && !planned("lookup (cannons)")) add(Step(last.id, last.blocks.lastOrNull()?.id ?: last.id, "lookup (cannons)", "Every total from this Extra Deck: the Fusion's Level by the Rank of the two Xyz, a total no pair makes said in words.", ""))
            if (kinds.none { it is Block.Stepper }) add(Step(last.id, last.blocks.lastOrNull()?.id ?: last.id, "stepper", "One board worked through a frame at a time: count, read the table, check the second payment, the board after.", "a board: the cards in each hand and on each field, and the monster to clear."))
        }
        if (kinds.none { it is Block.Objectives }) {
            val last = c.sections.lastOrNull()
            if (last != null) add(Step(last.id, last.blocks.lastOrNull()?.id ?: last.id, "objectives", "What a reader can now do, a line each.", "the lines: they are a promise about this chapter, so the writer says them."))
        }
    }

    private fun fromTable(s: GuideBook.Section, b: Block.Table, arguing: Boolean, choosing: Boolean, cannons: Boolean): List<Step> {
        val head = b.header.map { norm(it) }
        fun col(vararg names: String) = head.indexOfFirst { h -> names.any { it in h } }
        val card = col("card", "name")
        val copies = col("copies", "count", "run", "number")
        return when {
            card >= 0 && (choosing || copies >= 0) -> b.rows.map { row ->
                val n = row.getOrNull(copies)?.filter(Char::isDigit)?.toIntOrNull()
                val rest = row.indices.filter { it != card && it != copies }.joinToString(" / ") { b.header.getOrNull(it).orEmpty() }
                Step(s.id, b.id, "choice", "[[${row.getOrNull(card).orEmpty()}]]${n?.let { " ×$it" }.orEmpty()}: the row's ${rest.ifBlank { "words" }} become why it is here; the table stays.", if (head.none { "why" in it || "count" in it || "reason" in it }) "the reason for its count." else "")
            }
            arguing && head.any { "strength" in it || "weak" in it } -> b.rows.map { row ->
                val k = if (head.firstOrNull()?.let { "weak" in it } == true) "weakness" else "strength"
                Step(s.id, b.id, "claim ($k)", "\"${row.firstOrNull().orEmpty().take(70)}\" as the claim, the rest of the row as how it works; the table stays.", "what shows it (a number the facts give, or a figure) and what it means at the table.")
            }
            cannons && head.any { "rank" in it || "level" in it } ->
                listOf(Step(s.id, b.id, "lookup (cannons)", "The same table computed from this Extra Deck, every total from five to fifteen; the written one stays, to compare and keep or take out.", ""))
            head.size >= 3 && b.rows.isNotEmpty() && b.rows.all { r -> r.drop(1).all { cell -> cell.isBlank() || cell.any(Char::isDigit) } } ->
                listOf(Step(s.id, b.id, "matrix", "Its numbers as a grid with labelled rows and columns, the numbers checked as the book's are.", ""))
            else -> emptyList()
        }
    }

    /** [work]: a number here is worked in its own block (the chapter's odds blocks give theirs, so a sentence does not). */
    private fun fromText(s: GuideBook.Section, b: Block.Text, arguing: Boolean, work: Boolean, maths: Boolean, cannons: Boolean): List<Step> = buildList {
        val t = b.text
        val label = norm(b.label)
        val opener = t.trimStart().substringBefore(' ').lowercase().trim(':', ',', '.')
        if (arguing && (label in setOf("strength", "weakness", "why") || opener in setOf("strength", "weakness"))) {
            val k = if ("weak" in label || opener == "weakness") "weakness" else "strength"
            add(Step(s.id, b.id, "claim ($k)", "\"${firstSentence(t).take(80)}\" as the claim, the rest of the paragraph as how it works; the paragraph stays.", "what shows it and what it means at the table, if the paragraph does not say."))
        }
        val odds = Regex("""\d+(\.\d+)?\s?%""").findAll(t).map { it.value }.toList()
        if (odds.isNotEmpty() && (!maths || work) && (maths || Regex("""at least|open|hand|draw""", RegexOption.IGNORE_CASE).containsMatchIn(t))) {
            add(Step(s.id, b.id, if (maths) "worked" else "chart", "${odds.distinct().take(3).joinToString()} said here, ${if (maths) "worked step by step from the deck" else "drawn for every hand size"} by the app; the sentence stays.", ""))
        }
        if (cannons && Regex("""F\s*\+\s*2R|2R\s*\+\s*F|Rank.*Level|Level.*Rank""").containsMatchIn(t)) {
            add(Step(s.id, b.id, "formula", "The sum this paragraph describes, set as an equation the text can refer to.", ""))
        }
    }

    private fun firstSentence(t: String): String = t.trim().split(Regex("""(?<=[.!?])\s+""")).first()

    /** Every word the chapter holds: its summary, titles, prose and table cells. */
    private fun words(c: GuideBook.Chapter): Int {
        val texts = BookProse.paragraphs(c) + c.sections.map { it.title } +
            c.sections.flatMap { s -> s.blocks.filterIsInstance<Block.Table>().flatMap { it.header + it.rows.flatten() } }
        return texts.sumOf { p -> p.split(Regex("""\s+""")).count { w -> w.any(Char::isLetterOrDigit) } }
    }

    private fun norm(s: String): String = s.lowercase().replace(Regex("""[^a-z0-9]+"""), " ").trim()
}
