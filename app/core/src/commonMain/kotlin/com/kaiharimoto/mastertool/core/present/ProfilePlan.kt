package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.CardStats
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/** Bookmarks and facts travel with a slide, not with its position in the sorter. */
@Serializable
data class ProfileSource(
    val chapters: List<String> = emptyList(),
    val topic: String = "",
    val credit: String = "",
    val zone: String = "",
    val focus: Int? = null,
    val copies: Int? = null,
    val total: Int? = null,
    val target: Int? = null,
    val kind: String = "",
    /** Per-slide so adding or reviewing one example cannot clear another slide’s warning. */
    val chapterStamps: Map<String, String> = emptyMap(),
    val prior: PriorCannons? = null,
    /** Alarm for edits to generated numbers and print IDs. Never used as proof of the speaker's prose. */
    val factsStamp: String = "",
)

/** Type choices, positions, regular copy and private speaker cues remain free to change. */
internal fun List<Element>.profileFacts(kind: String): String {
    val labels = when (kind) {
        "card", "group" -> setOf("Copies", "Deck zone")
        "spread" -> setOf("Pile", "Count")
        "pair" -> setOf("Copies", "Pool", "Hand", "Figure")
        "slot", "totals", "cannons", "resolution" -> setOf(
            "Copies", "Total", "Count", "Opposing monster", "Find the Rank", "Rank pair", "Find the Level",
            "Fusion", "Banish", "Return", "Earlier payment", "Earlier total", "New count", "Payment", "Print value", "Destination",
        )
        "link" -> setOf("Link")
        "side" -> setOf("Remove", "Add")
        else -> return ""
    }
    val derived = mapNotNull { e ->
        when {
            e.type == Element.QR -> "qr|${e.qr}"
            e.cards.isNotEmpty() -> "cards|${e.cards.joinToString(",")}"
            e.type == Element.TEXT && e.name in labels -> "${e.name}|${e.plainText}"
            else -> null
        }
    }
    return ReaderGuide.hashOf(Json.encodeToString(kotlinx.serialization.builtins.ListSerializer(
        String.serializer()), derived))
}

@Serializable
data class ProfileOrigin(
    val listStamp: String,
    val chapterStamps: Map<String, String> = emptyMap(),
    val guideTitle: String = "",
    val expectedCoverage: Boolean = false,
)

/**
 * An editing interchange, not another slide renderer. JSON or a ZIP with profile.json and artwork.
 * A recipe is compiled against the chosen local deck and guide. It has no code, network access,
 * file paths, credentials, delete or overwrite operation. The result is ordinary editable slides.
 */
@Serializable
data class ProfilePlan(
    val format: String = FORMAT,
    val deckId: String,
    val name: String,
    val creator: String = "",
    val theme: String = Themes.NEUE,
    val camera: String = WebcamZone.BOTTOM_RIGHT,
    val listStamp: String = "",
    val chapters: Map<String, String> = emptyMap(),
    val complete: Boolean = false,
    val pages: List<ProfilePage>,
) {
    fun requireEvidence() {
        require(listStamp.isNotBlank()) { "This outline needs the saved list stamp. Export a fresh outline or ask present_state for sources." }
        require(pages.all { page -> page.chapters.all { it in chapters && chapters[it]?.isNotBlank() == true } }) {
            "Include the chapter stamps for every source. Export an outline or read sources in present_state."
        }
    }

    companion object {
        const val FORMAT = "neue-profile/1"
        private val json = Json { encodeDefaults = true; prettyPrint = true }
        fun read(text: String): ProfilePlan {
            val plan = json.decodeFromString(serializer(), text.removePrefix("\uFEFF"))
            require(plan.format == FORMAT) { "Unknown profile format. Choose a $FORMAT outline." }
            require(plan.deckId.isNotBlank() && plan.deckId.length <= 256 && plan.deckId.none { it == '/' || it == '\\' }) {
                "A saved deck ID is required."
            }
            return plan
        }

        fun write(plan: ProfilePlan): String = json.encodeToString(serializer(), plan)
    }
}

/** [body] and [aside] are for the audience. [notes], [credit] and guide ids stay private. */
@Serializable
data class ProfilePage(
    val layout: String,
    val title: String = "",
    val section: String = "",
    val label: String = "",
    val body: String = "",
    val aside: String = "",
    val metric: String = "",
    val zone: String = "",
    val cards: List<Int> = emptyList(),
    val points: List<ProfilePoint> = emptyList(),
    val image: String = "",
    /** Fractions of an image, [left, top, right, bottom]. With reveal, show the original before the crop. */
    val crop: List<Float> = emptyList(),
    val emblem: String = "",
    val companion: String = "",
    val address: String = "",
    val partner: Int? = null,
    val prior: PriorCannons? = null,
    val hand: Int? = null,
    val notes: String = "",
    val chapters: List<String> = emptyList(),
    val topic: String = "",
    val credit: String = "",
    val reveal: Boolean = false,
    val total: Int? = null,
    val target: Int? = null,
) {
    fun pictures(): List<String> = listOf(image, emblem, companion).filter(String::isNotEmpty)
}

@Serializable
data class ProfilePoint(
    val title: String,
    val detail: String = "",
    val card: Int? = null,
    val value: String = "",
)

/** All three zones matter here. The probability ledger intentionally ignores Side, so has a different key. */
fun DeckSnapshot.profileStamp(): String = ReaderGuide.hashOf(
    listOf(main, extra, side).joinToString("/") { it.sorted().joinToString(",") },
)

internal fun GuideBook.Chapter.profileStamp(): String = ReaderGuide.hashOf(
    Json.encodeToString(GuideBook.Chapter.serializer(), copy(notesHash = "", deckPrint = "")),
)

fun Presentation.pictureNames(): Set<String> = buildSet {
    addAll(cardMedia.values)
    slides.forEach { slide ->
        slide.background?.media?.let { add(it) }
        slide.elements.mapNotNullTo(this) { it.media }
    }
}

fun Presentation.pictureCards(): Set<Int> = buildSet {
    deck?.distinct?.let { addAll(it) }
    slides.forEach { slide -> slide.elements.forEach { addAll(it.cards) } }
}

class ProfileInputs(
    val deck: DeckSnapshot,
    guide: GuideBook?,
    val card: (Int) -> Card?,
) {
    val book = guide?.withIds()
    val chapters = book?.chapters.orEmpty().associateBy { it.id }
    val stamps = chapters.mapValues { it.value.profileStamp() }
    val listStamp = deck.profileStamp()
    val cannons by lazy {
        Lookups.Cannons.of(deck.extra.map(Int::toString)) { key ->
            key.toIntOrNull()?.let { card(it) }?.let { CardStats(it.frameType, it.level) }
        }
    }

    fun origin(coverage: Boolean) = ProfileOrigin(listStamp, stamps, book?.title.orEmpty(), coverage)

    fun checkPage(page: ProfilePage) {
        require(page.layout in EditorialSlides.layouts) { "Unknown layout “${page.layout}”." }
        page.chapters.forEach { require(it in chapters) { "Unknown guide chapter “$it”." } }
        if (page.topic.isNotEmpty()) require(page.chapters.any { c -> chapters[c]?.sections?.any { it.id == page.topic } == true }) {
            "The selected topic is not in the cited chapter."
        }
        if (page.zone.isNotEmpty()) require(page.zone in ZONES) { "Zone must be M, E or S." }
        val layout = page.layout
        require(page.chapters.distinct().size == page.chapters.size) { "A chapter is cited twice." }
        require(page.points.isEmpty() || layout in setOf("index", "sequence", "side", "group")) { "This layout does not display points." }
        require(page.cards.isEmpty() || layout in setOf("cover", "row", "metric", "side", "card", "group", "pair", "slot")) {
            "This layout does not display a row of cards. Set a card on each point instead."
        }
        require(page.partner == null || layout == "card") { "A partner belongs on a card slide." }
        require(page.body.isEmpty() || layout != "index") { "Use the aside below an index." }
        require(page.aside.isEmpty() || (layout !in setOf("spread", "cannons", "slot", "resolution") && (layout != "index" || page.points.size <= 4))) {
            "This layout has no room for an aside. Move the detail to notes."
        }
        require(page.metric.isEmpty() || layout == "metric") { "Use a metric layout for a figure." }
        require(!page.reveal || layout in setOf("card", "side", "sequence", "index", "row", "group", "cannons", "slot", "totals", "resolution", "picture")) {
            "This layout has no steps to reveal."
        }
        if (layout in setOf("row", "group", "totals") && page.reveal) require(page.body.isNotBlank()) { "Give the row a conclusion to reveal." }
        if (page.crop.isNotEmpty()) require(layout == "picture" && PictureDetail.valid(page.crop)) {
            "A picture crop needs left, top, right and bottom fractions inside the image."
        }
        if (layout == "picture" && page.reveal) require(page.crop.isNotEmpty()) { "Select a crop to reveal." }
        if (layout == "side") {
            require(page.zone.isEmpty()) { "A side swap uses both Main and Side." }
            require(page.points.all { it.title.isEmpty() && it.detail.isEmpty() && it.value.isEmpty() }) {
                "A side swap displays prints. Put the reason for the swap in the body or notes."
            }
        }
        if (layout in setOf("index", "sequence")) require(page.points.all { it.title.isNotBlank() }) { "Give each point a heading." }
        if (layout == "group") {
            require(page.zone.isNotEmpty() && page.cards.size in 1..6 && page.cards.distinct().size == page.cards.size) {
                "A group needs one zone and 1 to 6 different passcodes. Copy counts come from the deck."
            }
            require(page.points.isEmpty() || page.points.size == page.cards.size && page.points.all {
                it.title.isNotBlank() && it.card == null && it.detail.isEmpty() && it.value.isEmpty()
            }) { "Give each card one short label, or leave points empty to use its printed name." }
        }
        if (layout == "cover") require(page.cards.size <= 3 && (page.image.isEmpty() || page.cards.isEmpty())) {
            "Choose up to three cover cards or an image."
        }
        if (layout == "metric") require(page.cards.size <= 5) { "Use up to five cards beside a figure." }
        if (layout == "link") {
            require(page.address.length in 10..384 && Regex("""https://[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}(?:[/?#][!-~]*)?""").matches(page.address)) {
                "Give the QR code a short HTTPS address with a complete domain."
            }
        } else require(page.address.isEmpty()) { "Use a link slide for a scannable address." }
        val ids = page.cards + page.points.mapNotNull { it.card }
        ids.distinct().forEach { id ->
            require(card(id) != null) { "Card $id is missing from this device’s card library." }
            if (page.zone.isNotEmpty()) require(id in deck.section(page.zone)) { "${card(id)?.name} is absent from ${zoneName(page.zone)}." }
        }
        page.partner?.let { require(card(it) != null) { "Missing partner print $it." } }
        if (layout in setOf("card", "slot")) {
            require(page.cards.size == 1 && page.zone.isNotEmpty()) { "A card slide needs one passcode and its zone." }
        }
        if (layout == "pair") {
            require(page.zone == DeckSnapshot.SECTION_MAIN) { "Count pairs from the Main Deck." }
            openingPair(page.cards, page.hand ?: 5)
        } else require(page.hand == null) { "Only a pair slide takes a hand size." }
        if (layout == "totals") {
            require(page.total == null && page.prior == null && countsAgainst(page.target ?: 0).isNotEmpty()) {
                "Choose a Level or Rank with a payable total in this Extra Deck."
            }
        } else if (layout == "cannons" || layout == "slot" || layout == "resolution") {
            val t = requireNotNull(page.total) { "Give the card count." }
            val m = requireNotNull(page.target) { "Give the opposing Level or Rank." }
            if (layout == "slot") {
                require(page.zone == DeckSnapshot.SECTION_EXTRA && page.prior == null &&
                    example(t, m, focus = page.cards.single()) != null) {
                    "This example must use the selected Extra Deck card in a fresh payment."
                }
            }
            require(example(t, m, page.prior) != null) {
                if (page.prior == null) "This Extra Deck cannot pay $t against $m using a fresh pair and a Fusion."
                else "This Extra Deck cannot banish a fresh triple and return the earlier Xyz at $t against $m."
            }
        } else require(page.total == null && page.target == null && page.prior == null) { "Only a Cannons slide takes a total and target." }
        require(page.title.isNotBlank() || layout in setOf("card", "slot")) { "Give this slide a title." }
        require(page.image.isEmpty() || layout in setOf("cover", "picture", "link")) { "Use a cover, link or picture layout for an image." }
        require(page.emblem.isEmpty() || layout == "cover") { "Use the emblem on a cover." }
        require(page.companion.isEmpty() || layout == "cover" && page.image.isNotEmpty()) { "A second figure needs a cover image." }
        require(page.pictures().all(IMAGE_KEY::matches)) { "Invalid image key." }
    }

    /** Used by the editor preview, insertion, AI and imports. Respect an already customised OBS zone. */
    fun make(page: ProfilePage, camera: WebcamZone, images: Map<String, String> = emptyMap()): Slide {
        checkPage(page)
        for (key in page.pictures()) require(!images[key].isNullOrBlank()) { "Supply $key in the artwork folder." }
        return EditorialSlides.make(this, page, camera, images)
    }

    fun compile(plan: ProfilePlan, id: String, now: Long, images: Map<String, String> = emptyMap()): Presentation {
        require(plan.format == ProfilePlan.FORMAT && plan.deckId == deck.deckId.orEmpty()) { "This outline belongs to a different deck." }
        require(plan.pages.size in 1..500 && plan.name.isNotBlank()) { "Name the profile and give it 1 to 500 slides." }
        require(plan.listStamp.isEmpty() || plan.listStamp == listStamp) { "The Main, Extra or Side Deck changed. Check the list before importing." }
        for ((key, stamp) in plan.chapters) require(stamps[key] == stamp) { "The guide changed at “${chapters[key]?.title ?: key}”. Check the source." }
        require(plan.camera == OFF || plan.camera in WebcamZone.PRESETS && plan.camera != WebcamZone.CUSTOM) { "Unknown camera position." }
        val theme = requireNotNull(Themes.named(plan.theme)) { "Unknown theme “${plan.theme}”." }
        val camera = WebcamZone(enabled = plan.camera != OFF, preset = plan.camera.takeIf { it != OFF } ?: WebcamZone.BOTTOM_RIGHT,
            shape = WebcamZone.SHAPE_RECT, fill = WebcamZone.FILL_NONE, borderWidth = 0f)
        var section = ""
        val pages = plan.pages.mapIndexed { i, page ->
            try {
                val marker = page.section.trim()
                val startsSection = marker.isNotEmpty() && marker != section
                if (startsSection) section = marker
                make(page.copy(section = if (startsSection) marker else ""), camera, images)
            } catch (ex: IllegalArgumentException) {
                throw IllegalArgumentException("Slide ${i + 1}. ${ex.message}", ex)
            }
        }
        val p = Presentation(id, plan.name, now, now, Presentation.STYLE_SLIDES, deck, theme.id,
            webcam = camera, slides = pages, creator = plan.creator, profile = origin(plan.complete))
        if (plan.complete) {
            val missing = ProfileReview.uncovered(p)
            require(missing.isEmpty()) {
                "No card slide for " + missing.joinToString { (z, n) -> "${zoneName(z)} / ${card(n)?.name ?: n}" } + "."
            }
        }
        return p
    }

    companion object {
        const val OFF = "OFF"
        val IMAGE_KEY = Regex("[A-Za-z0-9_-]{1,96}\\.(?:png|webp|jpg|jpeg)")
        val ZONES = listOf(DeckSnapshot.SECTION_MAIN, DeckSnapshot.SECTION_EXTRA, DeckSnapshot.SECTION_SIDE)
        fun zoneName(zone: String): String = when (zone) {
            DeckSnapshot.SECTION_MAIN -> "Main Deck"
            DeckSnapshot.SECTION_EXTRA -> "Extra Deck"
            DeckSnapshot.SECTION_SIDE -> "Side Deck"
            else -> "Deck"
        }
    }
}
