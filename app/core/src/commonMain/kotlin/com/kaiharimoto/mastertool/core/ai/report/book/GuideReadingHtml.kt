package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.attr
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.esc
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

/**
 * Reading layout B. The chapter article is the cover link's target and each title retains its
 * book id for deep links. Unlike the fixed pages, these words reflow, select and search as text.
 * The caller supplies the same chapter selection for the contents and the body.
 */
object GuideReadingHtml {
    fun render(
        book: GuideBook,
        deck: List<String>?,
        notes: BookNotes = BookNotes(),
        art: (String) -> String? = { null },
        extra: List<String>? = null,
        marks: BookMarks = BookMarks.NONE,
        side: List<String>? = null,
        kind: CardKind? = null,
        back: String? = null,
        links: GuideCardLinks? = null,
        imageBytes: (String) -> ByteArray? = { null },
        fit: GuideDeckFit? = null,
    ): String = Reader(book.withIds(), deck, notes, GuideCardArt(art, marks, back, links), extra, marks, side, kind ?: guessKind(book), imageBytes, fit).render()

    /** A home's own words as the reading sets a line: names and references read, emphasis kept. With no pictures, whose library is the reading's. */
    fun line(book: GuideBook, text: String, marks: BookMarks, links: GuideCardLinks?): String =
        Reader(book.withIds(), null, BookNotes(), GuideCardArt({ null }, marks, null, links), null, marks, null, guessKind(book), { null }, null).inline(text)

    private const val DOT = "<span class=\"dot\"> · </span>"
    private val LIST = Regex("""^\s*(-|\d+\.)\s+(.+)""")
    private val CUE = Regex("""^\*\*([^*\r\n]+:)\*\*(?=.)""")
    private val EMPHASIS = Regex("""\*\*([^*\n]+)\*\*|\*([^*\n]+)\*""")
    private val NAME = Regex("""\[\[([^\]\n]+)]]""")
    private val SET = Regex("""\bSet\b""")

    private class Reader(
        val book: GuideBook,
        val deck: List<String>?,
        val notes: BookNotes,
        val art: GuideCardArt,
        val extra: List<String>?,
        val marks: BookMarks,
        val side: List<String>?,
        val kind: CardKind,
        val imageBytes: (String) -> ByteArray?,
        val fit: GuideDeckFit?,
    ) {
        // Repeated references in an imported guide must not expand beyond the artwork pack's decoded budget.
        private var remainingImageBytes = 40 * 1024 * 1024
        private val refs = BookRefs(book, namedChapters = true)
        private val facts by lazy { GuideFacts.of(book.roles, deck) }
        private val copies by lazy {
            deck?.groupingBy { it.lowercase() }?.eachCount()
                ?: book.roles.flatMap { it.cards }.associate { it.card.lowercase() to it.copies.coerceAtLeast(1) }
        }
        private val cannons by lazy { Lookups.Cannons.of(extra.orEmpty(), marks::statsOf) }

        fun render(): String = buildString {
            append("<div class=\"cg-reader new b\">")
            book.chapters.forEachIndexed { i, chapter ->
                val n = i + 1
                val id = "d-${attr(chapter.id)}"
                append("<article class=\"cg-chapter\" id=\"chapter-$n\" aria-labelledby=\"$id\">")
                if (chapter.part.isNotBlank() && chapter.part != book.chapters.getOrNull(i - 1)?.part) {
                    append("<div class=\"guide-part\">${esc(chapter.part)}</div>")
                }
                append("<header class=\"cg-heading\"><span class=\"cg-num\" aria-label=\"Chapter $n\">")
                append(n.toString().padStart(2, '0'))
                append("</span><h2 id=\"$id\">${inline(chapter.title)}</h2></header>")
                if (chapter.summary.isNotBlank()) append("<p class=\"cg-summary\">${inline(chapter.summary)}</p>")
                chapter.sections.forEach { section ->
                    append("<section class=\"cg-section\"><h3 id=\"d-${attr(section.id)}\">${inline(section.title)}</h3>")
                    val endnotes = section.blocks.filterIsInstance<Block.Note>()
                    val body = section.blocks.filterNot { it is Block.Note }
                    // Keep document order for phones, print, assistive technology and card references. One aside
                    // can share the height of the prose. A standalone ruling needs the full text measure.
                    val margin = if (body.any { it is Block.Text } &&
                        body.none { it is Block.Cells || it is Block.Text && (it.imageName != null || it.representativeName != null) }) {
                        body.indexOfFirst { it is Block.Callout }
                    } else -1
                    body.forEachIndexed { index, item ->
                        append(block(item, marginRows = if (index == margin) body.size - 1 else 0))
                    }
                    endnotes.firstOrNull()?.let { append("<span id=\"d-${attr(it.id)}/notes\"></span>") }
                    endnotes.forEach { append(block(it)) }
                    append("</section>")
                }
                append("</article>")
            }
            if (refs.hasGlossary || book.sources.isNotEmpty() || book.methodology.isNotBlank()) {
                append("<footer class=\"cg-back\">")
                if (refs.hasGlossary) append(glossary())
                if (book.sources.isNotEmpty()) {
                    append("<section class=\"cg-section\"><h3>Sources</h3><div class=\"cg-block\"><ul>")
                    book.sources.forEach { append("<li>${inline(it)}</li>") }
                    append("</ul></div></section>")
                }
                append(GuideMethodologyHtml.section(book))
                append("</footer>")
            }
            append(art.library())
            append("</div>")
        }

        private fun glossary(): String = buildString {
            append("<section class=\"cg-section\"><h3 id=\"d-${BookFlow.GLOSSARY}\">Glossary</h3>")
            val definitions = refs.terms.map { GuideBook.slug(it.term) }.toSet()
            val words = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Text>()
                .joinToString("\n") { BookGlossary.marked(it.text) }.lowercase()
            val entries = refs.terms.map { it.term to it.definition } + BookGlossary.terms.mapNotNull { t ->
                if (GuideBook.slug(t.name) in definitions || t.names.none { "[[${it.lowercase()}]]" in words }) null
                else BookGlossary.definitions[t.id]?.let { t.name to it }
            }
            entries.distinctBy { GuideBook.slug(it.first) }.sortedBy { it.first.lowercase() }.forEach { (name, definition) ->
                val anchor = attr(BookRefs.glossaryId(GuideBook.slug(name)))
                append("<div class=\"cg-block\" id=\"d-$anchor\"><h4>${esc(name)}</h4>${prose(definition)}</div>")
            }
            append("</section>")
        }

        // Parse only the book's emphasis and [[names]]. Neither authored text nor a name becomes HTML.
        private fun names(text: String, words: (String) -> String = { esc(it) }): String = buildString {
            var start = 0
            NAME.findAll(text).forEach { match ->
                append(words(text.substring(start, match.range.first)))
                val name = match.groupValues[1]
                val link = if (name.startsWith(BookRefs.TERM) && '|' !in name) null else refs.link(name)
                when {
                    link != null -> append("<a href=\"#d-${attr(link.second)}\">${esc(link.first)}</a>")
                    name.startsWith('#') || name.startsWith('^') -> append(esc(match.value))
                    else -> append("<span class=\"cg-card\">${art.named(name)}</span>")
                }
                start = match.range.last + 1
            }
            append(words(text.substring(start)))
        }

        fun inline(text: String, body: Boolean = false): String = buildString {
            // The first Set action takes a card back. Skip headings, labels, references and printed names.
            var markSet = body && marks.marksTerms
            fun words(run: String): String {
                val match = if (markSet) SET.find(run) else null
                if (match == null) return art.words(run)
                markSet = false
                return art.words(run.take(match.range.first)) + art.setMark() + art.words(run.drop(match.range.first))
            }
            var start = 0
            EMPHASIS.findAll(text).forEach { match ->
                append(names(text.substring(start, match.range.first), ::words))
                val bold = match.groupValues[1]
                if (bold.isNotEmpty()) append("<strong>${names(bold, ::words)}</strong>")
                else append("<em>${names(match.groupValues[2], ::words)}</em>")
                start = match.range.last + 1
            }
            append(names(text.substring(start), ::words))
        }

        /** Group consecutive list lines. A lead-in belongs beside its explanation on desktop. */
        private fun prose(text: String, labels: Boolean = false): String = buildString {
            var tag = ""
            val lines = mutableListOf<String>()
            fun flush() {
                if (lines.isEmpty()) return
                append("<$tag>")
                if (tag == "p") {
                    val cue = if (labels) CUE.find(lines[0]) else null
                    if (cue != null) {
                        append("<strong class=\"cue\">${names(cue.groupValues[1])}</strong><span class=\"explanation\">")
                        lines[0] = lines[0].drop(cue.value.length)
                    }
                    append(inline(lines.joinToString("\n"), body = true).replace("\n", "<br>"))
                    if (cue != null) append("</span>")
                } else lines.forEach { append("<li>${inline(it, body = true)}</li>") }
                append("</$tag>")
                lines.clear()
            }
            text.trim().lineSequence().forEach { line ->
                if (line.isBlank()) flush() else {
                    val item = LIST.matchEntire(line)
                    val next = when (item?.groupValues?.get(1)) { null -> "p"; "-" -> "ul"; else -> "ol" }
                    if (next != tag) flush()
                    tag = next
                    lines.add(item?.groupValues?.get(2) ?: line)
                }
            }
            flush()
        }

        private fun head(title: String) = if (title.isBlank()) "" else "<h4>${inline(title)}</h4>"
        private fun label(title: String, text: String) =
            if (text.isBlank()) "" else "<p><strong>${esc(title)}</strong> ${inline(text)}</p>"

        @OptIn(ExperimentalEncodingApi::class)
        private fun StringBuilder.textBlock(b: Block.Text) {
            append(head(b.label))
            b.imageName?.let { name ->
                val bytes = imageBytes(name)
                if (bytes != null && bytes.size in 1..remainingImageBytes) {
                    remainingImageBytes -= bytes.size
                    val format = name.substringAfterLast('.').lowercase().let { if (it == "jpg") "jpeg" else it }
                    append("""<img class="cg-photo" loading="lazy" decoding="async" alt="${attr(b.imageAlt)}" src="data:image/$format;base64,""")
                    append(Base64.encode(bytes)).append("\">")
                }
            }
            b.representativeName?.let { name ->
                val print = art.strip(listOf(name))
                if (print.isNotEmpty()) append("""<div class="cg-representative">$print</div>""")
            }
            append(prose(refs.text(b), labels = b.label.isBlank()))
            val links = b.links.filter { it.safe }
            if (links.isNotEmpty()) {
                append("""<div class="cg-links">""")
                links.forEach { link ->
                    append("""<a href="${attr(link.url)}" target="_blank" rel="noopener noreferrer">""")
                    link.youtubeMark?.let { path ->
                        append("""<svg class="cg-youtube" aria-hidden="true" focusable="false" viewBox="0 0 24 17" width="16" height="12" fill="currentColor"><path fill-rule="evenodd" d="$path"/></svg>""")
                    }
                    append("""${esc(link.label)}<span aria-hidden="true"> →</span></a>""")
                }
                append("</div>")
            }
        }

        private fun block(b: Block, marginRows: Int = 0): String = buildString {
            val mark = notes.of(b.id)
            val margin = if (marginRows > 0) """ style="--note-rows:$marginRows" data-margin""" else ""
            // A later edit can turn a comparison back into a longer list or a wider table.
            val comparison = when {
                b is Block.Table && b.comparison && b.header.size == 2 && b.rows.all { it.size == 2 } ->
                    " data-comparison=\"table\""
                b is Block.CardNotes && b.comparison && b.cards.size == 2 -> " data-comparison=\"cards\""
                else -> ""
            }
            append("<div class=\"cg-block\" id=\"d-${attr(b.id)}\"$margin$comparison>")
            if (mark?.highlight == true) append("<p><strong>Highlighted</strong></p>")
            when (b) {
                is Block.Text -> textBlock(b)
                is Block.Callout -> {
                    append("<aside class=\"cg-callout\">")
                    if (b.kindLabel.isNotBlank() || b.card.isNotBlank()) {
                        append("<h4>")
                        append(art.mention(b.card, buildString {
                            append(art.tile(b.card))
                            append(esc(b.kindLabel))
                            if (b.card.isNotBlank()) {
                                if (b.kindLabel.isNotBlank()) append(DOT)
                                append("<span class=\"subject\">${esc(b.card)}</span>")
                            }
                        }))
                        append("</h4>")
                    }
                    // Treat the prose as a single grid cell even when the label is taller than its first line.
                    append("<div class=\"cg-callout-copy\">${prose(b.text)}</div></aside>")
                }
                is Block.Table -> append(table(b.header, b.rows, b))
                is Block.CardNotes -> {
                    append("<dl class=\"cg-cards\">")
                    b.cards.forEach { c ->
                        append("<div><dt>${art.entry(c.card)}")
                        if (c.copies > 0) append(" × ${c.copies}")
                        append("</dt><dd>${prose(c.note)}</dd></div>")
                    }
                    append("</dl>")
                }
                is Block.Checklist -> append(checklist(b.title, b.items, mark))
                is Block.Objectives -> append(checklist(b.title.ifBlank { "You should now be able to" }, b.items, mark))
                is Block.Odds -> {
                    append(head(b.title))
                    append("<dl class=\"cg-odds\">")
                    b.rows.forEach { r ->
                        val count = group(r.role, r.cards).count
                        val chance = GuideFacts.percent(GuideFacts.odds(count, facts.deckSize, b.hand))
                        append("<div><dt>${inline(r.label)}${art.strip(r.cards, full = false)}</dt><dd>$chance</dd></div>")
                    }
                    append("</dl>")
                }
                is Block.Line -> append(line(b.line, showBoard = b.frames || b.line.endBoard.isNotEmpty() || b.line.endSet.isNotEmpty()))
                is Block.Lanes -> append(line(b.line))
                is Block.Lesson -> {
                    if (b.card.isNotBlank()) append("<h4>${art.entry(b.card)}</h4>")
                    append(prose(b.maxim))
                    append(prose("${b.number} ${b.label}"))
                }
                is Block.Cells -> append(deckList(b))
                is Block.Engine -> append(table(listOf("From", "Action", "To"), b.edges.map { listOf(it.from, it.verb, it.to) }))
                is Block.Board -> {
                    append(cardRow("Face up", b.up))
                    append(cardRow("Set", b.down, down = true))
                    append(prose(b.caption))
                }
                is Block.Ledger -> with(b.side) {
                    append(head(marks.titled(matchup)))
                    append(label("Their key card", theirChoke))
                    append(label("Plan", plan))
                    append(label("In", counted(GuideFacts.counted(sideIn))))
                    append(label("Out", counted(GuideFacts.counted(sideOut))))
                    append(prose(why))
                }
                is Block.Hands -> {
                    val hands = b.hands.ifEmpty { facts.hands.map { Block.Hands.Hand(it.cards, it.verdict.label, it.starter.orEmpty()) } }
                    append("<ol>")
                    hands.forEachIndexed { index, hand ->
                        append("<li>${inline(hand.cards.joinToString())}${art.strip(hand.cards)}")
                        if (hand.verdict.isNotBlank() || hand.answer.isNotBlank()) {
                            append("<details><summary>Answer</summary>${prose(hand.verdict)}${prose(hand.answer)}</details>")
                        }
                        mark?.graded(index)?.let { append(if (it) "Got it" else "Missed it") }
                        append("</li>")
                    }
                    append("</ol>")
                }
                is Block.Chart -> append(chart(b))
                is Block.Formula -> {
                    append(head(refs.equations[b.id].orEmpty()))
                    append(math(b.math))
                    append(prose(b.words))
                }
                is Block.Worked -> append(worked(b))
                is Block.Matrix -> {
                    append(head(b.title))
                    append(prose(b.cols.label))
                    append(table(listOf(b.rows.label) + b.cols.heads, List(maxOf(b.rows.heads.size, b.cells.size)) { i ->
                        listOf(b.rows.heads.getOrNull(i).orEmpty()) + b.cells.getOrNull(i).orEmpty()
                    }))
                }
                is Block.Lookup -> append(lookup(b))
                is Block.Stepper -> append(stepper(b))
                is Block.Claim -> {
                    append(head(b.kindLabel))
                    append(prose(b.claim))
                    append(label("How", b.mechanism))
                    append(label("Evidence", b.evidence))
                    append(label("What follows", b.consequence))
                }
                is Block.Choice -> append(choice(b))
                is Block.Abstract -> append(head("In this chapter") + prose(b.text))
                is Block.Term -> append(head(b.term) + prose(b.definition))
                is Block.Caption -> append(head(refs.captions[b.id].orEmpty()) + prose(b.text))
                is Block.Note -> {
                    append(head(refs.notes[b.id]?.toString().orEmpty()))
                    append(prose(b.text))
                    append(label("Source", b.source))
                }
                is Block.Visual -> append(visual(b))
                is Block.Unknown -> append("<p>This block requires a newer reader.</p>")
            }
            if (mark != null && mark.note.isNotBlank()) append(label("Your note", mark.note))
            append("</div>")
        }

        private fun checklist(title: String, items: List<String>, mark: BookNotes.Mark?) = buildString {
            append(head(title))
            append("<ul class=\"cg-checklist\">")
            items.forEachIndexed { i, text ->
                append("<li>")
                if (mark?.ticks?.contains(i) == true) append("<strong>Done</strong> ")
                append("${inline(text)}</li>")
            }
            append("</ul>")
        }

        private fun line(line: ReaderGuide.Line, showBoard: Boolean = false): String = buildString {
            append(head(line.name))
            append(prose(line.note))
            append("<ol class=\"cg-steps\">")
            line.steps.forEach { s ->
                append("<li><strong>${art.named(s.card)}</strong>")
                if (s.phase.isNotBlank()) append("$DOT<span class=\"phase\">${inline(s.phase)}</span>")
                append(prose(s.action))
                if (s.stoppedBy.isNotEmpty()) append("<p><strong>Stopped by</strong> ${s.stoppedBy.joinToString { art.named(it) }}</p>")
                append(prose(s.ifStopped))
                append("</li>")
            }
            append("</ol>")
            append(label("End board", line.endBoard.joinToString()))
            append(label("Set", line.endSet.joinToString()))
            if (showBoard) frameStates(line, kind).lastOrNull()?.let { board ->
                append(art.strip(board.up))
                append(art.strip(board.down, down = true))
            }
        }

        /** A pair of short numeric keys can share one line on the phone, whatever a guide calls them. */
        private fun table(header: List<String>, rows: List<List<String>>, block: Block.Table? = null): String = buildString {
            val cols = maxOf(header.size, rows.maxOfOrNull { it.size } ?: 0)
            if (cols == 0) return@buildString
            val numeric = cols >= 3 && rows.isNotEmpty() && header.size >= 2 && header.take(2).all { it.length <= 16 } &&
                rows.all { row -> row.size >= 2 && row.take(2).all { it.length <= 3 && it.toIntOrNull() != null } }
            val style = if (numeric) " numeric" else ""
            val title = attr(Pen.clean(header.joinToString(" · ")))
            append("<div class=\"cg-table-wrap$style\" tabindex=\"0\" role=\"region\" aria-label=\"$title\"><table><thead><tr>")
            val heads = List(cols) { header.getOrNull(it).orEmpty() }
            heads.forEach { append("<th scope=\"col\">${inline(it)}</th>") }
            append("</tr></thead><tbody>")
            rows.forEach { row ->
                val cards = if (cols >= 3 && block != null && block.mobileCards.isNotEmpty())
                    art.strip(block.cardsFor(row)) else ""
                append("<tr>")
                heads.forEachIndexed { i, h ->
                    append("<td data-label=\"${attr(Pen.clean(h))}\">${inline(row.getOrNull(i).orEmpty())}")
                    if (i == 0 && cards.isNotEmpty()) append("<span class=\"cg-table-art\">$cards</span>")
                    append("</td>")
                }
                append("</tr>")
            }
            append("</tbody></table></div>")
        }

        private fun counted(names: List<Pair<String, Int>>) =
            names.joinToString { (name, n) -> if (n > 1) "$name × $n" else name }

        /** Keep exports offline. A card still reads by name when it has no bundled picture. */
        private fun deckList(block: Block.Cells): String = buildString {
            val rows = block.deckRows(book, { copies[it.lowercase()] ?: 0 }, extra, side, deck)
            if (block.overview && rows.isNotEmpty()) {
                append("<div class=\"cg-deck-overview\" role=\"group\" aria-label=\"Full deck\">")
                for ((label, cards) in guideOverviewBands(rows, extra, side)) {
                    val columns = if (label == "Main Deck") guideOverviewColumns(cards.size) else 15
                    val main = label == "Main Deck"
                    val ordered = when (label) {
                        "Main Deck" -> deck
                        "Extra Deck" -> extra
                        else -> side
                    }?.takeIf { it.groupingBy { name -> name }.eachCount() == cards.groupingBy { name -> name }.eachCount() }
                    val fitted = if (ordered == null) null else fit?.html(
                        ordered, main, listOf(extra, side).count { !it.isNullOrEmpty() }, art,
                    )
                    append("<div role=\"group\" aria-label=\"${attr(label)} (${cards.size})\" style=\"--columns:$columns\">")
                    append(fitted ?: art.strip(cards, keepMissing = true))
                    append("</div>")
                }
                append("</div>")
            }
            for ((role, names) in rows) {
                val spec = if (block.hasGuideLayout) {
                    val wide = guideGroupColumns(names.size, compact = false)
                    val narrow = guideGroupColumns(names.size, compact = true)
                    " data-packed style=\"--columns:$wide;--compact:$narrow\""
                } else ""
                append("<div class=\"cg-deck-row\"$spec><h4>${inline(role)}<span>${names.size}</span></h4>")
                append(art.strip(names, keepMissing = true))
                val caption = block.caption(role)
                if (caption.isNotEmpty()) append("<p class=\"cg-deck-caption\">${inline(caption, body = true)}</p>")
                append("</div>")
            }
        }

        private fun cardRow(title: String, names: List<String>, down: Boolean = false): String = buildString {
            if (names.isEmpty()) return@buildString
            append(label(title, names.joinToString()))
            append(art.strip(names, down = down))
        }

        private fun limit(name: String) = (marks.statsOf(name)?.limit ?: BookFlow.MAX_COPIES).coerceIn(0, BookFlow.MAX_COPIES)

        private fun group(role: String, cards: List<String>): BookFlow.Named {
            if (role.isNotBlank()) {
                val count = facts.roles.firstOrNull { it.name.equals(role, ignoreCase = true) }?.count ?: 0
                val many = role.trim().lowercase().let { if (it.endsWith("s")) it else "$it cards" }
                return BookFlow.Named(count, many, GuideFacts.singular(many), "of the $many")
            }
            val names = cards.distinctBy { it.lowercase() }
            val one = names.joinToString(" or ")
            return BookFlow.Named(names.sumOf { copies[it.lowercase()] ?: 0 }, names.joinToString(" and "), one, one)
        }

        private fun choice(b: Block.Choice): String = buildString {
            val n = if (b.copies > 0) b.copies else copies[b.card.lowercase()] ?: 0
            append("<h4>${art.entry(b.card)}${if (n > 0) " × $n" else ""}</h4>")
            append(prose(b.why))
            append(label("Copies", b.count))
            if (n > 0 && facts.deckSize >= 5) {
                val rows = GuideFacts.sensitivity(n, facts.deckSize, 5).filter { it.first in 1..limit(b.card) }
                if (rows.isNotEmpty()) append(table(listOf("Copies", "At least one in five cards"),
                    rows.map { (count, result) -> listOf(count.toString(), GuideFacts.percent(result.p)) }))
            }
            append(label("Considered", b.instead.joinToString()))
        }

        /** Provide the same computed chart values as the fixed page, in a responsive data table. */
        private fun chart(b: Block.Chart): String {
            val named = group(b.role, b.cards)
            val most = if (b.role.isNotBlank()) facts.deckSize else b.cards.distinct().sumOf { limit(it) }
            val data = BookCharts.model(b, facts.deckSize, named.count, named.of, most)
                ?: return head(b.title) + prose("No chart data is available for this deck.")
            val header = listOf(data.xName) + data.series.map { it.name.ifBlank { "Share" } }
            val rows = data.categories.mapIndexed { i, category ->
                val key = if (i == data.marked) "$category · ${data.markWord}" else category
                listOf(key) + data.series.map { series ->
                    val v = series.values.getOrNull(i)?.let { GuideFacts.percent(it) }.orEmpty()
                    val lo = series.low.getOrNull(i)
                    val hi = series.high.getOrNull(i)
                    if (lo != null && hi != null) "$v (${GuideFacts.percent(lo)}–${GuideFacts.percent(hi)})" else v
                }
            }
            return head(data.title) + table(header, rows) + prose(data.proof)
        }

        private fun math(text: String): String = if (text.isBlank()) "" else
            text.lineSequence().joinToString("<br>", "<p>", "</p>") { esc(BookMath.plain(it)) }

        private fun worked(b: Block.Worked): String = buildString {
            append(head(b.title.ifBlank { "Worked example" }))
            val calculation = if (b.compute.isBlank()) null else {
                val a = group(b.role, b.cards)
                val other = group(b.other, b.otherCards)
                GuideFacts.worked(b.compute, a.many, a.count, facts.deckSize, b.hand, b.k, other.count, other.many, a.one)
            }
            val steps = calculation?.steps ?: b.steps.map { GuideFacts.WorkStep(it.math, it.words) }
            if (steps.isNotEmpty()) {
                append("<ol>")
                steps.forEach { append("<li>${math(it.math)}${prose(it.words)}</li>") }
                append("</ol>")
            } else if (b.compute.isNotBlank()) append(prose("This deck has no result for the requested calculation."))
            val value = calculation?.value ?: b.result?.value.orEmpty()
            val words = calculation?.words ?: b.result?.words.orEmpty()
            if (value.isNotBlank() || words.isNotBlank()) append("<p><strong>${inline(value)}</strong> ${inline(words)}</p>")
        }

        private fun lookup(b: Block.Lookup): String = buildString {
            append(head(b.title))
            if (b.of == Lookups.SMALL_WORLD) {
                val main = deck ?: book.roles.flatMap { r -> r.cards.map { it.card } }
                if (main.none { marks.statsOf(it) != null }) {
                    append(prose("Open the guide with its main deck to see the routes."))
                    return@buildString
                }
                val paths = Lookups.smallWorld(main, marks::statsOf, b.cards)
                paths.targets.forEach { (target, routes) ->
                    append(label("To find", target))
                    if (routes.isEmpty()) append(prose("No card in this deck reaches it."))
                    else append(table(listOf("Reveal", "Bridge"), routes.map { listOf(it.reveal, it.bridge) }))
                }
                return@buildString
            }
            val data = Lookups.of(b.of, extra.orEmpty(), marks::statsOf, b.from, b.to)
            if (data == null) {
                append(prose(if (extra == null) "Open the guide with its Extra Deck to see the table." else "This deck has no applicable rows."))
                return@buildString
            }
            append(prose(data.colsLabel))
            val rows = data.cells.mapIndexed { i, row ->
                val cells = row.map { listOf(it.main, it.under).filter { value -> value.isNotBlank() }.joinToString(" · ") }
                listOf(data.rowHeads[i]) + if (cells.all { it.isBlank() }) listOf(data.none) else cells
            }
            append(table(listOf(data.rowsLabel) + data.colHeads, rows))
            append(prose(data.note))
            data.key.forEach { append(label(it.head, counted(it.cards))) }
        }

        private fun stepper(b: Block.Stepper): String = buildString {
            append(head(b.title))
            val frames = if (b.of == Lookups.CANNONS && b.position != null) {
                Lookups.cannonsFrames(cannons, b.position, b.target, marks::statsOf, b.equation) ?: b.frames
            } else b.frames
            fun side(who: String, side: Block.Stepper.Side?) {
                if (side == null) return
                append(label("$who hand", side.hand.toString()))
                append(label("$who monsters", side.monsters.joinToString().ifBlank { "None" }))
                append(label("$who spells and traps", side.spells.joinToString().ifBlank { "None" }))
            }
            if (frames.isEmpty()) {
                side("Their", b.position?.them)
                side("Your", b.position?.you)
                append(label("Target", b.target))
                append(prose("No steps are available for this position."))
                return@buildString
            }
            append("<ol>")
            frames.forEachIndexed { i, frame ->
                val id = if (i == 0) b.id else "${b.id}/frame/${i + 1}"
                append(if (i == 0) "<li>" else "<li id=\"d-${attr(id)}\">")
                append(prose(frame.words))
                append(math(frame.math))
                side("Their", frame.them)
                side("Your", frame.you)
                append(cardRow("Cards", frame.cards))
                append(label("New", frame.lit.joinToString()))
                if (i > 0) notes.of(id)?.let { mark ->
                    if (mark.highlight) append("<p><strong>Highlighted</strong></p>")
                    append(label("Your note", mark.note))
                }
                append("</li>")
            }
            append("</ol>")
        }

        private fun visual(b: Block.Visual): String {
            if (b.of != BookVisuals.CANNONS) return prose("This illustration requires a newer reader.")
            val rows = BookVisuals.targets(cannons, b.targets).flatMap { target ->
                BookVisuals.paid(cannons, target).map { listOf(it.n.toString(), target.toString(), it.rank.toString(), it.level.toString()) }
            }
            if (rows.isEmpty()) return prose("No valid pairs are available for this Extra Deck.")
            return table(listOf("Total", "Their monster", "Xyz Rank", "Fusion Level"), rows)
        }
    }
}
