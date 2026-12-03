package com.kaiharimoto.mastertool.core.ai.swarm.rate

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.world.WorldStats
import kotlinx.serialization.json.JsonObject

/**
 * The teach-back (Phase X, `X.md` §7.4, P6): whether a player can play a part from the guide, read by a proxy — a fresh
 * session given **the part's guide chapters and nothing else** (no playbook, no brain, no tool but its answer), asked
 * practice positions **the engine made from fresh seeds**, and graded **by the engine**. Never the exam's replays or
 * sittings: positions come from the engine, the grader is the engine, the sitter writes nothing, and each sitting's seeds
 * are new, so the loop cannot learn the test — only make the guide teach better.
 */
object TeachBack {
    const val TOOL = "teach_back_answer"

    /** Where a position came from: the engine's own kinds only. A position of any other source is refused. */
    val SOURCES = setOf("mapper", "goldfish", "review", "ruling-check")

    /**
     * One practice position: what the sitter is shown, the choices it picks from, and which the engine graded right ([right]:
     * the choices within an inaccuracy of the best, or reaching a board within a step of the library's best).
     */
    data class Position(val id: String, val source: String, val seed: Long, val prompt: String, val choices: List<String>, val right: Set<Int>)

    val SPEC = ToolSpec(
        TOOL,
        "Your answer to one practice position: the number of the choice you would make, from the guide you were given.",
        schema {
            string("position", "The position's id", required = true)
            integer("choice", "The number of your choice", required = true, min = 1)
        },
        ToolGroup.META,
        phase = 3,
    )

    val SYSTEM = """
        You are a player who has only the guide below to learn this part of a Yu-Gi-Oh! deck from. You know nothing else of the
        deck. For each position, choose what the guide teaches you to do, with one call of $TOOL. Do not explain.
    """.trimIndent()

    /** Why [positions] may not be sat: one is not the engine's, or names held-out material. Null when they may. */
    fun refusal(positions: List<Position>, heldOut: (String) -> Boolean): String? = when {
        positions.isEmpty() -> "no positions"
        positions.any { it.source !in SOURCES } -> "a position not made by the engine"
        positions.any { p -> heldOut(p.prompt) || p.choices.any(heldOut) } -> "a position that names held-out material"
        positions.any { it.right.isEmpty() || it.right.any { r -> r !in 1..it.choices.size } } -> "a position the engine did not grade"
        else -> null
    }

    /** The sitter's whole brief: the chapters' words and the positions, nothing else. */
    fun brief(chapters: List<String>, positions: List<Position>): String = buildString {
        append("# The guide\n\n")
        chapters.forEach { append(it.trim()).append("\n\n") }
        append("# The positions\n\n")
        positions.forEach { p ->
            append("## ${p.id}\n").append(p.prompt.trim()).append("\n")
            p.choices.forEachIndexed { i, c -> append("${i + 1}. ").append(c).append("\n") }
            append("\n")
        }
    }

    /** A sitting's seed, new each time: never one an earlier sitting of the part used. */
    fun seed(part: String, sitting: Long, used: Set<Long>): Long {
        var h = -0x340d631b7bdddcdbL
        "$part|$sitting".forEach { c -> h = (h xor c.code.toLong()) * 0x100000001b3L }
        while (h in used) h = h * 0x100000001b3L + 1
        return h
    }

    /** The engine's grade of the sitter's [calls]: how many right of how many asked. An answer not given is wrong. */
    fun grade(positions: List<Position>, calls: List<JsonObject>): Pair<Int, Int> {
        val answers = HashMap<String, Int>()
        calls.forEach { c ->
            val id = ToolArgs.string(c, "position")?.trim() ?: return@forEach
            val k = ToolArgs.int(c, "choice") ?: return@forEach
            if (id !in answers) answers[id] = k
        }
        return positions.count { p -> answers[p.id]?.let { it in p.right } == true } to positions.size
    }

    /** The sitting as a reading of the part (`Reading.TEACH_BACK`), its range Wilson's at 80 %. */
    fun reading(part: String, right: Int, asked: Int, sitting: String, at: Long): Reading {
        val (lo, hi) = WorldStats.wilson(right, asked, 1.2816)
        return Reading(Reading.TEACH_BACK, if (asked == 0) 0.0 else right.toDouble() / asked, lo, hi, asked, "teach-back $sitting on $part", at)
    }

    /** A sitting passes when its low end clears [bar]. */
    fun passed(r: Reading, bar: Double = 0.7): Boolean = r.n > 0 && r.low >= bar
}
