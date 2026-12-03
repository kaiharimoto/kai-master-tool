package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK45

/**
 * The guide's terms and their symbols (2026-12, `docs/guide/FORMAT.md` §3): a phase, a zone, an action, a role — each a
 * small mark beside its name in the words, so the eye finds it before it reads it. **Ink only**: card art is the only
 * colour the guide has, so a term's symbol is lines and fills of ink, drawn on any [Ink] in a square.
 *
 * Fixed, not written by Ai: a term is found by any of its [Term.names] (case aside, a plural "s" aside), and a name the
 * glossary does not know is just words. Its symbols are of one family per [Kind]: a phase is a dial with its slice
 * filled, a zone a field with its place filled, an action an arrow or a sign, a role a solid.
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

    /** A dial: a ring with the phase's slice of six filled. */
    private fun phase(id: String, slot: Int, vararg names: String) = Term(id, Kind.PHASE, names.toList()) { x, top, s ->
        val cx = x + s / 2
        val cy = top + s / 2
        val r = s / 2 - lw(s)
        stroke(shape { circle(cx, cy, r) }, INK, lw(s))
        // The slice: the centre, then points along its sixty degrees of the ring.
        val points = listOf(cx to cy) + (0..6).map { k ->
            val a = (-90f + slot * 60f + k * 10f) * PI_180
            cx + r * kotlin.math.cos(a) to cy + r * kotlin.math.sin(a)
        }
        fill(shape { polygon(points) }, INK)
    }

    /** A field of two rows of three: the zone's place filled; or a pile of cards for a place that is a pile. */
    private fun zone(id: String, cells: List<Int>, vararg names: String) = Term(id, Kind.ZONE, names.toList()) { x, top, s ->
        val g = s / 10
        val cw = (s - 2 * g) / 3
        val ch = (s - g) / 2
        (0 until 6).forEach { i ->
            val cx = x + (i % 3) * (cw + g)
            val cy = top + (i / 3) * (ch + g)
            if (i in cells) fillRect(cx, cy, cw, ch, INK) else strokeRect(cx, cy, cw, ch, INK45, lw(s) * 0.8f)
        }
    }

    /** A pile: cards stacked, the top one [face]: solid, crossed (banished), slashed (the GY), fanned (the hand). */
    private fun pile(id: String, face: String, vararg names: String) = Term(id, Kind.ZONE, names.toList()) { x, top, s ->
        val w = s * 0.56f
        val h = s * 0.78f
        val l = lw(s)
        when (face) {
            "fan" -> listOf(-1, 0, 1).forEach { k ->
                val dx = x + s / 2 - w / 2 + k * s * 0.18f
                val dy = top + s - h + kotlin.math.abs(k) * s * 0.06f
                fillRect(dx, dy, w, h, 1f)
                strokeRect(dx, dy, w, h, INK, l)
            }
            else -> {
                listOf(2, 1).forEach { k -> strokeRect(x + s / 2 - w / 2 + k * s * 0.08f, top + s - h - k * s * 0.08f, w, h, INK45, l) }
                val fx = x + s / 2 - w / 2
                val fy = top + s - h
                when (face) {
                    "solid" -> fillRect(fx, fy, w, h, INK)
                    "cross" -> {
                        fillRect(fx, fy, w, h, 1f)
                        strokeRect(fx, fy, w, h, INK, l)
                        line(fx, fy, fx + w, fy + h, INK, l)
                        line(fx + w, fy, fx, fy + h, INK, l)
                    }
                    "slash" -> {
                        fillRect(fx, fy, w, h, 1f)
                        strokeRect(fx, fy, w, h, INK, l)
                        line(fx, fy + h, fx + w, fy, INK, l)
                    }
                    else -> {
                        fillRect(fx, fy, w, h, 1f)
                        strokeRect(fx, fy, w, h, INK, l)
                    }
                }
            }
        }
    }

    /** An action's sign, drawn by [paint] in the square. */
    private fun action(id: String, vararg names: String, paint: Ink.(x: Float, top: Float, s: Float) -> Unit) = Term(id, Kind.ACTION, names.toList(), paint)

    private fun role(id: String, vararg names: String, paint: Ink.(x: Float, top: Float, s: Float) -> Unit) = Term(id, Kind.ROLE, names.toList(), paint)

    private fun Ink.arrowUp(x: Float, top: Float, s: Float, twice: Boolean) {
        val l = lw(s) * 1.3f
        val cx = x + s / 2
        line(cx, top + s, cx, top + s * 0.25f, INK, l)
        val heads = if (twice) listOf(0f, s * 0.3f) else listOf(0f)
        heads.forEach { d -> fill(shape { polygon(listOf(cx to top + d, cx - s * 0.32f to top + d + s * 0.36f, cx + s * 0.32f to top + d + s * 0.36f)) }, INK) }
    }

    private const val PI_180 = (kotlin.math.PI / 180).toFloat()

    // ---- the terms -------------------------------------------------------------------------------------------------

    val terms: List<Term> = listOf(
        phase("draw-phase", 0, "Draw Phase", "DP"),
        phase("standby-phase", 1, "Standby Phase", "SP"),
        phase("main-phase-1", 2, "Main Phase 1", "Main Phase", "MP1"),
        phase("battle-phase", 3, "Battle Phase", "BP"),
        phase("main-phase-2", 4, "Main Phase 2", "MP2"),
        phase("end-phase", 5, "End Phase", "EP"),

        zone("monster-zone", listOf(0, 1, 2), "Monster Zone", "Main Monster Zone"),
        zone("spell-trap-zone", listOf(3, 4, 5), "Spell & Trap Zone", "Spell/Trap Zone", "S/T Zone", "backrow"),
        zone("extra-monster-zone", listOf(1), "Extra Monster Zone", "EMZ"),
        zone("field-zone", listOf(3), "Field Zone", "Field Spell Zone"),
        pile("graveyard", "slash", "GY", "Graveyard"),
        pile("banishment", "cross", "banishment", "banished", "banish zone"),
        pile("hand", "fan", "hand"),
        pile("deck", "plain", "Deck", "Main Deck"),
        pile("extra-deck", "solid", "Extra Deck", "ED"),

        action("normal-summon", "Normal Summon", "Normal Summoned", "NS") { x, top, s -> arrowUp(x, top, s, twice = false) },
        action("special-summon", "Special Summon", "Special Summoned", "SS") { x, top, s -> arrowUp(x, top, s, twice = true) },
        action("set", "Set") { x, top, s ->
            val w = s * 0.72f
            val h = s * 0.92f
            val fx = x + (s - w) / 2
            strokeRect(fx, top + (s - h) / 2, w, h, INK, lw(s))
            clip(fx, top + (s - h) / 2, w, h) {
                var i = -h
                while (i < w) { line(fx + i, top + (s + h) / 2, fx + i + h, top + (s - h) / 2, INK, lw(s) * 0.7f); i += s / 5 }
            }
        },
        action("activate", "activate", "activation", "activates") { x, top, s ->
            fill(shape { polygon(listOf(x + s * 0.2f to top + s * 0.1f, x + s * 0.9f to top + s / 2, x + s * 0.2f to top + s * 0.9f)) }, INK)
        },
        action("negate", "negate", "negates", "negation", "negated") { x, top, s ->
            val r = s / 2 - lw(s)
            stroke(shape { circle(x + s / 2, top + s / 2, r) }, INK, lw(s) * 1.3f)
            line(x + s / 2 - r * 0.7f, top + s / 2 + r * 0.7f, x + s / 2 + r * 0.7f, top + s / 2 - r * 0.7f, INK, lw(s) * 1.3f)
        },
        action("chain", "Chain", "Chain Link", "chains") { x, top, s ->
            val r = s * 0.22f
            stroke(shape { circle(x + s * 0.36f, top + s * 0.6f, r) }, INK, lw(s) * 1.3f)
            stroke(shape { circle(x + s * 0.64f, top + s * 0.4f, r) }, INK, lw(s) * 1.3f)
        },
        action("search", "search", "searches", "add from the Deck") { x, top, s ->
            stroke(shape { circle(x + s * 0.42f, top + s * 0.42f, s * 0.28f) }, INK, lw(s) * 1.3f)
            line(x + s * 0.62f, top + s * 0.62f, x + s * 0.92f, top + s * 0.92f, INK, lw(s) * 1.8f)
        },
        action("destroy", "destroy", "destroys", "destroyed") { x, top, s ->
            val c = x + s / 2 to top + s / 2
            (0 until 4).forEach { k ->
                val a = (45f + k * 90f) * PI_180
                line(c.first + kotlin.math.cos(a) * s * 0.12f, c.second + kotlin.math.sin(a) * s * 0.12f, c.first + kotlin.math.cos(a) * s * 0.46f, c.second + kotlin.math.sin(a) * s * 0.46f, INK, lw(s) * 1.4f)
            }
        },
        action("tribute", "Tribute", "Tributes", "Tributed") { x, top, s ->
            val cx = x + s / 2
            line(cx, top, cx, top + s * 0.7f, INK, lw(s) * 1.3f)
            fill(shape { polygon(listOf(cx to top + s, cx - s * 0.32f to top + s * 0.64f, cx + s * 0.32f to top + s * 0.64f)) }, INK)
        },
        action("attack", "attack", "attacks", "direct attack") { x, top, s ->
            line(x + s * 0.1f, top + s * 0.9f, x + s * 0.72f, top + s * 0.28f, INK, lw(s) * 1.4f)
            fill(shape { polygon(listOf(x + s * 0.92f to top + s * 0.08f, x + s * 0.5f to top + s * 0.2f, x + s * 0.8f to top + s * 0.5f)) }, INK)
        },
        action("draw", "draw", "draws") { x, top, s ->
            val w = s * 0.5f
            strokeRect(x + s * 0.08f, top + s * 0.3f, w, s * 0.62f, INK, lw(s))
            line(x + s * 0.58f, top + s * 0.5f, x + s * 0.88f, top + s * 0.2f, INK, lw(s) * 1.3f)
        },

        role("starter", "starter", "starters", "one-card starter") { x, top, s ->
            fill(shape { circle(x + s / 2, top + s / 2, s * 0.4f) }, INK)
        },
        role("extender", "extender", "extenders") { x, top, s ->
            stroke(shape { circle(x + s / 2, top + s / 2, s * 0.4f) }, INK, lw(s) * 1.2f)
            line(x + s / 2, top + s * 0.28f, x + s / 2, top + s * 0.72f, INK, lw(s) * 1.4f)
            line(x + s * 0.28f, top + s / 2, x + s * 0.72f, top + s / 2, INK, lw(s) * 1.4f)
        },
        role("hand-trap", "hand trap", "handtrap", "hand traps") { x, top, s ->
            fill(shape { polygon(listOf(x + s / 2 to top + s * 0.08f, x + s * 0.94f to top + s * 0.9f, x + s * 0.06f to top + s * 0.9f)) }, INK)
        },
        role("brick", "brick", "bricks") { x, top, s ->
            fillRect(x + s * 0.12f, top + s * 0.12f, s * 0.76f, s * 0.76f, INK)
        },
        role("engine", "engine") { x, top, s ->
            val cx = x + s / 2
            val cy = top + s / 2
            stroke(shape { circle(cx, cy, s * 0.26f) }, INK, lw(s) * 1.6f)
            (0 until 6).forEach { k ->
                val a = k * 60f * PI_180
                line(cx + kotlin.math.cos(a) * s * 0.3f, cy + kotlin.math.sin(a) * s * 0.3f, cx + kotlin.math.cos(a) * s * 0.46f, cy + kotlin.math.sin(a) * s * 0.46f, INK, lw(s) * 1.8f)
            }
        },
        role("board-breaker", "board breaker", "board breakers") { x, top, s ->
            strokeRect(x + s * 0.12f, top + s * 0.12f, s * 0.76f, s * 0.76f, INK, lw(s) * 1.2f)
            line(x + s * 0.12f, top + s * 0.88f, x + s * 0.88f, top + s * 0.12f, INK, lw(s) * 1.6f)
        },
        role("tech", "tech", "tech card", "tech cards") { x, top, s ->
            fill(shape { polygon(listOf(x + s / 2 to top + s * 0.06f, x + s * 0.94f to top + s / 2, x + s / 2 to top + s * 0.94f, x + s * 0.06f to top + s / 2)) }, INK)
        },
        role("choke-point", "choke point", "choke points") { x, top, s ->
            fillRect(x, top + s * 0.4f, s, s * 0.2f, INK)
            line(x + s / 2, top + s * 0.1f, x + s / 2, top + s * 0.9f, INK, lw(s))
        },
    )

    private val byName: Map<String, Term> = buildMap {
        terms.forEach { t -> t.names.forEach { n -> put(key(n), t) } }
    }

    private fun key(name: String) = name.trim().lowercase().replace(Regex("\\s+"), " ")

    /** The term written [name], or null: case aside, and a plural's "s" or "es" aside. */
    fun find(name: String): Term? {
        val k = key(name)
        return byName[k] ?: byName[k.removeSuffix("s")] ?: byName[k.removeSuffix("es")]
    }
}
