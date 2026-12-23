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
    val layouts = setOf("cover", "card", "row", "index", "sequence", "metric", "spread", "cannons", "picture", "side")

    internal fun make(data: ProfileInputs, page: ProfilePage, webcam: WebcamZone, image: String?): Slide {
        val title = page.title.ifBlank { data.card(page.cards.first())!!.name }
        val zone = WebcamLayout.zone(webcam)
        val bounds = if (zone == null || zone.x >= 1360f && zone.y >= 750f) Box.CANVAS
        else WebcamLayout.stage(zone, 16f / 9f, Box.CANVAS).fitted(16f / 9f)
        val pageArt = Page(data, page, title, bounds)
        with(pageArt) {
            when (page.layout) {
                "cover" -> cover(image)
                "card" -> focus()
                "row" -> row()
                "index" -> index()
                "sequence" -> sequence()
                "metric" -> metric()
                "spread" -> spread()
                "cannons" -> cannons()
                "picture" -> picture(requireNotNull(image) { "A picture slide needs an image." })
                "side" -> side()
            }
        }
        val focus = page.cards.singleOrNull().takeIf { page.layout == "card" }
        return Slide(
            id = PresentIds.next("s"), title = title.replace('\n', ' '),
            elements = pageArt.elements,
            notes = page.notes, section = page.section.takeIf(String::isNotBlank),
            transition = Transition(Transition.FADE, durationMs = 180),
            source = ProfileSource(page.chapters, page.topic, page.credit, page.zone, focus,
                focus?.let { n -> data.deck.section(page.zone).count { it == n } }, page.total, page.target, page.layout),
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
            if (words.isBlank()) return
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

        private fun image(key: String, x: Float, y: Float, w: Float, h: Float) {
            place(Element(PresentIds.next("e"), Element.IMAGE, x, y, w, h, name = "Artwork", media = key,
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

        fun cover(key: String?) {
            if (key != null) image(key, 920f, 0f, 1000f, 730f)
            else cards(page.cards.take(3), 928f, 112f, 886f, 596f)
            text("Byline", page.label, edge, 165f, 778f, 74f, 38f, quiet = true)
            text("Title", title, edge, 285f, 815f, 324f, 110f, medium = true, role = Element.ROLE_TITLE)
            text("Subtitle", page.body, edge, 632f, 784f, 196f, 51f, role = Element.ROLE_SUBTITLE)
            text("Address", page.aside, edge, 915f, 1150f, 80f, 39f)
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
            text("Deck zone", zoneName(page.zone), 933f, 802f, 389f, 65f, 40f, medium = true)
            text("Ratio detail", page.aside.ifBlank { "of ${deck.section(page.zone).size}" },
                933f, 872f, 392f, 127f, 32f, quiet = true)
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
            val line = min(152f, (if (high) 690f else 516f) / page.points.size)
            page.points.forEachIndexed { i, entry ->
                if (i > 0) build()
                val top = 287f + i * line
                text("Number", entry.value.ifBlank { (i + 1).toString().padStart(2, '0') },
                    edge, top, 231f, line - 8f, 53f, medium = true)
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

        fun cannons() {
            val n = page.total!!
            val t = page.target!!
            val (r, f) = data.cannons.solve(n, t)!!
            val pair = data.cannons.ranks.getValue(r).flatMap { (id, copies) -> List(copies) { id.toInt() } }.take(2)
            val fusion = data.cannons.levels.getValue(f).first().first.toInt()
            header()
            text("Total", "$n cards", edge, 289f, 501f, 112f, 84f, medium = true)
            text("Count", "Both hands and fields", edge, 400f, 575f, 76f, 38f, quiet = true)
            text("Opposing monster", "$t", edge, 501f, 485f, 122f, 96f, medium = true)
            text("Level or Rank", "Opposing Level or Rank", edge, 625f, 566f, 83f, 38f, quiet = true)
            build()
            text("Find the Rank", "$n − $t = $r", 701f, 285f, 607f, 106f, 82f, medium = true)
            text("Rank pair", "Two Rank $r Xyz", 701f, 395f, 598f, 77f, 38f, quiet = true)
            cards(pair, 1376f, 271f, 308f, 207f, "Xyz pair")
            build()
            text("Find the Level", "$t − $r = $f", 701f, 504f, 608f, 103f, 82f, medium = true)
            text("Fusion", "One Level $f Fusion", 701f, 614f, 597f, 76f, 38f, quiet = true)
            cards(listOf(fusion), 1376f, 493f, 142f, 207f, "Fusion")
            build()
            text("Banish", "Banish    $r + $r + $f = $n", edge, 797f, 627f, 95f, 48f, medium = true)
            text("Return", "Return    $r + $f = $t", 701f, 797f, 610f, 95f, 48f, medium = true)
            text("Detail", page.body, edge, 923f, 1228f, 98f, 35f, quiet = true)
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
