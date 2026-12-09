package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * The designer's composers (docs/guide/DESIGNER.md §2, §6¾): a [Block.Visual] names one by [Block.Visual.of], and it lays the
 * visual out when drawn, from the deck — never from stored numbers — once per composition: the desktop's (704 points, the
 * slides and the page from 800 px, the reader at a desk) and the phone's (352, the PDF's page and the reader on a phone).
 *
 * What a visual draws (§1, §4): filled boxes in a palette role ([Ink.paint]) and words in the guide's three sizes, in ink on
 * paper, never on a fill; every role it paints is named in type in the same composition. All of it inside
 * `Ink.group("visual")`.
 */
object BookVisuals {
    /** Simultaneous Equation Cannons as kai teaches it (2026-12-08): the totals this Extra Deck pays, a panel a target. */
    const val CANNONS = "cannons.panels"

    /** The composers this build has. A visual naming another draws nothing: the block it explains is there. */
    val KNOWN = setOf(CANNONS)

    /** Whether a composition [width] wide is the phone's. */
    fun phone(width: Float): Boolean = width < 600f

    /**
     * The roles a visual paints and their colours, by the card type they stand for (kai, 2026-12-08; DESIGNER.md §5),
     * validated for both papers. The one place colours are named: the PDF reads [light], the page's CSS and the reader read
     * both through the role.
     */
    object Palette {
        const val XYZ = "xyz"
        const val FUSION = "fusion"
        const val THEIRS = "theirs"
        val ROLES = listOf(XYZ, FUSION, THEIRS)

        /** On white: the Fusion purple, the Xyz black at 85 %, their monster brown. */
        private val LIGHT = mapOf(XYZ to 0x262626, FUSION to 0x9B78D6, THEIRS to 0xA35E2B)

        /** On black: a black Xyz on black is nothing, so the same smoked glass lit from behind (white at 38 %); lighter steps. */
        private val DARK = mapOf(XYZ to 0x616161, FUSION to 0xA98BDB, THEIRS to 0xC8834F)

        fun light(role: String): Int = LIGHT[role] ?: 0x000000
        fun dark(role: String): Int = DARK[role] ?: 0xFFFFFF

        /** [rgb] as CSS writes it: `#9b78d6`. */
        fun hex(rgb: Int): String = "#" + (rgb and 0xFFFFFF).toString(16).padStart(6, '0')
    }

    // ---- Cannons: the totals this Extra Deck pays, by the Level or Rank of their monster -------------------------------

    /** The targets drawn: the writer's, or every Level or Rank this Extra Deck pays at some total. */
    fun targets(c: Lookups.Cannons, chosen: List<Int>): List<Int> =
        chosen.filter { it in 1..13 }.distinct().ifEmpty { (1..13).filter { t -> paid(c, t).isNotEmpty() } }

    /** The splits of target [t] this Extra Deck pays (kai, 18:55Z: only those, no faint rows), smallest total first. */
    fun paid(c: Lookups.Cannons, t: Int): List<Lookups.Cannons.Split> = c.splits(t).filter { it.paid }

    /**
     * The Cannons visual as parts, each a whole piece a page may break after: the rule, the key and the table of totals;
     * then the panels (three across a row at a desk, one at a time on a phone); then what else this Extra Deck pays. Each
     * part draws inside `group("visual")` and gives back the height it took.
     */
    fun cannons(c: Lookups.Cannons, chosen: List<Int>, width: Float): List<Pen.() -> Float> {
        val ts = targets(c, chosen)
        if (ts.isEmpty()) return emptyList()
        val phone = phone(width)
        val parts = mutableListOf<Pen.() -> Float>()
        parts += { visual { head(c, ts, width, phone) } }
        val longest = ts.flatMap { paid(c, it) }.maxOfOrNull { it.n } ?: 1
        val rows = if (phone) ts.map { listOf(it) } else ts.chunked(3)
        rows.forEach { row ->
            parts += {
                // A panel two columns wide at a desk, the width on a phone; one square size for every target, so a 5 is as
                // long at Level 10 as at Level 6.
                val panelWidth = if (phone) width else 2 * grid.column + grid.gutter
                val u = minOf(24f, (panelWidth - 2 * GAP) / longest)
                visual { row.mapIndexed { i, t -> panel(c, t, i * (panelWidth + grid.gutter), panelWidth, u, phone) }.max() }
            }
        }
        parts += { visual { foot(c, ts, width) } }
        return parts
    }

    private const val GAP = 4f

    /** [draw] inside the visual's group, its height kept. */
    private fun Pen.visual(draw: Pen.() -> Float): Float {
        var h = 0f
        ink.group("visual") { h = draw() }
        return h
    }

    /** One line of words with its capital hung from [lineTop]; centred on [x] when [centre]. */
    private fun Pen.word(text: String, x: Float, lineTop: Float, type: BookGrid.Type, face: Face = face(type), centre: Boolean = false) {
        val t = tracking(type)
        val at = if (centre) x - face.width(text, type.size, t) / 2 else x
        ink.text(face, type.size, at, baseline(lineTop, type, face), text, Pen.INK, t)
    }

    private fun Pen.head(c: Lookups.Cannons, ts: List<Int>, width: Float, phone: Boolean): Float {
        val type = grid.type
        var y = label(
            "N is every card in both hands and on both fields as Cannons resolves; T is the Level or Rank of their monster. " +
                "Each total from T to 2T − 1 has one split: two Xyz of Rank N − T and a Fusion of Level 2T − N, together N; one " +
                "Xyz and the Fusion come back for their monster, T. Drawn: the splits this Extra Deck pays.",
            0f, 0f, width,
        ) + 8f
        // The key: every role painted, named beside its colour (DESIGNER.md §4).
        var x = 0f
        listOf(Palette.XYZ to "Xyz Monster", Palette.FUSION to "Fusion Monster", Palette.THEIRS to "their monster").forEach { (role, name) ->
            val need = 20f + medium.width(name, type.label.size) + 24f
            if (x > 0f && x + need > width) { x = 0f; y += 24f }
            ink.paint(x, y + medium.capHeight(type.label.size) - 12f, 12f, 12f, role)
            word(name, x + 20f, y, type.label)
            x += need
        }
        y += 24f + 16f
        // The table of totals by Level or Rank: a row is what a player memorises; under each mark, its R·F.
        y += label("Their Level or Rank, by the total of cards", 0f, y, width)
        val all = ts.flatMap { paid(c, it) }
        if (all.isEmpty()) return y + label("This Extra Deck pays none of them at any total.", 0f, y, width)
        val lo = all.minOf { it.n }
        val hi = all.maxOf { it.n }
        val left = if (phone) 40f else grid.column + grid.gutter
        val cw = (width - left) / (hi - lo + 1)
        val size = if (phone) 14f else 16f
        for (n in lo..hi) word(n.toString(), left + (n - lo) * cw + size / 2, y, type.label, centre = true)
        y += 24f
        ts.forEach { t ->
            word(t.toString(), 0f, y, type.body, medium)
            val splits = paid(c, t)
            if (splits.isEmpty()) word("No total pays it.", left, y, type.label)
            splits.forEach { s ->
                val mx = left + (s.n - lo) * cw
                val half = (size - 2f) / 2f
                ink.paint(mx, y + 4f, half, size, Palette.XYZ)
                ink.paint(mx + half + 2f, y + 4f, half, size, Palette.FUSION)
                word("${s.rank}·${s.level}", mx + size / 2, y + 24f, type.label, centre = true)
            }
            y += 48f
        }
        return y + label("A mark at each total this Extra Deck pays; under it, its pieces: the Xyz's Rank · the Fusion's Level.", 0f, y, width)
    }

    /**
     * One target's panel: "Level or Rank T", then each total it pays — the total and kai's notation ("3 + 3 + 5"), then the
     * N cards as rods (two Xyz and the Fusion end to end, one square a card) and their monster's rod under the last two,
     * exactly as long. A target nothing pays says so in one line.
     */
    private fun Pen.panel(c: Lookups.Cannons, t: Int, x0: Float, w: Float, u: Float, phone: Boolean): Float {
        val type = grid.type
        set("Level or Rank $t", x0, 0f, w, type.big)
        var y = 40f
        val splits = paid(c, t)
        if (splits.isEmpty()) return y + label("No total pays a Level or Rank $t with this Extra Deck.", x0, y, w)
        val hh = if (phone) 14f else 12f
        val cell = u - 2f
        splits.forEach { s ->
            word(s.n.toString(), x0, y, type.body, medium)
            word("${s.rank} + ${s.rank} + ${s.level}", x0 + 32f, y, type.body)
            y += 24f
            var x = x0
            listOf(s.rank to Palette.XYZ, s.rank to Palette.XYZ, s.level to Palette.FUSION).forEach { (k, role) ->
                for (i in 0 until k) ink.paint(x + i * u, y, cell, hh, role)
                x += k * u + if (k > 0) GAP else 0f
            }
            // Their monster: one Xyz and the Fusion, as long as the two together, under them.
            val tail = x0 + s.rank * u + if (s.rank > 0) GAP else 0f
            for (i in 0 until s.rank) ink.paint(tail + i * u, y + hh + 3f, cell, hh, Palette.THEIRS)
            val fusionAt = tail + s.rank * u + if (s.rank > 0) GAP else 0f
            for (i in 0 until s.level) ink.paint(fusionAt + i * u, y + hh + 3f, cell, hh, Palette.THEIRS)
            y += 48f
        }
        // A line of paper before the next panel's title.
        return y + 16f
    }

    private fun Pen.foot(c: Lookups.Cannons, ts: List<Int>, width: Float): Float {
        var y = 0f
        val rest = (1..13).filter { it !in ts }.mapNotNull { t -> paid(c, t).takeIf { it.isNotEmpty() }?.let { t to it.map { s -> s.n } } }
        if (rest.isNotEmpty()) y += label(
            "Any Level or Rank reads the same way. This Extra Deck also pays: " + rest.joinToString("; ") { (t, ns) -> "$t at ${ns.joinToString(", ")}" } + ".",
            0f, y, width,
        )
        val ranks = c.ranks.keys.sorted()
        val levels = c.levels.keys.sorted()
        return y + label("This Extra Deck: two Xyz at each of Ranks ${and(ranks)}; a Fusion at each of Levels ${and(levels)}.", 0f, y, width)
    }

    private fun and(xs: List<Int>): String = when (xs.size) {
        0 -> "none"
        1 -> xs[0].toString()
        else -> xs.dropLast(1).joinToString(", ") + " and " + xs.last()
    }
}
