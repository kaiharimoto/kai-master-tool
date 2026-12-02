package com.kaiharimoto.mastertool.core.remote

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import io.ktor.utils.io.writeFully
import io.ktor.utils.io.writer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The tablet's walk failed out of memory reading the card pool as one string (2026-12, `O.md`'s watch entry). A synthetic
 * 60 MB pool, written as it is read and never whole anywhere, goes through the real client a card at a time. What is
 * asserted is a counting measure — the most the splitter allocated for one card ([YgoProDeckApi.lastHeld]) — not the
 * runtime's memory, whose deltas move with the collector and are no proof either way.
 */
class PoolStreamTest {
    @Test
    fun aSixtyMegabytePoolIsReadACardAtATime() = runBlocking {
        val desc = "Text of the card, long as a real one's. ".repeat(50)
        fun card(n: Int) = """{"id":$n,"name":"Card $n","type":"Effect Monster","frameType":"effect","desc":"$desc","race":"Spellcaster","attribute":"DARK","atk":1000,"def":1000,"level":4,"card_images":[{"id":$n,"image_url":"a.jpg","image_url_small":"a_s.jpg"}]}"""
        val size = card(1).length + 1
        val cards = 60 * 1024 * 1024 / size
        val engine = MockEngine { _ ->
            val body = CoroutineScope(Dispatchers.IO).writer {
                channel.writeFully("""{"data":[""".encodeToByteArray())
                for (n in 1..cards) channel.writeFully((card(n) + if (n < cards) "," else "").encodeToByteArray())
                channel.writeFully("]}".encodeToByteArray())
            }.channel
            respond(body, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val api = YgoProDeckApi(HttpClientFactory.create(engine))
        var seen = 0
        var bytes = 0L
        var last = 0
        val got = api.streamAllCards(onBytes = { bytes = it }) { c ->
            seen++
            last = c.id.value
        }.getOrThrow()
        assertEquals(cards, got)
        assertEquals(cards, seen)
        assertEquals(cards, last, "in order, every one")
        assertTrue(bytes >= 60L * 1024 * 1024 - size, "the whole pool arrived: $bytes bytes")
        assertTrue(api.lastHeld <= 16 * 1024, "one card's room at most, never the pool's: ${api.lastHeld} bytes")
    }
}
