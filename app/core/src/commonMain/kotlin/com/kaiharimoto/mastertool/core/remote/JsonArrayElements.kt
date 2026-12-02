package com.kaiharimoto.mastertool.core.remote

/**
 * The objects of one array in a JSON document — the array that is the value of [key] in the top-level object — split out of
 * a stream of bytes as they arrive, each handed to [onElement] whole and then forgotten (2026-12, the tablet's walk: the card
 * pool was read as one string, tens of megabytes in one allocation, and failed out of memory on a 192 MB heap). It holds one
 * element at a time, never the document: [held] is the most it ever held. Only objects in that array are handed on; anything
 * else in the document is passed over. Bytes of a multi-byte UTF-8 character are never a brace, a bracket or a quote, so a
 * chunk may end anywhere.
 */
internal class JsonArrayElements(private val key: String, private val onElement: (ByteArray, Int) -> Unit) {
    private var depth = 0
    private var inString = false
    private var escape = false
    private val keyBuf = ByteArray(KEY_MOST)
    private var keyLen = 0
    private var keyTooLong = false
    private var lastKey: String? = null
    private var inArray = false
    /** Whether the key's array opened, and closed again: a document cut short never closes it. */
    private var opened = false
    private var closed = false
    private var capturing = false
    private var buf = ByteArray(START)
    private var len = 0

    /** The largest buffer it ever held for one element, in bytes: what it costs, whatever the document's size. */
    var held: Int = buf.size
        private set

    /** How many elements it has handed on. */
    var count: Int = 0
        private set

    fun feed(bytes: ByteArray, from: Int = 0, to: Int = bytes.size) {
        for (i in from until to) step(bytes[i])
    }

    private fun step(b: Byte) {
        if (capturing) append(b)
        if (inString) {
            when {
                escape -> escape = false
                b == BACKSLASH -> escape = true
                b == QUOTE -> {
                    inString = false
                    // The last string at the top level before an array opens is that array's key.
                    if (depth == 1) lastKey = if (keyTooLong) null else keyBuf.decodeToString(0, keyLen)
                }
                depth == 1 -> if (keyLen < keyBuf.size) keyBuf[keyLen++] = b else keyTooLong = true
            }
            return
        }
        when (b) {
            QUOTE -> {
                inString = true
                if (depth == 1) {
                    keyLen = 0
                    keyTooLong = false
                }
            }
            OPEN_OBJECT, OPEN_ARRAY -> {
                if (inArray && depth == 2 && !capturing && b == OPEN_OBJECT) {
                    capturing = true
                    len = 0
                    append(b)
                }
                if (b == OPEN_ARRAY && depth == 1 && lastKey == key) {
                    inArray = true
                    opened = true
                }
                depth++
            }
            CLOSE_OBJECT, CLOSE_ARRAY -> {
                depth--
                if (capturing && depth == 2) {
                    capturing = false
                    count++
                    onElement(buf, len)
                    // One very large element never keeps its room for the rest.
                    if (buf.size > SHRINK_ABOVE) buf = ByteArray(START)
                }
                if (inArray && depth == 1) {
                    inArray = false
                    closed = true
                }
            }
        }
    }

    /**
     * The document's end (the review of 46658159): it must have closed — the key's array opened and closed, every brace and
     * bracket matched, no string left open — or it was cut short, and what came is no pool to write over a whole one.
     */
    fun finish() {
        if (!opened) error("The response held no “$key” array.")
        if (!closed || depth != 0 || inString) error("The response was cut short after $count ${if (count == 1) "element" else "elements"}.")
    }

    private fun append(b: Byte) {
        if (len >= MOST) error("One element of the response is over ${MOST / (1024 * 1024)} MB: it is not a card.")
        if (len == buf.size) {
            buf = buf.copyOf(minOf(buf.size * 2, MOST))
            if (buf.size > held) held = buf.size
        }
        buf[len++] = b
    }

    private companion object {
        const val START = 16 * 1024
        const val SHRINK_ABOVE = 256 * 1024

        /** The most one element may be: a card is a few kilobytes. */
        const val MOST = 4 * 1024 * 1024
        const val KEY_MOST = 64
        const val QUOTE = '"'.code.toByte()
        const val BACKSLASH = '\\'.code.toByte()
        const val OPEN_OBJECT = '{'.code.toByte()
        const val CLOSE_OBJECT = '}'.code.toByte()
        const val OPEN_ARRAY = '['.code.toByte()
        const val CLOSE_ARRAY = ']'.code.toByte()
    }
}
