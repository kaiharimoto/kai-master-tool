package com.kaiharimoto.mastertool.core.ai.seminar

/**
 * A microphone's mono 16-bit sound at its own rate (the desk's 48 or 44.1 kHz) brought to 16 kHz, which is what Whisper reads
 * (kai, 2026-12: a seminar's sound is kept at 16 kHz mono). A stream: [push] a block at a time, any size, and the samples it
 * makes come back; [flush] at the end. Each output sample is the mean of the input samples about its instant, a box as wide
 * as one output sample, so the speech band passes and what lies above 8 kHz is held down. Pure; not thread-safe.
 */
class Resample16k(val fromRate: Int) {
    private val step = fromRate.toDouble() / RATE
    /** Input not yet used, carried to the next block. */
    private var carry = ShortArray(0)
    /** Where the next output sample's window starts, in input samples, counted from the start of [carry]. */
    private var pos = 0.0

    init {
        require(fromRate >= RATE) { "only down to 16 kHz" }
    }

    fun push(block: ShortArray, size: Int = block.size): ShortArray {
        if (fromRate == RATE) return block.copyOf(size)
        val input = ShortArray(carry.size + size)
        carry.copyInto(input)
        block.copyInto(input, carry.size, 0, size)
        val out = ArrayList<Short>((input.size / step).toInt() + 1)
        while (true) {
            val start = pos.toInt()
            val end = (pos + step).toInt()
            if (end > input.size || end <= start) break
            var sum = 0L
            for (i in start until end) sum += input[i]
            out += (sum / (end - start)).toInt().coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt()).toShort()
            pos += step
        }
        val used = pos.toInt().coerceAtMost(input.size)
        carry = input.copyOfRange(used, input.size)
        pos -= used
        return out.toShortArray()
    }

    /** What is left, as one last sample when there is any. */
    fun flush(): ShortArray {
        if (fromRate == RATE || carry.isEmpty()) return ShortArray(0)
        val mean = carry.sumOf { it.toLong() } / carry.size
        carry = ShortArray(0)
        pos = 0.0
        return shortArrayOf(mean.toInt().toShort())
    }

    companion object {
        const val RATE = 16_000
    }
}
