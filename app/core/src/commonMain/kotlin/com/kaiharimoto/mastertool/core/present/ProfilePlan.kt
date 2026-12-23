package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.CardStats
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.Serializable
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
)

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
    val notes: String = "",
    val chapters: List<String> = emptyList(),
    val topic: String = "",
    val credit: String = "",
    val reveal: Boolean = false,
    val total: Int? = null,
    val target: Int? = null,
)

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
        val ids = page.cards + page.points.mapNotNull { it.card }
        ids.distinct().forEach { id ->
            require(card(id) != null) { "Card $id is missing from this device’s card library." }
            if (page.zone.isNotEmpty()) require(id in deck.section(page.zone)) { "${card(id)?.name} is absent from ${zoneName(page.zone)}." }
        }
        if (page.layout == "card") {
            require(page.cards.size == 1 && page.zone.isNotEmpty()) { "A card slide needs one passcode and its zone." }
        }
        if (page.layout == "cannons") {
            val t = requireNotNull(page.total) { "Give the card count." }
            val m = requireNotNull(page.target) { "Give the opposing Level or Rank." }
            require(t in 1..100 && m in 1..13 && cannons.solve(t, m) != null) {
                "This Extra Deck cannot pay $t against $m using a fresh pair and a Fusion."
            }
        } else require(page.total == null && page.target == null) { "Only a Cannons slide takes a total and target." }
        require(page.title.isNotBlank() || page.layout == "card") { "Give this slide a title." }
        require(page.image.isEmpty() || page.layout in setOf("cover", "picture")) { "Use a cover or picture layout for an image." }
        require(page.image.isEmpty() || IMAGE_KEY.matches(page.image)) { "Invalid image key." }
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
        val pages = plan.pages.mapIndexed { i, page ->
            try {
                checkPage(page)
                if (page.image.isNotEmpty()) require(!images[page.image].isNullOrBlank()) { "Supply ${page.image} in the artwork folder." }
                EditorialSlides.make(this, page, camera, images[page.image])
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
