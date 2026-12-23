package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.present.ProfileInputs.Companion.zoneName
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.mastertool.core.present.stage.WebcamLayout
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlin.math.min

/**
 * The player's guide on a 16:9 canvas. Reserve the lower end of the last three columns
 * for the standard OBS crop. For a different camera, fit the same page to its clear band.
 * Nothing here is a flattened slide: even the equations are ordinary editable type and cards.
 */
object EditorialSlides {
    val layouts = setOf("cover", "card", "row", "index", "sequence", "metric", "spread", "cannons", "picture", "side", "group", "link", "pair", "totals", "slot", "resolution")

    internal fun make(data: ProfileInputs, page: ProfilePage, webcam: WebcamZone, images: Map<String, String>): Slide {
        val image = images[page.image]
        val title = page.title.ifBlank { data.card(page.cards.first())!!.name }
        val zone = WebcamLayout.zone(webcam)
        val bounds = if (zone == null || zone.x >= 1360f && zone.y >= 750f) Box.CANVAS
        else WebcamLayout.stage(zone, 16f / 9f, Box.CANVAS).fitted(16f / 9f)
        val pageArt = Page(data, page, title, bounds)
        with(pageArt) {
            when (page.layout) {
                "cover" -> cover(image, images[page.emblem], images[page.companion])
                "group" -> group()
                "link" -> link(image)
                "card" -> focus()
                "slot" -> slot()
                "totals" -> totals()
                "row" -> row()
                "index" -> index()
                "sequence" -> sequence()
                "metric" -> metric()
                "pair" -> pair()
                "spread" -> spread()
                "cannons" -> cannons()
                "resolution" -> resolution()
                "picture" -> picture(requireNotNull(image) { "A picture slide needs an image." })
                "side" -> side()
            }
        }
        val focus = page.cards.singleOrNull().takeIf { page.layout == "card" || page.layout == "slot" }
        val slide = Slide(
            id = PresentIds.next("s"), title = title.replace('\n', ' '),
            elements = pageArt.elements,
            notes = page.notes, section = page.section.takeIf(String::isNotBlank),
            transition = Transition(Transition.FADE, durationMs = 180),
            source = ProfileSource(page.chapters, page.topic, page.credit, page.zone, focus,
                focus?.let { n -> data.deck.section(page.zone).count { it == n } }, page.total, page.target, page.layout,
                data.stamps.filterKeys { it in page.chapters }, page.prior, pageArt.elements.profileFacts(page.layout)),
        )
        return if (page.crop.isEmpty()) slide else PictureDetail.reframe(
            slide, slide.elements.single { it.type == Element.IMAGE }.id, page.crop, page.reveal,
        )
    }

    private class Page(
        val data: ProfileInputs,
        val page: ProfilePage,
        val title: String,
        val bounds: Box,
    ) {
        val elements = ArrayList<Element>()
        private val scale = bounds.w / Presentation.WIDTH
        private val grid = 1740f
        private val edge = 90f
        private var step = 0
        private var hasTrack = false
        private val deck get() = data.deck

        private fun build() {
            if (page.reveal) { step++; hasTrack = false }
        }

        private fun place(e: Element) {
            val motion = if (step == 0) emptyList() else listOf(Anim(PresentIds.next("a"),
                trigger = if (hasTrack) Anim.WITH_PREVIOUS else Anim.ON_CLICK, order = elements.size, durationMs = 180))
            hasTrack = true
            elements += e.copy(x = bounds.x + e.x * scale, y = bounds.y + e.y * scale,
                w = e.w * scale, h = e.h * scale, animations = motion)
        }

        private fun text(
            name: String, words: String, x: Float, y: Float, w: Float, h: Float, size: Float,
            medium: Boolean = false, quiet: Boolean = false, role: String = Element.ROLE_BODY,
            align: String = Para.ALIGN_LEFT,
        ) {
            // An empty answer is still an editable slot. Prompts never become slide content.
            val answer = name == "Explanation" && (page.layout == "card" || page.layout == "slot")
            if (words.isBlank() && !answer) return
            val style = RunStyle(size = size * scale, weight = if (medium) 500 else 400,
                color = if (quiet) "@muted" else "@text", tracking = when {
                    size >= 80f -> -0.045f
                    size >= 50f -> -0.032f
                    else -> -0.016f
                })
            val lead = when {
                size >= 76f -> 1.06f
                size >= 48f -> 1.14f
                else -> 1.24f
            }
            place(Element(PresentIds.next("e"), Element.TEXT, x, y, w, h, name = name, role = role,
                paras = words.lines().map { Para.of(it, style, align).copy(lineHeight = lead) }))
        }

        private fun cards(ids: List<Int>, x: Float, y: Float, w: Float, h: Float, name: String = "Cards") {
            if (ids.isEmpty()) return
            place(Element(PresentIds.next("e"), if (ids.size == 1) Element.CARD else Element.CARDS,
                x, y, w, h, cards = ids, name = name))
        }

        private fun image(key: String, x: Float, y: Float, w: Float, h: Float, name: String = "Artwork") {
            place(Element(PresentIds.next("e"), Element.IMAGE, x, y, w, h, name = name, media = key,
                imageFit = Element.FIT_CONTAIN))
        }

        private fun header() {
            text("Section", page.label, edge, 60f, grid, 48f, 32f, quiet = true, role = Element.ROLE_CAPTION)
            text("Title", title, edge, 130f, grid, 106f, 80f, medium = true, role = Element.ROLE_TITLE)
        }

        private fun footer() {
            if (page.body.isNotBlank()) build()
            text("Explanation", page.body, edge, 781f, 1220f, 145f, 48f)
            text("Detail", page.aside, edge, 947f, 1220f, 88f, 33f, quiet = true)
        }

        fun cover(key: String?, emblem: String?, companion: String?) {
            if (key != null) {
                if (companion == null) image(key, 934f, 12f, 957f, 724f)
                else {
                    image(key, 954f, 43f, 584f, 690f)
                    image(companion, 1388f, 185f, 506f, 546f, "Second figure")
                }
            } else cards(page.cards, 979f, 115f, 839f, 596f)
            val left = if (emblem != null) 341f else edge
            if (emblem != null) image(emblem, edge, 336f, 213f, 194f, "Emblem")
            text("Byline", page.label, left, 201f, 942f - left, 72f, 38f, quiet = true)
            text("Title", title, left, 314f, 948f - left, 279f, if (emblem != null) 98f else 108f,
                medium = emblem == null, role = Element.ROLE_TITLE)
            text("Subtitle", page.body, left, 646f, 940f - left, 198f, 45f, role = Element.ROLE_SUBTITLE)
            text("Address", page.aside, left, 902f, 944f - left, 78f, 39f)
        }

        fun link(key: String?) {
            // Keep both the code and a readable, unambiguous address visible above the camera.
            if (key != null) image(key, 83f, 68f, 686f, 950f)
            val x = if (key == null) edge else 840f
            val width = if (key == null) 1080f else 962f
            text("Section", page.label, x, 107f, width, 64f, 38f, quiet = true, role = Element.ROLE_CAPTION)
            text("Title", title, x, 208f, width, 236f, 91f, medium = true, role = Element.ROLE_TITLE)
            text("Explanation", page.body, x, 466f, width, 249f, 44f)
            val short = page.address.removePrefix("https://").removeSuffix("/")
            if (key != null) {
                place(Element(PresentIds.next("e"), Element.QR, 814f, 731f, 296f, 296f, name = "Guide link", qr = page.address))
                text("Link", short, 1126f, 816f, 240f, 131f, 36f)
                text("Detail", page.aside, 1126f, 946f, 240f, 82f, 29f, quiet = true)
            } else {
                place(Element(PresentIds.next("e"), Element.QR, 1180f, 92f, 639f, 639f, name = "Guide link", qr = page.address))
                text("Link", short, edge, 764f, 1144f, 113f, 72f, medium = true)
                text("Detail", page.aside, edge, 921f, 1195f, 97f, 35f, quiet = true)
            }
        }

        fun focus() {
            val id = page.cards.single()
            val copies = deck.section(page.zone).count { it == id }
            val actual = data.card(id)!!
            cards(listOf(id), edge, 90f, 607f, 892f, actual.name)
            text("Group", page.label, 786f, 92f, 1036f, 62f, 34f, quiet = true)
            text("Title", title, 786f, 179f, 1044f, 183f, 76f, medium = true, role = Element.ROLE_TITLE)
            text("Explanation", page.body, 786f, 404f, 1004f, 278f, 50f)
            if (page.reveal) build()
            text("Copies", copies.toString(), 783f, 769f, 144f, 184f, 150f, medium = true)
            val room = if (page.partner == null) 396f else 258f
            text("Deck zone", zoneName(page.zone), 929f, 797f, room, 68f, 40f, medium = true)
            text("Ratio detail", page.aside.ifBlank { "of ${deck.section(page.zone).size}" },
                929f, 870f, room, 129f, 32f, quiet = true)
            page.partner?.let { cards(listOf(it), 1198f, 766f, 145f, 214f, data.card(it)!!.name) }
        }

        /** Distinct prints line up with their counts across one Swiss grid, without an inventory sidebar. */
        fun group() {
            header()
            val n = page.cards.size
            val cell = (grid + 24f) / n
            val w = min(cell - 24f, 240f)
            page.cards.forEachIndexed { i, id ->
                val x = edge + i * cell
                val copies = deck.section(page.zone).count { it == id }
                val card = data.card(id)!!
                val caption = page.points.getOrNull(i)?.title ?: card.name
                cards(listOf(id), x, 256f, w, w / 0.685f, card.name)
                text("Copies", copies.toString(), x, 626f, 53f, 80f, 52f, medium = true)
                text("Print", caption, x + 53f, 632f, cell - 74f, 136f, 32f)
            }
            footer()
        }

        fun row() {
            require(page.cards.size in 1..8) { "Use 1 to 8 cards in a row." }
            header()
            cards(page.cards, edge, 271f, grid, 448f)
            footer()
        }

        fun index() {
            require(page.points.size in 1..6) { "Use 1 to 6 entries in an index." }
            header()
            val high = page.points.size > 4
            val line = min(152f, (if (high) 690f else 476f) / page.points.size)
            page.points.forEachIndexed { i, entry ->
                if (i > 0) build()
                val top = 270f + i * line
                text("Number", entry.value.ifBlank { (i + 1).toString().padStart(2, '0') },
                    edge, top, if (entry.card == null) 231f else 175f, line - 8f, 53f, medium = true)
                val width = if (high) 891f else if (entry.card != null) 1038f else 1490f
                if (entry.card != null) cards(listOf(entry.card), 288f, top, 78f, line - 12f)
                val left = if (entry.card != null) 394f else 337f
                text("Entry", entry.title, left, top, width * 0.46f - 22f, line - 8f, 44f, medium = true)
                text("Meaning", entry.detail, left + width * 0.46f, top + 3f,
                    if (high) 515f else if (entry.card != null) 898f else 790f, line - 8f, 38f, quiet = true)
            }
            if (!high) {
                text("Detail", page.aside, edge, 918f, 1190f, 94f, 34f, quiet = true)
            }
        }

        fun sequence() {
            require(page.points.size in 2..4) { "Use 2 to 4 steps or comparisons." }
            header()
            val cell = (grid + 44f) / page.points.size
            val hasCards = page.points.any { it.card != null }
            page.points.forEachIndexed { i, entry ->
                if (i > 0) build()
                val left = edge + i * cell
                val width = cell - 44f
                if (entry.card != null) cards(listOf(entry.card), left, 273f, 172f, 253f, entry.title)
                if (entry.value.isNotBlank()) {
                    val gutter = if (entry.card != null) 198f else 0f
                    text("Value", entry.value, left + gutter, 328f, width - gutter, 160f, if (hasCards) 82f else 112f, medium = true)
                }
                text("Step", entry.title, left, 551f, width, 64f, 48f, medium = true)
                text("Explanation", entry.detail, left, 627f, width, 103f, 36f, quiet = true)
            }
            footer()
        }

        fun metric() {
            header()
            require(page.metric.isNotBlank()) { "Give the figure a value." }
            text("Figure", page.metric, 75f, 302f, 930f, 285f, 232f, medium = true)
            cards(page.cards, 1052f, 284f, 769f, 408f)
            text("Definition", page.body, edge, 617f, 950f, 232f, 51f)
            text("Detail", page.aside, edge, 908f, 1224f, 112f, 36f, quiet = true)
        }

        fun pair() {
            header()
            val hand = data.openingPair(page.cards, page.hand ?: 5)
            val partners = page.cards.drop(1)
            val n = hand.hand
            text("Figure", hand.percent, 77f, 273f, 723f, 277f, 211f, medium = true)
            text("Hand", "First $n of ${hand.deckSize}", edge, 561f, 725f, 93f, 50f, quiet = true)
            cards(page.cards.take(1), 843f, 264f, 223f, 324f, "First card")
            text("Copies", if (hand.first == 1) "1 copy" else "${hand.first} copies", 825f, 617f, 256f, 78f, 37f, align = Para.ALIGN_CENTER)
            text("Together", "+", 1121f, 349f, 95f, 133f, 92f, quiet = true)
            cards(partners, 1250f, 264f, 580f, 324f, "Partners")
            val word = if (hand.second == 1) "copy" else "copies"
            val count = if (partners.size == 1) "${hand.second} $word" else "Any of ${hand.second} $word"
            text("Pool", count, 1250f, 617f, 580f, 78f, 37f, align = Para.ALIGN_CENTER)
            text("Explanation", page.body, edge, 781f, 1220f, 145f, 48f)
            text("Detail", page.aside, edge, 947f, 1220f, 88f, 33f, quiet = true)
        }

        fun picture(key: String) {
            header()
            image(key, edge, 271f, 1018f, 718f)
            text("Explanation", page.body, 1180f, 279f, 634f, 295f, 47f)
            text("Detail", page.aside, 1180f, 598f, 634f, 120f, 33f, quiet = true)
        }

        /** One clear view of one pile. Each copy remains a card element for correction and inspection. */
        fun spread() {
            require(page.zone in ProfileInputs.ZONES) { "Pick a zone for the deck spread." }
            val ids = deck.section(page.zone)
            require(ids.isNotEmpty() && ids.size <= 100) { "Pick a nonempty pile with up to 100 cards." }
            header()
            val fitted = page.zone == DeckSnapshot.SECTION_MAIN && deck.fitted.sorted() == ids.sorted()
            val ordered = if (fitted) deck.fitted else ids
            val (columns, w) = (1..min(16, ids.size)).map { cols ->
                val rows = (ids.size + cols - 1) / cols
                cols to min(1228f / cols, 724f / rows * 0.684f)
            }.maxBy { it.second }
            ordered.forEachIndexed { i, code ->
                val x = edge + (i % columns) * w
                val y = 273f + (i / columns) * (w / 0.684f)
                cards(listOf(code), x, y, w - 3f, (w - 3f) / 0.684f, data.card(code)?.name ?: code.toString())
            }
            text("Count", ids.size.toString(), 1386f, 253f, 426f, 179f, 146f, medium = true)
            text("Pile", zoneName(page.zone), 1394f, 442f, 425f, 73f, 44f, medium = true)
            text("Detail", page.body, 1394f, 524f, 425f, 210f, 36f, quiet = true)
        }

        /** Keep each print fixed. On the next click reveal which two go back.
         *  The spare from a previous resolution never contributes to the new total. */
        fun resolution() {
            val n = page.total!!
            val t = page.target!!
            val (pair, r, fusion, f, old, back) = data.example(n, t, page.prior)!!
            val prints = pair + fusion + listOfNotNull(old)
            val cell = (grid + 44f) / prints.size
            header()
            prints.forEachIndexed { i, id ->
                val x = edge + i * cell
                cards(listOf(id), x, 267f, 211f, 307f, if (i == 3) "Earlier Xyz" else "Banish")
                val line = when (i) {
                    2 -> "Level $f"
                    3 -> "Earlier Rank $back"
                    else -> "Rank $r"
                }
                text("Print value", line, x, 598f, cell - 40f, 62f, 46f, medium = true)
            }
            text("Banish", "Banish    $r + $r + $f = $n", edge, 792f, 610f, 105f, 50f, medium = true)
            build()
            prints.indices.forEach { i ->
                val returns = i == 2 || i == (if (old == null) 0 else 3)
                text("Destination", if (returns) "Back to Extra Deck" else "Stays banished", edge + i * cell,
                    665f, cell - 36f, 73f, 39f, quiet = !returns, medium = returns)
            }
            text("Return", "Return    $back + $f = $t", 701f, 792f, 610f, 105f, 50f, medium = true)
            text("Detail", page.body, edge, 923f, 1228f, 98f, 35f, quiet = true)
        }

        fun cannons() {
            val n = page.total!!
            val t = page.target!!
            val example = data.example(n, t, page.prior)!!
            if (page.prior != null) return second(n, t, example)
            val (pair, r, fusion, f) = example
            header()
            text("Total", "$n cards", edge, 289f, 501f, 112f, 84f, medium = true)
            text("Count", "Hands and fields", edge, 400f, 575f, 76f, 38f, quiet = true)
            text("Opposing monster", "$t", edge, 501f, 485f, 122f, 96f, medium = true)
            text("Level or Rank", "Opposing Level or Rank", edge, 625f, 566f, 83f, 38f, quiet = true)
            build()
            text("Find the Rank", "$n − $t = $r", 701f, 285f, 607f, 106f, 82f, medium = true)
            text("Rank pair", "Rank $r pair", 701f, 395f, 598f, 77f, 38f, quiet = true)
            cards(pair, 1376f, 271f, 308f, 207f, "Xyz pair")
            build()
            text("Find the Level", "$t − $r = $f", 701f, 504f, 608f, 103f, 82f, medium = true)
            text("Fusion", "Level $f Fusion", 701f, 614f, 597f, 76f, 38f, quiet = true)
            cards(listOf(fusion), 1376f, 493f, 142f, 207f, "Fusion")
            build()
            text("Banish", "Banish   $r + $r + $f = $n", edge, 797f, 627f, 95f, 48f, medium = true)
            text("Return", "Return    $r + $f = $t", 701f, 797f, 610f, 95f, 48f, medium = true)
            text("Detail", page.body, edge, 923f, 1228f, 98f, 35f, quiet = true)
        }

        private fun second(n: Int, t: Int, example: CannonsExample) {
            val (pair, rank, fusion, level, spare, back) = example
            header()
            text("Left over", "Still banished", edge, 278f, 522f, 83f, 50f, medium = true)
            cards(listOf(spare!!), edge, 377f, 190f, 279f, "Earlier Xyz")
            text("Earlier payment", "Rank $back", 311f, 445f, 319f, 98f, 58f)
            text("Earlier total", "From ${page.prior!!.total} cards", 311f, 547f, 309f, 97f, 36f, quiet = true)
            build()
            text("New payment", "Banish three more", 707f, 278f, 1078f, 83f, 50f, medium = true)
            cards(pair + fusion, 704f, 377f, 616f, 279f, "New Xyz pair and Fusion")
            text("New count", "$rank + $rank + $level", 1407f, 415f, 414f, 111f, 69f)
            text("Total", "$n cards", 1409f, 535f, 414f, 105f, 46f, quiet = true)
            build()
            text("Return", "Return    $back + $level = $t", edge, 775f, 1217f, 120f, 72f, medium = true)
            text("Detail", page.body, edge, 916f, 1220f, 107f, 37f, quiet = true)
        }

        /** A card in context. The row of three shows a real, fresh payment including the large print. */
        fun slot() {
            val id = page.cards.single()
            val n = page.total!!
            val t = page.target!!
            val (pair, r, fusion, f) = requireNotNull(data.example(n, t, focus = id))
            val copies = deck.extra.count { it == id }
            cards(listOf(id), edge, 80f, 531f, 779f, data.card(id)!!.name)
            text("Copies", copies.toString(), edge, 879f, 123f, 132f, 98f, medium = true)
            text("Deck zone", "Extra Deck", 220f, 894f, 350f, 55f, 40f, medium = true)
            text("Slot", if (id == fusion) "Level $f Fusion" else "Rank $r Xyz",
                220f, 954f, 373f, 56f, 34f, quiet = true)
            val left = 724f
            text("Section", page.label, left, 78f, 1098f, 56f, 33f, quiet = true)
            text("Title", title, left, 157f, 1108f, 168f, 72f, medium = true, role = Element.ROLE_TITLE)
            text("Explanation", page.body, left, 365f, 1098f, 193f, 45f)
            build()
            val trio = pair + fusion
            val width = 148f
            trio.forEachIndexed { i, print ->
                val x = left + 228f * i
                cards(listOf(print), x, 568f, width, 216f, if (i == 2) "Fusion" else "Xyz")
                text("Payment", if (i == 2) "Level $f" else "Rank $r", x, 799f, width, 63f, 37f,
                    medium = print == id, align = Para.ALIGN_CENTER)
                if (i < 2) text("Plus", "+", x + 155f, 625f, 66f, 100f, 56f, quiet = true, align = Para.ALIGN_CENTER)
            }
            text("Total", "=  $n cards", 1410f, 610f, 420f, 107f, 66f, medium = true)
            text("Return", "Return    $r + $f = $t", left, 890f, 620f, 110f, 54f, medium = true)
        }

        /** One column per count, including the gaps between the smallest and largest payable totals. */
        fun totals() {
            val target = page.target!!
            val band = data.countsAgainst(target)
            header()
            val compact = band.size > 6
            val columns = if (compact) (band.size + 1) / 2 else band.size
            val cell = (grid + 24f) / columns
            val w = min(cell - 24f, 397f)
            val ratio = if (compact) 0.71f else 1f
            band.forEachIndexed { i, (value, example) ->
                val x = edge + i % columns * cell
                val y = 264f + i / columns * 239f
                val miss = example == null
                text("Count", value.toString(), x, y, w, 126f * ratio, 93f * ratio, medium = true, quiet = miss)
                if (!compact && !miss) {
                    val width = min(128f, (cell - 56f) / 3)
                    val height = width / 0.684f
                    (example.pair + example.fusion).forEachIndexed { j, print ->
                        cards(listOf(print), x + j * (width + 4f), y + 143f + (195f - height) / 2,
                            width, height, "Payment at $value")
                    }
                }
                val detail = if (example == null) {
                    val r = value - target
                    if (r in data.cannons.ranks) "No Level ${target - r} Fusion" else "No Rank $r pair"
                } else "${example.rank} + ${example.rank} + ${example.level}"
                text("Payment", detail, x, y + (if (compact) 96f else 375f), w, 100f,
                    if (compact) 34f else 40f, quiet = miss)
            }
            footer()
        }

        fun side() {
            val incoming = page.cards
            val outgoing = page.points.map { requireNotNull(it.card) { "Each card leaving needs its passcode." } }
            require(incoming.size in 1..10 && incoming.size == outgoing.size) { "Show an equal number in and out (1–10)." }
            fun fits(ids: List<Int>, pile: List<Int>) = ids.groupingBy { it }.eachCount().all { (id, count) -> count <= pile.count { it == id } }
            require(fits(incoming, deck.side) && fits(outgoing, deck.main)) { "The swap exceeds the available copies in the Main or Side Deck." }
            header()
            text("Remove", "Out", edge, 335f, 202f, 86f, 61f, medium = true)
            cards(outgoing, 314f, 255f, 1508f, 220f, "Out of Main")
            build()
            text("Add", "In", edge, 580f, 202f, 86f, 61f, medium = true)
            cards(incoming, 314f, 505f, 1508f, 220f, "Into Main")
            footer()
        }
    }
}
