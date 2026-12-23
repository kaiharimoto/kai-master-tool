package com.kaiharimoto.mastertool.core.ai.seminar

import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A seminar that hears no voice says so while it records (IMPROVEMENTS 4, 21), on sounds made here: nobody's voice. */
class SeminarVoiceTest {
    private val rate = 16_000
    private val seconds = 62

    /** Hiss of loudness [rms]. */
    private fun hiss(r: Random, rms: Double, s: Int = seconds) = DoubleArray(s * rate) { gauss(r) * rms }

    private fun gauss(r: Random): Double = sqrt(-2 * kotlin.math.ln(1 - r.nextDouble())) * sin(2 * PI * r.nextDouble())

    /** A fan: low noise that swells a little, and its motor's hum. */
    private fun fan(r: Random, rms: Double): DoubleArray {
        var low = 0.0
        val x = DoubleArray(seconds * rate) { i ->
            low = 0.97 * low + gauss(r)
            val t = i.toDouble() / rate
            low / 4.1 * (1 + 0.12 * sin(2 * PI * 0.7 * t)) + 0.5 * sin(2 * PI * 100 * t)
        }
        return scaled(x, rms)
    }

    /** A voice's shape: phrases of syllables, each a pitch and its overtones rising and falling, with [pause] s between phrases. */
    private fun voice(r: Random, rms: Double, pause: Double = 1.0, s: Int = seconds): DoubleArray {
        val x = DoubleArray(s * rate)
        var at = 0
        while (at < x.size) {
            val end = minOf(x.size, at + (r.nextDouble(1.0, 3.5) * rate).toInt())
            while (at < end) {
                val n = minOf(end - at, (r.nextDouble(0.13, 0.32) * rate).toInt())
                val pitch = 120 * r.nextDouble(0.85, 1.2)
                val loud = r.nextDouble(0.4, 1.2)
                val phase = DoubleArray(12) { r.nextDouble(0.0, 6.0) }
                for (k in 0 until n) {
                    var v = 0.0
                    for (h in 1..12) v += sin(2 * PI * pitch * h * k / rate + phase[h - 1]) / h
                    x[at + k] = v * loud * sin(PI * k / n).pow(0.6)
                }
                at += n + (r.nextDouble(0.02, 0.09) * rate).toInt()
            }
            at += (r.nextDouble(0.3, 1.7) * pause * rate).toInt()
        }
        return scaled(x, rms)
    }

    /** [x] at loudness [rms] where it sounds at all. */
    private fun scaled(x: DoubleArray, rms: Double): DoubleArray {
        val on = x.filter { it > 1e-3 || it < -1e-3 }
        val by = rms / sqrt(on.sumOf { it * it } / on.size)
        return DoubleArray(x.size) { x[it] * by }
    }

    private fun knock(r: Random, peak: Double) = DoubleArray(rate / 10) { gauss(r) * peak * exp(-it / 400.0) }

    private fun cough(r: Random) = DoubleArray(rate * 35 / 100) { gauss(r) * 0.2 * sqrt(sin(PI * it / (rate * 0.35))) }

    private operator fun DoubleArray.plus(o: DoubleArray) = DoubleArray(size) { this[it] + o.getOrElse(it) { 0.0 } }

    private fun DoubleArray.with(at: Double, o: DoubleArray) = copyOf().also { x -> o.forEachIndexed { i, v -> if ((at * rate).toInt() + i < x.size) x[(at * rate).toInt() + i] += v } }

    /** The microphone's levels as the desk gives them: 40 ms each, four times the loudness, at most 1. */
    private fun levels(x: DoubleArray): List<Float> = (0 until x.size / 640).map { f ->
        var sum = 0.0
        for (i in f * 640 until (f + 1) * 640) sum += x[i] * x[i]
        (sqrt(sum / 640) * 4).toFloat().coerceIn(0f, 1f)
    }

    /** When it began to say so and when it took it back, in seconds, read with the unevenness of an app's clock. */
    private fun changes(x: DoubleArray, r: Random = Random(5)): List<Pair<Int, Boolean>> {
        val all = levels(x)
        val v = SeminarVoice()
        val out = mutableListOf<Pair<Int, Boolean>>()
        var ms = 0.0
        while (ms < (all.size - 1) * 40) {
            val before = v.silent
            if (v.feed(all[(ms / 40).toInt()], ms.toLong()) != before) out += (ms / 1000).toInt() to v.silent
            ms += 40 + maxOf(0.0, 2 + 6 * gauss(r))
        }
        return out
    }

    @Test
    fun aMicrophoneThatHearsNoVoiceIsSaidAfterTwentySeconds() {
        for (seed in 1..6) {
            val r = Random(seed)
            val sounds = mapOf(
                "muted" to DoubleArray(seconds * rate),
                "hiss" to hiss(r, 0.004),
                "loud hiss" to hiss(r, 0.02),
                "a fan" to fan(r, r.nextDouble(0.005, 0.03)),
                "knocks in hiss" to (1..9).fold(hiss(r, 0.003)) { x, _ -> x.with(r.nextDouble(1.0, 60.0), knock(r, r.nextDouble(0.05, 0.5))) },
                // The microphone's own gain, turned up over four seconds since it hears nothing.
                "hiss under a rising gain" to hiss(r, 0.002).let { x -> DoubleArray(x.size) { i -> x[i] * (1 + 7 * ((i.toDouble() / rate - 5) / 4).coerceIn(0.0, 1.0)) } },
                "a cough now and then" to listOf(4.0, 24.0, 44.0).fold(hiss(r, 0.003)) { x, at -> x.with(at, cough(r)) },
            )
            sounds.forEach { (what, x) -> assertEquals(listOf(20 to true), changes(x), "$what, seed $seed") }
        }
    }

    @Test
    fun aVoiceIsNeverCalledSilentHoweverQuiet() {
        for (seed in 1..6) {
            val r = Random(seed)
            val sounds = mapOf(
                "a voice" to voice(r, 0.05) + hiss(r, 0.002),
                "a voice across the room, little louder than its hiss" to voice(r, 0.004) + hiss(r, 0.003),
                "a voice across a still room" to voice(r, 0.003) + hiss(r, 0.001),
                "a voice over a fan" to voice(r, 0.015) + fan(r, 0.01),
                "a voice with long pauses for thought" to voice(r, 0.02, pause = 8.0) + hiss(r, 0.003),
                "a voice under a rising gain" to (voice(r, 0.01) + hiss(r, 0.002)).let { x -> DoubleArray(x.size) { i -> x[i] * (1 + 7 * ((i.toDouble() / rate - 5) / 4).coerceIn(0.0, 1.0)) } },
                "a voice that hardly pauses" to voice(r, 0.05, pause = 0.1) + hiss(r, 0.002),
            )
            sounds.forEach { (what, x) -> assertEquals(emptyList(), changes(x), "$what, seed $seed") }
        }
    }

    @Test
    fun itIsTakenBackWhenAVoiceComesAndSaidAgainOnlyAfterALongSilence() {
        val r = Random(9)
        val quiet = hiss(r, 0.003, 130).with(30.0, voice(r, 0.03, s = 5))
        val said = changes(quiet)
        assertEquals(listOf(true, false, true), said.map { it.second }, "$said")
        assertEquals(20, said[0].first)
        assertTrue(said[1].first in 30..33, "$said")
        // The voice ended at 35 s and stands in the look back until about 55 s.
        assertTrue(said[2].first in 100..118, "$said")
    }

    @Test
    fun theClockItIsGivenIsTheSeminarSoThatAPauseIsNoSilence() {
        val v = SeminarVoice()
        // Ten minutes may pass on the wall while it is paused: nothing is fed, and the time it is given stands still.
        for (i in 0 until 400) assertFalse(v.feed(0f, i * 40L))
        for (i in 400 until 499) assertFalse(v.feed(0f, i * 40L))
        assertTrue(v.feed(0f, 20_000))
        assertFalse(v.heard)
    }
}
