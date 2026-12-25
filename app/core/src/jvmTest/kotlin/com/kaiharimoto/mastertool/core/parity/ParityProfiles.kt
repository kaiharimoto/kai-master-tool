package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.Anim
import com.kaiharimoto.mastertool.core.present.DeckFocus
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.EditorialSlides
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Fill
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.PictureDetail
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.PriorCannons
import com.kaiharimoto.mastertool.core.present.ProfileBrief
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfilePage
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.ProfilePoint
import com.kaiharimoto.mastertool.core.present.ProfileReasons
import com.kaiharimoto.mastertool.core.present.ProfileReview
import com.kaiharimoto.mastertool.core.present.Run
import com.kaiharimoto.mastertool.core.present.RunStyle
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.SnapGroup
import com.kaiharimoto.mastertool.core.present.SpeakerCues
import com.kaiharimoto.mastertool.core.present.countsAgainst
import com.kaiharimoto.mastertool.core.present.example
import com.kaiharimoto.mastertool.core.present.openingPair
import com.kaiharimoto.mastertool.core.present.pictureCards
import com.kaiharimoto.mastertool.core.present.pictureNames
import com.kaiharimoto.mastertool.core.present.profileFacts
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/*
 * R7.7c, deck profiles made from a guide (`docs/PRESENT-PROFILES.md`). `profile-plan` reads, refuses and compiles an
 * outline; `profile-slides` lays its pages out and works out their figures; `profile-guide` writes one from a guide, with
 * the brief and the speaker's sheet; `profile-review` checks a talk against the list and the guide as they are now.
 *
 * A deck, a guide and a library go in as they are stored, every name in them made up. A fresh id is random, so it is
 * answered as its first letter and its place among those of its letter ([tidy]), after its shape is checked.
 */
internal object ParityProfiles {
    fun lanes(): List<ParityLane> = listOf(plans(), slides(), guides(), reviews())

    private const val HERE = "com.kaiharimoto.mastertool.core.present"

    // ---- what the lanes share -----------------------------------------------------------------------------------------

    private fun id(n: Int) = 900000000 + n

    /** A card of the library: its number, name, type, frame, level and text. */
    private fun card(n: Int, name: String, frame: String, level: Int? = 4) =
        Card(CardId(id(n)), name, if (frame == "spell") "Spell Card" else "Made-up Monster", frame, "What $name does.", level = level)

    private val library: List<Card> = listOf(
        card(1, "Lantern Keeper", "effect"), card(2, "Lantern Bearer", "effect"), card(3, "Wick Trimmer", "effect", 3), card(4, "Oil Merchant", "normal", 2),
        card(5, "Night Market", "spell", null), card(6, "Long Procession", "spell", null), card(7, "Paper Moth", "effect", 1), card(8, "Tidal Bell", "effect", 7),
        card(9, "The Lamplighter\u2019s Very Patient Apprentice", "effect", 5), card(10, "Harbour Fog", "trap", null), card(11, "Glass Heron", "effect", 6), card(12, "Rope Bridge", "spell", null),
        // Another print of the first: its own number, the same name.
        card(101, "Lantern Keeper", "effect"),
        card(21, "Copper Beacon", "xyz", 4), card(22, "Silver Beacon", "xyz", 4), card(23, "Fog Signal", "xyz_pendulum", 5), card(24, "Deep Buoy", "xyz", 7), card(25, "Twin Lantern", "fusion", 4),
        card(26, "Moth of Many Lamps", "fusion", 4), card(27, "Harbour Giant", "fusion_pendulum", 8), card(28, "Spark", "fusion", 1), card(29, "Linked Pier", "link", null), card(30, "Still Water", "synchro", 6),
        card(31, "Storm Shutter", "trap", null), card(32, "Salt Line", "spell", null),
    )

    private fun three(vararg ns: Int) = ns.flatMap { n -> List(3) { id(n) } }

    private val deck = DeckSnapshot(
        "d1", "Lantern Parade", three(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11) + listOf(id(12), id(12), id(101)) + List(4) { id(12) }.take(0),
        listOf(21, 22, 23, 23, 24, 25, 26, 27, 28, 29, 30).map(::id), listOf(31, 31, 32, 2, 12).map(::id),
        listOf(SnapGroup("g2", "Bridges", 3, 1), SnapGroup("g1", "Openers", 1, 0), SnapGroup("g3", "Nobody", 5, 2)),
        (listOf(1, 2, 3, 4, 7, 9, 11, 101).map { id(it) to "g1" } + listOf(5, 6, 21).map { id(it) to "g2" } + (id(8) to "gone")).toMap(),
        takenAt = 7L,
    )

    private fun section(title: String, id: String, vararg blocks: Block) = GuideBook.Section(id, title, blocks.toList())

    private fun notes(vararg cards: Triple<String, String, Int>, comparison: Boolean = false) = Block.CardNotes(cards.map { (c, n, k) -> ReaderGuide.RoleCard(c, n, k) }, comparison = comparison)

    private const val LONG = "It opens the line on its own, e.g. off a single draw, and it never asks for a second card. Everything after that is a bonus, so hold the rest until the other player has shown what they hold and count again."

    private val guide = GuideBook(
        "How to Lead a Parade", bigIdea = "**Two** [[Lantern Keeper|keepers]] and any [[Wick Trimmer]] win the first turn. See [[#c-lines]] and [[#s-side]], [[#nowhere]] and [[^n1]].",
        roles = listOf(
            ReaderGuide.Role("Openers", listOf(ReaderGuide.RoleCard("Oil Merchant", "Sells what the others burn.", 3), ReaderGuide.RoleCard("lantern keeper", "Never read: the chapter says it better.", 3), ReaderGuide.RoleCard("Rope Bridge", "Said twice.", 2), ReaderGuide.RoleCard("Rope Bridge", "Said again."))),
        ),
        chapters = listOf(
            GuideBook.Chapter(
                "c-list", "The deck", "The whole of it in one look.",
                listOf(
                    section("The list", "s-list", Block.Cells(captions = mapOf("Openers" to "Any one of [[Lantern Keeper|these]] starts.", "Side Deck" to LONG, "Bridges" to "Named twice.", "Nobody" to " ", "Main Deck" to "Of the pile.", "Other cards" to "Of the rest."))),
                    section("Again", "s-again", Block.Cells(captions = mapOf("Bridges" to "Named twice, the second time.", "Extra Deck" to "The lamps stay lit."))),
                    section("Monsters", "s-mon", notes(Triple("Lantern Keeper", LONG, 3), Triple("Lantern Bearer", "Follows the first.", 2), Triple("Glass Heron", " ", 1), Triple("Someone Else", "Not in the deck.", 1))),
                ),
                deckPrint = "0123", notesHash = "4567", part = "Before you play",
            ),
            GuideBook.Chapter(
                "c-lines", "Lines", "",
                listOf(
                    section("Main-deck spells", "s-main", Block.Text("Open with [[Night Market]]. Then [[Long Procession]] and [[night market]], [[Paper Moth]], [[Tidal Bell]], [[Harbour Fog]]."), notes(Triple("Night Market", "The best turn one.", 3), Triple("Rope Bridge", "For the main pile.", 2))),
                    section("Compared", "s-two", notes(Triple("Paper Moth", "Beside another, never a reason.", 3), comparison = true)),
                ),
            ),
            GuideBook.Chapter(
                "c-side", "Siding", "**When** the fog comes in, [[Storm Shutter]] goes in.",
                listOf(section("Cards", "s-side", notes(Triple("Storm Shutter", "It stops the second push.", 2), Triple("Salt Line", "One is enough.", 2), Triple("Lantern Bearer", "The spare copy is for the mirror.", 0)))),
            ),
            GuideBook.Chapter("c-extra", "\u30a8\u30af\u30b9\u30c8\u30e9\u30c7\u30c3\u30ad", "", listOf(section("Lamps", "s-x", notes(Triple("Copper Beacon", "\u6700\u521d\u306e\u4e00\u679a\u3002\u6b21\u306f\u4e8c\u679a\u76ee\u3002", 1), Triple("Fog Signal", "First said.", 2), Triple("Fog Signal", "Then said another way.", 2), Triple("Deep Buoy", "Said once.", 1), Triple("Deep Buoy", "Said once.", 1))))),
            GuideBook.Chapter("c-plain", "Closing words", "", listOf(GuideBook.Section("s-1", "One", emptyList()), GuideBook.Section("s-2", " ", emptyList()), GuideBook.Section("s-3", "Three", emptyList()))),
            GuideBook.Chapter("", "Planned later"),
        ),
        deckPrint = "0123", notesHash = "89ab", writingStyle = "PRIVATE-STYLE", methodology = "PRIVATE-METHOD",
        cardAliases = linkedMapOf(
            "Keeper" to "Lantern Keeper", "keep" to "Lantern Keeper", "Trim" to "Wick Trimmer", "TRIM" to "Oil Merchant", "Paper Moth" to "Tidal Bell", " " to "Glass Heron", "Heron, the glass one" to "Glass Heron",
            "Bear\u0007er" to "Lantern Bearer", "Glass\u0085" to "Glass Heron", "Oil-Merchant" to "Oil Merchant", "Rope Bridge" to "Long Procession", "Wick" to "Wick Trimmer", "WICK" to "Somebody's longer card", "Moth" to "Nobody's card", "Apprentice" to "the lamplighter's very patient apprentice",
        ),
    )

    /** What a compile rests on: a deck, a guide, and the cards a device has. */
    class Source(val name: String, val deck: DeckSnapshot, val guide: GuideBook?, val cards: List<Card> = library) {
        val inputs by lazy { ProfileInputs(deck, guide) { n -> cards.firstOrNull { it.id.value == n } } }

        fun said(): Map<String, Any?> = mapOf(
            "deck" to PresentCodec.json.encodeToString(DeckSnapshot.serializer(), deck), "guide" to guide?.let { GuideBook.json.encodeToString(GuideBook.serializer(), it) },
            "cards" to cards.map { listOf(it.id.value, it.name, it.type, it.frameType, it.level, it.description) },
        )
    }

    private val main = Source("the parade", deck, guide)

    private val sources = listOf(
        main, Source("no guide", deck, null), Source("a guide of nothing", deck, GuideBook("Untitled")),
        Source("no side deck, no groups and no name", deck.copy(deckId = null, name = " ", side = emptyList(), groups = emptyList(), assignments = emptyMap(), fitted = deck.main.reversed()), guide),
        Source("fitted another way", deck.copy(fitted = deck.main.sortedDescending()), guide.copy(chapters = guide.chapters.reversed(), roles = emptyList())),
        Source("a card the device lacks", deck.copy(main = deck.main + id(77)), guide), Source("an empty deck", DeckSnapshot("d0", "Nothing"), guide),
        Source("a small one", DeckSnapshot("d2", "Two lamps", listOf(1, 1, 2).map(::id), listOf(21, 21, 25).map(::id), listOf(id(1)), listOf(SnapGroup("a", "Side Deck"), SnapGroup("b", "Openers"), SnapGroup("c", "Openers", order = 1)), mapOf(id(1) to "a", id(2) to "b")), guide),
        Source("chapters with one id and with none", deck, guide.copy(chapters = guide.chapters.map { it.copy(id = if (it.id == "c-lines") "c-list" else if (it.id == "c-side") "" else it.id) })),
        Source("one card of each pile", DeckSnapshot("d3", "One", listOf(id(5)), listOf(id(29)), listOf(id(5))), guide),
    ) + orders()

    /** A pile told in its groups' order (pull request 25): a set stands once in what is fitted, and may be gone or new. */
    private fun orders(): List<Source> {
        val told = deck.copy(main = deck.main.reversed() + listOf(5, 1, 32).map(::id), fitted = listOf(8, 7, 3, 42, 6, 3, 101).map(::id))
        return listOf(
            "sets" to told, "sets, as they lie" to told.copy(arrangement = "AS_IS"), "sets, apart" to told.copy(arrangement = "SEPARATE"), "sets, no groups" to told.copy(groups = emptyList()),
            "nothing" to told.copy(fitted = emptyList()), "nothing, no groups" to told.copy(fitted = emptyList(), groups = emptyList()), "nobody in a group" to told.copy(assignments = emptyMap()),
            "two groups of one id" to told.copy(groups = told.groups + SnapGroup("g1", "Openers again", 4, 9)),
        ).map { (name, d) -> Source("fitted by $name", d, guide) }
    }

    private fun plan(p: ProfilePlan) = Json { encodeDefaults = false }.encodeToString(ProfilePlan.serializer(), p)

    private fun page(p: ProfilePage) = Json.encodeToString(ProfilePage.serializer(), p)

    private fun camera(z: WebcamZone) = PresentCodec.json.encodeToString(WebcamZone.serializer(), z)

    /** What came of it, or why not: what the reader of a document says in its own words is only that it does not read. */
    private fun outcome(block: () -> Any?): Map<String, Any?> = try {
        mapOf("ok" to block())
    } catch (e: SerializationException) {
        mapOf("unread" to true)
    } catch (e: IllegalArgumentException) {
        mapOf("refused" to e.message)
    } catch (e: IllegalStateException) {
        mapOf("state" to e.message)
    }

    /** Every fresh id by its letter and its place; one that is not a letter and eight of the alphabet, or comes twice, throws. */
    private fun tidy(p: Presentation): Presentation {
        val given = HashMap<String, String>()
        val counts = HashMap<Char, Int>()
        fun fresh(id: String): String {
            check(Regex("[seag][a-z0-9]{8}").matches(id) && id !in given) { "not a fresh id: $id" }
            val n = (counts[id[0]] ?: 0) + 1
            counts[id[0]] = n
            return "${id[0]}$n".also { given[id] = it }
        }
        fun e(e: Element) = e.copy(id = fresh(e.id), group = e.group?.let { given[it] ?: fresh(it) }, animations = e.animations.map { it.copy(id = fresh(it.id)) })
        return p.copy(slides = p.slides.map { s -> s.copy(id = fresh(s.id), elements = s.elements.map(::e)) })
    }

    private fun tidy(s: Slide): Slide = tidy(Presentation("p", "n", slides = listOf(s))).slides.single()

    private fun doc(p: Presentation) = PresentCodec.json.encodeToString(Presentation.serializer(), p)

    private fun doc(s: Slide) = PresentCodec.json.encodeToString(Slide.serializer(), s)

    private val images = mapOf("a.png" to "kept-a.png", "b.jpg" to "kept-b.jpg", "blank.webp" to " ")

    /** One page of every layout, each as a person might write it, with all it can hold. */
    private val pages: List<ProfilePage> = run {
        val points = listOf(ProfilePoint("First", "What it does", id(1)), ProfilePoint("Second", "And then", null, "2nd"), ProfilePoint("Third", " ", id(5), "3"), ProfilePoint("Fourth", "Last of all"))
        val out = listOf(1, 3).map { ProfilePoint("", card = id(it)) }
        val more = ProfilePage("", "A title\nover two lines", "Part one", "A label", "The words said.\nOver two lines.", "A detail", notes = "PRIVATE-NOTE\n---\nPRIVATE-CLICK", credit = "PRIVATE-CREDIT", reveal = true, chapters = listOf("c-lines", "c-list"), topic = "s-mon")
        listOf(
            more.copy(layout = "cover", cards = listOf(1, 2, 3).map(::id), reveal = false), more.copy(layout = "cover", image = "a.png", reveal = false), more.copy(layout = "cover", image = "a.png", emblem = "b.jpg", companion = "b.jpg", reveal = false),
            more.copy(layout = "card", zone = "M", cards = listOf(id(2)), partner = id(3)), more.copy(layout = "card", title = " ", zone = "S", cards = listOf(id(2)), body = "", aside = "", reveal = false),
            more.copy(layout = "row", cards = (1..8).map(::id)), more.copy(layout = "index", body = "", points = points), more.copy(layout = "index", body = "", aside = "", points = points + points.take(2)),
            more.copy(layout = "sequence", points = points), more.copy(layout = "sequence", points = listOf(points[1], points[3]), body = ""), more.copy(layout = "metric", metric = "61%", cards = listOf(id(1), id(6)), reveal = false),
            more.copy(layout = "spread", zone = "M", aside = "", reveal = false), more.copy(layout = "spread", zone = "E", aside = "", reveal = false), more.copy(layout = "cannons", aside = "", total = 12, target = 8), more.copy(layout = "cannons", aside = "", total = 14, target = 8, prior = PriorCannons(12, 8)),
            more.copy(layout = "picture", image = "a.png", crop = listOf(0.1f, 0.2f, 0.5f, 0.75f)), more.copy(layout = "picture", image = "b.jpg", crop = listOf(0f, 0f, 1f, 1f), reveal = false), more.copy(layout = "picture", image = "b.jpg", reveal = false),
            more.copy(layout = "side", cards = listOf(id(31), id(31)), points = out), more.copy(layout = "group", zone = "M", cards = listOf(id(1), id(9), id(101))), more.copy(layout = "group", zone = "E", cards = listOf(id(23)), points = listOf(ProfilePoint("Signal")), reveal = false),
            more.copy(layout = "link", address = "https://example.org/", reveal = false), more.copy(layout = "link", address = "https://example.org/parade?a=1", image = "a.png", reveal = false),
            more.copy(layout = "pair", zone = "M", cards = listOf(id(1), id(2), id(3)), reveal = false), more.copy(layout = "pair", zone = "M", cards = listOf(id(101), id(12)), hand = 6, reveal = false), more.copy(layout = "totals", target = 8), more.copy(layout = "totals", target = 9), more.copy(layout = "totals", target = 12),
            more.copy(layout = "slot", zone = "E", cards = listOf(id(26)), aside = "", total = 12, target = 8), more.copy(layout = "slot", title = "", zone = "E", cards = listOf(id(22)), aside = "", total = 12, target = 8, reveal = false),
            more.copy(layout = "resolution", aside = "", total = 12, target = 8), more.copy(layout = "resolution", aside = "", total = 14, target = 8, prior = PriorCannons(12, 8), reveal = false),
        )
    }

    /** One field of a page changed, whatever its layout makes of it. */
    private val changes: List<Pair<String, (ProfilePage) -> ProfilePage>> = run {
        fun points(n: Int) = List(n) { ProfilePoint("P${it + 1}") }
        fun side(vararg ns: Int) = ns.map { ProfilePoint("", card = id(it)) }
        listOf<Pair<String, (ProfilePage) -> ProfilePage>>(
            "as it is" to { it }, "no title" to { it.copy(title = "") }, "a blank title" to { it.copy(title = " ") }, "no label" to { it.copy(label = "") }, "no body" to { it.copy(body = "") }, "a blank body" to { it.copy(body = " ") }, "a body" to { it.copy(body = "Said.") },
            "no aside" to { it.copy(aside = "") }, "a blank aside" to { it.copy(aside = " ") }, "an aside" to { it.copy(aside = "Small.") }, "a metric" to { it.copy(metric = "7") }, "no metric" to { it.copy(metric = "") }, "a blank metric" to { it.copy(metric = " ") },
            "no zone" to { it.copy(zone = "") }, "zone M" to { it.copy(zone = "M") }, "zone E" to { it.copy(zone = "E") }, "zone S" to { it.copy(zone = "S") }, "zone X" to { it.copy(zone = "X") },
            "no cards" to { it.copy(cards = emptyList()) }, "one card" to { it.copy(cards = listOf(id(1))) }, "a side card" to { it.copy(cards = listOf(id(32))) }, "two cards" to { it.copy(cards = listOf(id(1), id(2))) }, "one card twice" to { it.copy(cards = listOf(id(31), id(31))) }, "a card three times" to { it.copy(cards = listOf(id(31), id(31), id(31))) },
            "five cards" to { it.copy(cards = (1..5).map(::id)) }, "six cards" to { it.copy(cards = (1..6).map(::id)) }, "seven cards" to { it.copy(cards = (1..7).map(::id)) }, "nine cards" to { it.copy(cards = (1..9).map(::id)) }, "a card not here" to { it.copy(cards = listOf(id(77))) },
            "an Xyz" to { it.copy(cards = listOf(id(21))) }, "a link" to { it.copy(cards = listOf(id(29))) },
            "no points" to { it.copy(points = emptyList()) }, "a point" to { it.copy(points = points(1)) }, "two points" to { it.copy(points = points(2)) }, "four points" to { it.copy(points = points(4)) }, "five points" to { it.copy(points = points(5)) }, "seven points" to { it.copy(points = points(7)) },
            "a point with no heading" to { it.copy(points = points(2) + ProfilePoint(" ", "x")) }, "a point of a card" to { it.copy(points = side(1)) }, "points of a card four times" to { it.copy(points = side(1, 1, 1, 1), cards = listOf(id(31), id(31), id(32), id(2))) }, "a point of a card not here" to { it.copy(points = listOf(ProfilePoint("x", card = id(77)))) },
            "points with details" to { it.copy(points = points(2).map { p -> p.copy(detail = "d") }) }, "points with values" to { it.copy(points = points(2).map { p -> p.copy(value = "v") }) }, "bare points" to { it.copy(points = List(2) { ProfilePoint("") }) },
            "an image" to { it.copy(image = "a.png") }, "no image" to { it.copy(image = "") }, "an image by its path" to { it.copy(image = "../a.png") }, "an image not given" to { it.copy(image = "c.png") }, "an image given blank" to { it.copy(image = "blank.webp") }, "an image of another kind" to { it.copy(image = "a.gif") },
            "a crop" to { it.copy(crop = listOf(0.25f, 0f, 1f, 0.5f)) }, "no crop" to { it.copy(crop = emptyList()) }, "a crop upside down" to { it.copy(crop = listOf(0.5f, 0f, 0.2f, 1f)) }, "a crop of three" to { it.copy(crop = listOf(0f, 0f, 1f)) }, "a crop past the edge" to { it.copy(crop = listOf(0f, 0f, 1f, 1.01f)) },
            "an emblem" to { it.copy(emblem = "b.jpg") }, "an emblem not given" to { it.copy(emblem = "c.png") }, "a companion" to { it.copy(companion = "b.jpg") },
            "an address" to { it.copy(address = "https://example.org") }, "no address" to { it.copy(address = "") }, "a partner" to { it.copy(partner = id(6)) }, "a partner not here" to { it.copy(partner = id(77)) },
            "a prior" to { it.copy(prior = PriorCannons(12, 8)) }, "a prior that pays nothing" to { it.copy(prior = PriorCannons(9, 5)) }, "no prior" to { it.copy(prior = null) }, "five in hand" to { it.copy(hand = 5) }, "seven in hand" to { it.copy(hand = 7) },
            "a chapter not there" to { it.copy(chapters = listOf("c-gone")) }, "a chapter twice" to { it.copy(chapters = listOf("c-list", "c-list")) }, "no chapters" to { it.copy(chapters = emptyList(), topic = "") }, "a topic with no chapter" to { it.copy(chapters = emptyList()) }, "a topic of another" to { it.copy(topic = "s-side") },
            "revealed" to { it.copy(reveal = true) }, "all at once" to { it.copy(reveal = false) }, "no total" to { it.copy(total = null) }, "no target" to { it.copy(target = null) }, "a total" to { it.copy(total = 12) }, "a total with no way" to { it.copy(total = 13) }, "a target" to { it.copy(target = 8) }, "a target of 40" to { it.copy(target = 40) },
        )
    }

    private val corner = WebcamZone(true, WebcamZone.BOTTOM_RIGHT, shape = WebcamZone.SHAPE_RECT, fill = WebcamZone.FILL_NONE, borderWidth = 0f)

    /** A page drawn from a source: one of [pages] with a few changes, its cards sometimes any of the library's. */
    private fun drawn(r: SplitMix): ProfilePage {
        var p = pages[r.below(pages.size)]
        repeat(r.below(3)) { p = changes[r.below(changes.size)].second(p) }
        fun any() = library[r.below(library.size)].id.value
        if (r.below(3) == 0) p = p.copy(cards = p.cards.map { if (r.below(2) == 0) any() else it })
        if (r.below(3) == 0) p = p.copy(points = p.points.map { it.copy(card = it.card?.let { any() }) })
        if (p.total != null && r.below(2) == 0) p = p.copy(total = r.between(3, 26), target = r.between(1, 13))
        if (p.target != null && p.layout == "totals") p = p.copy(target = r.between(1, 13))
        if (p.prior != null && r.below(2) == 0) p = p.copy(prior = PriorCannons(r.between(3, 26), r.between(1, 13)))
        return p
    }

    /** [ids] in an order drawn from [r]. */
    private fun mixed(ids: List<Int>, r: SplitMix) = ids.map { it to r.next() }.sortedBy { it.second }.map { it.first }

    /** A deck of the library's cards, drawn: any number of copies, any groups, a card in more piles than one. */
    private fun deck(r: SplitMix): DeckSnapshot {
        fun pile(n: Int, of: IntRange) = List(n) { library[of.first + r.below(of.last - of.first + 1)].id.value }
        val main = pile(r.between(0, 45), 0..12)
        val groups = List(r.below(4)) { SnapGroup("g$it", listOf("Openers", "Bridges", "Side Deck", "Extra Deck", "Openers")[r.below(5)], order = r.below(3)) }
        val assigned = main.distinct().filter { groups.isNotEmpty() && r.below(4) > 0 }.associateWith { groups[r.below(groups.size)].id }
        return DeckSnapshot("d1", if (r.below(5) == 0) "" else "Drawn", main, pile(r.below(16), 13..22), pile(r.below(8), 0..24), groups, assigned, if (r.below(3) == 0) mixed(main, SplitMix(r.next())) else emptyList())
    }

    // ---- profile-plan -------------------------------------------------------------------------------------------------

    /** One of each kind of value a property may be given. */
    private val values = listOf(
        "null", "\"\"", "\"word\"", "word", "7", "-1", "2.5", "\"3\"", "1e3", "2147483648", "NaN", "true", "\"false\"", "[]", "[1,2]", "[\"a\",null]", "[\"a\"]", "[0.5,1]", "{}", """{"q":"r"}""", """{"total":1,"target":2}""", "\"neue-profile/1\"", """[{"title":"t"}]""", """[{"layout":"row"}]""",
    )

    private val shapes = listOf(
        Triple("the outline", "<>", listOf("format", "deckId", "name", "creator", "theme", "camera", "listStamp", "chapters", "complete", "pages", "later")),
        Triple("a page", """{"deckId":"d1","name":"n","pages":[<>]}""", listOf("layout", "title", "section", "label", "body", "aside", "metric", "zone", "cards", "points", "image", "crop", "emblem", "companion", "address", "partner", "prior", "hand", "notes", "chapters", "topic", "credit", "reveal", "total", "target", "later")),
        Triple("a point", """{"deckId":"d1","name":"n","pages":[{"layout":"row","points":[<>]}]}""", listOf("title", "detail", "card", "value", "later")),
        Triple("a prior", """{"deckId":"d1","name":"n","pages":[{"layout":"row","prior":<>}]}""", listOf("total", "target", "later")),
    )
    private val needs = mapOf("the outline" to listOf("deckId" to "\"d1\"", "name" to "\"n\"", "pages" to "[]"), "a page" to listOf("layout" to "\"row\""), "a point" to listOf("title" to "\"t\""), "a prior" to listOf("total" to "1", "target" to "2"))

    private fun read(text: String) = outcome { ProfilePlan.read(text).let { mapOf("written" to ProfilePlan.write(it), "evidence" to outcome { it.requireEvidence(); true }) } }

    /** Outlines compiled: a page of each kind, and the whole of a guide's, less and more than a plan may be. */
    private fun compiled(): List<Triple<String, Source, ProfilePlan>> = buildList {
        val stamps = main.inputs.stamps
        val whole = ProfilePlan(deckId = "d1", name = "The parade", creator = "Rill", listStamp = main.inputs.listStamp, chapters = stamps, pages = pages)
        val one = whole.copy(pages = pages.take(1))
        fun a(name: String, p: ProfilePlan, of: Source = main) = add(Triple(name, of, p))
        a("a page of every kind", whole)
        for (where in WebcamZone.PRESETS + listOf("OFF", "off", "", "MIDDLE")) a("the camera at \"$where\"", whole.copy(camera = where, pages = pages.take(if (where in WebcamZone.PRESETS) 4 else 1)))
        for (look in listOf("neue", "Neue Ink", "NEUE UI", "neue-paper", "neue light", "neue_dark", "neue-ui-dark", "paper", "master ui", "gone", "")) a("the look \"$look\"", one.copy(theme = look))
        a("another format", one.copy(format = "neue-profile/2")); a("another deck", one.copy(deckId = "d2")); a("no pages", one.copy(pages = emptyList())); a("500 pages", one.copy(pages = List(500) { ProfilePage("row") })); a("500 pages and one", one.copy(pages = List(501) { ProfilePage("row") })); a("a blank name", one.copy(name = " "))
        a("another list", one.copy(listStamp = "changed")); a("no list stamp", one.copy(listStamp = "", chapters = emptyMap())); a("a chapter that changed", one.copy(chapters = stamps + ("c-side" to "changed"))); a("a chapter that went", one.copy(chapters = mapOf("c-gone" to "x")))
        a("complete, and it is not", whole.copy(complete = true)); a("complete, and only the unknown is missing", whole.copy(complete = true, listStamp = ""), sources[5])
        a("no deck to belong to", one.copy(deckId = "", listStamp = "", chapters = emptyMap(), pages = listOf(ProfilePage("spread", "All of it", zone = "M"))), sources[3])
        a("a deck fitted another way", one.copy(listStamp = "", chapters = emptyMap(), pages = listOf(ProfilePage("spread", "All of it", zone = "M"))), sources[4])
        a("an empty pile laid out", one.copy(listStamp = "", chapters = emptyMap(), pages = listOf(ProfilePage("spread", "All of it", zone = "S")), deckId = ""), sources[3])
        a("a card the device lacks, laid out", one.copy(listStamp = "", chapters = emptyMap(), pages = listOf(ProfilePage("spread", "All of it", zone = "M"))), sources[5])
        val said = listOf("One", " One ", "", "Two", "One", " ", "One", "One\n")
        a("sections that run on", one.copy(pages = said.map { pages[4].copy(section = it) })); a("the second page wrong", one.copy(pages = listOf(pages[4], pages[4].copy(zone = "E"))))
    }

    private fun compile(s: Source, p: ProfilePlan) = outcome { doc(tidy(s.inputs.compile(p, "p1", 12L, images))) }

    private fun plans(): ParityLane {
        val a = Asking()
        a.ask("constants", "constants") { listOf(ProfilePlan.FORMAT, ProfileInputs.OFF, ProfileInputs.ZONES.joinToString(), EditorialSlides.layouts.joinToString()) }
        val zones = listOf("M", "E", "S", "", "m")
        a.ask("piles by name", "zones", "words" to zones) { zones.map(ProfileInputs::zoneName) }
        val keys = listOf("a.png", "A_-9.webp", "a.jpg", "a.jpeg", "a.PNG", "a.gif", "a.b.png", ".png", "a", "", "../a.png", "a/b.png", "x".repeat(96) + ".png", "x".repeat(97) + ".png", "a.png\n", " a.png", "\u00e9.png")
        a.ask("pictures' keys", "keys", "words" to keys) { keys.map(ProfileInputs.IMAGE_KEY::matches) }
        val addresses = listOf(
            "https://example.org", "https://example.org/", "https://a.io", "https://a.i", "http://example.org", "HTTPS://example.org", "https://example", "https://example.org/a b", "https://example.org?q", "https://example.org#a", "https://example.org:8080/", "https://ex_ample.org",
            "https://example.org/" + "x".repeat(364), "https://example.org/" + "x".repeat(365), "https://example.org/\u00e9", "https://example.org\n", "", "https://-.aa", "https://.org", "https://exa.mple.org/~",
        )
        a.ask("addresses", "addresses", "words" to addresses) { addresses.map { outcome { main.inputs.checkPage(ProfilePage("link", "t", address = it)); true } } }

        val whole = plan(ProfilePlan(deckId = "d1", name = "The parade", creator = "Rill", theme = "neue-ink", camera = "OFF", listStamp = "l", chapters = mapOf("c-list" to "x", "c-lines" to "y"), complete = true, pages = pages.take(18)))
        val bare = """{"deckId":"d1","name":"n","pages":[]}"""
        fun but(id: String) = """{"deckId":${Json.encodeToString(id)},"name":"n","pages":[]}"""
        val texts = listOf(
            "a full one" to whole, "a bare one" to bare, "one with a mark of its order before it" to "\uFEFF$bare", "one with two" to "\uFEFF\uFEFF$bare", "nothing" to "", "blank" to " \n", "a list" to "[]", "a word" to "word", "cut short" to whole.dropLast(3), "more after it" to "$bare x", "a comma too many" to """{"deckId":"d1","name":"n","pages":[],}""",
            "keys with no quotes" to """{deckId:"d1",name:"n",pages:[]}""", "a key given twice" to """{"deckId":"a","name":"n","pages":[],"deckId":"b"}""", "another format" to """{"format":"neue-profile/2","deckId":"d1","name":"n","pages":[]}""", "a blank deck" to but(" "), "a deck with a slash" to but("a/b"), "a deck with a backslash" to but("a\\b"),
            "a deck of 256" to but("d".repeat(256)), "a deck of 257" to but("d".repeat(257)), "a script for a name" to """{"deckId":"d1","name":"<script>x</script>","pages":[{"layout":"cover","body":"<b>"}]}""",
            "chapters with their stamps" to """{"deckId":"d1","name":"n","listStamp":"l","chapters":{"c":"x"},"pages":[{"layout":"row","chapters":["c"]}]}""", "a chapter with a blank stamp" to """{"deckId":"d1","name":"n","listStamp":"l","chapters":{"c":" "},"pages":[{"layout":"row","chapters":["c"]}]}""",
            "a chapter with no stamp" to """{"deckId":"d1","name":"n","listStamp":"l","chapters":{"d":"x"},"pages":[{"layout":"row","chapters":["d"]},{"layout":"row","chapters":["c"]}]}""", "two chapters, one with a stamp" to """{"deckId":"d1","name":"n","listStamp":"l","chapters":{"d":"x"},"pages":[{"layout":"row","chapters":["d","c"]}]}""", "a blank list stamp" to """{"deckId":"d1","name":"n","listStamp":" ","pages":[]}""",
        )
        for ((name, text) in texts + ParityStir.documents("outlines", texts.map { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask(name, "read", "text" to text) { read(text) }
        for ((name, file, keysOf) in shapes) for (key in keysOf) {
            val rest = needs.getValue(name).filter { it.first != key }.joinToString("") { ",\"${it.first}\":${it.second}" }
            val with = file.replace("<>", "{\"$key\":<>$rest}")
            a.ask("$name's $key", "values", "file" to with, "values" to values) { values.map { read(with.replace("<>", it)) } }
        }
        for ((name, s, p) in compiled()) a.ask(name, "compile", "source" to s.said(), "plan" to plan(p), "images" to images) { compile(s, p) }
        ParityStir.made("talks", 2) { i, r ->
            val s = if (r.below(2) == 0) main else Source("drawn", deck(r), guide)
            // One fault stops an outline, so most are of pages that stand by themselves.
            val good = List(12) { drawn(r) }.filter { pg -> runCatching { s.inputs.make(pg, corner, images) }.isSuccess || r.below(12) == 0 }.take(4)
            listOf("a drawn talk $i" to (s to ProfilePlan(deckId = "d1", name = "n", camera = WebcamZone.PRESETS[r.below(7)], complete = r.below(9) == 0, pages = good)))
        }.forEach { (name, it) -> a.ask(name, "compile", "source" to it.first.said(), "plan" to plan(it.second), "images" to images) { compile(it.first, it.second) } }
        return ParityLane("profile-plan", "$HERE: ProfilePlan, ProfilePage, ProfileInputs.checkPage, make and compile", a.cases)
    }

    // ---- profile-slides -----------------------------------------------------------------------------------------------

    private fun make(s: Source, p: ProfilePage, z: WebcamZone) = outcome { doc(tidy(s.inputs.make(p, z, images))) }

    private fun against(s: Source) = (-1..15).map { t -> s.inputs.countsAgainst(t).joinToString("; ") { (n, e) -> "$n ${e?.pair} ${e?.fusion}" } }

    private fun payments(s: Source, prior: PriorCannons?, focus: Int?) = ((0..30) + (99..102)).flatMap { n -> (0..14).mapNotNull { t -> s.inputs.example(n, t, prior, focus)?.let { "$n $t: ${it.pair} ${it.rank} ${it.fusion} ${it.level} ${it.spare} ${it.returnRank}" } } }

    private fun slides(): ParityLane {
        val a = Asking()
        for ((i, p) in pages.withIndex()) a.ask("${p.layout}, page ${i + 1}", "make", "source" to main.said(), "camera" to camera(corner), "images" to images, "pages" to listOf(page(p))) { listOf(make(main, p, corner)) }
        // The same page wherever the camera stands, and with none.
        val zones = WebcamZone.PRESETS.filter { it != WebcamZone.CUSTOM }.map { corner.copy(preset = it) } + corner.copy(enabled = false) + corner.copy(size = "L") + corner.copy(size = "S") +
            listOf(1360f to 750f, 1359.9f to 750f, 1360f to 749.9f).map { (x, y) -> corner.copy(preset = "CUSTOM", box = com.kaiharimoto.mastertool.core.present.stage.Box(x, y, 400f, 300f)) }
        val few = listOf(pages[2], pages[6], pages[13])
        for (z in zones) a.ask("the camera at ${z.preset} ${z.size} ${z.box?.x} ${z.box?.y} ${z.enabled}", "make", "source" to main.said(), "camera" to camera(z), "images" to images, "pages" to few.map(::page)) { few.map { make(main, it, z) } }
        // Every layout with one field changed: refused, in its own words, or made another way. What is made as it was says so.
        for (base in pages.distinctBy { it.layout }) {
            val changed = changes.map { (name, change) -> name to change(base) }
            val as_is = make(main, base, corner)
            a.ask("${base.layout}, a field at a time", "changed", "source" to main.said(), "camera" to camera(corner), "images" to images, "names" to changed.map { it.first }, "pages" to changed.map { page(it.second) }) {
                changed.map { (_, p) -> make(main, p, corner).let { if (it == as_is) "as it was" else if ("ok" in it) digested(it.getValue("ok") as String) else it } }
            }
        }
        val odd = listOf(
            pages[3].copy(layout = "later"), pages[5].copy(cards = emptyList()), pages[11].copy(zone = "S", title = "Side"), pages[18].copy(cards = listOf(id(31), id(32), id(2), id(12)), points = listOf(1, 1, 1, 101).map { ProfilePoint("", card = id(it)) }),
            pages[18].copy(points = pages[18].points.take(1)), pages[18].copy(points = listOf(ProfilePoint(""), ProfilePoint(""))), pages[8].copy(points = pages[8].points.take(3), reveal = false), pages[6].copy(points = pages[6].points.take(1)), pages[3].copy(body = " "), pages[3].copy(cards = listOf(id(12)), zone = "S", partner = null),
            pages[6].copy(aside = "", points = List(5) { ProfilePoint("P$it") }), pages[6].copy(aside = "", points = List(7) { ProfilePoint("P$it") }), pages[0].copy(cards = (1..4).map(::id)), pages[18].copy(cards = emptyList(), points = emptyList()),
            pages[18].copy(points = List(2) { ProfilePoint("", "d", id(1)) }), pages[18].copy(points = List(2) { ProfilePoint("", card = id(1), value = "v") }),
            pages[20].copy(points = listOf(ProfilePoint(" "))), pages[20].copy(points = listOf(ProfilePoint(""))), pages[20].copy(points = listOf(ProfilePoint("x", card = id(23)))), pages[20].copy(points = listOf(ProfilePoint("x", "d"))), pages[20].copy(points = listOf(ProfilePoint("x", value = "v"))),
            pages[19].copy(cards = listOf(1, 2, 3, 4, 5, 6).map(::id), points = listOf("a", "b", "c", "d", "e", "f").map { ProfilePoint(it) }), pages[23].copy(cards = listOf(id(3), id(4))), pages[12].copy(title = "x", body = "\u3000"), pages[0].copy(cards = listOf(id(1)), label = " ", aside = "\n"),
        )
        a.ask("pages made to break it", "make", "source" to main.said(), "camera" to camera(corner), "images" to images, "pages" to odd.map(::page)) { odd.map { make(main, it, corner) } }
        for (s in sources.filter { it.deck.main.size !in 30..40 || it.name.startsWith("fitted") }) {
            val asked = listOf("M", "E", "S").map { ProfilePage("spread", "All of it", zone = it) } + ProfilePage("pair", "Both", zone = "M", cards = listOf(id(1), id(2))) + ProfilePage("totals", "What it pays", target = 8)
            a.ask("${s.name}, its piles", "make", "source" to s.said(), "camera" to camera(corner), "images" to images, "pages" to asked.map(::page)) { asked.map { make(s, it, corner) } }
        }
        // Totals with gaps between them, in one row of up to six and in two rows past it.
        val wide = library + listOf(card(41, "First Spark", "xyz", 1), card(42, "Last Lamp", "xyz", 9), card(43, "Great Fire", "fusion", 11), card(44, "Small Fire", "fusion", 3), card(45, "Six Lamps", "xyz", 6), card(46, "Seven Fires", "fusion", 7), card(47, "Two Fires", "fusion", 2), card(48, "Eight Lamps", "xyz", 8))
        for ((ns, targets) in listOf(listOf(21, 22, 23, 23, 24, 24, 25, 28) to listOf(8, 9, 5), listOf(41, 41, 42, 42, 23, 23, 43, 44) to listOf(12, 8), listOf(41, 41, 45, 45, 43, 25) to listOf(12, 10), listOf(41, 41, 24, 24, 27, 28, 44) to listOf(8, 9, 10), listOf(41, 41, 24, 24, 46, 28) to listOf(8), listOf(41, 41, 45, 45, 46, 47) to listOf(8), listOf(41, 41, 48, 48, 27, 28) to listOf(9))) {
            val s = Source("an Extra Deck of ${ns.joinToString()}", deck.copy(extra = ns.map(::id)), null, wide)
            val asked = targets.flatMap { t -> listOf(true, false).map { ProfilePage("totals", "What it pays", target = t, body = "So hold two.", reveal = it) } }
            a.ask("${s.name}, its totals", "make", "source" to s.said(), "camera" to camera(corner), "images" to images, "pages" to asked.map(::page)) { asked.map { make(s, it, corner) } }
        }
        // Piles that could be taken for one another, a swap of all that is allowed, a hand of the whole deck, and a Fusion sided.
        fun alone(s: Source, vararg asked: ProfilePage) = a.ask(s.name, "make", "source" to s.said(), "camera" to camera(corner), "images" to images, "pages" to asked.map(::page)) { asked.map { make(s, it, corner) } }
        fun swap(n: Int) = pages[18].copy(chapters = emptyList(), topic = "", cards = List(n) { id(31) }, points = List(n) { ProfilePoint("", card = id(1)) })
        alone(Source("a side deck in the order of the main deck's fitting", deck.copy(main = listOf(1, 2, 3).map(::id), side = listOf(2, 1, 5).map(::id), fitted = listOf(5, 2, 1).map(::id)), null), ProfilePage("spread", "Side", zone = "S"), ProfilePage("spread", "Main", zone = "M"))
        alone(Source("eleven of one card on each side", deck.copy(main = List(11) { id(1) }, side = List(11) { id(31) }), null), swap(10), swap(11), swap(1))
        alone(Source("a deck that is one hand", deck.copy(main = List(4) { id(1) } + id(2)), null), ProfilePage("pair", "Both", zone = "M", cards = listOf(id(1), id(2))), ProfilePage("pair", "Both", zone = "M", cards = listOf(id(1), id(2)), hand = 6))
        alone(Source("a Fusion in the Side Deck too", deck.copy(side = listOf(id(25))), null), ProfilePage("slot", zone = "S", cards = listOf(id(25)), total = 12, target = 8), ProfilePage("slot", zone = "E", cards = listOf(id(25)), total = 12, target = 8))
        val many = Source("piles past what is laid out", deck.copy(main = List(101) { id(1) }, side = List(100) { id(2) }, extra = List(16) { id(21) }), null)
        val asked = listOf("M", "E", "S").map { ProfilePage("spread", "All of it", zone = it) }
        a.ask(many.name, "make", "source" to many.said(), "camera" to camera(corner), "images" to images, "pages" to asked.map(::page)) { asked.map { make(many, it, corner) } }
        ParityStir.made("pages") { i, r ->
            val s = if (r.below(2) == 0) main else Source("drawn", deck(r), guide)
            val z = if (r.below(2) == 0) corner else zones[r.below(zones.size)]
            listOf(Triple("drawn pages $i", s to z, List(3) { drawn(r) }))
        }.forEach { (name, of, ps) -> a.ask(name, "make", "source" to of.first.said(), "camera" to camera(of.second), "images" to images, "pages" to ps.map(::page)) { ps.map { make(of.first, it, of.second) } } }

        // Every total against every Level or Rank, fresh, after another and about one card.
        val extras = listOf(
            main, sources[7], Source("a fusion of every Level", deck.copy(extra = listOf(21, 21, 22, 23, 24, 24, 25, 27, 28).map(::id)), null), Source("Ranks with a gap", deck.copy(extra = listOf(21, 22, 23, 23, 24, 24, 25, 27).map(::id)), null), Source("no Extra Deck", deck.copy(extra = emptyList()), null),
            Source("cards with no level, and past every Level", deck.copy(extra = listOf(21, 22, 25, 25, 26).map(::id)), null, library.map { if (it.id.value == id(21)) it.copy(level = null) else if (it.id.value == id(26)) it.copy(level = 900) else it }),
        )
        // Levels no card has, at the ends of what is counted: 0, 1, 13 and 14 for a target, and a total of 100 and 101.
        val ends = library + listOf(card(51, "Nothing Lit", "xyz", 0), card(52, "All Lit", "xyz", 9), card(53, "Long Night", "xyz", 87), card(54, "Longer Night", "xyz", 88), card(61, "Ember", "fusion", 0), card(62, "Five Fires", "fusion", 5), card(63, "Four Fires", "fusion", 4), card(64, "Under Ground", "fusion", -74), card(65, "Under That", "fusion", -75), card(66, "Under Nothing", "xyz", -1), card(67, "Two Below", "fusion", 2), card(68, "One Lit", "xyz", 1), card(69, "One Below", "fusion", -1))
        for (ns in listOf(listOf(51, 51, 61, 28), listOf(52, 52, 62, 63), listOf(53, 53, 54, 54, 64, 65), listOf(66, 66, 67), listOf(68, 68, 69))) Source("an Extra Deck of ${ns.joinToString()}", deck.copy(extra = ns.map(::id)), null, ends).let { s ->
            a.ask("${s.name}, what it pays", "payments", "source" to s.said(), "prior" to null, "focus" to null) { payments(s, null, null) }
            a.ask("${s.name}, every total against a target", "against", "source" to s.said()) { against(s) }
        }
        for (s in extras) for ((prior, focus) in listOf(null to null, PriorCannons(12, 8) to null, PriorCannons(9, 5) to null, null to id(25), null to id(26), null to id(22), null to id(24), null to id(77), PriorCannons(12, 8) to id(21), PriorCannons(14, 9) to id(23))) {
            a.ask("${s.name}, what it pays after $prior with $focus", "payments", "source" to s.said(), "prior" to prior?.let { listOf(it.total, it.target) }, "focus" to focus) { payments(s, prior, focus) }
        }
        for (s in extras) a.ask("${s.name}, every total against a target", "against", "source" to s.said()) { against(s) }
        val hands = listOf(listOf(1, 2) to 5, listOf(1, 2) to 6, listOf(1, 2) to 4, listOf(1, 2) to 7, listOf(1, 1) to 5, listOf(1) to 5, listOf(1, 2, 3, 4, 5) to 5, listOf(1, 2, 3, 4, 5, 6) to 6, listOf(1, 31) to 5, listOf(101, 12) to 5, listOf(12, 101) to 6, emptyList<Int>() to 5)
            .map { (ids, n) -> ids.map(::id) to n }
        val thick = Source("two cards alone", deck.copy(main = List(39) { id(1) } + List(1) { id(2) }), null)
        val thin = Source("a hand that nearly never comes, of 400", deck.copy(main = List(1998) { id(3) } + id(1) + id(2)), null)
        val sure = Source("a hand that nearly always comes", deck.copy(main = List(30) { id(1) } + List(30) { id(2) }), null)
        val certain = Source("five cards, one of two", deck.copy(main = List(4) { id(1) } + id(2)), null)
        for (s in listOf(main, thick, sure, certain, sources[7])) a.ask("${s.name}, two in one hand", "pairs", "source" to s.said(), "hands" to hands.map { listOf(it.first, it.second) }) {
            hands.map { (ids, n) -> outcome { s.inputs.openingPair(ids, n).let { "${it.first} ${it.second} ${it.hand} ${it.deckSize} ${it.percent}" } } }
        }
        // Too long to hand over as a list: how many copies of each.
        for ((name, piles) in listOf(thin.name to listOf(3 to 1998, 1 to 1, 2 to 1), "one of thirty thousand" to listOf(3 to 29_998, 1 to 1, 2 to 1), "nearly certain" to listOf(1 to 60, 2 to 60), "one short of certain" to listOf(1 to 9, 2 to 90))) {
            val s = Source(name, deck.copy(main = piles.flatMap { (n, k) -> List(k) { id(n) } }), null)
            a.ask(name, "counted", "piles" to piles.map { listOf(id(it.first), it.second) }) { (5..6).map { s.inputs.openingPair(listOf(id(1), id(2)), it).percent } }
        }

        val crops = listOf(
            emptyList(), listOf(0f, 0f, 1f, 1f), listOf(0.1f, 0.2f, 0.5f, 0.75f), listOf(0f, 0f, 0.01f, 0.01f), listOf(0f, 0f, 0.0099f, 1f), listOf(0f, 0f, 1f, 0.0099f), listOf(0.95f, 0.95f, 1f, 1f), listOf(0.951f, 0f, 1f, 1f), listOf(0f, 0.951f, 1f, 1f), listOf(0f, 0.5f, 1f, 0.505f), listOf(0.5f, 0f, 0.505f, 1f), listOf(-0.0f, 0f, 1f, 1f),
            listOf(-0.01f, 0f, 1f, 1f), listOf(0f, 0f, 1.01f, 1f), listOf(0.5f, 0f, 0.4f, 1f), listOf(0f, 0f, 1f), listOf(0f, 0f, 1f, 1f, 1f),
        )
        a.ask("crops", "crops", "crops" to crops.map { it.map(Float::toString) }) { crops.map(PictureDetail::valid) }
        val pic = Element("e", Element.IMAGE, 10f, 20f, 300f, 200f, media = "k.png", name = "Artwork")
        val single = Slide("s", elements = listOf(pic, pic.copy(id = "other", animations = listOf(Anim("x", order = 4)))))
        val pair = renamed(PictureDetail.reframe(single, "e", crops[2], true), single)
        val (first, last) = pair.elements
        fun with(f: Element = first, l: Element = last, vararg more: Element) = Slide("s", elements = listOf(f, l) + more)
        fun Element.anim(change: (Anim) -> Anim) = copy(animations = animations.map(change))
        val broken = listOf(
            pair, with(first.copy(type = Element.CARD)), with(first.copy(media = null), last.copy(media = null)), with(l = last.copy(media = "other.png")), with(l = last.copy(name = "Detail")), with(l = last.copy(crop = emptyList())), with(l = last.copy(x = 11f)), with(l = last.copy(y = 21f)), with(l = last.copy(w = 301f)), with(l = last.copy(h = 201f)), with(l = last.copy(rotation = 1f)),
            with(l = last.copy(anchor = Element.ANCHOR_STAGE)), with(l = last.copy(type = Element.CARD)), with(first.copy(animations = emptyList())), with(l = last.copy(animations = last.animations + last.animations)), with(first.anim { it.copy(kind = Anim.ENTRANCE) }), with(l = last.anim { it.copy(kind = Anim.EXIT) }), with(first.anim { it.copy(trigger = Anim.WITH_PREVIOUS) }),
            with(l = last.anim { it.copy(trigger = Anim.ON_CLICK) }), with(l = last.anim { it.copy(order = 9) }), with(first.anim { it.copy(order = -5) }, last.anim { it.copy(order = -4) }), with(first.anim { it.copy(order = Int.MAX_VALUE - 1) }, last.anim { it.copy(order = Int.MAX_VALUE) }), with(first.anim { it.copy(order = Int.MAX_VALUE) }, last.anim { it.copy(order = Int.MIN_VALUE) }), with(first, last, last.copy(id = "third")), with(first.copy(group = null), last), with(first.copy(x = -0.0f), last.copy(x = 0f)),
            Slide("s", elements = listOf(pic)), Slide("s", elements = listOf(pic.copy(group = "alone"))), Slide("s", elements = listOf(pic.copy(animations = listOf(Anim("x"))))), Slide("s", elements = listOf(pic, pic.copy(id = "z", animations = listOf(Anim("x", order = Int.MAX_VALUE - 1))))), Slide("s", elements = listOf(pic, pic.copy(id = "z", animations = listOf(Anim("x", order = -9))))),
            with(first.copy(group = null), last.copy(group = null)), Slide("s", elements = listOf(pic, pic.copy(id = "z", animations = listOf(Anim("x", order = 9), Anim("y", order = 2))))), Slide("s", elements = listOf(pic.copy(crop = crops[1], imageFit = Element.FIT_COVER))),
            Slide("s", elements = listOf(pic.copy(media = null))), Slide("s", elements = listOf(pic.copy(type = Element.CARD))), Slide("s", elements = listOf(pic.copy(id = "elsewhere"))),
        )
        val picked = listOf("e", last.id, "other", "z", "gone")
        val shaken = ParityStir.documents("close-ups", broken.map(::doc)).mapNotNull { runCatching { PresentCodec.json.decodeFromString(Slide.serializer(), it) }.getOrNull() }
        (broken + shaken).forEachIndexed { i, s ->
            a.ask("a close-up, ${i + 1}", "closeup", "slide" to doc(s), "picked" to picked, "crops" to listOf(0, 2, 12).map { crops[it].map(Float::toString) }) {
                picked.map { of ->
                    val e = s.element(of)
                    listOf(e?.let { PictureDetail.pair(s, it) }?.let { "${it.first.id} ${it.last.id}" }) + listOf(0, 2, 12).flatMap { c -> listOf(true, false).map { reveal -> outcome { doc(renamed(PictureDetail.reframe(s, of, crops[c], reveal), s)) } } }
                }
            }
        }
        return ParityLane("profile-slides", "$HERE: EditorialSlides, PictureDetail; ProfileInputs.example, openingPair and countsAgainst", a.cases)
    }

    /** The ids a change gave a slide, by their letters and places; those it had stay. */
    private fun renamed(now: Slide, was: Slide): Slide {
        val had = was.elements.flatMap { e -> listOfNotNull(e.id, e.group) + e.animations.map { it.id } }.toSet()
        val given = LinkedHashMap<String, String>()
        fun of(id: String) = if (id in had) id else given.getOrPut(id) { "new-${id[0]}${given.size + 1}" }
        return now.copy(elements = now.elements.map { e -> e.copy(id = of(e.id), group = e.group?.let(::of), animations = e.animations.map { it.copy(id = of(it.id)) }) })
    }

    // ---- profile-guide ------------------------------------------------------------------------------------------------

    private class Ask(val name: String = "The parade", val creator: String = "Rill", val theme: String = "neue", val camera: String = "BOTTOM_RIGHT", val individual: Boolean = true, val chapters: List<String> = emptyList()) {
        fun said() = listOf(name, creator, theme, camera, individual, chapters)
    }

    private fun outline(s: Source, q: Ask) = GuideProfile.outline(s.inputs, q.name, q.creator, q.theme, q.camera, q.individual, q.chapters)

    /** An outline, and what it compiles to: every slide's words for the room, and whether anything private is among them. */
    private fun told(s: Source, q: Ask) = outcome {
        val p = outline(s, q)
        mapOf("plan" to ProfilePlan.write(p), "talk" to outcome {
            val talk = s.inputs.compile(p, "p1", 0L)
            mapOf("room" to digested(talk.slides.joinToString("\n") { room(it) }), "uncovered" to ProfileReview.uncovered(talk).map { "${it.first} ${it.second}" }, "found" to ProfileReview.check(tidy(talk), s.inputs).map { "${it.slide}: ${it.message}" }.distinct().take(40))
        })
    }

    /** What the room can read of a slide. */
    private fun room(s: Slide) = s.elements.joinToString("\n") { listOf(it.plainText, it.qr.orEmpty()).joinToString(" ") }

    private fun guides(): ParityLane {
        val a = Asking()
        val asks = listOf(Ask(chapters = listOf("c-side", "c-lines", "c-side", "c-plain", "planned-later")), Ask(name = "", creator = "", theme = "gone", camera = "OFF", individual = false))
        for (s in sources) for (q in asks) a.ask("${s.name}, ${if (q.individual) "each card" else "the groups alone"}", "outline", "source" to s.said(), "ask" to q.said()) { told(s, q) }
        a.ask("a chapter that is gone", "outline", "source" to main.said(), "ask" to Ask(chapters = listOf("c-gone")).said()) { told(main, Ask(chapters = listOf("c-gone"))) }
        for (s in sources) a.ask("${s.name}, its stamps, chapters and disputed notes", "stamps", "source" to s.said()) {
            mapOf(
                "list" to s.inputs.listStamp, "chapters" to s.inputs.stamps.map { listOf(it.key, it.value) }, "origin" to PresentCodec.json.encodeToString(com.kaiharimoto.mastertool.core.present.ProfileOrigin.serializer(), s.inputs.origin(true)),
                "disputed" to GuideProfile.disputedNotes(s.inputs).map { (k, v) -> "${k.first} ${k.second} $v" }.sorted(), "pages" to (s.inputs.chapters.keys + "c-gone").map { outcome { page(GuideProfile.chapter(s.inputs, it)) } },
            )
        }
        // One card, one heading and one pile at a time: whose note it is.
        val headings = listOf(
            "Side Deck", "side-deck", "SIDEDECK", "Sideboard", "sideboarding", "Siding", "side", "Inside", "besides", "Side by side", "sided", "sidings", "The Extra Deck", "extra-deck", "extradeck", "Extra", "extra  deck", "Main Deck", "main-deck cards", "Maindeck", "Main", "domain deck", "Main Deck and Side Deck", " side ",
            "\u30b5\u30a4\u30c9\u30c7\u30c3\u30ad\u306e\u8a71", "\u30e1\u30a4\u30f3\u30c7\u30c3\u30ad", "\u30a8\u30af\u30b9\u30c8\u30e9\u30c7\u30c3\u30ad", "\u30b5\u30a4\u30c9\u30c7\u30c3", "\u30e1\u30a4\u30f3\u30c7\u30c3", "\u30a8\u30af\u30b9\u30c8\u30e9\u30c7\u30c3", "side\u0301", "\u00e9side", "side\u00e9", "", "Notes",
        )
        fun headed(chapter: String, section: String) = Source("headed", DeckSnapshot("d1", "n", listOf(1, 2, 2).map(::id), listOf(id(21)), listOf(id(2))), GuideBook("G", chapters = listOf(GuideBook.Chapter("c", chapter, "", listOf(section(section, "s", notes(Triple("Lantern Bearer", "Why.", 1), Triple("Copper Beacon", "Lit.", 1))))))))
        for (h in headings) for ((c, s) in listOf(h to "Notes", "Side Deck" to h)) headed(c, s).let { of -> a.ask("under \"$c\" and \"$s\"", "whose", "source" to of.said()) { whose(of) } }
        // A card in two piles that a chapter with no pile's name and the guide's roles both speak of.
        val both = headed("Notes", "Notes").let { of -> of to of.guide!!.copy(roles = listOf(ReaderGuide.Role("Jobs", listOf(ReaderGuide.RoleCard("Lantern Bearer", "Its job.", 2))))) }
        for ((name, g) in listOf("roles beside a chapter" to both.second, "roles alone" to both.second.copy(chapters = emptyList()), "a role with nothing said" to both.second.copy(roles = listOf(ReaderGuide.Role("Jobs", listOf(ReaderGuide.RoleCard("Lantern Bearer", " "), ReaderGuide.RoleCard("Copper Beacon", ""))))))) Source(name, both.first.deck, g).let { of -> a.ask("$name, whose note", "whose", "source" to of.said()) { whose(of) } }
        // A quote, whole, by its first sentence, or not at all.
        val quotes = listOf(
            LONG, LONG.drop(4), "Short.", "x".repeat(86), "x".repeat(87), "x".repeat(98), "x".repeat(99), "x".repeat(138), "x".repeat(139), "x".repeat(142), "x".repeat(143), "It begins the first turn alone. It ends the second as well. And then the third. " + "y".repeat(150), "x".repeat(17) + ". " + "y".repeat(150), "x".repeat(18) + ". " + "y".repeat(150), "x".repeat(16) + ". " + "y".repeat(9) + "! " + "z".repeat(150), "x".repeat(85) + ". " + "y".repeat(150), "x".repeat(86) + ". " + "y".repeat(150), "a".repeat(30) + "?no" + "b".repeat(9) + "? " + "c".repeat(150),
            "\u706f".repeat(30) + "\u3002" + "\u706f".repeat(200), "\u706f".repeat(10) + "\u3002" + "\u706f".repeat(200), "\ud83c\udccf".repeat(20) + "\uff01" + "x".repeat(200), "a".repeat(40) + " e.g. " + "b".repeat(200), "a".repeat(40) + " i.e. " + "b".repeat(20) + ". " + "c".repeat(200), "a".repeat(40) + " vs. " + "b".repeat(20) + ". " + "c".repeat(200), "a".repeat(40) + " (I.E. " + "b".repeat(20) + ". " + "c".repeat(200), "a".repeat(40) + " canvs. " + "b".repeat(200), "a".repeat(40) + "2vs. " + "b".repeat(200), "a".repeat(40) + ".\n" + "b".repeat(200), "**bold** [[One|two|three]] [[#c]] [[#s]] [[#x]] [[^n]] [[^^m]] [[]] [[a]b]] [[|]] [[#]]", "  \n ", "[[Lantern Keeper", "[[a\nb]]",
        )
        val links = listOf("[[", "]]", "[[#c]]", "|", "**", ". ", "! ", "?", "\u3002", "e.g. ", "^", "#", "\n", "x".repeat(60), " ")
        fun quoted(q: String) = Source("quoted", DeckSnapshot("d1", "n", listOf(id(1)), emptyList(), listOf(id(31)), listOf(SnapGroup("g", "Openers")), mapOf(id(1) to "g")), GuideBook("G", bigIdea = q, chapters = listOf(GuideBook.Chapter("c", "First", q, listOf(section("Second", "s", Block.Cells(captions = mapOf("Openers" to q, "Side Deck" to q)), notes(Triple("Lantern Keeper", q, 1), Triple("Storm Shutter", q, 3))))))))
        for ((i, q) in (quotes + ParityStir.texts("quotes", quotes, links)).withIndex()) quoted(q).let { of -> a.ask("a quote, ${i + 1}", "outline", "source" to of.said(), "ask" to Ask(chapters = listOf("c")).said()) { told(of, Ask(chapters = listOf("c"))) } }
        // A caption beside names long enough to fill the slide.
        for (n in 30..46) {
            val caption = List(n) { "word" }.joinToString(" ")
            val of = Source("a caption of $n words", main.deck.copy(main = listOf(id(1), id(2)), side = emptyList(), extra = emptyList()), GuideBook("G", chapters = listOf(GuideBook.Chapter("c", "C", "", listOf(section("S", "s", Block.Cells(captions = mapOf("Openers" to caption.take(138)))))))))
            if (n % 3 == 0) a.ask(of.name, "outline", "source" to of.said(), "ask" to Ask(individual = false).said()) { told(of, Ask(individual = false)) }
        }
        for (words in listOf("a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d", "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e", "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f - + \u00b7", "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h")) {
            val of = Source("a caption that nearly fits", main.deck.copy(main = listOf(id(1), id(2)), side = emptyList(), extra = emptyList()), GuideBook("G", chapters = listOf(GuideBook.Chapter("c", "C", "", listOf(section("S", "s", Block.Cells(captions = mapOf("Openers" to words))))))))
            for (extra in 0..6) { val more = "$words" + " 1".repeat(extra); val it2 = Source(of.name, of.deck, of.guide!!.copy(chapters = listOf(GuideBook.Chapter("c", "C", "", listOf(section("S", "s", Block.Cells(captions = mapOf("Openers" to more)))))))); a.ask("${of.name}, ${more.split(' ').size}", "outline", "source" to it2.said(), "ask" to Ask(individual = false).said()) { told(it2, Ask(individual = false)) } }
        }
        // Groups named as piles are, as the cards left over are, and as nothing is; and one of six cards, which stays whole.
        val names = listOf("Extra Deck", "Side Deck", "Other cards", " ", "Six")
        val confused = Source(
            "groups named as piles are", deck.copy(main = (1..12).map(::id), groups = names.mapIndexed { i, n -> SnapGroup("g$i", n, order = i) }, assignments = mapOf(id(1) to "g0", id(2) to "g1", id(3) to "g2", id(4) to "g3") + (5..10).associate { id(it) to "g4" }),
            GuideBook("G", chapters = listOf(GuideBook.Chapter("c", "Many parts", "", (1..6).map { GuideBook.Section("s$it", "Part $it", if (it > 1) emptyList() else listOf(Block.Cells(captions = names.associateWith { n -> "Said of \"$n\"." }))) }))),
        )
        a.ask(confused.name, "outline", "source" to confused.said(), "ask" to Ask(chapters = listOf("c")).said()) { told(confused, Ask(chapters = listOf("c"))) }
        a.ask("an outline asked for by its name alone", "plain", "source" to main.said()) { ProfilePlan.write(GuideProfile.outline(main.inputs, "The parade")) }
        val text = GuideBook.json.encodeToString(GuideBook.serializer(), guide)
        val wild = text.replaceFirst("\"blocks\":[", "\"blocks\":[{\"type\":\"later\",\"secret\":\"PRIVATE-BLOCK\"},{\"type\":\"visual\",\"of\":\"cannons.panels\",\"id\":\"PRIVATE-VISUAL\"},")
        val odd = Source("a guide with blocks this build does not know", deck, GuideBook.read(wild))
        val briefed = listOf(main, odd, sources[3], sources[1], sources[7])
        for (s in briefed) {
            val p = outline(s, Ask(chapters = if (s.guide == null) emptyList() else listOf("c-list")))
            a.ask("${s.name}, its brief", "brief", "source" to s.said(), "plan" to plan(p)) { brief(s, p) }
        }
        for ((why, p) in listOf("another list" to ProfilePlan(deckId = "d1", name = "n", listStamp = "x", pages = pages.take(1)), "another deck" to ProfilePlan(deckId = "d9", name = "n", listStamp = main.inputs.listStamp, pages = pages.take(1)))) a.ask("a brief for $why", "brief", "source" to main.said(), "plan" to plan(p)) { brief(main, p) }
        ParityStir.made("guides") { i, r ->
            val read = GuideBook.read(ParityStir.document(r, if (r.below(4) == 0) wild else text, 1 + r.below(6), listOf(" ", "[[Lantern Keeper]]", "[[#c-lines]]", "Side Deck", "Main Deck", ". ", "**")))
            val of = Source("drawn", if (r.below(3) == 0) deck else deck(r), read)
            listOf("a drawn guide $i" to (of to Ask(individual = r.below(4) > 0, chapters = of.guide?.withIds()?.chapters.orEmpty().map { it.id }.filter { r.below(3) == 0 })))
        }.forEach { (name, it) ->
            a.ask(name, "outline", "source" to it.first.said(), "ask" to it.second.said()) { told(it.first, it.second) }
            runCatching { outline(it.first, it.second) }.getOrNull()?.let { p -> a.ask("$name, its brief", "brief", "source" to it.first.said(), "plan" to plan(p)) { brief(it.first, p) } }
        }
        return ParityLane("profile-guide", "$HERE: GuideProfile, ProfileBrief; ProfileInputs' stamps and origin", a.cases)
    }

    private fun whose(s: Source): Any? = outline(s, Ask()).pages.filter { it.layout == "card" }.map { "${it.zone} ${it.title}: ${it.notes} (${it.topic}) [${it.body}]" }

    private fun brief(s: Source, p: ProfilePlan) = outcome { ProfileBrief.prepare(s.inputs, p) }

    // ---- profile-review -----------------------------------------------------------------------------------------------

    /** Less of the same deck, for what is asked of many talks: a card in two piles, one in no group, two prints of one card. */
    private val little = Source("a little of it", deck.copy(main = listOf(1, 1, 2, 2, 2, 12, 101, 5).map(::id), extra = listOf(21, 22, 25).map(::id), side = listOf(2, 31, 31).map(::id)), guide)

    private val made: Presentation by lazy { tidy(little.inputs.compile(outline(little, Ask(chapters = listOf("c-side"))), "p1", 5L)) }

    private val shown: Presentation by lazy { tidy(main.inputs.compile(ProfilePlan(deckId = "d1", name = "A page of each", creator = " ", pages = pages), "p2", 6L, images)) }

    /** Those of [shown] whose figures and prints are changed by hand below. */
    private val few: Presentation by lazy { tidy(main.inputs.compile(ProfilePlan(deckId = "d1", name = "A few pages", creator = " ", pages = listOf(3, 13, 18, 21).map { pages[it] }), "p3", 6L, images)) }

    private fun Presentation.slide(i: Int, change: (Slide) -> Slide) = copy(slides = slides.mapIndexed { n, s -> if (n == i) change(s) else s })

    private fun Slide.words(name: String, words: String) = copy(elements = elements.map { if (it.name == name) it.copy(paras = listOf(Para.of(words))) else it })

    /** Talks as they are, edited by hand, and older than any of this. */
    private fun talks(): List<Pair<String, Presentation>> {
        fun at(layout: String, of: Presentation = few) = of.slides.indexOfFirst { it.source?.kind == layout }
        val card = at("card")
        val old = ParityPresent.deck.let { d -> Presentation("old", "An older talk", deck = d, slides = listOf(Slide("a", notes = "One\n---\nTwo"), Slide("b", "Said", deck = DeckFocus(note = "Its note\n---\nand more"), notes = " ", elements = listOf(Element("t", Element.TEXT, paras = listOf(Para.of("Words")), link = "gone"))), Slide("c", elements = listOf(Element("x", Element.TEXT, paras = listOf(Para.of(" "))), Element("y", Element.TEXT, paras = listOf(Para.of("Its words")), animations = listOf(Anim("a1"))), Element("y2", Element.TEXT, paras = listOf(Para.of("And more"))))), Slide("d", hidden = true, notes = "PRIVATE-HIDDEN"))) }
        return listOf(
            "a guide's talk" to made, "a page of each" to shown, "a few pages" to few, "an older talk" to old, "nothing shown" to made.copy(slides = made.slides.take(2).map { it.copy(hidden = true) }), "no slides" to made.copy(slides = emptyList()),
            "a figure changed" to few.slide(at("cannons")) { it.words("Banish", "13") }, "a title changed" to few.slide(at("cannons")) { it.words("Title", "Another") }, "a swap changed" to few.slide(at("side")) { s -> s.copy(elements = s.elements.map { if (it.name == "Into Main") it.copy(cards = listOf(id(1))) else it }) }, "an address changed" to few.slide(at("link")) { s -> s.copy(elements = s.elements.map { if (it.type == Element.QR) it.copy(qr = null) else it }) },
            "a count changed" to few.slide(card) { it.words("Copies", "2") }, "a card changed" to few.slide(card) { s -> s.copy(elements = s.elements.map { if (id(2) in it.cards) it.copy(cards = listOf(id(3))) else it }) }, "the count remembered wrong" to few.slide(card) { it.copy(source = it.source!!.copy(copies = 2)) }, "no count on it" to few.slide(card) { s -> s.copy(elements = s.elements.filter { it.name != "Copies" }) },
            "the list inside changed" to made.copy(deck = made.deck!!.copy(main = made.deck!!.main.drop(1), side = listOf(id(31)))), "a list with none of it left, and one with four" to made.copy(deck = made.deck!!.copy(main = List(4) { id(1) }, side = emptyList())), "no list inside" to made.copy(deck = null), "no origin" to made.copy(profile = null), "slides with no stamps" to made.copy(slides = made.slides.map { s -> s.copy(source = s.source?.copy(chapterStamps = emptyMap(), factsStamp = "")) }), "no stamps at all" to made.copy(slides = made.slides.map { s -> s.copy(source = s.source?.copy(chapterStamps = emptyMap())) }, profile = made.profile!!.copy(chapterStamps = emptyMap())),
            "a note reworded" to made.copy(slides = made.slides.map { it.copy(notes = it.notes + ".") }), "a card's slide hidden" to made.copy(slides = made.slides.map { if (it.source?.focus == id(1)) it.copy(hidden = true) else it }), "a card's picture gone" to made.copy(slides = made.slides.map { s -> if (s.source?.focus == id(1)) s.copy(elements = s.elements.filter { it.cards.isEmpty() }) else s }),
            "links" to made.copy(slides = made.slides.take(3).mapIndexed { i, s -> s.copy(hidden = i == 2, elements = s.elements.mapIndexed { n, e -> if (n == 0) e.copy(link = listOf("s2", "s3", "gone")[i]) else e }) }), "a link to a slide shown" to made.slide(1) { s -> s.copy(elements = s.elements.map { it.copy(link = "s1") }) },
            "pictures of cards kept inside" to made.copy(cardMedia = mapOf(id(77) to "print.png", id(2) to "two.png"), slides = made.slides + Slide("z", background = Fill(media = "back.png"), elements = listOf(Element("z1", Element.CARD, cards = listOf(id(77))), Element("z2", Element.IMAGE, media = "back.png"), Element("z3", Element.CARD, cards = listOf(id(78)), name = "Unknown")))),
            "names with no words, and an id that begins another" to old.copy(slides = listOf(Slide("a", elements = listOf(Element("t", Element.TEXT, 0f, 0f, 9000f, 90f, name = " ", paras = listOf(Para.of("x"))), Element("t1", Element.TEXT, 0f, 0f, 9000f, 90f, name = "Named", paras = listOf(Para.of("x"))), Element("t12", Element.TEXT, 0f, 0f, 9000f, 90f, name = "Longer", paras = listOf(Para.of("x"))))))),
            "what stands in no figure's place" to few.slide(card) { s -> s.copy(title = " ", elements = s.elements + Element("shape", Element.SHAPE, name = "Copies", paras = listOf(Para.of("9"))) + Element("art", Element.SHAPE, name = "Art", media = "back.png") + Element("tiny", Element.TEXT, 0f, 0f, 20f, 20f, paras = listOf(Para.of("tiny words here", RunStyle(size = 9f))))) },
            "a print carried and not another" to made.copy(cardMedia = mapOf(id(77) to "print.png"), slides = listOf(Slide("z", notes = "n", elements = listOf(Element("z1", Element.CARD, cards = listOf(id(77))))))),
            "the note of one pile on the other's slide" to made.copy(slides = made.slides.map { if (it.source?.focus == id(2) && it.source?.zone == "S") it.copy(notes = "Follows the first.") else it }),
            "a count of none, said and remembered" to made.copy(slides = made.slides.take(5).map { s -> s.words("Copies", "0").let { it.copy(source = it.source?.copy(focus = id(9), copies = 0)) } }),
            "chapters nobody knows, two and with no section" to made.copy(slides = made.slides.take(1).map { it.copy(source = it.source!!.copy(chapters = listOf("c-gone", "c-side"), chapterStamps = emptyMap(), credit = "")) }, profile = made.profile!!.copy(chapterStamps = emptyMap())),
            "answers and notes, one without the other" to few.copy(deck = null, slides = listOf("" to "", " " to " ", "Said" to "", "" to "noted", "Said" to "noted").mapIndexed { i, (answer, notes) -> few.slides[card].words("Explanation", answer).copy(id = "s$i", notes = notes, title = if (i == 1) " " else "T") } + few.slides[card].copy(id = "none", title = "", source = few.slides[card].source!!.copy(copies = null), elements = few.slides[card].elements.filter { it.cards.isNotEmpty() }.map { it.copy(name = "") } + Element("later", Element.CARD, cards = listOf(id(2)), name = "Another"))),
            "a kind this build does not know" to made.slide(3) { it.copy(source = it.source!!.copy(kind = "later")) }, "one card in two piles" to made.copy(slides = made.slides.filter { it.source?.focus in listOf(id(2), id(12)) }),
        )
    }

    private fun checked(p: Presentation, s: Source?, measured: Boolean, missing: List<String>) = ProfileReview.check(p, s?.inputs, measured) { it !in missing }.map { "${it.slide}: ${it.message}" }

    private fun choices(p: Presentation) = ProfileReasons.choices(p).map { listOf(it.index, it.slide.id, it.id, it.zone, it.copies, it.title, it.field?.id, it.answer, it.empty, it.question, it.label) }

    /** What the room reads of each slide, with nothing private in it: no note, credit, chapter's id or question of the editor's. */
    private fun read(p: Presentation): Any? {
        val questions = ProfileReasons.choices(p).map { it.question }.toSet()
        return p.slides.map { s ->
            val words = room(s)
            val hidden = listOfNotNull(s.source?.credit, s.source?.topic, "PRIVATE").filter { it.isNotEmpty() } + s.source?.chapters.orEmpty() + questions
            check(hidden.none { it in words }) { "private words on slide ${s.id}" }
            words
        }
    }

    private fun reviews(): ParityLane {
        val a = Asking()
        fun check(name: String, p: Presentation, s: Source?, measured: Boolean, missing: List<String>) = a.ask(name, "check", "doc" to doc(p), "source" to s?.said(), "measured" to measured, "missing" to missing) { checked(p, s, measured, missing) }
        for ((name, p) in talks()) {
            val of = if (p.id == "p1") little else main
            val missing = listOf("kept-a.png", "back.png")
            a.ask(name, "talk", "doc" to doc(p), "source" to of.said(), "missing" to missing) {
                mapOf(
                    "held" to checked(p, of, false, missing), "alone" to checked(p, null, true, emptyList()), "pictures" to p.pictureNames().toList(), "cards" to p.pictureCards().toList(), "uncovered" to ProfileReview.uncovered(p).map { "${it.first} ${it.second}" },
                    "facts" to p.slides.map { it.elements.profileFacts(it.source?.kind ?: "row") }, "choices" to choices(p), "room" to read(p), "sheet" to ProfileBrief.cues(p),
                )
            }
        }
        val now = listOf(
            Source("another list and a guide that moved on", little.deck.copy(side = listOf(id(31)), extra = little.deck.extra.drop(1)), guide.copy(chapters = guide.chapters.map { if (it.id == "c-list") it.copy(summary = "New.") else it }.filter { it.id != "c-side" })),
            Source("a device with few cards", little.deck, guide, library.drop(4)), Source("no guide", little.deck, null),
        )
        for (s in now) for ((name, p) in listOf("a guide's talk" to made, "a few pages" to few)) check("$name, held to ${s.name}", p, s, true, listOf("kept-b.jpg", "kept-a.png"))
        // A reason given, on every slide that has one and on those set by hand.
        val style = RunStyle(size = 50f)
        fun text(vararg paras: Para, name: String = "Explanation", locked: Boolean = false, type: String = Element.TEXT) = Element("e", type, name = name, locked = locked, paras = paras.toList())
        val one = Para.of("As it was", style)
        val sets = listOf(
            listOf(text(one)), listOf(text(one, locked = true)), listOf(text()), listOf(text(Para())), listOf(text(one, one.copy(runs = listOf(Run("more", style))))), listOf(text(one, one.copy(align = Para.ALIGN_RIGHT))), listOf(text(one, one.copy(after = 4f))), listOf(text(one.copy(runs = one.runs + Run(" and", RunStyle(italic = true))))), listOf(text(one.copy(runs = one.runs + Run(" and", style)))),
            listOf(text(one, name = "Title")), listOf(text(one), text(one).copy(id = "f")), listOf(text(one, type = Element.SHAPE)), emptyList(), listOf(text(one), text(one, name = "Other"), text(one, name = "Third").copy(id = "z")), listOf(text(one).copy(id = "t", name = "Title", role = Element.ROLE_TITLE), text(one)),
        )
        val said = listOf("As it was", "", "Another", "Two\nlines", "Two\r\nlines\n", "As it was\nmore")
        for ((i, es) in sets.withIndex()) {
            val s = Slide("s", "T", elements = es, notes = "kept")
            a.ask("an answer, ${i + 1}", "answer", "slide" to doc(s), "words" to said) { mapOf("editable" to es.map(ProfileReasons::canEdit), "none" to ProfileReasons.canEdit(null), "answers" to said.flatMap { w -> listOf("kept", "changed").map { n -> outcome { doc(ProfileReasons.answer(s, w, n)) } } }) }
        }
        val cues = listOf("", " ", "One", "One\n---\nTwo", "One\r\n ---  \r\nTwo\r\n---", "---", "---\n---", "one---two", "----\nx", "a\n---\nb\n---\nc", "\n\na\n\nb\n\n---\n\n", "a\n--- \n", "a\r---\rb", "a\u2028---\u2028b", "\u00a0---\u3000\nx")
        for ((i, t) in (cues + ParityStir.texts("cues", cues, listOf("---", "\n---\n", "\n", "\r\n", " ", "-", "words"))).withIndex()) a.ask("cues, ${i + 1}", "blocks", "notes" to t) {
            (1..4).flatMap { n ->
                listOf(Slide("s", notes = t), Slide("s", notes = " ", deck = DeckFocus(note = t))).map { s -> SpeakerCues.forSlide(s, n).let { c -> listOf(c.count, c.split, c.warning) + (-1..4).map(c::at) } }
            }
        }
        ParityStir.documents("talks", listOf(doc(made.copy(slides = made.slides.filterIndexed { i, _ -> i % 5 < 2 }.take(9))), doc(few))).forEachIndexed { i, t ->
            val p = PresentCodec.decode(t) ?: return@forEachIndexed
            check("a shaken talk ${i + 1}", p, little, i % 2 == 0, listOf("kept-a.png"))
            a.ask("a shaken talk ${i + 1}, the speaker's sheet", "sheet", "doc" to doc(p)) { ProfileBrief.cues(p) }
            a.ask("a shaken talk ${i + 1}, its choices", "choices", "doc" to doc(p)) { choices(p) }
        }
        return ParityLane("profile-review", "$HERE: ProfileReview, ProfileReasons, SpeakerCues; pictureNames, pictureCards and profileFacts", a.cases)
    }
}
