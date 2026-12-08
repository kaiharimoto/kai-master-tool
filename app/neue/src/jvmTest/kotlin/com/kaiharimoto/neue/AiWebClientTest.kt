package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.neue.ai.AiHarness
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Ai's web tools take their client from the app's dependencies (`AppDependencies.webClient`, 733cf412), and the client a
 * fetched page goes through is still the guarded one: it follows no redirect itself, and each place a redirect sends it is
 * checked by `UrlGuard` before it is asked for. A shared client must never make the guarded one a plain one.
 */
class AiWebClientTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A web that answers [pages] by address, and every address it was asked for, in order. */
    private fun web(asked: MutableList<String>, pages: (String) -> Pair<HttpStatusCode, String?>) = HttpClientFactory.create(
        MockEngine { request ->
            val url = request.url.toString()
            asked += url
            val (status, location) = pages(url)
            respond("page at $url", status, if (location != null) headersOf(HttpHeaders.Location, location) else headersOf())
        },
    )

    private fun fetch(url: String, asked: MutableList<String>, pages: (String) -> Pair<HttpStatusCode, String?>) = runBlocking {
        val h = TestHolders.make(scope, webClient = { web(asked, pages) })
        AiHarness(h, h.ai).run("web_fetch", buildJsonObject { put("url", url) })!!
    }

    // https to https: a client that follows redirects itself would ask for it (Ktor refuses only a step down to http).
    @Test
    fun aPageThatRedirectsOntoThisComputerIsRefusedAndNeverAskedFor() {
        val asked = mutableListOf<String>()
        val answer = fetch("https://example.com/page", asked) { url ->
            if ("example.com" in url) HttpStatusCode.Found to "https://127.0.0.1/secret" else HttpStatusCode.OK to null
        }
        assertTrue(answer.isError, answer.content)
        assertEquals(listOf("https://example.com/page"), asked, "the guarded client followed the redirect itself")
    }

    @Test
    fun aRedirectToAnotherPublicPageIsFollowedByHandChecked() {
        val asked = mutableListOf<String>()
        val answer = fetch("https://example.com/page", asked) { url ->
            if ("example.com" in url) HttpStatusCode.MovedPermanently to "https://example.org/moved" else HttpStatusCode.OK to null
        }
        assertFalse(answer.isError, answer.content)
        assertEquals(listOf("https://example.com/page", "https://example.org/moved"), asked)
        assertTrue("example.org/moved" in answer.content, answer.content)
    }

    @Test
    fun anAddressOnThisComputerIsNeverAskedFor() {
        val asked = mutableListOf<String>()
        val answer = fetch("https://localhost/admin", asked) { HttpStatusCode.OK to null }
        assertTrue(answer.isError, answer.content)
        assertTrue(asked.isEmpty(), "$asked")
    }
}
