package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.look.material.MaterialCadence
import com.kaiharimoto.mastertool.core.look.material.MaterialLadder
import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.look.material.MaterialTables
import com.kaiharimoto.mastertool.core.look.material.MaterialTile
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.11, Material's motion (core/look/material/): when a step is due, taken, rested through and woken from
 * (`MaterialCadence`), how many are taken on a slow machine (`MaterialLadder`), and the ground passed whole between two pixels
 * (`MaterialTile.copyStateFrom`).
 *
 * A double is its raw bits in hexadecimal; a nanosecond a number of its own text.
 */
internal object ParityMaterialTime {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("material-time", "com.kaiharimoto.mastertool.core.look.material: MaterialCadence, MaterialLadder, MaterialTile.copyStateFrom", cases()),
    )

    private fun bits(x: Double): String = java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

    private fun longs(xs: List<Long>): JsonArray = buildJsonArray { xs.forEach { add(it.toString()) } }

    private const val MS = 1_000_000L

    /** What a clock is asked, a word and a moment each: start, rest, wake, or a look at it with the step taken. */
    private fun clock(name: String, script: List<Pair<String, Long>>): ParityCase {
        val c = MaterialCadence()
        return ParityCase(name, buildJsonObject {
            put("op", "clock")
            put("does", buildJsonArray { script.forEach { add(it.first) } }); put("at", longs(script.map { it.second }))
        }, buildJsonObject {
            put("told", buildJsonArray {
                for ((does, at) in script) {
                    when (does) {
                        "start" -> c.start(at)
                        "rest" -> c.rest(at)
                        "wake" -> c.wake(at)
                    }
                    val due = c.dueIn(at)
                    val taken = if (does == "look") c.take(at) else null
                    // An input from a second before is asked for as well.
                    add(listOf(c.resting, c.awake(at), bits(c.nowMs(at)), bits(c.nowMsAt(at - 1_000 * MS)), if (due == Long.MAX_VALUE) "never" else due, taken?.let(::bits) ?: "-").joinToString(" "))
                }
            })
        })
    }

    private fun looks(from: Long, to: Long, by: Long): List<Pair<String, Long>> = (from..to step by).map { "look" to it }

    private fun cases(): List<ParityCase> = buildList {
        val period = 1_000_000_000L / 15
        add(clock("before it is started", listOf("look" to 0L, "rest" to 5L, "look" to 9L, "wake" to 20L, "look" to period * 2)))
        add(clock("looked at every 16 ms", listOf("start" to 7L * MS) + looks(7L * MS, 700L * MS, 16L * MS)))
        add(clock("on the very nanosecond", listOf("start" to 0L, "look" to period - 1, "look" to period, "look" to period, "look" to 2 * period - 1, "look" to 2 * period)))
        add(clock("late by exactly one", listOf("start" to 0L, "look" to 2 * period, "look" to 2 * period, "look" to 3 * period - 1, "look" to 3 * period, "look" to 3 * period)))
        add(clock("late, by a little, by more and by a night", listOf("start" to 0L, "look" to 90L * MS, "look" to 130L * MS, "look" to 134L * MS, "look" to 420L * MS, "look" to 470L * MS, "look" to 90_000L * MS, "look" to 90_067L * MS)))
        add(clock("rested and woken", listOf("start" to 0L, "look" to 70L * MS, "rest" to 100L * MS, "look" to 200L * MS, "rest" to 300L * MS, "wake" to 60_000L * MS, "look" to 60_010L * MS, "look" to 60_067L * MS, "wake" to 60_070L * MS, "look" to 60_140L * MS)))
        add(clock("started again while it rests", listOf("start" to 0L, "rest" to 10L * MS, "start" to 50L * MS, "look" to 117L * MS)))
        for (steps in listOf(1.0, 0.0, 2.5, 4.0)) for (rate in listOf(1.0, 0.4)) for (speed in listOf(2.2, 0.0, 0.7)) {
            add(ParityCase("a step of $steps at $rate of $speed", buildJsonObject { put("op", "dt"); put("steps", bits(steps)); put("rate", bits(rate)); put("speed", bits(speed)) }, buildJsonObject {
                put("ground", bits(MaterialCadence.groundDt(MaterialSettings(speed = speed), rate, steps))); put("awake", bits(MaterialCadence.awakeDt(steps)))
            }))
        }
        // The ladder: a machine of one cost after another, so many steps of each, a step every so long.
        fun ladder(name: String, hold: Long, apart: Long, costs: List<Pair<Int, Long>>, from: Long = 0L) {
            val l = MaterialLadder(from, hold)
            var wall = 0L
            val told = buildJsonArray {
                for ((n, cost) in costs) {
                    val rungs = List(n) {
                        wall += apart
                        l.record(cost, wall)
                        "${l.rung}/${l.every}${if (l.coarse) "c" else ""}"
                    }
                    // Where it changed, and to what.
                    add(rungs.withIndex().filter { (i, r) -> i == 0 || rungs[i - 1] != r }.joinToString(" ") { (i, r) -> "$i:$r" })
                }
            }
            add(ParityCase(name, buildJsonObject {
                put("op", "ladder"); put("hold", if (hold == MaterialLadder.HOLD_NS) "its own" else hold.toString()); put("apart", apart.toString()); put("from", from.toString())
                put("steps", buildJsonArray { costs.forEach { add(it.first) } }); put("costs", longs(costs.map { it.second }))
            }, buildJsonObject { put("told", told) }))
        }
        ladder("fast throughout", MaterialLadder.HOLD_NS, period, listOf(200 to 2L * MS))
        ladder("down a rung at a time", 0L, period, listOf(40 to 5L * MS, 40 to 10L * MS, 40 to 15L * MS, 40 to 25L * MS, 40 to 1L * MS))
        ladder("held ten seconds", MaterialLadder.HOLD_NS, 200L * MS, listOf(60 to 30L * MS, 60 to 1L * MS, 60 to 9L * MS))
        ladder("slow from the first", 0L, period, listOf(31 to 30L * MS))
        ladder("fast for long, and then slow", MaterialLadder.HOLD_NS, 200L * MS, listOf(83 to 2L * MS, 60 to 30L * MS))
        ladder("held since a while after it began", 5_000L * MS, 200L * MS, listOf(80 to 30L * MS), from = 3_100L * MS)
        ladder("at the bounds", 0L, period, listOf(6_666_666L, 6_666_667L, 13_333_333L, 13_333_334L, 20_000_000L, 20_000_001L, 0L, -5L).map { 31 to it })
        ladder("one slow step in thirty", 0L, period, listOf(29 to 1L * MS, 1 to 900L * MS, 14 to 30L * MS, 1 to 30L * MS, 1 to 30L * MS))
        // The ground passed to a tile of twice the pixel and back, moving, held and receded.
        for ((k, pixel) in listOf(1.0 to 3.0, 2.0 to 2.0)) {
            val settings = MaterialSettings(pixel = pixel)
            val (cw, ch) = (240 * k).toInt() to (170 * k).toInt()
            fun tile(s: MaterialSettings) = MaterialTile(cw / k, ch / k, k, cw, ch, s)
            val fine = tile(settings)
            val coarse = tile(settings.copy(pixel = pixel * 2))
            val hashes = buildJsonArray {
                fun step(t: MaterialTile, i: Int) {
                    val now = i * 1000.0 / 15
                    t.pointer(20.0 + 9 * i, 30.0 + 4 * i, true, -0.5 + i / 20.0, 0.25, now)
                    t.ease(1.0 / 15, now)
                    add(MaterialTables.fnv(t.step(0.146, now)))
                }
                for (i in 1..5) step(fine, i)
                fine.setHolds(listOf(MaterialTile.Hold(30.0, 20.0, 60.0, 50.0)))
                fine.setRecede(true)
                step(fine, 6)
                coarse.copyStateFrom(fine)
                for (i in 7..11) step(coarse, i)
                coarse.setRecede(false)
                coarse.setHolds(emptyList())
                fine.copyStateFrom(coarse)
                for (i in 12..14) step(fine, i)
            }
            add(ParityCase("two pixels of one ground at $k", buildJsonObject { put("op", "rung"); put("k", bits(k)); put("pixel", bits(pixel)); put("cw", cw); put("ch", ch) }, buildJsonObject { put("steps", hashes) }))
        }
    }
}
