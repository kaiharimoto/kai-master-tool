package com.kaiharimoto.mastertool.core.ydk

/** A person's words made a name a file may have, on every system (2026-12, B505). */
object FileNames {
    /** The most of a name, in bytes: a file system takes 255, and a share sheet or a copy may add to it. */
    const val MOST_BYTES = 180

    /** The longest ending kept whole. */
    private const val ENDING = 12

    private const val REFUSED = "\\/:*?\"<>|"

    /**
     * [name] with a space for each character a file's name may not have, no space or dot at its ends, and no longer than
     * [MOST_BYTES]: cut before its ending (`.ydkx`), never inside a character. One with nothing left is `deck`.
     */
    fun safe(name: String): String {
        val dot = name.lastIndexOf('.').takeIf { it >= 0 && name.length - it <= ENDING } ?: name.length
        val clean = { s: String -> buildString { s.forEach { c -> append(if (c in REFUSED || c.isISOControl()) ' ' else c) } } }
        val ending = clean(name.substring(dot)).trimEnd(' ', '.')
        val room = MOST_BYTES - ending.encodeToByteArray().size
        return fit(clean(name.substring(0, dot)).trim(' ', '.'), room).trimEnd(' ', '.').ifEmpty { "deck" } + ending
    }

    /** As much of [text] as [bytes] hold, by whole characters. */
    private fun fit(text: String, bytes: Int): String {
        if (text.encodeToByteArray().size <= bytes) return text
        var end = 0
        var used = 0
        while (end < text.length) {
            val step = if (text[end].isHighSurrogate() && end + 1 < text.length && text[end + 1].isLowSurrogate()) 2 else 1
            used += text.substring(end, end + step).encodeToByteArray().size
            if (used > bytes) break
            end += step
        }
        return text.substring(0, end)
    }
}
