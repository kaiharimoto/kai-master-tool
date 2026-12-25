package com.kaiharimoto.mastertool.core.ydk

/**
 * A deck file as another program or a person's disk has it, before [YdkCodec] reads its lines: which words its bytes are, and
 * whether there is a deck in it at all.
 */
object DeckFile {
    /** How much of a file is looked at for the zeros of UTF-16. */
    private const val LOOKED_AT = 1024

    /**
     * The words in [bytes]. UTF-8, as every deck editor writes; or UTF-16, which Windows' Notepad calls "Unicode" and which was
     * read as a file with no cards in it (B873): by the mark it begins with, or, where that is missing, by the zero that is one
     * half of every digit's two bytes. What is not a letter in either is U+FFFD, and its line is skipped as any odd line is.
     */
    fun text(bytes: ByteArray): String = when {
        begins(bytes, 0xFF, 0xFE) -> utf16(bytes, from = 2, high = 1)
        begins(bytes, 0xFE, 0xFF) -> utf16(bytes, from = 2, high = 0)
        else -> when (val high = zeros(bytes)) {
            null -> bytes.decodeToString()
            else -> utf16(bytes, from = 0, high = high)
        }
    }

    /**
     * Why the file called [name] takes nobody's place on the builder, or null where it holds a deck (B870): a web page saved
     * under a deck's name, or an empty file, was an empty deck in the place of the one that stood there. A file that carries a
     * payload is a deck's however few cards it has.
     */
    fun refusal(name: String, read: YdkParseResult): String? {
        if (read.document.deck.totalCards > 0 || read.document.isYdkx) return null
        val skipped = read.warnings.size
        val why = when (skipped) {
            0 -> "holds no cards"
            1 -> "holds no cards: its one line could not be read"
            else -> "holds no cards: $skipped lines in it could not be read"
        }
        return "\u201c$name\u201d $why. Your deck is as it was."
    }

    private fun begins(bytes: ByteArray, first: Int, second: Int) =
        bytes.size >= 2 && bytes[0] == first.toByte() && bytes[1] == second.toByte()

    /** Which byte of each two is the high one, 0 or 1, where at least half of them are zero there and fewer are in the other; else null. */
    private fun zeros(bytes: ByteArray): Int? {
        val pairs = minOf(bytes.size, LOOKED_AT) / 2
        val first = (0 until pairs).count { bytes[it * 2] == 0.toByte() }
        val second = (0 until pairs).count { bytes[it * 2 + 1] == 0.toByte() }
        return when {
            second > first && second * 2 >= pairs -> 1
            first > second && first * 2 >= pairs -> 0
            else -> null
        }
    }

    /** UTF-16 [from] a place, the byte at [high] of each two the high one; half of a pair alone is U+FFFD, a last odd byte nothing. */
    private fun utf16(bytes: ByteArray, from: Int, high: Int): String {
        val units = CharArray((bytes.size - from) / 2) { i ->
            val at = from + i * 2
            (((bytes[at + high].toInt() and 0xFF) shl 8) or (bytes[at + 1 - high].toInt() and 0xFF)).toChar()
        }
        return buildString(units.size) {
            var i = 0
            while (i < units.size) {
                val unit = units[i]
                if (unit.isHighSurrogate() && i + 1 < units.size && units[i + 1].isLowSurrogate()) {
                    append(unit).append(units[i + 1])
                    i++
                } else {
                    append(if (unit.isSurrogate()) '\uFFFD' else unit)
                }
                i++
            }
        }
    }
}
