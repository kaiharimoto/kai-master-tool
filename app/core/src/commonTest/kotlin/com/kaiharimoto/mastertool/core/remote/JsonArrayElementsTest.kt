package com.kaiharimoto.mastertool.core.remote

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The card pool split a card at a time out of a stream (2026-12): every element whole, whatever the chunks. */
class JsonArrayElementsTest {
    private val doc = """
        {"note":"data","nested":{"data":[{"not":"this"}]},"list":[{"no":1}],
         "data":[
           {"id":1,"name":"Brace } and [bracket] \"quoted\" \\ back","desc":"Café — 😀 ünïcödé"},
           {"id":2,"card_images":[{"id":2,"url":"a{b}.jpg"}],"misc":{"x":[1,2,{"y":"]"}]}},
           {"id":3}
         ],
         "after":[{"id":99}]}
    """.trimIndent()

    private val expected = listOf(
        """{"id":1,"name":"Brace } and [bracket] \"quoted\" \\ back","desc":"Café — 😀 ünïcödé"}""",
        """{"id":2,"card_images":[{"id":2,"url":"a{b}.jpg"}],"misc":{"x":[1,2,{"y":"]"}]}}""",
        """{"id":3}""",
    )

    @Test
    fun everyElementOfTheKeysArrayWholeWhateverTheChunks() {
        val bytes = doc.encodeToByteArray()
        for (size in 1..41) {
            val got = ArrayList<String>()
            val split = JsonArrayElements("data") { b, n -> got += b.decodeToString(0, n) }
            var i = 0
            while (i < bytes.size) {
                val end = minOf(bytes.size, i + size)
                split.feed(bytes, i, end)
                i = end
            }
            assertEquals(expected, got, "chunks of $size")
            assertEquals(3, split.count)
        }
    }

    @Test
    fun itHoldsOneElementNeverTheDocument() {
        val card = """{"id":7,"desc":"${"x".repeat(2_000)}"}"""
        val split = JsonArrayElements("data") { _, _ -> }
        split.feed("""{"data":[""".encodeToByteArray())
        val one = "$card,".encodeToByteArray()
        repeat(5_000) { split.feed(one) }
        split.feed("""{"id":8}]}""".encodeToByteArray())
        assertEquals(5_001, split.count)
        assertTrue(split.held <= 16 * 1024, "held ${split.held} bytes for 10 MB of cards")
    }

    /** The review of 46658159: a document cut short, or with no such array, never passes; one element is at most 4 MB. */
    @Test
    fun aDocumentCutShortFailsAndOneElementIsBounded() {
        val bytes = doc.encodeToByteArray()
        JsonArrayElements("data") { _, _ -> }.apply { feed(bytes); finish() }
        for (cut in listOf(bytes.size - 1, doc.indexOf("{\"id\":3}"), doc.indexOf("\"data\":[") + 4, 10)) {
            val split = JsonArrayElements("data") { _, _ -> }
            split.feed(bytes, 0, cut)
            assertTrue(runCatching { split.finish() }.isFailure, "cut at $cut")
        }
        assertTrue(runCatching { JsonArrayElements("data") { _, _ -> }.apply { feed("""{"other":[]}""".encodeToByteArray()); finish() } }.isFailure)
        val huge = JsonArrayElements("data") { _, _ -> }
        huge.feed("""{"data":[{"desc":"""".encodeToByteArray())
        val chunk = ByteArray(64 * 1024) { 'x'.code.toByte() }
        val failed = runCatching { repeat(70) { huge.feed(chunk) } }
        assertTrue(failed.isFailure && "4 MB" in failed.exceptionOrNull()?.message.orEmpty(), failed.toString())
        assertTrue(huge.held <= 4 * 1024 * 1024)
    }
}
