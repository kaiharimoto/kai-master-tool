package com.kaiharimoto.mastertool.core.ai.seminar

import kotlin.math.sqrt

/**
 * A seminar's sound written out by Whisper on this computer (kai, 2026-12), the arithmetic of it. Whisper reads at most 30 s
 * at a time, so the sound is read in windows of [MIN_MS]–[MAX_MS], each cut at the quietest moment near its end — between
 * words, so nothing is cut in two, and with no overlap, so nothing is heard twice. Each window's segments come back with
 * their times in the window (Whisper's centiseconds) and are put on the seminar's clock by the window's start ([place]); a
 * transcription stopped part-way keeps what it read up to [Transcription.upToMs] and goes on from there ([merge]). Pure.
 */
object SeminarListening {
    /** The sound's rate: 16 kHz mono, what Whisper reads. */
    const val RATE = 16_000

    /** The unit quiet is measured in. */
    const val FRAME_MS = 100L

    /** A window is at least this long (unless the sound ends) … */
    const val MIN_MS = 20_000L

    /** … and at most this long, under Whisper's 30 s. */
    const val MAX_MS = 28_000L

    /** A window quieter than this throughout is skipped: Whisper invents words in silence. */
    const val SILENT = 0.004

    /** One segment as Whisper gives it: centiseconds into the window it read. */
    data class Raw(val t0: Long, val t1: Long, val text: String)

    /** Each [FRAME_MS] of [samples] (16 kHz, −1..1) as its loudness, root mean square. */
    fun levels(samples: FloatArray, size: Int = samples.size): DoubleArray {
        val frame = (RATE * FRAME_MS / 1000).toInt()
        val n = (size + frame - 1) / frame
        return DoubleArray(n) { f ->
            val from = f * frame
            val to = minOf(size, from + frame)
            var sum = 0.0
            for (i in from until to) sum += samples[i].toDouble() * samples[i]
            if (to > from) sqrt(sum / (to - from)) else 0.0
        }
    }

    /**
     * Where the window that begins at the start of [levels] ends, in frames: at the quietest frame between [MIN_MS] and
     * [MAX_MS] (the later of two as quiet, so a window is as long as it may be); all of it when the sound ends sooner.
     * [ended]: no more sound follows what [levels] covers.
     */
    fun cut(levels: DoubleArray, ended: Boolean): Int {
        val min = (MIN_MS / FRAME_MS).toInt()
        val max = (MAX_MS / FRAME_MS).toInt()
        if (levels.size <= max && ended) return levels.size
        var best = minOf(max, levels.size)
        var quiet = Double.MAX_VALUE
        for (f in min until minOf(max, levels.size)) {
            if (levels[f] <= quiet) { quiet = levels[f]; best = f }
        }
        // The cut is the end of the quiet frame: its silence stays with the words before it.
        return (best + 1).coerceAtMost(minOf(max, levels.size)).coerceAtLeast(1)
    }

    /** Whether a window whose frames are [levels] holds anything to read. */
    fun heard(levels: DoubleArray): Boolean = levels.any { it > SILENT }

    /**
     * [raw]'s segments, read in the window [start]..[end] (ms on the seminar's clock), put on that clock: offset by the window's
     * start, never past its end, never backwards; a blank or a non-speech tag ("[BLANK_AUDIO]", "(music)") dropped.
     */
    fun place(start: Long, end: Long, raw: List<Raw>): List<SpeechSegment> = raw.mapNotNull { r ->
        val text = r.text.trim()
        if (text.isEmpty() || isTag(text)) return@mapNotNull null
        val from = (start + r.t0 * 10).coerceIn(start, end)
        val to = (start + r.t1 * 10).coerceIn(from, end)
        SpeechSegment(from, to, text)
    }

    /** What was kept before [upTo] (a transcription going on from there), then [added], in time order. */
    fun merge(kept: List<SpeechSegment>, upTo: Long, added: List<SpeechSegment>): List<SpeechSegment> =
        (kept.filter { it.from < upTo } + added.filter { it.from >= upTo }).sortedBy { it.from }

    /**
     * A reading again from the start (another model or language), [now] as far as [from], then what the reading before it
     * ([before]) held from there on (the review: a rerun stopped early lost everything said after its point, and the guide's
     * citations then pointed at nothing).
     */
    fun withTail(now: List<SpeechSegment>, before: List<SpeechSegment>, from: Long): List<SpeechSegment> =
        if (before.isEmpty()) now else (now.filter { it.from < from } + before.filter { it.from >= from }).sortedBy { it.from }

    /** A whole segment in brackets or parentheses is Whisper's tag for what is not speech. */
    private fun isTag(text: String): Boolean =
        (text.first() == '[' && text.last() == ']') || (text.first() == '(' && text.last() == ')') || (text.first() == '*' && text.last() == '*')
}
