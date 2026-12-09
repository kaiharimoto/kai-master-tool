package com.kaiharimoto.mastertool.core.look.material

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.math.cbrt
import kotlin.math.hypot
import kotlin.math.pow
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * What Material promises beyond its pixels (MATERIAL.md §5, §7, §8): the words keep their contrast over anything the ground
 * can draw, its colour stays under the cards', and a rest is no time at all to it.
 */
class MaterialProofTest {
    private val index: JsonObject by lazy {
        Json.parseToJsonElement(File("../../docs/neue-ui/material/golden/cases.json").readText()).jsonObject
    }

    /** §7: the band at 1920 × 1080, every reaction at full strength, is `material.js`'s to the last bit, and the words clear it. */
    @Test
    fun inkAndQuietClearTheBandTheGroundCanDraw() {
        val g = MaterialTile(1920.0, 1080.0, 1.0)
        g.step(0.0, 0.0)
        val times = DoubleArray(25) { it * 5.0 }
        var lo = 1.0
        var hi = 0.0
        for (x in doubleArrayOf(0.1, 0.5, 0.9)) for (y in doubleArrayOf(0.1, 0.5, 0.9)) {
            val (l, h) = g.band(times, x * 1920, y * 1080)
            lo = minOf(lo, l)
            hi = maxOf(hi, h)
        }
        val proof = index["proof"]!!.jsonObject
        val band = proof["band"]!!.jsonArray
        assertEquals(band[0].jsonPrimitive.double, lo, 0.0, "the band's darkest")
        assertEquals(band[1].jsonPrimitive.double, hi, 0.0, "the band's lightest")
        val (ink, quiet) = MaterialTables.proof(lo, hi, g.lightInk, MaterialSettings.KAI.quiet)
        assertEquals(proof["ink"]!!.jsonPrimitive.double, ink, 1e-12)
        assertEquals(proof["quiet"]!!.jsonPrimitive.double, quiet, 1e-12)
        assertTrue(g.lightInk, "Material takes light ink")
        assertTrue(ink >= 7.0, "ink keeps 7 : 1 over the band, at ${"%.2f".format(ink)}")
        assertTrue(quiet >= 4.5, "quiet keeps 4.5 : 1 over the band, at ${"%.2f".format(quiet)}")
        println("MATERIAL band ${"%.5f".format(lo)}…${"%.5f".format(hi)}, ink ${"%.2f".format(ink)} : 1, quiet ${"%.2f".format(quiet)} : 1")
    }

    /** §8: the most colourful pixel the ground draws stays under card art's median chroma, 0.046 in OKLab. */
    @Test
    fun theGroundsColourStaysUnderTheCards() {
        var most = 0.0
        val g = MaterialTile(640.0, 360.0, 1.0)
        for (step in 0 until 40) {
            if (step in 10 until 30) g.pointer(64.0 + step * 16, 180.0, true, 0.2, 0.0, step * 66.7)
            g.ease(1.0 / 15, step * 66.7)
            for (v in g.step(2.2 / 15, step * 66.7)) most = maxOf(most, chroma(v))
        }
        // The colour table itself: everything a tile can hold, the recede's too.
        for (t in listOf(g, MaterialTile(640.0, 360.0, 1.0, recede = true))) for (v in t.lut) most = maxOf(most, chroma(v))
        println("MATERIAL highest chroma ${"%.4f".format(most)}")
        assertTrue(most < 0.046, "the ground's most colourful pixel is ${"%.4f".format(most)} in OKLab, at or over card art's median 0.046")
    }

    /** §5: the first golden case replayed through the cadence, with ten minutes of rest at step 30, draws what it draws without. */
    @Test
    fun aRestOfTenMinutesIsNoTimeToTheGround() {
        val plain = replay(restAt = -1)
        val rested = replay(restAt = 30)
        assertEquals(plain.size, rested.size)
        for (i in plain.indices) assertEquals(plain[i], rested[i], "step $i after a rest of ten minutes")
    }

    private fun replay(restAt: Int): List<String> {
        val case = index["cases"]!!.jsonArray.first().jsonObject
        val w = case["W"]!!.jsonPrimitive.double
        val h = case["H"]!!.jsonPrimitive.double
        val g = MaterialTile(w, h, case["k"]!!.jsonPrimitive.double)
        val cadence = MaterialCadence()
        var wall = 5_000_000_000L
        cadence.start(wall)
        val hashes = mutableListOf(MaterialTables.fnv(g.step(0.0, cadence.nowMs(wall))))
        for ((i, e) in case["inputs"]!!.jsonArray.map { it.jsonObject }.withIndex()) {
            if (i == restAt) {
                // At the step's own moment, as a focus lost there: ten minutes of wall time, none of awake time.
                cadence.rest(wall)
                wall += 600_000_000_000L
                cadence.wake(wall)
            }
            // Wall time runs on by the frame until the next step is due.
            var steps: Double? = null
            while (steps == null) {
                wall += minOf(cadence.dueIn(wall), 4_000_000L).coerceAtLeast(1)
                steps = cadence.take(wall)
            }
            val now = cadence.nowMs(wall)
            e["ptr"]?.takeIf { it is JsonObject }?.jsonObject?.let { p ->
                g.pointer(p["x"]!!.jsonPrimitive.double, p["y"]!!.jsonPrimitive.double, p["inside"]!!.jsonPrimitive.boolean, p["nx"]!!.jsonPrimitive.double, p["ny"]!!.jsonPrimitive.double, now)
            }
            if (e["leave"]?.jsonPrimitive?.booleanOrNull == true) g.leave()
            g.ease(MaterialCadence.awakeDt(steps), now)
            hashes += MaterialTables.fnv(g.step(MaterialCadence.groundDt(g.settings, g.rate, steps), now))
        }
        return hashes
    }

    /** A packed pixel's chroma in OKLab. */
    private fun chroma(v: Int): Double {
        fun lin(c: Int): Double { val x = c / 255.0; return if (x <= 0.04045) x / 12.92 else ((x + 0.055) / 1.055).pow(2.4) }
        val r = lin(v and 255)
        val gg = lin((v ushr 8) and 255)
        val b = lin((v ushr 16) and 255)
        val l = cbrt(0.4122214708 * r + 0.5363325363 * gg + 0.0514459929 * b)
        val m = cbrt(0.2119034982 * r + 0.6806995451 * gg + 0.1073969566 * b)
        val s = cbrt(0.0883024619 * r + 0.2817188376 * gg + 0.6299787005 * b)
        val a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
        val bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
        return hypot(a, bb)
    }
}
