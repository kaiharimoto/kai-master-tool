package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmBook
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.table.res.Res
import com.kaiharimoto.mastertool.core.ai.report.book.BookType
import com.kaiharimoto.mastertool.core.ai.report.book.CardStats
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.GuideDoc
import com.kaiharimoto.mastertool.core.ai.report.ReportPdf
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardLinks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideDeckFit
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.TrueType
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.pages.GuideExport
import com.kaiharimoto.neue.platform.deliverFile
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * Ai's documents as PDFs (1.0.54): a deck's living guide and a Fine Tuning session's report,
 * laid out in core (`ReportPdf`) and set in the app's own fonts, with the key cards drawn in the
 * artworks the person chose — saved and opened on the desk, shared on a tablet or phone.
 */
object AiDocs {
    private val day = DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)

    fun date(at: Long): String = day.format(Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()))

    internal suspend fun fonts() = GuideFonts(
        TrueType(Res.readBytes("font/inter_regular.ttf")),
        TrueType(Res.readBytes("font/inter_bold.ttf")),
        TrueType(Res.readBytes("font/jetbrainsmono_regular.ttf")),
        TrueType(Res.readBytes("font/inter_medium.ttf")),
    )

    /**
     * The reader's guide's one family (FORMAT.md §10): Instrument Sans Regular and Medium from the kit's resources (`:table`), Inter's
     * for the characters it lacks (☆ ★ ● ≥ …), embedded in a document only when it needs one.
     */
    suspend fun bookType() = BookType(
        TrueType(Res.readBytes(BookType.REGULAR_FILE)),
        TrueType(Res.readBytes(BookType.MEDIUM_FILE)),
        fallbackRegular = TrueType(Res.readBytes("font/inter_regular.ttf")),
        fallbackMedium = TrueType(Res.readBytes("font/inter_medium.ttf")),
    )

    /** The guide's key cards: the ones it names most, resolved to cards the pool knows. */
    fun keyCards(h: NeueHolders, doc: GuideDoc, limit: Int = 8): List<ReportPdf.KeyCard> =
        doc.cardMentions().mapNotNull { name -> h.builder.index.byName(name)?.let { ReportPdf.KeyCard(it.id, it.name) } }
            .distinctBy { it.id }.take(limit)

    suspend fun guideBytes(h: NeueHolders, deckId: String, deckName: String): ByteArray {
        val doc = GuideDoc.parse(h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId)))
        val reports = h.ai.files.reports(deckId)
        val cards = keyCards(h, doc)
        val pictures = HashMap<CardId, PdfImage>()
        cards.forEach { c -> GuideExport.picture(c.id, h.builder, h.neue, h.art, h.customArt)?.let { pictures[c.id] = it } }
        val updated = date(reports.maxOfOrNull { it.at } ?: System.currentTimeMillis())
        val f = fonts()
        return withContext(Dispatchers.Default) { ReportPdf.guide(doc, deckName, reports, cards, updated, f, { pictures[it] }, JvmZlib) }
    }

    /** What the pool says a card is: 'M', 'S' or 'T', for the pictures that draw a monster face up and a trap set. */
    fun kind(h: NeueHolders): (String) -> Char? = { name ->
        when (h.builder.index.byName(name)?.category) {
            CardCategory.MONSTER -> 'M'
            CardCategory.SPELL -> 'S'
            CardCategory.TRAP -> 'T'
            else -> null
        }
    }

    /** The deck's main deck by name, when [deckId] is the one on the builder: what the book's numbers are worked out from. */
    fun deckNames(h: NeueHolders, deckId: String?, section: DeckSection = DeckSection.MAIN): List<String>? =
        if (deckId != null && deckId == h.builder.deckId)
            h.builder.deck[section].mapNotNull { h.builder.index.byId(it)?.name }.takeIf { it.isNotEmpty() }
        else null

    /** Every card a book draws: its own, and the Extra and Side Decks its deck list shows when they are known. */
    private fun drawn(book: GuideBook, extra: List<String>?, side: List<String>?): List<String> =
        (book.cards() + extra.orEmpty() + side.orEmpty()).distinct()

    /**
     * A reader's guide as a PDF (1.0.67): every card it names drawn in the artwork the person chose,
     * as JPEGs small enough to send in a chat — the cover's hero at 600 pixels, every other tile at 240.
     */
    suspend fun bookBytes(
        h: NeueHolders, book: GuideBook, deck: List<String>? = null, notes: BookNotes = BookNotes(), slides: Boolean = false,
        extra: List<String>? = null, side: List<String>? = null,
        /** Told the cards it draws that have no picture here, whose places are grey. */
        without: MutableSet<String> = mutableSetOf(),
    ): ByteArray {
        val hero = BookPdf.hero(book)
        val pictures = HashMap<String, PdfImage>()
        val large = HashMap<String, PdfImage>()
        withContext(Dispatchers.Default) {
            drawn(book, extra, side).forEach { name ->
                h.builder.index.byName(name)?.let { card ->
                    GuideExport.picture(card.id, h.builder, h.neue, h.art, h.customArt, 240, jpeg = true)?.let { pictures[name] = it }
                    if (name == hero) GuideExport.picture(card.id, h.builder, h.neue, h.art, h.customArt, 600, jpeg = true)?.let { large[name] = it }
                }
            }
        }
        val f = bookType()
        val updated = date(book.updatedAt.takeIf { it > 0 } ?: System.currentTimeMillis())
        val kind = kind(h)
        val marks = bookMarks(h)
        val back = cardBack()
        // A deck named in the words is drawn with its cover: its picture fetched with the cards'.
        val mentioned = mentionedPictures(h, book, marks)
        withContext(Dispatchers.Default) {
            mentioned.forEach { (name, card) ->
                if (name !in pictures) GuideExport.picture(card.id, h.builder, h.neue, h.art, h.customArt, 240, jpeg = true)?.let { pictures[name] = it }
            }
        }
        without += lacks(h, drawn(book, extra, side) + mentioned.map { it.first }, pictures.keys)
        return withContext(Dispatchers.Default) {
            // The slides (2026-12): the same book, kept chapters only, on 16 : 9 pages — and never the person's notes.
            if (slides) BookSlides.render(book, f, { pictures[it] }, JvmZlib, updated, deck, kind, { large[it] ?: pictures[it] }, marks, back = back, extra = extra, side = side)
            else BookPdf.render(book, f, { pictures[it] }, JvmZlib, updated, deck, kind, { large[it] ?: pictures[it] }, notes, marks, back, extra = extra, side = side)
        }
    }

    /** The cards of [names] that have no picture in [pictures], each once, by its printed name. */
    private fun lacks(h: NeueHolders, names: List<String>, pictures: Set<String>): Set<String> =
        names.filter { it !in pictures }.mapNotNullTo(mutableSetOf()) { h.builder.index.byName(it)?.name }

    /** What is said of a file kept or handed on, and how many of its cards had no picture: a file nobody kept, or that could not be, says no more. */
    internal fun lacking(said: String?, without: Int, shared: Boolean = Platform.os == DesktopOs.ANDROID): String? = when {
        without == 0 -> said
        said == null -> if (shared) "The guide is ready · $without without a picture" else null
        said.startsWith("Saved ") -> "$said · $without without a picture"
        else -> said
    }

    private suspend fun deliver(h: NeueHolders, name: String, mime: String, bytes: ByteArray, without: Set<String>) {
        lacking(deliverFile(name, mime, bytes), without.size)?.let { h.neue.note = Note(it) }
    }

    /** Whether a file of [book] has any of the person's highlights or notes to ask about. */
    fun hasMarks(h: NeueHolders, deckId: String, book: GuideBook): Boolean = notesOf(h, deckId).onExport(GuideBook.forExport(book))

    /** The guide as its PDF is saved: the person's highlights and notes are in it only where they asked for them ([marks]). */
    internal suspend fun bookFile(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>?, marks: Boolean, without: MutableSet<String> = mutableSetOf()): ByteArray =
        bookBytes(h, SwarmBook.shared(book), deck, notesOf(h, deckId).forExport(marks), extra = deckNames(h, deckId, DeckSection.EXTRA), side = deckNames(h, deckId, DeckSection.SIDE), without = without)

    /** The guide as its slides are saved: what a campaign wrote for its owner alone stays home, as from every other file. */
    internal suspend fun slidesFile(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>?, without: MutableSet<String> = mutableSetOf()): ByteArray =
        bookBytes(h, SwarmBook.shared(book), deck, slides = true, extra = deckNames(h, deckId, DeckSection.EXTRA), side = deckNames(h, deckId, DeckSection.SIDE), without = without)

    suspend fun deliverBook(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>? = deckNames(h, deckId), marks: Boolean = false) {
        val without = mutableSetOf<String>()
        val bytes = runCatching { bookFile(h, deckId, book, deck, marks, without) }.getOrElse {
            h.neue.note = Note("The guide could not be made")
            return
        }
        deliver(h, "${safe(book.title)} · player's guide.pdf", "application/pdf", bytes, without)
    }

    /** A reader's guide as desktop slides (2026-12): 16 : 9 pages to present from, offered beside the phone's PDF. */
    suspend fun deliverBookSlides(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>? = deckNames(h, deckId)) {
        val without = mutableSetOf<String>()
        val bytes = runCatching { slidesFile(h, deckId, book, deck, without) }.getOrElse {
            h.neue.note = Note("The slides could not be made")
            return
        }
        deliver(h, "${safe(book.title)} · slides.pdf", "application/pdf", bytes, without)
    }

    /**
     * A reader's guide as one HTML page (Phase H, H.6): the same pictures as SVG, the app's fonts and every card in the
     * artwork the person chose inside it, so it opens in any browser, offline.
     */
    @OptIn(ExperimentalEncodingApi::class)
    suspend fun bookHtml(
        h: NeueHolders, book: GuideBook, deck: List<String>? = null, notes: BookNotes = BookNotes(),
        extra: List<String>? = null, side: List<String>? = null,
        preview: Boolean = false, fit: GuideDeckFit? = null, without: MutableSet<String> = mutableSetOf(),
    ): String {
        val hero = BookPdf.hero(book)
        val pictures = HashMap<String, String>()
        val large = HashMap<String, String>()
        withContext(Dispatchers.Default) {
            fun uri(p: PdfImage?) = p?.jpeg?.let { "data:image/jpeg;base64," + Base64.encode(it) }
            (drawn(book, extra, side) + deck.orEmpty()).distinct().forEach { name ->
                h.builder.index.byName(name)?.let { card ->
                    uri(GuideExport.picture(card.id, h.builder, h.neue, h.art, h.customArt, 480, jpeg = true))?.let { pictures[name] = it }
                    if (name == hero && (!book.home.enabled || book.home.artwork == "cover")) uri(GuideExport.picture(card.id, h.builder, h.neue, h.art, h.customArt, 600, jpeg = true))?.let { large[name] = it }
                }
            }
        }
        val f = bookType()
        // The book's one family, Regular and Medium; Inter only if the page needs a character the family lacks.
        val raw = mapOf(Weight.REGULAR to f.regular.bytes, Weight.MEDIUM to f.medium.bytes)
        val fallback = listOfNotNull(f.fallbackRegular?.let { Weight.REGULAR to it.bytes }, f.fallbackMedium?.let { Weight.MEDIUM to it.bytes }).toMap()
        val updated = date(book.updatedAt.takeIf { it > 0 } ?: System.currentTimeMillis())
        val kind = kind(h)
        val marks = bookMarks(h)
        val back = cardBack()?.jpeg?.let { "data:image/jpeg;base64," + Base64.encode(it) }
        val mentioned = mentionedPictures(h, book, marks)
        withContext(Dispatchers.Default) {
            mentioned.forEach { (name, card) ->
                if (name !in pictures) GuideExport.picture(card.id, h.builder, h.neue, h.art, h.customArt, 480, jpeg = true)?.jpeg?.let {
                    pictures[name] = "data:image/jpeg;base64," + Base64.encode(it)
                }
            }
        }
        without += lacks(h, drawn(book, extra, side) + deck.orEmpty() + mentioned.map { it.first }, pictures.keys)
        if (book.home.enabled && book.home.problem() == null) {
            return withContext(Dispatchers.Default) {
                GuideHomePage.render(
                    book, raw, deck, notes, { pictures[it] }, extra, marks,
                    hero?.let { large[it] ?: pictures[it] }, preview = preview,
                    side = side, kind = kind, back = back, card = { h.builder.index.byName(it) }, fit = fit,
                )
            }
        }
        return withContext(Dispatchers.Default) {
            val links = GuideCardLinks(GuideBook.forExport(book), deck.orEmpty() + extra.orEmpty() + side.orEmpty()) { h.builder.index.byName(it) }
            BookHtml.render(book, raw, Faces.of(f), { pictures[it] }, updated, deck, kind, { large[it] ?: pictures[it] }, notes, marks, back,
                fallback = fallback, extra = extra, side = side, links = links, cardCss = GuideHomePage.bytes("cards.css").decodeToString(),
                cardJs = GuideHomePage.bytes("cards.js").decodeToString())
        }
    }

    suspend fun guidePoster(home: com.kaiharimoto.mastertool.core.ai.report.book.GuideHome): ByteArray =
        withContext(Dispatchers.IO) { GuideArtwork.poster(home.assetId) }

    /** Local interactive edition, for the person's own eyes, so their highlights and notes are on it. A preview carries the editable finish in a companion page.
     * A shared HTML export stays a single file, with no editor links or private preview state. */
    suspend fun openGuideHome(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>?, tuner: Boolean = false) {
        val home = book.home
        require(home.enabled) { "Enable Custom in Guide design first." }
        home.problem()?.let { throw IllegalArgumentException(it) }
        val list = guideHtmlDeck(h, deckId, book, deck)
        val html = bookHtml(h, book, list.main, notesOf(h, deckId), list.extra, list.side, preview = true, fit = list.fit)
        val finish = if (home.artwork == "custom" && GuideArtwork.hasTuner(home.assetId)) withContext(Dispatchers.Default) {
            val type = bookType()
            val fonts = mapOf(Weight.REGULAR to type.regular.bytes, Weight.MEDIUM to type.medium.bytes)
            GuideHomePage.render(book, fonts, list.main, tuner = true)
        } else null
        presentGuideHome(html, finish, tuner)
    }

    /** The guide as its page is saved, by the same rule as [bookFile]. */
    internal suspend fun bookPage(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>?, marks: Boolean, without: MutableSet<String> = mutableSetOf()): String {
        val shared = SwarmBook.shared(book)
        val list = guideHtmlDeck(h, deckId, shared, deck)
        return bookHtml(h, shared, list.main, notesOf(h, deckId).forExport(marks), list.extra, list.side, fit = list.fit, without = without)
    }

    suspend fun deliverBookHtml(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>? = deckNames(h, deckId), marks: Boolean = false) {
        val without = mutableSetOf<String>()
        val text = runCatching { bookPage(h, deckId, book, deck, marks, without) }.getOrElse {
            h.neue.note = Note("The guide could not be made")
            return
        }
        deliver(h, "${safe(book.title)} · player's guide.html", "text/html", text.encodeToByteArray(), without)
    }

    /** Include deck covers and cards mentioned only in prose such as a table cell. Skip design code. */
    private fun mentionedPictures(h: NeueHolders, book: GuideBook, marks: BookMarks): List<Pair<String, com.kaiharimoto.mastertool.core.model.Card>> {
        val named = Block.named(GuideBook.write(book.copy(home = GuideHome(), writingStyle = "", methodology = ""))).asSequence() +
            book.chapters.asSequence().flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Ledger>().map { it.side.matchup }
        return named.distinct().mapNotNull {
            when (val mark = marks.resolve(it)) {
                is BookMark.Deck -> mark.cover
                is BookMark.Card -> mark.card
                else -> null
            }
        }.distinct()
            .mapNotNull { cover -> h.builder.index.byName(cover)?.let { cover to it } }.toList()
    }

    /** kai's card back as a JPEG and its size, read once: what a set card wears in an export (2026-12, FORMAT.md §3). */
    private var backPicture: PdfImage? = null

    suspend fun cardBack(): PdfImage? = backPicture ?: runCatching {
        val bitmap = com.kaiharimoto.neue.platform.decodePicture(Res.readBytes("drawable/card_back.png")) ?: return null
        com.kaiharimoto.neue.platform.encodeJpeg(bitmap, 85)?.let { PdfImage.jpeg(bitmap.width, bitmap.height, it) }
    }.getOrNull().also { backPicture = it }

    /**
     * Every saved deck's name (lower case) to the card whose art stands for it — its first cover, else its most-played card
     * (2026-12): what a deck named in the reader's guide is drawn with, a little stack beside its name.
     */
    suspend fun deckCovers(h: NeueHolders): Map<String, String> = runCatching {
        h.deps.deckRepository.all().mapNotNull { stored ->
            com.kaiharimoto.neue.pages.faces(stored, h.neue, h.builder).firstOrNull()?.let { stored.entry.name.trim().lowercase() to it.name }
        }.filter { it.first.isNotEmpty() }.toMap()
    }.getOrDefault(emptyMap())

    /** Who the names in [book]'s words are, for an export: a card the pool knows, a saved deck by its cover, else a term. */
    suspend fun bookMarks(h: NeueHolders): BookMarks {
        val covers = deckCovers(h)
        // A thumbnail's bands are its frame's colours (§6a): the pool says which frame a card has.
        return BookMarks(
            card = { n -> h.builder.index.byName(n)?.name }, deck = { n -> covers[n.trim().lowercase()] }, frame = { n -> h.builder.index.byName(n)?.frameType },
            stats = { n -> stats(h.builder.index.byName(n), h.builder.limits) },
        )
    }

    /** What a card is, for a table the book works out from the deck (TEXTBOOK.md §3.5): its frame, Level or Rank, and stats. */
    fun stats(card: com.kaiharimoto.mastertool.core.model.Card?, limits: com.kaiharimoto.mastertool.core.deck.BanSource? = null): CardStats? =
        card?.let { CardStats(it.frameType, it.level, it.race, it.attribute.name, it.atk, it.def, limits?.statusOf(it)?.maxCopies ?: 3) }

    /** The person's marks on [deckId]'s book (H.6), read from beside it. */
    private fun notesOf(h: NeueHolders, deckId: String): BookNotes = BookNotes.read(h.ai.files.read(BookNotes.path(deckId)))

    /** The book as its own file, JSON, with none of the person's marks: they are kept in a file of their own. What another copy of the app, or anything else, can read. */
    suspend fun deliverBookJson(h: NeueHolders, book: GuideBook) {
        val bytes = GuideBook.write(SwarmBook.shared(book)).encodeToByteArray()
        deliverFile("${safe(book.title)} · player's guide.json", "application/json", bytes)?.let { h.neue.note = Note(it) }
    }

    suspend fun reportBytes(h: NeueHolders, report: SessionReport): ByteArray {
        val doc = GuideDoc.parse(h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, report.deckId)))
        val log = h.ai.files.reports(report.deckId).ifEmpty { listOf(report) }
        val f = fonts()
        return withContext(Dispatchers.Default) { ReportPdf.session(report, log, doc, date(report.at), f, JvmZlib) }
    }

    /** A deck's name as a file's: nothing a file system refuses. */
    private fun safe(name: String) = name.map { if (it in "\\/:*?\"<>|") '-' else it }.joinToString("").trim().ifBlank { "Deck" }

    suspend fun deliverGuide(h: NeueHolders, deckId: String, deckName: String) {
        val bytes = runCatching { guideBytes(h, deckId, deckName) }.getOrElse {
            h.neue.note = Note("The guide could not be made")
            return
        }
        deliverFile("${safe(deckName)} · guide.pdf", "application/pdf", bytes)?.let { h.neue.note = Note(it) }
    }

    suspend fun deliverReport(h: NeueHolders, report: SessionReport) {
        val bytes = runCatching { reportBytes(h, report) }.getOrElse {
            h.neue.note = Note("The report could not be made")
            return
        }
        deliverFile("${safe(report.deckName)} · session report ${date(report.at)}.pdf", "application/pdf", bytes)?.let { h.neue.note = Note(it) }
    }
}
