package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.PAPER

/**
 * The guide's terms and their symbols (2026-12, `docs/guide/FORMAT.md` §3): a phase, a zone, an action, a role — each a
 * small mark beside its name in the words, so the eye finds it before it reads it. **Ink only**: card art is the only
 * colour the guide has, so a term's symbol is lines and fills of ink, drawn on any [Ink] in a square.
 *
 * Fixed, not written by Ai: a term is found by any of its [Term.names] (case aside, a plural "s" aside), and a name the
 * glossary does not know is just words. These are kai's sixteen, as approved from the mockups (FORMAT.md §3): phases a
 * boxed letter, zones the cards themselves, actions a sign (Set the Duel table's card back), roles a solid. A term is
 * marked on its first mention in a paragraph only; cards and decks on every mention.
 */
object BookGlossary {
    enum class Kind { PHASE, ZONE, ACTION, ROLE }

    /** A term: its [id], the [names] it is written by, its [kind], and how its symbol is drawn in a square of side `s`. */
    class Term(val id: String, val kind: Kind, val names: List<String>, val draw: Ink.(x: Float, top: Float, s: Float) -> Unit) {
        val name: String get() = names.first()
        override fun toString() = "Term($id)"
    }

    private fun lw(s: Float) = maxOf(1f, s / 11f)

    // ---- the families --------------------------------------------------------------------------------------------

    /**
     * A phase: a boxed letter, outlined on your turn and solid on theirs (FORMAT.md §3). The letter is drawn in strokes, not
     * set as text — a symbol is never words under 11.
     */
    private fun phase(id: String, letter: Char, vararg names: String) = Term(id, Kind.PHASE, names.toList()) { x, top, s ->
        drawPhase(this, letter, x, top, s, theirs = false)
    }

    /** [letter] boxed in a square of side [s]: ink strokes on paper for your turn, paper on ink for [theirs]. */
    fun drawPhase(ink: Ink, letter: Char, x: Float, top: Float, s: Float, theirs: Boolean) = with(ink) {
        val l = lw(s)
        if (theirs) fillRect(x, top, s, s, INK) else strokeRect(x + l / 2, top + l / 2, s - l, s - l, INK, l)
        val g = if (theirs) PAPER else INK
        val w = l * 1.3f
        val x0 = x + s * 0.3f
        val x1 = x + s * 0.7f
        val y0 = top + s * 0.26f
        val y1 = top + s * 0.74f
        val ym = top + s / 2
        when (letter) {
            'M' -> stroke(shape { moveTo(x0, y1); lineTo(x0, y0); lineTo(x + s / 2, ym); lineTo(x1, y0); lineTo(x1, y1) }, g, w)
            'B' -> stroke(
                shape {
                    moveTo(x0, y0); lineTo(x0, y1); lineTo(x1 - s * 0.08f, y1)
                    curveTo(x1 + s * 0.06f, y1, x1 + s * 0.06f, ym, x1 - s * 0.08f, ym)
                    lineTo(x0, ym)
                    moveTo(x0, y0); lineTo(x1 - s * 0.12f, y0)
                    curveTo(x1 + s * 0.02f, y0, x1 + s * 0.02f, ym, x1 - s * 0.12f, ym)
                },
                g, w,
            )
            else -> stroke(shape { moveTo(x1, y0); lineTo(x0, y0); lineTo(x0, y1); lineTo(x1, y1); moveTo(x0, ym); lineTo(x1 - s * 0.06f, ym) }, g, w)
        }
    }

    private fun term(id: String, kind: Kind, vararg names: String, paint: Ink.(x: Float, top: Float, s: Float) -> Unit) = Term(id, kind, names.toList(), paint)

    /** A small card, upright in the square: [fill] solid, else outlined on paper. */
    private fun Ink.small(x: Float, top: Float, w: Float, h: Float, s: Float, fill: Boolean = false) {
        fillRect(x, top, w, h, if (fill) INK else PAPER)
        strokeRect(x, top, w, h, INK, lw(s))
    }

    // ---- the terms: kai's sixteen (FORMAT.md §3, approved 3 Dec 2026). Never a symbol kai has not seen. ----------------

    val terms: List<Term> = listOf(
        phase("main-phase", 'M', "Main Phase", "Main Phase 1", "Main Phase 2", "MP1", "MP2"),
        phase("battle-phase", 'B', "Battle Phase"),
        phase("end-phase", 'E', "End Phase"),

        term("hand", Kind.ZONE, "hand") { x, top, s ->
            val w = s * 0.46f
            val h = s * 0.66f
            listOf(-1, 0, 1).forEach { k -> small(x + s / 2 - w / 2 + k * s * 0.2f, top + s * 0.22f - kotlin.math.abs(k) * -s * 0.06f, w, h, s) }
        },
        term("deck", Kind.ZONE, "Deck", "Main Deck") { x, top, s ->
            val w = s * 0.56f
            val h = s * 0.78f
            small(x + s * 0.3f, top + s * 0.04f, w, h, s)
            small(x + s * 0.14f, top + s * 0.18f, w, h, s)
        },
        term("graveyard", Kind.ZONE, "Graveyard", "GY") { x, top, s ->
            val w = s * 0.6f
            val h = s * 0.86f
            val fx = x + (s - w) / 2
            val fy = top + (s - h) / 2
            small(fx, fy, w, h, s)
            line(fx + w / 2, fy + h * 0.2f, fx + w / 2, fy + h * 0.8f, INK, lw(s) * 1.3f)
            line(fx + w * 0.22f, fy + h * 0.4f, fx + w * 0.78f, fy + h * 0.4f, INK, lw(s) * 1.3f)
        },

        term("normal-summon", Kind.ACTION, "Normal Summon", "Normal Summoned", "Normal Summons") { x, top, s ->
            stroke(shape { polygon(listOf(x + s / 2 to top + s * 0.1f, x + s * 0.92f to top + s * 0.88f, x + s * 0.08f to top + s * 0.88f)) }, INK, lw(s) * 1.3f)
        },
        term("special-summon", Kind.ACTION, "Special Summon", "Special Summoned", "Special Summons") { x, top, s ->
            fill(shape { polygon(listOf(x + s / 2 to top + s * 0.1f, x + s * 0.92f to top + s * 0.88f, x + s * 0.08f to top + s * 0.88f)) }, INK)
        },
        // Set: the Duel table's card back, card-shaped (kai's own artwork, handed in by the painter).
        term("set", Kind.ACTION, "Set") { x, top, s ->
            val h = s
            val w = h / Pen.CARD
            back(x + (s - w) / 2, top, w, h)
            strokeRect(x + (s - w) / 2, top, w, h, INK, lw(s) * 0.6f)
        },
        term("search", Kind.ACTION, "search", "searches", "searched") { x, top, s ->
            val l = lw(s) * 1.3f
            // An arrow down into a tray.
            line(x + s / 2, top + s * 0.06f, x + s / 2, top + s * 0.5f, INK, l)
            fill(shape { polygon(listOf(x + s / 2 to top + s * 0.66f, x + s * 0.3f to top + s * 0.42f, x + s * 0.7f to top + s * 0.42f)) }, INK)
            stroke(shape { moveTo(x + s * 0.1f, top + s * 0.62f); lineTo(x + s * 0.1f, top + s * 0.9f); lineTo(x + s * 0.9f, top + s * 0.9f); lineTo(x + s * 0.9f, top + s * 0.62f) }, INK, l)
        },
        term("activate", Kind.ACTION, "activate", "activates", "activated", "activation") { x, top, s ->
            fill(shape { polygon(listOf(x + s / 2 to top + s * 0.06f, x + s * 0.94f to top + s / 2, x + s / 2 to top + s * 0.94f, x + s * 0.06f to top + s / 2)) }, INK)
        },
        term("negate", Kind.ACTION, "negate", "negates", "negated", "negation") { x, top, s ->
            val r = s / 2 - lw(s)
            stroke(shape { circle(x + s / 2, top + s / 2, r) }, INK, lw(s) * 1.3f)
            line(x + s / 2 - r * 0.7f, top + s / 2 + r * 0.7f, x + s / 2 + r * 0.7f, top + s / 2 - r * 0.7f, INK, lw(s) * 1.3f)
        },

        term("starter", Kind.ROLE, "starter", "starters") { x, top, s ->
            stroke(shape { circle(x + s / 2, top + s / 2, s / 2 - lw(s)) }, INK, lw(s) * 1.2f)
            fill(shape { polygon(listOf(x + s * 0.4f to top + s * 0.3f, x + s * 0.72f to top + s / 2, x + s * 0.4f to top + s * 0.7f)) }, INK)
        },
        term("extender", Kind.ROLE, "extender", "extenders") { x, top, s ->
            val t = s * 0.2f
            fillRect(x + (s - t) / 2, top + s * 0.1f, t, s * 0.8f, INK)
            fillRect(x + s * 0.1f, top + (s - t) / 2, s * 0.8f, t, INK)
        },
        term("hand-trap", Kind.ROLE, "hand trap", "hand traps", "handtrap", "handtraps") { x, top, s ->
            // A bolt.
            fill(shape { polygon(listOf(x + s * 0.62f to top, x + s * 0.18f to top + s * 0.56f, x + s * 0.46f to top + s * 0.56f, x + s * 0.36f to top + s, x + s * 0.82f to top + s * 0.42f, x + s * 0.54f to top + s * 0.42f)) }, INK)
        },
        term("brick", Kind.ROLE, "brick", "bricks", "bricked") { x, top, s ->
            // A brick wall: three courses, the joints staggered.
            val l = lw(s)
            val h = s * 0.8f / 3
            val y0 = top + s * 0.1f
            strokeRect(x + s * 0.05f, y0, s * 0.9f, 3 * h, INK, l)
            (1..2).forEach { k -> line(x + s * 0.05f, y0 + k * h, x + s * 0.95f, y0 + k * h, INK, l) }
            listOf(0.5f, 0.28f, 0.72f, 0.5f).forEachIndexed { i, f ->
                val row = if (i == 0) 0 else if (i < 3) 1 else 2
                line(x + s * f, y0 + row * h, x + s * f, y0 + (row + 1) * h, INK, l)
            }
        },
    )

    private val byName: Map<String, Term> = buildMap {
        terms.forEach { t -> t.names.forEach { n -> put(key(n), t) } }
    }

    private fun key(name: String) = name.trim().lowercase().replace(Regex("\\s+"), " ")

    /**
     * The names a guide's own words are marked by without brackets (the coordinator, 2026-12-04): a phase's or an action's,
     * written with the capitals the glossary writes them in — "Normal Summon", "Set", "Main Phase 1" — longest first. A
     * lower-case word ("a set of", "the first search") and a zone's name ("the Deck") stay words.
     */
    private val bare: List<String> = terms.filter { it.kind == Kind.PHASE || it.kind == Kind.ACTION }
        .flatMap { it.names }.filter { it.first().isUpperCase() }.sortedByDescending { it.length }

    private val bareRun = Regex("(?<![\\p{L}\\p{N}\\[])(" + bare.joinToString("|") { Regex.escape(it) } + ")(?![\\p{L}\\p{N}\\]])")

    /**
     * What each of the sixteen means, for the glossary at the back (2026-12, TEXTBOOK.md §3.9): in our own words, never a
     * rulebook's — short enough to read at a glance, exact enough to play by.
     */
    val definitions: Map<String, String> = mapOf(
        "main-phase" to "The part of a turn in which its player summons, Sets and activates most of their cards. A turn has two, one each side of the Battle Phase.",
        "battle-phase" to "The part of a turn in which its player's monsters may attack.",
        "end-phase" to "The last part of a turn. What lasts until the end of the turn ends here, and some cards act in it.",
        "hand" to "The cards a player holds, hidden from the other player.",
        "deck" to "The Main Deck: the 40 to 60 cards a player draws from, face-down.",
        "graveyard" to "Where used, destroyed and discarded cards go, face-up and open to both players. Written GY.",
        "normal-summon" to "The one summon a turn a player may make from the hand by the rules alone, without a card's effect.",
        "special-summon" to "A summon made by a card's effect or by a monster's own condition, as many a turn as the cards allow.",
        "set" to "To place a card face-down: a Spell or Trap in its zone for later, or a monster in Defense Position.",
        "search" to "To add a card from the Deck to the hand by a card's effect.",
        "activate" to "To use a card or an effect. It waits on the chain while the other player may answer it.",
        "negate" to "To stop a card's activation or its effect from doing what it says.",
        "starter" to "A card that begins the deck's plays on its own from the opening hand.",
        "extender" to "A card that carries the plays on once they have begun, or begins them again after they were stopped.",
        "hand-trap" to "A card used from the hand on the other player's turn to stop their plays.",
        "brick" to "A card that does nothing in the opening hand, or a hand that cannot begin the deck's plays.",
    )

    /**
     * [text] with each [bare] name outside `[[…]]` bracketed as a term, so it draws its symbol on its first mention in its
     * paragraph: for a block's body words only — never a title, a label, a head or a card's name.
     */
    fun marked(text: String): String {
        if (bare.isEmpty() || text.isEmpty()) return text
        val out = StringBuilder()
        var at = 0
        val name = Regex("""\[\[[^\]]*]]""")
        name.findAll(text).forEach { m ->
            out.append(bareRun.replace(text.substring(at, m.range.first)) { "[[${it.value}]]" })
            out.append(m.value)
            at = m.range.last + 1
        }
        out.append(bareRun.replace(text.substring(at)) { "[[${it.value}]]" })
        return out.toString()
    }

    /** The term written [name], or null: case aside, and a plural's "s" or "es" aside. */
    fun find(name: String): Term? {
        val k = key(name)
        return byName[k] ?: byName[k.removeSuffix("s")] ?: byName[k.removeSuffix("es")]
    }
}
